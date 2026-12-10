//! ADR 0155 section 23's third call site at the node (R12-GOV-6118): the
//! venues and products a node is configured with are admitted against the
//! committed paper eligibility register before the cell exists.
//!
//! The first group tests the admission as a function of the register. The
//! second starts the real binary, because `qip_edge_node::eligibility::admit`
//! that `main` never calls would pass every test in the first group while a
//! node enabled whatever `QIP_VENUES` named — the way `admit_enablement`
//! itself sat uncalled until this file.

#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_contracts::venue::VenueId;
use qip_core::deployment::Deployment;
use qip_core::time::Timestamp;
use qip_edge_node::eligibility::{PAPER_JURISDICTION, Source, admit, parse, products, source};
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

/// 2026-12-10T00:00:00Z: inside the seed's grant, which runs from
/// 2026-10-19 to 2027-10-19.
const DURING: i64 = 1_796_860_800;
/// 2027-10-19T00:00:00Z: the instant the seed's grants lapse, which is
/// already expired (`at >= expires_at`).
const LAPSED: i64 = 1_823_904_000;

fn at(secs: i64) -> Timestamp {
    Timestamp::from_secs(secs)
}

fn seed_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../../data/datasets/paper-eligibility.json")
}

fn seed() -> String {
    std::fs::read_to_string(seed_path()).expect("the committed seed is readable")
}

fn venues(names: &[&str]) -> Vec<VenueId> {
    names.iter().map(|name| VenueId::new(*name)).collect()
}

#[test]
fn the_committed_seed_admits_the_venues_it_names_in_the_paper_jurisdiction() {
    // Premise: the seed parses to a register that holds something, and it
    // names the paper jurisdiction, so an empty or foreign seed cannot make
    // the assertions below vacuous.
    let register = parse(&seed()).expect("the committed seed parses");
    assert!(!register.is_empty(), "premise: the seed holds no record");
    assert_eq!(PAPER_JURISDICTION, "paper");
    admit(
        &register,
        &venues(&["XLON", "XNYS", "XPAR"]),
        &[],
        at(DURING),
    )
    .expect("the seed admits its own venues");
}

#[test]
fn a_venue_nobody_recorded_is_refused_by_name_and_a_recorded_one_beside_it_does_not_save_it() {
    let register = parse(&seed()).expect("the committed seed parses");
    admit(&register, &venues(&["XLON"]), &[], at(DURING)).expect("premise: XLON is recorded");
    let error = admit(&register, &venues(&["XLON", "NOWHERE"]), &[], at(DURING))
        .expect_err("an unrecorded venue must refuse the node");
    assert!(
        error.message().contains("NOWHERE"),
        "the refusal does not name the venue: {}",
        error.message()
    );
}

#[test]
fn a_venue_whose_grant_has_lapsed_is_refused_at_the_instant_it_lapses_and_not_before() {
    let register = parse(&seed()).expect("the committed seed parses");
    admit(&register, &venues(&["XLON"]), &[], at(LAPSED - 1))
        .expect("premise: the grant holds one second before it lapses");
    let error = admit(&register, &venues(&["XLON"]), &[], at(LAPSED))
        .expect_err("a lapsed grant must refuse the node");
    assert!(error.message().contains("expired"), "{}", error.message());
}

#[test]
fn a_revoked_venue_is_refused_with_the_reason_it_was_withdrawn() {
    let mut records: Vec<serde_json::Value> =
        serde_json::from_str(&seed()).expect("the seed is a list");
    let target = records
        .iter_mut()
        .find(|record| record["subject"]["id"] == "XLON")
        .expect("premise: the seed records XLON");
    target["revoked"] = serde_json::Value::String("sanctions review".to_string());
    let register = parse(&serde_json::to_string(&records).unwrap()).expect("still parses");
    let error = admit(&register, &venues(&["XLON"]), &[], at(DURING))
        .expect_err("a revoked venue must refuse the node");
    assert!(
        error.message().contains("sanctions review"),
        "{}",
        error.message()
    );
}

#[test]
fn a_product_the_register_has_never_recorded_refuses_a_venue_that_is_itself_recorded() {
    let register = parse(&seed()).expect("the committed seed parses");
    admit(
        &register,
        &venues(&["XLON"]),
        &["equity".to_string()],
        at(DURING),
    )
    .expect("premise: XLON may trade equity");
    let error = admit(
        &register,
        &venues(&["XLON"]),
        &["unrecorded-product".to_string()],
        at(DURING),
    )
    .expect_err("an unrecorded product must refuse the node");
    assert!(
        error.message().contains("unrecorded-product"),
        "{}",
        error.message()
    );
}

#[test]
fn an_empty_or_malformed_register_document_is_refused_rather_than_read_as_nothing_recorded() {
    assert!(parse("[]").is_err(), "an empty list was accepted");
    assert!(parse("{}").is_err(), "a non-list was accepted");
    assert!(parse("not json").is_err(), "garbage was accepted");
}

#[test]
fn an_unset_register_path_stops_every_deployment_but_local_and_a_blank_one_counts_as_unset() {
    for deployment in [
        Deployment::Dev,
        Deployment::Test,
        Deployment::Stage,
        Deployment::Prod,
    ] {
        let error = source(&deployment, None).expect_err("a deployed node needs a register");
        assert!(
            error.message().contains("QIP_ELIGIBILITY_PATH"),
            "{}",
            error.message()
        );
        assert!(
            source(&deployment, Some("   ")).is_err(),
            "blank was accepted"
        );
        assert_eq!(
            source(
                &deployment,
                Some("/etc/qip/eligibility/paper-eligibility.json")
            )
            .unwrap(),
            Source::Document("/etc/qip/eligibility/paper-eligibility.json".to_string())
        );
    }
    assert_eq!(
        source(&Deployment::Local, None).unwrap(),
        Source::LocalUnchecked
    );
}

#[test]
fn a_blank_entry_in_the_product_list_is_refused_and_not_dropped() {
    assert_eq!(products(None).unwrap(), Vec::<String>::new());
    assert_eq!(
        products(Some("equity, bond")).unwrap(),
        vec!["equity".to_string(), "bond".to_string()]
    );
    assert!(products(Some("equity,,bond")).is_err());
}

// --- the binary --------------------------------------------------------------

const EX_CONFIG: i32 = 78;

fn node(test: &str, venues: &str) -> Command {
    let dir = std::env::temp_dir().join(format!(
        "qip-edge-node-eligibility-{}-{test}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a scratch directory");
    let key = dir.join("capital-envelope-key");
    std::fs::write(&key, "a-cell-envelope-key-for-tests").expect("a key file");
    let journal = dir.join("journal");
    std::fs::create_dir_all(&journal).expect("a journal directory");
    let mut command = Command::new(env!("CARGO_BIN_EXE_qip-edge-node"));
    command
        .env_clear()
        .env("QIP_CELL_ID", "london-1")
        .env("QIP_CELL_REGION", "europe-west2")
        .env("QIP_DEPLOYMENT", "local")
        .env("QIP_VENUES", venues)
        .env("QIP_REGION_ALLOCATION", "1000000")
        .env("QIP_CAPITAL_ENVELOPE_KEY_FILE", &key)
        .env("QIP_STORAGE_TARGET", "engine")
        .env("QIP_STORAGE_ROOT", &journal)
        .env("QIP_HEALTH_PORT", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    command
}

/// Run to exit, killing a node that accepted the configuration and serves on.
fn run_to_refusal(mut command: Command) -> (Option<i32>, String) {
    let mut child = command.spawn().expect("the binary starts");
    let deadline = std::time::Instant::now() + Duration::from_secs(20);
    loop {
        match child.try_wait().expect("pollable") {
            Some(_) => break,
            None if std::time::Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return (None, "still running after twenty seconds".to_string());
            }
            None => std::thread::sleep(Duration::from_millis(20)),
        }
    }
    let output = child.wait_with_output().expect("an exit");
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

/// Start a node that is expected to run, read its standard error until
/// `wanted` appears, then stop it.
fn stderr_until(mut command: Command, wanted: &str) -> Vec<String> {
    let mut child = command.spawn().expect("the binary starts");
    let stderr = child.stderr.take().expect("piped");
    let (send, receive) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
            if send.send(line).is_err() {
                break;
            }
        }
    });
    let mut lines = Vec::new();
    while let Ok(line) = receive.recv_timeout(Duration::from_secs(30)) {
        let found = line.contains(wanted);
        lines.push(line);
        if found {
            break;
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    lines
}

#[test]
fn the_binary_refuses_a_venue_the_register_does_not_record_and_starts_on_one_it_does() {
    // Premise, the positive half: the same environment with a recorded venue
    // starts and says what it admitted, so the refusal below is about the
    // venue and not about a fixture the binary would refuse anyway.
    let mut ok = node("recorded", "XLON");
    ok.env("QIP_ELIGIBILITY_PATH", seed_path());
    let lines = stderr_until(ok, "eligibility:");
    let said = lines
        .iter()
        .find(|line| line.contains("eligibility:"))
        .unwrap_or_else(|| panic!("the node never reported its eligibility check: {lines:#?}"));
    assert!(
        said.contains("admitted") && said.contains("1 venue"),
        "{said}"
    );

    let mut bad = node("unrecorded", "NOWHERE");
    bad.env("QIP_ELIGIBILITY_PATH", seed_path());
    let (code, stderr) = run_to_refusal(bad);
    assert_eq!(code, Some(EX_CONFIG), "{stderr}");
    assert!(
        stderr.contains("NOWHERE") && stderr.contains("not eligible"),
        "{stderr}"
    );
}

#[test]
fn the_binary_refuses_a_register_path_it_cannot_read_and_a_deployed_node_with_no_path_at_all() {
    let mut missing = node("unreadable", "XLON");
    missing.env(
        "QIP_ELIGIBILITY_PATH",
        "/nonexistent/paper-eligibility.json",
    );
    let (code, stderr) = run_to_refusal(missing);
    assert_eq!(code, Some(EX_CONFIG), "{stderr}");
    assert!(stderr.contains("QIP_ELIGIBILITY_PATH"), "{stderr}");

    let mut dev = node("dev-no-path", "XLON");
    dev.env("QIP_DEPLOYMENT", "dev")
        .env("QIP_NODE_ROLE", "unpaired");
    let (code, stderr) = run_to_refusal(dev);
    assert_eq!(code, Some(EX_CONFIG), "{stderr}");
    assert!(
        stderr.contains("QIP_ELIGIBILITY_PATH must name the eligibility register"),
        "{stderr}"
    );
}

#[test]
fn a_local_node_with_no_register_starts_and_says_it_checked_nothing() {
    let lines = stderr_until(node("local-unchecked", "CX"), "eligibility:");
    assert!(
        lines
            .iter()
            .any(|line| line.contains("eligibility: UNCHECKED")),
        "a local node that checked nothing did not say so: {lines:#?}"
    );
}
