//! R12-CICD-9101: CI runs fuzz tests as a gate.
//!
//! Owner decision 14 of 2026-10-31 declined `libfuzzer-sys` and a nightly
//! toolchain, so the gate is four seeded random-input tests, one per decoder
//! that reads bytes from outside the process, run by ci.yml's `test` job on
//! every pull request. Each of them fails on a panic, which is what makes the
//! job "fail on a crash".
//!
//! The failure this suite prevents is the gate disappearing while CI stays
//! green. Nothing else in the tree names the four tests, so an `ignore` attribute on
//! one, a rename, a deleted file, a `#[cfg]` that compiles it out, or a CI
//! partition that stops running its crate would each remove a fuzz target
//! from the gate and leave every check passing. Here each is a failure that
//! names the test it lost.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::collections::BTreeSet;

/// The four fuzz tests the gate consists of: the crate that holds each, the
/// test file under that crate, and the test function's name.
const FUZZ_TESTS: [(&str, &str, &str); 4] = [
    (
        "qip-peer",
        "backend/crates/libs/qip-peer/tests/fuzz_decode.rs",
        "a_peer_frame_of_random_or_mutated_bytes_is_refused_or_decoded_and_never_panics",
    ),
    (
        "qip-contracts",
        "backend/crates/libs/qip-contracts/tests/fuzz_decode.rs",
        "a_knowledge_pack_of_random_or_mutated_bytes_is_refused_or_decoded_and_never_panics",
    ),
    (
        "qip-kernel",
        "backend/crates/runtime/qip-kernel/tests/fuzz_breadth_plan.rs",
        "a_breadth_plan_of_random_or_mutated_json_is_refused_or_parsed_and_never_panics",
    ),
    (
        "qip-storage",
        "backend/crates/libs/qip-storage/tests/fuzz_lake_codec.rs",
        "a_lake_record_of_random_or_mutated_bytes_is_refused_or_decoded_and_never_panics",
    ),
];

/// The opening of an `ignore` attribute, assembled from two halves so this
/// file does not itself hold the token
/// `pipeline_waivers.rs::no_test_in_the_backend_is_ignored` refuses in every
/// backend source.
const IGNORE: &str = concat!("#", "[ignore");

fn read(relative: &str) -> String {
    let path = qip_acceptance::repository_root().join(relative);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// Why `name` is not a live test in `source`, or `None` when it is.
///
/// Live means: exactly one line that is the whole signature `fn name() {`,
/// the attributes directly above it include a bare `#[test]` line, none of
/// them is an `ignore` attribute or a `#[cfg…]` (either takes the test out of the
/// run), and the file carries no inner `#![cfg…]` that compiles all of it
/// out. Whole lines are compared, not substrings: the function's name is a
/// substring of its own doc comment, and `#[test]` is a substring of
/// `#[test_case]`.
fn not_live(source: &str, name: &str) -> Option<String> {
    let lines: Vec<&str> = source.lines().collect();
    if let Some(gate) = lines
        .iter()
        .find(|line| line.trim_start().starts_with("#![cfg"))
    {
        return Some(format!("the file is compiled out by `{}`", gate.trim()));
    }
    let signature = format!("fn {name}() {{");
    let at: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, line)| line.trim() == signature)
        .map(|(index, _)| index)
        .collect();
    let [at] = at.as_slice() else {
        return Some(format!(
            "`{signature}` appears {} times; it must appear once",
            at.len()
        ));
    };
    let attributes: Vec<&str> = lines[..*at]
        .iter()
        .rev()
        .map(|line| line.trim())
        .take_while(|line| line.starts_with("#[") || line.starts_with("///"))
        .filter(|line| line.starts_with("#["))
        .collect();
    if let Some(off) = attributes
        .iter()
        .find(|a| a.starts_with(IGNORE) || a.starts_with("#[cfg"))
    {
        return Some(format!(
            "`{name}` carries `{off}`, which takes it out of the run"
        ));
    }
    if !attributes.contains(&"#[test]") {
        return Some(format!(
            "`{name}` has no `#[test]` attribute directly above it: {attributes:?}"
        ));
    }
    None
}

/// The crates ci.yml's `test` job runs, read from its matrix: every `-p`
/// crate of a named partition, plus — for the one `--workspace` partition —
/// each of `candidates` it does not `--exclude`. `None` when the job no
/// longer feeds its one nextest line from the matrix, because then the
/// matrix says nothing about what runs.
fn crates_ci_tests(workflow: &str, candidates: &[&str]) -> Option<BTreeSet<String>> {
    let job: Vec<&str> = workflow
        .lines()
        .skip_while(|line| line.trim_end() != "  test:")
        .skip(1)
        .take_while(|line| {
            !(line.starts_with("  ") && !line.starts_with("   ") && !line.trim().starts_with('#'))
        })
        .map(str::trim)
        .collect();
    let runs_the_matrix = job.iter().any(|line| {
        *line == "run: cargo nextest run ${{ matrix.packages }} --all-features --no-fail-fast"
    });
    if !runs_the_matrix {
        return None;
    }
    let mut tested = BTreeSet::new();
    for packages in job
        .iter()
        .filter_map(|line| line.strip_prefix("packages: "))
        .map(|value| value.trim_matches('"'))
    {
        let words: Vec<&str> = packages.split_whitespace().collect();
        if words.first() == Some(&"--workspace") {
            let excluded: BTreeSet<&str> = words
                .windows(2)
                .filter(|pair| pair[0] == "--exclude")
                .map(|pair| pair[1])
                .collect();
            tested.extend(
                candidates
                    .iter()
                    .filter(|krate| !excluded.contains(*krate))
                    .map(|krate| (*krate).to_string()),
            );
        } else {
            tested.extend(
                words
                    .windows(2)
                    .filter(|pair| pair[0] == "-p")
                    .map(|pair| pair[1].to_string()),
            );
        }
    }
    Some(tested)
}

/// Every fuzz test of the gate exists, under the name CI's log shows, as a
/// live `#[test]` in the crate the table says holds it. Mutations, each
/// fired: put an `ignore` attribute above the peer-frame test; delete the lake-codec
/// test's function (rename it) — each fails here naming the test.
#[test]
fn each_of_the_four_fuzz_tests_exists_and_is_a_live_test_in_its_crate() {
    for (krate, file, name) in FUZZ_TESTS {
        let source = read(file);
        // Premise: this is the crate's own test file, so a live test here is
        // a test of `krate` and runs when `krate`'s tests run.
        let manifest = read(
            &file
                .rsplit_once("/tests/")
                .map(|(root, _)| format!("{root}/Cargo.toml"))
                .unwrap(),
        );
        assert!(
            manifest
                .lines()
                .any(|l| l.trim() == format!("name = \"{krate}\"")),
            "{file} is not under the crate {krate}"
        );
        assert!(
            !manifest.lines().any(|l| l.trim() == "autotests = false"),
            "{krate} sets autotests = false, so {file} is not built as a test"
        );
        if let Some(why) = not_live(&source, name) {
            panic!("the fuzz gate lost a test: {file}: {why}");
        }
    }
}

/// ci.yml's `test` job still runs each crate holding a fuzz test, and the
/// nextest profile filters none out. Premise first: the job is found and
/// feeds its run line from the matrix, so the crate set describes what runs.
#[test]
fn the_ci_test_job_runs_every_crate_that_holds_a_fuzz_test() {
    let workflow = read(".github/workflows/ci.yml");
    assert!(
        workflow.lines().any(|l| l.trim() == "pull_request:"),
        "premise: ci.yml runs on pull requests"
    );
    let candidates: Vec<&str> = FUZZ_TESTS.iter().map(|(k, _, _)| *k).collect();
    let tested = crates_ci_tests(&workflow, &candidates)
        .expect("ci.yml's test job no longer runs nextest over `matrix.packages`");
    for krate in &candidates {
        assert!(
            tested.contains(*krate),
            "ci.yml's test job no longer runs {krate}, which holds a fuzz test: {tested:?}"
        );
    }
    // A default filter in the nextest profile would leave the crate in the
    // run and the test out of it.
    let profile = read("backend/.config/nextest.toml");
    assert!(
        !profile
            .lines()
            .any(|l| l.trim_start().starts_with("default-filter")),
        "backend/.config/nextest.toml sets a default-filter; the fuzz tests may not run"
    );
}

/// The two readers above, shown to refuse what they exist to refuse, on
/// inputs built from the real files rather than on a fixture that could drift
/// from them. ci.yml is a protected path, so its mutations are made to a copy
/// in memory, never to the file.
#[test]
fn the_gate_readers_refuse_an_ignored_renamed_or_compiled_out_test_and_an_excluded_crate() {
    let (_, file, name) = FUZZ_TESTS[0];
    let source = read(file);
    assert_eq!(
        not_live(&source, name),
        None,
        "premise: the real file is live"
    );
    let signature = format!("fn {name}() {{");
    let ignored = source.replacen(&signature, &format!("{IGNORE}]\n{signature}"), 1);
    assert!(
        not_live(&ignored, name).is_some(),
        "an ignore attribute was admitted"
    );
    let renamed = source.replacen(&signature, "fn renamed() {", 1);
    assert!(
        not_live(&renamed, name).is_some(),
        "a renamed test was admitted"
    );
    // A signature commented out above a renamed function still holds the
    // name, so only a whole-line match refuses it.
    let commented = source.replacen(&signature, &format!("// {signature}\nfn renamed() {{"), 1);
    assert!(
        not_live(&commented, name).is_some(),
        "a commented-out signature was admitted"
    );
    // `#[test]` swapped for another attribute: attributes remain, the test
    // does not.
    let untested = source.replacen(
        &format!("#[test]\n{signature}"),
        &format!("#[allow(dead_code)]\n{signature}"),
        1,
    );
    assert_ne!(
        untested, source,
        "premise: `#[test]` sits directly above the signature"
    );
    assert!(
        not_live(&untested, name).is_some(),
        "a function with no #[test] was admitted"
    );
    let gated = format!("#![cfg(any())]\n{source}");
    assert!(
        not_live(&gated, name).is_some(),
        "a compiled-out file was admitted"
    );

    let workflow = read(".github/workflows/ci.yml");
    let candidates = ["qip-peer"];
    let tested = crates_ci_tests(&workflow, &candidates).unwrap();
    assert!(tested.contains("qip-peer"), "premise: qip-peer runs today");
    let excluded = workflow.replacen(
        "packages: \"--workspace ",
        "packages: \"--workspace --exclude qip-peer ",
        1,
    );
    assert_ne!(excluded, workflow, "premise: the core partition was found");
    assert!(
        !crates_ci_tests(&excluded, &candidates)
            .unwrap()
            .contains("qip-peer"),
        "a partition excluding qip-peer was read as running it"
    );
    let unfed = workflow.replacen("${{ matrix.packages }}", "-p qip-api", 1);
    assert_eq!(crates_ci_tests(&unfed, &candidates), None);
}
