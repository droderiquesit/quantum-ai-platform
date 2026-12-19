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

// ---- decision 33.481: the identity token beside the ingest credential --------

use qip_telemetry_drain::{AUDIENCE_VARIABLE, IdentityTokens, export_metrics_once_with_identity};

/// Serve connections for `window`, answering each with `status` and `body`, and
/// return every request head, lower-cased.
fn serve_heads(listener: TcpListener, window: Duration, status: u16, body: &str) -> Vec<String> {
    listener.set_nonblocking(true).unwrap();
    let mut heads = Vec::new();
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
            let mut payload = vec![0u8; length];
            let _ = stream.read_exact(&mut payload);
            heads.push(text.to_ascii_lowercase());
            let reply = format!(
                "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(reply.as_bytes());
        } else {
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    heads
}

const TOKEN: &str = "eyJhbGciOiJSUzI1NiJ9.eyJhdWQiOiJ4In0.c2ln";

fn client() -> HttpClient {
    HttpClient::new(ClientLimits::default())
}

#[test]
fn a_push_carries_the_identity_token_in_its_own_header_and_keeps_authorization_for_the_ingest_user()
{
    let metadata = TcpListener::bind("127.0.0.1:0").unwrap();
    let collector = TcpListener::bind("127.0.0.1:0").unwrap();
    let (mport, cport) = (
        metadata.local_addr().unwrap().port(),
        collector.local_addr().unwrap().port(),
    );
    let meta =
        std::thread::spawn(move || serve_heads(metadata, Duration::from_millis(900), 200, TOKEN));
    let coll =
        std::thread::spawn(move || serve_heads(collector, Duration::from_millis(900), 200, ""));

    let config = OpenObserveConfig::parse(
        &format!("http://127.0.0.1:{cport}"),
        Some("default"),
        None,
        Some("Basic aW5nZXN0OnNlY3JldA==".to_string()),
    )
    .unwrap()
    .with_audience(Some(
        "https://qip-dev-openobserve-123456789012.us-east4.run.app",
    ))
    .unwrap();
    let telemetry = Telemetry::silent();
    let client = client();
    let token = IdentityTokens::with_base(
        &format!("http://127.0.0.1:{mport}"),
        config.audience().unwrap(),
    )
    .token(&client)
    .unwrap();
    let outcome = export_metrics_once_with_identity(
        &telemetry.metrics,
        &client,
        &config,
        Timestamp::from_nanos(1),
        Some(&token),
    )
    .unwrap();
    assert!(outcome.is_ok(), "{outcome:?}");

    let meta = meta.join().unwrap();
    let coll = coll.join().unwrap();
    assert_eq!(meta.len(), 1, "one metadata request: {meta:?}");
    assert!(meta[0].contains("metadata-flavor: google"), "{}", meta[0]);
    assert!(
        meta[0]
            .contains("audience=https%3a%2f%2fqip-dev-openobserve-123456789012.us-east4.run.app")
            && meta[0].contains("/identity?"),
        "{}",
        meta[0]
    );
    assert_eq!(coll.len(), 1, "one collector request: {coll:?}");
    assert!(
        coll[0].starts_with("post /api/default/v1/metrics"),
        "{}",
        coll[0]
    );
    assert!(
        coll[0].contains(&format!(
            "x-serverless-authorization: bearer {}",
            TOKEN.to_ascii_lowercase()
        )),
        "the identity token is not in X-Serverless-Authorization: {}",
        coll[0]
    );
    assert!(
        coll[0].contains("authorization: basic aw5nzxn0onnly3jlda=="),
        "the ingest credential is not in Authorization: {}",
        coll[0]
    );
    assert!(
        !coll[0].contains("\nauthorization: bearer"),
        "the identity token is in Authorization, where it would hide the ingest user: {}",
        coll[0]
    );
}

#[test]
fn a_push_with_no_audience_sends_no_identity_header() {
    let collector = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = collector.local_addr().unwrap().port();
    let coll =
        std::thread::spawn(move || serve_heads(collector, Duration::from_millis(600), 200, ""));
    let telemetry = Telemetry::silent();
    let outcome = export_metrics_once(
        &telemetry.metrics,
        &client(),
        &config(port),
        Timestamp::from_nanos(1),
    )
    .unwrap();
    assert!(outcome.is_ok());
    let coll = coll.join().unwrap();
    assert_eq!(coll.len(), 1);
    assert!(
        !coll[0].contains("x-serverless-authorization"),
        "{}",
        coll[0]
    );
}

#[test]
fn a_token_is_fetched_once_and_reused_and_a_failed_fetch_is_an_error_not_a_push() {
    let metadata = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = metadata.local_addr().unwrap().port();
    let meta =
        std::thread::spawn(move || serve_heads(metadata, Duration::from_millis(500), 200, TOKEN));
    let mut tokens =
        IdentityTokens::with_base(&format!("http://127.0.0.1:{port}"), "https://a.run.app");
    let c = client();
    let first = tokens.token(&c).unwrap();
    let second = tokens.token(&c).unwrap();
    assert_eq!(first, second);
    assert_eq!(
        meta.join().unwrap().len(),
        1,
        "the second call hit the metadata server again"
    );
    // The cached token is never printed.
    assert!(!format!("{tokens:?}").contains("eyJ"), "{tokens:?}");

    let broken = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = broken.local_addr().unwrap().port();
    let srv =
        std::thread::spawn(move || serve_heads(broken, Duration::from_millis(500), 500, "boom"));
    let error = IdentityTokens::with_base(&format!("http://127.0.0.1:{port}"), "https://a.run.app")
        .token(&c)
        .unwrap_err();
    assert!(error.message().contains("500"), "{}", error.message());
    srv.join().unwrap();

    // Something that is not a token is refused before it can reach a header.
    let odd = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = odd.local_addr().unwrap().port();
    let srv = std::thread::spawn(move || {
        serve_heads(odd, Duration::from_millis(500), 200, "not a token")
    });
    assert!(
        IdentityTokens::with_base(&format!("http://127.0.0.1:{port}"), "https://a.run.app")
            .token(&c)
            .is_err()
    );
    srv.join().unwrap();
}

#[test]
fn an_audience_that_is_not_a_run_app_origin_is_refused() {
    let base =
        || OpenObserveConfig::parse("http://127.0.0.1:1", Some("default"), None, None).unwrap();
    for bad in [
        "https://example.com",
        "http://a.run.app",
        "https://a.run.app/path",
        "https://a.run.app:443",
        "https://user@a.run.app",
        "https://A.run.app",
        "https://.run.app",
    ] {
        assert!(
            base().with_audience(Some(bad)).is_err(),
            "{bad} was admitted"
        );
    }
    assert!(
        base()
            .with_audience(Some("https://qip-dev-openobserve-1.us-east4.run.app"))
            .is_ok()
    );
    assert!(base().with_audience(None).unwrap().audience().is_none());
    // And the variable is one the lookup reads.
    assert!(qip_telemetry_drain::VARIABLES.contains(&AUDIENCE_VARIABLE));
}
