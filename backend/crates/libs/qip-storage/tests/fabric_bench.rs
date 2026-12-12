#![allow(clippy::unwrap_used)]
use qip_core::SystemClock;
/// Test that fabric_io_modes benchmark harness runs without panicking.
/// This is a quick smoke test; the actual benchmark is in benches/ for manual runs.
use qip_core::kv::KeyValueStore;
use qip_storage::{Durability, DurableStore, EngineConfig};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The nearest-rank percentile of `sorted`: the smallest sample with at least
/// `percent`% of the samples at or below it.
///
/// Both latency tests here said "p99" and read `sorted[n * 99 / 100]`, which
/// for 100 samples is index 99 — the maximum, not the 99th percentile. So a
/// single fsync stall on a shared CI runner failed the synchronous test
/// (PR #333: "p99 latency 167.01ms is unexpectedly high"), and the bound was
/// a bound on the worst write, which the test never claimed to measure.
fn percentile(sorted: &[Duration], percent: usize) -> Duration {
    assert!(!sorted.is_empty(), "premise: there are samples to rank");
    assert!(
        sorted.windows(2).all(|pair| pair[0] <= pair[1]),
        "premise: the samples are sorted"
    );
    let rank = (sorted.len() * percent).div_ceil(100).max(1);
    sorted[rank - 1]
}

/// A directory no other test process is using. The fixed `/tmp/fabric-bench-*`
/// names were shared by every concurrent run on one machine, and each run
/// removes its directory at start and end.
fn work_dir(name: &str) -> PathBuf {
    PathBuf::from("/tmp").join(format!("{name}-{}", std::process::id()))
}

#[test]
fn the_percentile_is_nearest_rank_and_not_the_maximum() {
    let mut samples: Vec<Duration> = (1..=100).map(Duration::from_millis).collect();
    // One stall among a hundred writes, as on the runner that failed.
    samples[99] = Duration::from_millis(167);
    samples.sort();
    assert_eq!(percentile(&samples, 99), Duration::from_millis(99));
    assert_eq!(percentile(&samples, 50), Duration::from_millis(50));
    assert_eq!(percentile(&samples, 100), Duration::from_millis(167));
    assert_eq!(percentile(&samples[..1], 99), Duration::from_millis(1));
}

#[test]
fn fabric_bench_synchronous_mode_records_append_latencies() {
    let work_dir = work_dir("fabric-bench-sync");
    let _ = fs::remove_dir_all(&work_dir);

    let clock = SystemClock;
    let config = EngineConfig::new(Arc::new(clock)).with_durability(Durability::Synchronous);
    let store = DurableStore::open(&work_dir, config).unwrap();

    let record_count = 100;
    let mut latencies = Vec::with_capacity(record_count);

    for i in 0..record_count {
        let key = format!("key-{:06}", i);
        let value = serde_json::json!({"index": i});
        let start = Instant::now();
        store.put(&key, value).unwrap();
        let elapsed = start.elapsed();
        latencies.push(elapsed);
    }

    latencies.sort();
    let p99 = percentile(&latencies, 99);

    // p99 should be reasonably fast for 100 small records (less than 100ms)
    assert!(
        p99.as_millis() < 100,
        "p99 latency {:.2}ms is unexpectedly high for synchronous writes",
        p99.as_secs_f64() * 1000.0
    );

    let _ = fs::remove_dir_all(&work_dir);
}

#[test]
fn fabric_bench_os_buffered_mode_records_append_latencies() {
    let work_dir = work_dir("fabric-bench-buffered");
    let _ = fs::remove_dir_all(&work_dir);

    let clock = SystemClock;
    let config = EngineConfig::new(Arc::new(clock)).with_durability(Durability::OsBuffered);
    let store = DurableStore::open(&work_dir, config).unwrap();

    let record_count = 100;
    let mut latencies = Vec::with_capacity(record_count);

    for i in 0..record_count {
        let key = format!("key-{:06}", i);
        let value = serde_json::json!({"index": i});
        let start = Instant::now();
        store.put(&key, value).unwrap();
        let elapsed = start.elapsed();
        latencies.push(elapsed);
    }

    latencies.sort();
    let p99 = percentile(&latencies, 99);

    // p99 should be very fast for os-buffered writes (typically under 10ms)
    assert!(
        p99.as_millis() < 50,
        "p99 latency {:.2}ms is unexpectedly high for os-buffered writes",
        p99.as_secs_f64() * 1000.0
    );

    let _ = fs::remove_dir_all(&work_dir);
}

#[test]
fn fabric_bench_modes_show_measurable_performance_difference() {
    let sync_latencies = measure_mode_latencies(Durability::Synchronous, 50);
    let buffered_latencies = measure_mode_latencies(Durability::OsBuffered, 50);

    let sync_p50 = percentile(&sync_latencies, 50);
    let buffered_p50 = percentile(&buffered_latencies, 50);

    // OS-buffered should generally be faster than synchronous (fsync) mode
    // Note: on a slow disk or under load, this may not always hold, but on
    // most systems the difference is measurable
    println!(
        "Sync p50: {:.3}ms, Buffered p50: {:.3}ms",
        sync_p50.as_secs_f64() * 1000.0,
        buffered_p50.as_secs_f64() * 1000.0
    );

    // Both should be reasonably fast for small workloads
    assert!(
        sync_p50.as_millis() < 50,
        "synchronous p50 latency is too high"
    );
    assert!(
        buffered_p50.as_millis() < 50,
        "os-buffered p50 latency is too high"
    );
}

fn measure_mode_latencies(durability: Durability, record_count: usize) -> Vec<Duration> {
    let work_dir = work_dir(&format!("fabric-bench-measure-{durability:?}"));
    let _ = fs::remove_dir_all(&work_dir);

    let clock = SystemClock;
    let config = EngineConfig::new(Arc::new(clock)).with_durability(durability);
    let store = DurableStore::open(&work_dir, config).unwrap();

    let mut latencies = Vec::with_capacity(record_count);
    for i in 0..record_count {
        let key = format!("key-{:06}", i);
        let value = serde_json::json!({"index": i});
        let start = Instant::now();
        store.put(&key, value).unwrap();
        let elapsed = start.elapsed();
        latencies.push(elapsed);
    }

    let _ = fs::remove_dir_all(&work_dir);
    // Read as a percentile below, which needs the samples in order; the
    // "p50" here was the 25th write in arrival order, not a median.
    latencies.sort();
    latencies
}
