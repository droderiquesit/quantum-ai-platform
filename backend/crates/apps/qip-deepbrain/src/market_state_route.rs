//! The read side of `reflex.feature_digested` for the tick desk's fusion
//! (R12-CONTRACT-7072, ADR 0428 decision 5, owner decision 33.75).
//!
//! The route owner decision 33.75 names is the event-fabric topic
//! `reflex.feature_digested` read by `qip-deepbrain` through the broker of the
//! control-fabric decision. The producer writes one `FeatureDigest` per edge
//! pass on P2 (`reflex-journal.local`); the digest carries an optional
//! [`MarketStatePack`](qip_contracts::market_state::MarketStatePack) whose
//! integrity flags were computed from the pass's applied events.
//!
//! This module is the consumer seam: a broker batch is opened through the
//! fabric envelope (so a stale schema version, an altered payload, a wrong
//! stream class or a mis-framed record is refused before the desk sees it),
//! every `reflex.feature_digested` record becomes a `FeatureDigest`, and each
//! digest updates the desk's downgrade-only [`MarketStateGate`]. The tick desk
//! stays off in every committed environment (`QIP_DEEPBRAIN_TICK_EVERY`
//! unset) per ADR 0723, so no deployed loop starts this reader; the
//! in-process test drives it over a real broker.
//!
//! The carrier's contract permits a v1 body (written before the pack existed)
//! to decode under the v2 binding with no pack, and the gate treats that as
//! unattested rather than clean (ADR 0428 decision 4).
//!
//! [`MarketStateGate`]: qip_kernel::fusion::MarketStateGate

use qip_contracts::replay::FeatureDigest;
use qip_core::error::{Error, Result};
use qip_events::event_fabric::bindings::REFLEX_FEATURE_DIGESTED;
use qip_events::event_fabric::codec::Batch;
use qip_events::event_fabric::envelope::{FabricContext, FabricEnvelope};
use qip_events::event_fabric::policy::QosClass;

use crate::tick_desk::TickDesk;

/// The P2 stream `reflex.feature_digested` rides on, as the edge node's drain
/// names it (`qip_edge_node::event_fabric::drain::JOURNAL_STREAM`).
pub const FEATURE_DIGEST_STREAM: &str = "reflex-journal.local";

/// The context a broker batch of P2 feature digests is opened under. The
/// reader states no region, principal or provenance of its own: the broker
/// stamps the origin and the writer stamps its provenance (ADR 0129).
pub fn fabric_context(partition: u32, group: &str) -> FabricContext {
    FabricContext {
        stream: FEATURE_DIGEST_STREAM.to_string(),
        region: None,
        partition,
        qos_class: QosClass::P2MarketJournal,
        auth_context: format!("consumer-group:{group} (never stamped: no broker origin)"),
        provenance: "qip-deepbrain (never stamped: no writer provenance)".to_string(),
    }
}

/// Every `reflex.feature_digested` record in one broker batch, decoded through
/// the fabric envelope and the v2 binding. Records on other P2 topics are
/// skipped; a digest record that fails its header, schema version, stream
/// class or payload check is refused by name rather than skipped or passed on
/// unread.
pub fn feature_digests_in_batch(
    context: &FabricContext,
    batch: &Batch,
) -> Result<Vec<FeatureDigest>> {
    let mut digests = Vec::new();
    for (index, record) in batch.records.iter().enumerate() {
        let event = record.decode_payload(batch.encoding).map_err(|error| {
            let message = error.message().to_string();
            error.relabelled(format!(
                "{} batch {} record {index} does not decode: {message}",
                context.stream, batch.base_offset
            ))
        })?;
        if event.topic != REFLEX_FEATURE_DIGESTED.topic {
            continue;
        }
        let envelope =
            FabricEnvelope::open_decoded(batch, index, event, context, &[REFLEX_FEATURE_DIGESTED])
                .map_err(|error| {
                    let message = error.message().to_string();
                    error.relabelled(format!(
                "{} batch {} record {index} is not a valid feature digest envelope: {message}",
                context.stream, batch.base_offset
            ))
                })?;
        let digest: FeatureDigest =
            serde_json::from_value(envelope.payload().clone()).map_err(|error| {
                Error::schema(format!(
                    "{} batch {} record {index} is not a FeatureDigest: {error}",
                    context.stream, batch.base_offset
                ))
            })?;
        digests.push(digest);
    }
    Ok(digests)
}

/// Feed every feature digest in `batch` to `desk`, returning how many reached
/// it. Each digest updates the desk's downgrade-only market-state gate before
/// its next round, so a flagged or unattested pass can only remove an
/// instrument's fusion input weight.
pub fn feed_tick_desk(
    desk: &mut TickDesk,
    context: &FabricContext,
    batch: &Batch,
) -> Result<usize> {
    let digests = feature_digests_in_batch(context, batch)?;
    for digest in &digests {
        desk.receive_feature_digest(digest);
    }
    Ok(digests.len())
}
