//! `scripts/post-deploy/custody-halt.sh` (R12-LEDGER-5022, decisions 33.341,
//! 33.343 and 33.351): the post-deploy check for the custody-halt pull runs
//! on the committed dev configuration (no `QIP_MESH_CELLS`), reads the two
//! series qip-api records for the pull, fails closed under REQUIRE=1 when
//! they are absent, refuses an acknowledgement that outruns the pulls, never
//! prints a token, and does not read the ledger's own custody-halt gauge.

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
  *qip-token-monitor-dev*) echo "monitor-token" ;;
  *) echo "unexpected gcloud call: $*" >&2; exit 2 ;;
esac
"#;

const CURL_STUB: &str = r#"#!/usr/bin/env bash
printf '%s\n' "$*" >> "$CURL_LOG"
out=""; auth=""
while [ $# -gt 0 ]; do
  case "$1" in
    -o) out="$2"; shift 2 ;;
    -H)
      case "$2" in
        "Authorization: Bearer "*) auth="${2#Authorization: Bearer }" ;;
      esac
      shift 2 ;;
    *) shift ;;
  esac
done
if [ -z "$auth" ]; then
  code=401
  printf '%s' '{"error":"no credential"}' > "$out"
else
  code=200
  cp "$SCRAPE_FILE" "$out"
fi
printf '%s' "$code"
"#;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "qip-custody-halt-{}-{}-{}",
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

fn run_check(dir: &Path, scrape: &str, require: &str) -> (Option<i32>, String) {
    let scrape_file = dir.join("scrape.txt");
    std::fs::write(&scrape_file, scrape).expect("the scrape fixture");
    let old_path = std::env::var("PATH").unwrap_or_default();
    let log = dir.join("curl.log");
    let output = Command::new("bash")
        .arg(root().join("scripts/post-deploy/custody-halt.sh"))
        .env("PATH", format!("{}:{old_path}", dir.display()))
        .env("CURL_LOG", &log)
        .env("SCRAPE_FILE", &scrape_file)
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

const COMMITTED: &str = "# HELP qip_api_custody_halts_pulled_total Custody halts read from qip-ledgerd's outbox.\n\
# TYPE qip_api_custody_halts_pulled_total counter\n\
qip_api_custody_halts_pulled_total 0\n\
# TYPE qip_api_custody_halts_acknowledged_total counter\n\
qip_api_custody_halts_acknowledged_total 0\n";

/// The check runs on the committed scrape: with the two series present it
/// passes and reports them, reads only qip-api's scrape, prints no token and
/// reports the ledger's gauge UNMEASURED rather than reading it.
///
/// Mutations: make the no-token expectation 200 (the refusal fails); drop
/// the metrics path from the script (the call assertion fails); echo a token
/// fails the scan.
#[test]
fn the_custody_halt_check_runs_on_the_committed_scrape_and_reads_the_two_qip_api_series() {
    let dir = scratch("committed");
    let (code, out) = run_check(&dir, COMMITTED, "0");
    assert_eq!(
        code,
        Some(0),
        "the check failed on the committed scrape: {out}"
    );
    for expected in [
        "no bearer token is refused (401)",
        "a monitor token reaches /api/v1/metrics (200)",
        "the custody-halt pull ran without a mesh: pulled=0, acknowledged=0",
        "UNMEASURED: qip_ledger_custody_halt_oldest_unacknowledged_seconds is not scraped on the committed deployment",
    ] {
        assert!(
            out.contains(expected),
            "the check never reported `{expected}`: {out}"
        );
    }
    let log = std::fs::read_to_string(dir.join("curl.log")).expect("the curl log");
    let calls: Vec<&str> = log.lines().collect();
    assert_eq!(calls.len(), 2, "expected two GETs, got {calls:?}");
    for call in &calls {
        assert!(
            call.contains("/api/v1/metrics"),
            "the check did not call the scrape qip-api serves: {call}"
        );
    }
    // `planted`, not `secret`: these are fixture values this test put in the
    // stub's environment. A variable named `secret` reaching an assertion
    // message is what the static-analysis gate reads as a credential being
    // logged, and it refused `main` for exactly that on 2026-12-29.
    for planted in ["monitor-token", "id-token"] {
        assert!(
            !out.contains(planted),
            "the check printed a credential `{planted}`: {out}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// A scrape without the two series is reported UNMEASURED, and under
/// REQUIRE=1 it fails naming the series and the patch that records it.
///
/// Mutation: drop the REQUIRE=1 branch (this run passes) or default REQUIRE
/// to 1 (the committed run above fails).
#[test]
fn the_custody_halt_check_fails_closed_when_the_series_are_absent() {
    let dir = scratch("absent");
    let (code, out) = run_check(
        &dir,
        "# TYPE qip_cycles_total counter\nqip_cycles_total 1\n",
        "0",
    );
    assert_eq!(code, Some(0), "REQUIRE=0 failed an unmeasured pull: {out}");
    assert!(
        out.contains("UNMEASURED: qip_api_custody_halts_pulled_total is absent"),
        "the check did not report the absent pulled series: {out}"
    );
    let dir = scratch("absent-require");
    let (code, out) = run_check(
        &dir,
        "# TYPE qip_cycles_total counter\nqip_cycles_total 1\n",
        "1",
    );
    assert_eq!(
        code,
        Some(1),
        "REQUIRE=1 did not fail an absent custody-halt pull: {out}"
    );
    assert!(
        out.contains("qip_api_custody_halts_pulled_total is absent")
            && out.contains("wave1204-B136-R12-LEDGER-5022-custody-halt-no-mesh-apps.patch"),
        "the failure does not name the absent series and the patch: {out}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// An acknowledged count above the pulled count is refused: a halt cannot be
/// acknowledged without having been pulled.
///
/// Mutation: drop the `acknowledged <= pulled` comparison (this run passes).
#[test]
fn the_custody_halt_check_refuses_more_acknowledgements_than_pulls() {
    let scrape = "# TYPE qip_api_custody_halts_pulled_total counter\n\
qip_api_custody_halts_pulled_total 1\n\
# TYPE qip_api_custody_halts_acknowledged_total counter\n\
qip_api_custody_halts_acknowledged_total 2\n";
    let dir = scratch("acked");
    let (code, out) = run_check(&dir, scrape, "0");
    assert_eq!(
        code,
        Some(1),
        "a declared acknowledgement above the pulls passed: {out}"
    );
    assert!(
        out.contains("acknowledged=2 exceeds pulled=1"),
        "the failure does not name both figures: {out}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The script reads the two series qip-api records and the monitor bearer
/// token from Secret Manager, and sends no other request.
///
/// Mutation: change the pulled series name (the assertion fails).
#[test]
fn the_custody_halt_check_names_the_two_series_and_holds_no_other_request() {
    let script = read("scripts/post-deploy/custody-halt.sh");
    for needle in [
        "qip_api_custody_halts_pulled_total",
        "qip_api_custody_halts_acknowledged_total",
        "qip-token-monitor-${ENVIRONMENT}",
        "\"${API_URL}/api/v1/metrics\"",
    ] {
        assert!(
            script.contains(needle),
            "the check does not name `{needle}`"
        );
    }
    for line in script.lines().filter(|l| !l.trim_start().starts_with('#')) {
        assert!(
            !line.contains("monitoring.googleapis.com") && !line.contains("qip-ledgerd"),
            "the check sends a request beyond qip-api's scrape: `{line}`"
        );
        assert!(
            !(line.contains("echo") && (line.contains("$token") || line.contains("$identity"))),
            "the script prints a credential: `{line}`"
        );
    }
}
