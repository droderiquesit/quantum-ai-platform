//! The committed commands for decision 33.343's release (R12-FABRIC-10077):
//! the one that generates a cell's mesh token and its hash line, and the
//! read-only check that is the decision's release proof.
//!
//! Both are shell, and a release act nobody ran is a claim nobody checked, so
//! each runs here against stand-ins for the tools that would reach a cloud
//! project (`openssl`, `curl`), with a token generated in the test from a
//! fixed string and no value a deployment would hold.

#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

use qip_acceptance::{read, repository_root};

const GENERATOR: &str = "scripts/mesh-token-generate.sh";
const PROOF: &str = "scripts/post-deploy/mesh-spine.sh";
static SCRATCHES: AtomicUsize = AtomicUsize::new(0);

/// A fresh directory, removed on drop.
struct Dir(PathBuf);

impl Dir {
    fn new() -> Dir {
        let path = std::env::temp_dir().join(format!(
            "qip-mesh-spine-scripts-{}-{}",
            std::process::id(),
            SCRATCHES.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Dir(path)
    }

    fn file(&self, name: &str, content: &str, mode: u32) -> PathBuf {
        let path = self.0.join(name);
        std::fs::write(&path, content).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
        path
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// An obviously fake token: 64 hex characters derived from a fixed string, so
/// it is the shape the generator accepts and no value a deployment holds.
fn fake_token(label: &str) -> String {
    qip_core::hash::sha256_hex(format!("not-a-real-mesh-token:{label}").as_bytes())
}

fn run(script: &str, arguments: &[&str], path: &Path, environment: &[(&str, &str)]) -> Output {
    let mut command = Command::new("bash");
    command
        .arg(repository_root().join(script))
        .args(arguments)
        .env_clear()
        .env("PATH", format!("{}:/usr/bin:/bin", path.display()));
    for (name, value) in environment {
        command.env(name, value);
    }
    command.output().unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn stub_openssl(dir: &Dir, answer: &str) {
    dir.file(
        "openssl",
        &format!("#!/bin/bash\nprintf '%s' '{answer}'\n"),
        0o755,
    );
}

#[test]
fn the_generator_writes_the_token_at_0600_and_prints_only_the_cell_and_its_hash() {
    let dir = Dir::new();
    let token = fake_token("generator");
    stub_openssl(&dir, &token);
    let target = dir.0.join("token");
    let output = run(
        GENERATOR,
        &["newyork-1", target.to_str().unwrap()],
        &dir.0,
        &[],
    );
    assert!(output.status.success(), "{}", text(&output.stderr));
    // Premise: the stub's token is what the script wrote, so the hash below
    // is a hash of known bytes and not of whatever the machine generated.
    assert_eq!(std::fs::read_to_string(&target).unwrap(), token);
    assert_eq!(
        std::fs::metadata(&target).unwrap().permissions().mode() & 0o777,
        0o600,
        "the token file is not private to its owner"
    );
    // The hash is of the bytes in the file, with no trailing newline: the
    // line a node's token is checked against.
    let expected = format!(
        "newyork-1 {}\n",
        qip_core::hash::sha256_hex(token.as_bytes())
    );
    assert_eq!(text(&output.stdout), expected);
    assert!(
        !text(&output.stdout).contains(&token) && !text(&output.stderr).contains(&token),
        "the token reached the script's output"
    );
}

#[test]
fn the_generator_refuses_an_existing_file_a_bad_cell_and_a_generator_that_is_not_hex() {
    let dir = Dir::new();
    let token = fake_token("refusals");
    stub_openssl(&dir, &token);
    let target = dir.0.join("token");
    std::fs::write(&target, "kept").unwrap();
    let output = run(
        GENERATOR,
        &["newyork-1", target.to_str().unwrap()],
        &dir.0,
        &[],
    );
    assert_eq!(
        output.status.code(),
        Some(2),
        "an existing token was overwritten"
    );
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "kept");
    assert!(text(&output.stdout).is_empty());

    for cell in ["NewYork-1", "new york", "-newyork", "newyork-", "a/b", ""] {
        let fresh = dir.0.join(format!("fresh-{}", cell.len()));
        let output = run(GENERATOR, &[cell, fresh.to_str().unwrap()], &dir.0, &[]);
        assert_eq!(output.status.code(), Some(2), "cell {cell:?} was accepted");
        assert!(
            !fresh.exists(),
            "a token was written for the refused cell {cell:?}"
        );
    }

    stub_openssl(&dir, "not-hex-at-all");
    let fresh = dir.0.join("never");
    let output = run(
        GENERATOR,
        &["newyork-1", fresh.to_str().unwrap()],
        &dir.0,
        &[],
    );
    assert!(!output.status.success(), "a non-hex token was accepted");
    assert!(!fresh.exists(), "a token that is not hex was written");
    assert!(text(&output.stdout).is_empty());
}

/// A `curl` that answers as the keyed spine would: 403 with no ID token, 404
/// for an unserved cell, 401 for a token that is nobody's, 200 for a served
/// cell's own token and 403 for it on another cell's path.
fn stub_curl(dir: &Dir, good_cell: &str, good_token: &str) {
    dir.file(
        "curl",
        &format!(
            r#"#!/bin/bash
all="$*"
case "$all" in *metadata.google.internal*) printf '%s' 'fake-id-token'; exit 0 ;; esac
has_id=no; token=""; url=""
while [ "$#" -gt 0 ]; do
  case "$1" in
    -H) shift
        case "$1" in
          x-serverless-authorization:*) has_id=yes ;;
          Authorization:*) token="${{1#Authorization: Bearer }}" ;;
        esac ;;
    http*) url="$1" ;;
  esac
  shift
done
cell="${{url#*/v1/mesh/cells/}}"; cell="${{cell%%/*}}"
if [ "$has_id" = no ]; then printf '403'
elif [ "$cell" != "{good_cell}" ] && [ "$cell" != "other-1" ]; then printf '404'
elif [ "$token" != "{good_token}" ]; then printf '401'
elif [ "$cell" = "{good_cell}" ]; then printf '200'
else printf '403'; fi
"#
        ),
        0o755,
    );
}

fn stub_chain(dir: &Dir, verification: &str) {
    dir.file(
        "openssl",
        &format!("#!/bin/bash\nprintf '%s\\n' '{verification}'\n"),
        0o755,
    );
}

fn node_run(dir: &Dir, token: &str, with_other_cell: bool) -> Output {
    let token_file = dir.file("mesh-token", token, 0o600);
    let roots = dir.file("roots.pem", "stand-in", 0o644);
    let mut environment = vec![
        ("CENTRE_URL", "https://qip-dev-api-1.us-east4.run.app"),
        ("CELL", "newyork-1"),
        ("MESH_TOKEN_FILE", token_file.to_str().unwrap()),
        ("GOOGLE_ROOTS", roots.to_str().unwrap()),
    ];
    if with_other_cell {
        environment.push(("OTHER_CELL", "other-1"));
    }
    run(PROOF, &["node"], &dir.0, &environment)
}

#[test]
fn the_release_proof_passes_on_a_spine_that_answers_as_the_decision_says_and_prints_no_token() {
    let dir = Dir::new();
    let token = fake_token("proof");
    stub_curl(&dir, "newyork-1", &token);
    stub_chain(&dir, "Verification: OK");
    let output = node_run(&dir, &token, true);
    let stdout = text(&output.stdout);
    assert!(output.status.success(), "{stdout}{}", text(&output.stderr));
    for proof in ["PASS: 1:", "PASS: 2:", "PASS: 3:", "PASS: 4:", "PASS: 5:"] {
        assert!(stdout.contains(proof), "no `{proof}` in:\n{stdout}");
    }
    assert!(!stdout.contains("SKIPPED"), "{stdout}");
    for stream in [&stdout, &text(&output.stderr)] {
        assert!(
            !stream.contains(&token) && !stream.contains("fake-id-token"),
            "a token reached the output:\n{stream}"
        );
    }

    // Another cell's token is not exercised on a deployment that serves one
    // cell, and the script says so instead of claiming it.
    let output = node_run(&dir, &token, false);
    let stdout = text(&output.stdout);
    assert!(output.status.success(), "{stdout}");
    assert!(stdout.contains("SKIPPED: 4:"), "{stdout}");
    assert!(!stdout.contains("PASS: 4:"), "{stdout}");
}

#[test]
fn the_release_proof_fails_when_the_spine_answers_what_it_must_not() {
    let token = fake_token("proof-refusals");

    // The cell's own token is not the one qip-api holds: step 1 fails.
    let dir = Dir::new();
    stub_curl(&dir, "newyork-1", &fake_token("somebody-else"));
    stub_chain(&dir, "Verification: OK");
    let output = node_run(&dir, &token, true);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        text(&output.stderr).contains("FAIL: 1:"),
        "{}",
        text(&output.stderr)
    );

    // The run.app chain does not verify against the pinned roots: step 5.
    let dir = Dir::new();
    stub_curl(&dir, "newyork-1", &token);
    stub_chain(
        &dir,
        "Verify return code: 20 (unable to get local issuer certificate)",
    );
    let output = node_run(&dir, &token, true);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        text(&output.stderr).contains("FAIL: 5:"),
        "{}",
        text(&output.stderr)
    );
}

#[test]
fn the_release_proof_is_read_only_prints_no_secret_and_reads_metrics_the_cell_records() {
    let script = read(PROOF);
    let code: Vec<&str> = script
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect();
    let joined = code.join("\n");
    // Premise: the scan is looking at the script's commands.
    assert!(joined.contains("curl") && joined.contains("gcloud run services describe"));
    for forbidden in [
        "-X POST",
        "-X PUT",
        "-X DELETE",
        "--data",
        " -d ",
        "--request",
        "gcloud run services update",
        "gcloud run deploy",
        "gcloud secrets versions add",
        "gcloud compute ssh",
    ] {
        assert!(
            !joined.contains(forbidden),
            "the proof is not read-only: it contains `{forbidden}`"
        );
    }
    // The text a line prints, from its `echo`, `pass` or `fail`, must not
    // interpolate a token. A comparison earlier on the same line may name one.
    let mut printing_lines = 0;
    for line in &code {
        let Some(printed) = ["echo \"", "pass \"", "fail \""]
            .iter()
            .filter_map(|opener| line.find(opener).map(|at| &line[at..]))
            .min_by_key(|rest| rest.len())
            .map(|rest| rest.to_string())
        else {
            continue;
        };
        printing_lines += 1;
        for (index, secret) in [
            "$mesh_token",
            "${mesh_token}",
            "$id_token",
            "${id_token}",
            "$wrong",
            "${wrong}",
        ]
        .into_iter()
        .enumerate()
        {
            assert!(
                !printed.contains(secret),
                "`{}` prints token pattern {index}",
                line.trim()
            );
        }
    }
    // Premise: the scan found the script's output lines.
    assert!(
        printing_lines >= 10,
        "only {printing_lines} printing lines were scanned"
    );
    // Every metric the script reads is one the cell records.
    let telemetry = read("backend/crates/edge/qip-edge/src/telemetry.rs");
    let metrics = read("backend/crates/libs/qip-observability/src/metrics.rs");
    let named: Vec<&str> = script
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .filter(|word| word.starts_with("qip_edge_"))
        .collect();
    assert!(!named.is_empty(), "the script names no qip_edge metric");
    for name in named {
        assert!(
            metrics.contains(&format!("\"{name}\"")) || telemetry.contains(&format!("\"{name}\"")),
            "{name} is not a series qip-edge records"
        );
    }
}

/// A `curl` that serves a node's `/metrics`: the first body on its first call
/// and the second on every call after it, which is how a counter moves
/// between the script's two readings.
fn stub_metrics(dir: &Dir, before: &str, after: &str) {
    dir.file("metrics-before", before, 0o644);
    dir.file("metrics-after", after, 0o644);
    dir.file(
        "curl",
        &format!(
            r#"#!/bin/bash
calls="{dir}/calls"
n=$(cat "$calls" 2>/dev/null || echo 0)
echo $((n + 1)) > "$calls"
if [ "$n" -lt 3 ]; then cat "{dir}/metrics-before"; else cat "{dir}/metrics-after"; fi
"#,
            dir = dir.0.display()
        ),
        0o755,
    );
}

fn series(deltas: u64, grants: u64, frames: u64, circuit_closed: bool) -> String {
    format!(
        "qip_edge_mesh_deltas_total{{cell=\"newyork-1\",outcome=\"delivered\"}} {deltas}\n\
         qip_edge_mesh_deltas_total{{cell=\"newyork-1\",outcome=\"dead_lettered\"}} 0\n\
         qip_edge_mesh_grants_total{{cell=\"newyork-1\",outcome=\"verified\"}} {grants}\n\
         qip_edge_mesh_policy_frames_total{{cell=\"newyork-1\",outcome=\"verified\"}} {frames}\n\
         qip_edge_mesh_circuit{{cell=\"newyork-1\",state=\"closed\"}} {}\n\
         qip_edge_mesh_circuit{{cell=\"newyork-1\",state=\"open\"}} {}\n",
        u8::from(circuit_closed),
        u8::from(!circuit_closed)
    )
}

fn watch_run(dir: &Dir) -> Output {
    run(
        PROOF,
        &["watch"],
        &dir.0,
        &[
            ("CYCLE_SECONDS", "1"),
            ("METRICS_URL", "http://127.0.0.1:9/metrics"),
        ],
    )
}

#[test]
fn the_watch_proves_the_uplink_without_a_publisher_and_does_not_claim_the_downlink() {
    // Dev runs no policy publisher and no capital desk: nothing is published
    // to the cell, so the grant and policy-frame counters never move. The
    // check must still be passable there, on the uplink alone, and must say
    // the downlink was not exercised rather than failing or claiming it.
    let dir = Dir::new();
    stub_metrics(&dir, &series(10, 0, 0, true), &series(12, 0, 0, true));
    let output = watch_run(&dir);
    let stdout = text(&output.stdout);
    assert!(output.status.success(), "{stdout}{}", text(&output.stderr));
    assert!(stdout.contains("PASS: uplink:"), "{stdout}");
    assert!(stdout.contains("SKIPPED: downlink:"), "{stdout}");
    assert!(!stdout.contains("PASS: downlink:"), "{stdout}");

    // Where the cell did verify a grant in the window, the downlink is a PASS.
    let dir = Dir::new();
    stub_metrics(&dir, &series(10, 3, 0, true), &series(12, 4, 0, true));
    let output = watch_run(&dir);
    let stdout = text(&output.stdout);
    assert!(output.status.success(), "{stdout}");
    assert!(stdout.contains("PASS: downlink:"), "{stdout}");
}

#[test]
fn the_watch_fails_when_the_cells_deltas_do_not_reach_the_centre() {
    // No delta delivered in the window.
    let dir = Dir::new();
    stub_metrics(&dir, &series(10, 0, 0, true), &series(10, 0, 0, true));
    let output = watch_run(&dir);
    assert_eq!(output.status.code(), Some(1), "{}", text(&output.stdout));
    assert!(text(&output.stderr).contains("FAIL: uplink: no state delta"));

    // Deltas moved but the circuit reads open.
    let dir = Dir::new();
    stub_metrics(&dir, &series(10, 0, 0, false), &series(12, 0, 0, false));
    let output = watch_run(&dir);
    assert_eq!(output.status.code(), Some(1), "{}", text(&output.stdout));
    assert!(
        text(&output.stderr).contains("circuit"),
        "{}",
        text(&output.stderr)
    );
}

/// One scrape with the uplink moving and chosen downlink series: verified
/// and refused policy-frame counts for `verified_cell`, and a verified grant
/// count for it.
fn downlink_series(
    deltas: u64,
    verified_cell: &str,
    verified_frames: u64,
    refused_frames: u64,
    verified_grants: u64,
) -> String {
    format!(
        "qip_edge_mesh_deltas_total{{cell=\"newyork-1\",outcome=\"delivered\"}} {deltas}\n\
         qip_edge_mesh_policy_frames_total{{cell=\"{verified_cell}\",outcome=\"verified\"}} {verified_frames}\n\
         qip_edge_mesh_policy_frames_total{{cell=\"{verified_cell}\",outcome=\"refused\"}} {refused_frames}\n\
         qip_edge_mesh_grants_total{{cell=\"{verified_cell}\",outcome=\"verified\"}} {verified_grants}\n\
         qip_edge_mesh_circuit{{cell=\"newyork-1\",state=\"closed\"}} 1\n"
    )
}

fn watch_for_cell(dir: &Dir) -> Output {
    run(
        PROOF,
        &["watch"],
        &dir.0,
        &[
            ("CYCLE_SECONDS", "1"),
            ("METRICS_URL", "http://127.0.0.1:9/metrics"),
            ("CELL", "newyork-1"),
        ],
    )
}

#[test]
fn the_watch_passes_the_downlink_when_the_cell_verified_a_policy_frame_or_a_grant() {
    // Decision 33.410: where a publisher runs, a policy frame or a grant the
    // cell verified in the window is the downlink PASS.
    for (before, after, what) in [
        (
            downlink_series(10, "newyork-1", 4, 0, 0),
            downlink_series(12, "newyork-1", 5, 0, 0),
            "a verified policy frame",
        ),
        (
            downlink_series(10, "newyork-1", 0, 0, 2),
            downlink_series(12, "newyork-1", 0, 0, 3),
            "a verified grant",
        ),
    ] {
        let dir = Dir::new();
        stub_metrics(&dir, &before, &after);
        let output = watch_for_cell(&dir);
        let stdout = text(&output.stdout);
        assert!(
            output.status.success(),
            "{what}: {stdout}{}",
            text(&output.stderr)
        );
        assert!(stdout.contains("PASS: downlink:"), "{what}: {stdout}");
        assert!(!stdout.contains("SKIPPED: downlink:"), "{what}: {stdout}");
    }
}

#[test]
fn the_watch_does_not_pass_the_downlink_on_a_refused_frame_or_another_cells_frame() {
    // A frame with a bad signature, or one that names another cell, is
    // refused by the cell: the refused counter moves and the verified one
    // does not. It must not read as the downlink working.
    let dir = Dir::new();
    stub_metrics(
        &dir,
        &downlink_series(10, "newyork-1", 4, 1, 0),
        &downlink_series(12, "newyork-1", 4, 3, 0),
    );
    let output = watch_for_cell(&dir);
    let stdout = text(&output.stdout);
    assert!(output.status.success(), "{stdout}");
    assert!(
        !stdout.contains("PASS: downlink:"),
        "refused frames passed: {stdout}"
    );
    assert!(stdout.contains("SKIPPED: downlink:"), "{stdout}");

    // A frame verified under another cell's label is not this cell's.
    let dir = Dir::new();
    stub_metrics(
        &dir,
        &downlink_series(10, "other-1", 4, 0, 0),
        &downlink_series(12, "other-1", 5, 0, 1),
    );
    let output = watch_for_cell(&dir);
    let stdout = text(&output.stdout);
    assert!(output.status.success(), "{stdout}");
    assert!(
        !stdout.contains("PASS: downlink:"),
        "another cell's frame passed: {stdout}"
    );
    assert!(stdout.contains("SKIPPED: downlink:"), "{stdout}");
}
