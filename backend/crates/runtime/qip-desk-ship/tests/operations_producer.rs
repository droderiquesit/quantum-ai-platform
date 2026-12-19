//! R12-LEDGER-5018 (decisions 33.473, 33.476): when the catalogue declares the
//! desk-operations stream the shipper's ledger operations leave the outcomes
//! stream for it, and it refuses to start unless the catalogue grants the
//! service's own `desk-operations-<service>` identity produce there. When the
//! catalogue does not declare the stream nothing changes, which is every
//! environment while the flag is off.
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_desk_ship::{build, operations_identity};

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

fn start(workload: &str, catalogue: &str) -> qip_core::error::Result<String> {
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
        workload,
        "desk-deep",
        qip_core::deployment::Deployment::Local,
        &clock,
        &lookup,
    )
    .map(|(shipper, _)| format!("{shipper:?}"))
}

#[test]
fn a_service_is_named_after_its_binary_in_the_grants_it_needs() {
    assert_eq!(
        operations_identity("qip-fastbrain"),
        "desk-operations-fastbrain"
    );
    assert_eq!(
        operations_identity("qip-deepbrain"),
        "desk-operations-deepbrain"
    );
}

/// Mutation: make `shipper_checked_for` ignore the workload (`None`) and the
/// operations route is never built, so the first assertion fails; skip the
/// `refuse_uncovered_stream` call for the operations identity and the
/// uncovered service starts, so the second fails.
#[test]
fn a_shipper_whose_catalogue_declares_the_operations_stream_ships_them_there_or_does_not_start() {
    let merged = merged_catalogue_path("merged");
    let covered = start("qip-fastbrain", &merged).expect("a covered service starts");
    assert!(
        covered.contains("OperationsRoute"),
        "the operations are not on a producer of their own: {covered}"
    );
    let deep = start("qip-deepbrain", &merged).expect("the other shipping service starts");
    assert!(deep.contains("OperationsRoute"));
    let refusal = start("qip-api", &merged)
        .expect_err("a service with no grant on the operations stream started");
    assert!(
        refusal.message().contains("desk-operations-api")
            && refusal.message().contains("holds no produce grant"),
        "{}",
        refusal.message()
    );
}

/// Mutation: build the operations producer whenever a workload is given, not
/// only when the catalogue declares the stream, and this fails.
#[test]
fn a_catalogue_without_the_operations_stream_leaves_them_on_the_outcomes_stream() {
    let plain = start("qip-fastbrain", &committed_path()).expect("the committed catalogue starts");
    assert!(
        !plain.contains("OperationsRoute"),
        "an operations producer was built for a stream nobody declared: {plain}"
    );
}
