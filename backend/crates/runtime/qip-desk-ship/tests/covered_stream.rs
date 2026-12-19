//! Decision 33.430 (R12-LEDGER-5018): the desk shipper does not start bound to
//! a stream its grant does not cover. Both directions, against the committed
//! catalogue and the desk-operations fragment merged the way `fabric.tf`
//! merges it, so the test reads the same files an operator's flag would.
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_desk_ship::refuse_uncovered_stream;
use qip_events::event_fabric::bindings::{DESK_OPERATIONS_STREAM, REFLEX_OUTCOMES_STREAM};
use qip_events::event_fabric::catalogue::Catalogue;

fn read(relative: &str) -> String {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../");
    std::fs::read_to_string(root.join(relative)).unwrap_or_else(|e| panic!("{relative}: {e}"))
}

fn committed() -> Catalogue {
    Catalogue::parse(read("infrastructure/event-fabric/streams.local.json").as_bytes()).unwrap()
}

fn with_desk_stream() -> Catalogue {
    let mut base: serde_json::Value =
        serde_json::from_str(&read("infrastructure/event-fabric/streams.local.json")).unwrap();
    let fragment: serde_json::Value = serde_json::from_str(&read(
        "infrastructure/event-fabric/desk-operations.stream.json",
    ))
    .unwrap();
    base["streams"]
        .as_array_mut()
        .unwrap()
        .push(fragment["stream"].clone());
    base["grants"]
        .as_array_mut()
        .unwrap()
        .extend(fragment["grants"].as_array().unwrap().clone());
    Catalogue::parse(base.to_string().as_bytes()).unwrap()
}

/// Mutation: make `refuse_uncovered_stream` return `Ok(())` first and the three
/// refusals below fail; drop the `Permission::Produce` test and the consume
/// grant on the outcomes stream admits an identity it must not.
#[test]
fn a_shipper_starts_on_a_stream_its_produce_grant_covers_and_not_otherwise() {
    // Covered: the desk's existing identity on the outcomes stream.
    refuse_uncovered_stream(&committed(), "reflex:desk-deep", REFLEX_OUTCOMES_STREAM)
        .expect("a grant present covers the stream it names");
    // Covered once the flag merges the fragment in.
    refuse_uncovered_stream(
        &with_desk_stream(),
        "desk-operations",
        DESK_OPERATIONS_STREAM,
    )
    .expect("the desk-operations identity covers its own stream");

    // Flag off: the committed catalogue declares no such stream.
    let absent = refuse_uncovered_stream(&committed(), "desk-operations", DESK_OPERATIONS_STREAM)
        .expect_err("a stream the catalogue does not declare was admitted");
    assert!(
        absent.message().contains("declares no such stream"),
        "{}",
        absent.message()
    );
    // Flag on but a different identity: declared, not granted.
    let ungranted = refuse_uncovered_stream(
        &with_desk_stream(),
        "reflex:desk-deep",
        DESK_OPERATIONS_STREAM,
    )
    .expect_err("an identity with no grant on the stream was admitted");
    assert!(
        ungranted.message().contains("holds no produce grant"),
        "{}",
        ungranted.message()
    );
    // A consume grant is not a produce grant: the ledger reads the outcomes
    // stream and must not be admitted as a shipper to it.
    let consumer = refuse_uncovered_stream(&committed(), "ledger", REFLEX_OUTCOMES_STREAM)
        .expect_err("a consume grant admitted a shipper");
    assert!(
        consumer.message().contains("holds no produce grant"),
        "{}",
        consumer.message()
    );
}
