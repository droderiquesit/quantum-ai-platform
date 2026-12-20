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

/// `no_external_ip = true` is refused unless the Docker Hub remote is named
/// and the egress rules are on, the remote must be this project's and this
/// region's, and each of those has a harness run that expects the failure. A
/// refusal nobody plans a failing value against is a refusal nobody has seen
/// fire.
///
/// Mutation: weaken the `no_external_ip` validation, drop the project-and-
/// region validation, default the remote to a name, or delete a run that
/// expects a failure.
#[test]
fn the_module_refuses_no_external_ip_without_the_remote_and_the_egress_rules_and_each_refusal_has_a_failing_run()
 {
    let module = read(VARIABLES);
    let flag = variable_block(&module, "no_external_ip");
    assert!(
        flag.contains("default     = false"),
        "premise: the pool defaults to workers with addresses"
    );
    assert!(
        flag.contains(
            "condition     = !var.no_external_ip || (var.docker_hub_remote != null && var.restrict_egress)"
        ),
        "no_external_ip is no longer refused without the remote and the egress rules"
    );
    let remote = variable_block(&module, "docker_hub_remote");
    assert!(
        remote.contains("default     = null"),
        "the remote defaults to none, not to a name nobody created"
    );
    for (needle, why) in [
        (
            "startswith(var.docker_hub_remote, \"projects/${var.project_id}/locations/${var.region}/repositories/\")",
            "a remote outside this project or region",
        ),
        ("regex(\"^projects/", "a remote that is not a repository id"),
    ] {
        assert!(remote.contains(needle), "{why} is no longer refused");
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
        runs("var.no_external_ip") >= 3,
        "the harness lacks a failing run each for no remote, no egress rules and neither"
    );
    assert!(
        runs("var.docker_hub_remote") >= 1,
        "the harness has no failing run for a remote of another project"
    );
    assert!(
        harness.contains(
            "no_external_ip_with_the_remote_and_the_egress_rules_is_admitted_and_reaches_the_pool"
        ),
        "no run shows the admitted half; a gate that refuses everything also passes the refusals"
    );
}

/// The egress rules name crates.io's two hosts and this region's Artifact
/// Registry host, and nothing else, then deny the rest from the same range;
/// the remote is the one Docker Hub preset. Held as text because the harness
/// plans them and the failure this prevents is a quiet widening: one more
/// host in the list, a wildcard, a port, a deny turned allow.
///
/// Mutation: add a host or a wildcard to `allowed_egress_hosts`, change the
/// port, turn the deny into an allow, change the preset or the mode; each
/// fails.
#[test]
fn the_egress_rules_name_three_hosts_and_the_remote_is_the_docker_hub_preset() {
    let egress = read("infrastructure/terraform/modules/build-pool/egress.tf");
    let hosts: Vec<&str> = egress
        .split("allowed_egress_hosts = [")
        .nth(1)
        .and_then(|rest| rest.split(']').next())
        .expect("the allowed hosts list")
        .lines()
        .map(|line| line.trim().trim_end_matches(',').trim_matches('"'))
        .filter(|line| !line.is_empty())
        .collect();
    assert_eq!(
        hosts,
        [
            "index.crates.io",
            "static.crates.io",
            "${var.region}-docker.pkg.dev"
        ],
        "the allowed egress hosts are not exactly crates.io's two and the region's registry"
    );
    assert_eq!(
        egress.matches("ports       = [\"443\"]").count(),
        1,
        "the allow rule does not name 443 alone"
    );
    assert!(
        egress.contains("action          = \"allow\"")
            && egress.contains("action          = \"deny\""),
        "the allow and deny rules are not both there"
    );
    assert!(
        egress.contains("priority        = var.egress_rule_priority + 1"),
        "the deny rule is not evaluated right after the allow"
    );
    let remote = read("infrastructure/terraform/modules/build-pool/remote.tf");
    assert!(
        remote.contains("mode          = \"REMOTE_REPOSITORY\"")
            && remote.contains("public_repository = \"DOCKER_HUB\"")
            && remote.contains("\"qip-${var.environment}-docker-hub\""),
        "the remote is not the Docker Hub preset under qip-<env>-docker-hub"
    );
}

/// No Terraform file in the tree sets `no_external_ip` to true except through
/// a call that also passes `docker_hub_remote`, and no tfvars sets it at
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
                "{relative} sets no_external_ip = true outside a call that names the remote"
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
                line.strip_prefix("docker_hub_remote")
                    .is_some_and(|rest| rest.trim_start().starts_with('='))
            });
            assert!(
                names_remotes,
                "{relative} passes no_external_ip to the pool without naming the remote"
            );
        }
    }
    assert!(
        seen_module_call,
        "premise: the walk found the root's call to modules/build-pool"
    );
}

/// The text of `resource "type" "name" { ... }` up to its closing brace at
/// column 0.
fn resource_block(text: &str, kind: &str, name: &str) -> String {
    let opening = format!("resource \"{kind}\" \"{name}\" {{");
    let start = text
        .find(&opening)
        .unwrap_or_else(|| panic!("no resource {kind}.{name}"));
    let rest = &text[start..];
    let end = rest
        .find("\n}\n")
        .unwrap_or_else(|| panic!("resource {kind}.{name} has no closing brace"));
    rest[..end].to_string()
}

/// The pool pulls its base images through the Docker Hub remote as the build
/// identity, and a repository grants nothing to a caller it does not name: so
/// the module must hold a reader grant for that identity on that one
/// repository, and no other registry grant for it anywhere in the module. The
/// failure this prevents (reader r109): the Dockerfiles take a prefix naming
/// the remote, the pool is told it, and every pull is refused for want of one
/// binding, which reads like a network fault.
///
/// Mutation: delete the grant; make its role a writer; point it at another
/// repository; give the identity a project-level registry role; drop the
/// `count`. Each fails.
#[test]
fn the_build_identity_holds_a_reader_grant_on_the_remote_every_pool_from_goes_through_and_no_other_registry_role()
 {
    let remote = read("infrastructure/terraform/modules/build-pool/remote.tf");
    let grant = resource_block(
        &remote,
        "google_artifact_registry_repository_iam_member",
        "build_reads_docker_hub",
    );
    assert!(
        grant.contains("role       = \"roles/artifactregistry.reader\""),
        "the grant on the remote is not reader: {grant}"
    );
    assert!(
        grant.contains(
            "repository = google_artifact_registry_repository.docker_hub[0].repository_id"
        ),
        "the grant is not on the Docker Hub remote: {grant}"
    );
    assert!(
        grant.contains("member     = \"serviceAccount:${google_service_account.build.email}\""),
        "the grant is not for the build identity: {grant}"
    );
    assert!(
        grant.contains("count = var.docker_hub_remote_enabled ? 1 : 0"),
        "the grant is written whether or not the remote exists: {grant}"
    );
    // Premise: the remote the grant is on is declared here, in the same
    // module, under the name the pool's prefix is derived from.
    assert!(
        remote.contains("repository_id = \"qip-${var.environment}-docker-hub\""),
        "premise: the module declares the qip-<env>-docker-hub remote"
    );
    // No other registry role for the identity: a project-level reader would
    // read the images repository too, and a writer could plant a base image.
    for path in files_with_extension("infrastructure/terraform/modules/build-pool", "tf") {
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        for line in text.lines().map(str::trim).filter(|l| !l.starts_with('#')) {
            assert!(
                !line.contains("roles/artifactregistry.")
                    || line == "role       = \"roles/artifactregistry.reader\"",
                "{}: `{line}` names a registry role other than the one reader grant",
                path.display()
            );
        }
    }
}
