//! R12-OBS-9162: the ledger's four declared objectives are measured by series
//! that reach the exporter the process runs, not only the scrape endpoint.
//!
//! `qip-ledgerd`'s `/metrics` has no collector on a Compute Engine machine
//! until an Ops Agent receiver or the OpenObserve drain carries it
//! (`NOT-SCRAPED.md`). The drain is the one in `main.rs`; this drives the
//! function the drain thread calls, `export_once`, against a ledger recorder
//! that has recorded each objective's source series, and reads the OTLP body
//! a collector would receive.
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_core::Timestamp;
use qip_ledgerd::telemetry::LedgerTelemetry;
use qip_observability::Telemetry;
use qip_observability::critical_paths::ledger_objectives;
use qip_observability::metrics::names;
use qip_telemetry_drain::{ORG_VARIABLE, OpenObserveConfig, URL_VARIABLE, export_once};
use qip_transport::{ClientLimits, HttpClient};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::time::Duration;

/// Serve one metrics POST and one traces POST; return the metrics body.
fn collector() -> (u16, std::thread::JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let thread = std::thread::spawn(move || {
        let mut metrics_body = String::new();
        for _ in 0..2 {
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
            if head.contains("/metrics") {
                metrics_body = String::from_utf8_lossy(&body).to_string();
            }
            let _ = stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        }
        metrics_body
    });
    (port, thread)
}

fn export(telemetry: &Telemetry) -> String {
    let (port, thread) = collector();
    let config = OpenObserveConfig::read(&|name| {
        if name == URL_VARIABLE {
            Some(format!("http://127.0.0.1:{port}"))
        } else if name == ORG_VARIABLE {
            Some("qip".to_string())
        } else {
            None
        }
    })
    .unwrap()
    .expect("a set URL produces a configuration");
    let client = HttpClient::new(ClientLimits {
        connect_timeout: Duration::from_secs(2),
        read_timeout: Duration::from_secs(5),
        write_timeout: Duration::from_secs(5),
        ..ClientLimits::default()
    });
    let pass = export_once(
        telemetry,
        &client,
        &config,
        Timestamp::from_secs(1_790_000_000),
    )
    .unwrap();
    assert!(pass.metrics.is_ok() && pass.traces.is_ok(), "{pass:?}");
    thread.join().unwrap()
}

#[test]
fn every_series_a_ledger_objective_is_judged_on_reaches_the_exporter() {
    let telemetry = Telemetry::silent();
    let ledger = LedgerTelemetry::new(telemetry.metrics.clone());
    ledger.commit("success");
    ledger.commit_latency_ms(3.0);
    ledger.lag("p0", 0);
    ledger.mismatch_age_seconds(0.0);
    ledger.evaluate_objectives();

    // Premise: the catalogue names the lag and mismatch-age objectives, so the
    // series below are the declaration's and not a list kept in the test.
    let declared: Vec<&str> = ledger_objectives()
        .iter()
        .map(|path| path.source_series)
        .collect();
    assert!(declared.contains(&names::LEDGER_LAG_CHECKS));
    assert!(declared.contains(&names::LEDGER_MISMATCH_AGE_CHECKS));
    assert!(declared.contains(&names::LEDGER_COMMITS));

    let body = export(&telemetry);
    // Decode the OTLP document rather than search its text: a name that
    // appears only inside a description or an attribute is not a series the
    // collector holds, and the kind is what Cloud Monitoring and OpenObserve
    // key the descriptor on.
    let document: serde_json::Value = serde_json::from_str(&body).unwrap();
    let mut held: std::collections::BTreeMap<String, &'static str> = Default::default();
    for resource in document["resourceMetrics"].as_array().unwrap() {
        for scope in resource["scopeMetrics"].as_array().unwrap() {
            for metric in scope["metrics"].as_array().unwrap() {
                let kind = ["sum", "gauge", "histogram"]
                    .into_iter()
                    .find(|k| metric.get(*k).is_some())
                    .expect("a metric carries one of sum, gauge, histogram");
                held.insert(metric["name"].as_str().unwrap().to_string(), kind);
            }
        }
    }
    for series in declared {
        assert_eq!(
            held.get(series).copied(),
            Some("sum"),
            "{series} was recorded and is not a counter in the collector's metrics body: {held:?}"
        );
    }
    assert_eq!(
        held.get(names::LEDGER_COMMIT_LATENCY_MS).copied(),
        Some("histogram"),
        "the commit latency did not reach the collector as a histogram"
    );
    // The objectives' own status series, so a collector chart can tell an
    // unmeasured objective from a measured one.
    assert!(
        body.contains(names::SLO_OBSERVATIONS),
        "the evaluated objective statuses did not reach the exporter"
    );
}

#[test]
fn an_unrecorded_objective_series_is_absent_from_the_export() {
    // Premise for the test above: absence is visible. A ledger that recorded
    // nothing exports none of the checks series, so the assertion above is
    // not satisfied by a body that always names them.
    let telemetry = Telemetry::silent();
    let _ledger = LedgerTelemetry::new(telemetry.metrics.clone());
    let body = export(&telemetry);
    let document: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert!(
        !document.to_string().contains(names::LEDGER_LAG_CHECKS),
        "{body}"
    );
}
