//! The private build pool refuses a pool that cannot build (R12-CICD-10045,
//! R12-CICD-8008, R12-CICD-10160; decision 33.40).
//!
//! A worker with no public address has no route to Docker Hub or crates.io;
//! Cloud NAT does not translate a peered producer network. So `no_external_ip
//! = true` is only meaningful once a pull-through remote serves each from
//! inside the project, and the module refuses it otherwise. The refusal is
//! proven by `terraform test` (modules/build-pool/tests/pool.tftest.hcl,
//! run by ci.yml's infrastructure job); these tests hold what that harness
//! cannot see from inside the module: that the refusal and its runs exist,
//! and that no caller in the tree sets the flag around it.

use qip_acceptance::{files_with_extension, read, repository_root};

const VARIABLES: &str = "infrastructure/terraform/modules/build-pool/variables.tf";
const HARNESS: &str = "infrastructure/terraform/modules/build-pool/tests/pool.tftest.hcl";

/// The text of `variable "name" { ... }` up to its closing brace at column 0.
fn variable_block(text: &str, name: &str) -> String {
    let opening = format!("variable \"{name}\" {{");
    let start = text
        .find(&opening)
        .unwrap_or_else(|| panic!("no variable {name}"));
    let rest = &text[start..];
    let end = rest
        .find("\n}\n")
        .unwrap_or_else(|| panic!("variable {name} has no closing brace"));
    rest[..end].to_string()
}

/// `no_external_ip = true` is refused unless the remotes are named, the
/// remotes must be this project's and this region's, and one repository
/// cannot stand for both; and each of those has a harness run that expects
/// the failure. A refusal nobody plans a failing value against is a refusal
/// nobody has seen fire.
///
/// Mutation: delete the `no_external_ip` validation, the same-repository
/// validation or the project-and-region validation; or delete the run that
/// expects each failure.
#[test]
fn the_module_refuses_no_external_ip_without_both_remotes_and_each_refusal_has_a_failing_run() {
    let module = read(VARIABLES);
    let flag = variable_block(&module, "no_external_ip");
    assert!(
        flag.contains("default     = false"),
        "premise: the pool defaults to workers with addresses"
    );
    assert!(
        flag.contains("condition     = !var.no_external_ip || var.pull_through_remotes != null"),
        "no_external_ip is no longer refused when the remotes are not named"
    );
    let remotes = variable_block(&module, "pull_through_remotes");
    assert!(
        remotes.contains("default = null"),
        "the remotes default to none, not to a name nobody created"
    );
    for (needle, why) in [
        (
            "var.pull_through_remotes.docker_hub != var.pull_through_remotes.crates_io",
            "one repository named for both upstreams",
        ),
        (
            "startswith(id, \"projects/${var.project_id}/locations/${var.region}/repositories/\")",
            "a remote outside this project or region",
        ),
        ("regex(\"^projects/", "a remote that is not a repository id"),
    ] {
        assert!(remotes.contains(needle), "{why} is no longer refused");
    }

    let harness = read(HARNESS);
    let runs = |expect: &str| {
        harness
            .split("\nrun \"")
            .skip(1)
            .filter(|run| run.contains(&format!("expect_failures = [{expect}]")))
            .count()
    };
    assert!(
        harness.contains("run \"no_external_ip_without_the_remotes_is_refused\"")
            && runs("var.no_external_ip") >= 1,
        "no run plans no_external_ip = true with no remotes and expects the failure"
    );
    assert!(
        runs("var.pull_through_remotes") >= 2,
        "the harness lacks a failing run for each of the same-repository and foreign-project refusals"
    );
    assert!(
        harness.contains("no_external_ip_with_both_remotes_is_admitted_and_reaches_the_pool"),
        "no run shows the admitted half; a gate that refuses everything also passes the refusals"
    );
}

/// No Terraform file in the tree sets `no_external_ip` to true except through
/// a call that also passes `pull_through_remotes`, and no tfvars sets it at
/// all: the value is chosen by the root from the one switch, not by an
/// environment.
///
/// Mutation: add `no_external_ip = true` to the root's `module "build_pool"`
/// block without the remotes, or to a tfvars file.
#[test]
fn no_caller_sets_no_external_ip_true_without_naming_the_remotes() {
    let mut files = files_with_extension("infrastructure", "tf");
    files.extend(files_with_extension("infrastructure", "tfvars"));
    let mut seen_module_call = false;
    for file in files {
        let relative = file
            .strip_prefix(repository_root())
            .expect("under the root")
            .to_string_lossy()
            .into_owned();
        if relative.contains("/modules/build-pool/") || relative.contains("/.terraform/") {
            continue;
        }
        let text = read(&relative);
        if relative.ends_with(".tfvars") {
            assert!(
                !text.contains("no_external_ip"),
                "{relative} sets no_external_ip; the root derives it from one switch"
            );
            continue;
        }
        let Some(at) = text.find("source = \"./modules/build-pool\"") else {
            assert!(
                !text.lines().any(|line| {
                    let line = line.trim();
                    !line.starts_with('#')
                        && line.starts_with("no_external_ip")
                        && line.contains("true")
                }),
                "{relative} sets no_external_ip = true outside a call that names the remotes"
            );
            continue;
        };
        seen_module_call = true;
        let call = &text[at..];
        let call = &call[..call.find("\n}\n").expect("the call ends")];
        let sets_flag = call.lines().any(|line| {
            let line = line.trim();
            !line.starts_with('#') && line.starts_with("no_external_ip")
        });
        if sets_flag {
            // The argument's own name, as a delimited token: a longer name
            // that merely begins with it names something else.
            let names_remotes = call.lines().any(|line| {
                let line = line.trim();
                line.strip_prefix("pull_through_remotes")
                    .is_some_and(|rest| rest.trim_start().starts_with('='))
            });
            assert!(
                names_remotes,
                "{relative} passes no_external_ip to the pool without naming the remotes"
            );
        }
    }
    assert!(
        seen_module_call,
        "premise: the walk found the root's call to modules/build-pool"
    );
}
