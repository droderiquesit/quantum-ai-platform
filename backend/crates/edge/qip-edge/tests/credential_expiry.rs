//! R12-RISK-4101, ADR 0155 section 15 as decision 33.253 completes it: a
//! venue whose credential expires inside its lead window halts the cell, the
//! halt is charted under `source="credential"`, and a rollback can neither
//! release nor impose it.
//!
//! No credential exists on a paper platform and nothing produces a schedule,
//! so these tests drive a cell with a payload built by hand. The first test
//! that matters here is the one on the absent schedule: a cell whose policy
//! carries none must report no credential series at all, because a zero would
//! be a number nobody computed.

#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_contracts::message::BookSide;
use qip_contracts::policy::{CredentialSchedule, PolicyPayload, Slot};
use qip_contracts::venue::VenueId;
use qip_core::error::Result;
use qip_core::{Decimal, Duration, ObjectId, Timestamp};
use qip_edge::cell::{Cell, CellConfig, GATE_CREDENTIAL_EXPIRY, Placer};
use qip_edge::policy::VerifiedPolicy;
use qip_edge::telemetry::EDGE_CREDENTIAL_SECONDS_TO_NOT_AFTER;
use qip_feature_dag::engine::FeatureEngine;
use qip_feature_dag::state::MarketState;
use qip_observability::metrics::{Labels, Metrics, labels, names};
use std::collections::BTreeMap;
use std::sync::Arc;

const CELL: &str = "london-1";
const REGION: &str = "europe-west2";
const KEY: &[u8] = b"a-cell-policy-key-for-tests";

fn t(secs: i64) -> Timestamp {
    Timestamp::from_secs(1_760_000_000 + secs)
}

fn by(key: &str, value: &str) -> Labels {
    labels([("cell", CELL), ("region", REGION), (key, value)])
}

#[derive(Debug, Default)]
struct PaperGateway;

impl Placer for PaperGateway {
    fn is_simulated(&self) -> bool {
        true
    }

    fn place(
        &mut self,
        _order_id: &str,
        _object_id: &ObjectId,
        _venue: &VenueId,
        _side: BookSide,
        _quantity: Decimal,
        _price: Decimal,
        _at: Timestamp,
    ) -> Result<()> {
        Ok(())
    }
}

fn wired() -> Result<(Cell, Arc<Metrics>)> {
    let metrics = Arc::new(Metrics::new("qip-edge-node"));
    let config = CellConfig::new(CELL, REGION).with_venue(VenueId::new("XLON"));
    let features = FeatureEngine::new(MarketState::default(), Duration::from_secs(5));
    Ok((
        Cell::new(config, features)?.with_metrics(Arc::clone(&metrics)),
        metrics,
    ))
}

/// A payload issued at `at`, carrying a credential schedule of `lead` seconds
/// naming each `(venue, expiry)` given, or none at all.
fn payload(
    sequence: u64,
    at: Timestamp,
    schedule: Option<(u64, &[(&str, Timestamp)])>,
) -> Result<VerifiedPolicy> {
    let mut payload = PolicyPayload::unproduced(sequence, CELL, at);
    if let Some((lead, expiries)) = schedule {
        payload.venue_credentials = Slot::produced(
            CredentialSchedule::new(
                lead,
                expiries
                    .iter()
                    .map(|(venue, at)| ((*venue).to_string(), *at))
                    .collect::<BTreeMap<_, _>>(),
            )?,
            at,
        );
    }
    VerifiedPolicy::verify(payload.signed(KEY)?, KEY, CELL, at)
}

fn work(cell: &mut Cell, at: Timestamp) -> Result<qip_edge::cell::WorkReport> {
    cell.work(at, &mut PaperGateway)
}

/// The halt falls at the lead, inclusive, and not before; the gauge reads the
/// seconds left and the halted series says which discipline stopped the cell.
///
/// Mutations: `<=` to `<` in `CredentialSchedule::in_lead` - the boundary pass
/// does not halt; delete the `credential_halted` term in
/// `halted_other_than_by_journal` - the report is not halted; delete the gate
/// branch - the refusal names `journal_pressure`.
#[test]
fn a_venue_inside_its_credential_lead_halts_the_cell_and_charts_the_seconds_left() -> Result<()> {
    let (mut cell, metrics) = wired()?;
    // Expires 10,000 s on, with an hour's lead.
    cell.apply_policy(
        payload(1, t(0), Some((3_600, &[("XLON", t(10_000))])))?,
        t(0),
    )?;

    let far = work(&mut cell, t(6_399))?;
    assert!(
        !far.halted,
        "premise: 3,601 s left is outside a 3,600 s lead"
    );
    let snap = metrics.snapshot();
    assert_eq!(
        snap.gauge(EDGE_CREDENTIAL_SECONDS_TO_NOT_AFTER, &by("venue", "XLON")),
        Some(3_601.0)
    );
    assert_eq!(
        snap.gauge(names::EDGE_HALTED, &by("source", "credential")),
        Some(0.0),
        "premise: the gauge is written, at zero, once a schedule is applied"
    );

    let at_lead = work(&mut cell, t(6_400))?;
    assert!(at_lead.halted, "3,600 s left is the lead itself and halts");
    assert!(
        at_lead
            .refusals
            .iter()
            .any(|(gate, _)| gate == GATE_CREDENTIAL_EXPIRY),
        "the refusal names the gate: {:?}",
        at_lead.refusals
    );
    let snap = metrics.snapshot();
    assert_eq!(
        snap.gauge(names::EDGE_HALTED, &by("source", "credential")),
        Some(1.0)
    );
    assert_eq!(
        snap.gauge(names::EDGE_HALTED, &by("source", "policy")),
        Some(0.0),
        "the halt is not attributed to the centre's, which releases differently"
    );
    assert_eq!(
        snap.gauge(EDGE_CREDENTIAL_SECONDS_TO_NOT_AFTER, &by("venue", "XLON")),
        Some(3_600.0)
    );
    assert!(cell.is_halted());

    // Past the expiry the reading is negative, never clamped, and still halted.
    let past = work(&mut cell, t(10_050))?;
    assert!(past.halted);
    assert_eq!(
        metrics
            .snapshot()
            .gauge(EDGE_CREDENTIAL_SECONDS_TO_NOT_AFTER, &by("venue", "XLON")),
        Some(-50.0)
    );
    Ok(())
}

/// A schedule that names no venue this cell trades halts nothing and charts
/// nothing for the venue it names; and a cell with no schedule at all has no
/// credential series, not a zero.
///
/// Mutation: write the gauges before checking the cell's venues - the other
/// venue gains a series and the first assertion fails; write `halt(false)` on a
/// cell with no schedule - the absent-series assertion fails.
#[test]
fn an_absent_schedule_or_another_venues_expiry_halts_nothing_and_charts_nothing() -> Result<()> {
    let (mut other, other_metrics) = wired()?;
    other.apply_policy(payload(1, t(0), Some((3_600, &[("XNYS", t(10))])))?, t(0))?;
    let report = work(&mut other, t(5))?;
    assert!(!report.halted, "XNYS is not a venue this cell trades");
    let snap = other_metrics.snapshot();
    assert_eq!(
        snap.gauge(EDGE_CREDENTIAL_SECONDS_TO_NOT_AFTER, &by("venue", "XNYS")),
        None,
        "a venue the cell does not trade has no series"
    );

    let (mut bare, bare_metrics) = wired()?;
    bare.apply_policy(payload(1, t(0), None)?, t(0))?;
    let report = work(&mut bare, t(5))?;
    assert!(!report.halted);
    let snap = bare_metrics.snapshot();
    assert_eq!(
        snap.gauge(names::EDGE_HALTED, &by("source", "credential")),
        None,
        "absent, not zero: nobody computed a credential halt on a cell with no schedule"
    );
    assert_eq!(
        snap.gauge(EDGE_CREDENTIAL_SECONDS_TO_NOT_AFTER, &by("venue", "XLON")),
        None
    );
    Ok(())
}

/// Only a fresh payload that moves the expiry out releases the halt.
///
/// Mutation: never clear `credential_halted` in `refresh_credential_halt` -
/// the released pass is still halted.
#[test]
fn a_fresh_payload_moving_the_expiry_out_releases_the_halt() -> Result<()> {
    let (mut cell, metrics) = wired()?;
    cell.apply_policy(payload(1, t(0), Some((3_600, &[("XLON", t(100))])))?, t(0))?;
    assert!(work(&mut cell, t(10))?.halted, "premise: inside the lead");
    cell.apply_policy(
        payload(2, t(20), Some((3_600, &[("XLON", t(100_000))])))?,
        t(20),
    )?;
    let released = work(&mut cell, t(30))?;
    assert!(!released.halted, "the expiry moved out and the halt stayed");
    assert_eq!(
        metrics
            .snapshot()
            .gauge(names::EDGE_HALTED, &by("source", "credential")),
        Some(0.0)
    );
    Ok(())
}

/// A rollback can neither release a credential halt nor impose one.
///
/// Mutations: delete the credential branch of the rollback guard - both
/// refusals vanish and the first two assertions fail.
#[test]
fn a_rollback_neither_releases_nor_imposes_a_credential_halt() -> Result<()> {
    // Releases: the cell is in its lead on payload 2, payload 1 names no
    // expiry and would let it trade.
    let (mut halted, _) = wired()?;
    halted.apply_policy(payload(1, t(0), None)?, t(0))?;
    halted.apply_policy(
        payload(2, t(10), Some((3_600, &[("XLON", t(100))])))?,
        t(10),
    )?;
    assert!(work(&mut halted, t(11))?.halted, "premise: in the lead");
    let refused = halted.roll_back_policy(t(12)).expect_err("a release");
    assert!(
        refused.message().contains("credential"),
        "{}",
        refused.message()
    );
    assert_eq!(halted.policy_sequence(), Some(2));

    // Imposes: the cell is clear on payload 2, payload 1 would put it in lead.
    let (mut clear, _) = wired()?;
    clear.apply_policy(payload(1, t(0), Some((3_600, &[("XLON", t(100))])))?, t(0))?;
    clear.apply_policy(payload(2, t(10), None)?, t(10))?;
    assert!(!work(&mut clear, t(11))?.halted, "premise: clear");
    let refused = clear.roll_back_policy(t(12)).expect_err("an imposition");
    assert!(
        refused.message().contains("credential"),
        "{}",
        refused.message()
    );
    assert_eq!(clear.policy_sequence(), Some(2));

    // Contrast: a rollback between two payloads neither of which is in lead.
    let (mut plain, _) = wired()?;
    plain.apply_policy(payload(1, t(0), Some((60, &[("XLON", t(100_000))])))?, t(0))?;
    plain.apply_policy(payload(2, t(10), None)?, t(10))?;
    assert_eq!(
        plain.roll_back_policy(t(12))?,
        1,
        "a clean rollback still works"
    );
    Ok(())
}
