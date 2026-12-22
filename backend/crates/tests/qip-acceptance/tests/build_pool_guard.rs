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

/// The hosts in `egress.tf`'s `allowed_egress_hosts` list, in order.
fn allowed_hosts(egress: &str) -> Vec<String> {
    egress
        .split("allowed_egress_hosts = [")
        .nth(1)
        .and_then(|rest| rest.split(']').next())
        .map(|list| {
            list.lines()
                .map(|line| {
                    line.trim()
                        .trim_end_matches(',')
                        .trim_matches('"')
                        .to_string()
                })
                .filter(|line| !line.is_empty())
                .collect()
        })
        .unwrap_or_default()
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
fn the_egress_rules_name_the_reviewed_set_and_the_remote_is_the_docker_hub_preset() {
    let egress = read("infrastructure/terraform/modules/build-pool/egress.tf");
    assert_eq!(
        allowed_hosts(&egress),
        [
            "index.crates.io",
            "static.crates.io",
            "${var.region}-docker.pkg.dev",
            "gcr.io",
            "registry.npmjs.org",
            "dl-cdn.alpinelinux.org"
        ],
        "the allowed egress hosts are not the reviewed six"
    );
    assert!(
        egress.contains("google_apis_vip = \"199.36.153.4/30\"")
            && egress.contains("metadata_server = \"169.254.169.254/32\""),
        "the address rules are not the restricted VIP and the metadata server"
    );
    assert_eq!(
        egress.matches("ports       = [\"443\"]").count(),
        2,
        "tcp 443 is not named exactly twice (the hosts, the VIP)"
    );
    assert_eq!(
        egress.matches("ports       = [\"80\"]").count(),
        1,
        "tcp 80 is not named exactly once (the metadata server)"
    );
    assert_eq!(
        egress.matches("action          = \"allow\"").count(),
        3,
        "there are not exactly three allow rules"
    );
    assert_eq!(
        egress.matches("action          = \"deny\"").count(),
        1,
        "there is not exactly one deny rule"
    );
    assert_eq!(
        egress
            .matches("dest_ip_ranges = [local.google_apis_vip]")
            .count(),
        1,
        "the Google APIs rule does not carry the VIP alone"
    );
    assert_eq!(
        egress
            .matches("dest_ip_ranges = [local.metadata_server]")
            .count(),
        1,
        "the metadata rule does not carry the metadata server alone"
    );
    assert_eq!(
        egress.matches("dest_ip_ranges = [\"0.0.0.0/0\"]").count(),
        1,
        "a destination of every address appears anywhere but the deny rule"
    );
    for step in ["", " + 1", " + 2", " + 3"] {
        assert_eq!(
            egress
                .matches(&format!(
                    "priority        = var.egress_rule_priority{step}\n"
                ))
                .count(),
            1,
            "exactly one rule must have priority base{step}: the deny is not after every allow"
        );
    }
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

/// One Terraform resource block found in a module's text.
struct Block {
    kind: String,
    name: String,
    body: String,
}

/// Every `resource "kind" "name" { ... }` in `text`, comments dropped, in any
/// spacing: the keyword, the two quoted words and the brace may be separated
/// by any run of whitespace, and the whole block may sit on one line. The body
/// runs to the brace that closes the one the block opened.
fn blocks(text: &str) -> Vec<Block> {
    let code: String = text
        .lines()
        .map(|l| l.split('#').next().unwrap_or_default())
        .collect::<Vec<_>>()
        .join("\n");
    let mut found = Vec::new();
    let mut rest = code.as_str();
    while let Some(at) = rest.find("resource") {
        let after = &rest[at + "resource".len()..];
        rest = after;
        let mut words: Vec<String> = Vec::new();
        let mut cursor = after.trim_start();
        for _ in 0..2 {
            let Some(open) = cursor.strip_prefix('"') else {
                break;
            };
            let Some(end) = open.find('"') else { break };
            words.push(open[..end].to_string());
            cursor = open[end + 1..].trim_start();
        }
        if words.len() != 2 || !cursor.starts_with('{') {
            continue;
        }
        let mut depth = 0usize;
        let mut end = cursor.len();
        for (i, c) in cursor.char_indices() {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        end = i + 1;
                        break;
                    }
                }
                _ => {}
            }
        }
        found.push(Block {
            kind: words[0].clone(),
            name: words[1].clone(),
            body: cursor[..end].to_string(),
        });
    }
    found
}

/// What is wrong with a module's registry access, as findings: a registry role
/// granted at the project, a registry grant on any repository other than the
/// Docker Hub remote, any registry role that is not the one reader, or a
/// binding or policy resource in place of a member. A role is found by its
/// text wherever it sits in a block, in any spacing.
fn registry_findings(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for block in blocks(text) {
        let registry_role = block.body.contains("roles/artifactregistry.");
        if block.kind.starts_with("google_project_iam") && registry_role {
            found.push(format!(
                "{} {} grants a registry role at the project",
                block.kind, block.name
            ));
        }
        if block
            .kind
            .starts_with("google_artifact_registry_repository_iam")
        {
            if block.kind != "google_artifact_registry_repository_iam_member" {
                found.push(format!(
                    "{} {} is not a single member grant",
                    block.kind, block.name
                ));
            }
            let squeezed: String = block.body.split_whitespace().collect();
            if !squeezed.contains(
                "repository=google_artifact_registry_repository.docker_hub[0].repository_id",
            ) {
                found.push(format!(
                    "{} {} is not on the Docker Hub remote",
                    block.kind, block.name
                ));
            }
            if !squeezed.contains("role=\"roles/artifactregistry.reader\"") {
                found.push(format!(
                    "{} {} is not the reader role",
                    block.kind, block.name
                ));
            }
        } else if registry_role && !block.kind.starts_with("google_project_iam") {
            found.push(format!(
                "{} {} names a registry role",
                block.kind, block.name
            ));
        }
    }
    found
}

/// The module's identity grants, counted by resource kind and name: exactly
/// this set and no other. A new grant, of any kind, is a reviewed change to
/// this list, and a registry role at the project or on another repository is
/// refused by `registry_findings` whatever list it is in.
///
/// Mutation: add an IAM resource of any kind to the module; rename or remove
/// one; or change the Docker Hub grant's repository or role.
#[test]
fn the_build_pool_module_holds_exactly_the_iam_grants_it_is_reviewed_for() {
    let mut seen: Vec<String> = Vec::new();
    let mut registry: Vec<String> = Vec::new();
    for path in files_with_extension("infrastructure/terraform/modules/build-pool", "tf") {
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        for block in blocks(&text) {
            if block.kind.contains("_iam_") {
                seen.push(format!("{} {}", block.kind, block.name));
            }
        }
        registry.extend(registry_findings(&text));
    }
    seen.sort();
    let expected = [
        "google_artifact_registry_repository_iam_member build_reads_docker_hub",
        "google_kms_crypto_key_iam_member artifact_registry_agent",
        "google_kms_crypto_key_iam_member storage_agent",
        "google_project_iam_member build_writes_logs",
        "google_project_iam_member ci_submits_builds",
        "google_project_iam_member ci_uses_the_pool",
        "google_service_account_iam_member ci_runs_builds_as_the_build_identity",
        "google_storage_bucket_iam_member build_reads_source",
        "google_storage_bucket_iam_member build_writes_output",
        "google_storage_bucket_iam_member ci_reads_staging",
        "google_storage_bucket_iam_member ci_stages_source",
    ];
    assert_eq!(
        seen,
        expected
            .iter()
            .map(|s| (*s).to_string())
            .collect::<Vec<_>>(),
        "the module's IAM resources are not the reviewed set"
    );
    assert_eq!(
        registry,
        Vec::<String>::new(),
        "the module's registry access is wrong"
    );
}

/// The scan must refuse the forms a grant could take to get past it, or a clean
/// scan of the real module means nothing: a project-level reader in the same
/// spacing as the real grant, a reader on the images repository, the whole
/// grant on one line, a writer, a binding in place of a member, and the role
/// with no spaces round the equals sign; and it must admit the real grant.
///
/// Mutation: make `registry_findings` ignore project resources, ignore the
/// repository, or read only multi-line blocks; each fails a case here.
#[test]
fn the_registry_scan_refuses_every_form_a_wider_grant_could_take() {
    let real = read("infrastructure/terraform/modules/build-pool/remote.tf");
    assert!(
        blocks(&real)
            .iter()
            .any(|b| b.name == "build_reads_docker_hub"),
        "premise: the real grant was found"
    );
    assert_eq!(
        registry_findings(&real),
        Vec::<String>::new(),
        "premise: the real module is clean"
    );

    let project_level = "resource \"google_project_iam_member\" \"build_reads_registry\" {\n  project = var.project_id\n  role    = \"roles/artifactregistry.reader\"\n  member  = \"serviceAccount:${google_service_account.build.email}\"\n}\n";
    let images_repo = "resource \"google_artifact_registry_repository_iam_member\" \"build_reads_images\" {\n  project    = var.project_id\n  location   = var.region\n  repository = \"qip-${var.environment}\"\n  role       = \"roles/artifactregistry.reader\"\n  member     = \"serviceAccount:${google_service_account.build.email}\"\n}\n";
    let one_line = "resource \"google_project_iam_member\" \"x\" { project = var.project_id role = \"roles/artifactregistry.reader\" member = \"m\" }\n";
    let writer = "resource \"google_artifact_registry_repository_iam_member\" \"build_reads_docker_hub\" {\n  repository = google_artifact_registry_repository.docker_hub[0].repository_id\n  role       = \"roles/artifactregistry.writer\"\n  member     = \"m\"\n}\n";
    let binding = "resource \"google_artifact_registry_repository_iam_binding\" \"b\" {\n  repository = google_artifact_registry_repository.docker_hub[0].repository_id\n  role       = \"roles/artifactregistry.reader\"\n  members    = [\"m\"]\n}\n";
    let tight =
        "resource\"google_project_iam_member\"\"y\"{role=\"roles/artifactregistry.reader\"}\n";
    let spread = "resource   \"google_project_iam_member\"   \"z\"\n{\n  role=\"roles/artifactregistry.admin\"\n}\n";
    for (name, text) in [
        ("a project-level reader", project_level),
        ("a reader on the images repository", images_repo),
        ("the project-level grant on one line", one_line),
        ("a writer on the remote", writer),
        ("a binding in place of a member", binding),
        ("a grant with no spaces round the words", tight),
        ("a grant spread over lines", spread),
    ] {
        assert!(
            !registry_findings(text).is_empty(),
            "the scan admitted {name}: {text}"
        );
    }
    // A commented-out grant is not a grant.
    let commented = project_level
        .lines()
        .map(|l| format!("# {l}\n"))
        .collect::<String>();
    assert_eq!(registry_findings(&commented), Vec::<String>::new());
}

/// The registry host of an image reference: its first path component when that
/// component is a host (a `.` or `:` in it, or `localhost`), else Docker Hub's,
/// which is what a bare reference means. A reference that begins with the
/// `BASE_REGISTRY` argument is this region's Artifact Registry host, the one
/// the Docker Hub remote lives on.
fn image_host(image: &str) -> String {
    if image.starts_with("${BASE_REGISTRY}") {
        return "${var.region}-docker.pkg.dev".to_string();
    }
    match image.split_once('/') {
        Some((first, _)) if first.contains('.') || first.contains(':') || first == "localhost" => {
            first.to_string()
        }
        _ => "docker.io".to_string(),
    }
}

/// Every host a pool build pulls an image from: each step's `name:` image in a
/// Cloud Build recipe, and every `FROM` of a Dockerfile (flags skipped, a split
/// line joined, an earlier stage and `scratch` not a pull).
fn pulled_hosts(recipe: &str, dockerfiles: &[&str]) -> Vec<String> {
    let mut hosts = Vec::new();
    for line in recipe.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix("name:") {
            hosts.push(image_host(name.trim().trim_matches('"')));
        }
    }
    for text in dockerfiles {
        let mut stages: Vec<String> = Vec::new();
        let mut open = String::new();
        let mut logical: Vec<String> = Vec::new();
        for raw in text.lines() {
            let line = raw.trim();
            if line.starts_with('#') {
                continue;
            }
            if let Some(head) = line.strip_suffix('\\') {
                open.push_str(head);
                open.push(' ');
            } else {
                open.push_str(line);
                logical.push(std::mem::take(&mut open));
            }
        }
        for line in logical {
            let Some(rest) = line
                .strip_prefix("FROM ")
                .or_else(|| line.strip_prefix("from "))
            else {
                continue;
            };
            let mut words = rest.split_whitespace().filter(|w| !w.starts_with("--"));
            let Some(image) = words.next() else { continue };
            if image != "scratch" && !stages.iter().any(|s| s == image) {
                hosts.push(image_host(image));
            }
            if let (Some(_as), Some(name)) = (words.next(), words.next()) {
                stages.push(name.to_string());
            }
        }
    }
    hosts
}

/// The hosts a pool could not reach under the egress rules, one line each. A
/// host is reached when the allow list names it, when it is a `googleapis.com`
/// name and the reviewed address rule carries Google APIs by the restricted
/// VIP, or, for Docker Hub, only while no caller turns the egress rules on:
/// an implicit Hub base is the state before the Dockerfiles take their base
/// through the remote, and it is refused the moment anything enables the rules.
fn unreachable_hosts(
    hosts: &[String],
    allowed: &[String],
    vip_rule: bool,
    restricting: bool,
) -> Vec<String> {
    hosts
        .iter()
        .filter(|host| {
            let named = allowed.iter().any(|a| a == *host);
            let google_api = vip_rule && host.ends_with(".googleapis.com");
            let open_hub = *host == "docker.io" && !restricting;
            !(named || google_api || open_hub)
        })
        .cloned()
        .collect()
}

/// Whether any caller in the tree wires the egress rules: a line outside the
/// module that names `restrict_egress`.
fn callers_restrict_egress() -> bool {
    let mut files = files_with_extension("infrastructure/terraform", "tf");
    files.retain(|p| !p.to_string_lossy().contains("modules/build-pool"));
    files.iter().any(|path| {
        std::fs::read_to_string(path)
            .unwrap_or_default()
            .lines()
            .map(str::trim)
            .any(|l| l.starts_with("restrict_egress") && !l.ends_with("false"))
    })
}

/// A build that pulls an image from a host the egress rules do not allow fails
/// at its first pull, in the first build after the pool loses its public
/// addresses (reader r115: the step image on gcr.io was never allowed). Every
/// host the recipe's steps and the pool's Dockerfiles pull from must be named by
/// the allow list or covered by the stated Google APIs rule.
///
/// Mutation: add a step image on another registry (ghcr.io); drop gcr.io from
/// the allow list; add a Dockerfile FROM on another host; each fails naming the
/// host.
#[test]
fn every_host_the_pool_pulls_an_image_from_is_allowed_or_covered_by_the_google_apis_rule() {
    let egress = read("infrastructure/terraform/modules/build-pool/egress.tf");
    let recipe = read("infrastructure/cloudbuild/build-image.yaml");
    let dockerfiles = [
        read("infrastructure/docker/Dockerfile"),
        read("infrastructure/docker/portal.Dockerfile"),
        read("infrastructure/docker/landing.Dockerfile"),
    ];
    let texts: Vec<&str> = dockerfiles.iter().map(String::as_str).collect();
    let hosts = pulled_hosts(&recipe, &texts);
    assert!(
        hosts.iter().any(|h| h == "gcr.io"),
        "premise: the recipe's step image host was read: {hosts:?}"
    );
    assert!(
        hosts.len() >= 4,
        "premise: the step and the Dockerfiles' bases were read: {hosts:?}"
    );
    let network = read("infrastructure/terraform/modules/network/main.tf");
    let vip_rule = egress.contains("google_apis_vip = \"199.36.153.4/30\"")
        && network.contains("dns_name    = \"googleapis.com.\"")
        && network.contains("rrdatas      = [\"restricted.googleapis.com.\"]");
    assert!(
        vip_rule,
        "the Google APIs rule or the zone behind it is missing"
    );
    let missing = unreachable_hosts(
        &hosts,
        &allowed_hosts(&egress),
        vip_rule,
        callers_restrict_egress(),
    );
    assert_eq!(
        missing,
        Vec::<String>::new(),
        "the pool pulls an image from a host its egress rules do not allow"
    );
}

/// The scan itself, against the references that would get past a careless one:
/// another registry's step image, a Dockerfile FROM split over lines with a
/// flag, a regional Artifact Registry host of another region, an implicit Hub
/// base once the egress rules are on, a Google API name, and the prefixed
/// bases; and it must admit the real set.
///
/// Mutation: make `image_host` return the whole reference, ignore flags, or
/// ignore the `restricting` switch; each fails a case here.
#[test]
fn the_pulled_host_scan_refuses_every_registry_the_egress_rules_do_not_name() {
    let allowed: Vec<String> = [
        "index.crates.io",
        "static.crates.io",
        "${var.region}-docker.pkg.dev",
        "gcr.io",
        "registry.npmjs.org",
        "dl-cdn.alpinelinux.org",
    ]
    .iter()
    .map(|s| (*s).to_string())
    .collect();
    let recipe = |image: &str| format!("steps:\n  - id: x\n    name: {image}\n");
    let refused = |hosts: Vec<String>, restricting: bool| {
        unreachable_hosts(&hosts, &allowed, true, restricting)
    };
    // Admitted.
    let good = pulled_hosts(
        &recipe("gcr.io/cloud-builders/docker@sha256:aa"),
        &[
            "ARG BASE_REGISTRY=\nFROM ${BASE_REGISTRY}node:22 AS build\nFROM ${BASE_REGISTRY}node:22\nFROM build\n",
        ],
    );
    assert_eq!(
        good,
        [
            "gcr.io",
            "${var.region}-docker.pkg.dev",
            "${var.region}-docker.pkg.dev"
        ],
        "premise"
    );
    assert!(refused(good, true).is_empty());
    assert!(refused(vec!["storage.googleapis.com".to_string()], true).is_empty());
    // Refused.
    for (name, hosts) in [
        (
            "a ghcr.io step image",
            pulled_hosts(&recipe("ghcr.io/org/tool@sha256:aa"), &[]),
        ),
        (
            "another region's registry",
            pulled_hosts(&recipe("europe-west2-docker.pkg.dev/p/r/i@sha256:aa"), &[]),
        ),
        (
            "a bare Docker Hub step image",
            pulled_hosts(&recipe("docker@sha256:aa"), &[]),
        ),
        (
            "a split FROM on another host",
            pulled_hosts(
                "",
                &["FROM --platform=linux/amd64 \\\n  quay.io/org/img:1\n"],
            ),
        ),
        (
            "a non-API name that merely ends like one",
            vec!["googleapis.com.evil.example".to_string()],
        ),
    ] {
        assert!(
            !refused(hosts.clone(), true).is_empty(),
            "the scan admitted {name}: {hosts:?}"
        );
    }
    // An implicit Hub base is the state before the Dockerfiles use the remote:
    // allowed while nothing enables the egress rules, refused the moment it does.
    let hub = pulled_hosts("", &["FROM node:22-alpine@sha256:aa\n"]);
    assert_eq!(hub, ["docker.io"]);
    assert!(refused(hub.clone(), false).is_empty());
    assert!(!refused(hub, true).is_empty());
}

/// The host of a URL, scheme and credentials and port and path stripped.
fn url_host(url: &str) -> Option<String> {
    let rest = url.split("://").nth(1)?;
    let authority = rest.split(['/', '#', '?']).next()?;
    let host = authority.rsplit('@').next()?.split(':').next()?;
    (!host.is_empty()).then(|| host.to_string())
}

/// Every host a lockfile's `"resolved"` entries fetch from, and each one that is
/// not over https: the pool's allow is 443, so an `http://` source is refused as
/// itself, whatever its host.
fn lockfile_findings(text: &str, allowed: &[String]) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find("\"resolved\"") {
        rest = &rest[at + "\"resolved\"".len()..];
        let Some(value) = rest
            .trim_start()
            .strip_prefix(':')
            .map(str::trim_start)
            .and_then(|v| v.strip_prefix('"'))
            .and_then(|v| v.split('"').next())
        else {
            continue;
        };
        // A workspace link is a path inside the repository, not a fetch; an
        // scp-style git source (`git@github.com:org/x`) has no scheme and is.
        if !value.contains("://") {
            if value.contains('@') {
                found.push(format!("{value} is a remote source with no scheme"));
            }
            continue;
        }
        if value.starts_with("http://") {
            found.push(format!(
                "{value} is fetched over plain http, and the pool allows 443 only"
            ));
        }
        match url_host(value) {
            Some(host) if allowed.contains(&host) => {}
            Some(host) => found.push(format!("{value}: {host} is not an allowed egress host")),
            None => found.push(format!("{value}: no host could be read from it")),
        }
    }
    found
}

/// What a pooled Dockerfile's fetching instructions reach, read with its
/// continuations joined: `hosts` is every host named or implied, and `findings`
/// is everything the scan could not read or refuses on sight (a plain-http
/// source, a fetching command it does not recognise). The scan fails CLOSED: a
/// command that fetches and that it does not know is a finding, never a pass,
/// because a build that reaches a host nobody listed fails at its first fetch
/// after the pool loses its public addresses (reader r118: an `apk add` in the
/// portal's final stage, with no Alpine host in the set, passed a guard that
/// read only npm and cargo).
struct Fetches {
    hosts: Vec<String>,
    findings: Vec<String>,
}

/// Commands that fetch from somewhere this scan does not read. Naming one in a
/// pooled Dockerfile is a finding until a reviewer teaches the scan its hosts.
const UNREAD_FETCHERS: [&str; 21] = [
    "curl", "wget", "apt-get", "apt", "aptitude", "pip", "pip3", "pipx", "go", "git", "yarn",
    "pnpm", "npx", "gem", "bundle", "dnf", "yum", "nc", "ssh", "scp", "rsync",
];

fn fetch_scan(dockerfile: &str) -> Fetches {
    let mut scan = Fetches {
        hosts: Vec::new(),
        findings: Vec::new(),
    };
    let mut open = String::new();
    let mut lines: Vec<String> = Vec::new();
    for raw in dockerfile.lines() {
        let line = raw.trim();
        if line.starts_with('#') {
            continue;
        }
        if let Some(head) = line.strip_suffix('\\') {
            open.push_str(head);
            open.push(' ');
        } else {
            open.push_str(line);
            lines.push(std::mem::take(&mut open));
        }
    }
    for line in &lines {
        if let Some(rest) = line.strip_prefix("ADD ") {
            for word in rest.split_whitespace().filter(|w| w.contains("://")) {
                if word.starts_with("http://") {
                    scan.findings
                        .push(format!("ADD {word} is fetched over plain http"));
                }
                match url_host(word) {
                    Some(host) => scan.hosts.push(host),
                    None => scan
                        .findings
                        .push(format!("ADD {word}: no host could be read")),
                }
            }
        }
        if let Some(rest) = line.strip_prefix("COPY ") {
            for word in rest.split_whitespace() {
                if let Some(from) = word
                    .strip_prefix("--from=")
                    .filter(|f| f.contains('/') || f.contains('.') || f.contains(':'))
                {
                    scan.hosts.push(image_host(from));
                }
            }
        }
        let Some(rest) = line.strip_prefix("RUN ") else {
            continue;
        };
        if rest.contains("http://") {
            scan.findings.push(format!(
                "a RUN names a plain-http source, and the pool allows 443 only: {rest}"
            ));
        }
        let flat = rest
            .replace("&&", "\n")
            .replace("||", "\n")
            .replace([';', '|', '(', ')', '`'], "\n")
            .replace("$ ", " ");
        for segment in flat.lines() {
            let mut words = segment.split_whitespace().peekable();
            while let Some(word) = words.peek() {
                let skip = word.starts_with("--mount")
                    || word.contains('=') && !word.contains('/') && !word.starts_with('-')
                    || [
                        "set", "if", "then", "else", "do", "elif", "while", "exec", "command",
                        "sudo", "time", "env", "nohup", "!", "{", "$",
                    ]
                    .contains(word);
                if skip {
                    words.next();
                } else {
                    break;
                }
            }
            let Some(command) = words.next() else {
                continue;
            };
            let command = command.rsplit('/').next().unwrap_or(command);
            let rest: Vec<&str> = words.collect();
            let sub = rest
                .iter()
                .find(|w| !w.starts_with('-'))
                .copied()
                .unwrap_or("");
            let urls: Vec<String> = rest
                .iter()
                .flat_map(|w| {
                    let w = w
                        .strip_prefix("--registry=")
                        .or_else(|| w.strip_prefix("--repository="))
                        .unwrap_or(w);
                    w.contains("://").then(|| url_host(w)).flatten()
                })
                .collect();
            match command {
                "npm" => match sub {
                    "ci" | "install" | "i" | "add" | "update" | "up" | "upgrade"
                    | "install-test" | "it" => {
                        if urls.is_empty() {
                            scan.hosts.push("registry.npmjs.org".to_string());
                        } else {
                            scan.hosts.extend(urls);
                        }
                    }
                    "run" | "run-script" | "test" | "start" | "prune" | "rebuild" | "rb" | "ls"
                    | "list" | "root" | "prefix" | "version" | "" => {}
                    other => scan.findings.push(format!(
                        "`npm {other}` may reach a registry and is not read"
                    )),
                },
                "cargo" => {
                    if !["fmt", "clean", "help", "version"].contains(&sub) {
                        scan.hosts.push("index.crates.io".to_string());
                        scan.hosts.push("static.crates.io".to_string());
                    }
                }
                "apk" => match sub {
                    "add" | "upgrade" | "update" | "fetch" | "search" => {
                        if urls.is_empty() {
                            scan.hosts.push("dl-cdn.alpinelinux.org".to_string());
                        } else {
                            scan.hosts.extend(urls);
                        }
                    }
                    "info" | "del" | "list" | "stats" | "policy" | "audit" | "verify" => {}
                    other => scan
                        .findings
                        .push(format!("`apk {other}` may reach a mirror and is not read")),
                },
                other if UNREAD_FETCHERS.contains(&other) => scan.findings.push(format!(
                    "`{other}` fetches from somewhere this scan does not read: {segment}"
                )),
                _ => {}
            }
        }
    }
    scan
}

/// The hosts alone, for the cases that only ask which hosts a command reaches.
fn install_hosts(dockerfile: &str) -> Vec<String> {
    fetch_scan(dockerfile).hosts
}

/// A build that installs from a host the egress rules do not allow fails at its
/// first fetch, in the first build after the pool loses its public addresses
/// (reader r117: `npm ci` in the portal's and landing's Dockerfiles, every
/// package resolved from registry.npmjs.org, with no npm host in the set). Every
/// host a pooled Dockerfile's install commands reach, and every host a lockfile
/// under frontend/ resolves a package from, must be allowed.
///
/// Mutation: resolve a dependency from github.com or an http source in a
/// lockfile; add a `RUN npm install --registry https://other` line to a pooled
/// Dockerfile; drop registry.npmjs.org from the allow list; put the host rule on
/// port 80; drop the deny rule; each fails.
#[test]
fn every_package_host_a_pooled_dockerfile_installs_from_is_allowed() {
    let egress = read("infrastructure/terraform/modules/build-pool/egress.tf");
    let allowed = allowed_hosts(&egress);
    let dockerfiles = [
        (
            "infrastructure/docker/Dockerfile",
            read("infrastructure/docker/Dockerfile"),
        ),
        (
            "infrastructure/docker/portal.Dockerfile",
            read("infrastructure/docker/portal.Dockerfile"),
        ),
        (
            "infrastructure/docker/landing.Dockerfile",
            read("infrastructure/docker/landing.Dockerfile"),
        ),
    ];
    let mut npm_pooled = false;
    for (name, text) in &dockerfiles {
        let scan = fetch_scan(text);
        assert_eq!(
            scan.findings,
            Vec::<String>::new(),
            "{name} has a fetch the egress scan cannot read or refuses"
        );
        let hosts = scan.hosts;
        npm_pooled |= hosts.iter().any(|h| h == "registry.npmjs.org");
        for host in hosts {
            assert!(
                allowed.contains(&host),
                "{name} installs from {host}, which the egress rules do not allow"
            );
        }
    }
    assert!(
        npm_pooled,
        "premise: a pooled Dockerfile runs npm, so the lockfiles are in scope"
    );
    let lockfiles: Vec<_> = files_with_extension("frontend", "json")
        .into_iter()
        .filter(|p| {
            p.file_name().is_some_and(|n| n == "package-lock.json")
                && !p.to_string_lossy().contains("node_modules")
        })
        .collect();
    assert!(
        lockfiles.len() >= 2,
        "premise: the workspace's and the landing's lockfiles were found: {lockfiles:?}"
    );
    for path in lockfiles {
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        assert!(
            text.matches("\"resolved\"").count() > 20,
            "premise: {} has resolved sources",
            path.display()
        );
        assert_eq!(
            lockfile_findings(&text, &allowed),
            Vec::<String>::new(),
            "{} resolves a package from a host the pool cannot reach",
            path.display()
        );
    }
    assert!(
        egress.contains("registry.npmjs.org"),
        "the allow list lost the npm registry"
    );
}

/// The scan itself, against what a careless one would pass: a dependency
/// resolved from github.com (a git URL, with credentials and a fragment), another
/// registry, an http source on the allowed host, a `RUN npm install` naming
/// another registry in either flag spelling, and the same split over lines; it
/// must admit the real forms.
///
/// Mutation: make `url_host` return the whole URL, ignore the scheme check, or
/// read only the first `"resolved"`; each fails a case here.
#[test]
fn the_package_host_scan_refuses_every_source_the_egress_rules_do_not_name() {
    let allowed: Vec<String> = ["registry.npmjs.org", "index.crates.io", "static.crates.io"]
        .iter()
        .map(|s| (*s).to_string())
        .collect();
    let good = r#"{"packages":{"a":{"resolved": "https://registry.npmjs.org/a/-/a-1.0.0.tgz"},"b":{"resolved":"https://registry.npmjs.org/b/-/b-2.0.0.tgz"}}}"#;
    assert_eq!(
        lockfile_findings(good, &allowed),
        Vec::<String>::new(),
        "premise"
    );
    let linked = r#"{"packages/ui":{"resolved": "packages/ui","link": true}}"#;
    assert_eq!(
        lockfile_findings(linked, &allowed),
        Vec::<String>::new(),
        "a workspace link was read as a fetch"
    );
    for (name, lock) in [
        (
            "a git dependency on github.com",
            r#"{"resolved": "git+ssh://git@github.com/org/x.git#abc123"}"#,
        ),
        (
            "a git+https dependency",
            r#"{"resolved": "git+https://github.com/org/x.git#abc"}"#,
        ),
        (
            "another registry",
            r#"{"resolved": "https://registry.example.com/x/-/x-1.tgz"}"#,
        ),
        (
            "plain http on an allowed host",
            r#"{"resolved": "http://registry.npmjs.org/x/-/x-1.tgz"}"#,
        ),
        (
            "an scp-style git dependency",
            r#"{"resolved": "git@github.com:org/x.git#abc"}"#,
        ),
        (
            "a second entry after a good one",
            r#"{"resolved": "https://registry.npmjs.org/a.tgz", "x": 1, "resolved": "https://evil.example/b.tgz"}"#,
        ),
    ] {
        assert!(
            !lockfile_findings(lock, &allowed).is_empty(),
            "the scan admitted {name}"
        );
    }
    // The install commands.
    assert_eq!(
        install_hosts("RUN npm ci --no-audit --no-fund && npm run build\n"),
        ["registry.npmjs.org"]
    );
    assert_eq!(
        install_hosts("RUN cargo fetch --locked\n"),
        ["index.crates.io", "static.crates.io"]
    );
    for (name, dockerfile) in [
        (
            "a --registry flag",
            "RUN npm install --registry https://npm.example.com left-pad\n",
        ),
        (
            "a --registry= flag",
            "RUN npm install --registry=https://npm.example.com left-pad\n",
        ),
        (
            "a split command",
            "RUN npm ci \\\n    --registry https://npm.example.com\n",
        ),
        (
            "a git dependency by URL",
            "RUN npm install git+https://github.com/org/x.git\n",
        ),
    ] {
        let hosts = install_hosts(dockerfile);
        assert!(
            hosts.iter().any(|h| !allowed.contains(h)),
            "the scan admitted {name}: {hosts:?}"
        );
    }
}

/// The fetch scan against what a careless one would pass, reader r118's case
/// first: an `apk add` (one line, split over lines, with `--repository` and `-X`
/// URLs) reaches the Alpine mirror or the repository it names; `cargo build` and
/// `cargo install` reach the crates hosts; and a fetching command the scan does
/// not read (`curl`, `wget`, `apt-get`, `pip`, `go`, `git clone`, an `ADD` URL,
/// an unread `npm` subcommand, a plain-http source) is a finding and never a
/// pass. The scan must admit the commands that fetch nothing.
///
/// Mutation: make the scan skip `apk`, take a `--repository` URL as the default
/// host, drop a name from the unread list, or stop joining continuations; each
/// fails a case here.
#[test]
fn the_fetch_scan_reads_apk_and_cargo_and_fails_closed_on_any_fetcher_it_does_not_know() {
    let hosts = |dockerfile: &str| fetch_scan(dockerfile).hosts;
    let findings = |dockerfile: &str| fetch_scan(dockerfile).findings;
    // Read.
    assert_eq!(
        hosts("RUN apk add --no-cache zlib\n"),
        ["dl-cdn.alpinelinux.org"]
    );
    assert_eq!(
        hosts("RUN apk upgrade && apk update\n"),
        ["dl-cdn.alpinelinux.org", "dl-cdn.alpinelinux.org"]
    );
    assert_eq!(
        hosts(
            "RUN set -eu; \\\n    apk add --no-cache \\\n      \"zlib>=1\" \"musl>=1\"; \\\n    installed=\"$(apk info -v zlib)\"\n"
        ),
        ["dl-cdn.alpinelinux.org"],
        "a split apk add was not read whole, or apk info was read as a fetch"
    );
    assert_eq!(
        hosts("RUN apk add --repository https://mirror.example.com/alpine/v3.24/main zlib\n"),
        ["mirror.example.com"],
        "an explicit repository is the host, not the default mirror"
    );
    assert_eq!(
        hosts("RUN apk add -X https://mirror.example.com/a zlib\n"),
        ["mirror.example.com"]
    );
    assert_eq!(
        hosts("RUN cargo build --release --locked\n"),
        ["index.crates.io", "static.crates.io"]
    );
    assert_eq!(
        hosts("RUN cargo install ripgrep\n"),
        ["index.crates.io", "static.crates.io"]
    );
    assert_eq!(
        hosts("ADD https://downloads.example.org/x.tar.gz /x\n"),
        ["downloads.example.org"]
    );
    assert_eq!(
        hosts("COPY --from=ghcr.io/org/tool:1 /bin/t /bin/t\n"),
        ["ghcr.io"]
    );
    // Nothing fetched.
    for quiet in [
        "RUN apk info -v zlib\n",
        "RUN apk del zlib\n",
        "RUN cargo fmt --check\n",
        "RUN npm run build\n",
        "RUN rm -rf /usr/local/lib/node_modules/npm\n",
        "COPY --from=build /out /out\n",
    ] {
        assert_eq!(fetch_scan(quiet).hosts, Vec::<String>::new(), "{quiet}");
        assert_eq!(fetch_scan(quiet).findings, Vec::<String>::new(), "{quiet}");
    }
    // A finding, whatever else is on the line.
    for (name, dockerfile) in [
        ("curl", "RUN curl -fsSL https://example.org/i.sh | sh\n"),
        ("wget", "RUN wget https://example.org/x\n"),
        ("apt-get", "RUN apt-get update && apt-get install -y git\n"),
        ("pip", "RUN pip install requests\n"),
        ("go", "RUN go mod download\n"),
        ("git clone", "RUN git clone https://github.com/org/x.git\n"),
        (
            "a curl split over lines",
            "RUN set -eu; \\\n    curl -fsSL \\\n    https://example.org/x\n",
        ),
        (
            "a curl in a command substitution",
            "RUN x=\"$(curl -s https://example.org)\"\n",
        ),
        ("an unread npm subcommand", "RUN npm view left-pad\n"),
        ("an unread apk subcommand", "RUN apk cache sync\n"),
        (
            "a plain-http repository file",
            "RUN echo http://dl-cdn.alpinelinux.org/alpine/v3.24/main >> /etc/apk/repositories\n",
        ),
        ("a plain-http ADD", "ADD http://example.org/x /x\n"),
    ] {
        assert!(
            !findings(dockerfile).is_empty(),
            "the scan passed {name} unread: {dockerfile}"
        );
    }
}
