//! R12-OBS-7115: a drain that is configured exports under the process's
//! service, region and cell, and one that cannot be keyed does not start.
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_core::Timestamp;
use qip_observability::Telemetry;
use qip_observability::deployment::{CELL_ATTRIBUTE, CLASS_SERIES, REGION_ATTRIBUTE};
use qip_observability::metrics::{labels, names};
use qip_telemetry_drain::{ORG_VARIABLE, OpenObserveConfig, URL_VARIABLE, export_once};
use qip_transport::{ClientLimits, HttpClient};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::time::Duration;

const REGION: &str = "TEST_REGION";
const CELL: &str = "TEST_CELL";

fn lookup(map: BTreeMap<&'static str, String>) -> impl Fn(&str) -> Option<String> {
    move |name| map.get(name).cloned()
}

fn base(port: u16) -> BTreeMap<&'static str, String> {
    [
        (URL_VARIABLE, format!("http://127.0.0.1:{port}")),
        (ORG_VARIABLE, "qip".to_string()),
    ]
    .into()
}

/// Serve `connections` requests and return each `(path, body)`.
fn collector(connections: usize) -> (u16, std::thread::JoinHandle<Vec<(String, String)>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let thread = std::thread::spawn(move || {
        let mut seen = Vec::new();
        for _ in 0..connections {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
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
            let path = head
                .lines()
                .next()
                .and_then(|l| l.split_whitespace().nth(1))
                .unwrap_or_default()
                .to_string();
            seen.push((path, String::from_utf8_lossy(&body).to_string()));
            let _ = stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        }
        seen
    });
    (port, thread)
}

#[test]
fn a_configured_drain_without_its_region_and_cell_is_refused_and_an_unset_one_reads_nothing() {
    let mut vars = base(1);
    // Premise: the unkeyed read accepts this, so the refusal below is the
    // keyed read's and not the URL's.
    assert!(
        OpenObserveConfig::read(&lookup(vars.clone()))
            .unwrap()
            .is_some()
    );
    let refused = |vars: &BTreeMap<&'static str, String>| {
        OpenObserveConfig::read_keyed("qip-api", REGION, CELL, &lookup(vars.clone()))
            .expect_err("a drain that cannot be keyed must not start")
    };
    let error = refused(&vars);
    assert!(error.message().contains(REGION) && error.message().contains(CELL));
    vars.insert(REGION, "europe-west2".to_string());
    assert!(
        refused(&vars).message().contains(CELL),
        "half a key is refused"
    );
    vars.remove(REGION);
    vars.insert(CELL, "central".to_string());
    assert!(refused(&vars).message().contains(REGION));
    vars.insert(REGION, " ".to_string());
    assert!(
        refused(&vars).message().contains(REGION),
        "blank is not set"
    );
    // Unset URL: nothing exports, so no key is demanded.
    let none = OpenObserveConfig::read_keyed("qip-api", REGION, CELL, &|_| None).unwrap();
    assert!(none.is_none());
}

#[test]
fn the_metrics_post_a_keyed_drain_sends_carries_service_region_cell_and_the_class_census() {
    let (port, thread) = collector(2);
    let mut vars = base(port);
    vars.insert(REGION, "europe-west2".to_string());
    vars.insert(CELL, "central".to_string());
    let config = OpenObserveConfig::read_keyed("qip-api", REGION, CELL, &lookup(vars))
        .unwrap()
        .expect("a set URL produces a configuration");
    assert!(config.describe().contains("qip-api/europe-west2/central"));
    let telemetry = Telemetry::silent();
    telemetry
        .metrics
        .count(names::CYCLES_RUN, labels([("plane", "x")]));
    let client = HttpClient::new(ClientLimits {
        connect_timeout: Duration::from_secs(2),
        read_timeout: Duration::from_secs(5),
        write_timeout: Duration::from_secs(5),
        ..ClientLimits::default()
    });
    let pass = export_once(
        &telemetry,
        &client,
        &config,
        Timestamp::from_secs(1_790_000_000),
    )
    .unwrap();
    assert!(pass.metrics.is_ok() && pass.traces.is_ok(), "{pass:?}");
    let seen = thread.join().unwrap();
    let (_, body) = seen
        .iter()
        .find(|(path, _)| path.ends_with("/v1/metrics"))
        .expect("the metrics endpoint was posted to");
    let body: serde_json::Value = serde_json::from_str(body).unwrap();
    let attributes = body["resourceMetrics"][0]["resource"]["attributes"]
        .as_array()
        .unwrap();
    let has = |key: &str, value: &str| {
        attributes
            .iter()
            .any(|a| a["key"] == key && a["value"]["stringValue"] == value)
    };
    assert!(has(REGION_ATTRIBUTE, "europe-west2"), "{attributes:?}");
    assert!(has(CELL_ATTRIBUTE, "central"), "{attributes:?}");
    assert!(body.to_string().contains(CLASS_SERIES));
}
