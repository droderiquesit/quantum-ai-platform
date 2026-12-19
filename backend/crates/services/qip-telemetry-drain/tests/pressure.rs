//! R12-OBS-10089: the collector may stall or drop and the emitting process's
//! latency does not move.
//!
//! The failure this prevents is coupling: an exporter that shares a lock or a
//! queue with the code recording a metric turns a slow collector into a slow
//! order path. The drain here holds nothing while it talks to the collector
//! (it snapshots, releases, then POSTs on its own thread under a bounded
//! timeout), and these tests hold that to a collector that accepts the
//! connection and never answers, and to one that resets every connection.
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_core::SystemClock;
use qip_observability::metrics::{labels, names};
use qip_observability::{SpanKind, Telemetry};
use qip_telemetry_drain::{
    INTERVAL_VARIABLE, ORG_VARIABLE, OpenObserveConfig, URL_VARIABLE, spawn,
};
use std::net::TcpListener;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

const OPERATIONS: usize = 20_000;

/// One emitter operation as the order path does it: a counter, a gauge and a
/// span. Returns the slowest and the 99th-percentile single operation.
fn emit(telemetry: &Telemetry) -> (Duration, Duration) {
    let mut samples = Vec::with_capacity(OPERATIONS);
    for n in 0..OPERATIONS {
        let started = Instant::now();
        telemetry
            .metrics
            .count(names::ORDERS_SUBMITTED, labels([("venue", "XNYS")]));
        telemetry.metrics.gauge(
            names::PORTFOLIO_VALUE,
            labels([("book", "paper")]),
            n as f64,
        );
        telemetry
            .tracer
            .start("pressure", SpanKind::Internal)
            .finish();
        samples.push(started.elapsed());
    }
    samples.sort();
    (
        samples[samples.len() - 1],
        samples[samples.len() * 99 / 100],
    )
}

fn config(port: u16) -> OpenObserveConfig {
    let vars = [
        (URL_VARIABLE, format!("http://127.0.0.1:{port}")),
        (ORG_VARIABLE, "qip".to_string()),
    ];
    OpenObserveConfig::read(&|name| {
        vars.iter()
            .find(|(k, _)| *k == name)
            .map(|(_, v)| v.clone())
            .or_else(|| (name == INTERVAL_VARIABLE).then(|| "1".to_string()))
    })
    .unwrap()
    .unwrap()
}

/// Accept connections and, per `mode`, hold them open silently (`stall`) or
/// drop them at once (`reset`). Counts accepted connections.
fn hostile_collector(stall: bool) -> (u16, Arc<AtomicUsize>, Arc<AtomicBool>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    let accepted = Arc::new(AtomicUsize::new(0));
    let stop = Arc::new(AtomicBool::new(false));
    let (count, done) = (accepted.clone(), stop.clone());
    std::thread::spawn(move || {
        let mut held = Vec::new();
        while !done.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((stream, _)) => {
                    count.fetch_add(1, Ordering::SeqCst);
                    if stall {
                        held.push(stream);
                    }
                }
                Err(_) => std::thread::sleep(Duration::from_millis(5)),
            }
        }
    });
    (port, accepted, stop)
}

fn failures(telemetry: &Telemetry) -> u64 {
    telemetry
        .metrics
        .snapshot()
        .counter_total(names::TELEMETRY_EXPORT_FAILURES)
}

/// Mutation: make `emit` take the registry's snapshot under the emitter's own
/// call, or have `export_once` hold a lock across `post`. The emitter then
/// waits on the five-second read timeout and the slowest operation passes
/// 250 ms.
#[test]
fn a_collector_that_accepts_and_never_answers_does_not_slow_the_emitter() {
    let baseline = Telemetry::silent();
    let (baseline_max, baseline_p99) = emit(&baseline);

    let telemetry = Telemetry::silent();
    let (port, accepted, stop) = hostile_collector(true);
    let _drain = spawn(telemetry.clone(), config(port), Arc::new(SystemClock)).unwrap();
    // Premise: the drain is mid-flight against the stalled collector, so the
    // emitter below runs while a POST is blocked, not before one starts.
    let waited = Instant::now();
    while accepted.load(Ordering::SeqCst) == 0 {
        assert!(
            waited.elapsed() < Duration::from_secs(3),
            "the drain never dialled"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    let (max, p99) = emit(&telemetry);
    assert!(
        max < Duration::from_millis(250),
        "an emitter operation took {max:?} against a stalled collector (baseline max {baseline_max:?}): coupled to the drain"
    );
    assert!(
        p99 < baseline_p99 * 50 + Duration::from_millis(2),
        "p99 {p99:?} against baseline {baseline_p99:?}"
    );
    // The collector's failure is counted once the pass ends: two POSTs, each
    // bounded by the five-second read timeout, so about ten seconds. And
    // the emitter's own series were never lost to it.
    let waited = Instant::now();
    while failures(&telemetry) == 0 {
        assert!(
            waited.elapsed() < Duration::from_secs(15),
            "the stall was never counted as a failure"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    assert_eq!(
        telemetry
            .metrics
            .snapshot()
            .counter_total(names::ORDERS_SUBMITTED),
        OPERATIONS as u64,
        "every recorded order survived the stalled collector"
    );
    stop.store(true, Ordering::Relaxed);
}

#[test]
fn a_collector_that_drops_every_connection_is_counted_and_never_reaches_the_emitter() {
    let baseline = Telemetry::silent();
    let (_, baseline_p99) = emit(&baseline);

    let telemetry = Telemetry::silent();
    let (port, accepted, stop) = hostile_collector(false);
    let _drain = spawn(telemetry.clone(), config(port), Arc::new(SystemClock)).unwrap();
    let (max, p99) = emit(&telemetry);
    assert!(
        max < Duration::from_millis(250),
        "slowest operation {max:?}"
    );
    assert!(
        p99 < baseline_p99 * 50 + Duration::from_millis(2),
        "p99 {p99:?} against baseline {baseline_p99:?}"
    );
    let waited = Instant::now();
    while failures(&telemetry) == 0 {
        assert!(
            waited.elapsed() < Duration::from_secs(5),
            "dropped connections were not counted"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(
        accepted.load(Ordering::SeqCst) > 0,
        "premise: the collector was dialled"
    );
    stop.store(true, Ordering::Relaxed);
}
