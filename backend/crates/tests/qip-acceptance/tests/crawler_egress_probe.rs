//! R12-SEC-10013, the crawler half: `scripts/probe-crawler-egress.sh` is a
//! runnable probe of every crawling Cloud Run revision's outbound path.
//!
//! The root's connectivity tests take their source from a module output, and
//! a Cloud Run revision is not one (`infrastructure/terraform/main.tf`, above
//! `local.connectivity_tests`). So the probe reads each crawling service from
//! its committed RunService manifest, asks the live service only for its
//! latest ready revision, and creates two Network Intelligence Center tests
//! from that revision: Google APIs on 443, expected `REACHABLE`, and the
//! address no zone may reach on 443, expected `UNREACHABLE`. Any other answer
//! fails it.
//!
//! These tests run the script itself against a fake `gcloud` that records
//! every call and answers what each case needs. Nothing reaches a project.
//! What they hold:
//!
//! - the probe tests from exactly the revisions of the manifests carrying the
//!   `qip-egress` sidecar, by Cloud Run revision URI and never by address,
//!   with the destinations the root output hands it;
//! - a reachable internet, an unreachable Google API, or an answer that is
//!   neither fails the probe, with the failing test named;
//! - a service with no ready revision refuses before any test is created;
//! - prod, and a destinations file missing an address, refuse before
//!   `gcloud` is called at all.

#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const SCRIPT: &str = "scripts/probe-crawler-egress.sh";
const DESTINATIONS: &str =
    r#"{"forbidden_destination":"1.1.1.1","google_apis_address":"199.36.153.4","port":443}"#;
const SIDECAR: &str = "    - name: qip-egress";

/// A `gcloud` that logs its arguments and answers from the environment:
/// `FAKE_RESULT_GOOGLE` and `FAKE_RESULT_INTERNET` for a test's result by
/// its name, and a revision `<service>-00042-abc` for every service except
/// the one named in `FAKE_NO_REVISION`.
const FAKE_GCLOUD: &str = r#"#!/usr/bin/env bash
echo "$*" >> "$FAKE_LOG"
if [[ "$1 $2 $3" == "run services describe" ]]; then
  [[ "$4" == "${FAKE_NO_REVISION:-}" ]] || echo "$4-00042-abc"
elif [[ "$1 $2 $3" == "network-management connectivity-tests describe" ]]; then
  case "$4" in
    *-to-google-apis-*) echo "${FAKE_RESULT_GOOGLE:-}" ;;
    *-to-internet-*) echo "${FAKE_RESULT_INTERNET:-}" ;;
  esac
fi
"#;

fn root() -> PathBuf {
    qip_acceptance::repository_root()
}

struct Probe {
    output: Output,
    calls: Vec<String>,
}

impl Probe {
    fn stdout(&self) -> String {
        String::from_utf8_lossy(&self.output.stdout).into_owned()
    }

    fn stderr(&self) -> String {
        String::from_utf8_lossy(&self.output.stderr).into_owned()
    }

    fn creates(&self) -> Vec<&String> {
        self.calls
            .iter()
            .filter(|call| call.starts_with("network-management connectivity-tests create "))
            .collect()
    }
}

/// Runs the probe for `environment` with `destinations` written to a file,
/// a fake `gcloud` first on `PATH`, and `answers` as its environment.
fn probe(label: &str, environment: &str, destinations: &str, answers: &[(&str, &str)]) -> Probe {
    let dir = std::env::temp_dir().join(format!(
        "qip-crawler-egress-probe-{label}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let gcloud = dir.join("gcloud");
    std::fs::write(&gcloud, FAKE_GCLOUD).unwrap();
    assert!(
        Command::new("chmod")
            .arg("+x")
            .arg(&gcloud)
            .status()
            .unwrap()
            .success(),
        "premise: the fake gcloud is executable"
    );
    let file = dir.join("crawler-egress-probe.json");
    std::fs::write(&file, destinations).unwrap();
    let log = dir.join("calls.log");
    std::fs::write(&log, "").unwrap();
    let path = format!(
        "{}:{}",
        dir.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let mut command = Command::new("bash");
    command
        .arg(root().join(SCRIPT))
        .arg(environment)
        .arg(&file)
        .env("PATH", path)
        .env("FAKE_LOG", &log)
        .env("PROBE_RUN_ID", "t");
    for (key, value) in answers {
        command.env(key, value);
    }
    let output = command.output().unwrap();
    let calls = std::fs::read_to_string(&log)
        .unwrap()
        .lines()
        .map(str::to_string)
        .collect();
    Probe { output, calls }
}

/// The crawling services of `environment`, read from the manifests
/// independently of the script: (service, revision URI it must test from).
fn crawlers(environment: &str) -> BTreeSet<(String, String)> {
    let dir = root().join("infrastructure/gitops/envs").join(environment);
    let mut found = BTreeSet::new();
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("yaml") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        if !text.lines().any(|line| line == "kind: RunService")
            || !text.lines().any(|line| line == SIDECAR)
        {
            continue;
        }
        let value = |prefix: &str| -> String {
            text.lines()
                .find_map(|line| line.strip_prefix(prefix))
                .unwrap_or_else(|| panic!("{} names no {prefix:?}", path.display()))
                .to_string()
        };
        let service = value("  name: ");
        let project = value("    cnrm.cloud.google.com/project-id: ");
        let region = value("  location: ");
        let uri = format!("projects/{project}/locations/{region}/revisions/{service}-00042-abc");
        found.insert((service, uri));
    }
    found
}

fn manifest_count(environment: &Path) -> usize {
    std::fs::read_dir(environment)
        .unwrap()
        .filter(|entry| {
            std::fs::read_to_string(entry.as_ref().unwrap().path())
                .map(|text| text.lines().any(|line| line == "kind: RunService"))
                .unwrap_or(false)
        })
        .count()
}

const PASSING: &[(&str, &str)] = &[
    ("FAKE_RESULT_GOOGLE", "REACHABLE"),
    ("FAKE_RESULT_INTERNET", "UNREACHABLE"),
];

/// The probe's whole job, on dev: two tests per crawling revision, from the
/// revision and to the root output's destinations, and a pass when Google
/// APIs answer and the internet does not. Fails if the script probes a
/// service without the sidecar or skips one with it, names its source by
/// anything but the revision URI, or tests a destination of its own.
#[test]
fn the_probe_tests_every_crawling_revision_against_both_destinations_and_passes_when_only_google_answers()
 {
    let expected = crawlers("dev");
    let services: BTreeSet<&str> = expected.iter().map(|(s, _)| s.as_str()).collect();
    assert!(
        services.contains("qip-dev-deepbrain") && services.contains("qip-dev-api"),
        "premise: the deep brain and the API carry the qip-egress sidecar in dev: {services:?}"
    );
    assert!(
        manifest_count(&root().join("infrastructure/gitops/envs/dev")) > expected.len(),
        "premise: some dev RunService carries no sidecar, so the filter is exercised"
    );

    let run = probe("pass", "dev", DESTINATIONS, PASSING);
    assert!(
        run.output.status.success(),
        "the probe failed with every answer as expected:\n{}{}",
        run.stdout(),
        run.stderr()
    );
    let mut wanted = BTreeSet::new();
    for (service, uri) in &expected {
        for (kind, address, expect) in [
            ("google-apis", "199.36.153.4", "reachable"),
            ("internet", "1.1.1.1", "unreachable"),
        ] {
            wanted.insert(format!(
                "network-management connectivity-tests create {service}-to-{kind}-t \
                 --project algorik-qip-dev --source-cloud-run-revision {uri} \
                 --destination-ip-address {address} --destination-port 443 --protocol TCP \
                 --labels expect={expect},requirement=r12-sec-10013"
            ));
        }
    }
    let created: BTreeSet<String> = run.creates().into_iter().cloned().collect();
    assert_eq!(
        created, wanted,
        "the probe did not create exactly two tests per crawling revision"
    );
    assert!(
        run.stdout()
            .contains("probe passed: every crawler reaches Google APIs"),
        "{}",
        run.stdout()
    );
}

/// The finding the probe exists for: a crawler with a direct route out.
/// Fails if a mismatched result is printed and the exit status ignores it.
#[test]
fn a_crawler_that_reaches_the_internet_fails_the_probe_and_names_the_test() {
    let run = probe(
        "breach",
        "dev",
        DESTINATIONS,
        &[
            ("FAKE_RESULT_GOOGLE", "REACHABLE"),
            ("FAKE_RESULT_INTERNET", "REACHABLE"),
        ],
    );
    assert_eq!(run.output.status.code(), Some(1), "{}", run.stdout());
    assert!(
        run.stdout().lines().any(|line| line
            .starts_with("FAILED qip-dev-deepbrain-to-internet-t ")
            && line.ends_with("expected=UNREACHABLE result=REACHABLE")),
        "{}",
        run.stdout()
    );
    assert!(run.stderr().contains("probe failed"), "{}", run.stderr());
}

/// The other half: a crawler cut off from Google APIs cannot write what it
/// fetched, and a probe that passes it has stopped testing the allow.
#[test]
fn a_crawler_that_cannot_reach_google_apis_fails_the_probe() {
    let run = probe(
        "cut-off",
        "dev",
        DESTINATIONS,
        &[
            ("FAKE_RESULT_GOOGLE", "UNREACHABLE"),
            ("FAKE_RESULT_INTERNET", "UNREACHABLE"),
        ],
    );
    assert_eq!(run.output.status.code(), Some(1), "{}", run.stdout());
    assert!(
        run.stdout().lines().any(
            |line| line.starts_with("FAILED qip-dev-api-to-google-apis-t ")
                && line.ends_with("expected=REACHABLE result=UNREACHABLE")
        ),
        "{}",
        run.stdout()
    );
}

/// An analysis that cannot decide has not shown the direct route is closed.
#[test]
fn an_ambiguous_answer_fails_the_probe_rather_than_passing_it() {
    let run = probe(
        "ambiguous",
        "dev",
        DESTINATIONS,
        &[
            ("FAKE_RESULT_GOOGLE", "REACHABLE"),
            ("FAKE_RESULT_INTERNET", "AMBIGUOUS"),
        ],
    );
    assert_eq!(run.output.status.code(), Some(1), "{}", run.stdout());
    assert!(
        run.stdout()
            .contains("expected=UNREACHABLE result=AMBIGUOUS"),
        "{}",
        run.stdout()
    );
}

/// Every source is resolved before anything is created, so a service that
/// is not serving refuses the whole probe instead of leaving half of it run
/// and the other half silently skipped.
#[test]
fn a_crawler_with_no_ready_revision_refuses_before_any_test_is_created() {
    let mut answers = PASSING.to_vec();
    answers.push(("FAKE_NO_REVISION", "qip-dev-deepbrain"));
    let run = probe("no-revision", "dev", DESTINATIONS, &answers);
    assert_eq!(run.output.status.code(), Some(1), "{}", run.stderr());
    assert!(
        run.stderr()
            .contains("qip-dev-deepbrain has no ready revision"),
        "{}",
        run.stderr()
    );
    assert!(
        run.calls
            .iter()
            .any(|call| call.starts_with("run services describe qip-dev-deepbrain ")),
        "premise: the revision was asked for: {:?}",
        run.calls
    );
    assert!(
        run.creates().is_empty(),
        "a test was created with a crawler missing: {:?}",
        run.calls
    );
}

/// Prod is changed by a person, never by this repository's scripts, and a
/// probe creates resources in the project it runs against.
#[test]
fn prod_is_refused_before_gcloud_is_called() {
    assert!(
        root().join("infrastructure/gitops/envs/prod").is_dir() && !crawlers("prod").is_empty(),
        "premise: prod has crawling manifests, so only the refusal stops the probe"
    );
    let run = probe("prod", "prod", DESTINATIONS, PASSING);
    assert_eq!(run.output.status.code(), Some(1), "{}", run.stdout());
    assert!(run.stderr().contains("refusing: prod"), "{}", run.stderr());
    assert!(
        run.calls.is_empty(),
        "gcloud was called for prod: {:?}",
        run.calls
    );
}

/// A destinations file without the forbidden address would leave the probe
/// with nothing to refuse, so it stops before anything is asked.
#[test]
fn a_destinations_file_without_the_forbidden_address_is_refused() {
    let run = probe(
        "no-forbidden",
        "dev",
        r#"{"google_apis_address":"199.36.153.4","port":443}"#,
        PASSING,
    );
    assert_eq!(run.output.status.code(), Some(1), "{}", run.stdout());
    assert!(
        run.stderr().contains("no forbidden_destination"),
        "{}",
        run.stderr()
    );
    assert!(run.calls.is_empty(), "{:?}", run.calls);
}

/// Decision 33.352: the probe's release text is a section of the release
/// register, not only a lane file, and it names what a person needs to run
/// it. Those are the script, the root output it reads, the API it needs on,
/// and the ceiling its tests are billed under. Fails if the section is
/// dropped or loses any of them, and if the section names a script or an
/// output the tree no longer has, which would leave a release step nobody
/// can follow.
///
/// Mutations, each restored byte-for-byte:
/// - the section heading renamed: the section is not found;
/// - every mention of the script's path dropped from the section: the
///   script is not named;
/// - the output renamed in outputs.tf: the section names an output the root
///   no longer declares.
#[test]
fn the_release_register_carries_the_crawler_probe_section_with_its_precondition_and_ceiling() {
    let register = std::fs::read_to_string(
        root().join("docs/archive/blueprint/lanes/wave1210-release-step.md"),
    )
    .unwrap();
    let heading = "## R12-SEC-10013: ";
    let section: String = register
        .lines()
        .skip_while(|line| !line.starts_with(heading))
        .enumerate()
        .take_while(|(index, line)| *index == 0 || !line.starts_with("## "))
        .map(|(_, line)| format!("{line}\n"))
        .collect();
    assert!(
        !section.is_empty(),
        "the release register has no {heading:?} section"
    );
    for needle in [
        SCRIPT,
        "crawler_egress_probe",
        "networkmanagement.googleapis.com",
        "decision 33.352",
        "USD 5 a month",
    ] {
        assert!(
            section.contains(needle),
            "the R12-SEC-10013 section does not name {needle:?}:\n{section}"
        );
    }
    assert!(
        root().join(SCRIPT).is_file(),
        "the section names {SCRIPT}, which the tree no longer has"
    );
    let outputs =
        std::fs::read_to_string(root().join("infrastructure/terraform/outputs.tf")).unwrap();
    assert!(
        outputs
            .lines()
            .any(|line| line == "output \"crawler_egress_probe\" {"),
        "the section names the root output crawler_egress_probe, which outputs.tf no longer \
         declares"
    );
}

/// Decision 33.352's ceiling is a row of the register's cost table, beside
/// every other priced ceiling (reader r69). A ceiling written only in the
/// section is one the cost review does not see.
///
/// Mutation: delete the row; the table names no 33.352.
#[test]
fn the_cost_table_carries_the_crawler_probe_ceiling_under_decision_33_352() {
    let register = std::fs::read_to_string(
        root().join("docs/archive/blueprint/lanes/wave1210-release-step.md"),
    )
    .unwrap();
    let table: Vec<&str> = register
        .lines()
        .skip_while(|line| !line.starts_with("## Cost ceilings"))
        .skip(1)
        .take_while(|line| !line.starts_with("## "))
        .filter(|line| line.starts_with("| 33."))
        .collect();
    assert!(!table.is_empty(), "premise: the cost table has rows");
    let row = table
        .iter()
        .find(|line| line.starts_with("| 33.352 |"))
        .unwrap_or_else(|| panic!("the cost table has no 33.352 row"));
    assert!(
        row.contains("USD 5 per month") && row.contains("R12-SEC-10013"),
        "the 33.352 row does not name its ceiling and row: {row}"
    );
}

/// A copy of the repository's layout in a scratch directory, holding the
/// script and `manifests` under `infrastructure/gitops/envs/dev/`, so the
/// script can be run against manifests that are not committed.
fn scratch_tree(label: &str, manifests: &[(String, String)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "qip-crawler-probe-tree-{label}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let envs = dir.join("infrastructure/gitops/envs/dev");
    std::fs::create_dir_all(&envs).unwrap();
    std::fs::create_dir_all(dir.join("scripts")).unwrap();
    std::fs::copy(root().join(SCRIPT), dir.join(SCRIPT)).unwrap();
    for (name, text) in manifests {
        std::fs::write(envs.join(name), text).unwrap();
    }
    dir
}

/// The services the script asked `gcloud` about, run from `tree`.
fn discovered(tree: &Path, label: &str) -> BTreeSet<String> {
    let dir = std::env::temp_dir().join(format!(
        "qip-crawler-probe-gcloud-{label}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let gcloud = dir.join("gcloud");
    std::fs::write(&gcloud, FAKE_GCLOUD).unwrap();
    assert!(
        Command::new("chmod")
            .arg("+x")
            .arg(&gcloud)
            .status()
            .unwrap()
            .success()
    );
    let file = dir.join("destinations.json");
    std::fs::write(&file, DESTINATIONS).unwrap();
    let log = dir.join("calls.log");
    std::fs::write(&log, "").unwrap();
    let path = format!(
        "{}:{}",
        dir.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let _ = Command::new("bash")
        .arg(tree.join(SCRIPT))
        .arg("dev")
        .arg(&file)
        .env("PATH", path)
        .env("FAKE_LOG", &log)
        .env("PROBE_RUN_ID", "t")
        .env("FAKE_RESULT_GOOGLE", "REACHABLE")
        .env("FAKE_RESULT_INTERNET", "UNREACHABLE")
        .output()
        .unwrap();
    std::fs::read_to_string(&log)
        .unwrap()
        .lines()
        .filter_map(|line| line.strip_prefix("run services describe "))
        .filter_map(|rest| rest.split_whitespace().next())
        .map(str::to_string)
        .collect()
}

/// Whether `text` is a RunService one of whose containers is named
/// `qip-egress`, read without the script's pattern: any `name:` key, after
/// a list dash, a brace or a comma, whose value is exactly `qip-egress`,
/// quoted or not.
fn carries_sidecar(text: &str) -> bool {
    text.lines().any(|line| line == "kind: RunService")
        && text
            .split(['\n', '{', ','])
            .map(|part| part.trim().trim_start_matches("- ").trim())
            .filter_map(|part| part.strip_prefix("name:"))
            .map(|value| {
                value
                    .trim()
                    .trim_end_matches('}')
                    .trim()
                    .trim_matches(['"', '\''])
            })
            .any(|value| value == "qip-egress")
}

/// Reader r69: the script found crawlers with `^    - name: qip-egress$`,
/// so a manifest reformatted to a flow mapping, or with its keys reordered,
/// hid its crawler from the probe. Every committed RunService carrying the
/// sidecar, in every environment directory, must be discovered. Each
/// directory is run through the script from a scratch tree as dev, because
/// the script refuses prod by name.
///
/// Mutation: restore the fixed-indentation pattern in the script; the
/// alias-form test below fails. Committed manifests all use the block form
/// today, so this one passes either way, and says so.
#[test]
fn every_committed_runservice_with_the_sidecar_in_every_environment_is_discovered() {
    let envs = root().join("infrastructure/gitops/envs");
    let mut checked = 0;
    for entry in std::fs::read_dir(&envs).unwrap() {
        let env_dir = entry.unwrap().path();
        if !env_dir.is_dir() {
            continue;
        }
        let Some(env) = env_dir.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let manifests: Vec<(String, String)> = std::fs::read_dir(&env_dir)
            .unwrap()
            .filter_map(|entry| {
                let path = entry.ok()?.path();
                (path.extension()?.to_str()? == "yaml").then(|| {
                    (
                        path.file_name().unwrap().to_string_lossy().into_owned(),
                        std::fs::read_to_string(&path).unwrap(),
                    )
                })
            })
            .collect();
        let expected: BTreeSet<String> = manifests
            .iter()
            .filter(|(_, text)| carries_sidecar(text))
            .filter_map(|(_, text)| {
                text.lines()
                    .find_map(|line| line.strip_prefix("  name: "))
                    .map(str::to_string)
            })
            .collect();
        if expected.is_empty() {
            continue;
        }
        let tree = scratch_tree(&format!("env-{env}"), &manifests);
        assert_eq!(
            discovered(&tree, &format!("env-{env}")),
            expected,
            "the probe did not discover exactly the sidecar-carrying services of {env}"
        );
        let _ = std::fs::remove_dir_all(&tree);
        checked += 1;
    }
    assert!(
        checked >= 4,
        "premise: dev, test, stage and prod each carry crawlers; checked {checked}"
    );
}

/// The forms YAML allows for the same container, each discovered, and a
/// decoy whose name only starts with `qip-egress` not discovered. Fails on
/// a pattern that is tied to one indentation, or one that matches a
/// prefix.
///
/// Mutations, each restored byte-for-byte:
/// - the fixed-indentation pattern restored in the script: the flow and
///   reordered forms are missed;
/// - the pattern's trailing boundary dropped: the decoy is discovered.
#[test]
fn a_sidecar_in_flow_reordered_or_quoted_form_is_discovered_and_a_prefixed_decoy_is_not() {
    let manifest = |name: &str, containers: &str| {
        format!(
            "apiVersion: run.cnrm.cloud.google.com/v1beta1\nkind: RunService\nmetadata:\n  \
             name: {name}\n  annotations:\n    cnrm.cloud.google.com/project-id: fixture-dev\n\
             spec:\n  location: us-east4\n  template:\n    containers:\n{containers}"
        )
    };
    let manifests = vec![
        (
            "block.yaml".to_string(),
            manifest(
                "qip-dev-block",
                "    - name: app\n      image: a\n    - name: qip-egress\n      image: envoy\n",
            ),
        ),
        (
            "flow.yaml".to_string(),
            manifest(
                "qip-dev-flow",
                "    - {name: app, image: a}\n    - {name: qip-egress, image: envoy}\n",
            ),
        ),
        (
            "reordered.yaml".to_string(),
            manifest(
                "qip-dev-reordered",
                "    - name: app\n      image: a\n    - image: envoy\n      name: \"qip-egress\"\n",
            ),
        ),
        (
            "decoy.yaml".to_string(),
            manifest(
                "qip-dev-decoy",
                "    - name: app\n      image: a\n    - name: qip-egress-shadow\n      image: x\n",
            ),
        ),
    ];
    let expected: BTreeSet<String> = manifests
        .iter()
        .filter(|(_, text)| carries_sidecar(text))
        .filter_map(|(_, text)| {
            text.lines()
                .find_map(|line| line.strip_prefix("  name: "))
                .map(str::to_string)
        })
        .collect();
    assert_eq!(
        expected,
        BTreeSet::from(["qip-dev-block", "qip-dev-flow", "qip-dev-reordered"].map(str::to_string)),
        "premise: the independent reading finds the three forms and not the decoy"
    );
    let tree = scratch_tree("aliases", &manifests);
    let found = discovered(&tree, "aliases");
    let _ = std::fs::remove_dir_all(&tree);
    assert_eq!(
        found, expected,
        "the probe's pattern misses a form of the sidecar or matches the decoy"
    );
}

/// Reader r72: the probe's precondition must be a release act, not a hand
/// command. The R12-SEC-10013 section once told a person to run
/// `gcloud services enable networkmanagement.googleapis.com` because the
/// root enabled the API only where a broker or ledger was declared. The
/// root now enables it in every environment. So the section must not tell
/// anyone to enable it by hand, and must point at the Terraform that does.
///
/// Mutations, each restored byte-for-byte:
/// - the hand `gcloud services enable` line put back in the section;
/// - the root's `enable_connectivity_tests = true` reverted to the machine
///   condition.
#[test]
fn the_crawler_probe_section_needs_no_hand_api_enable_because_terraform_enables_it() {
    let register = std::fs::read_to_string(
        root().join("docs/archive/blueprint/lanes/wave1210-release-step.md"),
    )
    .unwrap();
    let section: String = register
        .lines()
        .skip_while(|line| !line.starts_with("## R12-SEC-10013: "))
        .enumerate()
        .take_while(|(index, line)| *index == 0 || !line.starts_with("## "))
        .map(|(_, line)| format!("{line}\n"))
        .collect();
    assert!(
        section.contains("networkmanagement.googleapis.com"),
        "premise: the section names the API it needs"
    );
    assert!(
        !section.contains("gcloud services enable"),
        "the R12-SEC-10013 section tells a person to enable an API by hand; that is not a \
         release act. Enable it in committed Terraform instead."
    );
    let main = std::fs::read_to_string(root().join("infrastructure/terraform/main.tf")).unwrap();
    assert!(
        main.lines()
            .any(|line| line.trim() == "enable_connectivity_tests = true"),
        "the root no longer enables the Network Management API in every environment, so the \
         crawler probe's API would need enabling by hand"
    );
}
