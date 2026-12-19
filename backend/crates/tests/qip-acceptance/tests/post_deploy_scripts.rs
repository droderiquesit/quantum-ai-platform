//! The committed post-deploy checks read what the binaries serve (lane B108,
//! the orchestrator's r66 item 1).
//!
//! A post-deploy check is evidence only if it can run on the deployed
//! configuration and fail when the property fails. An earlier record cited
//! `.peer_mesh.frames_received` and `.peer_mesh.frames_refused`; no node
//! serves either, so the check could only ever have failed for the wrong
//! reason. This suite holds `scripts/post-deploy/peer-mesh.sh` to the peer
//! mesh body `qip-edge-node`'s `DecisionLoop::health_body` writes, and to the
//! metric name the node records, by reading both files.

#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use std::collections::BTreeSet;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../..")
}

fn read(relative: &str) -> String {
    std::fs::read_to_string(root().join(relative))
        .unwrap_or_else(|error| panic!("{relative}: {error}"))
}

/// Every `.peer_mesh.<key>` the script reads. Fails closed on any
/// `.peer_mesh` reference not followed by `.<key>` (a pipe, an index, a
/// whole-object read), because a key read another way is a key this scan
/// would not hold to what the node serves.
fn keys_read(script: &str) -> BTreeSet<String> {
    // A bare `peer_mesh` (not preceded by `.`) is a read this scan cannot
    // follow — `.["peer_mesh"]`, `--arg k peer_mesh` and `.[$k]`, `getpath` —
    // so the script names the body only as `.peer_mesh.<key>`, and prose in
    // it writes `peer-mesh`.
    for (at, _) in script.match_indices("peer_mesh") {
        assert!(
            at > 0 && script.as_bytes()[at - 1] == b'.',
            "scripts/post-deploy/peer-mesh.sh names `peer_mesh` other than as `.peer_mesh.<key>`: \
             `{}`",
            &script[at.saturating_sub(12)..(at + 16).min(script.len())]
        );
    }
    script
        .match_indices(".peer_mesh")
        .map(|(at, needle)| {
            let rest = &script[at + needle.len()..];
            let key: String = rest
                .strip_prefix('.')
                .unwrap_or_default()
                .chars()
                .take_while(|c| c.is_ascii_lowercase() || *c == '_')
                .collect();
            assert!(
                !key.is_empty(),
                "scripts/post-deploy/peer-mesh.sh reads `.peer_mesh` other than as \
                 `.peer_mesh.<key>`: `.peer_mesh{}`",
                rest.chars().take(16).collect::<String>()
            );
            key
        })
        .collect()
}

/// The keys of the `peer_mesh` body: the one format string in scheduler.rs
/// that opens with `edge_states_held`.
fn keys_served(scheduler: &str) -> BTreeSet<String> {
    let start = scheduler
        .find(r#"r#"{{"edge_states_held""#)
        .expect("premise: scheduler.rs writes the peer_mesh body it always has");
    let body =
        &scheduler[start..start + scheduler[start..].find("\"#").expect("the raw string ends")];
    body.split("{{\"")
        .chain(body.split(",\""))
        .filter_map(|piece| {
            piece
                .split_once("\":")
                .map(|(key, _)| key.trim_start_matches('"'))
        })
        .filter(|key| key.chars().all(|c| c.is_ascii_lowercase() || c == '_') && !key.is_empty())
        .map(str::to_string)
        .collect()
}

/// Mutation: rename `.peer_mesh.refusals` to `.peer_mesh.frames_refused` in
/// the script and this fails naming it; rename `received` in scheduler.rs and
/// it fails the same way from the other side.
#[test]
fn the_peer_mesh_post_deploy_check_reads_only_keys_the_edge_node_serves() {
    let script = read("scripts/post-deploy/peer-mesh.sh");
    let scheduler = read("backend/crates/apps/qip-edge-node/src/scheduler.rs");
    let read_keys = keys_read(&script);
    let served = keys_served(&scheduler);
    assert!(
        read_keys.len() >= 6 && served.contains("received") && served.contains("refusals"),
        "premise: both sides were parsed: read {read_keys:?}, served {served:?}"
    );
    for key in &read_keys {
        assert!(
            served.contains(key),
            "scripts/post-deploy/peer-mesh.sh reads .peer_mesh.{key}, which qip-edge-node's \
             health body does not serve ({served:?})"
        );
    }
}

/// The metric the script reads for the round trip is the name the node
/// records, and the script parses as shell and is executable.
///
/// Mutation: misspell the metric in the script and the first assertion
/// fails.
#[test]
fn the_peer_mesh_post_deploy_check_reads_the_recorded_round_trip_metric_and_parses() {
    let script = read("scripts/post-deploy/peer-mesh.sh");
    let metrics = read("backend/crates/libs/qip-observability/src/metrics.rs");
    let name = "qip_edge_peer_round_trip_ms";
    assert!(
        metrics.contains(&format!("EDGE_PEER_ROUND_TRIP_MS: &str = \"{name}\"")),
        "premise: the node records {name}"
    );
    assert!(
        script.contains(&format!("/^{name}\\{{/")),
        "the script does not read {name} from /metrics"
    );
    let path = root().join("scripts/post-deploy/peer-mesh.sh");
    let parsed = std::process::Command::new("bash")
        .arg("-n")
        .arg(&path)
        .status()
        .expect("bash runs");
    assert!(parsed.success(), "the script does not parse as bash");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&path)
            .expect("the script exists")
            .permissions()
            .mode();
        assert!(mode & 0o111 != 0, "the script is not executable");
    }
}

/// The round-trip check accepts a number above zero and nothing else: the
/// script's test, run as bash, refuses `abc`, `0`, `-1` and empty, and
/// admits `1.5` and `2e-3`.
///
/// Mutation: drop the numeric pattern from the script's check and `abc`
/// is admitted (awk compares it as a string).
#[test]
fn the_round_trip_check_admits_only_a_positive_number() {
    let script = read("scripts/post-deploy/peer-mesh.sh");
    let start = script
        .find("  if ! [[ \"$rtt\" =~")
        .expect("premise: the script states its round-trip check");
    let end = start + script[start..].find("; then").expect("the condition ends");
    let condition = script[start + "  if ".len()..end].replace("\\\n", " ");
    for (value, admitted) in [
        ("abc", false),
        ("0", false),
        ("-1", false),
        ("", false),
        ("1.5", true),
        ("2e-3", true),
    ] {
        let status = std::process::Command::new("bash")
            .arg("-c")
            .arg(format!(
                "rtt='{value}'; if {condition}; then exit 1; else exit 0; fi"
            ))
            .status()
            .expect("bash runs");
        assert_eq!(
            status.success(),
            admitted,
            "the round-trip check {} `{value}`",
            if admitted { "refused" } else { "admitted" }
        );
    }
}

/// Reader round 70: each one-line form that reads the body without
/// `.peer_mesh.<key>` is refused by the scan, and the plain form is read.
///
/// Mutation: drop the bare-name loop from `keys_read` and the first two
/// forms are admitted.
#[test]
fn the_key_scan_refuses_every_other_way_of_reading_the_peer_mesh_body() {
    let read_one = |line: &str| {
        let line = line.to_string();
        std::panic::catch_unwind(move || keys_read(&line))
    };
    for form in [
        r#"echo "$health" | jq -e '.["peer_mesh"].received > 0'"#,
        r#"echo "$health" | jq -e --arg k peer_mesh '.[$k].received > 0'"#,
        r#"echo "$health" | jq -e '.peer_mesh | .received > 0'"#,
        r#"echo "$health" | jq -e '.peer_mesh["received"] > 0'"#,
    ] {
        assert!(read_one(form).is_err(), "the scan admitted: {form}");
    }
    let plain = read_one(r#"echo "$health" | jq -e '.peer_mesh.received > 0'"#)
        .expect("the plain form is read");
    assert_eq!(plain, BTreeSet::from(["received".to_string()]));
}

/// Reader round 70 (1072): the plaintext probe the script sends is the
/// probe qip-peer-link's mtls test proves a listener refuses
/// (`the_check_scripts_plaintext_probe_is_refused_and_the_listener_still_serves_its_bound_peer`
/// sends 00 00 00 02 7b 7d), and the script passes on nothing but an empty
/// reply or a TLS alert byte.
///
/// The payload is read out of the script and decoded the way the two shells
/// do: the local shell's double quotes turn `\\` into `\`, and the remote
/// `printf` turns `\xNN` into a byte.
///
/// Mutation: change `\\x02` to `\\x03` in the script and the decoded bytes
/// differ.
#[test]
fn the_plaintext_probe_bytes_in_the_script_are_the_bytes_the_mtls_test_sends() {
    let script = read("scripts/post-deploy/peer-mesh.sh");
    let start = script
        .find(r#"printf \""#)
        .expect("premise: the script sends a printf payload")
        + r#"printf \""#.len();
    let end = start + script[start..].find(r#"\" >&3"#).expect("the payload ends");
    let remote = script[start..end].replace(r"\\", r"\");
    let mut bytes = Vec::new();
    let mut chars = remote.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            assert_eq!(
                chars.next(),
                Some('x'),
                "only \\x escapes are expected: {remote}"
            );
            let hex: String = chars.by_ref().take(2).collect();
            bytes.push(u8::from_str_radix(&hex, 16).expect("two hex digits"));
        } else {
            bytes.push(u8::try_from(c).expect("an ASCII byte"));
        }
    }
    assert_eq!(
        bytes,
        [0x00, 0x00, 0x00, 0x02, 0x7b, 0x7d],
        "the script's plaintext probe is not the probe the mtls test proves refused"
    );

    let case_start = script
        .find("case \"$reply\" in")
        .expect("premise: the script judges the reply in one case");
    let case_end = case_start + script[case_start..].find("esac").expect("the case ends");
    let arms: Vec<(String, String)> = script[case_start..case_end]
        .lines()
        .skip(1)
        .filter_map(|line| {
            let line = line.trim();
            let (pattern, body) = line.split_once(')')?;
            Some((pattern.to_string(), body.to_string()))
        })
        .collect();
    let passing: Vec<&(String, String)> = arms
        .iter()
        .filter(|(_, body)| body.contains("pass "))
        .collect();
    assert_eq!(passing.len(), 1, "one passing arm: {arms:?}");
    let patterns: BTreeSet<&str> = passing[0].0.split('|').collect();
    assert_eq!(
        patterns,
        BTreeSet::from(["\"\"", "15"]),
        "the probe passes on more than an empty reply or a TLS alert: {arms:?}"
    );
    assert!(
        arms.iter()
            .any(|(pattern, body)| pattern == "*" && body.contains("fail ")),
        "every other reply does not fail the check: {arms:?}"
    );
}

/// R12-FABRIC-8076: the quorum check reads only names qip-fabricd uses: the
/// two series it records (the observability constants, histogram `_count`
/// for the ack latency) and the managed log's batch table its own SQL
/// writes. A check reading a series nobody records fails for the wrong
/// reason forever, which is the peer-mesh record's history.
///
/// Mutation: rename the batch table in the script — the table assertion
/// fails; rename the serving gauge — the series assertion fails.
#[test]
fn the_quorum_post_deploy_check_reads_only_series_and_tables_the_broker_uses() {
    use qip_observability::metrics::names;
    let script = read("scripts/post-deploy/fabric-quorum.sh");
    let value = |name: &str| {
        script
            .lines()
            .find_map(|line| line.strip_prefix(&format!("{name}=\"")))
            .and_then(|rest| rest.strip_suffix('"'))
            .unwrap_or_else(|| panic!("the script sets {name}"))
            .to_string()
    };
    assert_eq!(value("SERVING_METRIC"), names::EVENT_FABRIC_SERVING);
    assert_eq!(
        value("ACK_METRIC"),
        format!("{}_count", names::EVENT_FABRIC_QUORUM_ACK_MS)
    );
    let spanner = read("backend/crates/apps/qip-fabricd/src/spanner.rs");
    let table = value("BATCH_TABLE");
    assert!(
        spanner.contains(&format!("INSERT INTO {table} (")),
        "qip-fabricd writes no batch into {table}"
    );
    let recorder = read("backend/crates/apps/qip-fabricd/src/telemetry.rs");
    assert!(
        recorder.contains("names::EVENT_FABRIC_QUORUM_ACK_MS")
            && recorder.contains("(\"outcome\", outcome)")
            && read("backend/crates/apps/qip-fabricd/src/quorum.rs").contains("\"committed\""),
        "qip-fabricd records no quorum ack under outcome=committed"
    );
}

/// The quorum check's judgement, run on a stub `gcloud`: it passes when every
/// committed acknowledgement in the window is matched by a batch row, and
/// fails, naming the cause, when the leader acknowledged more than Spanner
/// committed, when no broker leads, and when nothing flowed.
///
/// Mutation: change the comparison to `-ge` — the ack-before-commit case
/// passes and the second assertion fails.
#[test]
fn the_quorum_check_passes_only_when_every_acknowledgement_follows_a_commit() {
    let dir = std::env::temp_dir().join(format!("qip-quorum-check-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // The stub answers `compute ssh` with a metrics body whose committed-ack
    // count is the next of ACKS, and `spanner` with the next of ROWS; the
    // serving gauge is 1 on instances named in LEADERS.
    let stub = dir.join("gcloud");
    std::fs::write(
        &stub,
        r#"#!/usr/bin/env bash
set -euo pipefail
next() { local file="$STUB_DIR/$1" n; n=$(cat "$file" 2>/dev/null || echo 0); echo $((n + 1)) > "$file"; echo "$2" | cut -d, -f$((n + 1)); }
if [ "$1 $2" = "compute ssh" ]; then
  instance="$3"
  case " $LEADERS " in *" $instance "*) s=1 ;; *) s=0 ;; esac
  echo "qip_event_fabric_serving{stream=\"p1_outcomes\"} $s"
  if [ "$s" = 1 ]; then
    a=$(next acks "$ACKS")
    echo "qip_event_fabric_quorum_ack_ms_count{class=\"p1_outcomes\",outcome=\"committed\"} $a"
    echo "qip_event_fabric_quorum_ack_ms_count{class=\"p1_outcomes\",outcome=\"fenced\"} 99"
  fi
elif [ "$1" = spanner ]; then
  next rows "$ROWS"
else
  exit 3
fi
"#,
    )
    .unwrap();
    std::process::Command::new("chmod")
        .args(["+x", stub.to_str().unwrap()])
        .status()
        .unwrap();
    let run = |leaders: &str, acks: &str, rows: &str| {
        for counter in ["acks", "rows"] {
            let _ = std::fs::remove_file(dir.join(counter));
        }
        let output = std::process::Command::new("bash")
            .arg(root().join("scripts/post-deploy/fabric-quorum.sh"))
            .env(
                "PATH",
                format!("{}:{}", dir.display(), std::env::var("PATH").unwrap()),
            )
            .env("STUB_DIR", &dir)
            .env("LEADERS", leaders)
            .env("ACKS", acks)
            .env("ROWS", rows)
            .env("PROJECT", "p")
            .env("REGION", "us-east4")
            .env("SPANNER_INSTANCE", "i")
            .env("SPANNER_DATABASE", "d")
            .env("BROKERS", "z-a:b0 z-b:b1 z-c:b2")
            .env("HEALTH_ADDR", "127.0.0.1:9201")
            .env("WINDOW_SECONDS", "0")
            .output()
            .unwrap();
        (
            output.status.code(),
            String::from_utf8_lossy(&output.stdout).to_string()
                + &String::from_utf8_lossy(&output.stderr),
        )
    };
    // The leader's two reads come after its discovery read, so ACKS holds
    // three values: discovery, before, after.
    let (code, out) = run("b1", "10,10,15", "40,45");
    assert_eq!(code, Some(0), "five acks over five rows: {out}");
    let (code, out) = run("b1", "10,10,16", "40,45");
    assert_eq!(code, Some(1), "six acks over five rows passed: {out}");
    assert!(
        out.contains("an acknowledgement preceded its commit"),
        "{out}"
    );
    let (code, out) = run("", "0", "0");
    assert!(
        code == Some(1) && out.contains("the quorum has no leader"),
        "{out}"
    );
    let (code, out) = run("b1", "10,10,10", "40,40");
    assert!(
        code == Some(1) && out.contains("acknowledged nothing"),
        "{out}"
    );
    let (code, out) = run("b0 b2", "1,1,1", "1,1");
    assert!(
        code == Some(1) && out.contains("two brokers report serving"),
        "{out}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// `scripts/post-deploy/release-standing.sh` (R12-OBS-9156) asks the planes
/// the `paper` Stage asks, at the route qip-api serves, with the statuses the
/// route answers, and never prints a credential.
///
/// The failure this prevents: a post-deploy check naming a plane the kernel
/// does not declare would answer 404 and read as a healthy refusal, or one
/// asking a path the route does not serve would pass against nothing. Each
/// property below is one edit from false.
///
/// Mutations (recorded in docs/blueprint/lanes/wave1204-B133-release.json):
/// renaming `portfolio` to `portfolios` in the loop, changing the 409 branch's
/// expected status, and adding `echo "$token"` each fail this test.
#[test]
fn the_release_standing_post_deploy_check_asks_the_planes_and_route_the_stage_does() {
    let script = read("scripts/post-deploy/release-standing.sh");
    let declared = qip_kernel::blueprint_objectives::release_planes();
    let line = script
        .lines()
        .find(|l| l.trim_start().starts_with("for plane in "))
        .expect("premise: the script loops over the planes the freight carries");
    let planes: BTreeSet<&str> = line
        .trim_start()
        .trim_start_matches("for plane in ")
        .trim_end_matches("; do")
        .split_whitespace()
        .collect();
    assert_eq!(
        planes,
        BTreeSet::from(["kernel", "portfolio"]),
        "the script asks the planes qip-images carries (the gitops suite's FREIGHT_PLANES)"
    );
    for plane in &planes {
        assert!(
            declared.contains(*plane),
            "`{plane}` is not declared: {declared:?}"
        );
    }
    assert!(
        !declared.contains("no-such-plane"),
        "premise: the undeclared plane the script asks is undeclared"
    );
    assert!(
        script.contains(r#""${API_URL}/api/v1/release/$1""#),
        "the script asks the route qip-api serves"
    );
    for (expected, what) in [
        ("= 401 ]", "no token"),
        ("= 200 ]", "a carried plane"),
        ("= 404 ]", "an undeclared plane"),
        ("= 409 ]", "a spent plane"),
    ] {
        assert!(script.contains(expected), "the script never expects {what}");
    }
    assert!(
        script.contains("X-Serverless-Authorization")
            && script.contains("-H \"Authorization: Bearer ${token}\""),
        "the identity token and the app token ride different headers"
    );
    for line in script.lines().filter(|l| !l.trim_start().starts_with('#')) {
        assert!(
            !(line.contains("echo") && (line.contains("$token") || line.contains("$identity"))),
            "the script prints a credential: `{line}`"
        );
    }
    let parsed = std::process::Command::new("bash")
        .arg("-n")
        .arg(root().join("scripts/post-deploy/release-standing.sh"))
        .status()
        .expect("bash runs");
    assert!(parsed.success(), "the script does not parse");
}

/// `scripts/post-deploy/ledger-slo.sh` (R12-OBS-9162, decision 33.387) asks
/// Cloud Monitoring for the descriptor the Ops Agent writes for each series the
/// ledger's declared objectives are judged on, and fails naming the first one
/// with no time series. It does not read a collector no environment sets.
///
/// Mutations: drop one SERIES entry (the declaration assertion fails); make the
/// found-count floor `-ge 0` (the missing-series case passes and fails its
/// assertion); point the descriptor at `custom.googleapis.com` (the
/// stub-recorded filter assertion fails).
#[test]
fn the_ledger_slo_post_deploy_check_asks_cloud_monitoring_for_the_series_the_objectives_use() {
    use qip_observability::critical_paths::ledger_objectives;
    use qip_observability::metrics::names;
    use std::os::unix::fs::PermissionsExt;
    let script = read("scripts/post-deploy/ledger-slo.sh");
    let series: BTreeSet<String> = script
        .lines()
        .find_map(|l| l.strip_prefix("SERIES=\""))
        .and_then(|r| r.strip_suffix('"'))
        .expect("the script sets SERIES")
        .split_whitespace()
        .map(|entry| entry.split(':').next().unwrap().to_string())
        .collect();
    let mut wanted: BTreeSet<String> = ledger_objectives()
        .iter()
        .map(|p| p.source_series.to_string())
        .collect();
    wanted.insert(names::LEDGER_COMMIT_LATENCY_MS.to_string());
    assert!(
        wanted.len() >= 4,
        "premise: the declaration names the series"
    );
    assert_eq!(
        series, wanted,
        "the check must read the declaration's series"
    );
    assert!(
        !script.contains("OPENOBSERVE_URL=") && !script.contains("_search?type=metrics"),
        "no environment sets a collector URL; the check must not read one"
    );

    let dir = std::env::temp_dir().join(format!("qip-ledger-slo-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let argv = dir.join("argv");
    let stub = |name: &str, body: &str| {
        let path = dir.join(name);
        std::fs::write(&path, format!("#!/usr/bin/env bash\n{body}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    };
    stub("gcloud", "echo stub-token");
    stub(
        "curl",
        &format!(
            "echo \"$*\" >> {}\ncase \"$*\" in *\"$MISSING\"*) echo '{{}}';; *) echo '{{\"timeSeries\":[{{\"metric\":{{}}}}]}}';; esac",
            argv.display()
        ),
    );
    let run = |missing: &str| {
        let _ = std::fs::remove_file(&argv);
        let out = std::process::Command::new("bash")
            .arg(root().join("scripts/post-deploy/ledger-slo.sh"))
            .env(
                "PATH",
                format!("{}:{}", dir.display(), std::env::var("PATH").unwrap()),
            )
            .env("PROJECT", "proj-x")
            .env("MISSING", missing)
            .output()
            .unwrap();
        (
            out.status.code(),
            format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            ),
            std::fs::read_to_string(&argv).unwrap_or_default(),
        )
    };
    let (code, text, asked) = run("no-such-series");
    assert_eq!(code, Some(0), "{text}");
    for expected in [
        "projects/proj-x/timeSeries",
        "prometheus.googleapis.com/qip_ledger_lag_checks_total/counter",
        "prometheus.googleapis.com/qip_ledger_mismatch_age_checks_total/counter",
        "prometheus.googleapis.com/qip_ledger_commit_latency_ms/histogram",
        "prometheus.googleapis.com/qip_ledger_commits_total/counter",
    ] {
        assert!(
            asked.contains(expected),
            "{expected} was not asked: {asked}"
        );
    }
    let (code, text, _) = run("qip_ledger_mismatch_age_checks_total");
    assert_eq!(code, Some(1), "{text}");
    assert!(
        text.contains("qip_ledger_mismatch_age_checks_total/counter has no time series"),
        "{text}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// An idle ledger has committed nothing, so `qip_ledger_commits_total` and the
/// commit-latency histogram are absent from its window while its consumer polls
/// and writes lag checks. `ledger-slo.sh` reports that as UNMEASURED and does
/// not fail; `REQUIRE_COMMITS=1` makes the same absence a failure; and a ledger
/// whose lag checks are absent too (nothing is being scraped) fails in both
/// modes. The release-step chain that feeds a dev ledger (the execution node's
/// outbox to `reflex-outcomes.local` and the ledger's consumer of that stream)
/// is held by `release_step_patches`, which cannot say a delivery has happened.
///
/// Mutations: add the lag series to `IDLE_ABSENT` (the unscraped case passes
/// and fails its assertion); make the found floor `-ge 0` (both this test and
/// the one above fail); drop the REQUIRE_COMMITS test (the strict case passes
/// and fails).
#[test]
fn the_ledger_slo_check_tells_an_idle_ledger_from_an_unscraped_one() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("qip-ledger-slo-idle-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let stub = |name: &str, body: &str| {
        let path = dir.join(name);
        std::fs::write(&path, format!("#!/usr/bin/env bash\n{body}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    };
    stub("gcloud", "echo stub-token");
    stub(
        "curl",
        "for m in $MISSING; do case \"$*\" in *\"$m\"*) echo '{}'; exit 0;; esac; done\necho '{\"timeSeries\":[{\"metric\":{}}]}'",
    );
    let run = |missing: &str, strict: &str| {
        let out = std::process::Command::new("bash")
            .arg(root().join("scripts/post-deploy/ledger-slo.sh"))
            .env(
                "PATH",
                format!("{}:{}", dir.display(), std::env::var("PATH").unwrap()),
            )
            .env("PROJECT", "proj-x")
            .env("MISSING", missing)
            .env("REQUIRE_COMMITS", strict)
            .output()
            .unwrap();
        (
            out.status.code(),
            format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            ),
        )
    };
    let idle = "qip_ledger_commits_total qip_ledger_commit_latency_ms";
    // Premise: with every series present the check passes in both modes.
    assert_eq!(run("nothing-is-missing", "0").0, Some(0));
    assert_eq!(run("nothing-is-missing", "1").0, Some(0));

    let (code, text) = run(idle, "0");
    assert_eq!(code, Some(0), "an idle ledger must not fail: {text}");
    assert!(
        text.contains("UNMEASURED: prometheus.googleapis.com/qip_ledger_commits_total/counter")
            && text.contains(
                "UNMEASURED: prometheus.googleapis.com/qip_ledger_commit_latency_ms/histogram"
            ),
        "the idle ledger's absent series are not named: {text}"
    );

    let (code, text) = run(idle, "1");
    assert_eq!(code, Some(1), "{text}");
    assert!(
        text.contains("qip_ledger_commits_total/counter has no time series"),
        "{text}"
    );

    let (code, text) = run(&format!("{idle} qip_ledger_lag_checks_total"), "0");
    assert_eq!(code, Some(1), "an unscraped ledger must fail: {text}");
    assert!(
        text.contains("qip_ledger_lag_checks_total/counter has no time series"),
        "{text}"
    );

    // The lag series is not one that may be idle-absent.
    let (code, _) = run("qip_ledger_lag_checks_total", "0");
    assert_eq!(code, Some(1));
    let _ = std::fs::remove_dir_all(&dir);
}

// ---- R12-SEC-9078 (decision 33.270): the model gateway's post-deploy check -----

/// Every `gcloud <words> <verb>` the script runs, by the first word that is
/// not a flag after the command path: the verb that decides whether it writes.
fn gcloud_verbs(script: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for line in script.lines() {
        let line = line.trim_start();
        if line.starts_with('#') {
            continue;
        }
        let mut rest = line;
        while let Some(at) = rest.find("gcloud ") {
            let words: Vec<&str> = rest[at + 7..]
                .split_whitespace()
                .take_while(|w| {
                    !w.starts_with('-') && !w.starts_with('"') && !w.starts_with('$') && *w != "\\"
                })
                .collect();
            if let Some(verb) = words.last() {
                out.push((words.join(" "), (*verb).to_string()));
            }
            rest = &rest[at + 7..];
        }
    }
    out
}

#[test]
fn the_model_gateway_post_deploy_check_runs_only_read_verbs_and_holds_no_credential() {
    let script = read("scripts/post-deploy/model-gateway.sh");
    let verbs = gcloud_verbs(&script);
    assert!(
        verbs.len() >= 3,
        "premise: the script runs gcloud at least three times: {verbs:?}"
    );
    let allowed = ["read", "describe", "get-iam-policy"];
    for (path, verb) in &verbs {
        assert!(
            allowed.contains(&verb.as_str()),
            "`gcloud {path}` is not a read verb"
        );
    }
    // The three checks use three different read commands.
    for path in [
        "logging read",
        "network-management connectivity-tests describe",
        "projects get-iam-policy",
    ] {
        assert!(
            verbs.iter().any(|(p, _)| p == path),
            "no `gcloud {path}`: {verbs:?}"
        );
    }
    // Nothing that spends, writes, impersonates or carries a credential.
    for forbidden in [
        "jobs execute",
        "run deploy",
        "iam service-accounts",
        "add-iam-policy-binding",
        "set-iam-policy",
        "remove-iam-policy-binding",
        " create",
        " delete",
        " update",
        "--impersonate-service-account",
        "print-access-token",
        "GOOGLE_APPLICATION_CREDENTIALS",
        "gsutil",
        "curl",
        "aiplatform.googleapis.com",
    ] {
        let code: String = script
            .lines()
            .filter(|l| !l.trim_start().starts_with('#'))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            !code.contains(forbidden),
            "the script contains `{forbidden}`"
        );
    }
}

#[test]
fn the_model_gateway_post_deploy_check_reads_names_the_gateway_and_the_fleet_root_declare() {
    let script = read("scripts/post-deploy/model-gateway.sh");
    let service = read("scripts/model-gateway-service.mjs");
    let tf = read("infrastructure/fleet/main.tf");
    // 1. The audit line: its event name, decision and status field are the service's.
    // Delimited, not substrings: `model_gateway_requests` contains
    // `model_gateway_request`, and a drifted name would still pass.
    for (in_script, in_service) in [
        (
            "jsonPayload.event=model_gateway_request AND",
            "event: \"model_gateway_request\"",
        ),
        (
            "jsonPayload.decision=forwarded AND",
            "finish({ status: upstream.status, body: await upstream.text() }, \"forwarded\")",
        ),
        (
            "jsonPayload.upstream_status=200 AND",
            "record.upstream_status = upstream.status",
        ),
        ("jsonPayload.id", "id,"),
    ] {
        assert!(
            script.contains(in_script),
            "the script does not read `{in_script}`"
        );
        assert!(
            service.contains(in_service),
            "the service does not write `{in_service}`"
        );
    }
    assert!(script.contains("resource.labels.service_name=fleet-gateway"));
    assert!(
        tf.contains("name                = \"fleet-gateway\""),
        "the Cloud Run service is not named fleet-gateway"
    );
    // 2. The two connectivity tests, with the result the plan says each expects.
    for (probe, script_says, tf_says) in [
        ("fleet-egress-to-google-apis", "REACHABLE", "reachable"),
        ("fleet-egress-to-internet", "UNREACHABLE", "unreachable"),
    ] {
        assert!(
            script.contains(&format!("\"{probe}:{script_says}\"")),
            "{probe} is not checked for {script_says}"
        );
        assert!(
            tf.contains(&format!("\"{probe}\"")) && tf.contains(&format!("expect = \"{tf_says}\"")),
            "{probe} with expect {tf_says} is not in the fleet root"
        );
    }
    // 3. The two identities and the role are the fleet root's.
    for account in ["fleet-worker", "fleet-gateway"] {
        assert!(script.contains(&format!("serviceAccount:{account}@")));
        assert!(
            tf.contains(&format!("account_id   = \"{account}\"")),
            "{account} is not an account id in the fleet root"
        );
    }
    assert!(script.contains("roles/aiplatform.user"));
    assert!(tf.contains("\"roles/aiplatform.user\""));
}
