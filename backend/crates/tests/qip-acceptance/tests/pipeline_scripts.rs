//! The scripts the pipeline runs, run for real.
//!
//! Three things, each about the pipeline doing less than its text said.
//!
//! **The secret scan reads the history, not only the tree (CICD-006).**
//! `scripts/check-secrets.sh` greps the tree as it stands. A credential
//! committed in one commit and deleted in the next passes that from the
//! second commit onwards, while every clone still carries the blob — and the
//! pipeline's own comment said the check "runs on the diff", which it never
//! did. `--history` reads every line any commit added instead.
//!
//! These tests run the real script against a scratch repository built here,
//! because the property is about what `git` holds and no amount of reading
//! the script's text shows that. The credential-shaped value is assembled at
//! run time so this file carries nothing a scanner would stop on.
//!
//! **The development tooling's tests run in the pipeline (CICD-030,
//! CICD-035).** The model gateway and the fleet's dispatcher and worker each
//! had a test file and no job ran any of them.
//!
//! **A gate is a step of a job, not a word in the file (CICD-015).** The
//! older check for "the pipeline runs X" is a substring search over ci.yml,
//! which a comment satisfies.
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_acceptance::{read, repository_root as repo_root};
use std::path::{Path, PathBuf};
use std::process::Command;

fn scratch(name: &str) -> PathBuf {
    let path =
        std::env::temp_dir().join(format!("qip-secret-history-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    path
}

/// Run `git` in `dir` with an identity of its own, so the fixture commits do
/// not depend on, or sign with, whatever the machine running the suite has
/// configured.
fn git(dir: &Path, arguments: &[&str]) -> String {
    let output = Command::new("git")
        .current_dir(dir)
        .args([
            "-c",
            "user.name=fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "init.defaultBranch=main",
        ])
        .args(arguments)
        .output()
        .expect("git runs");
    assert!(
        output.status.success(),
        "git {arguments:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).trim().to_string()
}

/// The real script, run in `dir`: its exit code, stdout and stderr.
fn scan(dir: &Path, arguments: &[&str]) -> (Option<i32>, String, String) {
    let output = Command::new("bash")
        .arg(repo_root().join("scripts/check-secrets.sh"))
        .args(arguments)
        .current_dir(dir)
        .output()
        .expect("bash runs the scanner");
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
    )
}

/// A repository whose first commit adds a credential-shaped value and whose
/// second deletes it. Returns the directory, the first commit and the value.
fn repository_with_a_deleted_secret(name: &str) -> (PathBuf, String, String) {
    // The shape of an AWS access key id, which the scanner's second pattern
    // names. Built here rather than written out; see the module comment.
    let secret = format!("AKIA{}", "Q".repeat(16));
    let dir = scratch(name);
    git(&dir, &["init", "--quiet"]);
    std::fs::create_dir_all(dir.join("config")).unwrap();
    std::fs::write(
        dir.join("config/settings.toml"),
        format!("region = \"us-east-1\"\nkey_id = {secret}\n"),
    )
    .unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "add settings"]);
    let introduced = git(&dir, &["rev-parse", "HEAD"]);
    std::fs::write(dir.join("config/settings.toml"), "region = \"us-east-1\"\n").unwrap();
    git(&dir, &["commit", "--quiet", "-am", "remove the key"]);
    (dir, introduced, secret)
}

/// The failure this prevents: the tree scan could not see a private key.
/// Its first pattern begins with dashes, so `git grep` read it as an option,
/// exited 129 ("unknown option"), and the script's `2>/dev/null` and `if`
/// reported that as "no match". `make check` said "nothing found" over a
/// committed PEM key, and only the history scan in ci could catch one
/// (R12-CICD-8031, found by the AUDIT-5 verification on 2026-10-24).
///
/// Mutation: drop the `-e` before `"$pattern"` in the tree scan's `git grep`.
/// The scan exits 0 and the exit-1 assertion fails.
#[test]
fn a_private_key_left_in_the_tree_fails_the_tree_scan() {
    // Built at run time, as the module comment asks, so this file never
    // holds the header it tests for.
    let header = format!("{} RSA PRIVATE KEY{}", "-----BEGIN", "-----");
    let dir = scratch("private-key-in-tree");
    git(&dir, &["init", "--quiet"]);
    std::fs::create_dir_all(dir.join("config")).unwrap();
    std::fs::write(dir.join("config/signing.pem"), format!("{header}\nMIIE\n")).unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "add a key"]);

    // Premise: the key is in the tree being scanned, outside the `tests/`
    // exclusion, so a pass here could only mean the pattern never ran.
    assert!(
        git(&dir, &["ls-files"])
            .lines()
            .any(|l| l == "config/signing.pem"),
        "the fixture is not tracked"
    );

    let (code, stdout, stderr) = scan(&dir, &[]);
    assert_eq!(
        code,
        Some(1),
        "the tree scan passed a committed private key: {stdout}{stderr}"
    );
    assert!(
        stderr.contains("config/signing.pem:1:"),
        "the finding does not name the file and line: {stderr}"
    );
}

/// The failure this prevents: a credential that was committed and then
/// deleted is invisible to a scan of the tree, so the pipeline went green on
/// a repository every clone of which still held the key.
///
/// Mutation: limit the history scan's `git log` to the newest commit (`-1`).
/// The finding disappears and the exit-1 assertion fails.
#[test]
fn a_secret_committed_and_then_deleted_passes_the_tree_scan_and_fails_the_history_scan() {
    let (dir, introduced, secret) = repository_with_a_deleted_secret("deleted");

    // Premise: the tree scan really does miss it. Without this the test
    // would pass on a fixture whose secret never left the tree, proving
    // nothing about history.
    let (code, stdout, stderr) = scan(&dir, &[]);
    assert_eq!(code, Some(0), "the tree scan found it after all: {stderr}");
    assert!(stdout.contains("secret scan: nothing found"), "{stdout}");

    let (code, stdout, stderr) = scan(&dir, &["--history"]);
    assert_eq!(
        code,
        Some(1),
        "the history scan did not fail on a secret one commit back: {stdout}{stderr}"
    );
    assert!(
        stderr.contains(&format!(
            "possible secret added by {introduced} in config/settings.toml"
        )),
        "the finding does not name the commit that added it and the path: {stderr}"
    );
    // A scanner that prints what it found has published it again, in a log
    // that outlives the rotation.
    assert!(
        !stderr.contains(&secret) && !stdout.contains(&secret),
        "the scan reprinted the secret it found"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

/// The failure this prevents: a history scan with no way to record "this was
/// read and rotated" fails for ever on an old commit, which is the build
/// people learn to ignore — and one whose record needs no reason is a mute
/// button.
///
/// Mutation: drop the trailing space from the `grep -qF -- "$commit $path "`
/// match, so a line with no reason acknowledges the finding. The first
/// assertion below fails.
#[test]
fn a_reviewed_finding_is_skipped_only_when_the_record_says_what_it_was() {
    let (dir, introduced, _) = repository_with_a_deleted_secret("reviewed");
    std::fs::create_dir_all(dir.join("scripts")).unwrap();
    let record = dir.join("scripts/secrets-reviewed.txt");

    // Premise: unrecorded, it fails.
    assert_eq!(scan(&dir, &["--history"]).0, Some(1));

    std::fs::write(&record, format!("{introduced} config/settings.toml\n")).unwrap();
    let (code, _, stderr) = scan(&dir, &["--history"]);
    assert_eq!(
        code,
        Some(1),
        "a record with no reason silenced the finding: {stderr}"
    );

    std::fs::write(
        &record,
        format!("{introduced} config/settings.toml rotated: fixture key, dead\n"),
    )
    .unwrap();
    let (code, stdout, stderr) = scan(&dir, &["--history"]);
    assert_eq!(code, Some(0), "a recorded finding still fails: {stderr}");
    assert!(
        stdout.contains("secret scan: nothing found in 2 commits of history"),
        "{stdout}"
    );

    // And the record is for one commit and one path, not for the secret: a
    // different commit adding the same value is a new finding.
    std::fs::write(
        &record,
        format!("{} config/settings.toml rotated: fixture\n", "0".repeat(40)),
    )
    .unwrap();
    assert_eq!(scan(&dir, &["--history"]).0, Some(1));

    let _ = std::fs::remove_dir_all(&dir);
}

/// The failure this prevents: `actions/checkout` clones one commit unless
/// told otherwise. A history scan run on that reads one commit, finds
/// nothing, and says the history is clean.
///
/// Mutation: delete the `--is-shallow-repository` refusal. The scan of the
/// shallow clone exits 0 with "nothing found in 1 commits of history".
#[test]
fn a_shallow_clone_is_refused_rather_than_reported_clean() {
    let (dir, _, _) = repository_with_a_deleted_secret("shallow-origin");
    let clone = scratch("shallow-clone");
    git(
        &clone,
        &[
            "clone",
            "--quiet",
            "--depth",
            "1",
            &format!("file://{}", dir.display()),
            ".",
        ],
    );
    // Premise: the clone is shallow and the origin is not, so the two
    // verdicts below differ because of depth and nothing else.
    assert_eq!(
        git(&clone, &["rev-parse", "--is-shallow-repository"]),
        "true"
    );
    assert_eq!(
        git(&dir, &["rev-parse", "--is-shallow-repository"]),
        "false"
    );
    assert_eq!(scan(&dir, &["--history"]).0, Some(1));

    let (code, stdout, stderr) = scan(&clone, &["--history"]);
    assert_eq!(
        code,
        Some(2),
        "a one-commit clone was scanned as if it were the history: {stdout}{stderr}"
    );
    assert!(stderr.contains("shallow clone"), "{stderr}");
    assert!(!stdout.contains("nothing found"), "{stdout}");

    // A mistyped flag must not fall through to the tree scan and print its
    // "nothing found" either.
    let (code, stdout, _) = scan(&dir, &["--histroy"]);
    assert_eq!(code, Some(2));
    assert!(!stdout.contains("nothing found"), "{stdout}");

    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&clone);
}

/// The failure this prevents: the mode existing and no pipeline running it,
/// or running it on the one-commit clone it refuses. Every change's own tree
/// is scanned by the `policy` job; the history is scanned daily.
///
/// Mutation: delete the `--history` step from algorik-comprehensive.yml, or
/// its `git fetch --unshallow`.
#[test]
fn the_pipeline_runs_the_history_scan_on_a_full_clone() {
    let policy = qip_acceptance::eng_job_commands("policy");
    assert!(
        policy.contains(&"./scripts/check-secrets.sh".to_string()),
        "the policy job no longer scans the tree: {policy:?}"
    );
    let daily = read(".github/workflows/algorik-comprehensive.yml");
    assert!(
        daily.lines().any(|line| line == "  schedule:"),
        "premise: algorik-comprehensive.yml runs on a schedule"
    );
    let scan = daily
        .lines()
        .map(str::trim)
        .find(|line| {
            line.starts_with("run:") && line.ends_with("./scripts/check-secrets.sh --history")
        })
        .unwrap_or_else(|| panic!("algorik-comprehensive.yml does not run the history scan"));
    assert!(
        scan.contains("git fetch --unshallow --quiet && "),
        "the history scan runs on a shallow clone, which it refuses: {scan}"
    );
}

/// The failure this prevents (CICD-015): a gate dropped from the pipeline
/// while the pipeline still mentions it. Each algorik-ci.yml job has to run
/// the engine job of its own name, unconditionally once selected, and the
/// aggregate job has to run the gate that judges them.
///
/// Mutation: comment out `- run: ./eng verify job policy` in algorik-ci.yml,
/// or add `continue-on-error: true` under it.
#[test]
fn every_gate_the_pipeline_claims_is_a_step_of_its_own_job_and_not_a_mention() {
    const JOBS: [&str; 9] = [
        "eng",
        "policy",
        "rust_lint",
        "rust_test",
        "acceptance",
        "portal",
        "landing",
        "infra",
        "scripts",
    ];
    for job in JOBS {
        let lines = ci_job(job);
        assert!(!lines.is_empty(), "algorik-ci.yml has no `{job}` job");
        assert!(
            lines.contains(&format!("- run: ./eng verify job {job}")),
            "algorik-ci.yml's `{job}` job does not run its own checks: {lines:?}"
        );
        assert!(
            lines.contains(&format!("if: needs.select.outputs.{job} == 'true'")),
            "algorik-ci.yml's `{job}` job runs under a condition of its own: {lines:?}"
        );
        assert!(
            !lines
                .iter()
                .any(|line| line.contains("continue-on-error") || line.contains("|| true")),
            "algorik-ci.yml's `{job}` job is advisory: {lines:?}"
        );
        // Premise for every other reader of the engine: the job runs something.
        assert!(!qip_acceptance::eng_job_commands(job).is_empty());
    }
    let verify = ci_job("verify");
    assert!(
        verify.contains(&"- run: ./eng verify gate --head \"$GITHUB_SHA\"".to_string()),
        "algorik-verify no longer judges the other jobs' results: {verify:?}"
    );
    // nextest runs no doctest, so the job that runs the libraries' tests has
    // to run those too, or every doctest goes unrun with the suite green.
    let tests = qip_acceptance::eng_job_commands("rust_test");
    assert!(
        tests
            .iter()
            .any(|command| command.starts_with("backend: cargo test ")
                && command.split(' ').any(|word| word == "--doc")),
        "no step runs the doctests: {tests:?}"
    );
}

/// The lines of one algorik-ci.yml job, trimmed.
fn ci_job(name: &str) -> Vec<String> {
    let workflow = read(".github/workflows/algorik-ci.yml");
    let key = format!("  {name}:");
    workflow
        .lines()
        .skip_while(|line| line.trim_end() != key)
        .skip(1)
        .take_while(|line| line.is_empty() || line.starts_with("    "))
        .map(|line| line.trim().to_string())
        .collect()
}

/// The failure this prevents: a crate tested by no job, or by two. One job
/// takes the workspace less this suite's crate and the other takes this
/// suite's crate. A crate added to the exclusions runs nowhere, and the
/// suite stays green with its tests never run.
///
/// Mutation: add `"--exclude", "qip-api"` to the `rust_test` command in
/// `scripts/eng/engctl/verify.py`.
#[test]
fn every_workspace_crate_is_tested_by_exactly_one_partition_of_the_test_job() {
    let rest = qip_acceptance::eng_job_commands("rust_test");
    let suite = qip_acceptance::eng_job_commands("acceptance");
    let nextest = |commands: &[String]| -> Vec<Vec<String>> {
        commands
            .iter()
            .filter_map(|command| command.strip_prefix("backend: cargo nextest run "))
            .map(|arguments| arguments.split(' ').map(str::to_string).collect())
            .collect()
    };
    let after = |words: &[String], flag: &str| -> Vec<String> {
        words
            .windows(2)
            .filter(|pair| pair[0] == flag)
            .map(|pair| pair[1].clone())
            .collect()
    };
    let (rest, suite) = (nextest(&rest), nextest(&suite));
    assert_eq!((rest.len(), suite.len()), (1, 1), "{rest:?} {suite:?}");
    assert!(
        rest[0].contains(&"--workspace".to_string()),
        "the rust_test job does not take the workspace: {rest:?}"
    );
    let excluded = after(&rest[0], "--exclude");
    let named = after(&suite[0], "-p");
    assert_eq!(named, ["qip-acceptance"], "{suite:?}");
    assert_eq!(
        excluded, named,
        "a crate one job excludes and the other does not name is never tested"
    );
    for words in [&rest[0], &suite[0]] {
        assert!(
            words.contains(&"--all-features".to_string())
                && words.contains(&"--no-fail-fast".to_string()),
            "a test job stops at the first failure or skips a feature: {words:?}"
        );
        assert!(
            !words.iter().any(|word| word == "-E" || word == "--skip"),
            "a test job filters tests out: {words:?}"
        );
    }
}

/// The failure this prevents: a timing suite renamed out from under the
/// nextest override that gives it the runner to itself. `.config/nextest.toml`
/// names, by binary, every suite that asserts on wall-clock time, and sets
/// `threads-required = "num-cpus"` on them, because ci run 956 failed
/// `m5_performance::feature_extraction_scales_linearly` on a 1.2 ms
/// measurement taken beside three tests over 120 s. A filter naming a binary
/// that no longer exists matches nothing and nextest says nothing; the suite
/// then runs beside everything else again, and fails the next time the
/// runner is busy — and reads as a flake rather than as this.
///
/// Mutation: rename `binary(fabric_bench)` to `binary(fabric_bench_x)` in the
/// filter; the walk finds no such test file. (Renaming `m5_performance`
/// fails the premise instead, which is also a failure, and a less specific
/// one.)
#[test]
fn every_timing_suite_the_nextest_override_names_is_a_test_binary_in_the_tree() {
    let config = read("backend/.config/nextest.toml");
    let filter = config
        .lines()
        .find_map(|line| line.trim().strip_prefix("filter = "))
        .expect("backend/.config/nextest.toml has an override filter");
    let names: Vec<&str> = filter
        .split("binary(")
        .skip(1)
        .map(|rest| rest.split(')').next().unwrap_or_default())
        .collect();
    // Premise: the filter names the suite the override was written for, so
    // the walk below is checking something.
    assert!(
        names.contains(&"m5_performance") && names.len() >= 4,
        "the override's filter no longer names the timing suites: {filter}"
    );
    assert!(
        config
            .lines()
            .any(|line| line.trim() == "threads-required = \"num-cpus\""),
        "the override no longer gives the timing suites the runner to themselves"
    );
    let groups = std::fs::read_dir(repo_root().join("backend/crates")).unwrap();
    let mut test_files = Vec::new();
    for group in groups.filter_map(Result::ok) {
        for krate in std::fs::read_dir(group.path())
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
        {
            if let Ok(tests) = std::fs::read_dir(krate.path().join("tests")) {
                for test in tests.filter_map(Result::ok) {
                    if let Some(stem) = test.path().file_stem() {
                        test_files.push(stem.to_string_lossy().into_owned());
                    }
                }
            }
        }
    }
    for name in names {
        assert!(
            test_files.iter().any(|stem| stem == name),
            "`binary({name})` in backend/.config/nextest.toml matches no tests/{name}.rs under \
             backend/crates/; a renamed suite runs beside everything else again"
        );
    }
}

/// Every `*.test.mjs` below `dir`, as repository-relative paths.
fn script_test_files(dir: &Path, found: &mut Vec<String>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            script_test_files(&path, found);
        } else if path.to_string_lossy().ends_with(".test.mjs") {
            let relative = path.strip_prefix(repo_root()).unwrap();
            found.push(relative.to_string_lossy().replace('\\', "/"));
        }
    }
}

/// The failure this prevents: a test file beside a script that no job runs.
/// The gateway's tests were "run it yourself" for as long as they existed,
/// and two requirement rows recorded exactly that as their gap; a new test
/// file added beside them would have joined them silently.
///
/// Mutation: narrow the `ls-files` patterns of the `scripts` job in
/// `scripts/eng/engctl/verify.py` to the top directory.
#[test]
fn every_test_file_under_scripts_is_run_by_the_pipelines_scripts_job() {
    let mut files = Vec::new();
    script_test_files(&repo_root().join("scripts"), &mut files);
    files.sort();
    // Premise: the walk found the tests this was written for, so "every file
    // is named" is not true of an empty list.
    assert!(
        files.contains(&"scripts/model-gateway.test.mjs".to_string()) && files.len() >= 3,
        "the walk of scripts/ found {files:?}"
    );

    // Whole arguments, both ways: a file on disk the job does not name is an
    // unrun test, and a name with no file is a job that fails for a reason
    // nobody will guess. The job may also run `*.spec.mjs` files.
    let commands = qip_acceptance::eng_job_commands("scripts");
    let runs: Vec<&str> = commands
        .iter()
        .filter_map(|command| command.strip_prefix("node --test "))
        .flat_map(str::split_whitespace)
        .collect();
    assert!(
        !runs.is_empty(),
        "the scripts job runs no node test: {commands:?}"
    );
    for file in &files {
        assert!(
            runs.contains(&file.as_str()),
            "{file} is not run by the scripts job"
        );
    }
    for run in &runs {
        assert!(
            repo_root().join(run).is_file(),
            "the scripts job names {run}, which does not exist"
        );
    }
}
