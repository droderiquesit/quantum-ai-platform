//! R12-OBS-7115: the fast brain's drain exports every signal keyed on
//! service, region and cell, with the five-class census in the same body.
//!
//! Mutation: call `OpenObserveConfig::read` instead of `read_keyed` in
//! `src/openobserve.rs` — the resource attributes assertion fails, because an
//! unkeyed body carries no `qip.region`, `qip.cell` or `qip.deployment`.

#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_core::Timestamp;
use qip_fastbrain::openobserve::{
    CELL_VARIABLE, ORG_VARIABLE, REGION_VARIABLE, SERVICE, URL_VARIABLE, from_lookup,
};
use qip_observability::deployment::CLASS_SERIES;
use qip_observability::metrics::{labels, names};
use qip_transport::{ClientLimits, HttpClient};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::time::Duration;

fn collector() -> (u16, std::thread::JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let thread = std::thread::spawn(move || {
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
            .find_map(|line| {
                line.to_ascii_lowercase()
                    .strip_prefix("content-length:")
                    .map(str::to_string)
            })
            .and_then(|value| value.trim().parse().ok())
            .unwrap_or(0);
        let mut body = vec![0u8; length];
        let _ = stream.read_exact(&mut body);
        let _ =
            stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        String::from_utf8_lossy(&body).to_string()
    });
    (port, thread)
}

fn lookup<'a>(port: u16, region: &'a str, cell: &'a str) -> impl Fn(&str) -> Option<String> + 'a {
    move |name: &str| match name {
        URL_VARIABLE => Some(format!("http://127.0.0.1:{port}")),
        ORG_VARIABLE => Some("qip".to_string()),
        REGION_VARIABLE => Some(region.to_string()),
        CELL_VARIABLE => Some(cell.to_string()),
        _ => None,
    }
}

#[test]
fn an_export_carries_service_region_cell_the_deployment_id_and_the_class_census() {
    let (port, thread) = collector();
    let config = from_lookup(&lookup(port, "europe-west2", "central"))
        .unwrap()
        .expect("a set URL produces a configuration");
    assert_eq!(
        config.deployment().map(|key| key.id()),
        Some("qip-fastbrain/europe-west2/central".to_string())
    );
    let metrics = qip_observability::metrics::Metrics::new(SERVICE);
    metrics.count(names::CYCLES_RUN, labels([("plane", "fastbrain")]));
    let client = HttpClient::new(ClientLimits {
        connect_timeout: Duration::from_secs(2),
        read_timeout: Duration::from_secs(5),
        write_timeout: Duration::from_secs(5),
        ..ClientLimits::default()
    });
    let outcome = qip_telemetry_drain::export_metrics_once(
        &metrics,
        &client,
        &config,
        Timestamp::from_secs(1_790_000_000),
    )
    .unwrap();
    assert!(outcome.is_ok(), "{outcome:?}");
    let body = thread.join().unwrap();
    let json: serde_json::Value = serde_json::from_str(&body).unwrap();
    let resource = json["resourceMetrics"][0]["resource"]["attributes"]
        .as_array()
        .unwrap();
    let attribute = |key: &str| {
        resource
            .iter()
            .find(|a| a["key"] == key)
            .and_then(|a| a["value"]["stringValue"].as_str())
            .map(str::to_string)
    };
    assert_eq!(attribute("service.name").as_deref(), Some(SERVICE));
    assert_eq!(attribute("qip.region").as_deref(), Some("europe-west2"));
    assert_eq!(attribute("qip.cell").as_deref(), Some("central"));
    assert_eq!(
        attribute("qip.deployment").as_deref(),
        Some("qip-fastbrain/europe-west2/central")
    );
    let metrics = json["resourceMetrics"][0]["scopeMetrics"][0]["metrics"]
        .as_array()
        .unwrap();
    let census = metrics
        .iter()
        .find(|metric| metric["name"] == CLASS_SERIES)
        .expect("the body carries the signal-class census");
    let points = census["gauge"]["dataPoints"].as_array().unwrap();
    assert_eq!(points.len(), 6, "five classes and unclassified: {points:?}");
    let application = points
        .iter()
        .find(|point| {
            point["attributes"].as_array().unwrap().iter().any(|a| {
                a["key"] == "qip.signal_class" && a["value"]["stringValue"] == "application"
            })
        })
        .expect("an application point");
    assert!(application["asDouble"].as_f64().unwrap() >= 1.0);
}

#[test]
fn a_url_without_its_region_is_refused_and_an_unset_url_reads_nothing() {
    assert!(
        from_lookup(&|_| None).unwrap().is_none(),
        "an unset URL exports nothing and demands no key"
    );
    let with_url = |region: Option<&'static str>, cell: Option<&'static str>| {
        from_lookup(&move |name: &str| match name {
            URL_VARIABLE => Some("http://127.0.0.1:5080".to_string()),
            ORG_VARIABLE => Some("qip".to_string()),
            REGION_VARIABLE => region.map(str::to_string),
            CELL_VARIABLE => cell.map(str::to_string),
            _ => None,
        })
    };
    let error = with_url(None, Some("central")).expect_err("no region must be refused");
    assert!(
        error.message().contains(REGION_VARIABLE),
        "{}",
        error.message()
    );
    let error = with_url(Some("central"), None).expect_err("no cell must be refused");
    assert!(
        error.message().contains(CELL_VARIABLE),
        "{}",
        error.message()
    );
    assert!(
        with_url(Some("europe-west2"), Some("central"))
            .unwrap()
            .is_some()
    );
}
