//! R12-OBS-7115: the post-deploy ingestion check fails on a single-binary
//! result and names what is missing.
//!
//! The script (`scripts/post-deploy/aiops-ingestion.sh`) only runs on a
//! deployment, so what this suite pins is its *decision*: run against a local
//! collector that answers with canned rows, it must pass the one shape the row
//! asks for and fail every shape that merely looks like it. The shape it must
//! not pass is the one a lazy check would: one binary reporting all five
//! classes. Reading a collector at all is post-deploy; nothing here claims the
//! collector's field names, only that the script's decision over them holds.

#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_observability::deployment::CLASS_SERIES;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

const CLASSES: [&str; 5] = [
    "infrastructure",
    "application",
    "data_quality",
    "model_health",
    "trading_behaviour",
];

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../..")
}

struct Run {
    code: i32,
    stdout: String,
    stderr: String,
    request: String,
}

/// One search answered with `hits`, then the script's verdict.
fn run(hits: &[(&str, &str, f64)], env: &[(&str, &str)]) -> Run {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let rows: Vec<serde_json::Value> = hits
        .iter()
        .map(|(service, class, series)| {
            serde_json::json!({"service_name": service, "qip_signal_class": class, "series": series})
        })
        .collect();
    let answer = serde_json::json!({"hits": rows}).to_string();
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        let mut head = Vec::new();
        let mut byte = [0u8; 1];
        while !head.ends_with(b"\r\n\r\n") {
            if stream.read(&mut byte).unwrap_or(0) == 0 {
                break;
            }
            head.push(byte[0]);
        }
        let head = String::from_utf8_lossy(&head).to_string();
        let length: usize = head
            .lines()
            .find_map(|l| {
                l.to_ascii_lowercase()
                    .strip_prefix("content-length:")
                    .map(str::to_string)
            })
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(0);
        let mut body = vec![0u8; length];
        let _ = stream.read_exact(&mut body);
        let _ = stream.write_all(
            format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}",
                answer.len()
            )
            .as_bytes(),
        );
        format!("{head}{}", String::from_utf8_lossy(&body))
    });
    let mut command = Command::new("bash");
    command
        .arg(root().join("scripts/post-deploy/aiops-ingestion.sh"))
        .env_clear()
        .env("PATH", std::env::var("PATH").unwrap_or_default())
        .env("COLLECTOR_URL", format!("http://127.0.0.1:{port}"))
        .env("ORG", "qip")
        .env("REGION", "europe-west2")
        .env("CELL", "central");
    for (k, v) in env {
        command.env(k, v);
    }
    let output = command.output().expect("bash runs");
    // A script that refused before dialling leaves the server in `accept`;
    // one throwaway connection releases it. When the script did dial, the
    // server has finished and the listener is gone, so this fails and is
    // ignored.
    let _ = std::net::TcpStream::connect(("127.0.0.1", port));
    let request = server.join().unwrap_or_default();
    Run {
        code: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&output.stdout).to_string(),
        stderr: String::from_utf8_lossy(&output.stderr).to_string(),
        request,
    }
}

fn all_five(service: &'static str) -> Vec<(&'static str, &'static str, f64)> {
    CLASSES.iter().map(|c| (service, *c, 3.0)).collect()
}

#[test]
fn two_binaries_that_together_cover_all_five_classes_pass() {
    let mut hits: Vec<_> = CLASSES[..3].iter().map(|c| ("qip-api", *c, 4.0)).collect();
    hits.extend(CLASSES[2..].iter().map(|c| ("qip-fastbrain", *c, 2.0)));
    let run = run(&hits, &[]);
    assert_eq!(run.code, 0, "{}{}", run.stdout, run.stderr);
    assert!(run.stdout.contains("passed"), "{}", run.stdout);
    // The request is one search scoped to the deployment key and the census
    // stream, not an unfiltered read of everything the collector holds.
    assert!(run.request.contains("/api/qip/_search"), "{}", run.request);
    for needle in [
        CLASS_SERIES,
        "qip_region = 'europe-west2'",
        "qip_cell = 'central'",
    ] {
        assert!(run.request.contains(needle), "{needle}: {}", run.request);
    }
}

/// The result a lazy check passes: every class, one binary. Mutation: change
/// the script's `-ge "$MIN_SERVICES"` comparison to `-ge 1` and this passes.
#[test]
fn one_binary_reporting_all_five_classes_fails() {
    let run = run(&all_five("qip-api"), &[]);
    assert_eq!(run.code, 1, "{}{}", run.stdout, run.stderr);
    assert!(run.stderr.contains("only 1 binary"), "{}", run.stderr);
}

#[test]
fn two_binaries_missing_a_class_between_them_fail_naming_it() {
    let mut hits: Vec<_> = CLASSES[..4].iter().map(|c| ("qip-api", *c, 4.0)).collect();
    hits.extend(CLASSES[..4].iter().map(|c| ("qip-fastbrain", *c, 2.0)));
    let run = run(&hits, &[]);
    assert_eq!(run.code, 1, "{}{}", run.stdout, run.stderr);
    assert!(run.stderr.contains("trading_behaviour"), "{}", run.stderr);
}

/// A class reported as zero is a binary saying it holds nothing there. The
/// premise assertion: the zero row is present in the answer, so the failure is
/// the zero's and not an absent row's.
#[test]
fn a_class_reported_as_zero_is_not_a_class_that_arrived() {
    let mut hits = all_five("qip-api");
    hits.extend(all_five("qip-fastbrain"));
    let target = hits
        .iter_mut()
        .filter(|h| h.1 == "model_health")
        .collect::<Vec<_>>();
    assert_eq!(target.len(), 2, "premise: both binaries report the class");
    for h in target {
        h.2 = 0.0;
    }
    let run = run(&hits, &[]);
    assert_eq!(run.code, 1, "{}{}", run.stdout, run.stderr);
    assert!(run.stderr.contains("model_health"), "{}", run.stderr);
}

#[test]
fn strict_requires_every_reporting_binary_to_cover_all_five() {
    let mut hits = all_five("qip-api");
    hits.extend(CLASSES[..4].iter().map(|c| ("qip-edge-node", *c, 1.0)));
    let lenient = run(&hits, &[]);
    assert_eq!(
        lenient.code, 0,
        "premise: passes unstrict: {}",
        lenient.stderr
    );
    let strict = run(&hits, &[("STRICT", "1")]);
    assert_eq!(strict.code, 1, "{}{}", strict.stdout, strict.stderr);
    assert!(strict.stderr.contains("qip-edge-node"), "{}", strict.stderr);
}

#[test]
fn an_empty_answer_and_a_demand_for_fewer_than_two_binaries_are_refused() {
    let empty = run(&[], &[]);
    assert_eq!(empty.code, 1);
    assert!(
        empty.stderr.contains("no binary reported"),
        "{}",
        empty.stderr
    );
    let lax = run(&all_five("qip-api"), &[("MIN_SERVICES", "1")]);
    assert_eq!(lax.code, 1, "{}{}", lax.stdout, lax.stderr);
    assert!(lax.stderr.contains("at least 2"), "{}", lax.stderr);
}

#[test]
fn a_region_that_is_not_a_plain_name_never_reaches_the_query() {
    let run = run(&[], &[("REGION", "x' OR 1=1 --")]);
    assert_eq!(run.code, 1);
    assert!(run.stderr.contains("plain name"), "{}", run.stderr);
    assert!(!run.request.contains("OR 1=1"), "{}", run.request);
}

/// The script reads the stream and the class names the library writes, so a
/// rename there cannot leave the check querying a stream nobody feeds.
#[test]
fn the_script_names_the_stream_and_the_five_classes_the_library_writes() {
    let script =
        std::fs::read_to_string(root().join("scripts/post-deploy/aiops-ingestion.sh")).unwrap();
    assert!(
        script.contains(&format!("STREAM=\"{CLASS_SERIES}\"")),
        "the script does not read {CLASS_SERIES}"
    );
    let metrics = qip_observability::metrics::Metrics::new("x");
    let census = metrics.snapshot().class_census();
    let mut written: Vec<&str> = census
        .keys()
        .copied()
        .filter(|k| *k != qip_observability::deployment::UNCLASSIFIED)
        .collect();
    written.sort_unstable();
    let mut read = CLASSES.to_vec();
    read.sort_unstable();
    assert_eq!(written, read);
    assert!(
        script.contains(&format!("CLASSES=\"{}\"", CLASSES.join(" "))),
        "the script's class list differs from the library's"
    );
}
