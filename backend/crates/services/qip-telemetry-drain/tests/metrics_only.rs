//! Decision 33.462 (R12-GCP-8036): the metrics-only entry point cannot drain a
//! trace, and it counts its own failures.
//!
//! The reflex node pushes its series to the one OpenObserve, and OBS-025 holds
//! that a cell never makes a trace call. The guard on the node's spellings is
//! only as good as what the node can reach, so the entry point it uses takes a
//! registry and no tracer: there is no trace endpoint in its reach. These
//! tests hold that three ways: by behaviour (one POST, to the metrics path,
//! and no second one), by the failure series it writes, and by the function's
//! own text.
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_core::Timestamp;
use qip_observability::Telemetry;
use qip_observability::metrics::names;
use qip_telemetry_drain::{
    ORG_VARIABLE, OpenObserveConfig, SignalOutcome, URL_VARIABLE, export_metrics_once,
    record_metrics,
};
use qip_transport::{ClientLimits, HttpClient};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::time::{Duration, Instant};

fn config(port: u16) -> OpenObserveConfig {
    OpenObserveConfig::read(&|name| match name {
        n if n == URL_VARIABLE => Some(format!("http://127.0.0.1:{port}")),
        n if n == ORG_VARIABLE => Some("qip".to_string()),
        _ => None,
    })
    .unwrap()
    .unwrap()
}

/// Serve connections for `window` and return the request line of each.
fn serve(listener: TcpListener, window: Duration) -> Vec<String> {
    listener.set_nonblocking(true).unwrap();
    let mut lines = Vec::new();
    let end = Instant::now() + window;
    while Instant::now() < end {
        if let Ok((mut stream, _)) = listener.accept() {
            stream.set_nonblocking(false).unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let mut head = Vec::new();
            let mut byte = [0u8; 1];
            while !head.ends_with(b"\r\n\r\n") {
                if stream.read(&mut byte).unwrap_or(0) == 0 {
                    break;
                }
                head.push(byte[0]);
            }
            let text = String::from_utf8_lossy(&head).to_string();
            let length: usize = text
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
            lines.push(text.lines().next().unwrap_or("").to_string());
            let _ = stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        } else {
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    lines
}

#[test]
fn one_pass_makes_one_metrics_request_and_no_other() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let collector = std::thread::spawn(move || serve(listener, Duration::from_millis(1200)));
    let telemetry = Telemetry::silent();
    telemetry.metrics.count(
        names::ORDERS_SUBMITTED,
        qip_observability::metrics::labels([("venue", "XNYS")]),
    );
    let client = HttpClient::new(ClientLimits::default());
    let outcome = export_metrics_once(
        &telemetry.metrics,
        &client,
        &config(port),
        Timestamp::from_secs(1_790_000_000),
    )
    .unwrap();
    assert!(outcome.is_ok(), "{outcome:?}");
    let requests = collector.join().unwrap();
    assert_eq!(requests.len(), 1, "the pass made {requests:?}");
    assert!(
        requests[0].contains("/v1/metrics"),
        "the one request was not to the metrics path: {requests:?}"
    );
}

#[test]
fn a_failed_pass_is_counted_on_the_metrics_signal_alone() {
    let telemetry = Telemetry::silent();
    record_metrics(
        &telemetry.metrics,
        &SignalOutcome::Failed {
            detail: "connection refused".to_string(),
        },
    );
    let body = telemetry.metrics.snapshot().to_otlp_metrics(1).to_string();
    assert!(body.contains(names::TELEMETRY_EXPORT_ATTEMPTS), "{body}");
    assert!(body.contains(names::TELEMETRY_EXPORT_FAILURES), "{body}");
    assert!(body.contains("\"metrics\""), "{body}");
    assert!(
        !body.contains("\"traces\""),
        "a metrics-only pass wrote a traces series: {body}"
    );
    // The admitting half: a pass the collector accepted is an attempt and not
    // a failure, so the failure above is not counted by every call.
    let ok = Telemetry::silent();
    record_metrics(&ok.metrics, &SignalOutcome::Sent { status: 200 });
    let ok_body = ok.metrics.snapshot().to_otlp_metrics(1).to_string();
    assert!(ok_body.contains(names::TELEMETRY_EXPORT_ATTEMPTS));
    assert!(
        !ok_body.contains(names::TELEMETRY_EXPORT_FAILURES),
        "{ok_body}"
    );
}

#[test]
fn the_metrics_only_functions_name_no_tracer_trace_endpoint_or_telemetry() {
    let source = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/lib.rs"),
    )
    .unwrap();
    for name in ["export_metrics_once", "record_metrics", "spawn_metrics"] {
        let head = format!("pub fn {name}(");
        let at = source
            .find(&head)
            .unwrap_or_else(|| panic!("{name} is gone"));
        let body = &source[at..at + source[at..].find("\n}\n").expect("terminated")];
        for forbidden in [
            "tracer",
            "traces_url",
            "Telemetry",
            "export_once(",
            "logger",
        ] {
            assert!(
                !body.contains(forbidden),
                "{name} reaches `{forbidden}`, which is a path to draining a trace"
            );
        }
    }
}
