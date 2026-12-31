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
/// committed or when no broker leads. Decision 33.467: a zero acknowledgement
/// count proves nothing on a broker-only configuration, so it is reported
/// UNMEASURED and exits 0 unless REQUIRE_ACKS=1, which makes the same state a
/// failure (the release step runs it set, after the node-enable act).
///
/// Mutations: change the comparison to `-ge` (the ack-before-commit case
/// passes and the second assertion fails); drop the REQUIRE_ACKS branch (the
/// zero-ack case exits 1 where it must exit 0); ignore REQUIRE_ACKS (the
/// strict zero-ack case exits 0 where it must exit 1); drop the 0-or-1 check
/// (the malformed switch exits 0 where it must be refused).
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
    let run = |leaders: &str, acks: &str, rows: &str, require_acks: Option<&str>| {
        for counter in ["acks", "rows"] {
            let _ = std::fs::remove_file(dir.join(counter));
        }
        let mut command = std::process::Command::new("bash");
        command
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
            .env("WINDOW_SECONDS", "0");
        if let Some(strict) = require_acks {
            command.env("REQUIRE_ACKS", strict);
        }
        let output = command.output().unwrap();
        (
            output.status.code(),
            String::from_utf8_lossy(&output.stdout).to_string()
                + &String::from_utf8_lossy(&output.stderr),
        )
    };
    // The leader's two reads come after its discovery read, so ACKS holds
    // three values: discovery, before, after.
    let (code, out) = run("b1", "10,10,15", "40,45", None);
    assert_eq!(code, Some(0), "five acks over five rows: {out}");
    let (code, out) = run("b1", "10,10,16", "40,45", None);
    assert_eq!(code, Some(1), "six acks over five rows passed: {out}");
    assert!(
        out.contains("an acknowledgement preceded its commit"),
        "{out}"
    );
    let (code, out) = run("", "0", "0", None);
    assert!(
        code == Some(1) && out.contains("the quorum has no leader"),
        "{out}"
    );
    // Decision 33.467: zero acks is UNMEASURED and exits 0 before a producer
    // exists; REQUIRE_ACKS=1 turns the same state into a failure.
    let (code, out) = run("b1", "10,10,10", "40,40", None);
    assert_eq!(
        code,
        Some(0),
        "zero acks must be UNMEASURED, not a failure: {out}"
    );
    assert!(
        out.contains("UNMEASURED: the leader acknowledged nothing"),
        "{out}"
    );
    let (code, out) = run("b1", "10,10,10", "40,40", Some("0"));
    assert_eq!(code, Some(0), "REQUIRE_ACKS=0 is the same lax mode: {out}");
    let (code, out) = run("b1", "10,10,10", "40,40", Some("1"));
    assert!(
        code == Some(1) && out.contains("acknowledged nothing"),
        "REQUIRE_ACKS=1 must fail the zero-ack case: {out}"
    );
    // A mistyped switch is refused. Read as "not 1" it would report UNMEASURED
    // and exit 0 on the one run that was asked to require acknowledgements.
    let (code, out) = run("b1", "10,10,10", "40,40", Some("yes"));
    assert!(
        code == Some(1) && out.contains("REQUIRE_ACKS is 0 or 1"),
        "a malformed switch must be refused, not read as lax: {out}"
    );
    let (code, out) = run("b0 b2", "1,1,1", "1,1", None);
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

/// The script with backslash-continued lines joined and comment lines
/// dropped, so a command split across lines is scanned as the one command the
/// shell runs. A scan that read line by line saw `gcloud projects \` on one
/// line and never the verb on the next.
fn shell_commands(script: &str) -> String {
    let mut joined = String::new();
    let mut pending = String::new();
    for line in script.lines() {
        if pending.is_empty() && line.trim_start().starts_with('#') {
            continue;
        }
        match line.strip_suffix('\\') {
            Some(head) => {
                pending.push_str(head);
                pending.push(' ');
            }
            None => {
                pending.push_str(line);
                joined.push_str(&pending);
                joined.push('\n');
                pending.clear();
            }
        }
    }
    joined.push_str(&pending);
    joined
}

/// Every `gcloud <words> <verb>` the script runs, by the first word that is
/// not a flag after the command path: the verb that decides whether it writes.
fn gcloud_verbs(script: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for line in shell_commands(script).lines() {
        let mut rest = line;
        while let Some(at) = rest.find("gcloud ") {
            let words: Vec<&str> = rest[at + 7..]
                .split_whitespace()
                .take_while(|w| {
                    !w.starts_with('-')
                        && !w.starts_with('"')
                        && !w.starts_with('\'')
                        && !w.starts_with('$')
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

/// Whether every word of a `gcloud` command path is one of the read-only
/// words this script is allowed to use. A word-by-word allow-list rather than
/// the last word, because a positional argument can follow the verb.
fn only_read_words(path: &str) -> bool {
    const ALLOWED: [&str; 7] = [
        "logging",
        "read",
        "network-management",
        "connectivity-tests",
        "describe",
        "projects",
        "get-iam-policy",
    ];
    path.split_whitespace().all(|w| ALLOWED.contains(&w))
}

/// Ways to run `gcloud` that the verb scan above cannot see: through a
/// variable, an alias, a function, `eval` or a nested shell.
fn indirect_gcloud(script: &str) -> Vec<String> {
    let code = shell_commands(script);
    let mut found = Vec::new();
    for needle in [
        "=gcloud",
        "alias ",
        "function gcloud",
        "gcloud()",
        "eval ",
        "command gcloud",
        "exec ",
        "bash -c",
        "sh -c",
        "$G ",
        "${G}",
        "xargs",
    ] {
        if code.contains(needle) {
            found.push(needle.to_string());
        }
    }
    // Every other mention of gcloud is the command, followed by a lowercase word.
    for (at, _) in code.match_indices("gcloud") {
        let after = &code[at + 6..];
        let ok = after.starts_with(' ')
            && after[1..]
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_lowercase());
        if !ok {
            found.push(format!(
                "`gcloud` not followed by a command word near byte {at}"
            ));
        }
    }
    found
}

const PROBE_READER: &str = "scripts/post-deploy/connectivity-probes.sh";

/// R12-GCP-10060 (decision 33.452). The connectivity tests the root declares
/// carry an `expect` label, and the label is a figure only if something
/// computes it. The reader names the API probe's test, expects it REACHABLE,
/// refuses the forbidden-path test from that source, and runs only read verbs.
///
/// Mutation: flip the expected value of the API test; delete the absence check;
/// add a write verb (`create`, `rerun`, `delete`, `update`) to the script.
#[test]
fn the_connectivity_probe_reader_names_the_api_test_and_compares_it_to_the_label() {
    let script = read(PROBE_READER);
    let code = shell_commands(&script);
    assert!(
        code.contains("api=\"qip-${ENVIRONMENT}-api-to-google-apis\""),
        "the reader does not name the API probe's test"
    );
    assert!(
        code.contains("[ \"$got\" = \"REACHABLE\" ]"),
        "the reader does not require the API probe to read REACHABLE"
    );
    assert!(
        code.contains("forbidden=\"qip-${ENVIRONMENT}-api-to-internet\"")
            && code.contains("[ -z \"$present\" ]"),
        "the reader does not refuse a forbidden-path test from the API's probe address"
    );
    assert!(
        code.contains("reachabilityDetails.result"),
        "the reader does not read the analysis result"
    );
    // The names it holds are the names the root declares: the test is keyed
    // `<source>-to-google-apis` and prefixed `qip-<env>-` by the module.
    let module = read("infrastructure/terraform/modules/connectivity-tests/main.tf");
    assert!(
        module.contains("name     = \"qip-${var.environment}-${each.key}\""),
        "premise: the module's test names are no longer qip-<env>-<key>"
    );
    let main = read("infrastructure/terraform/main.tf");
    assert!(
        main.contains("\"${name}-to-google-apis\" => {")
            && !main.contains("\"${name}-to-internet\" => {\n      source_ip"),
        "the root's probe tests are not the one `-to-google-apis` per source the reader names"
    );
    // Read-only: every gcloud verb the reader runs is a read.
    let verbs = gcloud_verbs(&script);
    assert!(!verbs.is_empty(), "premise: the reader runs gcloud");
    for (path, _) in &verbs {
        assert!(
            path.split_whitespace().all(|w| [
                "network-management",
                "connectivity-tests",
                "compute",
                "instances",
                "describe",
                "list"
            ]
            .contains(&w)),
            "the reader runs a gcloud command that is not a read: {path}"
        );
    }
}

/// Every connectivity test with an `expect` label has a reader, so the label
/// is not a figure nobody computes. The module admits two labels; the reader
/// maps each to the analysis result it must read, filters on the label so a
/// test it was not told about is still read, and fails when none is found.
///
/// Mutation: flip one mapping (`reachable) want=UNREACHABLE`); change the
/// filter to a fixed name; admit a third label in the module; delete the
/// reader.
#[test]
fn every_expect_label_the_module_admits_has_a_reader_that_computes_it() {
    let module = read("infrastructure/terraform/modules/connectivity-tests/variables.tf");
    let admitted: BTreeSet<&str> = module
        .lines()
        .find(|l| l.contains("contains([\"reachable\", \"unreachable\"], t.expect)"))
        .map(|_| ["reachable", "unreachable"].into_iter().collect())
        .expect("premise: the module's expect labels were not read");
    assert_eq!(admitted.len(), 2);
    let code = shell_commands(&read(PROBE_READER));
    for (label, result) in [("reachable", "REACHABLE"), ("unreachable", "UNREACHABLE")] {
        assert!(
            admitted.contains(label) && code.contains(&format!("{label}) want={result} ;;")),
            "the reader does not turn expect={label} into {result}"
        );
    }
    assert!(
        code.contains("labels.expect:*"),
        "the reader does not select every test that carries an expect label"
    );
    assert!(
        code.contains("[ \"$checked\" -gt 0 ]"),
        "the reader passes when it found no labelled test to read"
    );
    assert!(
        code.contains("[ \"$evidence\" = \"advisory\" ] && [ \"$want\" = \"UNREACHABLE\" ]"),
        "the reader does not refuse an advisory test that expects UNREACHABLE"
    );
    // The reader is named where a person is told to run it.
    let release = read("docs/archive/blueprint/lanes/wave1210-release-step.md");
    assert!(
        release.contains("scripts/post-deploy/connectivity-probes.sh"),
        "the release step does not tell anyone to run the connectivity reader"
    );
}

/// R12-GCP-10060 (decision 33.463). The advisory probes claim no forbidden
/// path, so the broker's and the ledger's own `-to-internet` tests are the only
/// evidence one is closed. The reader must fail wherever one of those machines
/// exists and no governed forbidden test was read as UNREACHABLE: passing there
/// would say a path was proven closed when nothing proved it.
///
/// Mutation: delete the check; flip it (`-gt 0` to `-eq 0`).
#[test]
fn the_connectivity_reader_fails_unless_a_governed_forbidden_path_was_read_where_a_machine_exists()
{
    let code = shell_commands(&read(PROBE_READER));
    assert!(
        code.contains("name~^qip-event-fabric-broker- OR labels.component=ledgerd"),
        "the reader does not look for the broker's and the ledger's machines by the names the modules give them"
    );
    assert!(
        code.contains("if [ -n \"$machines\" ]; then"),
        "the reader's machine check is not conditional on a machine existing"
    );
    assert!(
        code.contains("[ \"$governed_forbidden\" -gt 0 ] || fail"),
        "the reader does not fail when a machine exists and no governed forbidden path was read"
    );
    assert!(
        code.contains(
            "[ \"$want\" = \"UNREACHABLE\" ] && [ \"${evidence:-governed}\" = \"governed\" ]"
        ),
        "the reader counts something other than a governed UNREACHABLE read"
    );
    // The names it relies on are the modules' own.
    let broker = read("infrastructure/terraform/modules/event-fabric-broker/main.tf");
    assert!(
        broker.contains(
            "name         = \"qip-event-fabric-broker-${replace(each.value, \".\", \"-\")}\""
        ),
        "premise: the broker's instances are no longer named qip-event-fabric-broker-<ip>"
    );
    let ledger = read("infrastructure/terraform/modules/ledgerd/main.tf");
    assert!(
        ledger.contains("component = \"ledgerd\""),
        "premise: the ledger's instance no longer carries component=ledgerd"
    );
}

/// R12-GCP-10060 (decision 33.463). The machines' forbidden-path tests are the
/// evidence the probes cannot give, so the root's definition of them is held:
/// the destination, and a `-to-internet` test per machine from a `for_each`
/// over the broker's and the ledger's instances.
///
/// Mutation: change `connectivity_forbidden_destination`; drop the
/// `-to-internet` `for_each`.
#[test]
fn the_machines_forbidden_path_tests_keep_their_destination_and_their_for_each() {
    let main = read("infrastructure/terraform/main.tf");
    assert!(
        main.contains("connectivity_forbidden_destination = \"1.1.1.1\""),
        "connectivity_forbidden_destination is no longer 1.1.1.1; the egress-range precondition and the reader were written against that address"
    );
    let at = main
        .find("for name, instance in local.connectivity_sources : \"${name}-to-internet\" => {")
        .expect("main.tf no longer builds a `-to-internet` test for each machine");
    let body = &main[at..at + main[at..].find("\n    },").expect("block end")];
    for needle in [
        "source_instance = instance",
        "destination_ip  = local.connectivity_forbidden_destination",
        "expect          = \"unreachable\"",
    ] {
        assert!(
            body.contains(needle),
            "the machines' `-to-internet` test lost `{needle}`"
        );
    }
    assert!(
        main.contains("broker.broker_instances")
            && main.contains("module.ledgerd[*].instance_self_link"),
        "connectivity_sources no longer names the broker's and the ledger's machines"
    );
}

/// R12-GCP-10060 (decisions 33.463, 33.467). The reader runs here against a
/// stub `gcloud`: with no broker or ledger machine it says UNMEASURED and
/// exits 0, and `REQUIRE_FORBIDDEN=1` makes the same absence a failure; with a
/// machine and a governed forbidden test read UNREACHABLE it passes, and with a
/// machine and none it fails in both modes.
///
/// Mutation: drop the REQUIRE_FORBIDDEN branch (the strict no-machine case
/// passes); turn the UNMEASURED line into a failure (the lax case fails).
#[test]
fn the_connectivity_reader_says_unmeasured_without_machines_and_fails_when_required() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("qip-conn-probes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("gcloud");
    std::fs::write(
        &path,
        r#"#!/usr/bin/env bash
case "$*" in
  *"compute instances list"*) printf '%s' "$MACHINES" ;;
  *"connectivity-tests describe"*)
    case "$*" in *to-internet*) echo UNREACHABLE ;; *) echo REACHABLE ;; esac ;;
  *"connectivity-tests list"*"labels.expect"*) printf '%b' "$ROWS" ;;
  *"connectivity-tests list"*) : ;;
esac
"#,
    )
    .unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    let run = |machines: &str, rows: &str, strict: &str| {
        let out = std::process::Command::new("bash")
            .arg(root().join("scripts/post-deploy/connectivity-probes.sh"))
            .env(
                "PATH",
                format!("{}:{}", dir.display(), std::env::var("PATH").unwrap()),
            )
            .env("PROJECT", "proj-x")
            .env("ENVIRONMENT", "dev")
            .env("MACHINES", machines)
            .env("ROWS", rows)
            .env("REQUIRE_FORBIDDEN", strict)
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
    let probe_only = "qip-dev-api-to-google-apis\treachable\tadvisory\n";
    // The names and labels a machine's governed test really carries (decision
    // 33.483): the module names a test `qip-<env>-<key>` and labels it with
    // `expect` and `evidence`, and the root keys the ledger's and each broker's
    // test `<source>-to-internet`. Held to the sources here, so the stub below
    // cannot drift from what Terraform emits.
    let module = read("infrastructure/terraform/modules/connectivity-tests/main.tf");
    assert!(
        module.contains("\"expect\" = each.value.expect, \"evidence\" = each.value.evidence")
            && module.contains("name     = \"qip-${var.environment}-${each.key}\""),
        "premise: the connectivity-tests module no longer names and labels a test the way the stub does"
    );
    let root = read("infrastructure/terraform/main.tf");
    assert!(
        root.contains("\"broker-${replace(address, \".\", \"-\")}\" => instance")
            && root.contains("\"ledger\" => instance")
            && root.contains("\"${name}-to-internet\" => {"),
        "premise: the root no longer keys the machines' forbidden tests as the stub does"
    );
    let with_forbidden = "qip-dev-api-to-google-apis\treachable\tadvisory\nqip-dev-ledger-to-internet\tunreachable\tgoverned\nqip-dev-broker-10-0-36-10-to-internet\tunreachable\tgoverned\n";

    let (code, text) = run("", probe_only, "0");
    assert_eq!(code, Some(0), "no machine must not fail: {text}");
    assert!(
        text.contains("UNMEASURED: no broker or ledger machine exists"),
        "{text}"
    );
    let (code, text) = run("", probe_only, "1");
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("REQUIRE_FORBIDDEN=1"), "{text}");

    // A machine and no governed forbidden read fails in both modes.
    for strict in ["0", "1"] {
        let (code, text) = run("qip-ledgerd-dev\n", probe_only, strict);
        assert_eq!(code, Some(1), "{text}");
        assert!(
            text.contains("no governed forbidden-path test was read"),
            "{text}"
        );
    }
    // A machine and a governed UNREACHABLE read passes in both modes.
    for strict in ["0", "1"] {
        let (code, text) = run("qip-ledgerd-dev\n", with_forbidden, strict);
        assert_eq!(code, Some(0), "{text}");
        assert!(
            text.contains("2 governed forbidden-path test(s) read UNREACHABLE"),
            "{text}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// R12-GCP-8036 (decisions 33.456, 33.467, 33.481). `node-metrics-arrive.sh` runs
/// on the node over IAP SSH and decides from the node's own push counters, with the
/// collector's search reported and never decisive. Through a stub `gcloud` whose
/// `compute ssh` answers with the node's `/metrics` text and with OpenObserve's real
/// search shape (and the 401 and 403 an ingest-only user and a refused token get):
/// accepted pushes pass in both modes, whatever the search says; none counted is
/// UNMEASURED and fails under `REQUIRE_METRIC=1`; pushes counted and none accepted
/// fails; the search's 401 and 403 are named and do not fail an accepted push.
///
/// Mutation: drop the strict branch; decide from the search instead of the counters.
#[test]
fn the_node_metrics_check_decides_from_the_pushes_the_collector_accepted() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("qip-node-metrics-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("gcloud");
    std::fs::write(
        &path,
        r#"#!/usr/bin/env bash
case "$*" in
  *"/metrics"*) printf '%b' "$SCRAPE" ;;
  *"_search"*) [ "$SEARCH" = UNREACHABLE ] && exit 1; printf '%b' "$SEARCH" ;;
  *) exit 1 ;;
esac
"#,
    )
    .unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    let run = |origin: &str, attempts: u32, failures: u32, search: &str, strict: &str| {
        let scrape = format!(
            r#"# TYPE x counter\nqip_observability_export_attempts_total{{signal="metrics"}} {attempts}\nqip_observability_export_failures_total{{signal="metrics"}} {failures}\nqip_observability_export_attempts_total{{signal="traces"}} 99\n"#
        );
        let out = std::process::Command::new("bash")
            .arg(root().join("scripts/post-deploy/node-metrics-arrive.sh"))
            .env(
                "PATH",
                format!("{}:{}", dir.display(), std::env::var("PATH").unwrap()),
            )
            .env("PROJECT", "proj-x")
            .env("ZONE", "us-east4-a")
            .env("INSTANCE", "qip-dev-exec-newyork-1-ab12")
            .env("OPENOBSERVE_URL", origin)
            .env("SCRAPE", scrape)
            .env("SEARCH", search)
            .env("REQUIRE_METRIC", strict)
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
    let host = "https://qip-dev-openobserve-123456789012.us-east4.run.app";
    // OpenObserve's real search shape, then what Cloud Run and OpenObserve say when
    // they refuse.
    let ok = r#"{"took":1,"hits":[{"points":42}],"total":1,"from":0,"size":1,"scan_size":0}\nHTTP_STATUS:200\n"#;
    let cloud_run_403 = r#"Forbidden\nHTTP_STATUS:403\n"#;
    let openobserve_401 = r#"{"code":401,"message":"Unauthorized Access"}\nHTTP_STATUS:401\n"#;

    for strict in ["0", "1"] {
        let (code, text) = run(host, 12, 1, ok, strict);
        assert_eq!(code, Some(0), "{text}");
        assert!(text.contains("11 metrics push(es) accepted"), "{text}");
        assert!(text.contains("200 with 42 point(s)"), "{text}");
        // An ingest-only user may not search: named, and it does not fail accepted pushes.
        let (code, text) = run(host, 12, 0, openobserve_401, strict);
        assert_eq!(code, Some(0), "{text}");
        assert!(
            text.contains("401 by OpenObserve") && text.contains("12 metrics push(es) accepted"),
            "{text}"
        );
        let (code, text) = run(host, 5, 0, cloud_run_403, strict);
        assert_eq!(code, Some(0), "{text}");
        assert!(text.contains("403 by Cloud Run"), "{text}");
        let (code, text) = run(host, 5, 0, "UNREACHABLE", strict);
        assert_eq!(code, Some(0), "{text}");
        assert!(text.contains("could not be made from the node"), "{text}");
    }
    // Nothing counted: UNMEASURED, and a failure only when required.
    let (code, text) = run(host, 0, 0, ok, "0");
    assert_eq!(code, Some(0), "{text}");
    assert!(
        text.contains("UNMEASURED: the node has counted no metrics push"),
        "{text}"
    );
    let (code, text) = run(host, 0, 0, ok, "1");
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("REQUIRE_METRIC=1"), "{text}");
    // Counted and none accepted: a failure whatever the search says.
    for search in [ok, cloud_run_403] {
        let (code, text) = run(host, 4, 4, search, "0");
        assert_eq!(code, Some(1), "{text}");
        assert!(text.contains("accepted none"), "{text}");
    }
    // The trace counter is not the metrics counter.
    let (code, _) = run(host, 0, 0, ok, "1");
    assert_eq!(
        code,
        Some(1),
        "99 trace attempts must not count as metrics pushes"
    );
    // A host that is not a run.app origin is refused before any ssh.
    let (code, text) = run("https://example.com", 5, 0, ok, "0");
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("not an https run.app address"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// R12-GCP-8036 (decision 33.481, reader r112). `openobserve-ingest-user.sh` runs
/// on the committed configuration: the collector's ingress is internal and its one
/// invoker is the node's account, so the two calls that touch it run ON THE NODE
/// over IAP SSH with a token the node's own metadata server mints, and the
/// operator is never asked to be an invoker. A stub `gcloud` plays Secret Manager
/// and the node: it records every argument list and the standard input the node
/// receives, and answers the node's three lines from the environment.
///
/// Held: a user the collector refuses a read is stored as `Basic
/// base64(user:password)` and printed nowhere; a user that CAN read, a create the
/// collector refused, a token the node cannot mint, an unreachable node, an
/// already provisioned secret and a bad origin each store nothing; no laptop-side
/// identity token is minted (no `print-identity-token`); and the root's password
/// and the new password reach the node on standard input and never an argument.
///
/// The stub `gcloud` really runs the ssh `--command` with bash and feeds it the
/// recorded standard input, with a stub `curl` and metadata server on the path,
/// so the script's own text is what is tested: the seven data lines are all that
/// is on standard input, the script is the command, and the node's create call
/// is read back for the user, the password that was stored and the node's token.
/// A password that is `$(touch ..)` reaches the node as data and makes no file.
///
/// Mutation: restore the laptop-side mint (`gcloud auth print-identity-token`: the
/// no-laptop-mint assertion fails); store before checking the read; put the root
/// password in the ssh command; put the data lines before the script on standard
/// input again (the node runs a credential as a command and mints no token);
/// `eval` the password on the node (the marker file appears); name the root user
/// in the create body; drop the node's token from the create call.
#[test]
fn the_ingest_user_is_made_on_the_node_and_stored_only_when_the_collector_refuses_it_a_read() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("qip-ingest-user-node-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let argv = dir.join("argv");
    let stdin_seen = dir.join("stdin");
    let stored_at = dir.join("stored");
    let path = dir.join("gcloud");
    std::fs::write(
        &path,
        format!(
            r#"#!/usr/bin/env bash
printf '%s\n' "$*" >> {argv}
case "$*" in
  *"secrets versions list"*) printf '%s' "$EXISTING" ;;
  *"secrets versions access"*"qip-openobserve-root-email"*) printf 'root@example.invalid' ;;
  *"secrets versions access"*"qip-openobserve-root-password"*) printf 'ROOT-PASSWORD-VALUE' ;;
  *"secrets versions add"*) cat > {stored} ;;
  *"compute ssh"*)
    [ "$SSH_FAILS" = 1 ] && exit 255
    cmd=""; prev=""
    for a in "$@"; do [ "$prev" = "--command" ] && cmd="$a"; prev="$a"; done
    # What the node does: its shell runs the command, and standard input is the
    # session's, recorded here as it passes.
    tee {stdin} | bash -c "$cmd" ;;
  *"auth print-identity-token"*) echo laptop-minted-token ;;
esac
"#,
            argv = argv.display(),
            stored = stored_at.display(),
            stdin = stdin_seen.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    // The node's curl: the metadata server mints a token (or does not), and the
    // collector answers the create and the read with the scene's codes. It logs
    // every call, body included, so what the node sent can be read back.
    let curl_log = dir.join("curl-log");
    let curl = dir.join("curl");
    std::fs::write(
        &curl,
        format!(
            r#"#!/usr/bin/env bash
printf '%s\n' "$*" >> {log}
case "$*" in
  *metadata.google.internal*) [ "$TOKEN" = ok ] && printf 'node-identity-token' || exit 22 ;;
  *"-X POST"*) printf '%s' "$CREATED" ;;
  *"-X GET"*) printf '%s' "$READ" ;;
esac
"#,
            log = curl_log.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&curl, std::fs::Permissions::from_mode(0o755)).unwrap();
    // `openssl rand` answers a chosen string when a scene asks for one, so the
    // generated password can be made hostile; otherwise the real one.
    let openssl = dir.join("openssl");
    std::fs::write(
        &openssl,
        "#!/usr/bin/env bash\n[ -n \"$OPENSSL_OUT\" ] && { printf '%s' \"$OPENSSL_OUT\"; exit 0; }\nexec /usr/bin/openssl \"$@\"\n",
    )
    .unwrap();
    std::fs::set_permissions(&openssl, std::fs::Permissions::from_mode(0o755)).unwrap();
    struct Scene<'a> {
        origin: &'a str,
        token: &'a str,
        created: &'a str,
        read: &'a str,
        existing: &'a str,
        ssh_fails: &'a str,
        openssl_out: &'a str,
    }
    let run = |scene: &Scene| {
        for file in [&argv, &stdin_seen, &stored_at, &curl_log] {
            let _ = std::fs::remove_file(file);
        }
        let (code, text) = run_with_stub_gcloud(
            &root().join("scripts/post-deploy/openobserve-ingest-user.sh"),
            &dir,
            &[
                ("PROJECT", "proj-x"),
                ("ZONE", "us-east4-a"),
                ("INSTANCE", "qip-dev-exec-newyork-1-ab12"),
                ("OPENOBSERVE_URL", scene.origin),
                ("TOKEN", scene.token),
                ("CREATED", scene.created),
                ("READ", scene.read),
                ("EXISTING", scene.existing),
                ("SSH_FAILS", scene.ssh_fails),
                ("OPENSSL_OUT", scene.openssl_out),
            ],
        );
        (
            code,
            text,
            std::fs::read_to_string(&stored_at).ok(),
            std::fs::read_to_string(&argv).unwrap_or_default(),
            std::fs::read_to_string(&stdin_seen).ok(),
            std::fs::read_to_string(&curl_log).unwrap_or_default(),
        )
    };
    let origin = "https://qip-dev-openobserve-1.us-east4.run.app";
    let good = Scene {
        origin,
        token: "ok",
        created: "200",
        read: "403",
        existing: "",
        ssh_fails: "0",
        openssl_out: "",
    };

    let (code, text, stored, args, node_stdin, curl_calls) = run(&good);
    assert_eq!(code, Some(0), "{text}");
    let stored = stored.expect("a version was stored");
    assert!(stored.starts_with("Basic "), "{stored}");
    assert!(
        !stored.contains("ROOT-PASSWORD-VALUE"),
        "the root's password was stored"
    );
    assert!(
        !text.contains(&stored) && !text.contains("ROOT-PASSWORD-VALUE"),
        "a secret value reached the output: {text}"
    );
    assert!(
        !args.contains("print-identity-token"),
        "an identity token was minted on the laptop, which is not an invoker: {args}"
    );
    assert!(
        !args.contains("ROOT-PASSWORD-VALUE") && !args.contains("root@example.invalid"),
        "the root credentials reached an argument list: {args}"
    );
    let node_stdin = node_stdin.expect("the node received its inputs");
    // Standard input is the seven data lines and nothing else: the script is the
    // ssh command, so nothing on stdin is a thing the node's shell could run.
    let data: Vec<&str> = node_stdin.lines().collect();
    assert_eq!(
        data.len(),
        7,
        "standard input is not the seven data lines: {node_stdin}"
    );
    assert_eq!(
        &data[..3],
        [
            "root@example.invalid",
            "ROOT-PASSWORD-VALUE",
            "node-ingest@qip.invalid"
        ]
    );
    assert_eq!(&data[4..], ["user", "default", origin]);
    assert!(
        !node_stdin.contains("curl") && !node_stdin.contains("metadata.google.internal"),
        "the script travelled on standard input: {node_stdin}"
    );
    assert!(
        args.lines()
            .any(|l| l.contains("compute ssh qip-dev-exec-newyork-1-ab12")
                && l.contains("--tunnel-through-iap")
                && l.contains("--command bash -c")
                && !l.contains("bash -s")),
        "the calls did not go to the node over IAP SSH: {args}"
    );
    // The stored value is the ingest user's, not the root's.
    use std::io::Write;
    let decoded = {
        let mut child = std::process::Command::new("base64")
            .arg("-d")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(stored.trim_start_matches("Basic ").as_bytes())
            .unwrap();
        String::from_utf8(child.wait_with_output().unwrap().stdout).unwrap()
    };
    assert!(decoded.starts_with("node-ingest@qip.invalid:"), "{decoded}");
    assert!(
        node_stdin.contains(decoded.trim_start_matches("node-ingest@qip.invalid:")),
        "the password stored is not the one the node created the user with"
    );
    // The node ran the script, and its create call named the right user and the
    // password that was stored, as the root user, on the collector's users route.
    let password = decoded.trim_start_matches("node-ingest@qip.invalid:");
    let create = curl_calls
        .lines()
        .find(|l| l.contains("-X POST"))
        .expect("the node made a create call");
    assert!(
        create.contains(&format!("{origin}/api/default/users")),
        "the create call went somewhere else: {create}"
    );
    assert!(
        create.contains("\"email\":\"node-ingest@qip.invalid\"")
            && create.contains(&format!("\"password\":\"{password}\""))
            && create.contains("\"role\":\"user\""),
        "the create call did not carry the right user and password: {create}"
    );
    assert!(
        create.contains("X-Serverless-Authorization: Bearer node-identity-token"),
        "the create call did not carry the node's own token: {create}"
    );
    assert!(
        curl_calls
            .lines()
            .any(|l| l.contains("-X GET") && l.contains("/api/default/streams")),
        "the ingest user was never asked to read: {curl_calls}"
    );

    for (scene, why, expect_code, expect_text) in [
        (
            Scene {
                read: "200",
                ..good_scene(origin)
            },
            "a user that can read",
            1,
            "not ingest-only",
        ),
        (
            Scene {
                created: "403",
                read: "000",
                ..good_scene(origin)
            },
            "a create the collector refused",
            1,
            "creating the ingest user answered 403",
        ),
        (
            Scene {
                token: "none",
                created: "000",
                read: "000",
                ..good_scene(origin)
            },
            "a token the node cannot mint",
            1,
            "could not mint an identity token",
        ),
        (
            Scene {
                ssh_fails: "1",
                ..good_scene(origin)
            },
            "an unreachable node",
            1,
            "could not be reached over IAP SSH",
        ),
        (
            Scene {
                existing: "versions/1",
                ..good_scene(origin)
            },
            "an already provisioned secret",
            0,
            "already has a version",
        ),
        (
            Scene {
                origin: "https://example.com",
                ..good_scene(origin)
            },
            "a bad origin",
            1,
            "not an https run.app origin",
        ),
    ] {
        let (code, text, stored, args, _, _) = run(&scene);
        assert_eq!(code, Some(expect_code), "{why}: {text}");
        assert!(text.contains(expect_text), "{why}: {text}");
        assert!(stored.is_none(), "{why}: a version was stored");
        if why == "an already provisioned secret" || why == "a bad origin" {
            assert!(
                !args.contains("compute ssh"),
                "{why}: the node was asked anyway"
            );
        }
    }
    // A password that is a command substitution reaches the node as data and
    // runs nothing there: the marker file a `$(touch ..)` would make is absent
    // from the node's working directory (the stub runs it here) and from the
    // stub directory, while the literal text is in the create call and in the
    // stored credential, proving it was carried and not dropped.
    let marker = format!("qip-pwned-{}", std::process::id());
    let hostile = format!("$(touch {marker})aaaaaaaaaaaaaaaaaaaaaaaaaaaa");
    let (code, text, stored, _, _, curl_calls) = run(&Scene {
        openssl_out: &hostile,
        ..good_scene(origin)
    });
    assert_eq!(code, Some(0), "{text}");
    let pwned = [std::path::PathBuf::from(&marker), dir.join(&marker)];
    for path in &pwned {
        let made = path.exists();
        let _ = std::fs::remove_file(path);
        assert!(!made, "the password was run as a command: {path:?} exists");
    }
    let literal = format!("$(touch {marker})");
    assert!(
        curl_calls.contains(&literal),
        "the hostile password never reached the create call: {curl_calls}"
    );
    assert!(stored.is_some(), "the credential was not stored: {text}");
    let _ = std::fs::remove_dir_all(&dir);

    fn good_scene(origin: &str) -> Scene<'_> {
        Scene {
            origin,
            token: "ok",
            created: "200",
            read: "403",
            existing: "",
            ssh_fails: "0",
            openssl_out: "",
        }
    }
}

#[test]
fn the_model_gateway_post_deploy_check_runs_only_read_verbs_and_holds_no_credential() {
    let script = read("scripts/post-deploy/model-gateway.sh");
    let verbs = gcloud_verbs(&script);
    assert!(
        verbs.len() >= 3,
        "premise: the script runs gcloud at least three times: {verbs:?}"
    );
    for (path, _) in &verbs {
        assert!(
            only_read_words(path),
            "`gcloud {path}` is not a read command"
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
    assert!(
        indirect_gcloud(&script).is_empty(),
        "gcloud is run in a way the verb scan cannot see: {:?}",
        indirect_gcloud(&script)
    );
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
        let code = shell_commands(&script);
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
    for (index, account) in ["fleet-worker", "fleet-gateway"].into_iter().enumerate() {
        assert!(script.contains(&format!("serviceAccount:{account}@")));
        assert!(
            tf.contains(&format!("account_id   = \"{account}\"")),
            "account id {index} is not in the fleet root"
        );
    }
    assert!(script.contains("roles/aiplatform.user"));
    assert!(tf.contains("\"roles/aiplatform.user\""));
}

/// The scan itself, on scripts built to evade it. Mutation: read lines one at a
/// time in `shell_commands` - the first assertion fails; drop an entry from
/// `indirect_gcloud`'s list - the matching case fails.
#[test]
fn the_gcloud_scan_sees_a_write_verb_on_a_continued_line_and_indirect_invocation() {
    let split = "x=\"$(gcloud projects \\\n  add-iam-policy-binding p --member=m --role=r)\"\n";
    let verbs = gcloud_verbs(split);
    assert_eq!(verbs.len(), 1, "{verbs:?}");
    assert!(
        verbs[0].0.contains("add-iam-policy-binding") && !only_read_words(&verbs[0].0),
        "a verb on the line after a backslash is still the command's verb: {verbs:?}"
    );
    // Premise: an honest continued read is seen as a read.
    let honest = "x=\"$(gcloud logging read \\\n  'filter' --limit 1)\"\n";
    assert!(only_read_words(&gcloud_verbs(honest)[0].0), "premise");
    // A comment mentioning a write is not a command.
    assert!(gcloud_verbs("# gcloud projects add-iam-policy-binding\n").is_empty());

    assert!(
        indirect_gcloud("gcloud logging read\n").is_empty(),
        "premise: a plain call is direct"
    );
    for evasive in [
        "G=gcloud\n$G projects add-iam-policy-binding p\n",
        "alias g=x\n",
        "gcloud() { :; }\n",
        "eval \"gcloud projects add-iam-policy-binding\"\n",
        "bash -c 'gcloud projects delete p'\n",
        "command gcloud projects delete p\n",
        "echo p | xargs gcloud projects delete\n",
        "gcloud\tprojects delete p\n",
    ] {
        assert!(
            !indirect_gcloud(evasive).is_empty(),
            "`{}` runs gcloud in a way the scan did not flag",
            evasive.trim()
        );
    }
}

/// The check's judgement, run on a stub `gcloud`: it passes only when a
/// forwarded 200 is in the audit log, both connectivity probes read as the
/// plan says, the gateway holds the model-call right and the worker does not.
///
/// Mutation (script lines by their text): drop `|| fail` after the forwarded
/// check, invert the probe comparison, drop `|| fail` after the gateway-holder
/// grep, drop `&& fail` after the worker-holder grep - each fails the case
/// that names it.
#[test]
fn the_model_gateway_check_passes_only_when_a_forwarded_200_both_probes_and_the_iam_split_hold() {
    let dir = std::env::temp_dir().join(format!("qip-gateway-check-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let stub = dir.join("gcloud");
    // The stub honours the flags the script must pass, so dropping one changes
    // the answer and not only the argv: `logging read` prints $LOG_ROW only
    // with --format (without it, the real command prints whole entries the
    // script would not parse as an id; the stub prints nothing, which the
    // script must refuse); `connectivity-tests describe <name>` prints
    // $PROBE_APIS or $PROBE_INTERNET only with --format, else a raw YAML-like
    // description; `get-iam-policy` prints $HOLDERS only with --flatten,
    // --filter and --format all present, else the whole raw policy, in which
    // fleet-worker holds roles/monitoring.viewer (a role the check must not
    // mistake for the model-call right).
    std::fs::write(
        &stub,
        r#"#!/usr/bin/env bash
set -euo pipefail
printf '%s\n' "$*" >> "$ARGV_LOG"
has() { case " $* " in *" $FLAG "*) return 0 ;; *) return 1 ;; esac; }
case "$1 $2" in
  "logging read")
    if FLAG=--format has "$@"; then printf '%s' "$LOG_ROW"; fi ;;
  "network-management connectivity-tests")
    if FLAG=--format has "$@"; then
      case "$4" in
        fleet-egress-to-google-apis) echo "$PROBE_APIS" ;;
        fleet-egress-to-internet) echo "$PROBE_INTERNET" ;;
        *) exit 4 ;;
      esac
    else
      printf 'name: %s\nreachabilityDetails:\n  result: %s\n' "$4" "RAW"
    fi ;;
  "projects get-iam-policy")
    if FLAG=--flatten has "$@" && FLAG=--filter has "$@" && FLAG=--format has "$@"; then
      printf '%s\n' "$HOLDERS"
    else
      printf 'bindings:\n- members:\n  - serviceAccount:fleet-worker@p.iam.gserviceaccount.com\n  role: roles/monitoring.viewer\n- members:\n  - serviceAccount:fleet-gateway@p.iam.gserviceaccount.com\n  role: roles/aiplatform.user\n'
    fi ;;
  *) exit 3 ;;
esac
"#,
    )
    .unwrap();
    std::process::Command::new("chmod")
        .args(["+x", stub.to_str().unwrap()])
        .status()
        .unwrap();
    struct World<'a> {
        log_row: &'a str,
        apis: &'a str,
        internet: &'a str,
        holders: &'a str,
    }
    let good = World {
        log_row: "3f2a-request-id",
        apis: "REACHABLE",
        internet: "UNREACHABLE",
        holders: "serviceAccount:fleet-gateway@p.iam.gserviceaccount.com",
    };
    let argv_log = dir.join("argv.log");
    // The script run against the stub, with the stub's argv log emptied first
    // and `FRESHNESS_HOURS` set only when a case names it.
    let exec_script = |script_path: &std::path::Path, w: &World, hours: Option<&str>| {
        let _ = std::fs::remove_file(&argv_log);
        let mut command = std::process::Command::new("bash");
        if let Some(hours) = hours {
            command.env("FRESHNESS_HOURS", hours);
        }
        let output = command
            .arg(script_path)
            .env("ARGV_LOG", &argv_log)
            .env(
                "PATH",
                format!("{}:{}", dir.display(), std::env::var("PATH").unwrap()),
            )
            .env("LOG_ROW", w.log_row)
            .env("PROBE_APIS", w.apis)
            .env("PROBE_INTERNET", w.internet)
            .env("HOLDERS", w.holders)
            .env("PROJECT", "p")
            .env("REGION", "us-east4")
            .output()
            .unwrap();
        (
            output.status.code(),
            String::from_utf8_lossy(&output.stdout).to_string()
                + &String::from_utf8_lossy(&output.stderr),
        )
    };
    let real_script = root().join("scripts/post-deploy/model-gateway.sh");
    let exec = |w: &World, hours: Option<&str>| exec_script(&real_script, w, hours);
    let run = |w: &World| exec(w, None);
    // Premise first: the all-good world passes, and says it did.
    let (code, out) = run(&good);
    assert_eq!(code, Some(0), "the good world must pass: {out}");
    assert!(
        out.contains("all model-gateway post-deploy checks passed"),
        "{out}"
    );

    // What the script asked gcloud, not only what it did with the answers: a
    // check that dropped its time window, its resource filter or its project
    // would still pass against a stub that answers any question the same way.
    let calls = |log: &std::path::Path| -> Vec<String> {
        std::fs::read_to_string(log)
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    };
    let read_call = |log: &std::path::Path| -> String {
        let all = calls(log);
        let found: Vec<&String> = all
            .iter()
            .filter(|l| l.starts_with("logging read "))
            .collect();
        assert_eq!(found.len(), 1, "exactly one `logging read`: {all:?}");
        found[0].clone()
    };
    let window_secs = |call: &str| -> i64 {
        let marker = "timestamp>=\"";
        let from = call
            .find(marker)
            .unwrap_or_else(|| panic!("the logging read carries no `timestamp>=` clause: {call}"))
            + marker.len();
        let to = from + call[from..].find('"').expect("the timestamp is quoted");
        let then = rfc3339_epoch_secs(&call[from..to]);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        now - then
    };
    let default_call = read_call(&argv_log);
    assert!(
        default_call.contains("resource.type=cloud_run_revision"),
        "{default_call}"
    );
    assert!(default_call.contains("--project p"), "{default_call}");
    let default_window = window_secs(&default_call);
    assert!(
        (24 * 3600 - 120..=24 * 3600 + 120).contains(&default_window),
        "the default window is 24h back, not {default_window}s: {default_call}"
    );
    // The flags, from the recorded argv and not from script text: the stub
    // answers the same question the same way whatever else is asked, so a
    // dropped `--limit 1` (an unbounded read of the audit log), a dropped
    // `--format` (whole entries instead of one id) or a rewritten filter
    // (another service, decision or status counted as the proof) passes
    // unless the call itself is read.
    for needle in [
        "--limit 1",
        "--format value(jsonPayload.id)",
        "jsonPayload.event=model_gateway_request",
        "jsonPayload.decision=forwarded",
        "jsonPayload.upstream_status=200",
        "resource.labels.service_name=fleet-gateway",
    ] {
        assert!(
            delimited(&default_call, needle),
            "the logging read lacks `{needle}`: {default_call}"
        );
    }
    let all = calls(&argv_log);
    // The connectivity tests take the project as a flag; `get-iam-policy`
    // takes it as its positional argument, directly after the verb.
    let connectivity: Vec<&String> = all
        .iter()
        .filter(|l| l.starts_with("network-management connectivity-tests describe"))
        .collect();
    assert_eq!(connectivity.len(), 2, "two connectivity tests: {all:?}");
    for line in &connectivity {
        assert!(line.contains("--project p"), "no --project p: {line}");
        assert!(
            delimited(line, "--format value(reachabilityDetails.result)"),
            "a connectivity describe does not read reachabilityDetails.result: {line}"
        );
    }
    for probe in ["fleet-egress-to-google-apis", "fleet-egress-to-internet"] {
        assert!(
            connectivity.iter().any(|l| delimited(l, probe)),
            "no connectivity describe names {probe}: {connectivity:?}"
        );
    }
    let iam: Vec<&String> = all
        .iter()
        .filter(|l| l.starts_with("projects get-iam-policy"))
        .collect();
    assert_eq!(iam.len(), 1, "{all:?}");
    assert!(
        iam[0].starts_with("projects get-iam-policy p "),
        "get-iam-policy is not asked of project p: {}",
        iam[0]
    );
    for needle in [
        "--flatten bindings[].members",
        "--filter bindings.role=roles/aiplatform.user",
        "--format value(bindings.members)",
    ] {
        assert!(
            delimited(iam[0], needle),
            "get-iam-policy lacks `{needle}`: {}",
            iam[0]
        );
    }
    // A shorter freshness window is passed through, so a hard-coded or
    // dropped window cannot pass.
    let (code, out) = exec(&good, Some("1"));
    assert_eq!(code, Some(0), "{out}");
    let hour_window = window_secs(&read_call(&argv_log));
    assert!(
        (3600 - 120..=3600 + 120).contains(&hour_window),
        "FRESHNESS_HOURS=1 must ask for an hour back, not {hour_window}s"
    );

    let cases: Vec<(&str, World, &str)> = vec![
        (
            "no forwarded request in the audit log",
            World {
                log_row: "",
                ..good
            },
            "no forwarded 200 request",
        ),
        (
            "google-apis probe unreachable",
            World {
                apis: "UNREACHABLE",
                ..good
            },
            "fleet-egress-to-google-apis reads UNREACHABLE, expected REACHABLE",
        ),
        (
            "internet probe reachable",
            World {
                internet: "REACHABLE",
                ..good
            },
            "fleet-egress-to-internet reads REACHABLE, expected UNREACHABLE",
        ),
        (
            "holders lack the gateway",
            World {
                holders: "serviceAccount:somebody-else@p.iam.gserviceaccount.com",
                ..good
            },
            "fleet-gateway does not hold roles/aiplatform.user",
        ),
        (
            "holders include the worker",
            World {
                holders: "serviceAccount:fleet-gateway@p.iam.gserviceaccount.com\nserviceAccount:fleet-worker@p.iam.gserviceaccount.com",
                ..good
            },
            "fleet-worker still holds roles/aiplatform.user",
        ),
    ];
    for (why, world, text) in &cases {
        let (code, out) = run(world);
        assert_eq!(code, Some(1), "{why}: must exit 1: {out}");
        assert!(out.contains("FAIL:") && out.contains(text), "{why}: {out}");
        assert!(
            !out.contains("all model-gateway post-deploy checks passed"),
            "{why}: {out}"
        );
    }
    // Dropped-flag worlds: the script with one flag removed, run against the
    // flag-honouring stub. Each must fail, because the stub then answers as the
    // real command does without the flag. (`--limit 1` is argv-only: no answer
    // the stub could give changes with it, so the argv assertions above hold it.)
    let script_text = std::fs::read_to_string(&real_script).unwrap();
    let mutant_path = dir.join("model-gateway-mutant.sh");
    for (why, from, to) in [
        (
            "logging read without --format",
            "--limit 1 --format 'value(jsonPayload.id)')",
            "--limit 1)",
        ),
        (
            "get-iam-policy without --flatten",
            "  --flatten 'bindings[].members' \\\n",
            "",
        ),
        (
            "get-iam-policy without --filter",
            "  --filter 'bindings.role=roles/aiplatform.user' \\\n",
            "",
        ),
        (
            "get-iam-policy without --format",
            "\\\n  --format 'value(bindings.members)')",
            ")",
        ),
        (
            "a connectivity describe without --format",
            "--project \"$PROJECT\" --format 'value(reachabilityDetails.result)')",
            "--project \"$PROJECT\")",
        ),
    ] {
        assert_eq!(
            script_text.matches(from).count(),
            1,
            "{why}: premise, the flag text to drop is in the script exactly once"
        );
        std::fs::write(&mutant_path, script_text.replace(from, to)).unwrap();
        let (code, out) = exec_script(&mutant_path, &good, None);
        assert_eq!(code, Some(1), "{why}: must exit 1: {out}");
        assert!(
            out.contains("FAIL:") && !out.contains("all model-gateway post-deploy checks passed"),
            "{why}: {out}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// `scripts/post-deploy/ledger-lag-halt.sh` (R12-RES-10127, decisions 33.458 and
/// 33.470) reads the node's own `/metrics` for the ledger-lag halt and tells a
/// node that has read nothing from one that is held.
///
/// The failure it prevents is the check that reads "no series" as "no lag": a
/// node built without the ledger's address, or one that has run no turn, has no
/// `source="ledger_lag"` series, and that is UNMEASURED and passes, not a
/// reading of zero. And a held cell must fail under REQUIRE=1, not be filed
/// under the journal source's series beside it.
///
/// Mutations: match `source=` loosely instead of `"ledger_lag"` (the `journal`
/// case reads as held); treat an absent series as 0 (the UNMEASURED text
/// disappears); drop the REQUIRE branch (the held case passes under REQUIRE=1);
/// drop the empty-node-list refusal (the no-node case passes).
#[test]
fn the_ledger_lag_check_tells_an_unmeasured_node_from_a_held_one_and_fails_a_held_one_only_when_required()
 {
    let dir = std::env::temp_dir().join(format!("qip-ledger-lag-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let stub = dir.join("gcloud");
    // `instances list` prints $NODE_ROWS only when --format is passed (the real
    // command prints a table the script would not parse); `compute ssh` prints
    // $METRICS only when it was asked to tunnel through IAP and to curl the
    // metrics path, else nothing, which the script must refuse.
    std::fs::write(
        &stub,
        r#"#!/usr/bin/env bash
set -euo pipefail
printf '%s\n' "$*" >> "$ARGV_LOG"
has() { case " $* " in *" $FLAG "*) return 0 ;; *) return 1 ;; esac; }
case "$1 $2 $3" in
  "compute instances list")
    case "$*" in *" --format="*) printf '%s' "$NODE_ROWS" ;; esac ;;
  "compute ssh "*)
    if FLAG=--tunnel-through-iap has "$@" && case "$*" in *"curl -sf localhost:8080/metrics"*) true ;; *) false ;; esac; then
      printf '%s' "$METRICS"
    else
      exit 5
    fi ;;
  *) exit 3 ;;
esac
"#,
    )
    .unwrap();
    std::process::Command::new("chmod")
        .args(["+x", stub.to_str().unwrap()])
        .status()
        .unwrap();
    let argv_log = dir.join("argv.log");
    let script = root().join("scripts/post-deploy/ledger-lag-halt.sh");
    let run = |rows: &str, metrics: &str, require: bool| {
        let _ = std::fs::remove_file(&argv_log);
        let mut command = std::process::Command::new("bash");
        if require {
            command.env("REQUIRE", "1");
        }
        let output = command
            .arg(&script)
            .env("ARGV_LOG", &argv_log)
            .env(
                "PATH",
                format!("{}:{}", dir.display(), std::env::var("PATH").unwrap()),
            )
            .env("NODE_ROWS", rows)
            .env("METRICS", metrics)
            .env("PROJECT", "proj-x")
            .env("ENVIRONMENT", "dev")
            .output()
            .unwrap();
        (
            output.status.code(),
            String::from_utf8_lossy(&output.stdout).to_string()
                + &String::from_utf8_lossy(&output.stderr),
        )
    };
    let one_node = "qip-dev-exec-newyork-1-abcd\tus-east4-a\n";
    let series = |source: &str, value: &str| {
        format!(
            "# TYPE qip_edge_halted gauge\nqip_edge_halted{{cell=\"c\",region=\"r\",source=\"{source}\"}} {value}\n"
        )
    };

    // Not held: passes, and says so.
    let (code, out) = run(one_node, &series("ledger_lag", "0"), true);
    assert_eq!(code, Some(0), "a node not held must pass: {out}");
    assert!(out.contains("not held on the ledger"), "{out}");

    // No series at all: UNMEASURED, exit 0, even under REQUIRE=1. Not a pass.
    for require in [false, true] {
        let (code, out) = run(one_node, "# TYPE qip_edge_halted gauge\n", require);
        assert_eq!(
            code,
            Some(0),
            "an unread node must not fail (require={require}): {out}"
        );
        assert!(
            out.contains("UNMEASURED"),
            "an unread node was reported as read: {out}"
        );
        assert!(!out.contains("not held on the ledger"), "{out}");
    }

    // Another halt's series is not this one: the journal source reads 1 and the
    // ledger-lag series is absent, which is UNMEASURED and not held.
    let (code, out) = run(one_node, &series("journal", "1"), true);
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains("UNMEASURED") && !out.contains("HELD"), "{out}");

    // Held: reported without REQUIRE, failed with it.
    let (code, out) = run(one_node, &series("ledger_lag", "1"), false);
    assert_eq!(
        code,
        Some(0),
        "held without REQUIRE=1 is reported, not failed: {out}"
    );
    assert!(out.contains("HELD"), "{out}");
    let (code, out) = run(one_node, &series("ledger_lag", "1"), true);
    assert_eq!(
        code,
        Some(1),
        "a held node under REQUIRE=1 must fail: {out}"
    );
    assert!(out.contains("held on the ledger"), "{out}");

    // A value that is neither 0 nor 1 is refused, not read as either.
    let (code, out) = run(one_node, &series("ledger_lag", "2"), false);
    assert_eq!(code, Some(1), "{out}");

    // No node: nothing to prove, so it fails.
    let (code, out) = run("", &series("ledger_lag", "0"), false);
    assert_eq!(code, Some(1), "no node must fail: {out}");
    assert!(out.contains("none is deployed"), "{out}");

    // What it asked: the project, the IAP tunnel and the node's metrics port.
    let _ = run(one_node, &series("ledger_lag", "0"), false);
    let log = std::fs::read_to_string(&argv_log).unwrap();
    assert!(
        log.contains("compute instances list --project proj-x"),
        "the list is not scoped to the project: {log}"
    );
    assert!(
        log.contains("--tunnel-through-iap") && log.contains("curl -sf localhost:8080/metrics"),
        "the read is not over IAP at the metrics port: {log}"
    );

    // Read-only: no gcloud write verb anywhere in the script.
    let text = read("scripts/post-deploy/ledger-lag-halt.sh");
    for (path, verb) in gcloud_verbs(&text) {
        assert!(
            ["list", "ssh"].contains(&verb.as_str()),
            "ledger-lag-halt.sh runs `gcloud {path}`, which is not a read: {verb}"
        );
    }
    assert!(
        indirect_gcloud(&text).is_empty(),
        "{:?}",
        indirect_gcloud(&text)
    );
}

/// Whether `needle` occurs in `haystack` bounded by whitespace or its ends, so
/// `--limit 1` is not satisfied by `--limit 10` and `upstream_status=200` not
/// by `upstream_status=2001`.
fn delimited(haystack: &str, needle: &str) -> bool {
    haystack.match_indices(needle).any(|(i, _)| {
        let before = haystack[..i].chars().next_back();
        let after = haystack[i + needle.len()..].chars().next();
        before.is_none_or(|c| c.is_whitespace() || c == '"' || c == '(')
            && after.is_none_or(|c| c.is_whitespace() || c == '"' || c == ')')
    })
}

/// Seconds since the epoch of a `YYYY-MM-DDTHH:MM:SSZ` instant, by the
/// civil-days algorithm; panics on any other shape, so a script that changed
/// its timestamp format fails the test that reads it.
fn rfc3339_epoch_secs(text: &str) -> i64 {
    let bytes = text.as_bytes();
    assert!(
        text.len() == 20
            && bytes[4] == b'-'
            && bytes[7] == b'-'
            && bytes[10] == b'T'
            && bytes[13] == b':'
            && bytes[16] == b':'
            && bytes[19] == b'Z',
        "not an RFC3339 UTC instant: {text:?}"
    );
    let n =
        |a: usize, b: usize| -> i64 { text[a..b].parse().unwrap_or_else(|_| panic!("{text:?}")) };
    let (y, m, d) = (n(0, 4), n(5, 7), n(8, 10));
    let (hh, mm, ss) = (n(11, 13), n(14, 16), n(17, 19));
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    days * 86_400 + hh * 3_600 + mm * 60 + ss
}

/// R12-DATA-8014 (reader round r97): `manifest-round-trip.sh` needs
/// `QIP_GCP_ENDPOINT` to be a plaintext egress proxy it can reach, and the only
/// committed hosts that serve one are the execution node and the ledger's VM, on
/// their loopback. The test ties every address the check and its wrapper name to
/// the `gcp` listener the committed bootstrap serves, and each host to running
/// that bootstrap: the script's example, the wrapper's remote end, and the
/// listener cannot drift apart, and the wrapper stays a forward that carries no
/// command and no credential.
///
/// Mutations: change the example port in `manifest-round-trip.sh`; change
/// `REMOTE_PORT` in the wrapper; drop `--tunnel-through-iap`; add a `--command`
/// to the SSH call; pass the token on the wrapper's command line; stop the ledger
/// template running the committed bootstrap.
#[test]
fn the_manifest_round_trip_reaches_an_egress_proxy_a_committed_host_serves() {
    let envoy = read("infrastructure/egress/envoy.yaml");
    let gcp = envoy
        .split("    - name: gcp\n")
        .nth(1)
        .expect("the bootstrap has a gcp listener")
        .split("\n    - name: ")
        .next()
        .unwrap();
    let port: u16 = gcp
        .lines()
        .find_map(|line| line.split("port_value: ").nth(1))
        .and_then(|rest| rest.split(|c: char| !c.is_ascii_digit()).next())
        .and_then(|digits| digits.parse().ok())
        .expect("the gcp listener has a port");
    assert!(
        gcp.contains("address: 127.0.0.1"),
        "premise: the listener is on loopback, which is why a forward is needed"
    );
    // That this listener routes the Spanner path is the Spanner egress patch's
    // (`spanner_egress.rs` ships in it and holds the route); the bootstrap in
    // the tree before it has no such route.

    let script = read("scripts/post-deploy/manifest-round-trip.sh");
    let example = script
        .lines()
        .find_map(|line| {
            line.trim_start_matches("# ")
                .trim()
                .strip_prefix("QIP_GCP_ENDPOINT=http://")
        })
        .expect("the usage names an example QIP_GCP_ENDPOINT")
        .trim_end_matches(" \\");
    assert_eq!(
        example,
        format!("127.0.0.1:{port}"),
        "the script's example endpoint is not an address a committed host serves"
    );
    assert!(
        script.contains("manifest-round-trip-via-node.sh"),
        "the script does not say where it runs"
    );

    let wrapper = read("scripts/post-deploy/manifest-round-trip-via-node.sh");
    assert!(
        wrapper.contains(&format!("REMOTE_PORT={port}\n")),
        "the wrapper forwards to a port other than the listener's {port}"
    );
    assert!(wrapper.contains("--tunnel-through-iap"));
    assert!(wrapper.contains("-N -L \"${LOCAL_PORT}:127.0.0.1:${REMOTE_PORT}\""));
    assert!(
        wrapper.contains(
            "QIP_GCP_ENDPOINT=\"http://127.0.0.1:${LOCAL_PORT}\" \"$here/manifest-round-trip.sh\""
        ),
        "the wrapper does not point the script at the local end of the forward"
    );
    let code: String = wrapper
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");
    for refused in ["--command", "access-token", "TOKEN", "--impersonate"] {
        assert!(
            !code.contains(refused),
            "the wrapper carries `{refused}`: it must forward a port and nothing else"
        );
    }

    // Each host runs the committed bootstrap's proxy.
    let node = read("infrastructure/terraform/modules/execution-node/templates/startup.sh.tftpl");
    assert!(node.contains("ExecStart=/usr/local/bin/envoy -c $EGRESS_DIR/envoy.yaml"));
    let ledger = read("infrastructure/terraform/modules/ledgerd/startup.sh.tftpl");
    assert!(ledger.contains("ExecStart=/usr/local/bin/envoy -c /etc/qip/egress/envoy.yaml"));
    let fabric = read("infrastructure/terraform/fabric.tf");
    assert!(
        fabric.contains("egress_bootstrap = module.egress_proxy.bootstrap"),
        "the ledger module is not handed the committed bootstrap"
    );
}

/// R12-OBS-3118 (decision 33.464): the belief-calibration SLO alert policy
/// queries `qip_belief_brier_score`, and the read-back script declares that
/// series (in SERIES when read back, otherwise in NOT_READ_BACK with the event
/// it needs). The policy is gated on `workload_metrics_exist`, so it exists
/// only after the flip; the script is what tells an empty window from lost
/// data.
///
/// Mutations: drop `qip_belief_brier_score` from NOT_READ_BACK (the declaration
/// assertion fails); point the policy query at another series (the query
/// assertion fails); drop `workload_metrics_exist` from the policy (the gated
/// premise fails).
#[test]
fn the_belief_calibration_slo_policy_series_is_declared_by_the_read_back_script() {
    let module = read("infrastructure/terraform/modules/observability/main.tf");
    let script = read("scripts/post-deploy/central-metrics-export.sh");
    let policy = module
        .split("resource \"google_monitoring_alert_policy\" \"belief_calibration\"")
        .nth(1)
        .expect("premise: the belief_calibration alert policy exists")
        .split("\nresource \"")
        .next()
        .unwrap();
    assert!(
        policy.contains("count = var.workload_metrics_exist"),
        "the calibration policy is not gated on workload_metrics_exist"
    );
    let query = policy
        .lines()
        .find(|line| line.trim_start().starts_with("query"))
        .expect("premise: the policy has a query");
    assert!(
        query.contains("qip_belief_brier_score"),
        "the calibration policy does not query the Brier score series: {query}"
    );
    let words = |key: &str| -> BTreeSet<String> {
        script
            .lines()
            .find_map(|line| line.strip_prefix(key))
            .and_then(|rest| rest.strip_suffix('"'))
            .unwrap_or_else(|| panic!("the script sets {key}"))
            .split_whitespace()
            .map(str::to_string)
            .collect()
    };
    let mut declared = words("SERIES=\"");
    declared.extend(words("NOT_READ_BACK=\""));
    assert!(
        declared.contains("qip_belief_brier_score"),
        "central-metrics-export.sh neither reads back qip_belief_brier_score nor marks it not-read-back"
    );
    assert!(
        script.contains("needs a LEARN cycle with resolved beliefs"),
        "the script does not say what writes the not-read-back calibration series"
    );
}

/// R12-OBS-3118 / R12-OBS-10057 (decision 33.464): the Cloud Monitoring query
/// that reads back what the central binaries pushed. Pinned three ways: every
/// series name is one the binaries record, the descriptor prefix is the one
/// the exporter writes, and the script's verdict follows the answer -- a
/// missing series fails, a failure series that exists fails, and a clean
/// answer passes. qip-fastbrain must not be expected: ADR 0024 gives it no
/// egress proxy.
///
/// Mutations: rename a series (the names assertion fires); change PREFIX (the
/// prefix assertion fires); let a present failure series pass (the failure
/// case passes and fails); drop the generic_task filter (the filter assertion
/// fires).
#[test]
fn the_central_metrics_export_check_reads_back_the_series_the_exporter_pushes() {
    use qip_observability::metrics::names;
    use std::os::unix::fs::PermissionsExt;
    let script = read("scripts/post-deploy/central-metrics-export.sh");
    let words = |key: &str| -> BTreeSet<String> {
        script
            .lines()
            .find_map(|l| l.strip_prefix(key))
            .and_then(|r| r.strip_suffix('"'))
            .unwrap_or_else(|| panic!("the script sets {key}"))
            .split_whitespace()
            .map(str::to_string)
            .collect()
    };
    let series = words("SERIES=\"");
    let absent = words("MUST_BE_ABSENT=\"");
    let not_read_back = words("NOT_READ_BACK=\"");
    let recorded: BTreeSet<String> = [
        names::CYCLES_RUN,
        names::KILL_SWITCH_TRIPPED,
        names::METRICS_EXPORT_REQUESTS,
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    assert_eq!(
        series, recorded,
        "the check must read names the binaries record"
    );
    assert_eq!(
        absent,
        BTreeSet::from([names::METRICS_EXPORT_FAILURES.to_string()]),
        "the one series that must be absent is the exporter's failure counter"
    );
    assert_eq!(
        not_read_back,
        BTreeSet::from([
            names::CENTRAL_OUTCOME_BACKLOG.to_string(),
            names::BELIEF_BRIER_SCORE.to_string(),
        ]),
        "the two stateful central alert series are marked not-read-back, not demanded"
    );
    assert!(
        script.contains("needs a LEARN cycle with resolved beliefs")
            && script.contains("needs a deployed cell report"),
        "the script must say what writes each not-read-back series and when to rerun"
    );
    assert!(
        script.contains(&format!(
            "PREFIX=\"{}\"",
            qip_observability::cloud_monitoring::METRIC_TYPE_PREFIX
        )),
        "the descriptor prefix must be the one the exporter writes"
    );
    assert!(
        script.contains("resource.type=\\\"generic_task\\\""),
        "the filter must name the resource the exporter writes"
    );
    assert!(
        script.contains("qip-fastbrain is deliberately absent") && script.contains("ADR 0024"),
        "the script must say why qip-fastbrain is not expected: it has no egress proxy (ADR 0024) and pushes nothing"
    );

    let dir = std::env::temp_dir().join(format!("qip-central-export-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let stub = |name: &str, body: &str| {
        let path = dir.join(name);
        std::fs::write(&path, format!("#!/usr/bin/env bash\n{body}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    };
    stub("gcloud", "echo stub-token");
    // $MISSING names a series with no point; $PRESENT names one that has one
    // even though it must not.
    stub(
        "curl",
        "case \"$*\" in *\"$MISSING\"*) echo '{}';; \
         *qip_metrics_export_failures_total*) if [ \"${FAILURES:-0}\" = 1 ]; then echo '{\"timeSeries\":[{\"metric\":{}}]}'; else echo '{}'; fi;; \
         *) echo '{\"timeSeries\":[{\"metric\":{}}]}';; esac",
    );
    let run = |missing: &str, failures: &str| {
        let out = std::process::Command::new("bash")
            .arg(root().join("scripts/post-deploy/central-metrics-export.sh"))
            .env(
                "PATH",
                format!("{}:{}", dir.display(), std::env::var("PATH").unwrap()),
            )
            .env("PROJECT", "proj-x")
            .env("MISSING", missing)
            .env("FAILURES", failures)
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
    let (code, text) = run("no-such-series", "0");
    assert_eq!(code, Some(0), "a clean answer passes: {text}");
    for name in &recorded {
        let (code, text) = run(name, "0");
        assert_eq!(code, Some(1), "{name} absent must fail: {text}");
        assert!(
            text.contains(name.as_str()),
            "the failure names {name}: {text}"
        );
    }
    let (code, text) = run("no-such-series", "1");
    assert_eq!(
        code,
        Some(1),
        "a failure series with points must fail: {text}"
    );
    assert!(
        text.contains("pushes are failing"),
        "the failure says why: {text}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

// --- R12-CICD-10045, decision 33.469: the pool's crates fetch ---------------

/// Run `pool-crates-fetch.sh` with `env` and an optional log; returns the exit
/// code and the combined output.
fn pool_check(tag: &str, log: Option<&str>, require: bool) -> (Option<i32>, String) {
    let dir = std::env::temp_dir().join(format!("qip-pool-check-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut command = std::process::Command::new("bash");
    command
        .arg(root().join("scripts/post-deploy/pool-crates-fetch.sh"))
        .current_dir(&dir)
        .env_remove("LOG_FILE")
        .env_remove("BUILD_ID")
        .env_remove("REQUIRE");
    if let Some(text) = log {
        let path = dir.join("build.log");
        std::fs::write(&path, text).unwrap();
        command.env("LOG_FILE", &path);
    }
    if require {
        command.env("REQUIRE", "1");
    }
    let out = command.output().unwrap();
    (
        out.status.code(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

const FETCHED: &str = "Step #0: Updating crates.io index\nStep #0:  Downloading crates ...\nStep #0:  Downloaded serde v1.0.0\nStep #0:    Compiling serde v1.0.0\n";

/// The check is UNMEASURED with exit 0 before any pool build, and fails under
/// `REQUIRE=1`: absent is not a pass. A log with no index fetch and no error (a
/// cached build) is the same. The failure this prevents: a post-deploy check
/// that reads nothing and exits 0 reads, in a run summary, as a measured
/// pool.
///
/// Mutation: make the no-input branch `exit 0` under REQUIRE (the first
/// failure assertion fails), or drop `exit 1` from the unmeasured helper's
/// REQUIRE branch (the cached-build assertion fails).
#[test]
fn the_pool_fetch_check_is_unmeasured_before_a_pool_build_and_fails_under_require() {
    let (code, out) = pool_check("none", None, false);
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains("UNMEASURED"), "{out}");
    let (code, out) = pool_check("none-required", None, true);
    assert_eq!(code, Some(1), "REQUIRE=1 passed with nothing read: {out}");

    let (code, out) = pool_check(
        "cached",
        Some("Step #0: Using cache\nStep #0: Finished\n"),
        false,
    );
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains("UNMEASURED"), "{out}");
    let (code, _) = pool_check("cached-required", Some("Step #0: Using cache\n"), true);
    assert_eq!(code, Some(1), "a cached build satisfied REQUIRE=1");

    let (code, out) = pool_check("empty", Some(""), false);
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains("UNMEASURED"), "{out}");
}

/// A log that shows the index updated and crates fetched passes, with or
/// without REQUIRE; a network error fails always, even beside a fetch line,
/// because a build that needed the network and could not get it is the fault.
///
/// Mutation: drop the network-error branch (the error assertions fail), or
/// accept an index line without a download or compile (the partial-log
/// assertion fails).
#[test]
fn the_pool_fetch_check_passes_a_fetch_and_fails_a_network_error() {
    for require in [false, true] {
        let (code, out) = pool_check("fetched", Some(FETCHED), require);
        assert_eq!(code, Some(0), "a fetch through the pool was refused: {out}");
        assert!(out.starts_with("ok:"), "{out}");
    }
    for error in [
        "Could not resolve host: index.crates.io",
        "error: failed to get `serde` as a dependency",
        "Connection timed out after 30000 milliseconds",
        "warning: spurious network error (3 tries remaining)",
    ] {
        let log = format!("{FETCHED}Step #0: {error}\n");
        let (code, out) = pool_check("error", Some(&log), false);
        assert_eq!(code, Some(1), "`{error}` passed: {out}");
        assert!(out.contains("network error"), "{out}");
    }
    // An index update with nothing fetched afterwards is not a fetch.
    let (code, out) = pool_check("partial", Some("Step #0: Updating crates.io index\n"), true);
    assert_eq!(
        code,
        Some(1),
        "an index line alone satisfied REQUIRE=1: {out}"
    );
}

/// The release step names the check, and the script is the one it names.
#[test]
fn the_release_step_names_the_pool_fetch_check_beside_the_egress_patch() {
    let step = read("docs/archive/blueprint/lanes/wave1210-release-step.md");
    assert!(
        step.contains("scripts/post-deploy/pool-crates-fetch.sh"),
        "the release step does not name the pool fetch check"
    );
    assert!(
        step.contains("wave1204-B131-R12-CICD-10045-build-pool-private-egress-on.patch"),
        "the release step does not name the patch that turns private egress on"
    );
}

// --- R12-CICD-10045, decision 33.521: the pool's npm fetch --------------------

/// Run `pool-npm-fetch.sh` against a saved log, as `pool_check` runs the crates
/// check.
fn npm_check(tag: &str, log: Option<&str>, require: bool) -> (Option<i32>, String) {
    let dir = std::env::temp_dir().join(format!("qip-npm-check-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut command = std::process::Command::new("bash");
    command
        .arg(root().join("scripts/post-deploy/pool-npm-fetch.sh"))
        .current_dir(&dir)
        .env_remove("LOG_FILE")
        .env_remove("BUILD_ID")
        .env_remove("REQUIRE");
    if let Some(text) = log {
        let path = dir.join("build.log");
        std::fs::write(&path, text).unwrap();
        command.env("LOG_FILE", &path);
    }
    if require {
        command.env("REQUIRE", "1");
    }
    let out = command.output().unwrap();
    (
        out.status.code(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

const NPM_ADDED: &str = "Step #0: #9 12.3 added 444 packages in 19s\nStep #0: #9 DONE 19.4s\n";

/// Before any pool build, a cached build and an empty log are UNMEASURED and
/// exit 0, and fail under `REQUIRE=1`: absent is not a pass. The failure this
/// prevents: a check that reads nothing and exits 0 reads, in a run summary, as
/// a measured pool.
///
/// Mutation: make the no-input branch or the cached branch `exit 0` under
/// REQUIRE; accept `added 0 packages` as a fetch.
#[test]
fn the_pool_npm_check_is_unmeasured_before_a_build_and_fails_under_require() {
    let (code, out) = npm_check("none", None, false);
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains("UNMEASURED"), "{out}");
    let (code, _) = npm_check("none-required", None, true);
    assert_eq!(code, Some(1), "REQUIRE=1 passed with nothing read");
    for (tag, log) in [
        ("cached", "Step #0: #9 CACHED\n"),
        ("empty", ""),
        (
            "zero",
            "Step #0: #9 up to date, audited 1 package\nStep #0: #9 added 0 packages in 1s\n",
        ),
    ] {
        let (code, out) = npm_check(tag, Some(log), false);
        assert_eq!(code, Some(0), "{tag}: {out}");
        assert!(out.contains("UNMEASURED"), "{tag}: {out}");
        let (code, _) = npm_check(tag, Some(log), true);
        assert_eq!(code, Some(1), "{tag} satisfied REQUIRE=1");
    }
}

/// A log that shows npm adding packages passes with or without REQUIRE; a
/// network error fails always, even beside the added line.
///
/// Mutation: drop the network-error branch (the error assertions fail), or
/// match the word `added` without a count.
#[test]
fn the_pool_npm_check_passes_a_fetch_and_fails_a_network_error() {
    for require in [false, true] {
        let (code, out) = npm_check("added", Some(NPM_ADDED), require);
        assert_eq!(code, Some(0), "a fetch through the pool was refused: {out}");
        assert!(out.starts_with("ok:"), "{out}");
    }
    for error in [
        "npm error code ENOTFOUND",
        "npm ERR! code ETIMEDOUT",
        "npm error network request to https://registry.npmjs.org/next failed, reason: connect ECONNREFUSED",
        "npm error code EAI_AGAIN",
        "curl: Could not resolve host: registry.npmjs.org",
        "WARNING: fetching https://dl-cdn.alpinelinux.org/alpine/v3.24/main: temporary error (try again later)",
        "ERROR: https://dl-cdn.alpinelinux.org/alpine/v3.24/main: network error",
        "ERROR: unable to select packages:",
    ] {
        let log = format!("{NPM_ADDED}Step #0: {error}\n");
        let (code, out) = npm_check("error", Some(&log), false);
        assert_eq!(code, Some(1), "`{error}` passed: {out}");
        assert!(out.contains("network error"), "{out}");
    }
    // A successful apk transaction beside the npm fetch is not an error.
    let apk_ok = format!(
        "{NPM_ADDED}Step #0: fetch https://dl-cdn.alpinelinux.org/alpine/v3.24/main/x86_64/APKINDEX.tar.gz\nStep #0: OK: 31 MiB in 24 packages\n"
    );
    let (code, out) = npm_check("apk-ok", Some(&apk_ok), true);
    assert_eq!(code, Some(0), "a good apk run failed the check: {out}");
    let (code, out) = npm_check("word", Some("Step #0: added some things\n"), true);
    assert_eq!(
        code,
        Some(1),
        "the word added alone satisfied REQUIRE=1: {out}"
    );
}

/// Reading a build by id goes through `gcloud builds log <id> --project <p>
/// --region <r>`, which a stub answers; a log that cannot be read fails, and so
/// does a bad id, a bad project or a bad region before gcloud is asked at all.
///
/// Mutation: ignore gcloud's exit status (the unreadable case passes), or drop
/// the argument checks (the bad-id cases pass).
#[test]
fn the_pool_npm_check_reads_a_build_by_id_through_gcloud_and_refuses_what_it_cannot_read() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("qip-npm-gcloud-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let argv = dir.join("argv");
    let stub = dir.join("gcloud");
    std::fs::write(
        &stub,
        format!(
            "#!/usr/bin/env bash\nprintf '%s\\n' \"$*\" >> {argv}\n[ \"$LOG_FAILS\" = 1 ] && exit 1\nprintf '%s' \"$LOG_TEXT\"\n",
            argv = argv.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&stub, std::fs::Permissions::from_mode(0o755)).unwrap();
    let script = root().join("scripts/post-deploy/pool-npm-fetch.sh");
    let run = |build: &str, project: &str, region: &str, fails: &str, text: &str| {
        let _ = std::fs::remove_file(&argv);
        let (code, out) = run_with_stub_gcloud(
            &script,
            &dir,
            &[
                ("BUILD_ID", build),
                ("PROJECT", project),
                ("REGION", region),
                ("REQUIRE", "1"),
                ("LOG_FAILS", fails),
                ("LOG_TEXT", text),
            ],
        );
        (
            code,
            out,
            std::fs::read_to_string(&argv).unwrap_or_default(),
        )
    };
    let id = "0a1b2c3d-4e5f-6789-abcd-ef0123456789";
    let (code, out, args) = run(id, "proj-x", "us-east4", "0", NPM_ADDED);
    assert_eq!(code, Some(0), "{out}");
    assert!(out.starts_with("ok:"), "{out}");
    assert!(
        args.contains(&format!(
            "builds log {id} --project proj-x --region us-east4"
        )),
        "gcloud was not asked for that build: {args}"
    );
    let (code, out, _) = run(id, "proj-x", "us-east4", "1", "");
    assert_eq!(code, Some(1), "an unreadable log passed: {out}");
    assert!(out.contains("could not be read"), "{out}");
    for (build, project, region) in [
        ("not an id", "proj-x", "us-east4"),
        (id, "Proj X", "us-east4"),
        (id, "proj-x", "us east"),
    ] {
        let (code, out, args) = run(build, project, region, "0", NPM_ADDED);
        assert_eq!(code, Some(1), "{build}/{project}/{region}: {out}");
        assert!(args.is_empty(), "gcloud was asked anyway: {args}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The release step names the npm check beside the crates one.
#[test]
fn the_release_step_names_the_pool_npm_check_beside_the_crates_check() {
    let step = read("docs/archive/blueprint/lanes/wave1210-release-step.md");
    assert!(
        step.contains("scripts/post-deploy/pool-npm-fetch.sh"),
        "the release step does not name the pool npm check"
    );
}

// --- R12-CICD-9115, decision 33.486: the canary-revert drill ------------------

/// A scratch checkout with an api manifest holding `traffic` percentages and,
/// when `record` is given, the incident record for promotion `p1`.
fn drill_checkout(tag: &str, percents: (u32, u32), record: Option<&str>) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("qip-drill-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let env = dir.join("infrastructure/gitops/envs/dev");
    std::fs::create_dir_all(&env).unwrap();
    std::fs::write(
        env.join("api.yaml"),
        format!(
            "spec:\n  location: us-east4\n  traffic:\n  - type: T\n    revision: r\n    percent: {}\n    tag: stable\n  - type: T\n    revision: r2\n    percent: {}\n    tag: standby\n  template:\n    revision: r2\n",
            percents.0, percents.1
        ),
    )
    .unwrap();
    if let Some(text) = record {
        let incidents = dir.join("infrastructure/gitops/incidents");
        std::fs::create_dir_all(&incidents).unwrap();
        std::fs::write(incidents.join("dev-p1.yaml"), text).unwrap();
    }
    dir
}

fn drill(dir: &PathBuf, promotion: Option<&str>, require: bool) -> (Option<i32>, String) {
    let mut command = std::process::Command::new("bash");
    command
        .arg(root().join("scripts/post-deploy/canary-revert-drill.sh"))
        .current_dir(dir)
        .env_remove("PROMOTION")
        .env_remove("REQUIRE")
        .env("ENVIRONMENT", "dev");
    if let Some(name) = promotion {
        command.env("PROMOTION", name);
    }
    if require {
        command.env("REQUIRE", "1");
    }
    let out = command.output().unwrap();
    (
        out.status.code(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

/// The drill's post-deploy read: UNMEASURED with exit 0 before any drill (and
/// exit 1 under `REQUIRE=1`), ok only when the record is open and traffic is
/// 100/0, and a failure when a record exists beside traffic left on the canary
/// or a closed record.
///
/// Mutation: accept any percentages (the 90/10 assertion fails); drop the
/// `state: open` check (the closed-record assertion fails); make the missing-
/// record branch `exit 0` under REQUIRE (the required assertion fails).
#[test]
fn the_canary_revert_drill_reads_unmeasured_ok_and_fail_apart() {
    let open = "record: canary-revert\nstate: open\n";
    let (code, out) = drill(&drill_checkout("none", (100, 0), None), None, false);
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains("UNMEASURED"), "{out}");
    let (code, _) = drill(&drill_checkout("none-r", (100, 0), None), None, true);
    assert_eq!(code, Some(1), "REQUIRE=1 passed with no promotion named");
    let (code, out) = drill(
        &drill_checkout("norecord", (100, 0), None),
        Some("p1"),
        false,
    );
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains("UNMEASURED"), "{out}");
    let (code, _) = drill(
        &drill_checkout("norecord-r", (100, 0), None),
        Some("p1"),
        true,
    );
    assert_eq!(code, Some(1), "REQUIRE=1 passed with no record");

    let (code, out) = drill(
        &drill_checkout("ok", (100, 0), Some(open)),
        Some("p1"),
        true,
    );
    assert_eq!(code, Some(0), "{out}");
    assert!(out.starts_with("ok:"), "{out}");

    let (code, out) = drill(
        &drill_checkout("left", (90, 10), Some(open)),
        Some("p1"),
        false,
    );
    assert_eq!(code, Some(1), "a canary left at 10% passed: {out}");
    let (code, _) = drill(
        &drill_checkout(
            "closed",
            (100, 0),
            Some("record: canary-revert\nstate: closed\n"),
        ),
        Some("p1"),
        false,
    );
    assert_eq!(code, Some(1), "a closed record passed");
}

/// The node-metrics check once read `qip_telemetry_export_*` while the drain
/// records `qip_observability_export_*`, so against a real node both counters
/// were absent and the check could never decide. Its fixture used the same
/// wrong names, so the script test passed. This ties the two names the script
/// reads to the constants the drain records, so a rename on either side fails
/// here rather than reading as UNMEASURED forever.
#[test]
fn the_node_metrics_check_reads_the_series_names_the_drain_records() {
    let constants = std::fs::read_to_string(
        root().join("backend/crates/libs/qip-observability/src/metrics.rs"),
    )
    .expect("metrics.rs");
    let script = std::fs::read_to_string(root().join("scripts/post-deploy/node-metrics-arrive.sh"))
        .expect("script");
    let recorded = |constant: &str| -> String {
        let line = constants
            .lines()
            .find(|l| l.contains(&format!("pub const {constant}: &str")))
            .unwrap_or_else(|| panic!("{constant} is no longer declared"));
        line.split('"').nth(1).expect("a quoted name").to_string()
    };
    for constant in ["TELEMETRY_EXPORT_ATTEMPTS", "TELEMETRY_EXPORT_FAILURES"] {
        let name = recorded(constant);
        assert!(
            script.contains(&format!("series {name})")),
            "node-metrics-arrive.sh must read {name} (the {constant} constant)"
        );
    }
}

/// R12-FABRIC-10016 (decisions 33.125, 33.501): the SRV-source check reads the
/// node's own `qip_fabric_address_source` gauge over IAP SSH and says whether
/// the rung in force is the record. A stub `gcloud` records its argv and answers
/// with a chosen scrape: srv=1 passes; configured or cached is UNMEASURED and a
/// failure under `REQUIRE_SRV=1`; an absent series is UNMEASURED and a failure
/// under it; an unreachable node fails. The stub asserts the command asks the
/// node for `/metrics` through the IAP tunnel and nothing else.
///
/// Mutation: read `configured` as the srv value (the configured-rung case
/// passes); drop the REQUIRE_SRV branch (the strict cases fail).
#[test]
fn the_srv_source_check_reads_the_rung_the_node_reports() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("qip-srv-source-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let argv = dir.join("argv");
    let path = dir.join("gcloud");
    std::fs::write(
        &path,
        format!(
            "#!/usr/bin/env bash\nprintf '%s\\n' \"$*\" >> {}\n[ \"$SCRAPE\" = UNREACHABLE ] && exit 1\nprintf '%b' \"$SCRAPE\"\n",
            argv.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    let run = |scrape: &str, strict: &str| {
        run_with_stub_gcloud(
            &root().join("scripts/post-deploy/fabric-srv-source.sh"),
            &dir,
            &[
                ("PROJECT", "proj-x"),
                ("ZONE", "us-east4-a"),
                ("INSTANCE", "qip-dev-exec-newyork-1-ab12"),
                ("SCRAPE", scrape),
                ("REQUIRE_SRV", strict),
            ],
        )
    };
    let gauge = |srv: u8, cached: u8, configured: u8| {
        format!(
            r#"qip_fabric_address_source{{source="srv"}} {srv}\nqip_fabric_address_source{{source="cached"}} {cached}\nqip_fabric_address_source{{source="configured"}} {configured}\n"#
        )
    };
    for strict in ["0", "1"] {
        let (code, text) = run(&gauge(1, 0, 0), strict);
        assert_eq!(code, Some(0), "{text}");
        assert!(text.contains("SRV record"), "{text}");
    }
    let (code, text) = run(&gauge(0, 0, 1), "0");
    assert_eq!(code, Some(0), "{text}");
    assert!(
        text.contains("UNMEASURED") && text.contains("configured rung"),
        "{text}"
    );
    let (code, text) = run(&gauge(0, 0, 1), "1");
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("configured rung"), "{text}");
    let (code, text) = run(&gauge(0, 1, 0), "1");
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("cached rung"), "{text}");
    let (code, text) = run("# TYPE x gauge\\nx 1\\n", "0");
    assert_eq!(code, Some(0), "{text}");
    assert!(
        text.contains("UNMEASURED: qip_fabric_address_source is absent"),
        "{text}"
    );
    let (code, _) = run("# TYPE x gauge\\nx 1\\n", "1");
    assert_eq!(code, Some(1), "an absent series passed under REQUIRE_SRV=1");
    let (code, text) = run("UNREACHABLE", "0");
    assert_eq!(code, Some(1), "{text}");
    let recorded = std::fs::read_to_string(&argv).unwrap();
    assert!(
        recorded.lines().all(|l| l.contains("--tunnel-through-iap")
            && l.contains("localhost:8080/metrics")
            && l.starts_with("compute ssh qip-dev-exec-newyork-1-ab12")),
        "the check asked the node for something other than its metrics over IAP: {recorded}"
    );
    // Series names must agree with the node's recording code.
    let constants = std::fs::read_to_string(
        root().join("backend/crates/libs/qip-observability/src/metrics.rs"),
    )
    .unwrap();
    assert!(
        constants
            .contains("pub const FABRIC_ADDRESS_SOURCE: &str = \"qip_fabric_address_source\";"),
        "the series the check reads is no longer the one the node records"
    );
}

/// R12-GCP-10060 (decisions 33.452, 33.463, 33.467), by behaviour and not by the
/// words in the script. A stub `gcloud` answers per test name and records its
/// argv, and the reader is run against five situations: (a) the API test cannot
/// be described, or reads anything but REACHABLE; (b) a forbidden-path test
/// sourced from the API's probe address exists; (c) a labelled test's analysis
/// disagrees with its label, or an advisory test expects UNREACHABLE; (d) a
/// machine exists and no governed test was read as UNREACHABLE; (e) no machine
/// exists, which is UNMEASURED and a failure only under `REQUIRE_FORBIDDEN=1`.
/// The recorded argv holds the reader to read-only verbs, to the project it was
/// given and to the filters that name the environment's tests.
///
/// Mutation: make the label comparison pass every result (case c fails to fail);
/// drop the machines check (case d); drop the API-name check (case b).
#[test]
fn the_connectivity_reader_fails_each_wrong_state_and_only_reads() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("qip-conn-reader-states-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let argv = dir.join("argv");
    let path = dir.join("gcloud");
    std::fs::write(
        &path,
        format!(
            r#"#!/usr/bin/env bash
printf '%s\n' "$*" >> {argv}
case "$*" in
  *"connectivity-tests describe "*)
    name="$(printf '%s' "$*" | sed -E 's/.*connectivity-tests describe ([^ ]+).*/\1/')"
    printf '%s\n' "$RESULTS" | awk -F= -v n="$name" '$1 == n {{ print $2; found=1 }} END {{ exit found ? 0 : 1 }}'
    ;;
  *"connectivity-tests list"*"api-to-internet"*) printf '%b' "$INTERNET" ;;
  *"connectivity-tests list"*"labels.expect"*) printf '%b' "$ROWS" ;;
  *"compute instances list"*) printf '%b' "$MACHINES" ;;
  *) exit 1 ;;
esac
"#,
            argv = argv.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    struct Scene<'a> {
        results: &'a str,
        internet: &'a str,
        rows: &'a str,
        machines: &'a str,
        strict: &'a str,
    }
    let run = |scene: &Scene| {
        run_with_stub_gcloud(
            &root().join(PROBE_READER),
            &dir,
            &[
                ("PROJECT", "proj-x"),
                ("ENVIRONMENT", "dev"),
                ("RESULTS", scene.results),
                ("INTERNET", scene.internet),
                ("ROWS", scene.rows),
                ("MACHINES", scene.machines),
                ("REQUIRE_FORBIDDEN", scene.strict),
            ],
        )
    };
    let good_api = "qip-dev-api-to-google-apis=REACHABLE";
    let rows = "qip-dev-api-to-google-apis\treachable\tadvisory\\nqip-dev-broker-to-internet\tunreachable\t\\n";
    let both = format!("{good_api}\nqip-dev-broker-to-internet=UNREACHABLE");

    // The admitting scene: a machine, its governed forbidden test read UNREACHABLE.
    let (code, text) = run(&Scene {
        results: &both,
        internet: "",
        rows,
        machines: "qip-event-fabric-broker-10-0-36-10\\n",
        strict: "0",
    });
    assert_eq!(code, Some(0), "{text}");
    assert!(
        text.contains("1 governed forbidden-path test(s) read UNREACHABLE"),
        "{text}"
    );

    // (a) the API test cannot be described, or reads something else.
    let (code, text) = run(&Scene {
        results: "qip-dev-broker-to-internet=UNREACHABLE",
        internet: "",
        rows,
        machines: "",
        strict: "0",
    });
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("cannot be described"), "{text}");
    let (code, text) = run(&Scene {
        results: "qip-dev-api-to-google-apis=UNREACHABLE",
        internet: "",
        rows,
        machines: "",
        strict: "0",
    });
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("expected REACHABLE"), "{text}");

    // (b) the forbidden-path test from the API's probe address exists.
    let (code, text) = run(&Scene {
        results: &both,
        internet: "projects/p/locations/global/connectivityTests/qip-dev-api-to-internet\\n",
        rows,
        machines: "",
        strict: "0",
    });
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("qip-dev-api-to-internet exists"), "{text}");

    // (c) a label the analysis contradicts; an advisory test that expects UNREACHABLE.
    let (code, text) = run(&Scene {
        results: &format!("{good_api}\nqip-dev-broker-to-internet=REACHABLE"),
        internet: "",
        rows,
        machines: "",
        strict: "0",
    });
    assert_eq!(code, Some(1), "{text}");
    assert!(
        text.contains("qip-dev-broker-to-internet reads REACHABLE, its label says UNREACHABLE"),
        "{text}"
    );
    let advisory_forbidden =
        "qip-dev-api-to-google-apis\treachable\tadvisory\\nqip-dev-x\tunreachable\tadvisory\\n";
    let (code, text) = run(&Scene {
        results: &format!("{both}\nqip-dev-x=UNREACHABLE"),
        internet: "",
        rows: advisory_forbidden,
        machines: "",
        strict: "0",
    });
    assert_eq!(code, Some(1), "{text}");
    assert!(
        text.contains("is advisory and expects UNREACHABLE"),
        "{text}"
    );

    // (d) a machine and no governed forbidden path read: the advisory probe alone proves nothing.
    let (code, text) = run(&Scene {
        results: good_api,
        internet: "",
        rows: "qip-dev-api-to-google-apis\treachable\tadvisory\\n",
        machines: "qip-event-fabric-broker-10-0-36-10\\n",
        strict: "0",
    });
    assert_eq!(code, Some(1), "{text}");
    assert!(
        text.contains("no governed forbidden-path test was read as UNREACHABLE"),
        "{text}"
    );

    // (e) no machine: UNMEASURED, and a failure only when required.
    let no_machine = Scene {
        results: good_api,
        internet: "",
        rows: "qip-dev-api-to-google-apis\treachable\tadvisory\\n",
        machines: "",
        strict: "0",
    };
    let (code, text) = run(&no_machine);
    assert_eq!(code, Some(0), "{text}");
    assert!(text.contains("UNMEASURED"), "{text}");
    let (code, text) = run(&Scene {
        strict: "1",
        ..no_machine
    });
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("REQUIRE_FORBIDDEN=1"), "{text}");

    // Every call the reader made is a read, against the given project, and the
    // two lists are filtered to this environment's tests by name.
    let recorded = std::fs::read_to_string(&argv).unwrap();
    for line in recorded.lines() {
        assert!(
            line.starts_with("network-management connectivity-tests describe ")
                || line.starts_with("network-management connectivity-tests list ")
                || line.starts_with("compute instances list "),
            "the reader ran something that is not a describe or a list: {line}"
        );
        assert!(
            line.contains("--project proj-x"),
            "the reader did not name its project: {line}"
        );
    }
    assert!(
        recorded.contains("name~/qip-dev-api-to-internet$")
            && recorded.contains("labels.expect:* AND name~/qip-dev-"),
        "the reader's filters no longer name the environment's tests: {recorded}"
    );
}

/// Run `script` with a stub `gcloud` first on a PATH that holds no real one, and
/// try again when the shell reports the stub missing (exit 127). A stub written a
/// moment ago can be refused by the kernel as "text file busy" while another test
/// thread is between its fork and its exec, and with the real PATH the shell then
/// fell through to the machine's own `gcloud` and called Google; with this PATH
/// the same race is a 127 that is retried and never a network call.
fn run_with_stub_gcloud(
    script: &std::path::Path,
    stub_dir: &std::path::Path,
    environment: &[(&str, &str)],
) -> (Option<i32>, String) {
    for _ in 0..20 {
        let out = std::process::Command::new("bash")
            .arg(script)
            .env("PATH", format!("{}:/usr/bin:/bin", stub_dir.display()))
            .envs(environment.iter().copied())
            .output()
            .unwrap();
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        if out.status.code() == Some(127) && text.contains("gcloud") {
            std::thread::sleep(std::time::Duration::from_millis(50));
            continue;
        }
        return (out.status.code(), text);
    }
    panic!("the stub gcloud was never executable: {script:?}");
}

/// R12-GCP-8056 to 8058 (decisions 33.467, 33.500). The hub reader accepts a
/// star-only deployment under `REQUIRE_NCC=1` (the star patch is released before
/// the latency one), refuses a star with no centre or no edge, a latency hub
/// with one spoke, and a hub of the wrong topology, and says UNMEASURED with no
/// hub unless required. A stub `gcloud` answers the hub and spoke lists.
///
/// Mutation: demand the latency hub under REQUIRE_NCC=1 (the star-only case
/// fails); drop the centre check (the no-centre case passes).
#[test]
fn the_hub_reader_accepts_a_star_alone_and_refuses_a_broken_one() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("qip-ncc-hubs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("gcloud");
    std::fs::write(
        &path,
        r#"#!/usr/bin/env bash
case "$*" in
  *"hubs list"*) printf '%b' "$HUBS" ;;
  *"spokes list"*"qip-dev-services"*) printf '%b' "$STAR_SPOKES" ;;
  *"spokes list"*"qip-dev-latency"*) printf '%b' "$LATENCY_SPOKES" ;;
  *) exit 1 ;;
esac
"#,
    )
    .unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    let run = |hubs: &str, star: &str, latency: &str, strict: &str| {
        run_with_stub_gcloud(
            &root().join("scripts/post-deploy/ncc-hubs.sh"),
            &dir,
            &[
                ("PROJECT", "proj-x"),
                ("ENVIRONMENT", "dev"),
                ("HUBS", hubs),
                ("STAR_SPOKES", star),
                ("LATENCY_SPOKES", latency),
                ("REQUIRE_NCC", strict),
            ],
        )
    };
    let star_hub = "qip-dev-services\tSTAR\\n";
    let star_ok = "engineering\tcenter\\nservice\tedge\\ndata\tedge\\n";
    // The star alone passes in both modes.
    for strict in ["0", "1"] {
        let (code, text) = run(star_hub, star_ok, "", strict);
        assert_eq!(code, Some(0), "{text}");
        assert!(text.contains("STAR with 1 center and 2 edge"), "{text}");
    }
    // A star with no centre, or no edge.
    let (code, text) = run(star_hub, "service\tedge\\ndata\tedge\\n", "", "1");
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("no center spoke"), "{text}");
    let (code, text) = run(star_hub, "engineering\tcenter\\n", "", "1");
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("no edge spoke"), "{text}");
    // The wrong topology.
    let (code, text) = run("qip-dev-services\tMESH\\n", star_ok, "", "1");
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("not STAR"), "{text}");
    // The latency mesh needs two spokes.
    let both = format!("{star_hub}qip-dev-latency\tMESH\\n");
    let (code, text) = run(&both, star_ok, "us-east4\t\\n", "1");
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("joins at least two regions"), "{text}");
    let (code, text) = run(&both, star_ok, "us-east4\t\\nus-central1\t\\n", "1");
    assert_eq!(code, Some(0), "{text}");
    assert!(text.contains("MESH of 2 spokes"), "{text}");
    // No hub: UNMEASURED, and a failure only when required.
    let (code, text) = run("", "", "", "0");
    assert_eq!(code, Some(0), "{text}");
    assert!(text.contains("UNMEASURED"), "{text}");
    let (code, text) = run("", "", "", "1");
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("REQUIRE_NCC=1"), "{text}");
}

/// R12-FABRIC-8092 (ADR 0764, decisions 33.494 and 33.499): the probe script runs
/// the node's `probe-archive` over IAP SSH as the node's own unit environment and
/// maps its last verdict line to an exit status: PROVEN passes, REFUSED fails,
/// UNMEASURED passes unless `REQUIRE_PROBE=1`, a node that cannot be asked is
/// UNMEASURED and a failure under the switch, and an answer with no verdict
/// fails. The stub records its argv, which must be one IAP SSH command running
/// the one subcommand and nothing else.
///
/// Mutation: treat UNMEASURED as a failure without the switch (the second case
/// fails); drop the REFUSED arm (the third); run another command (the argv
/// assertion).
#[test]
fn the_archive_probe_script_maps_the_nodes_verdict_to_its_exit_status() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("qip-archive-probe-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let argv = dir.join("argv");
    let path = dir.join("gcloud");
    std::fs::write(
        &path,
        format!(
            "#!/usr/bin/env bash\nprintf '%s\\n' \"$*\" >> {}\nprintf '%b' \"$ANSWER\"\nexit \"${{EXIT:-0}}\"\n",
            argv.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    let run = |answer: &str, exit: &str, strict: &str| {
        run_with_stub_gcloud(
            &root().join("scripts/post-deploy/fabric-archive-probe.sh"),
            &dir,
            &[
                ("PROJECT", "proj-x"),
                ("ZONE", "us-east4-a"),
                ("INSTANCE", "qip-dev-exec-newyork-1-ab12"),
                ("ANSWER", answer),
                ("EXIT", exit),
                ("REQUIRE_PROBE", strict),
            ],
        )
    };
    let facts = "probe: epoch 7\\nprobe: first produce at offset 0 (high watermark 1)\\n";
    let (code, text) = run(
        &format!("{facts}PROVEN: the retry was kept once\\n"),
        "0",
        "0",
    );
    assert_eq!(code, Some(0), "{text}");
    assert!(
        text.contains("ok: the broker kept the retry once"),
        "{text}"
    );
    for strict in ["0", "1"] {
        let (code, text) = run(&format!("{facts}PROVEN: x\\n"), "0", strict);
        assert_eq!(code, Some(0), "{text}");
    }
    let unmeasured = format!("{facts}UNMEASURED: the archive covers offsets below 0\\n");
    let (code, text) = run(&unmeasured, "0", "0");
    assert_eq!(code, Some(0), "{text}");
    assert!(text.contains("UNMEASURED"), "{text}");
    let (code, text) = run(&unmeasured, "0", "1");
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("REQUIRE_PROBE=1"), "{text}");
    // The node's own refusal exits 1 and prints REFUSED last.
    let (code, text) = run(
        &format!("{facts}REFUSED: the retry was not kept\\n"),
        "1",
        "0",
    );
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("retry or archive path is wrong"), "{text}");
    // A node that cannot be asked: UNMEASURED, a failure under the switch.
    let (code, text) = run("ssh: connect failed\\n", "255", "0");
    assert_eq!(code, Some(0), "{text}");
    assert!(text.contains("could not be asked to probe"), "{text}");
    let (code, _) = run("ssh: connect failed\\n", "255", "1");
    assert_eq!(code, Some(1));
    // Success with no verdict is not a pass.
    let (code, text) = run("hello\\n", "0", "0");
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("no verdict"), "{text}");
    let recorded = std::fs::read_to_string(&argv).unwrap();
    assert!(
        recorded
            .lines()
            .all(|l| l.starts_with("compute ssh qip-dev-exec-newyork-1-ab12")
                && l.contains("--tunnel-through-iap")
                && l.contains("/usr/local/bin/qip-edge-node probe-archive --quiet")
                && l.contains("-p EnvironmentFile=/etc/qip/execution-node/node.env")
                && l.contains("--uid=qip-node")),
        "the probe ran something other than the node's subcommand under the node's identity: {recorded}"
    );
}

/// R12-FABRIC-1027 (decisions 33.475, 33.490, 33.512, 33.520). The shippers' check
/// reads the broker, not the brains. Both brains are internal-ingress with no
/// invoker an operator holds, so a check on their run.app address exits 1 whether
/// or not they ship; the broker counts what it accepted by identity, and the check
/// reads that on the broker machine over IAP SSH. It says UNMEASURED, exit 0, before
/// a shipper has shipped (a failure only under `REQUIRE_CLIENTS=1`), and a failure
/// for a broker that cannot be read, one that is not a fabricd, and a shipper
/// whose produce was refused and never accepted.
///
/// Three things are held to the tree: the two identities are the desk fragment's
/// produce grants; the series is a name the broker records; the port is the broker
/// module's `health_port` default on the loopback address the startup template
/// serves it on, so the script and the template cannot drift.
///
/// Mutation: point the check at the brains' URL again (the no-run.app assertion
/// fails); change the default port; read `qip-api`; drop the refused arm; read an
/// unreachable broker as UNMEASURED; drop the REQUIRE arm.
#[test]
fn the_shippers_check_reads_the_broker_and_tells_unmeasured_from_failed() {
    use std::os::unix::fs::PermissionsExt;
    let script_path = root().join("scripts/post-deploy/fabric-service-clients.sh");
    let script = read("scripts/post-deploy/fabric-service-clients.sh");
    let code: String = script
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");
    // Not the brains, not an invoker, not a token for a service.
    for forbidden in [
        "run.app",
        "run services",
        "print-identity-token",
        "fastbrain",
        "deepbrain",
        "api",
    ] {
        assert!(
            !code.contains(forbidden),
            "the check reads `{forbidden}`: the brains are internal-ingress and qip-api never ships"
        );
    }
    assert!(
        code.contains("gcloud compute ssh \"$INSTANCE\"") && code.contains("--tunnel-through-iap")
    );

    // The identities are the fragment's produce grants.
    let fragment: serde_json::Value = serde_json::from_str(&read(
        "infrastructure/event-fabric/desk-operations.stream.json",
    ))
    .unwrap();
    let producers: std::collections::BTreeSet<String> = fragment["grants"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|grant| grant["permission"] == "produce")
        .map(|grant| grant["identity"].as_str().unwrap().to_string())
        .collect();
    let listed = code
        .lines()
        .find_map(|line| line.trim().strip_prefix("IDENTITIES=\""))
        .and_then(|rest| rest.strip_suffix('"'))
        .expect("the script names its identities");
    let listed: std::collections::BTreeSet<String> =
        listed.split(' ').map(str::to_string).collect();
    assert_eq!(listed.len(), 2, "premise: two shippers");
    assert_eq!(
        listed, producers,
        "the script reads other identities than the fragment grants"
    );

    // The series is a name the broker records.
    use qip_observability::metrics::names;
    assert!(code.contains(&format!("SERIES=\"{}\"", names::EVENT_FABRIC_PRODUCE)));

    // The port is the module's default, on the loopback address the template serves.
    let variables = read("infrastructure/terraform/modules/event-fabric-broker/variables.tf");
    let at = variables
        .find("variable \"health_port\" {")
        .expect("the module declares health_port");
    let block = &variables[at..variables[at..]
        .find("\n}\n")
        .map_or(variables.len(), |n| at + n)];
    let default = block
        .lines()
        .find_map(|line| line.trim().strip_prefix("default"))
        .and_then(|rest| rest.trim_start().strip_prefix('='))
        .map(|value| value.trim().to_string())
        .expect("health_port has a default");
    assert!(
        code.contains(&format!("HEALTH_PORT=\"${{HEALTH_PORT:-{default}}}\"")),
        "the script's default port is not the broker module's health_port default {default}"
    );
    let template = read("infrastructure/terraform/modules/event-fabric-broker/startup.sh.tftpl");
    assert!(
        template
            .lines()
            .any(|line| line.trim() == "QIP_EVENT_FABRIC_HEALTH_LISTEN=127.0.0.1:${health_port}"),
        "the template no longer serves health and /metrics on 127.0.0.1:${{health_port}}"
    );
    assert!(code.contains("http://127.0.0.1:${HEALTH_PORT}/metrics"));

    // Behaviour, with a stub gcloud that answers the ssh.
    let dir = std::env::temp_dir().join(format!("qip-fabric-clients-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let asked = dir.join("asked");
    std::fs::write(
        dir.join("gcloud"),
        format!(
            r#"#!/usr/bin/env bash
echo "$*" >> {asked}
case "$*" in
  *"compute ssh"*) [ "${{SSH_FAILS:-}}" = 1 ] && exit 255; printf '%b' "$BODY" ;;
  *) echo "unexpected gcloud $*" >&2; exit 9 ;;
esac
"#,
            asked = asked.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(dir.join("gcloud"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let series = |identity: &str, outcome: &str, n: u32| {
        format!(
            "qip_event_fabric_produce_total{{identity=\"{identity}\",outcome=\"{outcome}\"}} {n}\n"
        )
    };
    let base = "qip_event_fabric_serving 1\n";
    let run = |body: &str, extra: &[(&str, &str)]| {
        let mut environment = vec![
            ("PROJECT", "proj-x"),
            ("ZONE", "us-east4-a"),
            ("INSTANCE", "qip-dev-fabricd-1"),
            ("BODY", body),
        ];
        environment.extend_from_slice(extra);
        run_with_stub_gcloud(&script_path, &dir, &environment)
    };

    let both = format!(
        "{base}{}{}",
        series("reflex:desk", "success", 3),
        series("reflex:desk-deep", "success", 2)
    );
    let (status, text) = run(&both, &[]);
    assert_eq!(status, Some(0), "both shipped: {text}");
    assert!(
        text.contains("ok: the broker accepted 3 produce request(s) from reflex:desk"),
        "{text}"
    );
    assert!(text.contains("from reflex:desk-deep"), "{text}");
    let seen = std::fs::read_to_string(&asked).unwrap();
    assert!(
        seen.contains("compute ssh qip-dev-fabricd-1")
            && seen.contains("--project proj-x")
            && seen.contains("--zone us-east4-a")
    );
    assert!(
        seen.contains("curl -sf --max-time 10 http://127.0.0.1:9201/metrics"),
        "{seen}"
    );
    assert!(
        !seen.contains("run "),
        "the check touched Cloud Run: {seen}"
    );

    // One shipper has not shipped yet: UNMEASURED for it, and the check passes.
    let one = format!("{base}{}", series("reflex:desk", "success", 1));
    let (status, text) = run(&one, &[]);
    assert_eq!(status, Some(0), "one shipped: {text}");
    assert!(
        text.contains(
            "UNMEASURED: the broker has accepted no produce request from reflex:desk-deep"
        ),
        "{text}"
    );
    let (status, text) = run(&one, &[("REQUIRE_CLIENTS", "1")]);
    assert_eq!(status, Some(1), "required and unmeasured: {text}");
    // Before any shipping: a fabricd that has produced nothing under either.
    let (status, text) = run(base, &[]);
    assert_eq!(status, Some(0), "no desk produce yet is UNMEASURED: {text}");
    assert!(text.contains("UNMEASURED") && !text.contains("FAIL"));
    // A shipper that was refused and never accepted is wrong, not early.
    let refused = format!("{base}{}", series("reflex:desk-deep", "refused", 4));
    let (status, text) = run(&refused, &[]);
    assert_eq!(status, Some(1), "refused and never accepted: {text}");
    // The broker could not be read, and a body that is no fabricd's: failures, not UNMEASURED.
    let (status, text) = run(&both, &[("SSH_FAILS", "1")]);
    assert_eq!(status, Some(1), "an unreachable broker: {text}");
    assert!(text.contains("could not be read"));
    let (status, text) = run("", &[]);
    assert_eq!(status, Some(1), "an empty answer is not a fabricd: {text}");
    let (status, text) = run("<html>502</html>\n", &[]);
    assert_eq!(status, Some(1), "an error page is not a fabricd: {text}");
    let (status, _) = run(&both, &[("HEALTH_PORT", "9201; id")]);
    assert_eq!(status, Some(1), "a port carrying shell syntax");
    let _ = std::fs::remove_dir_all(&dir);
}

/// R12-FABRIC-1027 (decision 33.524): every post-deploy check that opens a shell
/// with IAP SSH reaches a module that admits tcp 22 from Google's IAP range on
/// the machine's own tag and requires OS Login. The firewall rule and the OS
/// Login metadata are two halves: one without the other either times out or
/// authenticates by a shared key rather than by a person.
///
/// Mutations: remove `enable-oslogin = "TRUE"` from a module; remove or widen
/// the `iap_ssh` rule; add a script that opens a shell over IAP SSH and is not
/// mapped. Each fails the test.
#[test]
fn every_iap_ssh_post_deploy_script_targets_a_module_with_the_door_and_os_login() {
    let scripts_dir = root().join("scripts/post-deploy");
    let mut found: BTreeSet<String> = BTreeSet::new();
    for entry in std::fs::read_dir(&scripts_dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("sh") {
            continue;
        }
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let text = std::fs::read_to_string(&path).unwrap();
        // Comment lines describe the use; only an executable invocation of
        // `gcloud compute ssh` with the IAP flag opens a shell.
        let code: String = text
            .lines()
            .filter(|line| !line.trim_start().starts_with('#'))
            .collect::<Vec<_>>()
            .join("\n");
        if code.contains("gcloud compute ssh") && code.contains("--tunnel-through-iap") {
            found.insert(name);
        }
    }
    for required in [
        "fabric-service-clients.sh",
        "fabric-archive-probe.sh",
        "fabric-quorum.sh",
    ] {
        assert!(
            found.contains(required),
            "premise: {required} opens a shell over IAP SSH"
        );
    }
    let targets: &[(&str, &[&str])] = &[
        ("fabric-service-clients.sh", &["broker"]),
        ("fabric-quorum.sh", &["broker"]),
        ("fabric-archive-probe.sh", &["node"]),
        ("fabric-srv-source.sh", &["node"]),
        ("ledger-lag-halt.sh", &["node"]),
        ("node-metrics-arrive.sh", &["node"]),
        ("openobserve-ingest-user.sh", &["node"]),
        ("peer-mesh.sh", &["node"]),
        ("manifest-round-trip-via-node.sh", &["node", "ledger"]),
    ];
    let modules: &[(&str, &str, &str)] = &[
        (
            "broker",
            "infrastructure/terraform/modules/event-fabric-broker/main.tf",
            "\"event-fabric-broker\"",
        ),
        (
            "node",
            "infrastructure/terraform/modules/execution-node/main.tf",
            "local.node_tag",
        ),
        (
            "ledger",
            "infrastructure/terraform/modules/ledgerd/main.tf",
            "\"qip-ledgerd\"",
        ),
    ];
    let mut used: BTreeSet<&str> = BTreeSet::new();
    for script in &found {
        let row = targets
            .iter()
            .find(|(name, _)| name == script)
            .unwrap_or_else(|| {
                panic!(
                    "{script} opens a shell over IAP SSH and is not mapped to its target module; \
                     add it to the map"
                )
            });
        used.extend(row.1.iter().copied());
    }
    for (key, module_path, own_tag) in modules {
        if !used.contains(key) {
            continue;
        }
        let module = read(module_path);
        let has_setting = |name: &str, value: &str| -> bool {
            let wanted = format!("{name} = {value}");
            module.lines().any(|line| {
                line.split('#')
                    .next()
                    .unwrap_or("")
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
                    == wanted
            })
        };
        assert!(
            has_setting("enable-oslogin", "\"TRUE\""),
            "{module_path} does not require OS Login; the IAP SSH door would authenticate shared keys, not a person"
        );
        let marker = "resource \"google_compute_firewall\" \"iap_ssh\" {";
        let at = module.find(marker).unwrap_or_else(|| {
            panic!(
                "{module_path} writes no google_compute_firewall.iap_ssh for the post-deploy \
                 scripts that open a shell over IAP SSH"
            )
        });
        let rest = &module[at + marker.len()..];
        let body = &rest[..rest.find("\n}\n").unwrap_or(rest.len())];
        let flat = body.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(
            flat.contains("direction = \"INGRESS\""),
            "{module_path}: the IAP rule is not an ingress rule"
        );
        assert!(
            flat.contains("network = var.network_id"),
            "{module_path}: the IAP rule is not on the module's own network"
        );
        assert!(
            flat.contains("protocol = \"tcp\"") && flat.contains("ports = [\"22\"]"),
            "{module_path}: the IAP rule admits something other than tcp 22"
        );
        assert!(
            flat.contains("source_ranges = [\"35.235.240.0/20\"]") && !flat.contains("0.0.0.0/0"),
            "{module_path}: the IAP rule's source is not exactly Google's IAP range 35.235.240.0/20"
        );
        assert!(
            flat.contains(&format!("target_tags = [{own_tag}]")),
            "{module_path}: the IAP rule does not target the machine's own tag alone"
        );
    }
    // The broker's `/metrics` read runs `curl` on the broker machine. Its boot
    // image already runs `curl` in the startup script, so the image carries it.
    let broker_startup =
        read("infrastructure/terraform/modules/event-fabric-broker/startup.sh.tftpl");
    assert!(
        broker_startup.contains("curl -fs"),
        "the broker startup template no longer invokes curl; the IAP SSH /metrics read cannot assume the image has it"
    );
}

/// R12-MESH-1166: once the committed venue tape seeds the simulated venue and
/// the clock bound is written (decisions 33.336 and 33.353), the epoch figures
/// `peer-mesh.sh` used to print become judged checks on every node. Each of
/// the five is a `jq -e '.peer_mesh.<key> >= 1'` that fails by name when the
/// figure is below one; the script no longer says they are printed and not
/// judged.
///
/// Mutation: change one check's `>= 1` to `>= 0` (or `jq -e` to `jq -c`) and
/// the assertion for that key fails.
#[test]
fn the_peer_mesh_post_deploy_check_judges_the_epoch_figures() {
    let script = read("scripts/post-deploy/peer-mesh.sh");
    assert!(
        !script.contains("printed and not judged"),
        "the peer-mesh check still prints the epoch figures without judging them"
    );
    for key in [
        "cycles_originated",
        "reservations",
        "fires",
        "fills",
        "unwinds",
    ] {
        let check = format!("jq -e '.peer_mesh.{key} >= 1' >/dev/null");
        assert!(
            script.contains(&check),
            "peer-mesh.sh does not judge .peer_mesh.{key} with `{check}`"
        );
        let refusal = format!(".peer_mesh.{key} is below 1");
        assert!(
            script.contains(&refusal),
            "peer-mesh.sh judges .peer_mesh.{key} without a named refusal"
        );
    }
    assert!(
        script.contains(
            "pass \"${cell}: originated, reserved, fired, filled and unwound at least one epoch\""
        ),
        "peer-mesh.sh never passes a node whose epoch figures are all at least one"
    );
    let path = root().join("scripts/post-deploy/peer-mesh.sh");
    let parsed = std::process::Command::new("bash")
        .arg("-n")
        .arg(&path)
        .status()
        .expect("bash runs");
    assert!(parsed.success(), "the script does not parse as bash");
}
