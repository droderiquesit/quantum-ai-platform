//! R12-LEDGER-5018 (decisions 33.473, 33.476): when the catalogue declares the
//! desk-operations stream the shipper's ledger operations leave the outcomes
//! stream for it, and it refuses to start unless the catalogue grants the
//! identity it already holds on the outcomes stream (`reflex:<chain>`, decision
//! 33.491) produce there. When the
//! catalogue does not declare the stream nothing changes, which is every
//! environment while the flag is off.
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_desk_ship::build;

const TOKEN: &str = "fixture-token-for-the-operations-test-0000000000";

fn read(relative: &str) -> String {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../");
    std::fs::read_to_string(root.join(relative)).unwrap_or_else(|e| panic!("{relative}: {e}"))
}

/// The committed catalogue with the desk-operations fragment merged the way
/// `fabric.tf` merges it, written to a file `build` can be pointed at.
fn merged_catalogue_path(label: &str) -> String {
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
        .extend(fragment["grants"].as_array().unwrap().iter().cloned());
    let path = std::env::temp_dir().join(format!(
        "qip-desk-ship-operations-{label}-{}.json",
        std::process::id()
    ));
    std::fs::write(&path, base.to_string()).unwrap();
    path.display().to_string()
}

fn committed_path() -> String {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../../infrastructure/event-fabric/streams.local.json")
        .display()
        .to_string()
}

fn start(chain: &str, catalogue: &str) -> qip_core::error::Result<String> {
    let catalogue = catalogue.to_string();
    let lookup = move |name: &str| -> Option<String> {
        match name {
            "QIP_FABRIC_URL" => Some("http://127.0.0.1:9".to_string()),
            "QIP_FABRIC_TOKEN" => Some(TOKEN.to_string()),
            "QIP_TLS_MODE" => Some("plaintext".to_string()),
            "QIP_DESK_SHIP_CATALOGUE_PATH" => Some(catalogue.clone()),
            _ => None,
        }
    };
    let clock: std::sync::Arc<dyn qip_core::Clock> = std::sync::Arc::new(qip_core::SystemClock);
    build(
        "qip-test",
        chain,
        qip_core::deployment::Deployment::Local,
        &clock,
        &lookup,
    )
    .map(|(shipper, _)| format!("{shipper:?}"))
}

/// Mutation: skip the operations arm of `shipper_checked` (never build the
/// second producer) and the first assertion fails; skip the
/// `refuse_uncovered_stream` call for the operations stream and the uncovered
/// chain starts, so the last fails.
#[test]
fn a_shipper_whose_catalogue_declares_the_operations_stream_ships_them_there_or_does_not_start() {
    let merged = merged_catalogue_path("merged");
    for chain in ["desk", "desk-deep"] {
        let covered = start(chain, &merged).expect("a covered chain starts");
        assert!(
            covered.contains("OperationsRoute"),
            "{chain}: the operations are not on a producer of their own: {covered}"
        );
    }
    // `desk-api` holds produce on the outcomes stream and not here.
    let refusal = start("desk-api", &merged)
        .expect_err("a chain with no grant on the operations stream started");
    assert!(
        refusal.message().contains("reflex:desk-api")
            && refusal.message().contains("holds no produce grant"),
        "{}",
        refusal.message()
    );
}

/// Mutation: build the operations producer whenever a workload is given, not
/// only when the catalogue declares the stream, and this fails.
#[test]
fn a_catalogue_without_the_operations_stream_leaves_them_on_the_outcomes_stream() {
    let plain = start("desk", &committed_path()).expect("the committed catalogue starts");
    assert!(
        !plain.contains("OperationsRoute"),
        "an operations producer was built for a stream nobody declared: {plain}"
    );
}
