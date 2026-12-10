//! R12-FABRIC-7042: `qip event-fabric mirror-lag` reads the mirror's durable
//! checkpoint file (ADR 0119 §2) and prints the lag as the mirror recorded
//! it. The file is written here by `write_checkpoint`, the one function the
//! mirror's pass writes it with, so the command reads the real format.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use qip_cli::event_fabric::{Environment, dispatch, grant};
use qip_core::SystemClock;
use qip_streaming::event_fabric::mirror::{MirrorCheckpoint, SourcePartition};
use qip_streaming::event_fabric::mirror_checkpoint::{DurableCheckpoint, write_checkpoint};
use qip_transport::retry::ThreadSleeper;

static DIRS: AtomicU64 = AtomicU64::new(0);

fn temp_dir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "qip-cli-mirror-lag-{}-{}",
        std::process::id(),
        DIRS.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn environment() -> Environment {
    Environment::new(
        Box::new(|_| None),
        Arc::new(SystemClock),
        Arc::new(ThreadSleeper),
        Box::new(grant::http_transport),
    )
}

fn source() -> SourcePartition {
    SourcePartition {
        region: "us-east4".to_string(),
        stream: "outcomes.test".to_string(),
        partition: 0,
    }
}

fn arguments(dir: &std::path::Path, partition: &str) -> Vec<String> {
    [
        "mirror-lag",
        "--checkpoint-dir",
        dir.to_str().unwrap(),
        "--source-region",
        "us-east4",
        "--stream",
        "outcomes.test",
        "--partition",
        partition,
    ]
    .into_iter()
    .map(str::to_string)
    .collect()
}

fn write(dir: &std::path::Path, next: u64, committed: u64) {
    write_checkpoint(
        dir,
        &source(),
        &DurableCheckpoint {
            checkpoint: MirrorCheckpoint {
                next_offset: next,
                last_batch_hash: Some("b".repeat(64)),
            },
            source_committed: committed,
        },
    )
    .unwrap();
}

/// The line is the difference of the two recorded figures and names both.
///
/// Mutation (run, failed, restored): `mirror_lag::run` printing the next
/// offset where the lag belongs — the exact line no longer matches.
#[test]
fn the_mirror_lag_command_reports_the_recorded_lag_against_the_recorded_bound() {
    let dir = temp_dir();
    write(&dir, 3, 5);
    let reported = dispatch(&arguments(&dir, "0"), &environment()).expect("a checkpoint exists");
    assert_eq!(reported.code, 0);
    assert_eq!(
        reported.lines,
        vec!["MIRROR LAG us-east4.outcomes.test:0: 2 (next offset 3, source committed 5)"]
    );
    // Premise for the difference: caught up reads as zero, not as an absence.
    write(&dir, 5, 5);
    let caught_up = dispatch(&arguments(&dir, "0"), &environment()).unwrap();
    assert_eq!(
        caught_up.lines,
        vec!["MIRROR LAG us-east4.outcomes.test:0: 0 (next offset 5, source committed 5)"]
    );
}

/// No file is not a lag of zero; a file behind the wrong partition is no file.
///
/// Mutation (run, failed, restored): `run` mapping the missing-file `None` to
/// a lag of zero — `expect_err` on the absent partition fails.
#[test]
fn a_partition_with_no_checkpoint_is_refused_and_not_reported_as_caught_up() {
    let dir = temp_dir();
    write(&dir, 3, 5);
    assert!(dispatch(&arguments(&dir, "0"), &environment()).is_ok());
    let refused =
        dispatch(&arguments(&dir, "1"), &environment()).expect_err("partition 1 never ran");
    assert!(
        refused.message().contains("never ran"),
        "{}",
        refused.message()
    );
}

/// A position ahead of the bound, and a file that does not parse, are refused.
///
/// Mutation (run, failed, restored): `lag_records` using `saturating_sub` —
/// the ahead-of-bound case prints a lag of zero and `expect_err` fails.
#[test]
fn a_checkpoint_ahead_of_its_bound_or_unreadable_is_refused() {
    let dir = temp_dir();
    write(&dir, 6, 5);
    let ahead = dispatch(&arguments(&dir, "0"), &environment()).expect_err("ahead of the bound");
    assert!(
        ahead.message().contains("lost committed records"),
        "{}",
        ahead.message()
    );
    std::fs::write(
        dir.join("us-east4.outcomes.test.p0.checkpoint"),
        "garbage\n",
    )
    .unwrap();
    assert!(dispatch(&arguments(&dir, "0"), &environment()).is_err());
}

/// Arguments are exact: a repeated, unknown, missing or non-numeric one is
/// refused before any file is read.
///
/// Mutation (run, failed, restored): delete the duplicate-flag refusal in
/// `parse_arguments` — the `given twice` case is accepted.
#[test]
fn the_mirror_lag_arguments_are_refused_unless_exact() {
    let dir = temp_dir();
    write(&dir, 3, 5);
    let ok = arguments(&dir, "0");
    assert!(dispatch(&ok, &environment()).is_ok(), "premise");
    let mut twice = ok.clone();
    twice.extend(["--stream".to_string(), "x".to_string()]);
    assert!(
        dispatch(&twice, &environment())
            .unwrap_err()
            .message()
            .contains("given twice")
    );
    let mut unknown = ok.clone();
    unknown.push("--peer".to_string());
    assert!(dispatch(&unknown, &environment()).is_err());
    assert!(dispatch(&ok[..ok.len() - 2], &environment()).is_err());
    assert!(dispatch(&arguments(&dir, "zero"), &environment()).is_err());
    assert!(dispatch(&arguments(&dir, "-1"), &environment()).is_err());
}
