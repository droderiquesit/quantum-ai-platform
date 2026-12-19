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
    for identity in ["desk-operations-fastbrain", "desk-operations-deepbrain"] {
        refuse_uncovered_stream(&with_desk_stream(), identity, DESK_OPERATIONS_STREAM)
            .expect("each shipping service's identity covers its own stream");
    }

    // Flag off: the committed catalogue declares no such stream.
    let absent = refuse_uncovered_stream(
        &committed(),
        "desk-operations-fastbrain",
        DESK_OPERATIONS_STREAM,
    )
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

// --- the production caller: `build` (decision 33.438) --------------------------

const TOKEN: &str = "fixture-token-for-the-desk-shipper-0000000000000000";

/// `build` over a lookup: a local deployment on a plaintext link at a port
/// nothing listens on (the producer is built, not connected).
fn build_with(chain: &str, catalogue: Option<&str>) -> qip_core::error::Result<bool> {
    build_at("http://127.0.0.1:9", chain, catalogue)
}

fn build_at(url: &str, chain: &str, catalogue: Option<&str>) -> qip_core::error::Result<bool> {
    let catalogue_path = catalogue.map(str::to_string);
    let url = url.to_string();
    let lookup = move |name: &str| -> Option<String> {
        match name {
            "QIP_FABRIC_URL" => Some(url.clone()),
            "QIP_FABRIC_TOKEN" => Some(TOKEN.to_string()),
            "QIP_TLS_MODE" => Some("plaintext".to_string()),
            "QIP_DESK_SHIP_CATALOGUE_PATH" => catalogue_path.clone(),
            _ => None,
        }
    };
    let clock: std::sync::Arc<dyn qip_core::Clock> = std::sync::Arc::new(qip_core::SystemClock);
    qip_desk_ship::build(
        "qip-test",
        chain,
        qip_core::deployment::Deployment::Local,
        &clock,
        &lookup,
    )
    .map(|(shipper, _)| format!("{shipper:?}").contains("Shipping"))
}

fn committed_path() -> String {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../../infrastructure/event-fabric/streams.local.json")
        .display()
        .to_string()
}

/// `build` is what the composition roots call, so the refusal is tested
/// through it. Mutation: pass `None` to `shipper_checked` in `build` and the
/// refusal arms below start succeeding; make `read_catalogue` ignore a path it
/// cannot read and the unreadable arm does.
#[test]
fn build_refuses_a_shipper_its_catalogue_does_not_cover_and_starts_one_it_does() {
    let path = committed_path();
    // Decision 33.449: a fabric URL with no catalogue named is refused, naming
    // the variable, whether it is unset or blank.
    for unnamed in [None, Some(""), Some("   ")] {
        let refusal = build_with("desk-deep", unnamed)
            .expect_err("a shipper with a fabric URL and no catalogue started");
        assert!(
            refusal.message().contains("QIP_DESK_SHIP_CATALOGUE_PATH"),
            "{}",
            refusal.message()
        );
    }
    // A blank catalogue path is "not named", and says so: it must not fall
    // through to a failed read of a path made of spaces.
    let blank = build_with("desk-deep", Some("   ")).expect_err("a blank path was accepted");
    assert!(
        !blank.message().contains("cannot be read"),
        "a whitespace-only path was read as a file: {}",
        blank.message()
    );
    // A blank fabric URL is an unset one: nothing ships, and no catalogue is
    // asked for, rather than an endpoint made of spaces being parsed.
    assert!(
        !build_at("   ", "desk-deep", None).expect("a blank URL is not an error"),
        "a blank fabric URL shipped"
    );
    // With no fabric URL nothing ships and no catalogue is needed.
    let clock: std::sync::Arc<dyn qip_core::Clock> = std::sync::Arc::new(qip_core::SystemClock);
    let (unshipped, _) = qip_desk_ship::build(
        "qip-test",
        "desk-deep",
        qip_core::deployment::Deployment::Local,
        &clock,
        &|_: &str| None,
    )
    .expect("no fabric URL is not an error");
    assert!(
        !format!("{unshipped:?}").contains("Shipping"),
        "a shipper with no fabric URL is shipping"
    );
    // Covered: the committed catalogue grants reflex:desk-deep produce.
    assert!(build_with("desk-deep", Some(&path)).expect("a covered shipper starts"));
    // Not covered: a chain whose identity has no grant on the stream.
    let refusal =
        build_with("desk-nobody", Some(&path)).expect_err("a shipper with no grant started");
    assert!(
        refusal.message().contains("holds no produce grant"),
        "{}",
        refusal.message()
    );
    // A catalogue that cannot be read is a check that did not run.
    let unreadable = build_with("desk-deep", Some("/nonexistent/streams.json"))
        .expect_err("an unreadable catalogue was ignored");
    assert!(
        unreadable.message().contains("cannot be read"),
        "{}",
        unreadable.message()
    );
}
