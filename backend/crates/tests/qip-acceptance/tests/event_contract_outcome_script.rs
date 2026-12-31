//! `scripts/post-deploy/event-contract-outcome.sh` (R12-COVERAGE-5104,
//! decision 33.345): the post-deploy check for the event-outcome route runs
//! against the deployed API and reports what the committed configuration
//! cannot yet measure.
//!
//! The check must call the route qip-api serves, expect the refusals a
//! standing operator actually reaches (viewer 403, declared_by body 400,
//! undated body 400, attested-person 403), and state UNMEASURED for the
//! journaled settlement until an attested operator and a committed event
//! contract exist. It must never print a token.

#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../..")
}

fn read(relative: &str) -> String {
    std::fs::read_to_string(root().join(relative))
        .unwrap_or_else(|error| panic!("{relative}: {error}"))
}

fn write_executable(path: &Path, body: &str) {
    std::fs::write(path, body).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
}

const GCLOUD_STUB: &str = r#"#!/usr/bin/env bash
case "$*" in
  *print-identity-token*) echo "id-token" ;;
  *qip-token-operator-dev*) echo "operator-token" ;;
  *qip-token-viewer-dev*) echo "viewer-token" ;;
  *) echo "unexpected gcloud call: $*" >&2; exit 2 ;;
esac
"#;

const CURL_STUB: &str = r#"#!/usr/bin/env bash
printf '%s\n' "$*" >> "$CURL_LOG"
out=""; token=""; body=""
while [ $# -gt 0 ]; do
  case "$1" in
    -o) out="$2"; shift 2 ;;
    -H)
      case "$2" in
        "Authorization: Bearer "*) token="${2#Authorization: Bearer }" ;;
      esac
      shift 2 ;;
    --data) body="$2"; shift 2 ;;
    *) shift ;;
  esac
done
case "$token" in
  viewer-token) code=403; msg='{"error":"this operation requires the operator role"}' ;;
  operator-token)
    case "$body" in
      *declared_by*) code=400; msg='{"error":"an outcome declaration is {\"occurred\": bool, \"outcome_at\": unix seconds} and nothing else"}' ;;
      *outcome_at*) code=403; msg='{"error":"declaring an event outcome needs evidence that a person authenticated within the last fifteen minutes"}' ;;
      *) code=400; msg='{"error":"missing field outcome_at"}' ;;
    esac ;;
  *) code=401; msg='{"error":"no credential"}' ;;
esac
printf '%s' "$msg" > "$out"
printf '%s' "$code"
"#;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "qip-event-outcome-{}-{}-{}",
        tag,
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a scratch directory");
    write_executable(&dir.join("gcloud"), GCLOUD_STUB);
    write_executable(&dir.join("curl"), CURL_STUB);
    dir
}

fn run_check(dir: &Path, require: &str) -> (Option<i32>, String) {
    let old_path = std::env::var("PATH").unwrap_or_default();
    let log = dir.join("curl.log");
    let output = Command::new("bash")
        .arg(root().join("scripts/post-deploy/event-contract-outcome.sh"))
        .env("PATH", format!("{}:{old_path}", dir.display()))
        .env("CURL_LOG", &log)
        .env("API_URL", "https://api.example.test")
        .env("PROJECT", "proj-dev")
        .env("ENVIRONMENT", "dev")
        .env("REQUIRE", require)
        .output()
        .expect("bash runs");
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&output.stderr));
    (output.status.code(), text)
}

/// The check runs on the committed configuration: every reachable refusal is
/// read from the deployed API's answer, the settlement is reported UNMEASURED
/// rather than assumed, and no token is printed.
///
/// Mutations: make the viewer expectation 200 (the viewer refusal fails the
/// test); drop the admitted expectations fails; echo a token fails the scan.
#[test]
fn the_event_contract_outcome_check_runs_on_the_committed_configuration_and_reports_settlement_unmeasured()
 {
    let dir = scratch("committed");
    let (code, out) = run_check(&dir, "0");
    assert_eq!(
        code,
        Some(0),
        "the check failed on the committed answers: {out}"
    );
    for expected in [
        "a viewer token is refused below operator (403)",
        "a body naming a declarer is refused (400)",
        "an undated body is refused (400)",
        "a well-formed operator body is refused for want of an attested person (403, ADR 0065)",
        "UNMEASURED: the journaled EventContractSettled check",
    ] {
        assert!(
            out.contains(expected),
            "the check never reported `{expected}`: {out}"
        );
    }
    let log = std::fs::read_to_string(dir.join("curl.log")).expect("the curl log");
    let calls: Vec<&str> = log.lines().collect();
    assert_eq!(calls.len(), 4, "expected four POSTs, got {calls:?}");
    for call in &calls {
        assert!(
            call.contains("/api/v1/event-contracts/obj-EVT/outcomes"),
            "the check did not call the route qip-api serves: {call}"
        );
    }
    assert!(
        calls
            .iter()
            .any(|call| call.contains(r#""declared_by":"mallory""#)),
        "the check never sent the body naming a declarer: {calls:?}"
    );
    // `planted`, not `secret`: these are fixture values this test put in the
    // stub's environment. A variable named `secret` reaching an assertion
    // message is what the static-analysis gate reads as a credential being
    // logged, and it refused `main` for exactly that on 2026-12-29.
    for planted in ["operator-token", "viewer-token", "id-token"] {
        assert!(
            !out.contains(planted),
            "the check printed a credential `{planted}`: {out}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Under REQUIRE=1 the unmeasured settlement fails the check and names both
/// reasons it cannot be measured on the committed configuration.
///
/// Mutation: set REQUIRE default to 1 (the committed run fails) or drop the
/// failure branch (this run passes).
#[test]
fn the_event_contract_outcome_check_fails_under_require_while_settlement_is_unmeasured() {
    let dir = scratch("require");
    let (code, out) = run_check(&dir, "1");
    assert_eq!(
        code,
        Some(1),
        "REQUIRE=1 did not fail an unmeasured settlement: {out}"
    );
    assert!(
        out.contains("settlement is unmeasured")
            && out.contains("ADR 0065")
            && out.contains("ADR 0155 decision 19"),
        "the failure does not name the two reasons: {out}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The release step names the patch, its cost ceiling, its row and the
/// post-deploy check, and the script sends the route's own path and body.
///
/// Mutation: remove the script name from the release step (the assertion
/// fails); change the route path in the script (the path assertion fails).
#[test]
fn the_release_step_names_the_event_outcome_patch_ceiling_and_post_deploy_check() {
    let step = read("docs/archive/blueprint/lanes/wave1210-release-step.md");
    for needle in [
        "### R12-COVERAGE-5104",
        "docs/blueprint/lanes/wave1204-B28-R12-COVERAGE-5104-api-route.patch",
        "Cost ceiling: none",
        "scripts/post-deploy/event-contract-outcome.sh",
        "fixture-only",
    ] {
        assert!(
            step.contains(needle),
            "the release step does not name `{needle}`"
        );
    }
    let script = read("scripts/post-deploy/event-contract-outcome.sh");
    assert!(
        script.contains(r#""${API_URL}/api/v1/event-contracts/${CONTRACT}/outcomes""#),
        "the script does not call the route qip-api serves"
    );
    assert!(
        script.contains(r#""declared_by":"mallory""#) && script.contains(r#""occurred":true}"#),
        "the script does not send the declared_by and undated bodies"
    );
    for line in script.lines().filter(|l| !l.trim_start().starts_with('#')) {
        assert!(
            !(line.contains("echo")
                && (line.contains("$operator_token")
                    || line.contains("$viewer_token")
                    || line.contains("$identity"))),
            "the script prints a credential: `{line}`"
        );
    }
}
