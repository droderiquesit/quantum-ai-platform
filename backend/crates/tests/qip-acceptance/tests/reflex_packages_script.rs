//! R12-REASON-7203 (c): the post-deploy check over published reflex packages.
//!
//! The script only runs against a deployment, so what this suite pins is its
//! decision: with a scripted `qip reflex-package verify` it passes only when
//! every `*.json` under PACKAGES_DIR verifies against the bundle it was given,
//! fails naming a refused file, reports UNMEASURED on an empty directory
//! (a failure under REQUIRE=1), and names a missing bundle, directory or
//! binary. It also pins the argv to the verbs the CLI serves.

#![allow(clippy::unwrap_used, clippy::expect_used)] // a panic is the failure report

use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../..")
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("qip-reflex-check-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A stand-in `qip` that pins the argv the script passes, records each file it
/// was asked to verify, and refuses the file named in REFUSE_FILE.
fn stub(dir: &Path) -> PathBuf {
    let path = dir.join("qip-stub");
    let script = r#"#!/usr/bin/env bash
set -euo pipefail
[ "$#" -eq 5 ] || { echo "bad argv: $*" >&2; exit 9; }
[ "$1" = "reflex-package" ] && [ "$2" = "verify" ] || { echo "bad verb: $*" >&2; exit 9; }
[ "$4" = "--trust-bundle" ] || { echo "no bundle flag: $*" >&2; exit 9; }
printf '%s\n' "$3" >> "$STUB_LOG"
if [ -n "${REFUSE_FILE:-}" ] && [ "$(basename "$3")" = "$REFUSE_FILE" ]; then
  echo "reflex package: refused, expired at 2026-01-01"
  exit 3
fi
echo "reflex package verified; it loads"
"#;
    std::fs::write(&path, script).unwrap();
    let status = Command::new("chmod").arg("+x").arg(&path).status().unwrap();
    assert!(status.success());
    path
}

struct Run {
    code: i32,
    stdout: String,
    stderr: String,
    seen: String,
}

fn run_script(
    dir: &Path,
    packages: Option<&Path>,
    bundle: Option<&Path>,
    qip: Option<&Path>,
    require: bool,
    refuse: Option<&str>,
) -> Run {
    let log = dir.join("seen.log");
    let _ = std::fs::remove_file(&log);
    let mut command = Command::new("bash");
    command
        .arg(root().join("scripts/post-deploy/reflex-packages.sh"))
        .env_clear()
        .env("PATH", std::env::var("PATH").unwrap_or_default())
        .env("STUB_LOG", &log)
        .env(
            "QIP_BIN",
            qip.map(|p| p.display().to_string()).unwrap_or_default(),
        )
        .env("REQUIRE", if require { "1" } else { "0" });
    if let Some(dir) = packages {
        command.env("PACKAGES_DIR", dir);
    }
    if let Some(bundle) = bundle {
        command.env("TRUST_BUNDLE", bundle);
    }
    if let Some(file) = refuse {
        command.env("REFUSE_FILE", file);
    }
    let out = command.output().expect("bash runs");
    Run {
        code: out.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&out.stdout).to_string(),
        stderr: String::from_utf8_lossy(&out.stderr).to_string(),
        seen: std::fs::read_to_string(&log).unwrap_or_default(),
    }
}

/// Mutation: drop the non-zero check in the loop (print `ok:` without running
/// the verifier) — the refusal test below passes when it must fail, and the
/// recorded argv assertion fails.
#[test]
fn every_published_package_is_verified_and_a_refusal_fails_naming_the_file() {
    let dir = scratch("refused");
    let packages = dir.join("data/reflex-packages");
    std::fs::create_dir_all(&packages).unwrap();
    std::fs::write(packages.join("alpha.json"), b"{}").unwrap();
    std::fs::write(packages.join("beta.json"), b"{}").unwrap();
    let bundle = dir.join("bundle.json");
    std::fs::write(&bundle, b"{}").unwrap();
    let qip = stub(&dir);

    let pass = run_script(
        &dir,
        Some(&packages),
        Some(&bundle),
        Some(&qip),
        false,
        None,
    );
    assert_eq!(pass.code, 0, "{}{}", pass.stdout, pass.stderr);
    assert!(
        pass.stdout.contains("2 reflex package(s)"),
        "{}",
        pass.stdout
    );
    let seen: Vec<String> = pass.seen.lines().map(str::to_string).collect();
    assert_eq!(
        seen,
        vec![
            packages.join("alpha.json").display().to_string(),
            packages.join("beta.json").display().to_string(),
        ]
    );
    // The check changed nothing under the reviewed directory.
    let mut left: Vec<String> = std::fs::read_dir(&packages)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    left.sort();
    assert_eq!(left, vec!["alpha.json", "beta.json"]);

    let refused = run_script(
        &dir,
        Some(&packages),
        Some(&bundle),
        Some(&qip),
        false,
        Some("beta.json"),
    );
    assert_eq!(refused.code, 1, "{}{}", refused.stdout, refused.stderr);
    assert!(
        refused.stderr.contains("beta.json") && refused.stderr.contains("refused"),
        "{}",
        refused.stderr
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Mutation: make the empty-directory arm exit 0 under REQUIRE=1 — the
/// REQUIRE assertion fails; remove the UNMEASURED exit and it fails with the
/// missing-bundle or exit-code check below.
#[test]
fn an_empty_reviewed_path_is_unmeasured_and_require_turns_that_into_a_failure() {
    let dir = scratch("empty");
    let packages = dir.join("data/reflex-packages");
    std::fs::create_dir_all(&packages).unwrap();
    let bundle = dir.join("bundle.json");
    std::fs::write(&bundle, b"{}").unwrap();
    let qip = stub(&dir);

    let unmeasured = run_script(
        &dir,
        Some(&packages),
        Some(&bundle),
        Some(&qip),
        false,
        None,
    );
    assert_eq!(
        unmeasured.code, 0,
        "{}{}",
        unmeasured.stdout, unmeasured.stderr
    );
    assert!(
        unmeasured.stdout.contains("UNMEASURED"),
        "{}",
        unmeasured.stdout
    );
    assert!(unmeasured.seen.is_empty(), "the verifier ran on no file");

    let required = run_script(&dir, Some(&packages), Some(&bundle), Some(&qip), true, None);
    assert_eq!(required.code, 1, "{}{}", required.stdout, required.stderr);
    assert!(required.stderr.contains("REQUIRE=1"), "{}", required.stderr);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Missing settings are named rather than read as an empty tree that passes.
///
/// Mutation: default TRUST_BUNDLE to `/dev/null` — the unreadable/empty bundle
/// case reaches the verifier instead of being refused here.
#[test]
fn a_missing_bundle_directory_or_binary_is_named() {
    let dir = scratch("missing");
    let packages = dir.join("data/reflex-packages");
    std::fs::create_dir_all(&packages).unwrap();
    std::fs::write(packages.join("alpha.json"), b"{}").unwrap();
    let bundle = dir.join("bundle.json");
    std::fs::write(&bundle, b"{}").unwrap();
    let qip = stub(&dir);

    let no_bundle = run_script(&dir, Some(&packages), None, Some(&qip), false, None);
    assert_eq!(no_bundle.code, 1);
    assert!(
        no_bundle.stderr.contains("TRUST_BUNDLE"),
        "{}",
        no_bundle.stderr
    );

    let missing_bundle = dir.join("absent.json");
    let unreadable = run_script(
        &dir,
        Some(&packages),
        Some(&missing_bundle),
        Some(&qip),
        false,
        None,
    );
    assert_eq!(unreadable.code, 1);
    assert!(
        unreadable.stderr.contains("TRUST_BUNDLE"),
        "{}",
        unreadable.stderr
    );

    let no_dir = dir.join("absent-packages");
    let no_packages = run_script(&dir, Some(&no_dir), Some(&bundle), Some(&qip), false, None);
    assert_eq!(no_packages.code, 1);
    assert!(
        no_packages.stderr.contains("PACKAGES_DIR"),
        "{}",
        no_packages.stderr
    );

    let no_bin = dir.join("absent-qip");
    let no_qip = run_script(
        &dir,
        Some(&packages),
        Some(&bundle),
        Some(&no_bin),
        false,
        None,
    );
    assert_eq!(no_qip.code, 1);
    assert!(no_qip.stderr.contains("QIP_BIN"), "{}", no_qip.stderr);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The script calls the verb qip-cli serves and reads only the reviewed
/// directory, so a renamed CLI step cannot leave a check that always fails.
#[test]
fn the_script_calls_the_verified_verb_and_reads_the_reviewed_directory() {
    let script =
        std::fs::read_to_string(root().join("scripts/post-deploy/reflex-packages.sh")).unwrap();
    assert!(
        script.contains("reflex-package verify"),
        "the script names no CLI verb"
    );
    assert!(
        script.contains(
            "\"$QIP_BIN\" reflex-package verify \"$file\" --trust-bundle \"$TRUST_BUNDLE\""
        )
    );
    let cli =
        std::fs::read_to_string(root().join("backend/crates/apps/qip-cli/src/reflex_package.rs"))
            .unwrap();
    assert!(
        cli.contains("\"verify\""),
        "qip reflex-package no longer serves verify"
    );
}
