//! The archive probe's stream (ADR 0764, decisions 33.494 and 33.499, row
//! R12-FABRIC-8092).
//!
//! The probe proves a deployed broker's retry and archive path end to end by
//! sending one marked record twice and looking for it in the archive. It rides
//! a stream of its own, `probe.local`, and never P0, P1 or P2, because a record
//! in those is a record in the evidence. Held here:
//!
//! * the stream is in a fragment, not in the committed catalogue, so the broker
//!   is told nothing about it until a deployment asks;
//! * merged into the committed catalogue the way the desk-operations fragment
//!   is, it parses, and it is archived: P3 research class, a retention class
//!   whose archive copy is owed, one topic whose body the schema lock holds,
//!   and a seal age that closes a segment within a second;
//! * the node's cell identity is the one identity that can produce to it, on
//!   its own key, and nothing else is granted beyond the operator's admin;
//! * the probe's quota admits one record a minute and no more.
//!
//! Nothing here places, amends or cancels an order.

#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_events::Topic;
use qip_events::event_fabric::catalogue::{Catalogue, KeyScope, Permission};
use qip_events::event_fabric::policy::QosClass;

const CATALOGUE: &str = "infrastructure/event-fabric/streams.local.json";
const FRAGMENT: &str = "infrastructure/event-fabric/probe.stream.json";
const STREAM: &str = "probe.local";
const CELL_IDENTITY: &str = "reflex:cell-local";

fn read(relative: &str) -> String {
    std::fs::read_to_string(qip_acceptance::repository_root().join(relative))
        .unwrap_or_else(|error| panic!("could not read {relative}: {error}"))
}

/// The catalogue the broker is handed when a deployment asks for the probe.
fn merged() -> Catalogue {
    let mut base: serde_json::Value = serde_json::from_str(&read(CATALOGUE)).expect("catalogue");
    let fragment: serde_json::Value = serde_json::from_str(&read(FRAGMENT)).expect("fragment");
    base["streams"]
        .as_array_mut()
        .expect("streams")
        .push(fragment["stream"].clone());
    base["grants"]
        .as_array_mut()
        .expect("grants")
        .extend(fragment["grants"].as_array().expect("grants").clone());
    Catalogue::parse(base.to_string().as_bytes()).expect("the merged catalogue parses")
}

/// Mutation: put the stream in the committed catalogue (this fails).
#[test]
fn the_committed_catalogue_holds_no_probe_stream_or_grant() {
    let committed = Catalogue::parse(read(CATALOGUE).as_bytes()).expect("the committed catalogue");
    assert!(
        !committed.streams().is_empty(),
        "premise: the committed catalogue declares streams"
    );
    assert!(
        committed.stream(STREAM).is_none(),
        "the stream is committed"
    );
    assert!(
        committed
            .grants()
            .iter()
            .all(|grant| grant.stream != STREAM),
        "a grant on the probe stream is committed"
    );
}

/// Mutation: change the fragment's class to p2_market_journal, or its retention
/// to derived_state (each fails: the first at the class, the second at the
/// archive requirement).
#[test]
fn the_probe_stream_is_archived_p3_research_and_names_the_one_locked_topic() {
    let catalogue = merged();
    let stream = catalogue
        .stream(STREAM)
        .expect("premise: the merged catalogue declares the stream");
    assert_eq!(
        stream.policy.qos_class(),
        QosClass::P3Research,
        "the probe must never ride P0, P1 or P2, whose records are evidence, nor P4, which is not archived"
    );
    assert!(
        stream.policy.archive_required(),
        "a stream whose records are not archived cannot prove the archive"
    );
    assert_eq!(
        stream.topics,
        vec![Topic::ProbeRecorded],
        "the probe stream admits more or less than its one topic"
    );
    assert_eq!(Topic::ProbeRecorded.name(), "probe.recorded");
    assert_eq!(Topic::ProbeRecorded.pclass(), Some(QosClass::P3Research));
    assert!(
        read("backend/crates/libs/qip-events/schemas.lock.json")
            .contains("\"topic\": \"probe.recorded\""),
        "the schema lock holds no row for the probe's body, so a deployed broker would refuse it"
    );
    // A segment must close within a second of the last record, so the check's
    // bounded wait is seconds and not minutes.
    assert!(
        stream.policy.seal_age_ms() <= 1_000,
        "a probe segment closes after {} ms, longer than the check's bound assumes",
        stream.policy.seal_age_ms()
    );
    // One record a minute: a quota big enough for a probe and for nothing else.
    assert!(stream.policy.byte_quota_per_producer() <= 4_096);
    assert!(stream.policy.message_quota_per_producer() <= 8);
    assert!(stream.policy.peak_bytes_per_second() <= 4_096);
}

/// Mutation: grant produce to `reflex:desk` too, or grant consume to anyone,
/// or widen the key scope to any (each fails).
#[test]
fn only_the_cells_own_identity_can_produce_to_the_probe_stream() {
    let catalogue = merged();
    let on_stream: Vec<_> = catalogue
        .grants()
        .iter()
        .filter(|grant| grant.stream == STREAM)
        .collect();
    assert!(
        !on_stream.is_empty(),
        "premise: the probe stream has grants"
    );
    let producers: Vec<_> = on_stream
        .iter()
        .filter(|grant| grant.permission == Permission::Produce)
        .collect();
    assert_eq!(
        producers.len(),
        1,
        "the probe stream has more or fewer than one producer grant: {producers:?}"
    );
    assert_eq!(producers[0].identity, CELL_IDENTITY);
    assert_eq!(producers[0].key_scope, KeyScope::OwnKey);
    assert!(
        on_stream
            .iter()
            .all(|grant| grant.permission != Permission::Consume),
        "someone can consume the probe stream, which nothing reads except through the archive"
    );
    assert!(
        on_stream
            .iter()
            .filter(|grant| grant.permission == Permission::Admin)
            .all(|grant| grant.identity == "operator"),
        "an identity other than the operator can administer the probe stream"
    );
}

/// The lock row for `probe.recorded` is the hash of the body the node writes, not
/// merely a row with the topic's name in it. The id is recomputed here from a real
/// `ProbeRecord` and the topic and version the binding names, and compared with the
/// committed row's `schema_id` and shape; a field added to the body without
/// relocking changes the recomputed id and fails here, not only in the lock suite.
///
/// Mutation, run and restored: add a field to `ProbeRecord` without relocking (this
/// fails at the id, and `event_fabric_schema_lock` fails with it); change the lock
/// row's `schema_id` by one character (this fails at the id).
#[test]
fn the_locked_probe_row_is_the_hash_of_the_body_the_node_writes() {
    use qip_contracts::probe::ProbeRecord;
    use qip_events::event_fabric::bindings::PROBE_RECORDED;
    use qip_events::event_fabric::schema_id::{SchemaId, Shape};
    let probe_nonce = qip_core::sha256_hex(&std::process::id().to_be_bytes());
    let sample = ProbeRecord::new("newyork-1", &probe_nonce).expect("a probe");
    let shape = Shape::of(&sample).expect("the body serialises");
    let computed = SchemaId::new(
        PROBE_RECORDED.topic.name(),
        PROBE_RECORDED.schema_version,
        &shape,
    );
    let lock: serde_json::Value =
        serde_json::from_str(&read("backend/crates/libs/qip-events/schemas.lock.json"))
            .expect("the lock parses");
    let rows: Vec<&serde_json::Value> = lock
        .as_array()
        .expect("the lock is a list")
        .iter()
        .filter(|row| row["topic"] == "probe.recorded")
        .collect();
    assert_eq!(rows.len(), 1, "the lock holds exactly one probe row");
    assert_eq!(
        rows[0]["schema_id"].as_str(),
        Some(computed.as_str()),
        "the lock's probe row is not the hash of the body the node writes"
    );
    assert_eq!(
        rows[0]["version"].as_u64(),
        Some(u64::from(PROBE_RECORDED.schema_version))
    );
    // Premise for the mutation above: the body has the four fields the node fills,
    // so a fifth would move the id.
    assert_eq!(
        serde_json::to_value(&sample)
            .unwrap()
            .as_object()
            .unwrap()
            .len(),
        4
    );
}

/// The fragment's entitlement is one the catalogue accepts and one that sits among
/// the committed streams' own: an internal `qip-` dataset at the `research` usage,
/// which is the least a stream can claim, shared with no committed stream. The
/// catalogue's own rule is a non-empty dataset and a usage from a closed list
/// (`Entitlement::new`); `qip-data-finder`'s licensing posture is for external
/// sources and a probe record is not one, so it is not asked here and that is
/// said and not skipped.
///
/// Mutation: rename the dataset to `probe` (this fails at the `qip-` rule); set the
/// usage to `trade` (this fails at the research rule); reuse `qip-telemetry` (this
/// fails at the sharing rule).
#[test]
fn the_probe_streams_entitlement_is_an_internal_research_dataset_of_its_own() {
    let probe = merged()
        .stream(STREAM)
        .expect("premise: the merged catalogue declares the stream")
        .policy
        .entitlement()
        .clone();
    assert_eq!(probe.dataset(), "qip-archive-probe");
    assert!(
        probe.dataset().starts_with("qip-")
            && probe
                .dataset()
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b == b'-'),
        "the dataset does not follow the committed streams' `qip-<kebab>` convention"
    );
    assert_eq!(
        probe.usage(),
        "research",
        "the probe claims more than research"
    );
    let committed = Catalogue::parse(read(CATALOGUE).as_bytes()).expect("the committed catalogue");
    assert!(
        !committed.streams().is_empty()
            && committed.streams().values().all(|stream| {
                stream.policy.entitlement().dataset().starts_with("qip-")
                    && stream.policy.entitlement().dataset() != probe.dataset()
            }),
        "a committed stream does not follow the convention, or shares the probe's dataset"
    );
}
