//! The warehouse load check's window after deploy (R12-DATA-8127, round 5).
//!
//! `qip-deepbrain` test `warehouse_dev_resolution.rs` computes the bound:
//! the committed dev deep brain opens its first claim 12 hours in (cycle 2)
//! with a 20-day (480 h) horizon, so no resolved outcome reaches the
//! warehouse before 492 hours of feed time. At dev's 300 s cadence feed time
//! and wall clock advance together. `scripts/post-deploy/warehouse-load.sh`
//! takes that 492 h figure as WINDOW_HOURS: from DEPLOYED_AT (Unix seconds)
//! past 492 h, an empty table fails by default even when EVALUATIONS=0 says
//! the deep brain resolved nothing; before that window it stays UNMEASURED
//! and exits 0; an explicit REQUIRE_ROWS overrides the default either way.
//!
//! Mutations: drop `default_require="$window_passed"` (the past-window case
//! exits 0 as UNMEASURED); change `-ge` to `-lt` (the within-window case
//! fails); drop the DEPLOYED_AT whole-number test (the malformed case
//! reaches bq); change WINDOW_HOURS from 492 to another number (the bound
//! assertion fails).
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../..")
}

fn read(relative: &str) -> String {
    std::fs::read_to_string(root().join(relative)).unwrap_or_else(|e| panic!("{relative}: {e}"))
}

#[test]
fn an_empty_warehouse_past_the_computed_window_fails_and_within_it_stays_unmeasured() {
    use std::os::unix::fs::PermissionsExt;

    // The window is the bound the dev-resolution test records: 12 h to the
    // first claim plus its 480 h (20-day) horizon.
    let script = read("scripts/post-deploy/warehouse-load.sh");
    let bound = read("backend/crates/apps/qip-deepbrain/tests/warehouse_dev_resolution.rs");
    assert!(
        bound.contains("const DEV_CLAIM_HORIZON_HOURS: i64 = 480;"),
        "the dev-resolution test no longer records the 480 h (20-day) horizon"
    );
    assert!(
        bound.contains("const DEV_FEED_HOURS_TO_FIRST_GRADE: i64 = 12 + DEV_CLAIM_HORIZON_HOURS;"),
        "the dev-resolution test no longer records the 12 h claim cycle beside the horizon"
    );
    let window = script
        .lines()
        .find_map(|line| line.strip_prefix("WINDOW_HOURS="))
        .and_then(|value| value.parse::<i64>().ok())
        .unwrap_or_else(|| panic!("the script sets WINDOW_HOURS"));
    assert_eq!(
        window,
        12 + 480,
        "WINDOW_HOURS is not the computed bound (12 h + 480 h) the dev-resolution test records"
    );
    assert!(
        script.contains("DEPLOYED_AT is a whole number of Unix seconds"),
        "the script no longer refuses a malformed DEPLOYED_AT"
    );
    assert!(
        script.contains("warehouse_dev_resolution.rs"),
        "the script does not name the test whose computed bound is its window"
    );

    let dir = std::env::temp_dir().join(format!("qip-warehouse-window-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let called = dir.join("bq-called");
    let stub = |name: &str, body: &str| {
        let p = dir.join(name);
        std::fs::write(&p, format!("#!/usr/bin/env bash\n{body}\n")).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    };
    let staged = "gs://b/warehouse-staging/resolved_outcomes/a.ndjson\\n";
    let run = |rows: &str,
               evaluations: Option<&str>,
               require: Option<&str>,
               deployed_at: Option<&str>|
     -> (Option<i32>, String, bool) {
        let _ = std::fs::remove_file(&called);
        stub(
            "bq",
            &format!("touch {}\nprintf 'n\\n{rows}\\n'", called.display()),
        );
        stub("gcloud", &format!("printf '{staged}'"));
        let mut command = Command::new("bash");
        command
            .arg(root().join("scripts/post-deploy/warehouse-load.sh"))
            .env(
                "PATH",
                format!("{}:{}", dir.display(), std::env::var("PATH").unwrap()),
            )
            .env("PROJECT", "proj-x")
            .env("ENVIRONMENT", "dev")
            .env("REGION", "us-east4");
        if let Some(value) = evaluations {
            command.env("EVALUATIONS", value);
        }
        if let Some(value) = require {
            command.env("REQUIRE_ROWS", value);
        }
        if let Some(value) = deployed_at {
            command.env("DEPLOYED_AT", value);
        }
        let out = command.output().unwrap();
        (
            out.status.code(),
            format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            ),
            called.exists(),
        )
    };

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let past = (now.saturating_sub(window as u64 * 3600 + 120)).to_string();
    let within = (now.saturating_sub(window as u64 * 3600 - 120)).to_string();

    // Past the window with no load and no evaluations: the default is strict,
    // so an empty table fails instead of reporting UNMEASURED.
    let (code, text, called) = run("0", Some("0"), None, Some(&past));
    assert_eq!(
        code,
        Some(1),
        "an empty table past the 492 h window must fail by default: {text}"
    );
    assert!(text.contains("no load has landed"), "{text}");
    assert!(
        text.contains("492 h after deploy") && text.contains(&past),
        "the failure does not name the window and DEPLOYED_AT: {text}"
    );
    assert!(called, "bq was not asked before the window judgment");

    // Inside the window: the same empty table with no evaluations is still
    // UNMEASURED and exits 0.
    let (code, text, _) = run("0", Some("0"), None, Some(&within));
    assert_eq!(
        code,
        Some(0),
        "an empty table inside the 492 h window must stay UNMEASURED: {text}"
    );
    assert!(text.contains("UNMEASURED"), "{text}");

    // No DEPLOYED_AT named: the legacy default holds, so EVALUATIONS=0 is
    // UNMEASURED.
    let (code, text, _) = run("0", Some("0"), None, None);
    assert_eq!(code, Some(0), "{text}");
    assert!(text.contains("UNMEASURED"), "{text}");

    // An explicit REQUIRE_ROWS=0 overrides the past-window default.
    let (code, text, _) = run("0", Some("0"), Some("0"), Some(&past));
    assert_eq!(
        code,
        Some(0),
        "explicit REQUIRE_ROWS=0 must override the window default: {text}"
    );
    assert!(text.contains("UNMEASURED"), "{text}");

    // An explicit REQUIRE_ROWS=1 fails inside the window as well.
    let (code, text, _) = run("0", Some("0"), Some("1"), Some(&within));
    assert_eq!(code, Some(1), "explicit REQUIRE_ROWS=1 must fail: {text}");
    assert!(text.contains("no load has landed"), "{text}");

    // A table with rows in the window is judged on the staging half, not on
    // the evaluation count.
    let (code, text, _) = run("3", Some("0"), None, Some(&within));
    assert_eq!(code, Some(0), "rows and a staged object must pass: {text}");
    assert!(text.contains("3 rows"), "{text}");

    // Past the window with evaluations above zero fails too.
    let (code, text, _) = run("0", Some("7"), None, Some(&past));
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("no load has landed"), "{text}");

    // A malformed DEPLOYED_AT is refused before any query is sent.
    let (code, text, called) = run("0", Some("0"), None, Some("yesterday"));
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("DEPLOYED_AT is a whole number"), "{text}");
    assert!(!called, "a refused DEPLOYED_AT reached bq");

    let _ = std::fs::remove_dir_all(&dir);
}
