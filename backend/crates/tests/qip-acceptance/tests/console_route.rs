//! Does the console's route to the platform exist in one piece?
//!
//! ADR 0018 gives the portal a path to the platform. On the GKE runtime that
//! path was an address written in three files owned by three tools — a
//! reserved internal-load-balancer address in Terraform, a Service claiming
//! it in Helm, a script configuring the console to dial it — and this file
//! existed to hold the three copies together.
//!
//! Under ADR 0024 there is no load balancer between the console and the API.
//! `qip-api` is a Cloud Run service with internal ingress, reached at its own
//! URL by the one identity the catalogue names as an invoker, and that URL is
//! a Terraform output rather than a fact anybody copies. What is left to hold
//! together is smaller and just as quiet when it breaks: the console's
//! subnet, the invoker grant, the internal posture, and the script deriving
//! the address rather than restating it. Change the invoker and forget the
//! script, and every tool reports success while the portal answers 403 on
//! every gateway call — which is what it looked like before it had a route
//! at all, so the obvious diagnosis is the wrong one.
//!
//! Under ADR 0036 the Cloud Run service itself is no longer Terraform's. The
//! catalogue entry still names the invokers and `modules/cloudrun` still
//! creates the identity, but the resource that carries the ingress posture
//! and the resource that carries the invoker grant are Config Connector
//! manifests under `infrastructure/gitops/envs/<env>/` — `api.yaml` and
//! `invokers.yaml` — reconciled by Argo CD. Two of the tests below used to
//! read the posture and the refusals out of the module's own text; the
//! module has no service to put them on now, so they read the manifests.
//! The property did not weaken; it moved, and a test still pointed at the
//! old location would have failed on the move rather than on a breach —
//! or, re-aimed carelessly at the module's remaining text, passed forever.
//!
//! `manifest_wiring.rs` exists for the same class of drift on the workloads'
//! configuration, and says at length why a check like this is a test rather
//! than a review note. `gitops.rs` holds every property the module held for
//! every service in one parity test; the two tests here hold the console's
//! route specifically, and name what `gitops.rs` already pins rather than
//! asserting it twice.
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

// The workspace denies `panic_in_result_fn`. These tests return `()` and
// assert; the lint does not apply, and neither does the reason for it.

use qip_acceptance::{files_with_extension, read, repository_root};

const TFVARS: &str = "infrastructure/environments/dev/terraform.tfvars";
const DEPLOY_SCRIPT: &str = "scripts/deploy-frontends.sh";
const CATALOGUE: &str = "infrastructure/terraform/catalogue.tf";
const NETWORK_MODULE: &str = "infrastructure/terraform/modules/network/main.tf";
const OUTPUTS: &str = "infrastructure/terraform/outputs.tf";
const GITOPS: &str = "infrastructure/gitops";
const ENVS: &str = "infrastructure/gitops/envs";

/// The one ingress a service on the console's route may carry.
const INTERNAL_ONLY: &str = "INGRESS_TRAFFIC_INTERNAL_ONLY";
/// The ingress exactly one service may carry: the portal, behind Cloud Run's
/// own IAP in an environment that names no hostname (ADR 0095).
///
/// OpenObserve carried it under ADR 0030, beside an anonymous invoker, until
/// ADR 0033 was applied for the invoker half on 2026-09-26.
const ALL_TRAFFIC: &str = "INGRESS_TRAFFIC_ALL";
/// The ingress of a service reached only through a load balancer: the portal
/// in an environment naming a hostname (ADR 0094), and OpenObserve under ADR
/// 0033's authenticated posture, which `modules/openobserve` derives
/// (`run_service_ingress`).
///
/// A third value, and the table below is by service name rather than by rule
/// because three postures are no longer something a reader holds in mind.
/// This one is *not* the public posture: it admits a global external load
/// balancer and nothing else from the internet, so the service's own
/// `run.app` URL stays unreachable and IAP cannot be walked around by dialling
/// the origin. With no load balancer built, it admits nobody.
const LOAD_BALANCER_ONLY: &str = "INGRESS_TRAFFIC_INTERNAL_LOAD_BALANCER";

// ---------------------------------------------------------------------------
// Parsing
// ---------------------------------------------------------------------------

/// A configuration with its comments removed.
fn without_comments(content: &str) -> String {
    content
        .lines()
        .map(|line| line.split('#').next().unwrap_or("").trim_end())
        .collect::<Vec<_>>()
        .join("\n")
}

/// The value of a top-level `name = "value"` assignment in a tfvars file.
///
/// Anchored at column zero and matched against the whole identifier, because
/// `console_egress_cidr` would be a suffix of `legacy_console_egress_cidr`
/// tomorrow. The architecture rule that substring matching is a trap is not
/// hypothetical here — `contains` on an identifier has already passed a
/// mutation in this repository that deleted the value it was written to
/// protect.
fn tfvar(source: &str, name: &str) -> Option<String> {
    source.lines().find_map(|line| {
        let (identifier, rest) = line.split_once('=')?;
        if identifier.trim_end() != identifier.trim() || identifier.trim() != name {
            return None;
        }
        if line.starts_with(char::is_whitespace) {
            return None;
        }
        Some(rest.trim().trim_matches('"').to_string())
    })
}

/// The `value` expression of a named output.
fn output_value(name: &str) -> String {
    let text = without_comments(&read(OUTPUTS));
    let start = text
        .find(&format!("output \"{name}\" {{"))
        .unwrap_or_else(|| panic!("outputs.tf declares no output named `{name}`"));
    text[start..]
        .lines()
        .skip(1)
        .take_while(|line| !line.starts_with('}'))
        .find_map(|line| {
            let collapsed: String = line.split_whitespace().collect::<Vec<_>>().join(" ");
            collapsed.strip_prefix("value = ").map(str::to_string)
        })
        .unwrap_or_else(|| panic!("the `{name}` output has no value expression"))
}

/// One catalogue entry's body, comments stripped.
fn catalogue_entry(name: &str) -> String {
    let text = without_comments(&read(CATALOGUE));
    let opening = format!("    {name} = {{");
    let start = text
        .find(&opening)
        .unwrap_or_else(|| panic!("catalogue.tf has no `{name}` entry"));
    text[start + opening.len()..]
        .split("\n    }\n")
        .next()
        .expect("the entry closes")
        .to_string()
}

fn parse_cidr(text: &str) -> Option<(u32, u32)> {
    let (address, prefix) = text.split_once('/')?;
    let address: std::net::Ipv4Addr = address.parse().ok()?;
    let prefix: u32 = prefix.parse().ok()?;
    if prefix > 32 {
        return None;
    }
    Some((u32::from(address), prefix))
}

/// One YAML document under `infrastructure/gitops`, read as its non-comment
/// lines.
///
/// `gitops.rs` carries a reader for the manifest subset into `serde_json`;
/// it is private to that file, and this one needs five scalars per
/// document — `kind`, `metadata.name`, and three fixed-indent `spec` fields
/// — so they are read by line rather than by duplicating it. The shape read
/// is the one every manifest under `envs/` has: `kind:` and `metadata:` at
/// column zero, `  name:` two in under `metadata:`. A document outside that
/// shape reads as one with no kind and no name, and the premise assertions
/// (an API `RunService` in every environment that has an `api.yaml`) catch
/// the reader going blind rather than letting it pass over nothing.
struct Document {
    path: String,
    kind: String,
    name: String,
    lines: Vec<String>,
}

impl Document {
    /// `kind` and name together, for messages.
    fn describe(&self) -> String {
        format!("{} `{}` in {}", self.kind, self.name, self.path)
    }

    /// The value of `key:` at exactly `indent` spaces, quotes stripped.
    fn field(&self, indent: usize, key: &str) -> Option<String> {
        let prefix = format!("{}{key}: ", " ".repeat(indent));
        self.lines.iter().find_map(|line| {
            line.strip_prefix(&prefix).map(|value| {
                value
                    .trim()
                    .trim_matches(|c| c == '"' || c == '\'')
                    .to_string()
            })
        })
    }

    /// The `name` under an `IAMPolicyMember`'s `spec.resourceRef`: the
    /// service the grant is on.
    fn resource_ref_name(&self) -> Option<String> {
        self.lines
            .iter()
            .skip_while(|line| line.as_str() != "  resourceRef:")
            .find_map(|line| line.strip_prefix("    name: "))
            .map(|value| value.trim().to_string())
    }
}

/// The `  name:` directly under a column-zero `metadata:`.
fn metadata_name(lines: &[String]) -> String {
    let mut in_metadata = false;
    for line in lines {
        if line == "metadata:" {
            in_metadata = true;
            continue;
        }
        if in_metadata {
            if let Some(name) = line.strip_prefix("  name: ") {
                return name.trim().to_string();
            }
            if !line.is_empty() && !line.starts_with(' ') {
                in_metadata = false;
            }
        }
    }
    String::new()
}

/// Every YAML document under a directory, split on `---`, comment lines
/// dropped.
fn documents_under(relative: &str) -> Vec<Document> {
    let root = repository_root();
    let mut found = Vec::new();
    for extension in ["yaml", "yml"] {
        for path in files_with_extension(relative, extension) {
            let display = path
                .strip_prefix(&root)
                .unwrap_or(&path)
                .display()
                .to_string();
            let source = std::fs::read_to_string(&path)
                .unwrap_or_else(|error| panic!("cannot read {display}: {error}"));
            for chunk in source.split("\n---") {
                let lines: Vec<String> = chunk
                    .lines()
                    .filter(|line| !line.trim_start().starts_with('#'))
                    .map(str::to_string)
                    .collect();
                let kind = lines
                    .iter()
                    .find_map(|line| line.strip_prefix("kind: "))
                    .map(|value| value.trim().to_string())
                    .unwrap_or_default();
                let name = metadata_name(&lines);
                found.push(Document {
                    path: display.clone(),
                    kind,
                    name,
                    lines,
                });
            }
        }
    }
    found
}

/// Every non-comment line under a directory that names `principal` as a
/// whole token, as `path:line: text`.
///
/// A token, not a substring: `allUsers` is a suffix of nothing here today,
/// but `contains` on a principal is exactly the check that has already
/// passed a mutation in this repository, and the delimiter costs one line.
fn lines_naming_principal(relative: &str, principal: &str) -> Vec<String> {
    let root = repository_root();
    let mut found = Vec::new();
    for extension in ["yaml", "yml"] {
        for path in files_with_extension(relative, extension) {
            let display = path
                .strip_prefix(&root)
                .unwrap_or(&path)
                .display()
                .to_string();
            let source = std::fs::read_to_string(&path)
                .unwrap_or_else(|error| panic!("cannot read {display}: {error}"));
            for (index, line) in source.lines().enumerate() {
                if line.trim_start().starts_with('#') {
                    continue;
                }
                if line
                    .split(|c: char| !c.is_ascii_alphanumeric())
                    .any(|token| token == principal)
                {
                    found.push(format!("{display}:{}: {}", index + 1, line.trim()));
                }
            }
        }
    }
    found
}

/// The environments under `envs/` that carry an `api.yaml`, which must be
/// at least one: a test that loops over none asserts nothing.
fn environments_with_an_api() -> Vec<String> {
    let envs = repository_root().join(ENVS);
    assert!(
        envs.is_dir(),
        "{ENVS} does not exist; ADR 0036 decision 4 puts one directory per environment there"
    );
    let mut found: Vec<String> = std::fs::read_dir(&envs)
        .expect("readable")
        .flatten()
        .filter(|entry| entry.path().join("api.yaml").is_file())
        .map(|entry| entry.file_name().to_string_lossy().to_string())
        .collect();
    found.sort();
    assert!(
        !found.is_empty(),
        "no directory under {ENVS} carries an api.yaml; ADR 0036 moved the API's service there \
         and every assertion below would be skipped"
    );
    found
}

/// One environment's tfvars, comments stripped.
fn tfvars_of(environment: &str) -> String {
    without_comments(&read(&format!(
        "infrastructure/environments/{environment}/terraform.tfvars"
    )))
}

// ---------------------------------------------------------------------------
// The properties
// ---------------------------------------------------------------------------

#[test]
fn the_subnet_terraform_creates_for_the_console_is_the_one_the_script_attaches_to() {
    let tfvars = read(TFVARS);
    let created = tfvar(&tfvars, "console_egress_cidr")
        .expect("dev tfvars must set console_egress_cidr; ADR 0018 is what created it");
    let (_, prefix) = parse_cidr(&created)
        .unwrap_or_else(|| panic!("console_egress_cidr in {TFVARS} is not a CIDR: {created:?}"));
    // A /26 is the smallest direct VPC egress accepts; anything smaller is
    // an apply-time failure written into a committed file.
    assert!(
        prefix <= 26,
        "the console subnet {created} is smaller than the /26 Cloud Run requires"
    );

    // The module names the subnet with the environment prefix, and the
    // script attaches the console to that name. Two copies, reconciled here.
    let network = without_comments(&read(NETWORK_MODULE));
    assert!(
        network.contains("name    = \"qip-${var.environment}-console-egress\""),
        "the network module no longer names the console's subnet qip-<env>-console-egress"
    );
    let script = read(DEPLOY_SCRIPT);
    assert!(
        script.contains("qip-dev-console-egress"),
        "{DEPLOY_SCRIPT} attaches the console to a subnet other than the one Terraform creates"
    );
    assert!(
        script.contains("console_egress_cidr") && script.contains("terraform.tfvars"),
        "{DEPLOY_SCRIPT} no longer reads the console subnet from {TFVARS}"
    );
}

#[test]
fn the_console_reaches_the_api_as_a_named_invoker_and_nothing_else_may() {
    // The whole access decision on this route. A Cloud Run service with
    // internal ingress and no invoker is reachable by nobody; one with
    // `allUsers` is reachable by the internet through any VPC path. The API
    // names exactly the console's identity.
    let api = catalogue_entry("api");
    assert!(
        api.contains("module.secrets.console_service_account_email"),
        "the API's invokers do not name the console's identity, so the portal gets 403 on every gateway call"
    );
    let invokers = api
        .lines()
        .skip_while(|line| !line.trim_start().starts_with("invokers"))
        .take_while(|line| !line.trim().starts_with("env"))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        invokers.contains("serviceAccount:"),
        "the API's invoker is not a service account: {invokers}"
    );

    // The brains name no invoker at all: nothing calls them over HTTP.
    for name in ["fastbrain", "deepbrain"] {
        let entry = catalogue_entry(name);
        assert!(
            entry.contains("invokers     = []") || entry.contains("invokers      = []"),
            "{name} names an invoker; nothing calls the brains over HTTP and an invoker is a route in"
        );
    }

    // The catalogue is what a reviewer reads; the grant that exists is the
    // `IAMPolicyMember` in each environment's `invokers.yaml`, since ADR
    // 0036 decision 5 released `_iam_member.invokers` from the module. So
    // the same decision is read again where it is applied, per environment:
    // exactly one grant on the API, `roles/run.invoker`, to the console's
    // own account — and only where the tfvars create that account, because
    // `console_enabled = var.console_egress_cidr != null` in the root, and a
    // grant to an identity that does not exist is one Config Connector
    // cannot apply. An environment with no console carries no grant on the
    // API, so the API there is reachable by nobody, which is the honest
    // state rather than a placeholder principal.
    //
    // What used to refuse the two principals that turn the URL into the
    // route in — `allAuthenticatedUsers` outright, `allUsers` outside the
    // open-anonymous posture — was a precondition on the service resource,
    // and left with it. The refusal is now a read of every manifest: the
    // manifests are what is applied, and a principal that is not in them is
    // not on any service.
    let environments = environments_with_an_api();
    let mut grants_checked = 0usize;
    let mut portal_grants_checked = 0usize;
    for environment in &environments {
        let tfvars = tfvars_of(environment);
        let project = tfvar(&tfvars, "project_id")
            .unwrap_or_else(|| panic!("{environment}'s tfvars set no project_id"));
        let console_enabled = tfvar(&tfvars, "console_egress_cidr").is_some();
        let api = format!("qip-{environment}-api");
        let openobserve = format!("qip-{environment}-openobserve");
        let portal = format!("qip-{environment}-portal");
        let expected_member =
            format!("serviceAccount:qip-{environment}-console@{project}.iam.gserviceaccount.com");
        // IAP forwards as its own service agent, whose address Google derives
        // from the project *number*. Built here from the tfvars rather than
        // written out, because an account identifier is not a thing this test
        // should be the second place for, and because a literal would be
        // right for dev and silently wrong for every other environment.
        let iap_agent = tfvar(&tfvars_of(environment), "project_number").map(|number| {
            format!("serviceAccount:service-{number}@gcp-sa-iap.iam.gserviceaccount.com")
        });
        let documents = documents_under(&format!("{ENVS}/{environment}"));
        let release_verify_member = format!(
            "serviceAccount:qip-{environment}-release-verify@{project}.iam.gserviceaccount.com"
        );
        let mut on_api = Vec::new();
        let mut on_portal = Vec::new();
        for document in &documents {
            if !document.kind.starts_with("IAM") {
                continue;
            }
            // One shape only. An authoritative `IAMPolicy` carries a
            // `bindings` list this reader does not walk, and a grant it
            // could not see is a grant this test would call absent.
            assert_eq!(
                document.kind,
                "IAMPolicyMember",
                "{} is an IAM grant in a shape this test does not read; write it as an \
                 IAMPolicyMember so who may call what is one line per grant",
                document.describe()
            );
            let target = document.resource_ref_name().unwrap_or_else(|| {
                panic!("{} names no spec.resourceRef.name", document.describe())
            });
            if target == api {
                // The release-standing check's own account (decision 33.413,
                // `release-verify.tf`) is the one other caller, named exactly;
                // its role and its sole presence are held by
                // `release_verify_identity`. It is kept out of `on_api` here so
                // the console's "exactly one" below stays an equality about the
                // console and does not become "any two".
                if document.field(2, "member").as_deref() == Some(release_verify_member.as_str()) {
                    continue;
                }
                on_api.push(document);
            } else if target == portal {
                on_portal.push(document);
            } else if target == openobserve {
                // OpenObserve's grants are ADR 0033's named principals, and
                // none is named today. `infrastructure.rs`'s
                // `the_openobserve_posture_module_is_instantiated_and_its_invokers_are_the_manifests`
                // holds them to `module.openobserve_access`'s member set, and
                // `gitops.rs`'s
                // `openobserve_is_deployed_at_the_reviewed_digest_on_ephemeral_storage_and_answers_no_anonymous_caller`
                // refuses an anonymous principal in any manifest under
                // {ENVS}. Not asserted twice here.
            } else {
                // The brains, or anything else: nothing calls them over HTTP,
                // and a grant on one is a route in that the catalogue's
                // `invokers = []` says does not exist.
                panic!(
                    "{} grants {} on `{target}`, which is not the API; the brains take no \
                     invoker (catalogue.tf: `invokers = []`) and nothing else under {ENVS}/\
                     {environment} may be called",
                    document.describe(),
                    document.field(2, "role").unwrap_or_default()
                );
            }
        }
        if console_enabled {
            assert_eq!(
                on_api.len(),
                1,
                "{environment} creates a console identity (console_egress_cidr is set) and its \
                 invokers.yaml carries {} grant(s) on {api}; exactly one, to the console, is the \
                 route the portal has — none is a 403 on every gateway call, two is a second \
                 caller",
                on_api.len()
            );
            let grant = on_api[0];
            assert_eq!(
                grant.field(2, "role").as_deref(),
                Some("roles/run.invoker"),
                "{} grants a role other than roles/run.invoker on the API",
                grant.describe()
            );
            assert_eq!(
                grant.field(2, "member").as_deref(),
                Some(expected_member.as_str()),
                "{} names a principal other than the console's own account; the API's invoker \
                 is exactly `{expected_member}`",
                grant.describe()
            );
            grants_checked += 1;

            // The portal's own grant, where a portal is declared at all.
            //
            // Exactly one, `roles/run.invoker`, to Identity-Aware Proxy's
            // service agent — because IAP forwards as itself and the service
            // requires authentication. `allUsers` here is the failure this
            // asserts against by name: it would make the console's `run.app`
            // URL anonymously callable and turn IAP into a door with an open
            // side entrance. The other direction matters too, and is why this
            // is an equality rather than a "does not contain allUsers": with
            // no grant at all, IAP authenticates the caller correctly and the
            // backend answers 403, which reads as an access-list problem and
            // is not one.
            if !on_portal.is_empty() {
                assert_eq!(
                    on_portal.len(),
                    1,
                    "{environment}'s invokers.yaml carries {} grant(s) on {portal}; exactly \
                     one, to IAP's service agent, is what a service behind IAP needs",
                    on_portal.len()
                );
                let grant = on_portal[0];
                assert_eq!(
                    grant.field(2, "role").as_deref(),
                    Some("roles/run.invoker"),
                    "{} grants a role other than roles/run.invoker on the portal",
                    grant.describe()
                );
                let agent = iap_agent.as_deref().unwrap_or_else(|| {
                    panic!(
                        "{environment}'s tfvars set no project_number, so IAP's service agent \
                         cannot be derived and this grant cannot be checked against anything"
                    )
                });
                assert_eq!(
                    grant.field(2, "member").as_deref(),
                    Some(agent),
                    "{} names a principal other than Identity-Aware Proxy's own service \
                     agent; the portal's one invoker is exactly `{agent}`, and `allUsers` \
                     would publish the console's run.app URL past the front door that is \
                     supposed to be the only way in",
                    grant.describe()
                );
                portal_grants_checked += 1;
            }
        } else {
            assert!(
                on_api.is_empty(),
                "{environment} sets no console_egress_cidr, so no console identity exists, yet \
                 {} grant(s) name {api}: {:?}",
                on_api.len(),
                on_api.iter().map(|d| d.describe()).collect::<Vec<_>>()
            );
        }
    }
    assert!(
        grants_checked >= 1,
        "no environment under {ENVS} enables the console, so the positive half of this test \
         — the grant that exists is the console's — was never checked"
    );
    assert!(
        portal_grants_checked >= 1,
        "no environment under {ENVS} carries an invoker grant on its portal, so the assertion \
         that the one principal is IAP's service agent — and not allUsers — was never checked \
         against anything"
    );

    // `allAuthenticatedUsers` has no exception anywhere: it is every Google
    // account on earth, and reads to a reviewer as if it were a restriction.
    // Over the whole of {GITOPS}, not only `envs/`, because a grant is a
    // grant wherever a manifest declares it.
    let all_authenticated = lines_naming_principal(GITOPS, "allAuthenticatedUsers");
    assert!(
        all_authenticated.is_empty(),
        "allAuthenticatedUsers is named under {GITOPS}; it has no exception on any service, \
         and the module refusal that used to catch it left with the service resource (ADR \
         0036):\n{}",
        all_authenticated.join("\n")
    );
    // `allUsers` outside `envs/` has nothing to be bound to; inside, the
    // gitops.rs test named above refuses it in every manifest, since ADR 0033
    // withdrew the one grant ADR 0030 made.
    let anonymous_outside_envs: Vec<String> = lines_naming_principal(GITOPS, "allUsers")
        .into_iter()
        .filter(|line| !line.starts_with(&format!("{ENVS}/")))
        .collect();
    assert!(
        anonymous_outside_envs.is_empty(),
        "allUsers is named under {GITOPS} outside {ENVS}, where no service exists to bind it to \
         and no record permits it:\n{}",
        anonymous_outside_envs.join("\n")
    );
}

#[test]
fn the_api_is_reachable_only_from_inside_the_vpc_and_its_address_is_a_terraform_output() {
    // The security argument of ADR 0018, restated for Cloud Run: without
    // internal ingress the API's own URL answers the internet, and `POST
    // /api/v1/kill-switch` acquires a public address.
    //
    // Read from `api.yaml` in every environment that has one, because that
    // is the resource that carries the posture since ADR 0036 decision 4;
    // the module this test used to read has no service resource to put an
    // ingress on, and `catalogue.tf` names no posture for the API at all.
    // Asserted as equality with the internal value, never as the absence of
    // `INGRESS_TRAFFIC_ALL`: a `RunService` with no `ingress` field at all
    // is one Cloud Run defaults to all traffic, so a deleted line is the
    // public address, not a safe omission.
    let environments = environments_with_an_api();
    for environment in &environments {
        let api = format!("qip-{environment}-api");
        let openobserve = format!("qip-{environment}-openobserve");
        let documents = documents_under(&format!("{ENVS}/{environment}"));
        let services: Vec<&Document> = documents
            .iter()
            .filter(|document| document.kind == "RunService")
            .collect();
        let api_service = services
            .iter()
            .find(|service| service.name == api)
            .unwrap_or_else(|| {
                panic!(
                    "{ENVS}/{environment}/api.yaml exists and no RunService named `{api}` was \
                     read out of {ENVS}/{environment}; the manifest has changed shape and this \
                     test is blind to it"
                )
            });
        let ingress = api_service.field(2, "ingress");
        assert_eq!(
            ingress.as_deref(),
            Some(INTERNAL_ONLY),
            "{} carries ingress {ingress:?}; anything but {INTERNAL_ONLY} — including no \
             `ingress` line, which Cloud Run reads as all traffic — puts the kill switch on a \
             public address",
            api_service.describe()
        );

        // The neighbours, so that the API's posture cannot be relaxed by
        // moving its route onto another service. `gitops.rs`'s
        // `every_run_service_holds_the_invariants_its_catalogue_entry_and_the_cloud_run_module_held`
        // pins each catalogue workload — the two brains included — to
        // internal ingress; this is the complement, over every RunService
        // the environment declares whatever it is named: OpenObserve admits a
        // load balancer and nothing else (ADR 0033), the portal carries the
        // pairing below, and no other service carries any posture but
        // internal.
        let portal = format!("qip-{environment}-portal");
        for service in &services {
            let ingress = service.field(2, "ingress");
            if service.name == openobserve {
                // ADR 0033's authenticated posture: the value
                // `modules/openobserve/main.tf` derives as
                // `run_service_ingress` when `access_posture` is
                // `authenticated`, which is its default and what
                // `module.openobserve_access` in catalogue.tf leaves it at.
                // This arm demanded `{ALL_TRAFFIC}` under ADR 0030 — the
                // anonymous posture — so the fix was the change that failed
                // it; it is inverted in place rather than removed, because
                // without it an OpenObserve RunService falls through to the
                // `{INTERNAL_ONLY}` arm below and fails for the wrong reason.
                assert_eq!(
                    ingress.as_deref(),
                    Some(LOAD_BALANCER_ONLY),
                    "{} carries ingress {ingress:?} rather than {LOAD_BALANCER_ONLY}, the value \
                     modules/openobserve derives for ADR 0033's authenticated posture. \
                     {ALL_TRAFFIC} leaves the run.app URL answering the internet around any \
                     proxy put in front of it, which is ADR 0030's anonymous posture and the \
                     one ADR 0033 ended",
                    service.describe()
                );
                continue;
            }
            if service.name == portal {
                // The console's exception, and since ADR 0095 it is a
                // **pairing** rather than one value: there are two IAP doors,
                // Google refuses both at once, and which one an environment
                // has is decided by whether its tfvars name a hostname.
                //
                //   * A hostname named — ADR 0094's load balancer, which only
                //     `{LOAD_BALANCER_ONLY}` admits. `{ALL_TRAFFIC}` there
                //     would leave the run.app URL answering past IAP.
                //   * No hostname — ADR 0095's IAP on the service itself,
                //     which needs `{ALL_TRAFFIC}`, because the run.app URL
                //     has to be reachable for IAP to gate it.
                //     `{LOAD_BALANCER_ONLY}` there is a console nobody can
                //     reach at all, since no load balancer exists to admit.
                //
                // `{INTERNAL_ONLY}` is wrong under either door and is not a
                // third case.
                //
                // The safety of `{ALL_TRAFFIC}` rests on the portal having no
                // `allUsers` invoker, which the block below this loop asserts
                // and `gitops.rs` asserts again beside the manifest.
                let hostname =
                    tfvar(&tfvars_of(environment), "gitops_portal_hostname").unwrap_or_default();
                let expected = if hostname.is_empty() {
                    ALL_TRAFFIC
                } else {
                    LOAD_BALANCER_ONLY
                };
                assert_eq!(
                    ingress.as_deref(),
                    Some(expected),
                    "{} is the console and carries ingress {ingress:?}; {environment}'s tfvars \
                     set gitops_portal_hostname to {hostname:?}, which selects {expected}. The \
                     hostname and the posture move together — a named hostname is the load \
                     balancer and no hostname is IAP on the service — and {INTERNAL_ONLY} is \
                     wrong under either",
                    service.describe()
                );
                continue;
            }
            assert_eq!(
                ingress.as_deref(),
                Some(INTERNAL_ONLY),
                "{} carries ingress {ingress:?}; only `{portal}` may be reached from the \
                 internet, behind IAP (ADR 0094, ADR 0095), `{openobserve}` admits a load \
                 balancer and nothing else (ADR 0033), and every other service under \
                 {ENVS}/{environment} is {INTERNAL_ONLY}",
                service.describe()
            );
        }
    }

    // The address the console dials is the API's URL as Terraform reports
    // it, never a literal. A copy in a script is the copy nobody thinks to
    // change, because it is the only one that is not configuration. Since
    // ADR 0036 the module computes the URL from the project number rather
    // than reading it back from a service it no longer owns; the output is
    // still the module's, and still the API's.
    assert_eq!(
        output_value("api_internal_base_url"),
        "module.cloud_run[\"api\"].uri",
        "the api_internal_base_url output no longer derives from the API's own Cloud Run URL"
    );
}

#[test]
fn the_deploy_script_derives_the_api_address_rather_than_restating_it() {
    let script = read(DEPLOY_SCRIPT);
    let tfvars = without_comments(&read(TFVARS));

    // The premise: the script does configure the console's upstream at all.
    assert!(
        script.contains("QIP_API_BASE_URL"),
        "{DEPLOY_SCRIPT} sets no QIP_API_BASE_URL, so the console it deploys has no \
         platform to read and answers 500 on every gateway call."
    );

    // No literal. Neither an address nor a run.app hostname belongs in the
    // script; both are facts Terraform owns.
    for line in script.lines() {
        if line.contains("QIP_API_BASE_URL=") {
            assert!(
                !line.contains("run.app") && !line.contains("://10."),
                "{DEPLOY_SCRIPT} restates the API's address in `{}`",
                line.trim()
            );
        }
    }

    // And whatever the script derives the address from actually exists.
    // Under the GKE runtime it read `api_internal_address` from the tfvars;
    // that key is gone with the load balancer it reserved an address for, and
    // a script reading a key that no longer exists deploys a console with an
    // empty upstream and exits with the message this test's premise names.
    // The address is now the `api_internal_base_url` Terraform output.
    let reads_a_tfvars_key = script
        .lines()
        .filter_map(|line| line.split("$(tfvar ").nth(1))
        .filter_map(|rest| rest.split(')').next())
        .map(str::trim)
        .filter(|key| key.contains("api"))
        .collect::<Vec<_>>();
    for key in &reads_a_tfvars_key {
        assert!(
            tfvar(&tfvars, key).is_some(),
            "{DEPLOY_SCRIPT} derives the API's address from the tfvars key `{key}`, which {TFVARS} \
             no longer sets. Read `terraform output -raw api_internal_base_url` instead: the \
             API is a Cloud Run service now and its URL is Terraform's to report."
        );
    }
    assert!(
        script.contains("api_internal_base_url") || !reads_a_tfvars_key.is_empty(),
        "{DEPLOY_SCRIPT} neither reads the api_internal_base_url output nor a tfvars key, so \
         where the console's upstream comes from is a mystery this test cannot check"
    );
}

// ---------------------------------------------------------------------------
// Warm-to-warm calls are IAM-authenticated invocations (ADR 0112)
// ---------------------------------------------------------------------------

/// The `env:` entries of a RunService document as `(name, value)`, read from
/// consecutive `- name:` / `value:` lines.
fn run_service_env(lines: &[String]) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut pending: Option<String> = None;
    for line in lines {
        let trimmed = line.trim();
        if let Some(name) = trimmed.strip_prefix("- name: ") {
            pending = Some(name.trim().to_string());
        } else if let (Some(name), Some(value)) =
            (pending.as_ref(), trimmed.strip_prefix("value: "))
        {
            found.push((
                name.clone(),
                value.trim().trim_matches(['\'', '"']).to_string(),
            ));
            pending = None;
        }
    }
    found
}

/// Each Cloud Run service one RunService document dials, as the dialled
/// service's name: an environment value that is a `run.app` URL of the
/// form `https://qip-<env>-<service>-<number>.<region>.run.app`.
fn services_dialled(environment: &str, env: &[(String, String)]) -> Vec<String> {
    let prefix = format!("https://qip-{environment}-");
    env.iter()
        .filter_map(|(_, value)| value.strip_prefix(&prefix))
        .filter(|rest| rest.contains(".run.app"))
        .filter_map(|rest| rest.split('-').next())
        .map(str::to_string)
        .collect()
}

#[test]
fn every_cloud_run_service_that_dials_another_is_a_named_invoker_and_mints_a_token_for_that_audience()
 {
    // R12-GCP-8055 and R12-GCP-8119. The blueprint's "mTLS between warm
    // services" is reinterpreted by ADR 0112 as IAM-authenticated invocation:
    // Cloud Run's front end validates a Google identity token whose audience
    // is the dialled service's URL, for a principal holding
    // `roles/run.invoker`. Three things must agree and any one drifting fails
    // quietly as a 403 that reads like a missing grant: the caller's
    // service account is an invoker of the target, the caller dials the
    // target's own URL, and the caller is told to mint its token for that
    // same URL. Until 2026-10-18 the portal's manifest carried the first two
    // and not the third, so the console sent no identity token at all.
    let mut callers = 0usize;
    for environment in environments_with_an_api() {
        let tfvars = tfvars_of(&environment);
        let number = tfvar(&tfvars, "project_number")
            .unwrap_or_else(|| panic!("{environment}'s tfvars name no project_number"));
        let region = tfvar(&tfvars, "region")
            .unwrap_or_else(|| panic!("{environment}'s tfvars name no region"));
        let directory = format!("{ENVS}/{environment}");
        let documents = documents_under(&directory);
        let invokers: Vec<(String, String)> = documents
            .iter()
            .filter(|document| document.kind == "IAMPolicyMember")
            .filter_map(|document| {
                let member = document
                    .lines
                    .iter()
                    .find_map(|line| line.trim().strip_prefix("member: ").map(str::to_string))?;
                let target = document
                    .lines
                    .iter()
                    .skip_while(|line| line.trim() != "resourceRef:")
                    .find_map(|line| line.trim().strip_prefix("name: ").map(str::to_string))?;
                Some((member, target))
            })
            .collect();
        for document in documents.iter().filter(|d| d.kind == "RunService") {
            let env = run_service_env(&document.lines);
            for target in services_dialled(&environment, &env) {
                callers += 1;
                let account = document
                    .lines
                    .iter()
                    .skip_while(|line| line.trim() != "serviceAccountRef:")
                    .find_map(|line| line.trim().strip_prefix("external: ").map(str::to_string))
                    .unwrap_or_else(|| {
                        panic!("{} dials {target} with no service account", document.name)
                    });
                let url = format!("https://qip-{environment}-{target}-{number}.{region}.run.app");
                let audiences: Vec<&String> = env
                    .iter()
                    .filter(|(name, _)| name == "QIP_API_AUDIENCE")
                    .map(|(_, value)| value)
                    .collect();
                assert_eq!(
                    audiences,
                    vec![&url],
                    "the console must mint its identity token for the audience it dials"
                );
                assert!(
                    invokers.contains(&(
                        format!("serviceAccount:{account}"),
                        format!("qip-{environment}-{target}")
                    )),
                    "a service dials {target} without being its named invoker in {directory}"
                );
            }
        }
    }
    assert!(
        callers > 0,
        "no Cloud Run service dials another, so the test asserts nothing"
    );
}
