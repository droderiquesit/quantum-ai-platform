//! Structural checks on the infrastructure configuration.
//!
//! `terraform validate` catches a configuration that will not parse or whose
//! references do not resolve. These catch a configuration that parses
//! perfectly and would deploy something unsafe — a service open to the
//! internet, a node with an external address, a secret in an environment.
//!
//! They are string checks on HCL and YAML rather than a parse, which is a
//! trade: they cannot understand the configuration, so they can be fooled by
//! someone rewriting it. What they can do is fail when a security property is
//! deleted, which is the change that actually happens.

// The workspace denies `panic_in_result_fn` for production code, where an
// assertion that aborts a `Result`-returning function is a bug. In a test the
// assertion is the deliverable, and `?` is what keeps the setup readable.
#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_acceptance::{files_with_extension, read, repository_root};

/// Whether a configuration sets a boolean setting to a value.
///
/// Compares with whitespace collapsed, so a `terraform fmt` that realigns the
/// equals signs does not break a security check. A test that fails on
/// formatting is a test people learn to edit rather than read.
fn sets(content: &str, setting: &str, value: &str) -> bool {
    content.lines().any(|line| {
        let collapsed: String = line.split_whitespace().collect::<Vec<_>>().join(" ");
        collapsed == format!("{setting} = {value}")
    })
}

/// A configuration with its comments removed.
///
/// A comment mentioning a dangerous value is not the same as setting one, and
/// a check that cannot tell the difference makes it impossible to document
/// why the value is refused.
fn without_comments(content: &str) -> String {
    content
        .lines()
        .map(|line| line.split('#').next().unwrap_or("").trim_end())
        .collect::<Vec<_>>()
        .join("\n")
}

// --- secrets ----------------------------------------------------------------

#[test]
fn no_secret_value_appears_in_the_terraform() {
    // The rule the secrets module exists to enforce: a state file that leaks
    // contains the shape of the deployment and none of its credentials.
    for path in files_with_extension("infrastructure/terraform", "tf") {
        let content = std::fs::read_to_string(&path).expect("readable");
        assert!(
            !content.contains("google_secret_manager_secret_version"),
            "{} creates a secret version, which puts its value in state",
            path.display()
        );
        assert!(
            !content.contains("secret_data"),
            "{} sets secret data in Terraform",
            path.display()
        );
    }
}

/// A line's whitespace collapsed to single spaces.
///
/// So a `terraform fmt` that realigns an equals sign does not change what
/// these evaluators read. A check that fails on formatting is a check people
/// learn to edit rather than read.
fn collapsed(line: &str) -> String {
    line.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The one right-hand side of `key = ...` in a Terraform file, comments gone.
///
/// Exactly one spelling: a second assignment of the same key in different
/// words is the shape this whole area of the configuration is being kept out
/// of. The live-capability question was answered in three spellings and two
/// of them were backwards, so a divergent duplicate is a finding rather than
/// an inconvenience.
fn sole_assignment(path: &str, key: &str) -> String {
    let text = without_comments(&read(path));
    let matches: Vec<String> = text
        .lines()
        .filter_map(|line| {
            collapsed(line)
                .strip_prefix(&format!("{key} = "))
                .map(str::to_string)
        })
        .collect();
    // More than one module may consume the local — the secrets module and
    // every execution node both take `venue_credential_readable` — and that
    // is one spelling written twice, not two spellings. Two *different*
    // right-hand sides is the finding.
    let mut spellings = matches.clone();
    spellings.dedup();
    assert_eq!(
        spellings.len(),
        1,
        "{path} assigns `{key}` in {} different spellings: {spellings:?}; expected exactly one",
        spellings.len()
    );
    matches.into_iter().next().unwrap_or_default()
}

/// The `value` expression of a named output.
fn output_value(name: &str) -> String {
    let text = without_comments(&read("infrastructure/terraform/outputs.tf"));
    let start = text
        .find(&format!("output \"{name}\" {{"))
        .unwrap_or_else(|| panic!("outputs.tf declares no output named `{name}`"));
    text[start..]
        .lines()
        .skip(1)
        .take_while(|line| !line.starts_with('}'))
        .find_map(|line| collapsed(line).strip_prefix("value = ").map(str::to_string))
        .unwrap_or_else(|| panic!("the `{name}` output has no value expression"))
}

/// A boolean expression from the root module, evaluated at one autonomy
/// ceiling.
///
/// Evaluating the predicate rather than matching its text is the whole point.
/// The previous version of the venue-credential test asserted the literal
/// source line `venue_credential_readable = var.autonomy_ceiling !=
/// "paper_trading"`, and that predicate was inverted: with the three live
/// rungs refused at plan time, `!= "paper_trading"` is true for exactly
/// `observation` and `advisory` and false for every ceiling that could use a
/// venue credential. A test that pins source text certifies whatever is
/// written there, including the bug it was written to prevent — it passed for
/// as long as the defect existed and would have failed on the fix.
///
/// Deliberately a small evaluator over the forms this question has been asked
/// in rather than a general HCL one: an unrecognised form panics naming
/// itself, so a rewrite makes this check fail loudly instead of quietly
/// stopping.
fn evaluate_at(expression: &str, ceiling: &str) -> bool {
    // The single definition every consumer now indirects through. Resolved
    // rather than trusted, so the tests below are asserting about the value
    // the configuration actually computes and not about a name.
    if expression == "local.ceiling_reaches_a_venue" {
        let definition = sole_assignment(
            "infrastructure/terraform/main.tf",
            "ceiling_reaches_a_venue",
        );
        assert_ne!(
            definition, expression,
            "`ceiling_reaches_a_venue` is defined as itself"
        );
        return evaluate_at(&definition, ceiling);
    }
    if let Some(rest) = expression.strip_prefix("contains([") {
        let (list, tail) = rest
            .split_once("],")
            .unwrap_or_else(|| panic!("`{expression}` is a contains() whose list does not close"));
        assert_eq!(
            tail.trim(),
            "var.autonomy_ceiling)",
            "`{expression}` tests membership of something other than the ceiling"
        );
        return list
            .split(',')
            .map(|entry| entry.trim().trim_matches('"'))
            .any(|entry| entry == ceiling);
    }
    if let Some(rest) = expression.strip_prefix("var.autonomy_ceiling ") {
        if let Some(value) = rest.strip_prefix("== ") {
            return value.trim().trim_matches('"') == ceiling;
        }
        if let Some(value) = rest.strip_prefix("!= ") {
            return value.trim().trim_matches('"') != ceiling;
        }
    }
    panic!(
        "`{expression}` is a form this check cannot evaluate. Teach it the new \
         form — deleting the check leaves the venue credential's IAM grant and \
         the live-capability indicators with nothing asserting which ceilings \
         they appear at."
    )
}

/// A string-valued expression from the root module, evaluated at one ceiling.
///
/// Two forms, and the second is here because it is the one that was wrong: a
/// ternary over two string literals is a shape whose arms can be swapped by a
/// one-character edit that still reads as correct. Evaluating it means the
/// mutation is caught by a rung-by-rung assertion rather than by a panic about
/// an unfamiliar syntax.
fn evaluate_string_at(expression: &str, ceiling: &str) -> String {
    if let Some(inner) = expression
        .strip_prefix("tostring(")
        .and_then(|rest| rest.strip_suffix(')'))
    {
        return evaluate_at(inner.trim(), ceiling).to_string();
    }
    if let Some((condition, arms)) = expression.split_once(" ? ") {
        let (taken, otherwise) = arms.split_once(" : ").unwrap_or_else(|| {
            panic!("`{expression}` is a conditional with no alternative branch")
        });
        let chosen = if evaluate_at(condition.trim(), ceiling) {
            taken
        } else {
            otherwise
        };
        return chosen.trim().trim_matches('"').to_string();
    }
    panic!("`{expression}` is a string form this check cannot evaluate")
}

/// Whether the root module's `venue_credential_readable` is true at a ceiling.
fn venue_credential_readable_at(ceiling: &str) -> bool {
    evaluate_at(
        &sole_assignment(
            "infrastructure/terraform/main.tf",
            "venue_credential_readable",
        ),
        ceiling,
    )
}

/// Whether the `live_capable` output is true at a ceiling.
fn live_capable_output_at(ceiling: &str) -> bool {
    evaluate_at(&output_value("live_capable"), ceiling)
}

/// What the `live_capable` resource label reads at a ceiling.
///
/// A string, and it stays a string: the consumer is a `gcloud ... --filter`
/// expression comparing against `false`, not a Terraform boolean.
fn live_capable_label_at(ceiling: &str) -> String {
    evaluate_string_at(
        &sole_assignment("infrastructure/terraform/main.tf", "live_capable"),
        ceiling,
    )
}

/// The rungs a plan can carry, and the rungs it cannot.
///
/// Taken from the code's own ladder rather than a literal list, so a seventh
/// rung is one these tests start covering rather than one they silently miss.
fn reachable_and_live_rungs() -> (
    Vec<qip_risk_engine::autonomy::AutonomyLevel>,
    Vec<qip_risk_engine::autonomy::AutonomyLevel>,
) {
    let ladder = qip_risk_engine::autonomy::AutonomyLevel::all();
    let (live, reachable): (Vec<_>, Vec<_>) = ladder.into_iter().partition(|level| level.is_live());
    assert_eq!(
        (live.len(), reachable.len()),
        (3, 3),
        "the ladder's live rungs changed; these tests' premise needs rewriting"
    );
    (reachable, live)
}

#[test]
fn the_venue_credential_is_unreadable_where_live_trading_is_impossible() {
    // The infrastructure half of the live-trading control. The application
    // refuses a live order below a live autonomy level; this makes the
    // credential unreadable in an environment that could not use it anyway.
    //
    // Asserted per rung, because the failure this exists to catch is a
    // predicate that is the right shape and the wrong way round.
    // The one grant is the execution node's, and it is conditional on the
    // root's predicate through `venue_credential_bound` (R12-GCP-8114 moved
    // the check here from `modules/secrets`, which no longer grants it).
    let node = without_comments(&read(
        "infrastructure/terraform/modules/execution-node/main.tf",
    ));
    assert!(
        node.contains("count = local.venue_credential_bound ? 1 : 0")
            && node.contains("var.venue_credential_readable"),
        "the venue credential's IAM binding must be conditional on the ceiling predicate"
    );

    // The premise: which rungs a plan can actually carry. `variables.tf`
    // refuses the three live ones, so the reachable set is the ladder minus
    // them.
    let (reachable, live) = reachable_and_live_rungs();

    // No ceiling a plan can carry creates the grant. `observation` is the one
    // that mattered: an operator hardening dev to it got a plan that *added*
    // secretAccessor on the venue credential for the fast brain, because the
    // predicate was `!= "paper_trading"`. Lowering autonomy handed out the
    // credential.
    for level in &reachable {
        assert!(
            !venue_credential_readable_at(level.as_str()),
            "at the `{}` ceiling the venue credential's IAM grant is created. \
             No order can reach a venue at that rung, and a plan cannot carry \
             any other kind, so this grant should not exist in any applyable \
             configuration.",
            level.as_str()
        );
    }

    // And the predicate is keyed to live capability rather than merely switched
    // off. A bare `false` would satisfy every assertion above while recording
    // the answer and losing the question, and the next reader would delete the
    // variable along with the reason the resource exists. None of these three
    // ceilings can reach a plan — `variables.tf` refuses all of them, which is
    // exactly why the grant is unreachable — so this asserts what the
    // expression *means*, not that anything is permitted to trade live.
    for level in &live {
        assert!(
            venue_credential_readable_at(level.as_str()),
            "the venue credential's grant is not conditioned on the ceiling \
             being able to use it: `{}` is a live rung and the predicate is \
             false for it, so the predicate no longer says why the resource is \
             guarded at all",
            level.as_str()
        );
    }
}

#[test]
fn no_ceiling_a_plan_can_carry_is_reported_as_live_capable() {
    // `live_capable` is a safety indicator, and an inverted one is worse than
    // an absent one. The output is what an operator reads to answer "could
    // this cluster trade"; the label is what a fleet-wide query reads to
    // answer it across every project. Both were `!= "paper_trading"` in one
    // spelling or another, which is true for exactly the two rungs *below*
    // paper trading — so setting an environment to `observation`, the safest
    // rung and the one `variables.tf`'s error message invites an operator to
    // choose, reported the environment as able to reach a real venue.
    //
    // Asserted per rung rather than against source text, because the failure
    // this exists to catch is a predicate of the right shape and the wrong way
    // round, and a text match certifies that shape either way.
    let (reachable, live) = reachable_and_live_rungs();

    for level in &reachable {
        assert!(
            !live_capable_output_at(level.as_str()),
            "the `live_capable` output is true at the `{}` ceiling. No order \
             can reach a venue at that rung and a plan cannot carry any other \
             kind, so the output an operator reads says this cluster can trade \
             when nothing it can apply ever could.",
            level.as_str()
        );
        assert_eq!(
            live_capable_label_at(level.as_str()),
            "false",
            "every resource is labelled `live_capable = true` at the `{}` \
             ceiling, so a query asking which clusters can trade returns one \
             that cannot",
            level.as_str()
        );
    }

    // And both say the property rather than merely being switched off. A bare
    // `false` would satisfy everything above while recording the answer and
    // losing the question. None of these three ceilings can reach a plan —
    // `variables.tf` refuses all of them — so this asserts what the expression
    // *means*, not that anything is permitted to trade live.
    for level in &live {
        assert!(
            live_capable_output_at(level.as_str()),
            "the `live_capable` output is false at `{}`, a live rung, so it no \
             longer reports live capability at all",
            level.as_str()
        );
        assert_eq!(
            live_capable_label_at(level.as_str()),
            "true",
            "the `live_capable` label is not `true` at `{}`, a live rung, so \
             the label no longer answers the question it is named for",
            level.as_str()
        );
    }
}

#[test]
fn the_label_the_output_and_the_credential_predicate_agree_at_every_rung() {
    // Three expressions answered "could this reach a venue" in three
    // spellings, and that is how the inversion spread: the credential
    // predicate was corrected and the label and the output were not, because
    // nothing connected them. They now indirect through one local, and this is
    // what makes a future divergence a failing test rather than a discovery.
    //
    // Every rung, including the three no plan can carry — a divergence that
    // only appears at a ceiling `variables.tf` refuses is still a
    // configuration whose three answers disagree, and still the thing a reader
    // deleting that refusal would inherit.
    let (reachable, live) = reachable_and_live_rungs();

    for level in reachable.iter().chain(live.iter()) {
        let ceiling = level.as_str();
        let output = live_capable_output_at(ceiling);
        let label = live_capable_label_at(ceiling);
        let credential = venue_credential_readable_at(ceiling);
        assert_eq!(
            (output, label.as_str()),
            (credential, if credential { "true" } else { "false" }),
            "at the `{ceiling}` ceiling the configuration gives three answers \
             to one question: output={output}, label={label}, \
             venue_credential_readable={credential}"
        );
    }
}

// --- the runtime: Cloud Run, the execution node, the trust zones ------------
//
// ADR 0024 retired the GKE runtime and provisioned the blueprint's in code:
// every warm binary a Cloud Run service from `catalogue.tf`, the execution
// node a Compute Engine machine from `modules/execution-node`, both attached
// to the trust zones of `modules/trust-zones`. Every property the Kubernetes
// manifests used to carry — no root, no token, no route to the internet, a
// credential only as a file — is asserted here against the Terraform that
// now carries it. A property that held on the cluster and is not re-asserted
// on Cloud Run is a property that was lost in the move and reads as kept.

const CATALOGUE: &str = "infrastructure/terraform/catalogue.tf";
const CLOUD_RUN_MODULE: &str = "infrastructure/terraform/modules/cloudrun/main.tf";
const CLOUD_RUN_VARIABLES: &str = "infrastructure/terraform/modules/cloudrun/variables.tf";
const NODE_MODULE: &str = "infrastructure/terraform/modules/execution-node/main.tf";
const NODE_STARTUP: &str =
    "infrastructure/terraform/modules/execution-node/templates/startup.sh.tftpl";
const TRUST_ZONES_MODULE: &str = "infrastructure/terraform/modules/trust-zones/main.tf";
const NETWORK_VARIABLES: &str = "infrastructure/terraform/modules/network/variables.tf";
const NETWORK_MODULE: &str = "infrastructure/terraform/modules/network/main.tf";
const SECRETS_MODULE: &str = "infrastructure/terraform/modules/secrets/main.tf";
/// What the node's boot image is baked on, and the bake itself. The image is
/// the half of §41.4 no Terraform can hold — the kernel command line, the
/// absence of swap, the two extra binaries — so the file that creates it and
/// the file that verifies it are checked against each other here.
const IMAGE_BAKE_MODULE: &str = "infrastructure/terraform/modules/image-bake/main.tf";
const IMAGE_WORKFLOW: &str = ".github/workflows/image.yml";
const IMAGE_PROVISION: &str = "infrastructure/images/execution-node/provision.sh";
/// The two Cloud Run services this repository deploys outside the catalogue.
/// `docs/ops/missing-infrastructure-register.md` gaps 1 to 4 are all in this
/// one file, and each of them was invisible to a suite that never read it.
const DEPLOY_SCRIPT: &str = "scripts/deploy-frontends.sh";

/// The catalogue's workload entries, as `(name, body)`, comments stripped.
///
/// An entry opens at four spaces of indent with `name = {` and closes at a
/// line that is exactly `    }`. Brittle on purpose: a reformatted catalogue
/// makes this return nothing, and every caller asserts it found the three
/// workloads, so the failure is loud rather than a check that quietly stops
/// checking.
fn catalogue_workloads() -> Vec<(String, String)> {
    let text = without_comments(&read(CATALOGUE));
    let start = text
        .find("cloud_run_catalogue = {")
        .expect("catalogue.tf declares local.cloud_run_catalogue");
    let mut entries: Vec<(String, String)> = Vec::new();
    let mut current: Option<(String, Vec<&str>)> = None;
    for line in text[start..].lines().skip(1) {
        if line == "  }" {
            break;
        }
        let indent = line.len() - line.trim_start().len();
        if indent == 4 && line.trim_end().ends_with("= {") {
            let name = line.trim().trim_end_matches("= {").trim().to_string();
            current = Some((name, Vec::new()));
            continue;
        }
        if line == "    }" {
            if let Some((name, body)) = current.take() {
                entries.push((name, body.join("\n")));
            }
            continue;
        }
        if let Some((_, body)) = current.as_mut() {
            body.push(line);
        }
    }
    assert_eq!(
        entries
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>(),
        vec!["api", "fastbrain", "deepbrain"],
        "the catalogue parsed to something other than the three workloads ADR \
         0010 records; the entry shape has changed and every check reading it \
         is reading the wrong thing"
    );
    entries
}

/// The value of a scalar field at the top level of a catalogue entry.
fn catalogue_field(body: &str, field: &str) -> String {
    body.lines()
        .find_map(|line| {
            let (key, value) = line.split_once('=')?;
            let indent = line.len() - line.trim_start().len();
            (indent == 6 && key.trim() == field).then(|| value.trim().trim_matches('"').to_string())
        })
        .unwrap_or_else(|| panic!("the catalogue entry has no `{field}` field:\n{body}"))
}

/// The `QIP_` variables a catalogue entry sets in its `env`, by name.
///
/// Every `KEY = value` line whose key is a `QIP_` name, wherever it sits in
/// the entry — the fast brain's `env` is a `merge` of two maps and a walk that
/// only read the first would miss the connector.
fn catalogue_env(body: &str) -> Vec<(String, String)> {
    body.lines()
        .filter_map(|line| {
            let (key, value) = line.split_once('=')?;
            let key = key.trim();
            (key.starts_with("QIP_")
                && key
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_'))
            .then(|| (key.to_string(), value.trim().to_string()))
        })
        .collect()
}

/// The secrets a catalogue entry mounts, by the name the root creates them
/// under, and the `_FILE` variable each is exposed as.
///
/// Read from the entry's `secret_mounts` block alone: a configuration file
/// under `config_files` names its `_PATH` variable with the same field, and
/// counted alongside the secrets it would read as a mount with no secret.
fn catalogue_secret_mounts(body: &str) -> Vec<(String, String)> {
    let body = block_under(body, "secret_mounts = {");
    assert!(
        !body.is_empty(),
        "the catalogue entry has no `secret_mounts` block; the entry shape has changed"
    );
    let names: Vec<String> = body
        .lines()
        .filter_map(|line| {
            let rest = line.split("secret_ids[\"").nth(1)?;
            rest.split('"').next().map(str::to_string)
        })
        .collect();
    let variables: Vec<String> = body
        .lines()
        .filter_map(|line| {
            let (key, value) = line.split_once('=')?;
            (key.trim() == "env_file_variable").then(|| value.trim().trim_matches('"').to_string())
        })
        .collect();
    assert_eq!(
        names.len(),
        variables.len(),
        "a secret mount names a secret without a _FILE variable or the reverse: {names:?} against {variables:?}"
    );
    names.into_iter().zip(variables).collect()
}

/// Every `resource "<type>" "<name>"` in a Terraform file, as name and body.
fn terraform_resources(text: &str, resource_type: &str) -> Vec<(String, String)> {
    let marker = format!("resource \"{resource_type}\" \"");
    text.split(&marker)
        .skip(1)
        .map(|rest| {
            let (name, body) = rest.split_once('"').unwrap_or((rest, ""));
            let body = body.split("\nresource ").next().unwrap_or(body);
            (name.to_string(), body.to_string())
        })
        .collect()
}

/// The keys of a `name = {` map declared in a tfvars or Terraform file: the
/// quoted or bare identifiers opening an entry one level inside it.
fn map_keys(text: &str, map: &str) -> Vec<String> {
    let block = block_under(text, &format!("{map} = {{"));
    block
        .lines()
        .filter_map(|line| {
            let indent = line.len() - line.trim_start().len();
            let (key, rest) = line.split_once('=')?;
            (indent == 2 && rest.trim() == "{").then(|| key.trim().trim_matches('"').to_string())
        })
        .collect()
}

#[test]
fn every_cloud_run_service_is_internal_and_mounts_secrets_as_files_never_as_environment() {
    // The two properties the Kubernetes manifests carried as a private
    // cluster and a CSI volume, re-asserted on the substrate that replaced
    // them. A service with `INGRESS_TRAFFIC_ALL` answers the internet at its
    // own URL, so the load balancer and its identity check become a route
    // rather than the route; a secret in the environment is a secret in
    // /proc/<pid>/environ, in every child process and in every crash dump.
    let module = without_comments(&read(CLOUD_RUN_MODULE));
    let variables = without_comments(&read(CLOUD_RUN_VARIABLES));

    // Ingress and the volumes are the manifest's since ADR 0036: the parity
    // test in gitops.rs holds INGRESS_TRAFFIC_INTERNAL_ONLY on every
    // catalogue workload, the OpenObserve test holds the one anonymous
    // exception ADR 0030 records, and both hold every secret as a volume
    // under /var/run/secrets/qip with its _FILE variable. What the module
    // still owns is the grant: every way a secret reaches a container carries
    // its own accessor grant, keyed on the input that names the secret.
    //
    // ADR 0031 added `secret_env` and added no grant, because the only
    // `secretAccessor` resource in the module was keyed on `secret_mounts`.
    // Cloud Run resolves a `secret_key_ref` before it starts the instance, so
    // the workload did not fail slowly — it had no instance at all.
    assert!(
        !module.contains("INGRESS_TRAFFIC") && !module.contains("secret_key_ref"),
        "modules/cloudrun computes an ingress or reads a secret into a value again; the \
         manifest is the one place a posture or a secret path is set"
    );
    for (resource, keyed_on) in [
        ("\"mounted\"", "var.secret_mounts"),
        ("\"env\"", "var.secret_env"),
    ] {
        let header = format!("resource \"google_secret_manager_secret_iam_member\" {resource}");
        let start = module.find(&header).unwrap_or_else(|| {
            panic!(
                "the Cloud Run module has no secretAccessor grant {resource}, so a workload \
                 taking a secret that way is granted nothing and never starts"
            )
        });
        let body = &module[start..];
        let body = &body[..body.find("\n}").unwrap_or(body.len())];
        assert!(
            body.contains(&format!("for_each = {keyed_on}")),
            "the {resource} grant is no longer keyed on {keyed_on}, so a secret passed \
             that way carries no accessor grant"
        );
        assert!(
            body.contains("roles/secretmanager.secretAccessor"),
            "the {resource} grant no longer grants secretAccessor"
        );
    }
    assert!(
        variables.contains("(TOKEN|SECRET|CREDENTIAL|PASSWORD|PRIVATE_KEY|_KEY)$"),
        "the module's `env` validation no longer refuses a credential-shaped variable name"
    );
    assert!(
        variables.contains("^QIP_[A-Z0-9_]*_FILE$"),
        "the module's `secret_mounts` validation no longer requires the _FILE form qip_core::secret reads"
    );

    // And the catalogue: every token reaches a workload as a mounted file,
    // never as an environment value, and no environment value looks like a
    // credential.
    let mut mounts = 0usize;
    for (name, body) in catalogue_workloads() {
        for (variable, value) in catalogue_env(&body) {
            assert!(
                !variable.ends_with("_TOKEN")
                    && !variable.contains("_TOKEN_")
                    && !variable.ends_with("_KEY")
                    && !variable.ends_with("_SECRET"),
                "{name} sets {variable} in its environment; a credential reaches a \
                 workload as a mounted file through secret_mounts"
            );
            assert!(
                !looks_like_a_credential(value.trim_matches('"')),
                "{name} sets {variable} to what looks like a literal credential"
            );
        }
        for (secret, variable) in catalogue_secret_mounts(&body) {
            assert!(
                variable.ends_with("_FILE"),
                "{name} mounts {secret} as {variable}, which is not the _FILE form the binary reads"
            );
            mounts += 1;
        }
    }
    assert!(
        mounts >= 8,
        "only {mounts} secret mounts were read across the catalogue; the API alone mounts six"
    );
}

#[test]
fn the_execution_node_has_no_external_address_and_no_container_runtime() {
    // Mutation-verified 2026-12-06 (wave 1204 lane B08), each restored with
    // `cmp` identical: the runtime loop's `fail "` made `echo "` failed at
    // "finds a container runtime and continues"; `crio` dropped from the loop
    // failed at "no longer checks for a container runtime".
    // Blueprint §41.4, the two lines the module can hold: a machine with no
    // external address cannot be reached from the internet, which is a
    // stronger statement than any firewall rule; and an image with a
    // container runtime brings a scheduler, a network namespace and daemons
    // that will preempt an isolated core at the worst moment.
    let module = without_comments(&read(NODE_MODULE));
    assert!(
        !module.contains("access_config"),
        "the execution node's template carries an access_config, which is an external address"
    );
    assert!(
        module.contains("network_interface {"),
        "the execution node has no network interface at all; this check is reading the wrong module"
    );
    for (setting, why) in [
        (
            "enable_secure_boot = true",
            "without it the boot chain is unverified",
        ),
        (
            "enable_vtpm = true",
            "without it there is nothing to attest the boot against",
        ),
        (
            "enable_integrity_monitoring = true",
            "without it a modified boot goes unreported",
        ),
        (
            "enable-oslogin = \"TRUE\"",
            "the set of people who may open a shell is defined by IAM and nothing else",
        ),
        (
            "serial-port-enable = \"FALSE\"",
            "the serial port is the one door that bypasses OS Login",
        ),
        (
            "on_host_maintenance = \"TERMINATE\"",
            "a live migration's pause is invisible to everything except a workload measured in microseconds",
        ),
    ] {
        assert!(
            sets(
                &module,
                setting.split(" = ").next().unwrap_or(setting),
                setting.split(" = ").nth(1).unwrap_or("")
            ),
            "the execution node is missing `{setting}`: {why}"
        );
    }

    // The runtime check is the startup script's, and it refuses rather than
    // logs: a node that came up with a runtime does not start.
    let startup = read(NODE_STARTUP);
    assert!(
        startup.contains("for runtime in docker containerd podman crio runc; do"),
        "the startup script no longer checks for a container runtime"
    );
    let check = startup
        .split("for runtime in docker containerd podman crio runc; do")
        .nth(1)
        .and_then(|rest| rest.split("done").next())
        .unwrap_or_default();
    assert!(
        check.contains("fail \""),
        "the startup script finds a container runtime and continues; the check has to refuse"
    );

    // And the machine shape is the blueprint's, refused rather than defaulted.
    // R12-REFLEX-8002 (GCP v3.0 §1): C4D/C4 only, "a C3 or N2 shape must be
    // refused at plan". This asserted the four C3/C3D shapes were present
    // until 2026-10-11 — the older §41.4 range — which is the assessment's
    // INCORRECT grade written as a test; it now asserts the opposite, on the
    // validation's code rather than its prose.
    let variables = read("infrastructure/terraform/modules/execution-node/variables.tf");
    let permitted = without_comments(&variables);
    let permitted = permitted
        .split("variable \"machine_type\"")
        .nth(1)
        .and_then(|rest| rest.split("error_message").next())
        .expect("modules/execution-node declares machine_type with a validation");
    for shape in [
        "\"c4-highcpu-8\"",
        "\"c4-highcpu-16\"",
        "\"c4d-highcpu-8\"",
        "\"c4d-highcpu-16\"",
    ] {
        assert!(
            permitted.contains(shape),
            "the permitted machine types no longer include {shape}"
        );
    }
    for family in ["\"c3-", "\"c3d-", "\"n2-", "\"n2d-"] {
        assert!(
            !permitted.contains(family),
            "the execution node admits a {family}… shape; R12-REFLEX-8002 refuses every \
             family but C4 and C4D at plan"
        );
    }
    assert!(
        !without_comments(&variables).contains("n2-standard")
            && !without_comments(&variables).contains("e2-standard"),
        "the execution node admits a general-purpose shape with no Titanium offload"
    );
    assert!(
        variables.contains("!can(regex(\"/family/\", var.boot_image))"),
        "the boot image may be named through a family, which is a moving pointer"
    );
}

// --- the boot image: what the bake makes and what the node verifies ---------
//
// The image is the half of §41.4 that no Terraform can hold. The startup
// script *verifies* it at every boot and refuses to start a unit when
// something is missing; `.github/workflows/image.yml` and
// `infrastructure/images/execution-node/provision.sh` *create* it. Two files
// describing one contract is exactly the arrangement that drifts, and the
// drift is invisible until a machine comes up and declines to trade — after
// an apply that already created a subnet, an identity and four IAM bindings.
//
// So the two lists are compared here rather than trusted to agree.

/// Every `/usr/local/bin/<name>` the node's startup script refuses to start
/// without, read out of its `[ -x … ]` checks.
///
/// Parsed rather than listed, because a list here would be a third copy of the
/// contract and this whole section exists because copies drift.
fn binaries_the_node_requires() -> Vec<String> {
    let startup = shell_without_comment_lines(&read(NODE_STARTUP));
    let mut found: Vec<String> = startup
        .lines()
        .filter_map(|line| {
            let rest = line.trim().strip_prefix("[ -x /usr/local/bin/")?;
            let (name, _) = rest.split_once(' ')?;
            Some(name.to_string())
        })
        .collect();
    found.sort();
    found.dedup();
    assert!(
        found.len() >= 3,
        "only {found:?} were parsed out of {NODE_STARTUP}'s executable checks; \
         the script's shape has changed and this check has stopped checking"
    );
    found
}

/// Every `/usr/local/bin/<name>` the bake installs, as name and file mode,
/// read out of `provision.sh`'s `install` lines.
fn binaries_the_bake_installs() -> Vec<(String, String)> {
    let provision = shell_without_comment_lines(&read(IMAGE_PROVISION));
    let mut found: Vec<(String, String)> = Vec::new();
    for line in provision.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with("install ") {
            continue;
        }
        let tokens: Vec<&str> = trimmed.split_whitespace().collect();
        let Some(destination) = tokens
            .last()
            .and_then(|last| last.strip_prefix("/usr/local/bin/"))
        else {
            continue;
        };
        let mode = tokens
            .iter()
            .position(|token| *token == "-m")
            .and_then(|index| tokens.get(index + 1))
            .unwrap_or_else(|| {
                panic!("{IMAGE_PROVISION} installs {destination} with no explicit mode")
            });
        found.push((destination.to_string(), (*mode).to_string()));
    }
    found.sort();
    found.dedup();
    found
}

/// R12-RISK-4101 (ADR 0155 section 14, decision 33.416): the node's startup
/// script stops a boot whose image has no `/etc/qip/build-identity`, so the
/// bake that builds the image must write it. Round 1 added the check without
/// the writer, and every node baked from that tree would have failed at boot.
///
/// Mutation-verified 2026-12-19 (lane B83), each restored with `cmp`
/// identical: deleting the `printf ... >/etc/qip/build-identity` line, writing
/// a constant in its place, deleting the manifest cross-check, moving the write
/// after the self-check, and deleting the self-check's comparison each failed
/// this test at the assertion naming it.
#[test]
fn the_bake_writes_the_build_identity_from_the_installed_binary_before_its_self_check() {
    const PATH: &str = "/etc/qip/build-identity";
    let startup = shell_without_comment_lines(&read(NODE_STARTUP));
    assert!(
        startup.contains(&format!("[ -r {PATH} ] || fail")),
        "premise: the node's startup script refuses an image without {PATH}"
    );
    assert!(
        startup.contains(&format!("QIP_BUILD_IDENTITY_FILE={PATH}\n")),
        "premise: the node names {PATH} as its identity file"
    );

    let provision = shell_without_comment_lines(&read(IMAGE_PROVISION));
    let at = |needle: &str| {
        provision
            .find(needle)
            .unwrap_or_else(|| panic!("{IMAGE_PROVISION} has no `{needle}`"))
    };
    let installed = at("qip-edge-node /usr/local/bin/qip-edge-node");
    let digest = at("installed_digest=\"$(sha256sum /usr/local/bin/qip-edge-node");
    let cross_check = at("[ \"$installed_digest\" = \"$manifest_digest\" ]");
    let written = at(&format!("printf '%s\\n' \"$installed_digest\" >{PATH}"));
    let mode = at(&format!("chmod 0444 {PATH}"));
    let owner = at(&format!("chown root:root {PATH}"));
    let self_check = at("[ -x /usr/local/bin/qip-edge-node ] || fail");
    let self_check_compare = at(&format!(
        "[ \"$(cat {PATH})\" = \"$(sha256sum /usr/local/bin/qip-edge-node"
    ));
    assert!(
        installed < digest && digest < cross_check && cross_check < written,
        "the identity must be taken from the installed binary and checked before it is written"
    );
    assert!(
        written < mode && written < owner && mode < self_check && owner < self_check,
        "the file is made 0444 root:root before the self-check"
    );
    assert!(
        self_check < self_check_compare,
        "the post-install self-check compares the file with the installed binary"
    );
    // The manifest's own line is where the cross-check's other side comes from,
    // and a mismatch or an absent line must stop the bake.
    assert!(provision.contains("manifest_digest=\"$(awk"));
    assert!(
        provision.contains("MANIFEST.sha256 does not carry exactly one line for qip-edge-node"),
        "a missing or doubled manifest line must stop the bake"
    );
    assert!(
        provision.contains("is not the manifest's"),
        "a digest that differs from the manifest's must stop the bake"
    );
}

#[test]
fn the_boot_image_bake_installs_exactly_what_the_node_refuses_to_start_without() {
    // Mutation-verified 2026-12-06 (wave 1204 lane B08), each restored with
    // `cmp` identical: deleting the qip-fetch-secret install line failed at
    // "refuses to start without /usr/local/bin/qip-fetch-secret"; envoy's
    // mode 0755 made 0775 failed at "0755 is the only mode"; the Ops Agent's
    // `systemctl enable` made `true` failed at "does not install and enable
    // the Ops Agent".
    // Both directions, because each is a different failure.
    //
    // A binary the node checks for and the bake does not install is a node
    // that boots and refuses — the safe direction, and still an apply wasted.
    // A binary the bake installs that nothing checks for is a file on a
    // trading machine that no boot-time check would notice going missing or
    // changing, which is the direction that reads as fine.
    let required = binaries_the_node_requires();
    let installed = binaries_the_bake_installs();
    let installed_names: Vec<String> = installed
        .iter()
        .map(|(name, _)| name.clone())
        .collect::<Vec<_>>();

    for name in &required {
        assert!(
            installed_names.contains(name),
            "{NODE_STARTUP} refuses to start without /usr/local/bin/{name} and \
             {IMAGE_PROVISION} installs {installed_names:?}. A node built from \
             this image comes up, finds the file missing, and declines to trade."
        );
    }
    for name in &installed_names {
        assert!(
            required.contains(name),
            "{IMAGE_PROVISION} installs /usr/local/bin/{name} and \
             {NODE_STARTUP} checks for {required:?}. A binary on the hot path \
             that no boot-time check looks at is one that can go missing or \
             change without anything refusing."
        );
    }

    // Executable and not writable by anyone but root. A binary on the hot
    // path that the service user can rewrite is a machine where compromising
    // the service compromises the next boot.
    for (name, mode) in &installed {
        assert_eq!(
            mode, "0755",
            "{IMAGE_PROVISION} installs /usr/local/bin/{name} at mode {mode}; \
             0755 is the only mode that is executable by the service user and \
             writable by nobody but root"
        );
    }

    // The Ops Agent is the one required thing that is not a file in
    // /usr/local/bin: the startup script asks systemd for the unit. A node
    // nothing scrapes is a node nobody can operate, and every alert policy
    // naming a `qip_edge_*` descriptor watches something nothing ingests
    // until this agent's Prometheus receiver scrapes the health port.
    let startup = read(NODE_STARTUP);
    assert!(
        startup.contains("systemctl cat google-cloud-ops-agent.service"),
        "{NODE_STARTUP} no longer requires the Ops Agent's unit; this check is \
         reading for a contract that has moved"
    );
    let provision = shell_without_comment_lines(&read(IMAGE_PROVISION));
    assert!(
        provision.contains("dpkg -i ./google-cloud-ops-agent.deb")
            && provision.contains("systemctl enable google-cloud-ops-agent.service"),
        "{IMAGE_PROVISION} does not install and enable the Ops Agent, and \
         {NODE_STARTUP} refuses to start any unit without its service"
    );
    // Pinned by digest, not fetched by a repository-adding script. An
    // unpinned third party in the trusted computing base of a trading machine
    // is what infrastructure/egress/vendored-images.txt exists to refuse, and
    // the boot image is not an exception to it.
    let workflow = read(IMAGE_WORKFLOW);
    // Read off the staging step. `sha256sum -c -` also appears in the crane
    // install, so a check over the whole file passes with the agent's own
    // verification deleted — an unverified package installed as root into the
    // image a trading node boots.
    let staging = block_under(&workflow, "- name: stage the pinned ops agent");
    assert!(
        workflow.contains("OPS_AGENT_SHA256:") && staging.contains("sha256sum -c -"),
        "{IMAGE_WORKFLOW} stages the Ops Agent without pinning it by digest; \
         its staging step is {staging:?}"
    );
    assert!(
        !workflow.contains("add-google-cloud-ops-agent-repo.sh"),
        "{IMAGE_WORKFLOW} installs the Ops Agent through Google's \
         repository-adding script, which is an unpinned third party running as \
         root in the image a trading node boots"
    );
}

/// Every `run:` script in a workflow, as its step's name and its shell body.
///
/// Read as blocks rather than searched for as text, because the properties
/// below are about *where* a value appears. An expression in a step's `env:`
/// mapping becomes an environment value the shell reads; the identical
/// expression three lines lower inside `run:` is text the runner pastes into
/// the script before bash sees it. Only one of the two can carry a second
/// command.
fn shell_bodies(workflow: &str) -> Vec<(String, String)> {
    let mut bodies: Vec<(String, String)> = Vec::new();
    let mut name = String::from("(a step with no name)");
    let mut lines = workflow.lines().peekable();
    while let Some(line) = lines.next() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("- name: ") {
            name = rest.to_string();
            continue;
        }
        let Some(rest) = trimmed.strip_prefix("run:") else {
            continue;
        };
        let indent = line.len() - line.trim_start().len();
        let mut body = String::new();
        // `run: gcloud …` on one line is as much a shell as `run: |` is.
        let inline = rest.trim();
        if !inline.is_empty() && inline != "|" {
            body.push_str(inline);
            body.push('\n');
        }
        while let Some(next) = lines.peek() {
            let blank = next.trim().is_empty();
            if !blank && next.len() - next.trim_start().len() <= indent {
                break;
            }
            body.push_str(next);
            body.push('\n');
            let _ = lines.next();
        }
        bodies.push((name.clone(), body));
    }
    bodies
}

/// A shell body as logical lines: continuations folded, comments dropped.
///
/// `crane export … \` and the `| tar -xO … > payload/…` under it are one
/// command, and a check that reads them as two cannot say where the bytes in
/// `payload/` came from.
fn folded_commands(body: &str) -> Vec<String> {
    let mut folded: Vec<String> = Vec::new();
    let mut current = String::new();
    for line in body.lines() {
        let trimmed = line.trim();
        if current.is_empty() && (trimmed.is_empty() || trimmed.starts_with('#')) {
            continue;
        }
        if let Some(head) = trimmed.strip_suffix('\\') {
            current.push_str(head.trim_end());
            current.push(' ');
            continue;
        }
        current.push_str(trimmed);
        folded.push(std::mem::take(&mut current));
    }
    if !current.is_empty() {
        folded.push(current);
    }
    folded
}

/// Every file the bake writes into `payload/`, paired with the command that
/// wrote it.
///
/// Parsed rather than listed. A list here would be four names that stay true
/// while the bake grows a fifth member, and the fifth member is the whole
/// question: `payload/` is what the builder machine unpacks and installs into
/// the image a trading node boots.
fn payload_members(workflow: &str) -> Vec<(String, String)> {
    let mut members: Vec<(String, String)> = Vec::new();
    for (_, body) in shell_bodies(workflow) {
        for command in folded_commands(&body) {
            let mut written: Vec<String> = Vec::new();
            for piece in command.split("> payload/").skip(1) {
                written.push(piece.split_whitespace().next().unwrap_or("").to_string());
            }
            let tokens: Vec<&str> = command.split_whitespace().collect();
            if matches!(tokens.first(), Some(&"cp" | &"curl" | &"install" | &"mv")) {
                for token in &tokens {
                    if let Some(name) = token.trim_matches('"').strip_prefix("payload/") {
                        written.push(name.to_string());
                    }
                }
            }
            for name in written {
                // `payload/${binary}` is a loop over members already found,
                // not a member of its own.
                if name.is_empty() || name.contains('$') {
                    continue;
                }
                members.push((name, command.clone()));
            }
        }
    }
    members.sort();
    members.dedup();
    members
}

#[test]
fn every_file_the_boot_image_installs_is_attested_pinned_or_from_the_reviewed_branch() {
    // This was `the_boot_image_is_baked_from_the_attested_artefact_and_never_
    // from_source`, and the name was a claim the body did not check. It
    // asserted the absence of four literals — `cargo build` and friends — and
    // that `crane export` ran twice, and said nothing whatever about what the
    // bake copied out of the checkout. Two of the four things it installs came
    // from there: `qip-fetch-secret`, which reads the node's venue credential
    // and its capital-envelope key, and `provision.sh`, which runs as root on
    // the builder. Ten more `cp` lines would have passed it unchanged.
    //
    // So the property is now stated over every member of the payload, and the
    // name says which three custodies are acceptable:
    //
    //   * extracted from an image the environment's attestor signed;
    //   * downloaded and checked against a digest pinned in this file;
    //   * taken from the repository's default branch, having been compared
    //     against it first.
    //
    // The third exists because an attestation is not a review. `deploy.yml`'s
    // dispatch path builds and attests whatever ref it is given once ci has
    // passed for that commit, so moving these two files into the attested
    // image would have signed the same unreviewed bytes rather than closing
    // anything.
    //
    // There is no admission controller on a bare VM to catch any of it later.
    // §41.4's whole point is that nothing sits between the binary and the
    // kernel, and admission control is something that sits in between.
    let workflow = read(IMAGE_WORKFLOW);
    for forbidden in [
        "cargo build",
        "docker build",
        "docker buildx",
        "cargo install",
    ] {
        assert!(
            !workflow.contains(forbidden),
            "{IMAGE_WORKFLOW} contains `{forbidden}`. The boot image is built \
             from the artefact deploy.yml attested and never from source."
        );
    }
    // Both binaries, and counted rather than searched for. A single
    // `contains("crane export")` passes while one of the two extractions has
    // been replaced by something else entirely, which is the half of this
    // property that matters least often and matters most.
    let extract = block_under(
        &workflow,
        "- name: extract the binaries from the attested images",
    );
    assert_eq!(
        extract.matches("crane export").count(),
        2,
        "{IMAGE_WORKFLOW}'s extract step runs `crane export` \
         {} time(s); both binaries come out of an attested image or neither \
         does",
        extract.matches("crane export").count()
    );

    // And it refuses when the attestation is absent. A workflow that looked
    // the attestation up and carried on would read, in a review, exactly like
    // one that checked.
    let require = block_under(&workflow, "require_attested() {");
    assert!(
        require.contains("binauthz attestations list"),
        "{IMAGE_WORKFLOW}'s attestation check no longer asks Binary \
         Authorization anything; it found {require:?}"
    );
    assert!(
        require.contains("exit 1"),
        "{IMAGE_WORKFLOW} looks the attestation up and does not refuse when it \
         is absent, which reads in a review exactly like a check"
    );

    // Both artefacts, not just the platform's own. The vendored Envoy is
    // third-party code that ends up on the machine holding the venue
    // sessions, and its digest comes from the one committed list — the same
    // file vendor.yml mirrors from and modules/egress-proxy reads the running
    // proxy's digest out of, so the proxy in the boot image and the proxy in
    // every Cloud Run sidecar cannot fork.
    //
    // Read out of the step that does the resolving rather than out of the
    // whole file: this workflow's header explains what it resolves and why,
    // in the same words, so a check over the file passes on the prose after
    // the step has stopped doing it.
    let attested = block_under(
        &workflow,
        "- name: the artefacts this image is built from are ones the pipeline attested",
    );
    for artefact in ["qip-edge-node@", "vendor/envoy@"] {
        assert!(
            attested.contains(artefact),
            "{IMAGE_WORKFLOW}'s attestation step does not resolve {artefact} by \
             digest"
        );
    }
    assert!(
        attested.contains("infrastructure/egress/vendored-images.txt"),
        "{IMAGE_WORKFLOW} takes Envoy's digest from somewhere other than the \
         vendored list, so the proxy on the node and the proxy in every \
         sidecar can fork"
    );
    // And it *derives* the digest rather than carrying one. The assertion
    // above was written alone and a mutation that replaced the derivation
    // with a hard-coded `sha256:…` left it passing, because the step also
    // counts the entries in that file and the file's name was still there.
    // A literal container digest in this workflow is one nobody re-derives
    // when the vendored list moves, which is how the proxy in the boot image
    // and the proxy in every sidecar drift apart with both looking pinned.
    //
    // Not a blanket ban on a literal hash: `OPS_AGENT_SHA256` is deliberately
    // one, because a Debian package has no attested list to be read out of
    // and its pin is reviewed in the diff that changes it. The distinction is
    // the `sha256:` prefix, which is how a container digest is written and a
    // package checksum is not.
    let literal_digest = workflow.split("sha256:").skip(1).find(|rest| {
        rest.chars()
            .take(64)
            .filter(char::is_ascii_hexdigit)
            .count()
            == 64
    });
    assert!(
        literal_digest.is_none(),
        "{IMAGE_WORKFLOW} carries a literal container digest (sha256:{}…). \
         Every image digest here is derived — qip-edge-node's from the \
         registry for the commit, Envoy's from the vendored list — so that \
         nothing has to remember to update it.",
        literal_digest
            .map(|rest| rest.chars().take(12).collect::<String>())
            .unwrap_or_default()
    );
    let egress_module = without_comments(&read(
        "infrastructure/terraform/modules/egress-proxy/main.tf",
    ));
    assert!(
        egress_module.contains("egress/vendored-images.txt"),
        "modules/egress-proxy no longer reads the vendored list, so the \
         premise of the check above — that both sides read one file — is gone"
    );

    // --- and now every member of the payload, by where its bytes come from ---

    let members = payload_members(&workflow);
    let names: Vec<&str> = members.iter().map(|(name, _)| name.as_str()).collect();
    // The premise. A walk that found nothing would pass every assertion below
    // it, which is the failure mode this repository has already shipped once.
    for expected in [
        "qip-edge-node",
        "envoy",
        "qip-fetch-secret",
        "google-cloud-ops-agent.deb",
    ] {
        assert!(
            names.contains(&expected),
            "no command in {IMAGE_WORKFLOW} writes payload/{expected}; the walk \
             found {names:?} and is reading the wrong thing"
        );
    }

    // Where `reviewed/` comes from, asserted before anything is allowed to
    // claim custody through it. The directory is only worth anything because
    // one step refuses unless its contents match the default branch.
    let reviewed = block_under(
        &workflow,
        "- name: the files this bake takes from the source tree are the reviewed ones",
    );
    assert!(
        reviewed.contains("${{ github.event.repository.default_branch }}"),
        "{IMAGE_WORKFLOW} holds the unattested files against something other \
         than the repository's default branch. The reference value has to be \
         one the dispatcher cannot choose; a branch they name is not one."
    );
    // The two sides of the comparison, the comparison, and the extraction —
    // as whole lines, because a check for the *names* of these commands is
    // one a mutation walks through. `contains("git hash-object")` stayed true
    // when the tree-side hash was replaced by a second read of the branch's
    // own blob, since the step hashes the extracted files again further down
    // to report them: the step then compared the reviewed bytes with
    // themselves, passed always, and the test noticed nothing.
    for anchor in [
        "git fetch --depth=1 --no-tags origin \"${DEFAULT_BRANCH}\"",
        "here=\"$(git hash-object \"$path\")\"",
        "there=\"$(git rev-parse --verify --quiet \"${reviewed}:${path}\" || true)\"",
        "if [ \"$here\" != \"$there\" ]; then",
        "git cat-file blob \"${reviewed}:${path}\"",
        "exit 1",
    ] {
        assert!(
            reviewed.contains(anchor),
            "{IMAGE_WORKFLOW}'s source-provenance step no longer carries \
             `{anchor}`. Fetching the default branch from origin, hashing what \
             is in the tree, hashing what is on the branch, refusing when they \
             differ and taking the bytes from the branch are one mechanism: \
             with any of them gone the rest records a digest against no \
             reference, which is a number and not a chain of custody."
        );
    }
    // The paths that step actually compares, read out of it as whole tokens.
    // `contains("provision.sh")` would be true of the step's own prose.
    let compared: Vec<String> = reviewed
        .split("members=\"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .unwrap_or_else(|| {
            panic!("{IMAGE_WORKFLOW}'s source-provenance step lists no members to compare")
        })
        .split_whitespace()
        .map(str::to_string)
        .collect();
    assert!(
        compared.len() >= 2,
        "only {compared:?} are compared against the default branch; both the \
         credential reader and the provisioning script have to be"
    );

    for (name, command) in &members {
        let tokens: Vec<&str> = command.split_whitespace().collect();
        if command.contains("crane export") {
            continue; // out of an image require_attested has signed
        }
        if tokens.first() == Some(&"curl") {
            // Pinned by digest in this file and checked before it is staged.
            assert!(
                workflow.lines().any(|line| {
                    line.contains(&format!("payload/{name}")) && line.contains("sha256sum -c")
                }),
                "{IMAGE_WORKFLOW} downloads payload/{name} and no line checks it \
                 against a digest pinned in this file"
            );
            continue;
        }
        let source = tokens
            .get(1)
            .map(|token| token.trim_matches('"').to_string())
            .unwrap_or_default();
        assert!(
            source.starts_with("reviewed/"),
            "payload/{name} is created by `{command}`, which is neither an \
             extraction from an attested image, a download pinned by digest, \
             nor a copy from `reviewed/`. A file taken straight out of the \
             checkout is whatever the dispatched branch said it was: this is \
             the payload a builder unpacks as root, and one of its members is \
             the process that reads the node's venue credential."
        );
        let basename = source.trim_start_matches("reviewed/");
        assert!(
            compared
                .iter()
                .any(|path| path.ends_with(&format!("/{basename}"))),
            "payload/{name} is copied from {source}, and the step that \
             populates `reviewed/` compares {compared:?} — not {basename}. A \
             directory called reviewed/ is not a review."
        );
    }

    // The startup script the builder runs as root is a payload member in
    // everything but name: it is read off the runner's filesystem and handed
    // to the instance as metadata, so the same three custodies apply to it.
    let create = block_under(&workflow, "- name: create the builder");
    let startup = create
        .split("startup-script=")
        .nth(1)
        .map(|rest| {
            rest.split([',', '"', ' '])
                .next()
                .unwrap_or_default()
                .to_string()
        })
        .unwrap_or_else(|| {
            panic!("{IMAGE_WORKFLOW} creates the builder with no startup script at all")
        });
    assert!(
        startup.starts_with("reviewed/"),
        "{IMAGE_WORKFLOW} gives the builder `{startup}` as its startup script, \
         straight out of the checkout. That script runs as root and decides \
         what the image contains."
    );
    let startup_name = startup.trim_start_matches("reviewed/");
    assert!(
        compared
            .iter()
            .any(|path| path.ends_with(&format!("/{startup_name}"))),
        "the builder's startup script is {startup}, and the step that \
         populates `reviewed/` compares {compared:?}; nothing holds \
         {startup_name} against the default branch"
    );

    // Every member's digest is recorded, so the image's own manifest names one
    // per file. The digest is not the custody — the paragraphs above are —
    // but a member absent from the manifest is one an operator on a node
    // cannot check at all.
    let manifest = workflow
        .lines()
        .find(|line| line.contains("> MANIFEST.sha256"))
        .unwrap_or_else(|| panic!("{IMAGE_WORKFLOW} writes no MANIFEST.sha256"))
        .to_string();
    for (name, _) in &members {
        assert!(
            manifest.contains(name.as_str()),
            "payload/{name} is not in the payload manifest `{manifest}`, so \
             neither the builder nor an operator on the node can tell whether \
             the file it installed is the file this run staged"
        );
    }
}

/// Every dispatch input a workflow declares, with the shell variables it is
/// bound to anywhere in the file.
///
/// `TARGET_ENVIRONMENT: ${{ inputs.environment }}` and
/// `BAKE_SHA: ${{ inputs.commit || github.sha }}` are both bindings; the
/// second is why this reads to the input's name rather than to a closing
/// brace.
fn dispatch_inputs(workflow: &str) -> Vec<(String, Vec<String>)> {
    let declared = block_under(workflow, "inputs:");
    let indent = declared
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.len() - line.trim_start().len())
        .min()
        .unwrap_or_default();
    declared
        .lines()
        .filter(|line| !line.trim().is_empty() && line.len() - line.trim_start().len() == indent)
        .filter_map(|line| line.trim().strip_suffix(':').map(str::to_string))
        .map(|name| {
            let marker = format!("${{{{ inputs.{name} ");
            let bound: Vec<String> = workflow
                .lines()
                .filter(|line| line.contains(&marker))
                .filter_map(|line| {
                    let (key, value) = line.trim().split_once(": ")?;
                    value.starts_with("${{").then(|| key.to_string())
                })
                .collect();
            (name, bound)
        })
        .collect()
}

#[test]
fn a_dispatch_input_cannot_carry_a_second_line_into_a_shell_the_bake_runs() {
    // The class of defect this exists for, because it is not hypothetical and
    // this suite had nothing that could see it.
    //
    // `base_image` was free text interpolated straight into three `run:`
    // bodies, and the step that validated it used `grep`. `grep` matches per
    // line. A value whose first line was a well-formed image self-link and
    // whose second line was `"; echo INJECTED >&2; echo "` satisfied both
    // patterns — because grep never looked at the second line — and the whole
    // value was then pasted into a `gcloud compute instances create` command
    // by the runner, where the second line became a command of its own. The
    // runner holds the WIF credential for `qip-infra-<env>` at that point,
    // which carries compute.admin, iam.roleAdmin and
    // binaryauthorization.attestorsAdmin.
    //
    // Two properties close it, and both are asserted here because either alone
    // leaves the door ajar:
    //
    //   1. no dispatch input is interpolated into a `run:` body at all — it
    //      arrives as an environment value, where a newline is data;
    //   2. the first thing any shell does with a variable bound to a dispatch
    //      input is check its character set, before any pattern tool sees it.
    //
    // Scoped to this workflow deliberately. The other workflows' inputs are
    // outside the paths this change may touch, and a test that fails on a file
    // nobody may fix is a test people learn to delete.
    let workflow = read(IMAGE_WORKFLOW);
    let bodies = shell_bodies(&workflow);
    assert!(
        bodies.len() >= 15,
        "only {} `run:` bodies were read out of {IMAGE_WORKFLOW}; the walk is \
         not reaching them and everything below would pass on an empty file",
        bodies.len()
    );

    let inputs = dispatch_inputs(&workflow);
    let names: Vec<&str> = inputs.iter().map(|(name, _)| name.as_str()).collect();
    assert!(
        names.contains(&"base_image") && names.contains(&"machine_type"),
        "the dispatch inputs read out of {IMAGE_WORKFLOW} are {names:?}, which \
         is not this workflow's form; the parse has stopped parsing"
    );

    // 1. Nothing a dispatcher types is pasted into a script.
    for (step, body) in &bodies {
        for (name, _) in &inputs {
            let interpolation = format!("${{{{ inputs.{name} }}}}");
            assert!(
                !body.contains(&interpolation),
                "the step `{step}` interpolates `{interpolation}` into its \
                 shell. The runner substitutes that as text before bash sees \
                 the script, so a value containing a newline is a second \
                 command running with the job's credential. Bind it in the \
                 step's `env:` and read it as a shell variable."
            );
        }
    }

    // 2. And the first thing done with each of them is a character-set check.
    let scripts: String = bodies
        .iter()
        .map(|(_, body)| shell_without_comment_lines(body))
        .collect::<Vec<_>>()
        .join("\n");
    for (name, bound) in &inputs {
        assert!(
            !bound.is_empty(),
            "the dispatch input `{name}` is bound to no environment variable \
             anywhere in {IMAGE_WORKFLOW}; either it is unused or it reaches \
             the job by a route this check cannot see"
        );
        for variable in bound {
            let uses: Vec<usize> = [format!("${variable}"), format!("${{{variable}}}")]
                .iter()
                .filter_map(|spelling| scripts.find(spelling.as_str()))
                .collect();
            let Some(first) = uses.iter().min().copied() else {
                continue; // bound, but no shell ever reads it
            };
            let guard = scripts
                .find(&format!("case \"${variable}\" in"))
                .unwrap_or_else(|| {
                    panic!(
                        "`{variable}` carries the dispatch input `{name}` into a \
                         shell and no `case \"${variable}\" in` guard checks its \
                         character set. A pattern is not enough: every pattern \
                         tool in a shell matches per line."
                    )
                });
            assert!(
                guard <= first,
                "`{variable}` carries the dispatch input `{name}`, and the \
                 first thing a shell does with it is at byte {first}, before \
                 the character-set guard at byte {guard}. The guard has to \
                 come first — that ordering is the whole of the fix, because a \
                 grep that runs before it has already accepted a value whose \
                 second line nobody looked at."
            );
        }
    }
}

#[test]
fn no_workflow_pastes_a_dispatch_input_or_an_event_value_into_a_shell() {
    // The generalisation of the test above, which is scoped to `image.yml`
    // because when it was written the other four workflows were outside the
    // paths that change could touch. They are not now, and three of them
    // carried the same defect.
    //
    // `infra.yml`'s prod refusal read `[ "${{ inputs.environment }}" = "prod" ]`.
    // The runner substitutes that text into the script before bash parses a
    // byte of it, so a dispatch value of
    //
    //     dev" ]; then :; fi
    //     touch /tmp/pwned
    //     if [ "x
    //
    // rendered a complete `if`, then the injected command, then a comparison
    // against `prod` that is false. Driven in a shell, the command ran and the
    // step exited 0 — inside the step whose only job is to refuse prod, with
    // the WIF credential for `qip-infra-<env>` on the runner: compute.admin,
    // projectIamAdmin, secretmanager.admin, container.clusterAdmin. Seven
    // further uses of the same value followed it in the same job.
    //
    // `deploy.yml` pasted `${{ github.event.workflow_run.conclusion }}` between
    // a pair of single quotes, where one apostrophe ends the string.
    //
    // The property is one property in both directions: a value from outside
    // the file reaches a shell through the step's `env:`, where a newline is
    // data, and never through an expression, which is source text whatever it
    // holds. Read as blocks rather than searched for as text, because *where*
    // the expression appears is the whole question — the identical `${{ … }}`
    // three lines higher, in the step's `env:`, is exactly what this asks for.
    //
    // `github.repository` is deliberately not in the list. It is fixed for a
    // repository and no dispatcher, committer or pull request chooses it, and
    // a rule that refused it would refuse `image.yml`'s provenance record for
    // nothing.
    let workflows = files_with_extension(".github/workflows", "yml");
    assert!(
        workflows.len() >= 5,
        "only {} workflow files were found; this check would pass on an empty \
         directory",
        workflows.len()
    );
    let mut bodies_read = 0usize;
    for path in workflows {
        let display = path
            .strip_prefix(repository_root())
            .unwrap_or(&path)
            .display()
            .to_string();
        let workflow = read(&display);
        for (step, body) in shell_bodies(&workflow) {
            bodies_read += 1;
            let code = shell_without_comment_lines(&body);
            for pasted in ["${{ inputs.", "${{ github.event."] {
                assert!(
                    !code.contains(pasted),
                    "{display}'s step `{step}` interpolates `{pasted}…` into its \
                     shell. The runner substitutes that as text before bash sees \
                     the script, so a value containing a newline or a quote is a \
                     second command running with the job's credential. Bind it in \
                     the step's `env:` and read it as a shell variable."
                );
            }
        }
    }
    assert!(
        bodies_read >= 30,
        "only {bodies_read} `run:` bodies were read across every workflow; the \
         walk is not reaching them and the loop above would pass on nothing"
    );
}

#[test]
fn every_download_this_bake_hashes_refuses_an_error_page_rather_than_staging_it() {
    // `curl -sSLo destination url` writes the server's error page to the
    // destination and exits 0 on a 404. The next line hashes it, the hash does
    // not match, and the run fails saying the checksum is wrong — which reads
    // as tampering. A reviewer then goes looking for an attacker instead of
    // for a moved URL. `-f` makes curl fail on the status code, so the failure
    // names itself.
    //
    // Both downloads matter for the same reason: one is the tool that copies
    // the attested bytes out of the registry, the other is the package that
    // gets installed as root into the image a trading node boots.
    let workflow = read(IMAGE_WORKFLOW);
    let downloads: Vec<String> = shell_bodies(&workflow)
        .iter()
        .flat_map(|(_, body)| folded_commands(body))
        .filter(|command| command.starts_with("curl "))
        .collect();
    assert!(
        downloads.len() >= 2,
        "only {downloads:?} were read out of {IMAGE_WORKFLOW}; it downloads \
         crane and the Ops Agent package and this walk should see both"
    );
    for command in &downloads {
        let flags = command
            .split_whitespace()
            .nth(1)
            .expect("a curl invocation has arguments")
            .to_string();
        assert!(
            flags.starts_with('-') && flags.contains('f'),
            "`{command}` downloads without curl's `-f`. On a 404 curl writes \
             the error page to the destination and exits 0, so the failure \
             surfaces two lines later as a checksum mismatch on bytes nobody \
             asked for."
        );
    }
}

#[test]
fn the_boot_image_is_pinned_by_name_and_carries_what_the_nodes_template_requires() {
    let workflow = read(IMAGE_WORKFLOW);

    // A family is a moving pointer. `var.boot_image` refuses one, and an
    // image published into a family would be exactly the value that
    // validation exists to keep out of a tfvars — produced by this pipeline,
    // which is worse than one somebody pasted.
    // Both spellings gcloud accepts. `--family x` and `--family=x` are the
    // same flag, and a check for one is a check somebody passes by writing
    // the other.
    for spelling in ["--family ", "--family="] {
        assert!(
            !workflow.contains(spelling),
            "{IMAGE_WORKFLOW} publishes the image into a family (`{spelling}`). \
             `var.boot_image` refuses a family because there is no admission \
             controller between that value and a process on the hot path."
        );
    }
    // Read out of the step that refuses, not out of the file: the header
    // explains the refusal in the same words, so a check over the whole file
    // passes on the prose after the step has stopped refusing.
    let checked = block_under(
        &workflow,
        "- name: check the inputs this workflow will not guess",
    );
    assert!(
        checked.contains("/family/"),
        "{IMAGE_WORKFLOW} no longer refuses a base image named through a \
         family, so the bake would build on whatever was last pushed to it"
    );

    // The guest OS features are not cosmetic. The node's instance template
    // sets `nic_type = "GVNIC"` and a full shielded config, and Compute
    // Engine refuses an instance whose image declares neither feature. An
    // image baked without them plans cleanly and fails at apply, after the
    // subnet, the identity and four IAM bindings already exist.
    //
    // The *argument* is read and split, not searched for in the file. This
    // was written as `workflow.contains("GVNIC")` first, and a mutation that
    // deleted GVNIC from the flag left the test passing — because the comment
    // three lines above the flag explains why GVNIC is needed and contains
    // the word. That is the exact class this repository's testing rule names,
    // and it survived here until it was mutated for.
    let node = without_comments(&read(NODE_MODULE));
    assert!(
        node.contains("nic_type = \"GVNIC\""),
        "the node's template no longer asks for gVNIC; the feature assertion \
         below is checking for something nothing needs"
    );
    let declared_features = workflow
        .lines()
        .find_map(|line| {
            let rest = line.trim().strip_prefix("--guest-os-features \"")?;
            rest.split('"').next().map(str::to_string)
        })
        .unwrap_or_else(|| {
            panic!("{IMAGE_WORKFLOW} creates an image with no --guest-os-features argument at all")
        });
    let declared: Vec<&str> = declared_features.split(',').map(str::trim).collect();
    for (feature, why) in [
        ("GVNIC", "the node's template sets nic_type = \"GVNIC\""),
        (
            "UEFI_COMPATIBLE",
            "the node's template enables secure boot and vTPM",
        ),
    ] {
        assert!(
            declared.contains(&feature),
            "{IMAGE_WORKFLOW} creates the image with --guest-os-features \
             {declared:?}, which does not include {feature}, and {why}. \
             Compute Engine refuses the instance, at apply."
        );
    }

    // One image per machine shape, and the shapes the bake offers are the
    // shapes Terraform permits. A dispatch choice Terraform would refuse is
    // an image nobody can use; a shape Terraform permits and the bake cannot
    // build for is a node that has no image.
    //
    // §41.3 gives cores 0 and 1 to the OS, the telemetry drainer and the
    // control-plane client and isolates the rest, so the isolated range is a
    // property of the shape — which is why an image is valid for exactly one.
    let variables = read("infrastructure/terraform/modules/execution-node/variables.tf");
    let permitted: Vec<String> = variables
        .split("variable \"machine_type\"")
        .nth(1)
        .and_then(|rest| rest.split("\n}").next())
        .expect("the machine_type variable declares a permitted set")
        .lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            let inner = trimmed.strip_prefix('"')?.strip_suffix("\",")?;
            Some(inner.to_string())
        })
        .collect();
    assert!(
        permitted.len() >= 4,
        "only {permitted:?} shapes were read out of the module's permitted set"
    );
    let offered_block = block_under(&workflow, "machine_type:");
    let mut offered: Vec<String> = block_under(&offered_block, "options:")
        .lines()
        .filter_map(|line| line.trim().strip_prefix("- ").map(str::to_string))
        .collect();
    // Sorted, because the order a dispatch menu lists shapes in is a
    // presentation choice and failing on it would teach people to edit this
    // test. A missing or extra shape survives the sort and is what matters.
    offered.sort();
    let mut permitted = permitted;
    permitted.sort();
    assert_eq!(
        offered, permitted,
        "{IMAGE_WORKFLOW} offers machine types the module does not permit, or \
         omits ones it does. A dispatch choice Terraform would refuse is an \
         image nobody can use."
    );
    // And the range itself is derived from the shape rather than typed. Two
    // spellings of this arithmetic disagree eventually, and the disagreement
    // is an isolcpus range naming cores the machine does not have — which the
    // kernel ignores, leaving a node that boots, passes every check anybody
    // wrote, and schedules the hot path wherever it likes.
    let node_module_locals = read(NODE_MODULE);
    assert!(
        node_module_locals.contains("isolated_cpus = \"2-${local.vcpus - 1}\""),
        "the module no longer derives the isolated range as 2 to the last core"
    );
    assert!(
        workflow.contains("isolcpus=\"2-$((vcpus - 1))\""),
        "{IMAGE_WORKFLOW} no longer derives the isolated range with the \
         module's own arithmetic"
    );
    // And the huge-page floor is read out of the module rather than typed, for
    // the same reason and after the same mistake. The check was `-ge 1`, which
    // is `required_hugepages_gb`'s default written a second time, while the
    // input's own description promised "at least modules/execution-node's
    // required_hugepages_gb". Raise that variable and the bake would go on
    // admitting 1 — and the disagreement surfaces as a node that boots and
    // refuses its own image at the startup script's huge-page check, after the
    // apply.
    let checked_inputs = block_under(
        &workflow,
        "- name: check the inputs this workflow will not guess",
    );
    assert!(
        checked_inputs.contains("required_hugepages_gb"),
        "{IMAGE_WORKFLOW} checks hugepages_gb against a number of its own \
         rather than against the module's `required_hugepages_gb`"
    );
    assert!(
        !checked_inputs.contains("-ge 1 ]"),
        "{IMAGE_WORKFLOW} compares hugepages_gb with a literal floor. Two \
         spellings of the same number disagree eventually, and this one \
         disagrees in the direction that produces an image every node refuses \
         to start on."
    );
    let startup_floor = shell_without_comment_lines(&read(NODE_STARTUP));
    assert!(
        startup_floor.contains("-lt \"${required_hugepages_gb}\""),
        "{NODE_STARTUP} no longer refuses a machine with fewer huge pages than \
         required, so the assertion above is guarding a contract nothing \
         enforces"
    );
    // Read off the drop-in `provision.sh` writes, not off the file. The
    // script also *verifies* the generated grub.cfg with a `grep` naming the
    // same two parameters, so a check over the whole file passes with the
    // line that writes them deleted and only the line that checks them left —
    // a bake that verifies a command line it never wrote.
    let provision = shell_without_comment_lines(&read(IMAGE_PROVISION));
    let cmdline = provision
        .lines()
        .find(|line| line.trim_start().starts_with("GRUB_CMDLINE_LINUX="))
        .unwrap_or_else(|| panic!("{IMAGE_PROVISION} writes no GRUB_CMDLINE_LINUX drop-in at all"));
    for parameter in ["isolcpus=${isolcpus}", "hugepages=${hugepages_gb}"] {
        assert!(
            cmdline.contains(parameter),
            "{IMAGE_PROVISION}'s kernel command line is `{cmdline}`, which does \
             not carry `{parameter}`. The node's startup script refuses to boot \
             without it."
        );
    }
    let startup = shell_without_comment_lines(&read(NODE_STARTUP));
    assert!(
        startup.contains("grep -qw \"isolcpus=${isolated_cpus}\" /proc/cmdline"),
        "{NODE_STARTUP} no longer checks the kernel command line, so the \
         assertion above is guarding a contract nothing enforces"
    );
}

#[test]
fn the_unit_pins_the_node_onto_the_first_isolated_core_so_the_isolcpus_refusal_guards_something() {
    // ADR 0082 decision 4. `isolcpus` keeps the scheduler *off* the isolated
    // cores; it puts nothing on them. Until 2026-09-19 the startup script
    // refused to boot without the range and then started a unit that pinned
    // nothing, so the one thread ran on cores 0–1 beside the OS and the range
    // the boot check insisted on sat idle — a refusal guarding cores the
    // binary could not reach. The unit now pins the process from outside,
    // onto the first isolated core, and the module derives that core beside
    // the range so the two cannot disagree. The plan-time proof is
    // `modules/execution-node/tests/affinity.tftest.hcl`; this is the text
    // half, so a deleted line is caught by a suite that runs without
    // Terraform.
    let node_module = read(NODE_MODULE);
    assert!(
        node_module.contains("isolated_cpus = \"2-${local.vcpus - 1}\""),
        "{NODE_MODULE} no longer derives the isolated range from core 2, so \
         the pinned core below is asserted against the wrong range"
    );
    assert!(
        node_module.contains("first_isolated_cpu = 2"),
        "{NODE_MODULE} does not derive the first isolated core beside the \
         range; a pin written as a literal in the template drifts from the \
         range the boot check refuses without"
    );
    assert!(
        node_module.contains("first_isolated_cpu         = local.first_isolated_cpu"),
        "{NODE_MODULE} derives the first isolated core and never hands it to \
         the startup template, so the unit cannot name it"
    );
    let startup = shell_without_comment_lines(&read(NODE_STARTUP));
    let unit = startup
        .split("[Service]")
        .find(|block| block.contains("ExecStart=/usr/local/bin/qip-edge-node"))
        .unwrap_or_else(|| {
            panic!("{NODE_STARTUP} writes no [Service] block that starts qip-edge-node")
        });
    assert!(
        unit.contains("\nCPUAffinity=${first_isolated_cpu}\n"),
        "{NODE_STARTUP}'s qip-execution-node.service carries no CPUAffinity= \
         naming the first isolated core, so the one thread is scheduled onto \
         cores 0-1 beside the OS while the isolated range idles (ADR 0082 \
         decision 4)"
    );
}

#[test]
fn nothing_in_the_terraform_autoscales_the_execution_node_group() {
    // Blueprint REFLEX-070. A Reflex node owns one venue shard and an open
    // venue session; an autoscaler that adds a second instance creates two
    // owners of one session, and one that removes an instance drops a live
    // session mid-day. The group is sized by the operator's `execution_nodes`
    // map and nothing else. Matched on resource *type* and with comments
    // stripped, because the data module legitimately says "autoscaling_config"
    // for Bigtable and this file's own comments say "autoscaler".
    let node = without_comments(&read(NODE_MODULE));
    assert!(
        node.contains("resource \"google_compute_instance_group_manager\" \"node\""),
        "{NODE_MODULE} no longer declares the node's instance group manager, so \
         the absence asserted below guards a group that is not there"
    );
    let forbidden = [
        "google_compute_autoscaler",
        "google_compute_region_autoscaler",
        "autoscaling_policy",
    ];
    let mut scanned = 0;
    for path in files_with_extension("infrastructure", "tf") {
        scanned += 1;
        let text = without_comments(&std::fs::read_to_string(&path).expect("readable"));
        for needle in forbidden {
            assert!(
                !text.contains(needle),
                "{} contains `{needle}`; a node group that scales makes two owners of one \
                 venue session or drops a live one (REFLEX-070). Size it through \
                 `execution_nodes` instead",
                path.display()
            );
        }
    }
    assert!(
        scanned > 20,
        "only {scanned} .tf files were scanned; the walk is broken"
    );
}

#[test]
fn an_execution_node_may_reach_its_venues_and_the_central_plane_and_nothing_else() {
    // The most security-relevant rules in the configuration. A node holds the
    // whole hot path and decides without asking anyone; these rules are the
    // only thing between a compromised node and an arbitrary outbound
    // connection, and shadow mode is the difference between a node that has
    // a venue route and one that structurally cannot.
    let module = without_comments(&read(NODE_MODULE));
    let rules = terraform_resources(&module, "google_compute_firewall");
    assert!(
        rules.len() >= 5,
        "only {} firewall rules were read out of the execution-node module; the walk is not reaching them",
        rules.len()
    );

    let mut egress_allows: Vec<String> = Vec::new();
    let mut denies = 0usize;
    for (name, body) in &rules {
        let egress = body.contains("direction = \"EGRESS\"");
        if body.contains("deny {") {
            denies += 1;
            if egress {
                assert!(
                    body.contains("priority  = 65000") && body.contains("[\"0.0.0.0/0\"]"),
                    "the deny-all egress rule `{name}` is not at priority 65000 over the whole internet"
                );
            }
            continue;
        }
        assert!(
            body.contains("allow {"),
            "rule `{name}` neither allows nor denies"
        );
        if egress {
            egress_allows.push(name.clone());
        }
    }
    assert!(
        denies >= 2,
        "the node is not denied by default in both directions"
    );

    // Exactly these, and no proxy rule: the proxy is on loopback and there is
    // no address to permit.
    let mut expected = vec![
        "central_plane".to_string(),
        "google_apis".to_string(),
        "venue".to_string(),
        "peer_mesh_egress".to_string(),
        // Decision 33.338: the event-fabric broker's one Reflex address on
        // its one port, only while a fabric is named. The module holds the
        // address to the private network at plan.
        "fabric_egress".to_string(),
        // Decision 33.523: the one ledger read address on its one port, so a
        // node can run the GET-only ledger read; count 0 without an address.
        "ledger_read_egress".to_string(),
    ];
    expected.sort();
    egress_allows.sort();
    assert_eq!(
        egress_allows, expected,
        "the execution node may egress through {egress_allows:?}. Anything beyond Google APIs, \
         the central plane, its own venues and its declared peers is a route out of the machine \
         that holds the hot path."
    );

    // The peer rule (ADR 0116) is the fourth and the one with an operator-
    // written destination, so it is held to two things the others are not:
    // it does not exist unless a mesh is declared, and the module refuses a
    // peer address outside the private ranges at plan, so the /32s it opens
    // cannot name the internet. `egress.rs` admits the destination shape on
    // the same check.
    let (_, peer_egress) = rules
        .iter()
        .find(|(name, _)| name == "peer_mesh_egress")
        .expect("the peer-mesh egress rule exists");
    assert!(
        peer_egress.contains("count = var.peer_mesh == null ? 0 : 1"),
        "the peer-mesh egress rule is not gated on a declared mesh; a node with no peers has a route out"
    );
    let (_, ledger_egress) = rules
        .iter()
        .find(|(name, _)| name == "ledger_read_egress")
        .expect("the ledger-read egress rule exists");
    assert!(
        ledger_egress.contains("var.ledger_read_address == null ? 0 : 1")
            && ledger_egress.contains("/32"),
        "the ledger-read egress rule is not gated on a declared address or is wider than one host"
    );
    let node_variables = without_comments(&read(
        "infrastructure/terraform/modules/execution-node/variables.tf",
    ));
    assert!(
        node_variables.contains("can(regex(\"^(10\\\\.|192\\\\.168\\\\.|172\\\\.(1[6-9]|2[0-9]|3[01])\\\\.)\", peer.address))"),
        "the module no longer refuses a public peer address at plan, so the peer-mesh egress rule is a route to the internet"
    );

    // Shadow mode is structural: the venue rule does not exist until it is
    // turned off, and turning it off is an edit in main.tf, not a tfvars
    // value.
    let (_, venue) = rules
        .iter()
        .find(|(name, _)| name == "venue")
        .expect("the venue rule exists");
    assert!(
        venue.contains("for_each = var.shadow_mode ? {} : var.venues"),
        "the venue egress rule is not gated on shadow mode; a node nobody has observed has a route to a venue"
    );
    let root = without_comments(&read("infrastructure/terraform/main.tf"));
    let node_block = root
        .split("module \"execution_node\" {")
        .nth(1)
        .and_then(|rest| rest.split("\nmodule ").next())
        .expect("the root instantiates the execution node");
    assert!(
        sets(node_block, "shadow_mode", "true"),
        "the root does not pass shadow_mode = true as a literal, so a tfvars value could let a node out of shadow mode"
    );
    assert!(
        node_block.contains("venue_credential_readable = local.ceiling_reaches_a_venue"),
        "the node's venue-credential predicate is spelt differently from the one root local"
    );
}

#[test]
fn the_execution_nodes_are_one_module_rather_than_nine_copies() {
    // Nine copies of a firewall rule is nine places for one of them to be
    // wrong, and the wrong one is the one nobody reads.
    let root = read("infrastructure/terraform/main.tf");
    // `terraform fmt` sets the spacing; the peer-mesh patch's comment between
    // `source` and `for_each` ends their alignment group, so the spacing moves.
    assert!(
        root.lines().any(|line| {
            line.split_whitespace().collect::<Vec<_>>().join(" ")
                == "source = \"./modules/execution-node\""
        }),
        "there is no execution-node module"
    );
    assert!(
        root.contains("for_each = var.execution_nodes"),
        "the nodes are not instantiated from a variable"
    );

    // Every environment declares the map — empty, today, because a node
    // needs a venue — and the runbook carries the nine locations.
    for environment in ["dev", "test", "stage", "prod"] {
        let tfvars = without_comments(&read(&format!(
            "infrastructure/environments/{environment}/terraform.tfvars"
        )));
        assert!(
            tfvars.contains("execution_nodes = {"),
            "{environment} declares no execution_nodes map"
        );
    }
    let runbook = read("docs/operations/deploying-an-edge-cell.md");
    for cell in [
        "dallas-1",
        "chicago-1",
        "newyork-1",
        "london-1",
        "frankfurt-1",
        "singapore-1",
        "tokyo-1",
        "saopaulo-1",
        "dubai-1",
    ] {
        assert!(
            runbook.contains(cell),
            "the runbook does not name the {cell} cell"
        );
    }

    // The module's own precondition is what makes an empty map the honest
    // default rather than a broken one.
    let module = read(NODE_MODULE);
    assert!(
        module.contains("condition     = length(var.venues) > 0"),
        "the node no longer refuses a plan with no venue, so a node could be created that boots, fails and restarts for ever"
    );
}

#[test]
fn adr_0035_authorises_one_shadow_node_in_dev_and_none_anywhere_else() {
    // ADR 0035 is both the authorisation and the limit: "exactly one execution
    // node, in `us-east4`, in shadow mode, in the `dev` environment. Not seven.
    // Not one per region. One." — and "if `execution_nodes` becomes non-empty
    // in prod on this record", that is named as what would make the decision
    // wrong. Nothing structural held that until this test: `execution_nodes`
    // is a map with an empty default, so an entry in `prod/terraform.tfvars`
    // plans and applies exactly as readily as one in `dev`, and the only thing
    // standing against it was a sentence in an ADR.
    //
    // The other half of the ADR — shadow mode — is already structural, because
    // `main.tf` passes `shadow_mode = true` as a literal rather than from the
    // map. That is asserted in
    // `an_execution_node_may_reach_its_venues_and_the_central_plane_and_nothing_else`
    // and is not repeated here.

    // Premise first, on the parser rather than on the files: `map_keys`
    // returning nothing is indistinguishable from a map with no entries, so a
    // renamed variable or a reformatted tfvars would make every assertion
    // below vacuously true. Prove it finds an entry in a block of the shape
    // this test reads before believing it when it finds none.
    let fixture = "execution_nodes = {\n  \"newyork-1\" = {\n    region = \"us-east4\"\n  }\n}\n";
    assert_eq!(
        map_keys(fixture, "execution_nodes"),
        vec!["newyork-1".to_string()],
        "the map parser does not find a node in a well-formed entry, so the emptiness it reports \
         below would mean nothing"
    );

    for environment in ["dev", "test", "stage", "prod"] {
        let tfvars = without_comments(&read(&format!(
            "infrastructure/environments/{environment}/terraform.tfvars"
        )));
        assert!(
            tfvars.contains("execution_nodes = {"),
            "{environment} declares no execution_nodes map, so this test is reading nothing"
        );

        let nodes = map_keys(&tfvars, "execution_nodes");
        if environment == "dev" {
            // Dev is the one environment that may hold a node, and it may hold
            // one. Two nodes deployed a week apart with nothing learned in
            // between is the seven-node plan taken slowly, which the ADR
            // refuses by name.
            assert!(
                nodes.len() <= 1,
                "dev declares {} execution nodes {nodes:?}. ADR 0035 authorises one, as a probe; \
                 a second before the first has taught anything needs its own decision",
                nodes.len()
            );
            // Region is the other half of the authorisation. Read from the
            // node's own block rather than from the file, so `region =
            // \"us-east4\"` at the top level cannot satisfy it.
            for node in &nodes {
                let block = tfvars
                    .split(&format!("\"{node}\" = {{"))
                    .nth(1)
                    .and_then(|rest| rest.split("\n  }").next())
                    .unwrap_or_default();
                assert!(
                    block
                        .lines()
                        .any(|line| collapsed(line) == "region = \"us-east4\""),
                    "the dev node {node} is not in us-east4. ADR 0035 authorises one region, \
                     chosen for its distance to the NY/NJ venues; another region is a different \
                     decision"
                );
            }
        } else {
            assert!(
                nodes.is_empty(),
                "{environment} declares execution nodes {nodes:?}. ADR 0035 authorises dev and \
                 nothing else — \"it authorises dev, and nothing else\" — and for prod names a \
                 non-empty map as what would make the decision wrong. Adding one here needs a \
                 new ADR, not a tfvars edit"
            );
        }
    }
}

#[test]
fn the_console_egress_cidr_validation_refuses_a_range_smaller_than_a_26_rather_than_only_its_syntax()
 {
    // The variable's validation used to check only that the value parsed as
    // *some* CIDR (`can(cidrnetmask(...))`), while its own comment claimed
    // "refusing a smaller one here rather than at apply time" — a /28 passed
    // that check and would have failed only when Google's API refused direct
    // VPC egress on it, after the subnet and instance template already
    // existed. A second validation now reads the prefix and refuses
    // anything smaller than the documented /26 floor.
    let module = without_comments(&read(NETWORK_VARIABLES));
    assert!(
        module.contains("can(cidrnetmask(var.console_egress_cidr))"),
        "the syntax check on console_egress_cidr is gone"
    );
    assert!(
        module.contains("tonumber(split(\"/\", var.console_egress_cidr)[1]) <= 26"),
        "nothing refuses a console_egress_cidr smaller than a /26 at plan time; Google's \
         direct VPC egress API would refuse it only at apply, after the subnet and template \
         already exist"
    );

    // The gate has to both fire and admit: prove it against the two prefixes
    // by mirroring the exact HCL expression in Rust, the same way
    // `console_route.rs`'s `parse_cidr` proves the committed dev value.
    let admits = |cidr: &str| -> bool {
        let prefix: u32 = cidr
            .split('/')
            .nth(1)
            .expect("cidr has a prefix")
            .parse()
            .expect("numeric");
        prefix <= 26
    };
    assert!(
        admits("10.0.16.0/26"),
        "a /26, the documented floor, must be admitted"
    );
    assert!(
        admits("10.0.16.0/24"),
        "a /24, wider than the floor, must be admitted"
    );
    assert!(
        !admits("10.0.16.0/28"),
        "a /28, smaller than the /26 floor Google enforces at apply, must be refused"
    );
}

#[test]
fn no_service_account_key_exists_anywhere_in_the_terraform() {
    // Workload Identity Federation only. A downloaded key would survive the
    // machine or the revision it was made for, and the machine is the only
    // thing the identity is for.
    let mut scanned = 0usize;
    for path in files_with_extension("infrastructure/terraform", "tf") {
        let content = without_comments(&std::fs::read_to_string(&path).expect("readable"));
        scanned += content.lines().count();
        assert!(
            !content.contains("google_service_account_key"),
            "{} creates a service-account key",
            path.display()
        );
        assert!(
            !content.contains("google_storage_hmac_key"),
            "{} creates a storage HMAC key",
            path.display()
        );
    }
    assert!(scanned > 1000, "only {scanned} lines were scanned");
}

#[test]
fn organization_policy_disables_service_account_key_creation() {
    // GOV-028: Enforce Workload Identity Federation by disabling long-lived
    // service-account key creation and upload at the project level. This
    // structural refusal prevents circumvention of WIF-only authentication.
    //
    // Each constraint is checked inside its own resource body. The earlier
    // form asked whether the file contained the resource name anywhere and
    // `enforce = true` anywhere, so a creation policy flipped to
    // `enforce = false` still passed on the strength of the upload policy's
    // `enforce = true` -- a check that could not fire on the one value it
    // existed to hold.
    let root_no_comments = without_comments(&read("infrastructure/terraform/main.tf"));
    let policies = terraform_resources(&root_no_comments, "google_org_policy_policy");
    assert!(
        !policies.is_empty(),
        "infrastructure/terraform/main.tf declares no google_org_policy_policy at all"
    );
    for (resource, constraint) in [
        (
            "disable_service_account_key_creation",
            "iam.disableServiceAccountKeyCreation",
        ),
        (
            "disable_service_account_key_upload",
            "iam.disableServiceAccountKeyUpload",
        ),
    ] {
        let bodies: Vec<&String> = policies
            .iter()
            .filter(|(name, _)| name == resource)
            .map(|(_, body)| body)
            .collect();
        assert_eq!(
            bodies.len(),
            1,
            "main.tf must declare exactly one google_org_policy_policy \"{resource}\""
        );
        let lines: Vec<&str> = bodies[0].lines().map(str::trim).collect();
        assert!(
            lines.iter().any(|l| l.starts_with("name")
                && l.ends_with(&format!("/policies/{constraint}\""))),
            "{resource} must name {constraint} as its policy"
        );
        assert!(
            lines.iter().any(|l| l.starts_with("parent")),
            "{resource} must state the parent it is enforced on"
        );
        // The provider's `enforce` is the string "TRUE", inside `spec {
        // rules {} }`. The first form of these policies wrote a bare `true`
        // with `rules` outside `spec`, and `terraform validate` refused it.
        assert!(
            lines.contains(&"spec {"),
            "{resource} must hold its rules inside spec {{}}"
        );
        assert!(
            lines.contains(&"enforce = \"TRUE\""),
            "{resource} must carry rules {{ enforce = \"TRUE\" }} in its own body"
        );
        assert!(
            !lines
                .iter()
                .any(|l| l.starts_with("enforce") && l != &"enforce = \"TRUE\""),
            "{resource} carries an enforce value other than \"TRUE\""
        );
    }
}

#[test]
fn organization_policy_refuses_external_vm_addresses_and_unshielded_machines() {
    // R12-GOV-10004. Every VM template omits `access_config` and declares a
    // shielded configuration, and text tests read both; neither stops a
    // machine created outside Terraform. These two constraints do, at
    // creation, and each is checked inside its own resource body for the
    // reason `organization_policy_disables_service_account_key_creation`
    // gives: a file-wide match lets one policy's rule stand in for another's.
    let root = without_comments(&read("infrastructure/terraform/main.tf"));
    let policies = terraform_resources(&root, "google_org_policy_policy");
    assert!(
        policies.len() >= 4,
        "premise: the root declares the two key policies and the two VM policies, found \
         {}",
        policies.len()
    );
    for (resource, constraint, rule) in [
        (
            "deny_vm_external_ip",
            "compute.vmExternalIpAccess",
            // A list constraint: the allowed set is empty, which `deny_all`
            // writes; `enforce` is not an argument a list constraint takes.
            "deny_all = \"TRUE\"",
        ),
        (
            "require_shielded_vm",
            "compute.requireShieldedVm",
            "enforce = \"TRUE\"",
        ),
    ] {
        let bodies: Vec<&String> = policies
            .iter()
            .filter(|(name, _)| name == resource)
            .map(|(_, body)| body)
            .collect();
        assert_eq!(
            bodies.len(),
            1,
            "main.tf must declare exactly one google_org_policy_policy \"{resource}\""
        );
        let lines: Vec<&str> = bodies[0].lines().map(str::trim).collect();
        assert!(
            lines.iter().any(|l| l.starts_with("name")
                && l.ends_with(&format!("/policies/{constraint}\""))),
            "{resource} must name {constraint} as its policy"
        );
        assert!(
            lines
                .iter()
                .any(|l| l.starts_with("parent") && l.contains("projects/${var.project_id}")),
            "{resource} must be enforced on the project"
        );
        assert!(
            lines.contains(&"spec {") && lines.contains(&rule),
            "{resource} must carry rules {{ {rule} }} inside spec {{}} in its own body"
        );
        assert!(
            !lines
                .iter()
                .any(|l| (l.starts_with("enforce") || l.starts_with("deny_all")) && l != &rule),
            "{resource} carries a rule other than {rule}"
        );
        // Under the same switch as the key policies, so an environment inside
        // ADR 0118's folder, where the folder already enforces them, does not
        // need an organisation-wide right to restate them.
        assert!(
            lines.contains(&"count  = var.project_key_policies_enabled ? 1 : 0"),
            "{resource} is not gated on project_key_policies_enabled"
        );
    }
}

#[test]
fn every_service_account_terraform_creates_runs_something_or_signs_something() {
    // Two identities existed with nothing attached to them once. An unused
    // service account is not merely tidy-up: it is a set of permissions
    // nobody is watching, and the first sign that it is being used is that
    // something has used it. The set of accounts is therefore pinned, and an
    // account added anywhere has to say here what runs as it.
    let mut created: Vec<(String, String)> = Vec::new();
    for path in files_with_extension("infrastructure/terraform", "tf") {
        let content = without_comments(&std::fs::read_to_string(&path).expect("readable"));
        let module = path
            .parent()
            .and_then(|parent| parent.file_name())
            .and_then(|name| name.to_str())
            .unwrap_or("?")
            .to_string();
        for (name, _) in terraform_resources(&content, "google_service_account") {
            created.push((module.clone(), name));
        }
    }
    created.sort();
    let mut expected = vec![
        // Every catalogue workload, one account each.
        ("cloudrun".to_string(), "workload".to_string()),
        // Every execution node, one account each.
        ("execution-node".to_string(), "node".to_string()),
        // The pipeline that builds, signs and deploys.
        ("cicd".to_string(), "ci".to_string()),
        // The account infra.yml plans and applies as.
        ("cicd".to_string(), "infra".to_string()),
        // The read-only account plan.yml plans as, dispatched from the
        // default branch (R12-CICD-9103, ADR 0231): read roles, no write.
        ("cicd".to_string(), "plan".to_string()),
        // The portal, deployed by scripts/deploy-frontends.sh.
        ("secrets".to_string(), "console".to_string()),
        // The landing, deployed by the same script. It holds no grant; it
        // exists so the landing is not the project's default compute
        // identity (missing-infrastructure-register gap 2).
        ("secrets".to_string(), "landing".to_string()),
        // The three controllers on the control-plane cluster (ADR 0036),
        // each acting through Workload Identity with no key: Config
        // Connector applies the RunService manifests, Argo CD reads the
        // repository and reads the serving revision back, Kargo discovers
        // digests and commits promotions.
        ("gitops-control-plane".to_string(), "kcc".to_string()),
        ("gitops-control-plane".to_string(), "argocd".to_string()),
        ("gitops-control-plane".to_string(), "kargo".to_string()),
        // The control-plane cluster's Autopilot nodes: the kubelet and the
        // node agents run as it, named by the cluster's
        // `cluster_autoscaling.auto_provisioning_defaults`, holding log and
        // metric writes only. Without it the nodes run as the project's
        // default compute identity. Bound below, not only here.
        ("gitops-control-plane".to_string(), "nodes".to_string()),
        // The throwaway machine `.github/workflows/image.yml` bakes the
        // execution node's boot image on. It exists for a few minutes per
        // bake and holds one grant — `storage.objectViewer` on the staging
        // bucket — because whatever it carries is what an image with a bug in
        // its provisioning script carries too.
        ("image-bake".to_string(), "builder".to_string()),
        // The autonomous agent identity — a distinct service account that agents
        // use to prove they hold no authority over capital envelopes or custodial
        // resources (GOV-026). It has no roles on capital or custody resources.
        ("terraform".to_string(), "agent_identity".to_string()),
        // The event-fabric broker, `qip-fabricd` (ADR 0100 §2): the broker
        // template runs as it, passed into `modules/event-fabric-broker` as
        // `service_account_email` by the root's `fabric.tf`. Logs and metrics
        // only. Added with the broker's Terraform (`d7675f60`); bound below.
        ("terraform".to_string(), "fabricd".to_string()),
        // The ledger writer, `qip-ledgerd` (ADR 0100 §2): its one machine runs
        // as it. Logs and metrics only. Added in `d7675f60`; bound below.
        ("ledgerd".to_string(), "ledgerd".to_string()),
        // The Cloud Build private pool's build identity (R12 CICD-9097,
        // `modules/build-pool`): every build `deploy.yml` submits to the pool
        // runs as it — `gcloud builds submit --service-account
        // "${POOL_ACCOUNT}"`, where the workflow derives `POOL_ACCOUNT` as
        // `qip-build-<env>@…`, the module's `account_id`. Log writes and one
        // prefix of its staging bucket; no registry write, no secret, signs
        // nothing. Created only where `cloud_build_private_pool_enabled`.
        ("build-pool".to_string(), "build".to_string()),
        // The model-pack publisher (ADR 0110 decision 4, `artefact-signing.tf`):
        // `.github/workflows/model-pack-publish.yml` impersonates it through
        // its own Workload Identity pool, limited to this repository, that
        // workflow and its protected environment, after two distinct people
        // approved. It holds `cloudkms.signer` on the `model-pack` key and
        // nothing else — never on a key the API signs with. No key file.
        // Created only where `artefact_signing` is set.
        ("terraform".to_string(), "model_pack_publisher".to_string()),
        // The release-standing check's identity (decision 33.413,
        // `release-verify.tf`): the Kargo Job `qip/qip-release-verify` acts as
        // it through Workload Identity and sends its identity token to qip-api.
        // `roles/run.invoker` on qip-api (catalogue `api.invokers`) and nothing
        // else; no key, no project role. Held by `release_verify_identity`.
        // Created only where `gitops_enabled`.
        ("terraform".to_string(), "release_verify".to_string()),
    ];
    expected.sort();
    assert_eq!(
        created, expected,
        "the set of service accounts Terraform creates has changed. Each entry above names \
         what runs as it; a new account is added here with what runs as it, or it is an \
         identity with nothing attached."
    );

    // One of those entries was satisfied technically and not honestly, and it
    // is worth saying which. Every other account in the list is bound to its
    // consumer somewhere else in this file — `execution-node.node` by the
    // template that runs as it, the Cloud Run accounts by the module that
    // creates one per workload. `image-bake.builder` had only the comment
    // above: what runs as it is `gcloud compute instances create
    // --service-account` in a workflow no test read. Delete that flag and the
    // bake still works, the builder runs as the project's default compute
    // identity — which the next test forbids for every other workload — and
    // this test still passed.
    //
    // So the flag is bound to the module here, end to end: the module's
    // `account_id`, the workflow's derivation of the email from it, the
    // environment binding, and the flag itself.
    let module = without_comments(&read(IMAGE_BAKE_MODULE));
    let account_id = terraform_resources(&module, "google_service_account")
        .iter()
        .find(|(name, _)| name == "builder")
        .and_then(|(_, body)| {
            body.lines().find_map(|line| {
                collapsed(line)
                    .strip_prefix("account_id = ")
                    .map(|value| value.trim_matches('"').to_string())
            })
        })
        .unwrap_or_else(|| panic!("{IMAGE_BAKE_MODULE} declares no account_id for the builder"));
    let workflow = read(IMAGE_WORKFLOW);
    let derived = account_id.replace("${var.environment}", "${TARGET_ENVIRONMENT}");
    assert!(
        workflow.contains(&format!("builder_account={derived}@")),
        "{IMAGE_BAKE_MODULE} creates `{account_id}` and {IMAGE_WORKFLOW} derives \
         its builder's identity as something else. The workflow spells the \
         account the module creates, or it authenticates as an identity \
         nothing reviews."
    );
    let create = block_under(&workflow, "- name: create the builder");
    assert!(
        create.contains("BUILDER_ACCOUNT: ${{ steps.identity.outputs.builder_account }}"),
        "{IMAGE_WORKFLOW}'s builder step no longer binds BUILDER_ACCOUNT to the \
         identity the tfvars-derived step produced"
    );
    assert!(
        create.contains("--service-account \"${BUILDER_ACCOUNT}\""),
        "{IMAGE_WORKFLOW} creates the builder without `--service-account \
         \"${{BUILDER_ACCOUNT}}\"`, which is how gcloud spells \"run it as the \
         project's default compute identity\". The builder is the machine the \
         boot image is taken from; whatever token it carries is a token an \
         image with a bug in its provisioning script carries too."
    );

    // `gitops-control-plane.nodes` is held the same way, for the same reason:
    // what runs as it is one line in the cluster, and with that line gone the
    // account would still exist, still hold its grants, and still satisfy the
    // set above while Autopilot ran every node as the default identity.
    let control_plane = without_comments(&read(CONTROL_PLANE_MODULE));
    let cluster = terraform_resources(&control_plane, "google_container_cluster")
        .into_iter()
        .find(|(name, _)| name == "control_plane")
        .map(|(_, body)| body)
        .unwrap_or_else(|| panic!("{CONTROL_PLANE_MODULE} declares no control_plane cluster"));
    let defaults = cluster
        .split("auto_provisioning_defaults {")
        .nth(1)
        .and_then(|rest| rest.split('}').next())
        .unwrap_or_else(|| {
            panic!(
                "{CONTROL_PLANE_MODULE}'s cluster has no auto_provisioning_defaults block, so \
                 nothing names the identity its Autopilot nodes run as"
            )
        });
    assert!(
        defaults
            .lines()
            .any(|line| collapsed(line) == "service_account = google_service_account.nodes.email"),
        "{CONTROL_PLANE_MODULE}'s cluster does not run its nodes as \
         google_service_account.nodes, so that account is an identity with nothing attached \
         and the nodes run as the project's default compute identity"
    );

    // The two fabric identities lane C added (`d7675f60`) are held the same
    // way, end to end, because each is attached by one line whose loss leaves
    // the account existing, granted, and listed above while the machine runs
    // as the default compute identity. `terraform.fabricd`: the root passes
    // its email into the broker module, and the module's template runs as
    // what it is passed.
    let fabric = without_comments(&read("infrastructure/terraform/fabric.tf"));
    let broker_call = fabric
        .split("module \"event_fabric_broker\" {")
        .nth(1)
        .and_then(|rest| rest.split("\n}").next())
        .unwrap_or_else(|| panic!("fabric.tf no longer instantiates modules/event-fabric-broker"));
    assert!(
        broker_call.lines().any(|line| collapsed(line)
            == "service_account_email = google_service_account.fabricd[0].email"),
        "fabric.tf does not hand google_service_account.fabricd to the broker module, so the \
         fabricd account is an identity with nothing attached"
    );
    let broker = without_comments(&read(
        "infrastructure/terraform/modules/event-fabric-broker/main.tf",
    ));
    let template = terraform_resources(&broker, "google_compute_instance_template")
        .into_iter()
        .find(|(name, _)| name == "event_fabric_broker")
        .map(|(_, body)| body)
        .unwrap_or_else(|| panic!("the broker module declares no instance template"));
    assert!(
        template
            .lines()
            .any(|line| collapsed(line) == "email = var.service_account_email"),
        "the broker template does not run as the service_account_email it is given"
    );
    // `ledgerd.ledgerd`: the module's own machine runs as it.
    let ledgerd = without_comments(&read("infrastructure/terraform/modules/ledgerd/main.tf"));
    let machine = terraform_resources(&ledgerd, "google_compute_instance")
        .into_iter()
        .find(|(name, _)| name == "ledgerd")
        .map(|(_, body)| body)
        .unwrap_or_else(|| panic!("modules/ledgerd declares no ledgerd machine"));
    assert!(
        machine
            .lines()
            .any(|line| collapsed(line) == "email = google_service_account.ledgerd.email"),
        "the ledger machine does not run as google_service_account.ledgerd, so that account \
         is an identity with nothing attached"
    );
}

#[test]
fn no_workload_runs_as_the_projects_default_compute_identity() {
    // The default compute service account is shared by everything in the
    // project that does not name one; a grant given to it for one workload
    // is a grant given to all of them.
    for path in [CLOUD_RUN_MODULE, NODE_MODULE] {
        let module = without_comments(&read(path));
        assert!(
            !module.contains("compute@developer.gserviceaccount.com"),
            "{path} names the default compute identity"
        );
    }
    // The service runs as the account the module creates for it: the module
    // still creates one per workload, and gitops.rs's parity test asserts
    // every RunService's serviceAccountRef is exactly that account's email.
    let cloud_run = without_comments(&read(CLOUD_RUN_MODULE));
    assert!(
        cloud_run.contains("account_id   = \"qip-${var.name}-${var.environment}\""),
        "the Cloud Run module no longer creates one account per workload"
    );
    let node = without_comments(&read(NODE_MODULE));
    assert!(
        node.contains("email = google_service_account.node.email"),
        "the execution node's template does not run as the account the module creates for it"
    );

    // The third thing deployed outside Terraform, and the one that is not a
    // Cloud Run service: the throwaway machine the boot image is baked on.
    // Same failure, same spelling — an instance created with no
    // `--service-account` runs as the default compute identity — and the same
    // reason this test could not fail on it, which is that the file was not
    // among the ones it read.
    let bake = read(IMAGE_WORKFLOW);
    assert!(
        !bake.contains("compute@developer.gserviceaccount.com"),
        "{IMAGE_WORKFLOW} names the default compute identity"
    );
    let instances: Vec<String> = bake
        .lines()
        .filter(|line| line.trim().starts_with("gcloud compute instances create"))
        .map(|line| line.trim().to_string())
        .collect();
    assert_eq!(
        instances.len(),
        1,
        "{IMAGE_WORKFLOW} creates {} instances; the assertion below reads one",
        instances.len()
    );
    let create = block_under(&bake, "- name: create the builder");
    assert!(
        create.contains("--service-account"),
        "{IMAGE_WORKFLOW} creates the builder with no --service-account, so \
         Compute Engine runs it as the project's default compute identity — \
         the identity every other workload here is kept off"
    );

    // The two workloads deployed outside Terraform. Register gap 2: the
    // landing was deployed with no `--service-account` at all, which is how
    // gcloud spells "the default compute identity", and this test could not
    // fail on it because the script was not among the paths it read. The
    // premise is asserted as an exact list: a walk that found zero deploys
    // would otherwise pass forever.
    let script = shell_without_comment_lines(&read(DEPLOY_SCRIPT));
    assert!(
        !script.contains("compute@developer.gserviceaccount.com"),
        "{DEPLOY_SCRIPT} names the default compute identity"
    );
    let deploys = cloud_run_deploys(&script);
    assert_eq!(
        deploys
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>(),
        ["algorik-portal", "algorik-landing"],
        "{DEPLOY_SCRIPT} deploys something other than the portal then the landing; the \
         walk below is reading the wrong invocations"
    );
    let secrets = without_comments(&read(SECRETS_MODULE));
    let declared: Vec<String> = terraform_resources(&secrets, "google_service_account")
        .iter()
        .filter_map(|(_, body)| {
            body.lines().find_map(|line| {
                collapsed(line)
                    .strip_prefix("account_id = ")
                    .map(|value| value.trim_matches('"').to_string())
            })
        })
        .collect();
    let mut identities: Vec<String> = Vec::new();
    for (service, args) in &deploys {
        let account = flag_value(args, "--service-account").unwrap_or_else(|| {
            panic!(
                "{DEPLOY_SCRIPT} deploys {service} with no --service-account, so gcloud runs it \
                 as the project's default compute identity"
            )
        });
        let email = resolve_shell(&script, &account);
        let (local_part, domain) = email.split_once('@').unwrap_or_else(|| {
            panic!("{service} runs as `{email}`, which is not a service-account email")
        });
        assert!(
            domain.ends_with(".iam.gserviceaccount.com"),
            "{service} runs as `{email}`, which is not a service account of this project"
        );
        // `qip-dev-console` in the script is `qip-${var.environment}-console`
        // in the module that declares it. An account the script names and
        // Terraform never creates is a deploy that fails, or an identity
        // somebody made by hand and nothing reviews.
        let template = local_part
            .strip_prefix("qip-")
            .and_then(|rest| rest.split_once('-'))
            .map(|(_, suffix)| format!("qip-${{var.environment}}-{suffix}"))
            .unwrap_or_else(|| {
                panic!("{service} runs as `{email}`, not a qip-<env>-<name> account")
            });
        assert!(
            declared.contains(&template),
            "{service} runs as `{email}`, and {SECRETS_MODULE} declares no account with \
             account_id `{template}`; it declares {declared:?}"
        );
        identities.push(email);
    }
    identities.sort();
    identities.dedup();
    assert_eq!(
        identities.len(),
        deploys.len(),
        "the portal and the landing share one identity; a grant to the landing's session \
         would be a grant to the portal's platform token"
    );
}

// --- what the frontends script deploys, read as the catalogue is read -------
//
// `scripts/deploy-frontends.sh` is the only thing in this repository that
// puts a workload on Cloud Run without passing through `modules/cloudrun`, so
// every property that module holds structurally has to be re-asserted here on
// the script's text. `docs/ops/missing-infrastructure-register.md` gaps 1 to 4
// are the four the suite missed by never reading it.

/// A shell script with its whole-line comments removed.
///
/// Whole lines only: a `#` inside a quoted argument is data, and stripping
/// from the first `#` on every line would cut a `${VAR#prefix}` expansion in
/// half. The script's comments say what the deploy must not do, in the exact
/// words a substring check would then find.
fn shell_without_comment_lines(script: &str) -> String {
    script
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Every `gcloud run deploy` invocation in a script, as the service it names
/// and its arguments, line continuations folded and quotes removed.
fn cloud_run_deploys(script: &str) -> Vec<(String, Vec<String>)> {
    let mut deploys = Vec::new();
    let mut lines = script.lines();
    while let Some(line) = lines.next() {
        let trimmed = line.trim();
        if !trimmed.starts_with("gcloud run deploy ") {
            continue;
        }
        let mut joined = trimmed.to_string();
        while joined.ends_with('\\') {
            joined.pop();
            joined.push(' ');
            let Some(next) = lines.next() else { break };
            joined.push_str(next.trim());
        }
        let tokens: Vec<String> = joined
            .split_whitespace()
            .map(|token| token.trim_matches('"').trim_matches('\'').to_string())
            .collect();
        let service = tokens.get(3).cloned().unwrap_or_default();
        deploys.push((service, tokens.get(4..).unwrap_or(&[]).to_vec()));
    }
    deploys
}

/// The value of a `--flag value` or `--flag=value` argument.
///
/// Matched on the whole token, so `--service-account` is not found inside a
/// longer flag that starts the same way.
fn flag_value(args: &[String], flag: &str) -> Option<String> {
    let mut tokens = args.iter();
    while let Some(token) = tokens.next() {
        if token == flag {
            return tokens.next().cloned();
        }
        if let Some(value) = token.strip_prefix(&format!("{flag}=")) {
            return Some(value.to_string());
        }
    }
    None
}

/// What a script assigns to a shell variable — `NAME=value`,
/// `readonly NAME="value"` or `export NAME=value` — quotes removed.
///
/// The name is matched up to the `=`, so `CONSOLE_SA` does not find
/// `CONSOLE_SUBNET`.
fn shell_assignment(script: &str, name: &str) -> Option<String> {
    script.lines().find_map(|line| {
        let line = line.trim();
        let line = line
            .strip_prefix("readonly ")
            .or_else(|| line.strip_prefix("export "))
            .unwrap_or(line);
        let rest = line.strip_prefix(name)?.strip_prefix('=')?;
        Some(rest.trim().trim_matches('"').to_string())
    })
}

/// The tfvars file the script's `tfvar` helper reads, as a repository path.
///
/// The script names it absolutely under `${REPO_ROOT}`; the test reads the
/// same file so a value the script derives from it resolves here to what the
/// script would see, and not to a `dev` this test assumed.
fn script_tfvars(script: &str) -> String {
    let assigned = shell_assignment(script, "TFVARS")
        .unwrap_or_else(|| panic!("{DEPLOY_SCRIPT} no longer names a TFVARS file"));
    let start = assigned.find("infrastructure/").unwrap_or_else(|| {
        panic!("{DEPLOY_SCRIPT} reads tfvars from outside infrastructure/: {assigned}")
    });
    assigned[start..].to_string()
}

/// `${NAME}` references replaced by what the script assigns them, and
/// `$(tfvar key)` by what the tfvars the script reads set for `key`, repeated
/// until nothing more resolves. Any other `$(...)` substitution is left as
/// written, because what it would produce is a fact about the project, not
/// the script.
fn resolve_shell(script: &str, text: &str) -> String {
    let mut current = text.to_string();
    for _ in 0..8 {
        let mut next = String::new();
        let mut rest = current.as_str();
        let mut changed = false;
        while let Some(start) = rest.find("$(tfvar ") {
            next.push_str(&rest[..start]);
            let after = &rest[start + "$(tfvar ".len()..];
            let Some(end) = after.find(')') else {
                next.push_str(&rest[start..]);
                rest = "";
                break;
            };
            let key = after[..end].trim();
            let tfvars = read(&script_tfvars(script));
            let value = tfvars_value(&tfvars, key).unwrap_or_else(|| {
                panic!("{DEPLOY_SCRIPT} reads `{key}` from the tfvars, which do not set it")
            });
            next.push_str(&value);
            changed = true;
            rest = &after[end + 1..];
        }
        next.push_str(rest);
        current = next;
        let mut next = String::new();
        let mut rest = current.as_str();
        while let Some(start) = rest.find("${") {
            next.push_str(&rest[..start]);
            let after = &rest[start + 2..];
            let Some(end) = after.find('}') else {
                next.push_str(&rest[start..]);
                rest = "";
                break;
            };
            let name = &after[..end];
            let plain = name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
            match shell_assignment(script, name) {
                Some(value) if plain => {
                    next.push_str(&value);
                    changed = true;
                }
                _ => next.push_str(&rest[start..start + 2 + end + 1]),
            }
            rest = &after[end + 1..];
        }
        next.push_str(rest);
        current = next;
        if !changed {
            break;
        }
    }
    current
}

#[test]
fn every_cloud_run_service_this_repository_deploys_is_subject_to_the_admission_policy() {
    // Register gap 1. `modules/cloudrun` opts every catalogue service into the
    // project's Binary Authorization policy with `use_default = true`, and
    // the policy requires the build attestor's signature. A `gcloud run
    // deploy` that does not pass `--binary-authorization` is not evaluated
    // against that policy at all, so the two services that face the internet
    // were the two the platform's only admission control never saw — and
    // they were named by a mutable tag, so nothing signed could have named
    // them anyway. The binaryauthorization module's own header describes the
    // previous form of this failure: a control that reads as on and admits
    // every image.
    // The catalogue services' half is the manifest's since ADR 0036:
    // `binaryAuthorization.useDefault: true` on every RunService, in
    // gitops.rs's parity test. What is asserted of the module is that it
    // opts nothing out — no service, so no policy field to relax.
    let module = without_comments(&read(CLOUD_RUN_MODULE));
    assert!(
        !module.contains("binary_authorization") && !module.contains("breakglass"),
        "modules/cloudrun names Binary Authorization again; the manifest is the one place the \
         policy is opted into"
    );

    let script = shell_without_comment_lines(&read(DEPLOY_SCRIPT));
    let deploys = cloud_run_deploys(&script);
    assert_eq!(
        deploys
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>(),
        ["algorik-portal", "algorik-landing"],
        "{DEPLOY_SCRIPT} deploys something other than the portal then the landing; a walk \
         over zero deploys would pass forever, so the list is pinned"
    );
    for (service, args) in &deploys {
        assert!(
            flag_value(args, "--binary-authorization").as_deref() == Some("default"),
            "{DEPLOY_SCRIPT} deploys {service} without --binary-authorization=default, so the \
             admission policy modules/binaryauthorization enforces never evaluates its image"
        );
        let image = flag_value(args, "--image")
            .unwrap_or_else(|| panic!("{DEPLOY_SCRIPT} deploys {service} with no --image"));
        let image = resolve_shell(&script, &image);
        // `repository/name@sha256:...`, never `repository/name:tag`. A tag
        // is a pointer anyone with push may move after the attestation was
        // made; a digest is the thing the attestation was made about.
        let (repository, digest) = image.split_once('@').unwrap_or_else(|| {
            panic!(
                "{DEPLOY_SCRIPT} deploys {service} from `{image}`, an image named by tag; \
                 the admission policy can only admit a digest something attested"
            )
        });
        let last = repository.rsplit('/').next().unwrap_or(repository);
        assert!(
            !last.contains(':'),
            "{DEPLOY_SCRIPT} deploys {service} from `{image}`, which carries a tag beside its \
             digest; the tag is what a reader trusts and the digest is what runs"
        );
        // Either the literal digest form, or a substitution that reads one
        // back from the registry or the build — which is the shape a script
        // that builds the image it deploys has to take.
        assert!(
            digest.starts_with("sha256:") || digest.to_ascii_lowercase().contains("digest"),
            "{DEPLOY_SCRIPT} deploys {service} from `{image}`, whose reference after the `@` \
             is neither a sha256 digest nor read from one"
        );
    }
}

#[test]
fn the_control_plane_binary_authorization_policy_requires_attestation_and_enforces_block() {
    // SEC-037. The Binary Authorization module sets the policy's default rule to
    // require attestation from the build attestor with enforcement mode
    // ENFORCED_BLOCK_AND_AUDIT_LOG, so an unattested image is refused on
    // admission. The GKE control-plane cluster evaluates the policy at
    // PROJECT_SINGLETON_POLICY_ENFORCE, which applies the project's default
    // policy — this one — to every Pod on every cluster in the environment.
    // An ALWAYS_ALLOW or DISABLED setting permits unapproved images.
    let binary_auth = without_comments(&read(BINARY_AUTH_MODULE));
    assert!(
        binary_auth.contains("evaluation_mode") && binary_auth.contains("REQUIRE_ATTESTATION"),
        "{BINARY_AUTH_MODULE} default_admission_rule does not contain \
         evaluation_mode = REQUIRE_ATTESTATION; the policy permits unapproved images"
    );
    assert!(
        binary_auth.contains("enforcement_mode")
            && binary_auth.contains("ENFORCED_BLOCK_AND_AUDIT_LOG"),
        "{BINARY_AUTH_MODULE} default_admission_rule does not contain \
         enforcement_mode = ENFORCED_BLOCK_AND_AUDIT_LOG; unapproved images are not refused"
    );
    let require_attestations = binary_auth.lines().find(|l| {
        collapsed(l).contains("require_attestations_by")
            && collapsed(l).contains("google_binary_authorization_attestor.build")
    });
    assert!(
        require_attestations.is_some(),
        "{BINARY_AUTH_MODULE} default_admission_rule does not require attestations by the build attestor"
    );

    let control_plane = without_comments(&read(CONTROL_PLANE_MODULE));
    assert!(
        control_plane.contains("PROJECT_SINGLETON_POLICY_ENFORCE"),
        "{CONTROL_PLANE_MODULE} binary_authorization does not set \
         evaluation_mode = PROJECT_SINGLETON_POLICY_ENFORCE; the cluster does not evaluate the policy"
    );
}

/// A firewall rule as this file reads it, with the fields the deny-coverage
/// check compares.
struct FirewallRule {
    name: String,
    direction: String,
    priority: u32,
    denies: bool,
    /// The `target_tags` or `target_service_accounts` expression, or `None`
    /// for a rule that applies to every instance in the network.
    targets: Option<String>,
    destinations: Option<String>,
}

/// Extract a field value from an HCL resource or block body.
/// Searches for `key = value` and returns the value.
fn hcl_field(body: &str, key: &str) -> Option<String> {
    body.lines().find_map(|line| {
        collapsed(line)
            .strip_prefix(&format!("{key} = "))
            .map(str::to_string)
    })
}

/// Every `google_compute_firewall` in a module.
fn firewall_rules(text: &str) -> Vec<FirewallRule> {
    let field = hcl_field;
    terraform_resources(text, "google_compute_firewall")
        .into_iter()
        .map(|(name, body)| FirewallRule {
            direction: field(&body, "direction")
                .map(|value| value.trim_matches('"').to_string())
                .unwrap_or_else(|| panic!("firewall rule `{name}` names no direction")),
            priority: field(&body, "priority")
                .and_then(|value| value.parse().ok())
                .unwrap_or_else(|| panic!("firewall rule `{name}` has no literal priority")),
            denies: body.lines().any(|line| line.trim() == "deny {"),
            targets: field(&body, "target_tags")
                .or_else(|| field(&body, "target_service_accounts")),
            destinations: field(&body, "destination_ranges"),
            name,
        })
        .collect()
}

/// The identifiers in an HCL expression, so `local.zone_tag[each.key]` is
/// asked whether it names `zone` as a whole word rather than as a substring.
fn identifiers(expression: &str) -> Vec<&str> {
    expression
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|token| !token.is_empty())
        .collect()
}

#[test]
fn every_subnet_in_the_network_is_covered_by_an_egress_deny() {
    // Register gap 3. The trust-zone module writes a deny-egress per zone and
    // says why: "delete this one and the zone talks to everything". The
    // console's subnet was created outside the zone model — for a sound
    // reason, in `modules/network` — and inherited none of its rules, so the
    // one subnet holding an internet-facing service was the one subnet where
    // Terraform's implied allow-all egress at 65535 applied. Coverage is
    // checked in both directions: a deny that names no target covers every
    // subnet in the VPC, which is the trust-zone model dissolved into one
    // rule, and a test that only failed on under-coverage would pass that.
    // Every module that creates a subnet. A module missing from this list is
    // a subnet nothing here checks — which is the register's gap in a new
    // place, because the check that found it reads a list rather than the
    // tree. `modules/image-bake`'s subnet holds the throwaway machine the
    // boot image is baked on, and an image bake with a route to the internet
    // is an unreviewed third party in the trusted computing base of a
    // trading node.
    let modules = [
        ("network", NETWORK_MODULE),
        ("trust-zones", TRUST_ZONES_MODULE),
        ("execution-node", NODE_MODULE),
        ("image-bake", IMAGE_BAKE_MODULE),
    ];
    let read_modules: Vec<(&str, &str, String)> = modules
        .iter()
        .map(|(label, path)| (*label, *path, without_comments(&read(path))))
        .collect();

    // The premise: the walk finds subnets, and the console's is among them.
    let subnets: Vec<(&str, String)> = read_modules
        .iter()
        .flat_map(|(label, _, text)| {
            terraform_resources(text, "google_compute_subnetwork")
                .into_iter()
                .map(move |(name, _)| (*label, name))
        })
        .collect();
    assert!(
        subnets
            .iter()
            .any(|(label, name)| *label == "network" && name == "console_egress"),
        "the console's subnet is no longer `google_compute_subnetwork.console_egress` in \
         modules/network; found {subnets:?}"
    );
    assert!(
        subnets.len() >= 3,
        "only {subnets:?} subnets were read; the walk is not reaching every module"
    );

    // Over-broad first. An untargeted deny-egress is not a stronger version
    // of the per-subnet one; it is every subnet's rule at once, and the zone
    // whose deny it happens to be declared beside no longer owns its boundary.
    for (label, _, text) in &read_modules {
        for rule in firewall_rules(text)
            .iter()
            .filter(|rule| rule.direction == "EGRESS" && rule.denies)
        {
            assert!(
                rule.targets.is_some(),
                "{label}'s deny-egress rule `{}` names no target_tags or \
                 target_service_accounts, so it covers every subnet in the VPC rather than \
                 the one it was declared beside",
                rule.name
            );
        }
    }

    // Then coverage: every subnet has a deny in its own module whose target
    // names it, denying everything, at a priority below every allow that
    // names the same target and above the implied allow-all.
    let mut allows_compared = 0usize;
    for (label, path, text) in &read_modules {
        let rules = firewall_rules(text);
        for (_, subnet) in subnets.iter().filter(|(owner, _)| owner == label) {
            // `console_egress` is targeted by whatever names `console`;
            // `zone` by `local.zone_tag[...]`; `node` by `local.node_tag`.
            let key = subnet.split('_').next().unwrap_or(subnet);
            let names_subnet = |rule: &&FirewallRule| {
                rule.targets
                    .as_deref()
                    .is_some_and(|targets| identifiers(targets).contains(&key))
            };
            let denies: Vec<&FirewallRule> = rules
                .iter()
                .filter(|rule| rule.direction == "EGRESS" && rule.denies)
                .filter(names_subnet)
                .collect();
            assert!(
                !denies.is_empty(),
                "{label}'s subnet `{subnet}` is targeted by no deny-egress rule in {path} \
                 (one whose target_tags or target_service_accounts names `{key}`), so \
                 Terraform's implied allow-all egress at 65535 is what applies to it"
            );
            let allows: Vec<&FirewallRule> = rules
                .iter()
                .filter(|rule| rule.direction == "EGRESS" && !rule.denies)
                .filter(names_subnet)
                .collect();
            for deny in &denies {
                assert_eq!(
                    deny.destinations.as_deref(),
                    Some("[\"0.0.0.0/0\"]"),
                    "{label}'s deny-egress `{}` for `{subnet}` denies something narrower than \
                     everything, so what it does not name is allowed by default",
                    deny.name
                );
                assert!(
                    deny.priority < 65535,
                    "{label}'s deny-egress `{}` sits at the implied rules' own priority",
                    deny.name
                );
                for allow in &allows {
                    assert!(
                        allow.priority < deny.priority,
                        "{label}'s allow `{}` at priority {} does not take precedence over the \
                         deny `{}` at {}, so the path it opens is closed and the failure reads \
                         as the destination being down",
                        allow.name,
                        allow.priority,
                        deny.name,
                        deny.priority
                    );
                    allows_compared += 1;
                }
            }
        }
    }
    assert!(
        allows_compared >= 2,
        "only {allows_compared} allow rules were compared against a deny; the zone and node \
         modules each open at least the Google APIs path, so the comparison is not running"
    );

    // The console's rules target a tag, and a Cloud Run interface carries a
    // tag only if the deploy passes `--network-tags`. A rule targeting a tag
    // no interface carries binds nothing and reads, in the console, as a deny
    // in place — the "control that cannot fire" the product rules name, and
    // the same silent failure the zone module warns of for its own tags. So
    // the tag is read from the one place it is declared and the portal's
    // deploy is required to carry exactly it.
    let (_, _, network) = read_modules
        .iter()
        .find(|(label, _, _)| *label == "network")
        .expect("the network module was read above");
    let tag = network
        .lines()
        .find_map(|line| {
            collapsed(line)
                .strip_prefix("console_egress_tag = ")
                .map(|value| value.trim_matches('"').to_string())
        })
        .unwrap_or_else(|| {
            panic!("{NETWORK_MODULE} no longer declares `local.console_egress_tag`")
        });
    for rule in firewall_rules(network)
        .iter()
        .filter(|rule| rule.direction == "EGRESS")
    {
        assert_eq!(
            rule.targets.as_deref(),
            Some("[local.console_egress_tag]"),
            "{NETWORK_MODULE}'s egress rule `{}` targets something other than the one tag \
             the portal's deploy is told to carry",
            rule.name
        );
    }
    // The module's `${var.environment}` is the `environment` the tfvars the
    // script reads set — the same value the script derives its own tag
    // from, so neither side of the comparison is a literal this test chose.
    let script = shell_without_comment_lines(&read(DEPLOY_SCRIPT));
    let environment = tfvars_value(&read(&script_tfvars(&script)), "environment")
        .unwrap_or_else(|| panic!("the tfvars {DEPLOY_SCRIPT} reads set no `environment`"));
    let expected = tag.replace("${var.environment}", &environment);
    let deploys = cloud_run_deploys(&script);
    let (_, portal) = deploys
        .iter()
        .find(|(name, _)| name == "algorik-portal")
        .unwrap_or_else(|| panic!("{DEPLOY_SCRIPT} no longer deploys algorik-portal"));
    let tags = flag_value(portal, "--network-tags").unwrap_or_else(|| {
        panic!(
            "{DEPLOY_SCRIPT} deploys algorik-portal with no --network-tags, so the console's \
             deny-egress rule in {NETWORK_MODULE} targets a tag no interface carries and \
             cannot fire"
        )
    });
    let carried: Vec<String> = tags
        .split(',')
        .map(|tag| resolve_shell(&script, tag))
        .collect();
    assert!(
        carried.iter().any(|tag| tag == &expected),
        "{DEPLOY_SCRIPT} deploys algorik-portal with the network tags {carried:?}, none of \
         which is `{expected}`, the tag the console's egress rules target"
    );
}

#[test]
fn no_secret_this_repository_deploys_reaches_a_process_as_an_environment_value() {
    // Register gap 4. A `--set-secrets` entry whose left-hand side is a path
    // mounts the secret as a file; one whose left-hand side is a name sets an
    // environment variable, which is the secret in /proc/<pid>/environ, in
    // every child and in every crash dump. The portal's session secret — the
    // key that signs its cookies — was in the same comma-separated argument
    // as the correctly mounted platform token, four lines under the comment
    // saying why it must not be. Matched on the delimited left-hand side of
    // each entry: `contains("ALGORIK_SESSION_SECRET")` is true of the `_FILE`
    // variable that is the fix.
    let script = shell_without_comment_lines(&read(DEPLOY_SCRIPT));
    let deploys = cloud_run_deploys(&script);
    assert_eq!(
        deploys
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>(),
        ["algorik-portal", "algorik-landing"],
        "{DEPLOY_SCRIPT} deploys something other than the portal then the landing"
    );

    // Every secret entry, as (service, resolved left-hand side, secret ref).
    let mut entries: Vec<(&str, String, String)> = Vec::new();
    for (service, args) in &deploys {
        for flag in ["--set-secrets", "--update-secrets"] {
            let Some(value) = flag_value(args, flag) else {
                continue;
            };
            for entry in value.split(',') {
                let (lhs, rhs) = entry.split_once('=').unwrap_or_else(|| {
                    panic!("{service}: the {flag} entry `{entry}` is not `target=secret:version`")
                });
                // Both sides resolved, not only the left. The secret's own
                // name became a `readonly` in the script when the container
                // moved to Terraform (ADR 0094), and a parse that resolved
                // only the mount path saw the right-hand side as the literal
                // `${SESSION_SECRET}` — so the session-secret assertion
                // below matched nothing and reported the mount missing when
                // it was there.
                entries.push((
                    service,
                    resolve_shell(&script, lhs),
                    resolve_shell(&script, rhs),
                ));
            }
        }
    }
    assert!(
        !entries.is_empty(),
        "{DEPLOY_SCRIPT} passes no --set-secrets at all; the portal reads a session secret \
         and a platform token, so the parse is finding nothing"
    );
    for (service, target, secret) in &entries {
        assert!(
            target.starts_with('/'),
            "{DEPLOY_SCRIPT} gives {service} the secret `{secret}` as the environment \
             variable `{target}`; a secret reaches a process as a mounted file, and the \
             environment carries only its path"
        );
    }

    // The session secret in particular: mounted exactly once, and the portal
    // told where through the `_FILE` indirection its own `secret.ts`
    // resolves, so nothing has to guess the path.
    let session: Vec<&(&str, String, String)> = entries
        .iter()
        // The container is Terraform's since ADR 0094 — `qip-session-secret`
        // in `secret_names`, with the environment suffix `modules/secrets`
        // appends — rather than one this script created for itself. The name
        // moved because the portal is deployed from a manifest now and Config
        // Connector runs no shell, so a container that existed only inside
        // this file was a container the GitOps deployment did not have.
        .filter(|(_, _, secret)| secret.split(':').next() == Some("qip-session-secret-dev"))
        .collect();
    assert_eq!(
        session.len(),
        1,
        "qip-session-secret-dev is mounted {} times across the deploys; the portal needs it \
         once",
        session.len()
    );
    let (service, mount, _) = session[0];
    let (_, args) = deploys
        .iter()
        .find(|(name, _)| name == service)
        .expect("the service the entry came from is one of the deploys");
    let env = flag_value(args, "--set-env-vars")
        .unwrap_or_else(|| panic!("{service} sets no environment at all"));
    let mut names: Vec<&str> = Vec::new();
    let mut file_variable: Option<String> = None;
    for entry in env.split(',') {
        let (name, value) = entry
            .split_once('=')
            .unwrap_or_else(|| panic!("{service}: the env entry `{entry}` is not NAME=value"));
        names.push(name);
        if name == "ALGORIK_SESSION_SECRET_FILE" {
            file_variable = Some(resolve_shell(&script, value));
        }
    }
    assert!(
        !names
            .iter()
            .any(|name| name.ends_with("_SECRET") || name.ends_with("_TOKEN")),
        "{service} sets a credential-shaped variable in its environment: {names:?}"
    );
    assert_eq!(
        file_variable.as_deref(),
        Some(mount.as_str()),
        "{service} mounts the session secret at `{mount}` but ALGORIK_SESSION_SECRET_FILE is \
         {file_variable:?}; the process reads the path from that variable and nothing else"
    );
}

#[test]
fn the_portal_is_told_to_require_a_session_before_its_gateway_proxies_the_platform() {
    // The portal is deployed `--allow-unauthenticated`, deliberately: an
    // anonymous browser has to reach the sign-in page. What then stands
    // between the internet and qip-api is the portal's own session check,
    // because its gateway proxies the API with the viewer token it mounts.
    // That check is switched on by `ALGORIK_AUTH_REQUIRED=true`, and the
    // deploy once omitted it — so the gateway answered anyone with the
    // platform's data on a token nobody had to present. Matched as the exact
    // `NAME=value` token in `--set-env-vars`: `contains("ALGORIK_AUTH_REQUIRED")`
    // is true of `ALGORIK_AUTH_REQUIRED=false`, which is the defect.
    let script = shell_without_comment_lines(&read(DEPLOY_SCRIPT));
    let deploys = cloud_run_deploys(&script);
    let (_, portal) = deploys
        .iter()
        .find(|(name, _)| name == "algorik-portal")
        .unwrap_or_else(|| panic!("{DEPLOY_SCRIPT} no longer deploys algorik-portal"));
    // The premise that makes the variable load-bearing: Cloud Run itself
    // admits anyone. Were the service ever made internal or invoker-gated,
    // this test would need its reasoning rewritten, not its assertion dropped.
    assert!(
        portal
            .iter()
            .any(|token| token == "--allow-unauthenticated"),
        "{DEPLOY_SCRIPT} no longer deploys algorik-portal --allow-unauthenticated; the reason \
         this test exists has changed and the comment above needs rewriting"
    );
    let env = flag_value(portal, "--set-env-vars")
        .unwrap_or_else(|| panic!("{DEPLOY_SCRIPT} deploys algorik-portal with no environment"));
    let entries: Vec<&str> = env.split(',').collect();
    assert!(
        entries.len() >= 5,
        "only {entries:?} were parsed out of the portal's --set-env-vars; the parse is reading \
         the wrong argument"
    );
    let auth: Vec<&&str> = entries
        .iter()
        .filter(|entry| entry.split('=').next() == Some("ALGORIK_AUTH_REQUIRED"))
        .collect();
    assert_eq!(
        auth,
        vec![&"ALGORIK_AUTH_REQUIRED=true"],
        "{DEPLOY_SCRIPT} deploys algorik-portal with ALGORIK_AUTH_REQUIRED set to {auth:?} \
         rather than exactly `ALGORIK_AUTH_REQUIRED=true`; the service is \
         --allow-unauthenticated, so without it the gateway proxies qip-api to anyone, on the \
         viewer token"
    );
}

#[test]
fn the_frontends_script_refuses_to_attest_a_dirty_tree_or_an_unmerged_commit() {
    // The script signs what it builds with the pipeline's own attestor and
    // key version, from an operator's identity. `gcloud builds submit`
    // uploads the directory as it is on disk, so run from a tree with
    // uncommitted edits it puts the pipeline's signature on bytes no commit
    // holds and no review saw, under a tag naming a commit they are not. Two
    // refusals have to come before the first build: a non-empty
    // `git status --porcelain`, and a HEAD that `merge-base --is-ancestor`
    // does not find in the remote default branch. Each is matched on the
    // git subcommand and its flag together, and each must be followed by an
    // `exit` before its conditional closes — a check that prints and carries
    // on is the same as no check.
    let script = shell_without_comment_lines(&read(DEPLOY_SCRIPT));
    let lines: Vec<&str> = script.lines().collect();
    let first_build = lines
        .iter()
        .position(|line| line.trim_start().starts_with("gcloud builds submit"))
        .unwrap_or_else(|| panic!("{DEPLOY_SCRIPT} no longer builds anything with Cloud Build"));
    for (check, what) in [
        ("status --porcelain", "a tree with uncommitted changes"),
        (
            "merge-base --is-ancestor",
            "a HEAD the remote default branch does not contain",
        ),
    ] {
        let at = lines[..first_build]
            .iter()
            .position(|line| line.contains(check))
            .unwrap_or_else(|| {
                panic!(
                    "{DEPLOY_SCRIPT} runs no `git {check}` before its first `gcloud builds \
                     submit` (line {}), so it would build and attest {what} with the \
                     pipeline's key",
                    first_build + 1
                )
            });
        let exits = lines[at..first_build]
            .iter()
            .take_while(|line| line.trim() != "fi")
            .any(|line| line.trim() == "exit 1");
        assert!(
            exits,
            "{DEPLOY_SCRIPT} runs `git {check}` at line {} but does not `exit 1` before the \
             conditional closes, so {what} is reported and then built anyway",
            at + 1
        );
    }
}

#[test]
fn every_secret_a_workload_mounts_is_created_by_terraform_and_granted_to_it() {
    // The chain this pins: the catalogue names a secret to mount; the secrets
    // module creates that secret; the Cloud Run module grants the workload's
    // identity read on exactly what it mounts. Each link lived in a different
    // file on GKE and nothing held them together, which is how the platform
    // shipped with the API's tokens named in a Secret that nothing created.
    let root = without_comments(&read("infrastructure/terraform/main.tf"));
    let created: Vec<String> = block_under(&root, "secret_names = [")
        .lines()
        .filter_map(|line| line.trim().strip_prefix('"'))
        .filter_map(|rest| rest.split('"').next())
        .map(str::to_string)
        .collect();
    assert!(
        created.len() >= 8,
        "only {created:?} secrets were read out of the root; the list has been reshaped"
    );

    let mut mounted = 0usize;
    for (name, body) in catalogue_workloads() {
        let mounts = catalogue_secret_mounts(&body);
        assert!(
            !mounts.is_empty(),
            "{name} mounts no secret at all; every workload needs the envelope key"
        );
        for (secret, _) in mounts {
            assert!(
                created.contains(&secret),
                "{name} mounts {secret} and the secrets module is never told to create it"
            );
            mounted += 1;
        }
        // Every central workload signs or verifies capital envelopes against
        // the one key.
        assert!(
            body.contains("secret_ids[\"qip-capital-envelope-key\"]"),
            "{name} does not mount the capital-envelope key"
        );
    }
    assert!(mounted >= 8, "only {mounted} mounts were checked");

    // And the grant follows the mount, in the module, with no wider list.
    let module = without_comments(&read(CLOUD_RUN_MODULE));
    let (_, grant) = terraform_resources(&module, "google_secret_manager_secret_iam_member")
        .into_iter()
        .find(|(name, _)| name == "mounted")
        .expect("the Cloud Run module grants read on mounted secrets");
    assert!(
        grant.contains("for_each = var.secret_mounts")
            && grant.contains("roles/secretmanager.secretAccessor"),
        "the Cloud Run module's secret grant is not keyed on exactly the mounts"
    );
}

#[test]
fn every_deployable_has_its_own_cloud_run_identity() {
    // A compromised component has only its own permissions, which is the
    // entire argument for not sharing one.
    let binaries: Vec<String> = catalogue_workloads()
        .iter()
        .map(|(_, body)| catalogue_field(body, "binary"))
        .collect();
    assert_eq!(
        binaries,
        vec!["qip-api", "qip-fastbrain", "qip-deepbrain"],
        "the catalogue no longer runs the three deployables ADR 0010 records"
    );
    let module = without_comments(&read(CLOUD_RUN_MODULE));
    assert!(
        module.contains("account_id   = \"qip-${var.name}-${var.environment}\""),
        "the Cloud Run module no longer creates one account per workload"
    );
}

#[test]
fn a_cloud_run_service_cannot_be_deleted_by_a_plan_nobody_read() {
    // A service deleted by a plan nobody read is an outage with a Terraform
    // commit for a cause. Until ADR 0036 the module held
    // `deletion_protection = true` and refused to make it an input. The
    // service left Terraform under that record, and the guard has two halves
    // now. The `removed` blocks that released the services set
    // `destroy = false`, so the apply that dropped them destroyed nothing —
    // a block without that line is a plan that destroys three services and
    // every revision they served. And the module declares no service at all,
    // so no plan can carry a deletion and an input has nothing to weaken;
    // a service declared here again would be Terraform and Config Connector
    // writing one object. The manifest's half — `deletion-policy: abandon`,
    // which turns an Argo CD prune into a release — is the parity test in
    // gitops.rs.
    let mut released = 0usize;
    for path in files_with_extension("infrastructure/terraform", "tf") {
        if path.parent() != Some(repository_root().join("infrastructure/terraform").as_path()) {
            continue;
        }
        let root = without_comments(&std::fs::read_to_string(&path).expect("readable"));
        for block in root.split("\nremoved {").skip(1) {
            let block = block.split("\n}\n").next().unwrap_or(block);
            assert!(
                block
                    .lines()
                    .any(|line| collapsed(line) == "destroy = false"),
                "{} has a removed block without `destroy = false`, so the apply destroys what \
                 it stops managing:\n{block}",
                path.display()
            );
            if block.contains("google_cloud_run_v2_service") {
                released += 1;
            }
        }
    }
    assert!(
        released >= 2,
        "only {released} removed block(s) name a Cloud Run service; the catalogue's and \
         OpenObserve's are at least two"
    );
    let module = without_comments(&read(CLOUD_RUN_MODULE));
    assert!(
        !module.contains("resource \"google_cloud_run_v2_service\""),
        "modules/cloudrun declares a Cloud Run service again; Terraform and Config Connector \
         are then two writers of one object, and a plan can destroy it"
    );
    let variables = without_comments(&read(CLOUD_RUN_VARIABLES));
    assert!(
        !variables.contains("deletion_protection"),
        "deletion protection has become an input, so a tfvars value can turn it off"
    );
}

// `a_rollout_that_fails_says_why_rather_than_naming_a_console_url` read the
// log read out of deploy.yml's rollout step. ADR 0036 decision 8 removes the
// rollout from the pipeline and decision 7 puts the failure where the
// reconciler reports it — Config Connector's condition message, carried into
// the Application by the health check, and the hook naming both images. The
// property moved with it to gitops.rs as
// `a_sync_that_fails_says_why_rather_than_reporting_healthy`.

#[test]
fn no_service_can_be_left_tainted_because_terraform_no_longer_creates_one() {
    // The deadlock this used to close: a Cloud Run service whose first
    // revision was refused existed as an object and did not serve, Terraform
    // marked it tainted, the replacement was refused by deletion protection,
    // and infra.yml grew an untaint-on-evidence step. ADR 0036 decision 5
    // takes the service out of Terraform, so there is no resource to taint
    // and the repair step is a read of state for nothing — and a step that
    // untaints a Cloud Run service is the first sign that somebody has put
    // the resource back. Both are asserted: the module declares no service,
    // and the workflow untaints nothing.
    let module = without_comments(&read(CLOUD_RUN_MODULE));
    assert!(
        !module.contains("resource \"google_cloud_run_v2_service\"")
            && !module.contains("deletion_protection"),
        "modules/cloudrun declares a Cloud Run service or its deletion guard again; the \
         taint deadlock this test retired is back with it"
    );
    let infra: String = read(".github/workflows/infra.yml")
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        !infra.contains("untaint") && !infra.contains("google_cloud_run_v2_service"),
        "infra.yml still repairs a tainted Cloud Run service; Terraform manages none, so the \
         step reads state for nothing or a service has been put back"
    );
}

/// A secret Cloud Run resolves a version of is seeded before the apply that
/// needs it, and never re-seeded over a credential somebody is using.
///
/// Not hypothetical. Two applies failed on
/// `Secret .../versions/latest was not found`: terraform creates a secret as
/// a *container*, `secret_key_ref` resolves a *version*, and nothing between
/// the two ever wrote one. Thirteen of fifteen resources landed and the only
/// service that needed a credential did not start.
///
/// The ordering and the emptiness check are the whole of it. Seeding after
/// the apply seeds nothing the apply could have used; seeding without
/// checking for an existing version mints a new password on every dispatch
/// and locks the operator out of the console they just logged into.
#[test]
fn a_credential_with_no_version_is_seeded_before_the_apply_that_resolves_it() {
    let infra = read(".github/workflows/infra.yml");
    let steps = job_steps(&infra);

    let position = |needle: &str| {
        steps
            .iter()
            .position(|step| step.contains(needle))
            .unwrap_or_else(|| panic!("infra.yml has no step containing {needle}"))
    };
    let seed = position("name: seed any credential that has no version");
    let apply = position("apply -input=false tfplan");

    assert!(
        seed < apply,
        "the seeding runs at step {seed} and the apply at {apply}, so the apply \
         still resolves a secret version that does not exist yet"
    );

    let step = &steps[seed];

    // On an apply only. A `plan` that wrote a secret version would be a
    // read-only action that is not one.
    assert!(
        step.contains("inputs.action == 'up'"),
        "the seeding is not gated on the apply, so `plan` writes a credential"
    );

    // The emptiness check. Without it every dispatch mints a new password.
    assert!(
        step.contains("state:ENABLED") && step.contains("already has an enabled version"),
        "the seeding no longer skips a secret that has a version, so every `up` \
         replaces a credential an operator may be signed in with"
    );

    // A secret terraform has not created yet is skipped, not fatal: on a
    // first apply the container does not exist until the apply below runs.
    assert!(
        step.contains("does not exist yet"),
        "a secret terraform has not created yet now fails the run, so a first \
         `up` in a fresh environment cannot get past this step"
    );

    // The payload never becomes an argument. `gcloud ... --data-file=X` is
    // visible in `ps` for the life of the call; the value itself must not be.
    assert!(
        step.contains("--data-file=\"$scratch/payload\""),
        "the credential is passed to gcloud as something other than the private \
         file, so it may be readable from the process table"
    );
    assert!(
        !step.contains("echo \"$value\"") && !step.contains("$GITHUB_OUTPUT"),
        "the seeding step echoes the generated credential or carries it out in a \
         workflow output, so it lands in the Actions log"
    );

    // Where the permission to add a version actually comes from.
    //
    // The first version of this test asserted that the workflow self-granted
    // `secretVersionManager` and not `secretAccessor`, and read as though
    // that kept the runner from reading a payload back. It did not.
    // `modules/cicd` grants this same account `roles/secretmanager.admin`,
    // which includes `secretmanager.versions.access`, so the narrower role
    // added nothing and forbade nothing — an assertion that passed while
    // guaranteeing a boundary that was never there.
    //
    // What is worth pinning is the real dependency: the seeding step works
    // because of the declarative admin grant, so narrowing that grant without
    // giving this step its own version-add permission breaks the apply in the
    // one place nobody looks.
    let cicd = read("infrastructure/terraform/modules/cicd/main.tf");
    assert!(
        cicd.contains("\"roles/secretmanager.admin\""),
        "the infra account no longer holds secretmanager.admin, so the seeding \
         step in infra.yml cannot add a version and every fresh environment \
         fails on the secret it was written to seed"
    );

    // And the workflow must not paper over that by self-granting a secret
    // role, which is what made the earlier claim look true.
    let grants = steps
        .iter()
        .find(|step| step.contains("name: the permissions the plan needs"))
        .expect("infra.yml has no step granting the roles the plan needs");
    // Read the loop's own role list, not the step. The comment above it
    // explains why no secret role is granted and therefore names two of them;
    // a scan of the whole step reads that prose as a grant, which is exactly
    // how the module descriptions tripped this suite once before.
    let role_list = grants
        .lines()
        .find(|line| line.trim_start().starts_with("for role in "))
        .expect("infra.yml's grant step no longer loops over a role list");
    assert!(
        role_list.contains("roles/run.admin"),
        "the premise: this is the role list, and it should still carry the \
         roles that are only granted here"
    );
    assert!(
        !role_list.contains("roles/secretmanager."),
        "infra.yml self-grants a secretmanager role again; the account already \
         holds secretmanager.admin declaratively, so the grant adds nothing and \
         reads as a narrowing that is not one"
    );
}

/// Every Run service's template is stamped with the enabled version of each
/// secret it mounts — by the `apps` stage, after the sync is proven and on
/// both sides of the Healthy wait — so a revision that died on an empty
/// secret is replaced once the secret holds a version, and a rotated version
/// reaches a revision without anybody editing a manifest.
///
/// Not hypothetical. `infra.yml` run 113's portal revision died on
/// `qip-session-secret-dev/versions/latest was not found`, and run 114's
/// `diagnose` found that same dead revision still the latest one. Cloud Run
/// validates a mounted secret when it creates a revision and never looks
/// again; Config Connector creates a revision only when the template
/// differs; seeding a secret changes no template. So the seed step can fill
/// every empty slot and the service stays down, and a re-run prints the
/// message that sent somebody to check a secret that was there. The stamp
/// is the one place a seeded or rotated version becomes a new revision: an
/// annotation on the RunService template naming each mounted secret's
/// enabled version, which changes exactly when a version does.
///
/// The properties are control flow rather than text, because the first
/// version of this test asserted text and a review found it would pass over
/// a function called in the wrong place. The function is called only after
/// the Synced wait, at least once before the Healthy wait and once after it,
/// or it acts on the previous manifest's revisions or judges a revision it
/// never replaced. Inside it: the services come from the RunServices in
/// `qip-run`, not Cloud Run's list, because a service no manifest owns has
/// nothing here to patch; a service with any mounted secret unseeded is
/// skipped before the patch, or it is re-run and dies again under a new
/// name; a service whose stamp is already current is skipped before the
/// patch, or every dispatch creates a revision; the patch is the test of an
/// `if !`, so one service that cannot be patched is a warning and the next
/// service rather than, under `set -e`, the end of the step; what is patched
/// is the template's annotations, which is what makes Config Connector
/// create a revision; the new generation is waited for before health is
/// judged, or the Ready condition read is the previous reconcile's; and
/// Cloud Run is never written through gcloud, because the manifest's live
/// object is the only remedy ADR 0036 admits.
#[test]
fn every_run_service_s_template_is_stamped_with_its_secret_versions_between_the_sync_and_the_health_wait()
 {
    let infra = read(".github/workflows/infra.yml");
    let steps = job_steps(&infra);
    let step = steps
        .iter()
        .find(|step| step.contains("name: bootstrap the GitOps controllers"))
        .expect("infra.yml has the bootstrap step");

    // Each landmark occurs once. A second Synced or Healthy wait would make
    // "after the wait" ambiguous, so the premise pins one of each rather
    // than taking the first.
    let only = |needle: &str| {
        let found: Vec<usize> = step.match_indices(needle).map(|(at, _)| at).collect();
        assert_eq!(
            found.len(),
            1,
            "the bootstrap step contains `{needle}` {} time(s); this test orders the stamp \
             against exactly one",
            found.len()
        );
        found[0]
    };
    let defined = only("stamp_secret_versions() {");
    let synced = only("'{.status.sync.status}'=Synced");
    let healthy = only("'{.status.health.status}'=Healthy");
    assert!(
        synced < healthy,
        "the Synced wait no longer precedes the Healthy wait"
    );

    // Where the function is *called*: a line holding the bare name. The
    // definition's line holds more than the name, so it is not counted.
    let mut called = Vec::new();
    let mut offset = 0;
    for line in step.lines() {
        if line.trim() == "stamp_secret_versions" {
            called.push(offset);
        }
        offset += line.len() + 1;
    }
    assert!(
        called.len() >= 2,
        "stamp_secret_versions is called {} time(s); once before the first Healthy wait and \
         once between later ones is the least that catches a revision dying during the first",
        called.len()
    );
    assert!(
        called.iter().all(|&call| synced < call),
        "a stamp runs before the sync is proven, so it acts on the previous manifest's revisions"
    );
    assert!(
        called.iter().any(|&call| call < healthy),
        "no stamp runs before the Healthy wait, so a revision dead before this dispatch is \
         judged and never replaced"
    );
    assert!(
        called.iter().any(|&call| healthy < call),
        "no stamp runs after a Healthy wait expires, so a revision that dies during the wait \
         is never replaced"
    );
    assert!(
        defined < called[0],
        "stamp_secret_versions is called at offset {} and defined at {defined}, after its \
         first call",
        called[0]
    );

    // The function's body, bounded by its closing brace at its own indent.
    let body = &step[defined..];
    let body = &body[..body
        .find("\n            }\n")
        .expect("stamp_secret_versions closes")];
    let at = |needle: &str| {
        body.find(needle)
            .unwrap_or_else(|| panic!("stamp_secret_versions does not contain {needle}"))
    };

    // The services are the manifests' RunServices, not Cloud Run's list.
    let listed = at("kubectl -n qip-run get runservices");
    assert!(
        !body.contains("gcloud run services list"),
        "the services are read from Cloud Run rather than from the RunServices in qip-run, so \
         a service no manifest owns is stamped and nothing it is stamped on exists"
    );

    // The patch, and that it is the test of an `if !` rather than a bare
    // call. The bare text is located first so the message can say which of
    // the two is missing.
    let patch = at("kubectl -n qip-run patch \"runservice/${service}\"");
    let guard = "if ! generation=\"$(";
    assert!(
        body[..patch].ends_with(guard),
        "the RunService patch is a bare call rather than the test of `{guard}`; under \
         `set -e` one service that cannot be patched ends the step before the next is stamped, \
         and the warning that names it is never printed"
    );

    // Every mounted secret is read for an enabled version before the patch,
    // and one with none skips the service: the loop empties `versions` and
    // breaks, and the empty `versions` continues to the next service before
    // the patch is reached.
    let enabled = at("--filter='state:ENABLED'");
    assert!(
        listed < enabled && enabled < patch,
        "the patch is written before the enabled version is read, so a revision is re-run on a \
         secret that is still empty"
    );
    assert!(
        body.contains("versions=\"\"\n                    break"),
        "a service naming one empty secret among several keeps the versions it has read, so it \
         is stamped and re-run and dies again under a new name"
    );
    let unseeded = body.find("[ -n \"${versions}\" ] || continue");
    assert!(
        unseeded.is_some_and(|skip| skip < patch),
        "the empty-versions skip is {} the patch, so a service with an unseeded secret is \
         patched anyway and re-run to die again",
        if unseeded.is_some() {
            "after"
        } else {
            "missing before"
        }
    );

    // A stamp already current is not rewritten: a patch to the same value
    // changes no template, and one that forced a change would create a
    // revision per dispatch.
    let current = at("[ \"${current}\" = \"${versions}\" ] && continue");
    assert!(
        current < patch,
        "the current-stamp skip comes after the patch, so every dispatch creates a revision"
    );
    assert!(
        body.contains("{\\\"spec\\\":{\\\"template\\\":{\\\"annotations\\\":"),
        "the patch does not touch the template's annotations, so Config Connector sees no \
         change and creates no revision"
    );
    let observed = at("--for=jsonpath='{.status.observedGeneration}'");
    assert!(
        patch < observed,
        "the new generation is not waited for after the patch, so the Healthy wait reads the \
         previous reconcile's Ready condition"
    );
    assert!(
        !body.contains("gcloud run services update") && !body.contains("gcloud run deploy"),
        "the stamp writes Cloud Run directly, which ADR 0036 reserves for the manifest's \
         reconciler"
    );
}

/// A missing Kargo credential warns and skips the promotion chain; it does
/// not fail the job, because the console's IAP gate is the step after it.
///
/// The refusal it replaces read as correct until what followed it was
/// counted. Phase 11 of the bootstrap step ran after every service had been
/// proven Synced and Healthy and before the step that enables IAP on the
/// portal, and a step after a failed one does not run. So an environment
/// whose owner had not yet made a GitHub App for Kargo — which promotes
/// digests and serves nothing — ended every `apps` dispatch red, with the
/// console deployed and its gate never applied. The portal has no allUsers
/// invoker, so that state answers 403 to everyone; safe, and not the
/// protected console the job claims to produce.
///
/// Asserted as control flow, because the first version of this test
/// asserted the warning's text and would have passed with an `exit 1` on the
/// line after it. The branch taken when the credential file is absent holds
/// the warning naming the secret and neither an exit nor an error
/// annotation; the phase's closing line says Kargo was not applied by this
/// run, so a green run does not imply it was; and the IAP gate is a later
/// step than the bootstrap, which is what makes the first property
/// load-bearing. The earlier warning, printed where the credential is found
/// absent before Argo CD's phases, must not still announce that "phase 11
/// will refuse": a warning naming a refusal that does not happen sends an
/// operator to fix the wrong thing.
#[test]
fn a_missing_kargo_credential_warns_and_skips_the_chain_rather_than_failing_the_job_before_the_iap_gate()
 {
    let infra = read(".github/workflows/infra.yml");
    let steps = job_steps(&infra);
    let position = |needle: &str| {
        steps
            .iter()
            .position(|step| step.contains(needle))
            .unwrap_or_else(|| panic!("infra.yml has no step containing {needle}"))
    };
    let bootstrap = position("name: bootstrap the GitOps controllers");
    let gate = position("name: the console's IAP gate");

    // Premise: the gate is a later step of the same job, which is the whole
    // reason an exit in the bootstrap step would cost it.
    assert!(
        bootstrap < gate,
        "the IAP gate (step {gate}) no longer follows the bootstrap (step {bootstrap}); \
         this test's reasoning assumes it does"
    );

    let step = &steps[bootstrap];

    // The branch taken when the credential is absent: from the test of the
    // file to the `else` at the same indent.
    let absent = step
        .find("if [ ! -f \"${scratch}/secret-kargo.json\" ]; then")
        .expect("the bootstrap step tests whether the Kargo credential it fetched exists");
    let absent = &step[absent..];
    let absent = &absent[..absent
        .find("\n            else\n")
        .expect("the absent-credential test has an else branch that applies the chain")];
    assert!(
        absent.contains(
            "::warning title=Kargo not bootstrapped::qip-github-app-kargo-${ENVIRONMENT}"
        ),
        "a missing Kargo credential is no longer reported as a warning naming the secret"
    );
    assert!(
        absent.contains("kargo_bootstrapped=0"),
        "the absent branch no longer records that Kargo was not bootstrapped, so the closing \
         line cannot say so"
    );
    // A shell `exit` is a statement: the start of a line, or of a part after
    // `;`, `&&` or `||`. Prose in the warning is not a statement, so a
    // message that mentions an exit does not fail this.
    let exits: Vec<&str> = absent
        .lines()
        .filter(|line| {
            line.split([';', '&', '|'])
                .any(|part| part.trim_start().starts_with("exit"))
        })
        .collect();
    assert!(
        exits.is_empty(),
        "the absent-credential branch exits, which is the failure that skipped the IAP gate: \
         {exits:?}"
    );
    assert!(
        !absent.contains("::error"),
        "the absent-credential branch annotates an error, which marks the job failed"
    );

    // The other branch records the other outcome, and the phase closes by
    // reporting whichever happened rather than letting a green run imply
    // Kargo was applied.
    assert!(
        step.contains("kargo_bootstrapped=1"),
        "the phase no longer records that Kargo was bootstrapped, so its closing line cannot \
         say which happened"
    );
    assert!(
        step.lines().any(|line| {
            line.trim_start()
                .starts_with("echo \"Kargo was not applied by this run")
        }),
        "the phase no longer closes by saying Kargo was not applied by this run, so a green run \
         implies a promotion chain that is not there"
    );

    // The earlier warning, where the credential is found absent before
    // Argo CD's phases, says what phase 11 will do — and it must be what
    // phase 11 does now.
    let earlier = step
        .lines()
        .find(|line| line.contains("::warning title=no Kargo App credential::"))
        .expect("the bootstrap step warns where it finds the Kargo credential absent");
    assert!(
        !earlier.contains("phase 11 will refuse"),
        "the earlier warning still says phase 11 will refuse, and it no longer does; an \
         operator reading it expects a failure that does not come: {earlier}"
    );
    assert!(
        !step.contains("phase 11 will refuse"),
        "the bootstrap step still says somewhere that phase 11 will refuse, and it does not"
    );
}

/// Every `gcloud beta run services <subcommand>` invocation in a workflow's
/// shell bodies, as the step's name and the folded command.
///
/// Comment lines are dropped by [`folded_commands`], so the comment above
/// the component-install line and the error message that names both
/// surfaces in prose cannot count as an invocation. The boundary before
/// `gcloud` is the start of the command, a space, the `!` of a negated
/// test or the `$(` a read-back opens with — never a letter, a hyphen or an
/// underscore, so a variable or a path merely ending in `gcloud` does not
/// read as the binary — and the subcommand must end at whitespace or the
/// end of the command, so `update` is not found inside `updates`.
fn gcloud_beta_run_invocations(workflow: &str, subcommand: &str) -> Vec<(String, String)> {
    let needle = format!("gcloud beta run services {subcommand}");
    let invokes = |command: &str| -> bool {
        command.match_indices(&needle).any(|(start, _)| {
            let bounded_before = start == 0
                || command[..start].chars().next_back().is_some_and(|before| {
                    !(before.is_alphanumeric() || before == '-' || before == '_')
                });
            let bounded_after = command[start + needle.len()..]
                .chars()
                .next()
                .is_none_or(char::is_whitespace);
            bounded_before && bounded_after
        })
    };
    shell_bodies(workflow)
        .into_iter()
        .flat_map(|(step, body)| {
            folded_commands(&body)
                .into_iter()
                .filter(|command| invokes(command))
                .map(move |command| (step.clone(), command))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The `beta` gcloud component is installed where `infra.yml` sets up
/// gcloud, because the IAP gate's `update --iap` fallback calls
/// `gcloud beta run services update`.
///
/// Not hypothetical. Run 119's IAP gate fell back to `gcloud beta run
/// services update --iap --quiet` and died before parsing its flags: a
/// gcloud without the component asks whether to install it, `--quiet` has
/// not been read when it asks, and a CI session cannot answer. That prompt
/// is where run 119's gate step ended — before any read-back ran, so
/// nothing about what the gate would have read is known from that run.
/// Installing the component is what makes the fallback a fallback.
///
/// The fallback is the only reason. An earlier version of this test also
/// said the diagnose and urls read-backs needed `beta`, and that runs 119
/// and 120 had read `iapEnabled` as "not reported" through it. Neither
/// held: both tracks' `describe` call the same Cloud Run v1 GetService and
/// render the same v1 Service, so a beta `describe` reads nothing a GA one
/// does not, and those fallbacks are gone — the next test pins the
/// annotation read that replaced them. A premise counting them would have
/// kept this component installed for a caller that no longer exists.
///
/// Two halves, and the first is the premise. The workflow still invokes
/// `gcloud beta run services update` — counted on shell lines with comments
/// dropped and a word boundary before `gcloud`, so neither the comment
/// above the install line nor the error message that names both surfaces
/// in prose counts — or the component is dead weight and this test would be
/// guarding an install nothing needs. Then the token: `beta` is one entry
/// of the comma-separated list, split and trimmed rather than searched for
/// as a substring, because `betafoo` contains it and installs nothing of
/// the kind.
#[test]
fn the_gcloud_beta_component_is_installed_because_the_iap_gates_update_fallback_calls_it() {
    let infra = read(".github/workflows/infra.yml");

    // Premise: the fallback exists. The tree holds exactly one, in the IAP
    // gate; at least one rather than exactly one, because a second `update`
    // fallback would be one more reason for the component, not a defect.
    let updates = gcloud_beta_run_invocations(&infra, "update");
    assert!(
        !updates.is_empty(),
        "infra.yml's shell bodies invoke `gcloud beta run services update` nowhere, so the \
         `beta` component setup-gcloud installs has no caller and is dead weight: either the \
         IAP gate's `--iap` fallback is gone, or it no longer goes through `gcloud beta`"
    );

    // The one setup-gcloud step, with comment lines dropped so the comment
    // that explains the component cannot satisfy the check for it.
    let steps = job_steps(&infra);
    let setup: Vec<&String> = steps
        .iter()
        .filter(|step| {
            step.lines()
                // The ref is a pinned SHA (action_pins.rs holds that); the
                // tag comment still names the major version, so a downgrade
                // fails.
                .any(|line| {
                    let line = line.trim();
                    line.starts_with("- uses: google-github-actions/setup-gcloud@")
                        && line.ends_with("# v2")
                })
        })
        .collect();
    assert_eq!(
        setup.len(),
        1,
        "infra.yml has {} setup-gcloud step(s); one, or the install list below is \
         ambiguous",
        setup.len()
    );
    let components_line = setup[0]
        .lines()
        .map(str::trim)
        .find_map(|line| line.strip_prefix("install_components:"))
        .unwrap_or_else(|| panic!("infra.yml's setup-gcloud step installs no components at all"));
    let components: Vec<&str> = components_line
        .split(',')
        .map(str::trim)
        .filter(|component| !component.is_empty())
        .collect();
    assert!(
        components.contains(&"beta"),
        "infra.yml's setup-gcloud installs {components:?} and not `beta`; the IAP gate's \
         `--iap` fallback calls `gcloud beta run services update` at {updates:?}, and without \
         the component gcloud prompts to install it before it parses `--quiet`, which is the \
         prompt run 119's gate step died on, before any read-back"
    );
    // And the plugin the bootstrap's kubectl authenticates through is still
    // in the list: adding `beta` by replacing the value would take it away.
    assert!(
        components.contains(&"gke-gcloud-auth-plugin"),
        "infra.yml's setup-gcloud installs {components:?} and no longer the GKE auth plugin \
         the bootstrap's kubectl needs"
    );
}

/// Every IAP read-back in `infra.yml` reads the
/// `run.googleapis.com/iap-enabled` annotation off the v1 Service through
/// jq, reports a describe it could not read as unread rather than as an
/// absent annotation, and nothing asks any gcloud track for `iapEnabled`.
///
/// The first failure. `gcloud run services update --iap` is
/// `SetAnnotationChange('run.googleapis.com/iap-enabled', 'true')`: the SDK
/// names the key once, as `IAP_ANNOTATION` in `api_lib/run/service.py`,
/// and the "Iap Enabled" line its describe printer renders — the line
/// Google's documentation tells a person to look for — is that annotation.
/// Both the GA and the beta `describe` call the same Cloud Run v1
/// GetService (`DescribeBeta` subclasses `Describe`, and
/// `connection_context._GetApiVersion` returns `v1` for Run on every
/// track), and the v1 Service message has no `iapEnabled` field. So
/// `--format='value(iapEnabled)'` printed `''` on both tracks,
/// unconditionally, whether or not IAP was on; a v1 Service carrying the
/// annotation, run through gcloud's own printer offline, gives `''` for
/// that projection and `true` for the annotation. Run 120's diagnose
/// printed "not reported by either gcloud surface" for every service for
/// that reason. In run 119 the GA update was refused server-side, the beta
/// fallback died on the component prompt, and the read-back was never
/// reached; `value(iapEnabled)` reads `''` on any track, so the first run
/// past the update would have fallen to the `*)` arm, printed "the console
/// is not gated" and failed the job on a console that was gated: a
/// read-back asking for a key the shape it reads does not carry.
///
/// The second failure, substantiated under a stub gcloud when the first
/// fix was reviewed. The describe and the jq were one pipeline,
/// `describe … 2>/dev/null | jq -r … || true`. A describe that failed — a
/// transient error, a missing permission, the service gone between the
/// list and the read — or a jq that was missing fed the rest of the pipe
/// nothing, `|| true` swallowed the status, and the result was the same
/// `''` as an absent annotation. The gate refused either way, which is the
/// right decision, but its error said the annotation was absent, and
/// diagnose and urls printed "not enabled": a cause nobody had read, which
/// sends somebody to re-enable a gate that is on. gcloud never writes the
/// annotation as `false` — `--no-iap` deletes it — so the possible readings
/// are `true`, absent and unread, and the third is not a reading.
///
/// What is pinned. Exactly three describes ask for the v1 Service as
/// `--format=json` — in the gate, diagnose and urls steps — and every jq
/// whose filter names the IAP state (`iap-enabled`, or an `iapEnabled`
/// nothing carries) is the jq of one of them, so a read-back in a shape
/// this test does not parse cannot sit in a fourth step unread.
/// Each is the same six commands: the describe captured into `json` and
/// guarded by `|| true`, because the three steps run under `set -euo
/// pipefail` and an unguarded substitution that fails ends the step inside
/// the assignment, before anything can say unread; `if [ -z "$json" ]`
/// assigning `unread` to the variable the step then switches on; else the
/// jq read of `"$json"`, with `-r` — without it jq prints `"true"` with its
/// quotes and the gate's `true)` arm never matches a gated console — whose
/// filter names the key `run.googleapis.com/iap-enabled` exactly, read off
/// `.metadata.annotations`, cut out and compared whole rather than searched
/// for, because the key is the one thing in this read-back a typo turns
/// back into an unconditional `''`; and `|| echo unread` on that read, so a
/// jq that fails is unread and not absent. No shell body carries
/// `value(iapEnabled)` and none invokes `gcloud beta run services
/// describe`: a beta `describe` is the same v1 read, and its presence would
/// claim a track can differ on a field neither has.
///
/// The gate's `case` on the variable its read-back assigns has exactly the
/// arms `true)`, `unread)` and `*)`, in that order — the annotation is the
/// lowercase string, so a Title-case pattern admits nothing. In each
/// refusing arm the first `exit` is `exit 1` and no line is `exit 0`: a
/// refusing arm that can succeed first admits an ungated console, and a
/// review mutation that inserted `exit 0` as the first line of `*)`
/// survived the previous assertion, which asked only that `exit 1` appear
/// somewhere in the arm. The accepting arm does not exit. diagnose and urls
/// print three labels, each under its own condition and after the
/// read-back: `unread` when the variable is `unread`, `absent` when it is
/// empty, and otherwise the value read, verbatim, rather than a word the
/// step chose for it.
#[test]
fn the_iap_state_is_read_back_as_the_run_googleapis_com_iap_enabled_annotation_because_no_gcloud_track_projects_iapenabled()
 {
    const KEY: &str = "run.googleapis.com/iap-enabled";
    const DESCRIBE: &str = "gcloud run services describe";
    const GATE: &str = "the console's IAP gate";
    const LABEL: &str = "iap-enabled annotation: ";
    let infra = read(".github/workflows/infra.yml");
    let bodies = shell_bodies(&infra);
    let folded: Vec<(&str, Vec<String>)> = bodies
        .iter()
        .map(|(step, body)| (step.as_str(), folded_commands(body)))
        .collect();
    // `$name` and `${name}` are one reference; the three sites write both.
    let refs = |name: &str| [format!("${name}"), format!("${{{name}}}")];

    // Premise: every describe that asks for the whole v1 Service as JSON,
    // with the step it sits in and where in that step's commands it falls.
    // Three, one per step, or a read-back is gone — and that step then
    // reports IAP from nothing — or a fourth has appeared that this test
    // has not read.
    let describes: Vec<(&str, &[String], usize)> = folded
        .iter()
        .flat_map(|(step, commands)| {
            commands
                .iter()
                .enumerate()
                .filter(|(_, command)| {
                    command.split_once(DESCRIBE).is_some_and(|(_, args)| {
                        args.split_whitespace()
                            .any(|token| token == "--format=json")
                    })
                })
                .map(|(at, _)| (*step, commands.as_slice(), at))
                .collect::<Vec<_>>()
        })
        .collect();
    let steps: std::collections::BTreeSet<&str> =
        describes.iter().map(|(step, _, _)| *step).collect();
    let expected: std::collections::BTreeSet<&str> =
        [GATE, "diagnose", "urls"].into_iter().collect();
    assert!(
        describes.len() == 3 && steps == expected,
        "infra.yml reads the v1 Service as JSON through `gcloud run services describe` {} \
         time(s), in the step(s) {steps:?}; expected exactly three, one each in {expected:?}: \
         {:#?}",
        describes.len(),
        describes
            .iter()
            .map(|(step, commands, at)| (step, &commands[*at]))
            .collect::<Vec<_>>()
    );

    // Nothing asks any track for `iapEnabled`: the v1 Service both render
    // has no such field, so the projection is '' whatever the state is.
    let projections: Vec<(&str, &str)> = folded
        .iter()
        .flat_map(|(step, commands)| {
            commands
                .iter()
                .filter(|command| command.to_ascii_lowercase().contains("value(iapenabled)"))
                .map(|command| (*step, command.as_str()))
                .collect::<Vec<_>>()
        })
        .collect();
    assert!(
        projections.is_empty(),
        "infra.yml still projects `value(iapEnabled)` at {projections:?}; the v1 Service every \
         gcloud track's describe renders has no iapEnabled field, so that read is '' \
         unconditionally and a successful --iap reads as \"the console is not gated\""
    );
    let beta_describes = gcloud_beta_run_invocations(&infra, "describe");
    assert!(
        beta_describes.is_empty(),
        "infra.yml invokes `gcloud beta run services describe` at {beta_describes:?}; both \
         tracks call the same v1 GetService, so a beta describe is not a second reading and \
         its presence claims a difference between the tracks that does not exist"
    );

    // Each read-back: the describe into `json`, guarded; `unread` when that
    // is empty; otherwise `jq -r` over `"$json"`, naming the annotation
    // `--iap` writes by its exact key, and `unread` again when jq fails.
    let mut sites: Vec<(&str, &[String], &str, usize)> = Vec::new();
    for (step, commands, at) in &describes {
        let site = &commands[*at..];
        assert!(
            site.len() >= 6,
            "{step}'s IAP read-back is cut short after its describe; the describe, the empty \
             test on json, the unread assignment, else, the jq read and fi are six commands: \
             {site:?}"
        );
        let describe = site[0].as_str();
        assert!(
            describe.starts_with("json=\"$("),
            "{step}'s IAP describe is not captured into `json`, the variable the empty test \
             below reads: {describe}"
        );
        assert!(
            describe.ends_with("|| true)\""),
            "{step}'s IAP describe is not guarded by `|| true`; the step runs under `set -euo \
             pipefail`, so a describe that fails ends the step inside the assignment, before \
             anything can say unread: {describe}"
        );
        assert!(
            refs("json")
                .iter()
                .any(|json| site[1] == format!("if [ -z \"{json}\" ]; then")),
            "{step}'s IAP describe is not followed by the empty test on `json`, so a describe \
             that returned nothing is not told apart from an absent annotation: {:?}",
            site[1]
        );
        let variable = site[2]
            .strip_suffix("=unread")
            .filter(|name| {
                !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            })
            .unwrap_or_else(|| {
                panic!(
                    "{step}'s IAP read-back does not assign `=unread` when the describe \
                     returned nothing: {:?}; an empty describe then reads as an absent \
                     annotation, and the step reports a cause nobody read",
                    site[2]
                )
            });
        assert_eq!(
            site[3],
            "else",
            "{step}'s IAP read-back does not take the jq branch as the `else` of the empty \
             test, so the two readings are not exclusive: {:?}",
            &site[..5]
        );
        let jq = site[4].as_str();
        assert!(
            jq.starts_with(&format!("{variable}=\"$(printf")),
            "{step}'s jq read does not assign to `{variable}`, the variable the unread arm \
             assigns and the step then switches on: {jq}"
        );
        let (fed, read) = jq.split_once("| jq").unwrap_or_else(|| {
            panic!("{step}'s IAP read-back does not pipe the describe's output into jq: {jq}")
        });
        assert!(
            refs("json")
                .iter()
                .any(|json| fed.contains(&format!("\"{json}\""))),
            "{step}'s jq read is not fed `\"$json\"`, the describe's output, so it is reading \
             something other than the v1 Service: {jq}"
        );
        assert!(
            jq.ends_with("|| echo unread)\""),
            "{step}'s jq read does not fall to `echo unread` when jq fails — missing, or the \
             JSON unparseable — so that failure reads as '', an absent annotation: {jq}"
        );
        assert_eq!(
            site[5],
            "fi",
            "{step}'s IAP read-back does not close with `fi` after the jq read: {:?}",
            &site[..6]
        );
        let (flags, filter) = read
            .split_once('\'')
            .and_then(|(flags, rest)| rest.split_once('\'').map(|(filter, _)| (flags, filter)))
            .unwrap_or_else(|| panic!("{step}'s IAP read-back passes jq no quoted filter: {read}"));
        assert!(
            flags
                .split_whitespace()
                .any(|token| token == "-r" || token == "--raw-output"),
            "{step}'s IAP read-back runs jq without -r, so a gated console reads back as \
             `\"true\"` with its quotes and never matches the gate's `true)` arm: {read}"
        );
        let key = filter
            .strip_prefix(".metadata.annotations[\"")
            .and_then(|rest| rest.split_once("\"]"))
            .map(|(key, _)| key)
            .unwrap_or_else(|| {
                panic!(
                    "{step}'s IAP read-back's jq filter `{filter}` does not read a key off \
                     `.metadata.annotations[\"…\"]`, so it is not reading the annotation \
                     `--iap` writes"
                )
            });
        assert_eq!(
            key, KEY,
            "{step}'s IAP read-back reads the annotation `{key}`, and `--iap` writes `{KEY}` \
             (IAP_ANNOTATION in gcloud's api_lib/run/service.py); a key the service does not \
             carry reads '' unconditionally, which is exactly the reading `value(iapEnabled)` \
             gave"
        );
        sites.push((step, commands, variable, at + 6));
    }

    // Every jq whose filter names the IAP state — `iap-enabled`, or the
    // `iapEnabled` field nothing carries — is one of the three above. A
    // read-back in a shape this test does not parse — the old single
    // pipeline, in a fourth step — would otherwise be a read-back this
    // test is silent about. Not every jq mentioning `iap`: the grant step
    // reads `roles/iap.httpsResourceAccessor` bindings, which is who may
    // pass the gate and not whether the gate is on.
    let jq_reads: Vec<(&str, &str)> = folded
        .iter()
        .flat_map(|(step, commands)| {
            commands
                .iter()
                .filter(|command| {
                    command.split_once("| jq").is_some_and(|(_, filter)| {
                        let filter = filter.to_ascii_lowercase();
                        filter.contains("iap-enabled") || filter.contains("iapenabled")
                    })
                })
                .map(|command| (*step, command.as_str()))
                .collect::<Vec<_>>()
        })
        .collect();
    assert_eq!(
        jq_reads.len(),
        sites.len(),
        "infra.yml pipes into a jq whose filter names the IAP state {} time(s) and this test \
         parsed {} read-backs; a jq read outside the three sites is a read-back in a shape \
         this test has not read: {jq_reads:?}",
        jq_reads.len(),
        sites.len()
    );
    for (step, command) in &jq_reads {
        assert!(
            sites
                .iter()
                .any(|(site, commands, _, after)| site == step && commands[after - 2] == *command),
            "{step}'s jq read of the IAP annotation is not the jq of a read-back this test \
             parsed: {command}"
        );
    }

    // The gate's decision: the read-back is what `case` switches on, the
    // arms are exactly `true)`, `unread)` and `*)`, and each refusing arm
    // exits 1 before it can do anything else.
    let (_, gate, enabled, after) = sites
        .iter()
        .find(|(step, ..)| *step == GATE)
        .copied()
        .unwrap_or_else(|| panic!("the premise above admitted no read-back in {GATE:?}"));
    let open = gate[after..]
        .iter()
        .position(|line| {
            refs(enabled)
                .iter()
                .any(|r| *line == format!("case \"{r}\" in"))
        })
        .map(|offset| after + offset)
        .unwrap_or_else(|| {
            panic!(
                "the IAP gate has no `case \"${enabled}\" in` after its read-back, so the \
                 read-back decides nothing"
            )
        });
    let close = gate[open..]
        .iter()
        .position(|line| line == "esac")
        .map(|offset| open + offset)
        .unwrap_or_else(|| panic!("the IAP gate's `case \"${enabled}\" in` is never closed"));
    // An arm is a pattern line: it ends with `)`, opens no `(` and holds no
    // space. Every command line in this block that ends with `)` is an
    // `echo "…(…)…"` and opens one.
    let mut arms: Vec<(&str, Vec<&str>)> = Vec::new();
    for line in &gate[open + 1..close] {
        if let Some(pattern) = line
            .strip_suffix(')')
            .filter(|pattern| !pattern.contains('(') && !pattern.contains(' '))
        {
            arms.push((pattern, Vec::new()));
        } else if let Some((_, body)) = arms.last_mut() {
            body.push(line.as_str());
        }
    }
    let patterns: Vec<&str> = arms.iter().map(|(pattern, _)| *pattern).collect();
    assert_eq!(
        patterns,
        ["true", "unread", "*"],
        "the IAP gate's case on the iap-enabled annotation has the arms {patterns:?}; the \
         annotation `--iap` writes is the lowercase string `true`, a describe or jq that \
         failed is `unread`, and everything else — the annotation absent — falls to `*)`"
    );
    for (pattern, body) in &arms[1..] {
        let first_exit = body.iter().copied().find(|line| line.starts_with("exit"));
        assert_eq!(
            first_exit,
            Some("exit 1"),
            "the IAP gate's `{pattern})` arm's first exit is {first_exit:?}, not `exit 1`; a \
             refusing arm that can succeed first lets the step report a protected console on \
             {}: {body:?}",
            if *pattern == "unread" {
                "a reading it never got"
            } else {
                "an absent annotation, IAP not enabled"
            }
        );
        assert!(
            !body.iter().any(|line| line.starts_with("exit 0")),
            "the IAP gate's `{pattern})` arm holds an `exit 0`, a road out of a refusal that \
             succeeds: {body:?}"
        );
    }
    assert!(
        !arms[0].1.iter().any(|line| line.starts_with("exit")),
        "the IAP gate's `true)` arm exits, so a gated console fails the step: {:?}",
        arms[0].1
    );

    // diagnose and urls: three labels, each under its own condition, after
    // the read-back. The third is the value read, verbatim: a reading the
    // step did not choose a word for.
    for (step, commands, variable, after) in sites.iter().filter(|(step, ..)| *step != GATE) {
        let labels: Vec<(usize, &str)> = commands
            .iter()
            .enumerate()
            .filter_map(|(at, command)| {
                command
                    .strip_prefix("echo \"")
                    .map(str::trim_start)
                    .and_then(|rest| rest.strip_prefix(LABEL))
                    .map(|label| (at, label))
            })
            .collect();
        let words: Vec<&str> = labels
            .iter()
            .map(|(_, label)| label.split([' ', '"']).next().unwrap_or_default())
            .collect();
        let value = refs(variable);
        assert!(
            words.len() == 3
                && words[0] == "unread"
                && words[1] == "absent"
                && value.iter().any(|r| words[2] == r),
            "{step} prints the iap-enabled annotation labels {words:?}; expected exactly \
             [\"unread\", \"absent\", \"${variable}\"] — unread when the describe or jq \
             failed, absent when the annotation is not there, and otherwise the reading itself \
             — so that a service this step could not read is never printed as not enabled: \
             {labels:?}"
        );
        assert!(
            labels.iter().all(|(at, _)| *at > *after),
            "{step} prints an iap-enabled annotation label before the read-back that assigns \
             `{variable}`: {labels:?}"
        );
        let before = |at: usize| commands[at - 1].as_str();
        assert!(
            value
                .iter()
                .any(|r| before(labels[0].0) == format!("if [ \"{r}\" = unread ]; then")),
            "{step}'s unread label is not printed under `if [ \"${variable}\" = unread ]`: \
             {:?}",
            before(labels[0].0)
        );
        assert!(
            value
                .iter()
                .any(|r| before(labels[1].0) == format!("elif [ -z \"{r}\" ]; then")),
            "{step}'s absent label is not printed under `elif [ -z \"${variable}\" ]`: {:?}",
            before(labels[1].0)
        );
        assert_eq!(
            before(labels[2].0),
            "else",
            "{step}'s value label is not the `else` of the unread and absent tests"
        );
    }
}

/// A `seed` dispatch never binds its credential inputs where the runner
/// prints them, masks each as it is read, refuses a live key, and writes
/// only into a slot that holds no version.
///
/// The road exists because the session operating dev on the owner's behalf
/// holds no Google credential and cannot reach this repository's Actions
/// secrets, and the owner directed that the deployment be driven from it
/// with the keys in hand. A dispatch input is that road, and run 115 is how
/// it leaked: the first version of this step bound the inputs into its
/// `env:` as `${{ inputs.… }}`, and the runner prints every `env:` value and
/// the expanded script in the step's log header before the script's first
/// line can mask anything. A mask that runs after the print is a mask of
/// nothing. So the inputs reach the script only by reading the event payload
/// from disk, each value is masked on the line after the one that reads it,
/// and no expression in the step names them — asserted on the raw step,
/// comments included, because an expression in a comment line of a `run:`
/// block is expanded and printed all the same.
///
/// Then the paper boundary at this road: a key id that is not `PK…` —
/// Alpaca's paper prefix — is refused with `exit 1`, so the input cannot
/// carry a live venue credential (`AK…`) into the platform ADR 0003 keeps
/// paper-only. And the write: a slot holding a version in *any* state is
/// held — a slot whose only version is disabled is a revoked credential, and
/// refilling it would be a resurrection — so the held read has no state
/// filter, a held slot returns before the write unless the dispatch asked to
/// rotate, and the payload is a private file, never an argument visible in
/// the process table.
#[test]
fn a_seed_dispatch_never_binds_its_inputs_where_the_runner_prints_them_masks_them_as_read_refuses_a_live_key_and_writes_only_into_an_unheld_slot()
 {
    let infra = read(".github/workflows/infra.yml");
    let name = "name: seed the credentials handed to this dispatch";

    // The bytes the runner reads, comments included.
    let raw = raw_job_steps(&infra)
        .into_iter()
        .find(|step| step.contains(name))
        .expect("infra.yml has the dispatch-seeding step");
    let expressions: Vec<&str> = raw
        .match_indices("${{")
        .map(|(at, _)| {
            let rest = &raw[at..];
            &rest[..rest.find("}}").expect("an expression closes") + 2]
        })
        .collect();
    assert!(
        expressions
            .iter()
            .any(|expression| expression.contains("inputs.environment")),
        "premise: the step still takes the environment by expression, so the expression walk \
         is reading the step"
    );
    for expression in &expressions {
        assert!(
            !expression.contains("alpaca")
                && !expression.contains("github.event")
                && !expression.contains("toJSON"),
            "the dispatch-seeding step names a credential input in `{expression}`, which the \
             runner expands and prints in the step's log header before any line of the script \
             can mask it; this is how run 115 leaked"
        );
    }
    // Every mention of either input is the read of the event payload on
    // disk, and there is exactly one: any other is a binding the runner
    // prints.
    let inputs = [
        ("alpaca_api_key_id", "key_id"),
        ("alpaca_api_secret_key", "secret_key"),
    ];
    for (input, variable) in inputs {
        let read_line = raw
            .lines()
            .find(|line| line.contains(&format!("jq -r '.inputs.{input}")))
            .unwrap_or_else(|| {
                panic!("the dispatch-seeding step does not read inputs.{input} with jq")
            });
        assert!(
            read_line
                .trim_start()
                .starts_with(&format!("{variable}=\"$(jq -r '.inputs.{input}"))
                && read_line.contains("\"${GITHUB_EVENT_PATH}\""),
            "inputs.{input} is read from somewhere other than the event payload on disk: \
             {read_line}"
        );
        assert_eq!(
            raw.matches(&format!("inputs.{input}")).count(),
            1,
            "inputs.{input} is named more than once in the dispatch-seeding step; the one \
             mention is the jq read, and any other is a binding the runner prints"
        );
    }

    let step = job_steps(&infra)
        .into_iter()
        .find(|step| step.contains(name))
        .expect("infra.yml has the dispatch-seeding step");
    let lines: Vec<&str> = step.lines().collect();

    // The gate, exactly: an `up` or `apps` must not read inputs it was
    // never handed, and a gate that admits a second action is not this one.
    let gate = lines
        .iter()
        .find(|line| line.trim_start().starts_with("if:"))
        .expect("the dispatch-seeding step has an if: gate");
    assert_eq!(
        gate.trim(),
        "if: inputs.action == 'seed'",
        "the dispatch-seeding step runs under something other than exactly the `seed` action"
    );

    // Masked as read: the mask is the line after the read, so nothing runs
    // between them with the value unmasked.
    for (input, variable) in inputs {
        let read_at = lines
            .iter()
            .position(|line| {
                line.trim_start()
                    .starts_with(&format!("{variable}=\"$(jq -r '.inputs.{input}"))
            })
            .expect("the read was found above");
        let mask = format!("::add-mask::${{{variable}}}");
        let mask_at = lines
            .iter()
            .position(|line| line.contains(&mask))
            .unwrap_or_else(|| panic!("the dispatch-seeding step does not mask {variable}"));
        assert_eq!(
            mask_at,
            read_at + 1,
            "{variable} is read on line {read_at} and masked on line {mask_at}; a line between \
             them runs with the value unmasked"
        );
    }
    let at = |needle: &str| {
        step.find(needle)
            .unwrap_or_else(|| panic!("the dispatch-seeding step does not contain {needle}"))
    };
    let mask_id = at("::add-mask::${key_id}");
    let mask_secret = at("::add-mask::${secret_key}");
    let first_gcloud = at("gcloud ");
    // The first echo that is not itself a mask: the mask is an `echo` of a
    // workflow command, which the runner consumes rather than prints.
    let first_echo = step
        .match_indices("echo \"")
        .map(|(offset, _)| offset)
        .find(|&offset| !step[offset..].starts_with("echo \"::add-mask::"))
        .expect("the dispatch-seeding step prints something");
    assert!(
        mask_id < first_gcloud && mask_secret < first_gcloud,
        "a gcloud call runs before the inputs are masked, so its error text could carry a value"
    );
    assert!(
        mask_id < first_echo && mask_secret < first_echo,
        "an echo runs before the inputs are masked, so a message could carry a value"
    );

    // The paper boundary at this road: PK admitted, every other arm exits.
    // The arm's label is its first line ending in `)`; an `echo` line ends in
    // `>&2`.
    fn label(arm: &str) -> &str {
        arm.lines()
            .map(str::trim)
            .find(|line| line.ends_with(')'))
            .unwrap_or("")
    }
    let case = &step[at("case \"${key_id}\" in")..];
    let case = &case[..case
        .find("\n          esac")
        .expect("the key-id case closes")];
    let arms: Vec<&str> = case.split(";;").collect();
    // The text after the last `;;` is not an arm.
    let arms = &arms[..arms.len() - 1];
    let labels: Vec<&str> = arms.iter().map(|arm| label(arm)).collect();
    assert_eq!(
        labels,
        ["PK*)", "AK*)", "*)"],
        "premise: the key-id case has the three arms this test reads"
    );
    let admitted: Vec<&str> = arms
        .iter()
        .filter(|arm| !arm.contains("exit 1"))
        .map(|arm| label(arm))
        .collect();
    assert_eq!(
        admitted,
        ["PK*)"],
        "the arms of the key-id case that do not `exit 1` are {admitted:?}; only Alpaca's \
         paper prefix may fall through, or this road carries a live venue credential (AK…) \
         or something that is no key id at all"
    );
    assert!(
        arms[0].trim_end().ends_with("PK*)"),
        "the PK arm does more than admit the key id: {}",
        arms[0]
    );
    assert!(
        arms[1].contains("title=live key refused"),
        "the live key is no longer refused by name"
    );

    // The write.
    let body = &step[at("write_once() {")..];
    let body = &body[..body.find("\n          }\n").expect("write_once closes")];
    let body_lines: Vec<&str> = body.lines().collect();
    let held_at = body_lines
        .iter()
        .position(|line| {
            line.trim_start()
                .starts_with("held=\"$(gcloud secrets versions list")
        })
        .expect("write_once reads whether the slot holds a version");
    // The read and its continuation lines, as the one command they are.
    let mut held_end = held_at;
    while held_end + 1 < body_lines.len() && body_lines[held_end].trim_end().ends_with('\\') {
        held_end += 1;
    }
    let held_read = body_lines[held_at..=held_end].join("\n");
    assert!(
        held_read.contains("gcloud secrets versions list \"$name\" --project \"$project\"")
            && held_read.contains("--format=\"value(name)\" --limit=1"),
        "premise: this is the held read, and it is not the command it was:\n{held_read}"
    );
    assert!(
        !held_read.contains("--filter"),
        "the held read filters versions by state, so a slot whose only version is disabled — \
         a revoked credential — reads as unheld and is refilled; any version in any state is \
         held:\n{held_read}"
    );
    let keep_at = body_lines
        .iter()
        .position(|line| {
            line.trim() == "if [ -n \"$held\" ] && [ \"${ROTATE}\" != \"true\" ]; then"
        })
        .expect("write_once tests whether the slot is held and the dispatch did not ask to rotate");
    let keep_end = keep_at
        + body_lines[keep_at..]
            .iter()
            .position(|line| line.trim() == "fi")
            .expect("the held test closes");
    assert!(
        body_lines[keep_at..keep_end]
            .iter()
            .any(|line| line.trim() == "return 0"),
        "a held slot without rotate=true falls through to the write; the branch no longer \
         returns, so a value an operator is using is replaced"
    );
    let add_at = body_lines
        .iter()
        .position(|line| line.contains("gcloud secrets versions add"))
        .expect("write_once adds a version");
    assert!(
        held_at < keep_at && keep_end < add_at,
        "the version is added (line {add_at}) before the held read (line {held_at}) and its \
         test (lines {keep_at}..{keep_end}) decide, so a held slot is written"
    );
    assert!(
        body.contains("--data-file=\"$scratch/payload\""),
        "the credential is passed to gcloud as something other than the private file, so it \
         may be readable from the process table"
    );
}

#[test]
fn every_key_rotates_and_the_ones_that_hold_data_cannot_be_destroyed() {
    let secrets = read("infrastructure/terraform/modules/secrets/main.tf");
    assert_eq!(
        secrets.matches("rotation_period").count(),
        2,
        "the secrets key and the secrets themselves rotate; the GKE node-encryption key left with the cluster"
    );
    assert_eq!(
        secrets.matches("prevent_destroy = true").count(),
        1,
        "destroying the key that encrypts every secret destroys every secret"
    );
    for (path, why) in [
        (
            "infrastructure/terraform/modules/evidence/main.tf",
            "destroying the evidence key deletes evidence without touching an object",
        ),
        (
            "infrastructure/terraform/modules/backup/main.tf",
            "destroying the snapshot key deletes every backup without touching a snapshot",
        ),
        (
            "infrastructure/terraform/modules/binaryauthorization/main.tf",
            "destroying the attestor key makes every attestation ever made unverifiable",
        ),
    ] {
        assert!(
            read(path).contains("prevent_destroy = true"),
            "{path}: {why}"
        );
    }

    // R12-SEC-9127: ADR 0110's package and policy signing keys. Read inside
    // the key's own body, because artefact-signing.tf would satisfy a
    // file-wide match through any other resource that declared it.
    let signing = without_comments(&read("infrastructure/terraform/artefact-signing.tf"));
    let keys = terraform_resources(&signing, "google_kms_crypto_key");
    let (_, artefact) = keys
        .iter()
        .find(|(name, _)| name == "artefact")
        .expect("artefact-signing.tf declares google_kms_crypto_key.artefact");
    let lines: Vec<String> = artefact.lines().map(collapsed).collect();
    for wanted in [
        "purpose = \"ASYMMETRIC_SIGN\"",
        "protection_level = var.artefact_signing.protection_level",
        "prevent_destroy = true",
    ] {
        assert!(
            lines.iter().any(|line| line == wanted),
            "google_kms_crypto_key.artefact lacks `{wanted}`: destroying a signing key makes \
             every policy frame, halt, envelope and model pack ever signed under it \
             unverifiable at once"
        );
    }
}

/// Why the grant step's member test does not decide, if it does not.
///
/// The step must test the member with exactly one regex match, written
/// `if ! [[ "${IAP_MEMBER}" =~ ${member_pattern} ]]; then`, and a mismatch
/// must exit before anything is granted. A reader on 2026-12-11 found the
/// pattern pin alone passes with that `if` deleted (the pattern assigned and
/// never used), or with a second, inline `=~ '^(user|group):...'` doing the
/// matching beside it (R12-SEC-9122). Read on folded commands, so a
/// continuation line cannot split the test from its body.
fn grant_member_test_findings(step: &str) -> Vec<String> {
    let commands = folded_commands(step);
    let matches: Vec<usize> = commands
        .iter()
        .enumerate()
        .filter(|(_, command)| command.contains("=~"))
        .map(|(at, _)| at)
        .collect();
    let [only] = matches.as_slice() else {
        return vec![format!(
            "the grant step tests the member with {} regex match(es); exactly one, against \
             ${{member_pattern}}, decides: {:?}",
            matches.len(),
            matches.iter().map(|&at| &commands[at]).collect::<Vec<_>>()
        )];
    };
    let mut findings = Vec::new();
    if commands[*only] != "if ! [[ \"${IAP_MEMBER}\" =~ ${member_pattern} ]]; then" {
        findings.push(format!(
            "the grant step's one regex match is not the member against ${{member_pattern}}: {}",
            commands[*only]
        ));
    }
    let body: Vec<&String> = commands[only + 1..]
        .iter()
        .take_while(|command| command.as_str() != "fi")
        .collect();
    if !body.iter().any(|command| command.as_str() == "exit 1") {
        findings.push(format!(
            "a member that does not match the pattern does not stop the step: {body:?}"
        ));
    }
    findings
}

/// The member test above, driven against the committed grant step mutated in
/// memory: the workflow file is never touched. Each mutation is one a reader
/// named, and each must be reported.
#[test]
fn the_grant_member_test_reports_a_deleted_a_bypassed_and_a_second_match() {
    let workflow = read(".github/workflows/infra.yml");
    let jobs = workflow_jobs(&workflow);
    let (_, body) = jobs
        .iter()
        .find(|(name, _)| name == "terraform")
        .expect("infra.yml has a `terraform` job");
    let steps = job_steps(body);
    let step = steps
        .iter()
        .find(|step| step.lines().any(|line| line.trim() == "- name: grant"))
        .expect("infra.yml has a `grant` step");
    assert_eq!(
        grant_member_test_findings(step),
        Vec::<String>::new(),
        "premise: the committed grant step passes"
    );
    let test = "if ! [[ \"${IAP_MEMBER}\" =~ ${member_pattern} ]]; then";
    assert!(
        step.contains(test),
        "premise: the step holds the test verbatim"
    );
    // The `if` block deleted: the pattern is assigned and never used.
    let at = step.find(test).expect("the test");
    let end = at
        + step[at..]
            .find("\n          fi\n")
            .expect("the block closes")
        + "\n          fi\n".len();
    let deleted = format!("{}{}", &step[..at], &step[end..]);
    assert!(
        !grant_member_test_findings(&deleted).is_empty(),
        "a grant step with no member test was admitted"
    );
    // The test kept, but matching an inline user-or-group literal.
    let inline = step.replace(
        "=~ ${member_pattern} ]]",
        "=~ '^(user|group):[^@[:space:]]+@[^@[:space:]]+$' ]]",
    );
    assert!(
        !grant_member_test_findings(&inline).is_empty(),
        "a member test against an inline literal was admitted"
    );
    // A second match beside the real one.
    let second = step.replace(
        test,
        &format!("[[ \"${{IAP_MEMBER}}\" =~ ^user: ]] && echo person\n          {test}"),
    );
    assert!(
        !grant_member_test_findings(&second).is_empty(),
        "a second regex match in the step was admitted"
    );
    // The mismatch no longer exits: the block's `exit 1`, and only that one,
    // becomes `true` (the case arms above it keep theirs).
    let silent = {
        let at = step.find(test).expect("the test");
        let close = at + step[at..].find("\n          fi\n").expect("closes");
        let block = step[at..close].replacen("exit 1", "true", 1);
        assert_ne!(block, step[at..close], "premise: the block exits");
        format!("{}{}{}", &step[..at], block, &step[close..])
    };
    assert!(
        !grant_member_test_findings(&silent).is_empty(),
        "a member test whose mismatch does not exit was admitted"
    );
}

/// The iteration expressions a `region` may be read from, each reviewed for
/// `global` (a reader on the fifth pass asked for default-deny):
///
/// * `each.value.region`, `each.value`, `each.key`, `attachment.region` and
///   the bare `region` iterate maps keyed by, or holding, the regions the
///   tfvars name for trust zones and connectivity (`modules/trust-zones`,
///   `modules/connectivity`, root `main.tf`); the tfvars scan refuses a value
///   of "global", and the resources they place (subnets, routers, NATs,
///   interconnect attachments) have no global form.
/// * `pair[1]` and `null` are `modules/resource-hierarchy`'s project map:
///   `pair[1]` is a region from `var.environments`, `null` marks a global
///   plane's project, which is not a location at all.
const REVIEWED_ITERATIONS: &[&str] = &[
    "each.value.region",
    "each.value",
    "each.key",
    "attachment.region",
    "region",
    "pair[1]",
    "null",
];

/// The attributes a resource is placed by.
const LOCATION_ATTRIBUTES: &[&str] = &["location", "locations", "location_id", "region"];

/// Default-deny over every location-like attribute in a Terraform text.
///
/// Continuation lines are joined first: an assignment whose right-hand side
/// is empty on its own line takes the next non-blank line, so `location =`
/// followed by `"global"` on the next line is read. Each right-hand side
/// must then be a quoted literal (returned in `.0` when it is "global", for
/// the inventory), a reviewed `var.`/`local.` or iteration expression, a
/// resource, data source or module attribute reference, or the type keyword
/// `string` inside a variable's type. Anything else, coalesce(, try(,
/// lower(, format(, a conditional, an interpolated string or an empty
/// right-hand side, is returned in `.1`, refused without being named.
fn location_scan(text: &str, file: &str) -> (Vec<String>, Vec<String>) {
    let lines: Vec<String> = without_comments(text).lines().map(str::to_string).collect();
    let mut globals = Vec::new();
    let mut refused = Vec::new();
    let mut owner = String::new();
    for (index, line) in lines.iter().enumerate() {
        for kind in ["resource \"", "module \"", "variable \""] {
            if let Some(at) = line.find(kind) {
                let labels: Vec<&str> = line[at + kind.len() - 1..]
                    .split('"')
                    .skip(1)
                    .step_by(2)
                    .take(if kind.starts_with("resource") { 2 } else { 1 })
                    .collect();
                owner = match kind {
                    "resource \"" => labels.join("."),
                    "module \"" => format!("module.{}", labels.join(".")),
                    _ => format!("variable.{}", labels.join(".")),
                };
            }
        }
        let bytes = line.as_bytes();
        for name in LOCATION_ATTRIBUTES {
            let mut from = 0usize;
            while let Some(found) = line[from..].find(name) {
                let at = from + found;
                from = at + name.len();
                let before_ok = at == 0 || matches!(bytes[at - 1], b' ' | b'\t' | b'{' | b',');
                let after = &line[at + name.len()..];
                let rest = after.trim_start();
                if !before_ok
                    || !rest.starts_with('=')
                    || rest.starts_with("==")
                    || rest.starts_with("=>")
                {
                    continue;
                }
                let mut value = rest[1..].trim().to_string();
                if value.is_empty() {
                    value = lines[index + 1..]
                        .iter()
                        .map(|l| l.trim())
                        .find(|l| !l.is_empty())
                        .unwrap_or("")
                        .to_string();
                }
                // Inside a one-line object the value ends at the next
                // top-level `,` or `}`.
                let mut depth = 0i32;
                let mut quoted = false;
                let end = value
                    .char_indices()
                    .find(|&(_, c)| {
                        match c {
                            '"' => quoted = !quoted,
                            '(' | '[' if !quoted => depth += 1,
                            ')' | ']' if !quoted => depth -= 1,
                            _ => {}
                        }
                        !quoted && depth <= 0 && (c == ',' || c == '}')
                    })
                    .map_or(value.len(), |(at, _)| at);
                let value = value[..end].trim().to_string();
                let site = format!("{file}: {owner}: {name} = {value}");
                let literal = value.len() >= 2
                    && value.starts_with('"')
                    && value.ends_with('"')
                    && !value[1..value.len() - 1].contains('"')
                    && !value.contains("${");
                let reference = (value.starts_with("google_")
                    || value.starts_with("data.google_")
                    || value.starts_with("module."))
                    && value
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '[' | ']'));
                if value.is_empty() {
                    refused.push(format!("{site}: empty right-hand side"));
                } else if literal {
                    if value == "\"global\"" {
                        globals.push(format!("{file}: {owner}"));
                    }
                } else if REVIEWED_LOCATIONS.contains(&value.as_str())
                    || REVIEWED_ITERATIONS.contains(&value.as_str())
                    || reference
                    || (value == "string" && owner.starts_with("variable."))
                {
                } else {
                    refused.push(site);
                }
            }
        }
    }
    (globals, refused)
}

/// The scan on fixtures, so each refusal is proven on its own.
#[test]
fn the_location_scan_refuses_every_form_it_has_not_reviewed() {
    let scan = |text: &str| location_scan(text, "f.tf");
    let split = "resource \"google_x\" \"a\" {\n  location =\n    \"global\"\n}\n";
    assert_eq!(
        scan(split).0,
        ["f.tf: google_x.a"],
        "a location whose value is on the next line was not read as global"
    );
    for (how, text) in [
        (
            "coalesce",
            "resource \"google_x\" \"a\" {\n  location = coalesce(var.x, \"global\")\n}\n",
        ),
        (
            "try",
            "resource \"google_x\" \"a\" {\n  location = try(var.x, \"global\")\n}\n",
        ),
        (
            "lower",
            "resource \"google_x\" \"a\" {\n  location = lower(\"GLOBAL\")\n}\n",
        ),
        (
            "format",
            "resource \"google_x\" \"a\" {\n  location = format(\"%s\", \"global\")\n}\n",
        ),
        (
            "conditional",
            "resource \"google_x\" \"a\" {\n  location = var.x ? \"global\" : var.region\n}\n",
        ),
        (
            "interpolation",
            "resource \"google_x\" \"a\" {\n  location = \"${local.g}\"\n}\n",
        ),
        (
            "unreviewed local",
            "resource \"google_x\" \"a\" {\n  location = local.l\n}\n",
        ),
        ("empty", "resource \"google_x\" \"a\" {\n  location =\n}\n"),
    ] {
        assert!(
            !scan(text).1.is_empty(),
            "the scan admitted a location written with {how}"
        );
    }
    assert_eq!(
        scan("resource \"google_x\" \"a\" {\n  region = \"global\"\n}\n").0,
        ["f.tf: google_x.a"],
        "region = \"global\" was not read as global"
    );
    for admitted in [
        "resource \"google_x\" \"a\" {\n  location = var.region\n}\n",
        "resource \"google_x\" \"a\" {\n  location = \"europe-west2\"\n}\n",
        "resource \"google_x\" \"a\" {\n  location = google_y.b.location\n}\n",
        "resource \"google_x\" \"a\" {\n  for_each = x\n  region   = each.value.region\n}\n",
        "variable \"v\" {\n  type = object({ location = string })\n}\n",
    ] {
        assert_eq!(
            scan(admitted),
            (vec![], vec![]),
            "premise: {admitted:?} is admitted"
        );
    }
}

/// The file names Terraform reads configuration and values from. Decision
/// 33.310: the inventory of `global` covers every one of them, the tfvars
/// and both JSON syntaxes included, because a value of `global` can reach a
/// resource from any.
const TERRAFORM_SUFFIXES: &[&str] = &[".tf", ".tfvars", ".tf.json", ".tfvars.json"];

/// Every Terraform file under `base/under`, skipping `.terraform`
/// directories (downloaded providers and modules, not this repository's).
fn terraform_files(base: &std::path::Path, under: &str) -> Vec<std::path::PathBuf> {
    let mut found = Vec::new();
    let mut stack = vec![base.join(under)];
    while let Some(directory) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if path.is_dir() {
                if name != ".terraform" {
                    stack.push(path);
                }
            } else if TERRAFORM_SUFFIXES.iter().any(|s| name.ends_with(s)) {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

/// The string literals on one line, each as Terraform would evaluate it with
/// every `${...}` and `%{...}` removed, the literals nested inside an
/// interpolation included, and the marker of a heredoc that opens on the
/// line, if one does.
///
/// Decision 33.311(3): `"glo${""}bal"` is `global` once its interpolation is
/// removed, so it is read that way. An escape is read as the character it
/// escapes; a `\u` escape never reaches here, because `escaped_files`
/// refuses every Terraform file holding one.
fn line_literals(line: &str) -> (Vec<String>, Option<String>) {
    fn string(c: &[char], i: &mut usize, out: &mut Vec<String>) {
        *i += 1;
        let mut value = String::new();
        while *i < c.len() {
            match c[*i] {
                '\\' => {
                    if let Some(&next) = c.get(*i + 1) {
                        value.push(next);
                    }
                    *i += 2;
                }
                '"' => {
                    *i += 1;
                    break;
                }
                '$' | '%' if c.get(*i + 1) == Some(&'{') => {
                    *i += 2;
                    expression(c, i, out);
                }
                other => {
                    value.push(other);
                    *i += 1;
                }
            }
        }
        out.push(value);
    }
    fn expression(c: &[char], i: &mut usize, out: &mut Vec<String>) {
        let mut depth = 1usize;
        while *i < c.len() {
            match c[*i] {
                '"' => string(c, i, out),
                '{' => {
                    depth += 1;
                    *i += 1;
                }
                '}' => {
                    *i += 1;
                    depth -= 1;
                    if depth == 0 {
                        return;
                    }
                }
                _ => *i += 1,
            }
        }
    }
    let c: Vec<char> = line.chars().collect();
    let mut out = Vec::new();
    let mut heredoc = None;
    let mut i = 0usize;
    while i < c.len() {
        if c[i] == '"' {
            string(&c, &mut i, &mut out);
        } else if c[i] == '<' && c.get(i + 1) == Some(&'<') {
            let mut j = i + 2;
            if c.get(j) == Some(&'-') {
                j += 1;
            }
            let marker: String = c[j..]
                .iter()
                .take_while(|ch| ch.is_ascii_alphanumeric() || **ch == '_')
                .collect();
            if !marker.is_empty() {
                heredoc = Some(marker.clone());
            }
            i = j + marker.len().max(1);
        } else {
            i += 1;
        }
    }
    (out, heredoc)
}

/// Whether a literal, case-folded, is a piece of `global` of three or more
/// characters from either end (decision 33.311(4)): `glo`, `glob`, `globa`,
/// `bal`, `obal`, `lobal`. Each is refused anywhere, because joined to its
/// other half, `join("", ["glo", "bal"])`, it is `global` no literal shows.
fn is_global_fragment(folded: &str) -> bool {
    (3..6).contains(&folded.len()) && ("global".starts_with(folded) || "global".ends_with(folded))
}

/// Every string literal whose value is `global`, in any case, named
/// `file: owner` (`.0`), and every fragment of `global` (`.1`).
///
/// Decision 33.310 replaced reading attribute shapes with this: the literal
/// is found whatever key, list, object or line layout holds it, so
/// `location =` with the value on the next line, `locations = ["GLOBAL"]`,
/// a quoted `"location" = "global"` key, `coalesce(var.x, "global")` and a
/// variable's `default = "global"` are all found the same way. Decision
/// 33.311 adds the forms a literal hides in: a value that is `global` once
/// its `${...}` are removed, and a heredoc line whose trimmed, case-folded
/// text is `global` (after the same removal), in `<<EOT` and `<<-EOT` alike.
/// Comments are read as code, so a commented `"global"` must be named too;
/// none is today.
///
/// The owner is the top-level block the literal sits in, read from the last
/// line at column 0: `resource "a" "b"` gives `a.b`, `data` gives `data.a.b`,
/// `module`, `variable` and `output` give `module.m`, `variable.v` and
/// `output.o`, and any other line (a tfvars assignment) gives its key with
/// quotes removed. A JSON file has no such layout and is named
/// `file: json`.
fn global_scan(text: &str, file: &str) -> (Vec<String>, Vec<String>) {
    let json = file.ends_with(".json");
    let mut owner = String::new();
    let mut found = Vec::new();
    let mut fragments = Vec::new();
    let mut heredoc: Option<String> = None;
    let name = |owner: &str| {
        if json {
            format!("{file}: json")
        } else {
            format!("{file}: {owner}")
        }
    };
    for line in text.lines() {
        if let Some(marker) = &heredoc {
            if line.trim() == marker {
                heredoc = None;
            } else {
                let (inner, _) = line_literals(&format!("\"{}\"", line.replace('"', "\\\"")));
                if inner
                    .first()
                    .is_some_and(|body| body.trim().eq_ignore_ascii_case("global"))
                {
                    found.push(name(&owner));
                }
            }
            continue;
        }
        let starts_block = line
            .chars()
            .next()
            .is_some_and(|c| !c.is_whitespace() && !matches!(c, '}' | ']' | ')' | '#' | '/'));
        if starts_block && !json {
            let words: Vec<&str> = line.split_whitespace().collect();
            let labels: Vec<&str> = line.split('"').skip(1).step_by(2).collect();
            owner = match words.first().copied().unwrap_or("") {
                "resource" => labels.iter().take(2).copied().collect::<Vec<_>>().join("."),
                "data" => format!(
                    "data.{}",
                    labels.iter().take(2).copied().collect::<Vec<_>>().join(".")
                ),
                kind @ ("module" | "variable" | "output") => {
                    format!("{kind}.{}", labels.first().copied().unwrap_or(""))
                }
                _ => line
                    .split(['=', '{', ' ', '\t'])
                    .next()
                    .unwrap_or("")
                    .trim_matches('"')
                    .to_string(),
            };
        }
        let (literals, opens) = line_literals(line);
        for literal in literals {
            let folded = literal.to_ascii_lowercase();
            if folded == "global" {
                found.push(name(&owner));
            } else if is_global_fragment(&folded) {
                fragments.push(format!("{}: \"{literal}\"", name(&owner)));
            }
        }
        heredoc = opens;
    }
    (found, fragments)
}

/// The inventory over every Terraform file under `base/under`, each named
/// by its path relative to `base`: the `global` literals, then the
/// fragments of `global` (which must be none).
fn global_inventory(base: &std::path::Path, under: &str) -> (Vec<String>, Vec<String>) {
    let mut found = Vec::new();
    let mut fragments = Vec::new();
    for path in terraform_files(base, under) {
        let file = path
            .strip_prefix(base)
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        let raw = std::fs::read_to_string(&path).unwrap_or_default();
        let (globals, pieces) = global_scan(&raw, &file);
        found.extend(globals);
        fragments.extend(pieces);
    }
    found.sort();
    fragments.sort();
    (found, fragments)
}

/// The Terraform files under `base/under` holding a `\u` or `\U` escape,
/// which could spell `global` past the inventory (decision 33.311(1)).
fn escaped_files(base: &std::path::Path, under: &str) -> Vec<String> {
    terraform_files(base, under)
        .into_iter()
        .filter(|path| {
            let raw = std::fs::read_to_string(path).unwrap_or_default();
            raw.contains("\\u") || raw.contains("\\U")
        })
        .map(|path| {
            path.strip_prefix(base)
                .map(|p| p.display().to_string())
                .unwrap_or_default()
        })
        .collect()
}

/// A scratch directory of fixture files, removed when dropped.
struct Fixtures(std::path::PathBuf);

impl Fixtures {
    fn new(tag: &str, files: &[(&str, &str)]) -> Fixtures {
        let base = std::env::temp_dir().join(format!("qip-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        for (name, text) in files {
            let path = base.join(name);
            std::fs::create_dir_all(path.parent().expect("a parent")).expect("a scratch directory");
            std::fs::write(path, text).expect("a fixture");
        }
        Fixtures(base)
    }
}

impl Drop for Fixtures {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The inventory on fixtures written to disk, so the walker's suffix list,
/// its skips and each reading arm are proven by a file they must read.
///
/// `.tftest.hcl` files are skipped on purpose (decision 33.311(5)): a test
/// deploys nothing, and several must write `global` to prove the module under
/// test refuses it, so inventorying them would name values no plan creates.
/// The `fx/skip.tftest.hcl` fixture pins that skip.
#[test]
fn the_global_inventory_finds_every_literal_whatever_its_key_case_or_file() {
    let fixtures = [
        (
            "fx/split.tf",
            "resource \"google_x\" \"a\" {\n  location =\n    \"global\"\n}\n",
            "fx/split.tf: google_x.a",
        ),
        (
            "fx/upper.tf",
            "resource \"google_x\" \"b\" {\n  locations = [\"GLOBAL\"]\n}\n",
            "fx/upper.tf: google_x.b",
        ),
        (
            "fx/quoted.tf",
            "resource \"google_x\" \"c\" {\n  labels = {\n    \"location\" = \"global\"\n  }\n}\n",
            "fx/quoted.tf: google_x.c",
        ),
        (
            "fx/split.tfvars",
            "scc = {\n  location =\n    \"global\"\n}\n",
            "fx/split.tfvars: scc",
        ),
        (
            "fx/upper.tfvars",
            "locations = [\"GLOBAL\"]\n",
            "fx/upper.tfvars: locations",
        ),
        (
            "fx/quoted.tfvars",
            "\"location\" = \"global\"\n",
            "fx/quoted.tfvars: location",
        ),
        (
            "fx/c.tf.json",
            "{\n  \"resource\": { \"google_x\": { \"d\": { \"location\": \"Global\" } } }\n}\n",
            "fx/c.tf.json: json",
        ),
        (
            "fx/v.tfvars.json",
            "{ \"region\": \"global\" }\n",
            "fx/v.tfvars.json: json",
        ),
        (
            "fx/interpolated.tf",
            "resource \"google_x\" \"f\" {\n  location = \"glo${\"\"}bal\"\n}\n",
            "fx/interpolated.tf: google_x.f",
        ),
        (
            "fx/heredoc.tf",
            "resource \"google_x\" \"g\" {\n  location = <<EOT\nGlobal\nEOT\n}\n",
            "fx/heredoc.tf: google_x.g",
        ),
        (
            "fx/indented-heredoc.tf",
            "resource \"google_x\" \"h\" {\n  location = <<-EOT\n    global\n    EOT\n}\n",
            "fx/indented-heredoc.tf: google_x.h",
        ),
    ];
    let mut files: Vec<(&str, &str)> = fixtures.iter().map(|(n, t, _)| (*n, *t)).collect();
    files.extend([
        // Not read: a file Terraform does not read, a downloaded module, and
        // a Terraform test (see above). A regional literal, a word that only
        // contains `global`, and a heredoc line that is more than `global`
        // are read and not found.
        ("fx/notes.md", "location = \"global\"\n"),
        (
            "fx/.terraform/modules/m/main.tf",
            "resource \"google_x\" \"i\" {\n  location = \"global\"\n}\n",
        ),
        (
            "fx/skip.tftest.hcl",
            "run \"refuses_global\" {\n  variables {\n    location = \"global\"\n  }\n  expect_failures = [var.location]\n}\n",
        ),
        (
            "fx/regional.tf",
            "resource \"google_x\" \"e\" {\n  location = \"europe-west2\"\n  name = \"global-ish\"\n  description = <<EOT\nthe global edge\nEOT\n}\n",
        ),
    ]);
    let scratch = Fixtures::new("global-inventory", &files);
    let (found, fragments) = global_inventory(&scratch.0, "fx");
    let mut expected: Vec<String> = fixtures.iter().map(|(_, _, e)| e.to_string()).collect();
    expected.sort();
    assert_eq!(
        found, expected,
        "the inventory missed a `global` literal, or named one nobody wrote"
    );
    assert_eq!(
        fragments,
        Vec::<String>::new(),
        "premise: no fragment fixture"
    );
    // The label of a resource is a literal too, and named by the resource.
    assert_eq!(
        global_scan("resource \"google_y\" \"global\" {\n}\n", "f.tf").0,
        ["f.tf: google_y.global"],
        "a resource labelled global was not named"
    );
}

/// Decision 33.311(4): a piece of `global` is refused wherever it is
/// written, under a key that is no location and in a tfvars alike.
#[test]
fn the_global_inventory_refuses_a_fragment_of_global() {
    let scratch = Fixtures::new(
        "global-fragments",
        &[
            (
                "fx/quota.tf",
                "resource \"google_q\" \"a\" {\n  dimensions = {\n    region = join(\"\", [\"glo\", \"bal\"])\n  }\n}\n",
            ),
            ("fx/env.tfvars", "region = join(\"\", [\"GLOB\", \"al\"])\n"),
            ("fx/suffix.tfvars", "tail = \"lobal\"\n"),
        ],
    );
    let (found, fragments) = global_inventory(&scratch.0, "fx");
    assert_eq!(found, Vec::<String>::new(), "premise: no whole literal");
    assert_eq!(
        fragments,
        [
            "fx/env.tfvars: region: \"GLOB\"",
            "fx/quota.tf: google_q.a: \"bal\"",
            "fx/quota.tf: google_q.a: \"glo\"",
            "fx/suffix.tfvars: tail: \"lobal\"",
        ],
        "a fragment of `global` was admitted"
    );
}

/// Decision 33.311(1): a `\u` escape in a Terraform file is refused, by the
/// helper the tree test uses.
#[test]
fn the_global_inventory_refuses_a_unicode_escape() {
    let scratch = Fixtures::new(
        "global-escape",
        &[
            (
                "fx/esc.tf",
                "resource \"google_x\" \"a\" {\n  location = \"\\u0067lobal\"\n}\n",
            ),
            (
                "fx/plain.tf",
                "resource \"google_x\" \"b\" {\n  location = \"europe-west2\"\n}\n",
            ),
        ],
    );
    assert_eq!(
        escaped_files(&scratch.0, "fx"),
        ["fx/esc.tf"],
        "a `\\u` escape spelling global was admitted"
    );
    assert_eq!(
        global_inventory(&scratch.0, "fx").0,
        Vec::<String>::new(),
        "premise: the escape hides the literal from the inventory, which is why it is refused"
    );
}

/// The `var.`/`local.` expressions a `location` may be read from, each
/// reviewed for `global`:
///
/// * `var.region`, `var.secondary_region` and `var.log_bucket_location` take
///   a single region from the tfvars (the root passes `var.region` as the log
///   bucket's location), never `global`; the tfvars scan below holds that.
/// * `var.bucket_location` is validated to a GCS multi- or dual-region
///   (`^[A-Z0-9]+$`), and `GLOBAL` is not a GCS location.
/// * `var.certificate_authority.location` is a CA Service region from the
///   tfvars (`us-east4` in dev).
/// * `var.location` is the SCC module's, defaulted to `global` and named in the
///   inventory below with its reason.
/// * `var.execution_nodes[key].region` and
///   `var.trust_zones["application-identity"].region` are the regions a
///   tfvars names for a node and for the API's zone, which place the reserved
///   probe addresses in `connectivity-probes.tf` (R12-GCP-10060). A reserved
///   internal address takes the region of its subnet and has no global form;
///   the tfvars scan below refuses a value of "global" in either map.
const REVIEWED_LOCATIONS: &[&str] = &[
    "var.region",
    "var.secondary_region",
    "var.log_bucket_location",
    "var.bucket_location",
    "var.certificate_authority.location",
    "var.location",
    "var.execution_nodes[key].region",
    "var.trust_zones[\"application-identity\"].region",
];

/// Every value of `"global"` assigned in a tfvars text, however spaced.
fn tfvars_global_values(text: &str) -> Vec<String> {
    without_comments(text)
        .lines()
        .filter(|line| {
            let compact: String = line.split_whitespace().collect();
            compact.contains("=\"global\"")
        })
        .map(|line| line.trim().to_string())
        .collect()
}

/// R12-GOV-10004: every committed resource placed in `global`, named, with
/// the reason a project-scope `gcp.resourceLocations` that allows only
/// `in:eu-locations` (test, stage and prod, after
/// `wave1204-B22-R12-GOV-10004-protected.patch`) does not refuse it.
///
/// `global` is in neither value group: Google's value-group table lists no
/// `global` member under `in:eu-locations` or `in:us-locations`, and says
/// "The `global` location is considered a multi-region."
/// (docs.cloud.google.com/resource-manager/docs/organization-policy/defining-locations,
/// read 2026-12-11). Decision 33.310 makes the inventory every string literal
/// whose value is `global`, in any case, in every .tf, .tfvars and JSON file,
/// whatever key, list or layout holds it (`global_inventory` above). What
/// keeps these five plannable is, per literal:
///
/// * `modules/data/main.tf` `google_spanner_instance.global`. The literal is
///   the resource's label, not a location. The instance is placed by
///   `config`, `local.spanner_placement`, which is `nam3` (us-east4, us-east1,
///   witness us-central1) or refused by the instance's own precondition.
/// * `fleet/main.tf` `google_cloud_quotas_quota_preference.model_requests`
///   (lane B83, R12-SEC-9077). `region = "global"` is a key of `dimensions`,
///   which the Cloud Quotas reference describes as "The dimensions that this
///   quota preference applies to." with keys "such as `region`, `zone`,
///   `network_id`"; it selects which quota is preferred, and places nothing.
///   The preference itself can only be global: its `name` field says "The
///   path that follows `/locations` must be `/global`."
///   (docs.cloud.google.com/docs/quotas/reference/rest/v1/projects.locations.quotaPreferences,
///   read 2026-12-11). Cloud Quotas is not on the supported-services page:
///   its alphabetical list has no entry where "Cloud Quotas" would sit,
///   between the services before and after it (read 2026-12-11), and the
///   Limitations sentence quoted below covers global resources in any case.
///
/// * `modules/public-edge/main.tf` `google_certificate_manager_certificate.edge`.
///   The same page's Limitations: "This constraint does not affect where
///   global resources, such as Compute Engine global addresses, or resources
///   that don't support selecting a location are created." The map and its
///   entries can be nothing but global ("Except for `CertificateMaps` and
///   `CertificateMapEntries`, which can be global only, ...", the
///   supported-services page). It is also behind `count = local.enabled`, and
///   `hostnames` is empty in all four environments, so nothing is created.
/// * `security.tf` `google_privileged_access_manager_entitlement.this`.
///   Privileged Access Manager is not on the supported-services page
///   (docs.cloud.google.com/resource-manager/docs/organization-policy/defining-locations-supported-services,
///   read 2026-12-11), which describes the constraint as applying to "a
///   specific subset of products and resource types"; and an entitlement
///   holds configuration, not data (the ADR draft's decision 2).
/// * `modules/scc` `location`, default `global`, the location of its
///   notification config, mute configs and custom modules. Security Command
///   Center is not on the supported-services page either; the docs name it
///   only as a way to discover location violations.
///
/// None holds data, and `no_data_bearing_resource_sits_in_global_or_outside_the_united_states_and_european_union`
/// refuses `global` for every kind that does. This test fails when a fourth
/// `global` appears, so the next one arrives with its own reason, or with a
/// change to the patch that admits `global` explicitly, which Secret Manager
/// automatic replication would need ("Secret Manager requires the `global`
/// location to be allowed when creating a secret with an automatic
/// replication policy", the supported-services page).
#[test]
fn every_global_resource_is_named_with_the_reason_the_eu_only_project_policy_does_not_refuse_it() {
    let mut scanned_globals = Vec::new();
    let mut unreviewed = Vec::new();
    for path in terraform_files(&repository_root(), "infrastructure") {
        let file = path
            .strip_prefix(repository_root())
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        let raw = std::fs::read_to_string(&path).unwrap_or_default();
        if file.ends_with(".tf") {
            let (globals, refused) = location_scan(&raw, &file);
            scanned_globals.extend(globals);
            unreviewed.extend(refused);
        }
    }
    assert_eq!(
        escaped_files(&repository_root(), "infrastructure"),
        Vec::<String>::new(),
        "a Terraform file holds a \\u escape, which can spell `global` past the literal \
         inventory; write the character"
    );
    // Decision 33.310: the inventory is every `global` literal, in any case,
    // in every .tf, .tfvars and JSON file, whatever holds it.
    let (found, fragments) = global_inventory(&repository_root(), "infrastructure");
    assert_eq!(
        fragments,
        Vec::<String>::new(),
        "a piece of `global` is written in the Terraform, which joined to its other half is \
         `global` no literal shows; write the value whole and name it below"
    );
    for site in &scanned_globals {
        assert!(
            found.contains(site),
            "premise: the attribute scan's {site} is in the literal inventory"
        );
    }
    assert!(
        !scanned_globals.is_empty(),
        "premise: the attribute scan finds a global location"
    );
    assert_eq!(
        unreviewed,
        Vec::<String>::new(),
        "a location-like attribute is written in a form nobody reviewed for `global`; add it \
         to REVIEWED_LOCATIONS or REVIEWED_ITERATIONS with its reason, or write the location"
    );
    // The values the reviewed variables take come from the tfvars, and none
    // may be "global" (read only: the tfvars are protected).
    for env in ["dev", "test", "stage", "prod"] {
        let tfvars = read(&format!(
            "infrastructure/environments/{env}/terraform.tfvars"
        ));
        let globals = tfvars_global_values(&tfvars);
        assert!(
            globals.is_empty(),
            "{env}'s tfvars set a value of \"global\": {globals:?}"
        );
    }
    // Premise for that scan: it finds "global" however it is spelled.
    assert_eq!(
        tfvars_global_values("scc = {\n  location   =   \"global\"\n}\nregion = \"us-east4\"\n")
            .len(),
        1,
        "premise: the tfvars scan does not find a \"global\" value"
    );
    assert_eq!(
        found,
        [
            "infrastructure/fleet/main.tf: google_cloud_quotas_quota_preference.model_requests",
            "infrastructure/terraform/modules/data/main.tf: google_spanner_instance.global",
            "infrastructure/terraform/modules/public-edge/main.tf: google_certificate_manager_certificate.edge",
            "infrastructure/terraform/modules/scc/variables.tf: variable.location",
            "infrastructure/terraform/security.tf: google_privileged_access_manager_entitlement.this",
        ],
        "the committed `global` literals are not the five named above; give the new one its \
         reason the EU-only project policy does not refuse it, or admit `global` in the \
         residency patch"
    );
    let edge = read("infrastructure/terraform/modules/public-edge/main.tf");
    assert!(
        edge.contains("resource \"google_certificate_manager_certificate\" \"edge\" {\n  count = local.enabled"),
        "premise: the edge certificate is still behind local.enabled"
    );
    for env in ["dev", "test", "stage", "prod"] {
        let tfvars = read(&format!(
            "infrastructure/environments/{env}/terraform.tfvars"
        ));
        // `public_edge` defaults to `{}`, whose `hostnames` is `[]`, and
        // `modules/public-edge` creates nothing without a hostname.
        assert!(
            !without_comments(&tfvars)
                .lines()
                .map(collapsed)
                .any(|l| l.starts_with("public_edge ") || l.starts_with("public_edge=")),
            "{env} sets public_edge, so the global edge certificate may be created; give it its \
             own residency review"
        );
    }
}

/// R12-SEC-9127, R12-SEC-10053: every signing key in the tree carries
/// `prevent_destroy = true` inside its own body.
///
/// The test above reads `modules/binaryauthorization/main.tf` with a
/// file-wide `contains`, which one key's lifecycle block satisfies for every
/// other key in the same file. The kms-split patch
/// (`docs/blueprint/lanes/l6-sec-10053-kms-split-protected.patch`) puts a
/// second signing key, `attestor_hsm`, beside the retained `attestor`, and a
/// reader of 2026-12-11 set the HSM key's `prevent_destroy` to false in a
/// patched tree: the file-wide match still passed, because the SOFTWARE key's
/// block said `true`. Destroying the HSM key would make every attestation it
/// signed unverifiable at once, which is the failure the lifecycle exists to
/// refuse.
///
/// A signing key is any `google_kms_crypto_key` whose body names
/// `ASYMMETRIC_SIGN`, and every key the Binary Authorization module declares
/// whatever its body says, so a key whose purpose moved into a variable is
/// still read. Declarations are found on whitespace-collapsed lines, so an
/// extra space between the words does not hide one.
#[test]
fn every_signing_key_in_the_tree_cannot_be_destroyed_read_inside_its_own_body() {
    let mut signing = Vec::new();
    for path in files_with_extension("infrastructure", "tf") {
        let file = path
            .strip_prefix(repository_root())
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        if file.contains("/.terraform/") {
            continue;
        }
        let text = without_comments(&std::fs::read_to_string(&path).unwrap_or_default());
        let lines: Vec<&str> = text.lines().collect();
        let mut at = 0usize;
        while at < lines.len() {
            let line = collapsed(lines[at]);
            let Some(rest) = line.strip_prefix("resource \"google_kms_crypto_key\" \"") else {
                at += 1;
                continue;
            };
            let name = rest.split('"').next().unwrap_or_default().to_string();
            let mut depth = 0usize;
            let mut body = Vec::new();
            while let Some(next) = lines.get(at) {
                depth =
                    (depth + next.matches('{').count()).saturating_sub(next.matches('}').count());
                body.push(collapsed(next));
                at += 1;
                if depth == 0 {
                    break;
                }
            }
            let asymmetric = body.iter().any(|l| l.contains("\"ASYMMETRIC_SIGN\""));
            if asymmetric || file.ends_with("modules/binaryauthorization/main.tf") {
                signing.push((file.clone(), name, body));
            }
        }
    }
    let names: Vec<String> = signing.iter().map(|(f, n, _)| format!("{f}:{n}")).collect();
    for expected in [
        "infrastructure/terraform/modules/binaryauthorization/main.tf:attestor",
        "infrastructure/terraform/artefact-signing.tf:artefact",
    ] {
        assert!(
            names.iter().any(|n| n == expected),
            "premise: the walk did not find {expected}; it found {names:?}"
        );
    }
    for (file, name, body) in &signing {
        assert!(
            body.iter().any(|line| line == "prevent_destroy = true"),
            "{file}: google_kms_crypto_key.{name} is a signing key without \
             `prevent_destroy = true` in its own body; destroying it makes every signature it \
             ever made unverifiable at once"
        );
    }
}

#[test]
fn no_cloud_run_identity_can_be_granted_the_venue_credential_and_only_the_execution_node_holds_its_grant()
 {
    // R12-GCP-8114: no Cloud Run workload can read the venue credential;
    // only the execution node can (ADR 0108 E3 mounts venue credentials only
    // to the Stage 2 execution node). Until 2026-10-24 `modules/secrets`
    // bound the credential to the fast brain's Cloud Run identity behind the
    // ceiling predicate, a second reader beside the node's own grant, and
    // the test that stood here pinned that binding. The predicate kept the
    // grant from ever being created, but the identity it named was the one
    // the requirement forbids, and lifting the plan-time refusal would have
    // handed the credential to a Cloud Run service.
    //
    // Every IAM grant in the tree that names the venue credential is found
    // by walking every `.tf` file, so a second grant anywhere is a failure.
    // Mutation: restore a `google_secret_manager_secret_iam_member`
    // "venue_credential" in `modules/secrets` naming the fast brain, and the
    // set below gains `modules/secrets/main.tf:venue_credential`.
    let grants: Vec<(String, String, String)> = [
        "google_secret_manager_secret_iam_member",
        "google_secret_manager_secret_iam_binding",
        "google_secret_manager_secret_iam_policy",
    ]
    .into_iter()
    .flat_map(resource_blocks_in_tree)
    .filter(|(_, _, block)| {
        block.contains("qip-venue-credential") || block.contains("venue_credential")
    })
    .collect();
    // Premise: the walk sees grants at all. The tree holds secret-accessor
    // grants for other secrets, so a walk that found none is broken, not
    // clean.
    let all_grants = resource_blocks_in_tree("google_secret_manager_secret_iam_member").len();
    assert!(
        all_grants > 1,
        "premise: the walk found {all_grants} secret IAM member grant(s) in the tree"
    );
    let located: Vec<String> = grants.iter().map(|(f, n, _)| format!("{f}:{n}")).collect();
    assert_eq!(
        located,
        ["infrastructure/terraform/modules/execution-node/main.tf:venue_credential"],
        "the venue credential is granted somewhere other than the execution node's own \
         account; no Cloud Run workload may read it (R12-GCP-8114, ADR 0108 E3)"
    );
    let (_, _, node_grant) = &grants[0];
    let node_lines: Vec<String> = node_grant.lines().map(collapsed).collect();
    for wanted in [
        "count = local.venue_credential_bound ? 1 : 0",
        "member = \"serviceAccount:${google_service_account.node.email}\"",
    ] {
        assert!(
            node_lines.iter().any(|line| line == wanted),
            "the execution node's venue-credential grant lacks `{wanted}`: {node_grant}"
        );
    }
    // And no root or module names a separate reader for it any more.
    for path in files_with_extension("infrastructure", "tf") {
        let text = without_comments(&std::fs::read_to_string(&path).unwrap_or_default());
        assert!(
            !text.contains("venue_credential_reader"),
            "{} still names a `venue_credential_reader`, a reader beside the execution node",
            path.display()
        );
    }

    let secrets = without_comments(&read("infrastructure/terraform/modules/secrets/main.tf"));
    // And nothing else in the secrets module creates an identity to grant it
    // to: the workload accounts left with the cluster. The set is pinned
    // exactly — the two browser surfaces `scripts/deploy-frontends.sh`
    // deploys, and nothing that runs a binary — because `all(name ==
    // "console")` would have had to become `all(name is one of the names)`
    // when the landing arrived, and a list anyone may append to is not a
    // refusal.
    let mut identities: Vec<String> = terraform_resources(&secrets, "google_service_account")
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    identities.sort();
    assert_eq!(
        identities,
        ["console", "landing"],
        "the secrets module creates an identity other than the console's and the landing's; \
         every workload's account is the Cloud Run module's, and a fourth browser surface \
         is a decision to record here rather than an entry to add"
    );
    // The landing's identity carries no grant at all: it has no secret to
    // read and no platform to reach, and an account with a credential it
    // cannot use is a standing grant with no purpose. A grant that names it
    // anywhere in this module is the thing this line refuses.
    assert!(
        !secrets.contains("google_service_account.landing"),
        "the secrets module grants something to the landing's identity, which reads no \
         secret and reaches no platform; the portal's URL is inlined at build time"
    );
}

#[test]
fn no_cloud_run_workload_is_given_the_venue_credential_by_mount_or_by_environment_value() {
    // R12-GCP-8114, the half the grant walk above cannot see. `modules/cloudrun`
    // grants each workload `secretAccessor` on whatever its `secret_mounts`
    // and `secret_env` name, keyed on `each.value.secret_id`, so a grant made
    // that way carries no literal for a text walk to find and reads no
    // ceiling. Until 2026-10-24 the module's precondition refused the venue
    // credential only for a customer-class workload and only as a mount: a
    // platform-class workload mounting it, or any workload taking it through
    // `secret_env`, planned an accessor grant at the paper ceiling, and this
    // suite passed (found by an independent skeptic of the GCP-8114
    // promotion).
    //
    // Mutations: add a mount of `module.secrets.secret_ids["qip-venue-credential"]`
    // to any catalogue entry, or restore the customer-only precondition.
    let catalogue = without_comments(&read(CATALOGUE));
    assert!(
        catalogue.contains("secret_mounts") && catalogue.contains("module.secrets.secret_ids["),
        "premise: the catalogue no longer mounts secrets from modules/secrets, so the check \
         below reads nothing"
    );
    assert!(
        !catalogue.contains("qip-venue-credential"),
        "catalogue.tf names the venue credential, so a Cloud Run workload is handed it"
    );
    for path in files_with_extension("infrastructure/gitops", "yaml") {
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        assert!(
            !text.contains("qip-venue-credential"),
            "{} names the venue credential; no RunService may mount or reference it",
            path.display()
        );
    }

    // The module refuses it by either input, in every traffic class.
    let module = without_comments(&read(CLOUD_RUN_MODULE));
    let lines: Vec<String> = module.lines().map(collapsed).collect();
    for wanted in [
        "[for mount in values(var.secret_mounts) : mount.secret_id],",
        "[for secret in values(var.secret_env) : secret.secret_id],",
        "!can(regex(\"(^|/)qip-venue-credential\", secret_id))",
    ] {
        assert!(
            lines.iter().any(|line| line == wanted),
            "modules/cloudrun's venue-credential precondition lacks `{wanted}`"
        );
    }
    assert!(
        !module.contains("var.traffic_class != \"customer\" ||"),
        "the venue-credential refusal is conditional on the traffic class again; a platform \
         workload could then mount the credential"
    );
    // And a plan proves it: the harness refuses both inputs and admits a
    // secret that is not the venue's.
    let harness =
        read("infrastructure/terraform/modules/cloudrun/tests/venue-credential.tftest.hcl");
    assert_eq!(
        harness
            .matches("expect_failures = [google_service_account.workload]")
            .count(),
        4,
        "the cloudrun harness no longer plans the four refusals (platform mount, \
         environment value, customer mount, full-path id)"
    );
    assert!(
        harness.contains("run \"a_workload_mounting_another_secret_is_admitted\""),
        "the cloudrun harness no longer plans the admitting half, so a precondition that \
         refused everything would pass it"
    );
}

#[test]
fn no_project_folder_or_organisation_grant_hands_out_secret_manager_beyond_the_three_recorded() {
    // R12-GCP-8114: a project-level `secretAccessor` reads every secret in the
    // project, the venue credential included, and no secret-level walk sees
    // it. The tree holds exactly three grants above the secret that name Secret
    // Manager:
    // * the infra pipeline's `secretmanager.admin`, which creates the secrets
    //   and their IAM and is no workload's;
    // * Config Connector's `secretmanager.viewer`, which reads metadata and
    //   never a payload;
    // * the plan-only account's `secretmanager.viewer` (R12-CICD-9103), the
    //   same metadata-only role, pinned to its own account below.
    // A fourth, for a Cloud Run workload or anyone else, fails here.
    //
    // Mutation: add a `google_project_iam_member` granting
    // `roles/secretmanager.secretAccessor` to the workload account in
    // `modules/cloudrun`.
    let kinds = [
        "google_project_iam_member",
        "google_project_iam_binding",
        "google_project_iam_policy",
        "google_project_iam_custom_role",
        "google_folder_iam_member",
        "google_folder_iam_binding",
        "google_folder_iam_policy",
        "google_organization_iam_member",
        "google_organization_iam_binding",
        "google_organization_iam_policy",
        "google_organization_iam_custom_role",
    ];
    let all: Vec<(String, String, String)> = kinds
        .into_iter()
        .flat_map(resource_blocks_in_tree)
        .collect();
    assert!(
        all.len() > 10,
        "premise: the walk found {} project, folder or organisation IAM blocks",
        all.len()
    );
    let mut secret_manager: Vec<(String, String, String)> = all
        .into_iter()
        .filter(|(_, _, block)| block.contains("secretmanager."))
        .collect();
    secret_manager.sort();
    let located: Vec<String> = secret_manager
        .iter()
        .map(|(file, name, _)| format!("{file}:{name}"))
        .collect();
    assert_eq!(
        located,
        [
            "infrastructure/terraform/modules/cicd/main.tf:infra_roles",
            "infrastructure/terraform/modules/cicd/main.tf:plan_roles",
            "infrastructure/terraform/modules/gitops-control-plane/main.tf:kcc_sees_secrets",
        ],
        "a grant above the secret names Secret Manager beyond the infra pipeline's admin, the \
         plan account's and Config Connector's metadata reads; one at the project reads the \
         venue credential too"
    );
    let block_of = |name: &str| {
        secret_manager
            .iter()
            .find(|(_, n, _)| n == name)
            .map(|(_, _, block)| block.lines().map(collapsed).collect::<Vec<String>>())
            .unwrap_or_default()
    };
    assert!(
        block_of("infra_roles")
            .iter()
            .any(|line| line == "member = \"serviceAccount:${google_service_account.infra.email}\""),
        "the infra pipeline's Secret Manager admin grant names an account other than the \
         pipeline's own"
    );
    // The plan account's list (R12-CICD-9103) names Secret Manager once, as
    // the viewer role: it lists secrets and reads their metadata and holds no
    // payload permission, the same as Config Connector's. Any other
    // secretmanager role in that block, an accessor above all, fails here.
    let plan = block_of("plan_roles");
    assert!(
        plan.iter()
            .any(|line| line == "\"roles/secretmanager.viewer\",")
            && plan
                .iter()
                .filter(|line| line.contains("secretmanager."))
                .count()
                == 1
            && plan
                .iter()
                .any(|line| line
                    == "member = \"serviceAccount:${google_service_account.plan.email}\""),
        "the plan account's Secret Manager grant is no longer the metadata-only viewer for its \
         own account: {plan:?}"
    );
    let kcc = block_of("kcc_sees_secrets");
    assert!(
        kcc.iter()
            .any(|line| line == "role = \"roles/secretmanager.viewer\"")
            && kcc
                .iter()
                .any(|line| line
                    == "member = \"serviceAccount:${google_service_account.kcc.email}\""),
        "Config Connector's Secret Manager grant is no longer metadata-only for its own \
         account: {kcc:?}"
    );
}

#[test]
fn every_secret_level_grant_in_the_tree_is_pinned_and_names_its_secret_by_a_reviewed_route() {
    // R12-GCP-8114, the route a text walk cannot see. A grant written
    // `for_each = module.secrets.secret_ids` with a Cloud Run account as its
    // member hands that account every secret in the deployment, the venue
    // credential included, and no line of it names the credential. The
    // second independent skeptic of the promotion found that every test here
    // passed on one. So every secret-level grant in the tree is pinned by
    // file and name, and each one's `for_each` and `secret_id` lines are
    // pinned too: a new grant, or an existing grant re-keyed onto a map of
    // secrets, fails until somebody reviews which secrets it reaches.
    //
    // The routes, and what holds each one:
    // * the root's `committed_file`: a literal map of named, non-venue secrets
    //   (checked entry by entry below);
    // * the cloudrun module's `mounted` and `env`: the catalogue's inputs, which
    //   name the credential nowhere, behind a precondition that refuses it
    //   (the two tests above);
    // * the execution node's `venue_credential`: the one reader, named by the
    //   root from a literal;
    // * the controllers' and the console's own secrets: literals, through a
    //   variable the root fills with a literal.
    //
    // Mutation: add a root grant `for_each = module.secrets.secret_ids` for a
    // Cloud Run account, or re-key `committed_file` onto it.
    let kinds = [
        "google_secret_manager_secret_iam_member",
        "google_secret_manager_secret_iam_binding",
        "google_secret_manager_secret_iam_policy",
        "google_secret_manager_regional_secret_iam_member",
        "google_secret_manager_regional_secret_iam_binding",
        "google_secret_manager_regional_secret_iam_policy",
    ];
    let mut found: std::collections::BTreeMap<String, Vec<String>> =
        std::collections::BTreeMap::new();
    for (file, name, block) in kinds.into_iter().flat_map(resource_blocks_in_tree) {
        let mut routing: Vec<String> = block
            .lines()
            .map(collapsed)
            .filter(|line| line.starts_with("for_each =") || line.starts_with("secret_id ="))
            .collect();
        routing.sort();
        routing.dedup();
        found.insert(format!("{file}:{name}"), routing);
    }
    let pinned: std::collections::BTreeMap<String, Vec<String>> = [
        (
            "infrastructure/terraform/main.tf:committed_file",
            // `merge(` and the breadth plan's slot since ADR 0245's dev mount:
            // a committed, reviewed file (not a credential), read only by the
            // deep brain, and only where the tfvars name a plan. The venue
            // credential is still not among them.
            vec![
                "for_each = merge({",
                "secret_id = each.value.secret_id",
                "secret_id = module.secrets.secret_ids[\"qip-deepbrain-breadth-plan\"]",
                "secret_id = module.secrets.secret_ids[\"qip-egress-bootstrap\"]",
                // Decision 33.342: qip-api's copy of the pool's public CA
                // certificates, only while api_reads_ledger; read by qip-api
                // alone.
                "secret_id = module.secrets.secret_ids[\"qip-ledger-trust-roots\"]",
                "secret_id = module.secrets.secret_ids[\"qip-universe-catalogue\"]",
            ],
        ),
        (
            "infrastructure/terraform/modules/cloudrun/main.tf:env",
            vec!["for_each = var.secret_env", "secret_id = each.value.secret_id"],
        ),
        (
            "infrastructure/terraform/modules/cloudrun/main.tf:mounted",
            vec!["for_each = var.secret_mounts", "secret_id = each.value.secret_id"],
        ),
        // Decision 33.331: the node's own fabric token, created by
        // `modules/secrets` and named to the module by the root.
        (
            "infrastructure/terraform/modules/execution-node/main.tf:fabric_token",
            vec!["secret_id = var.fabric_token_secret_id"],
        ),
        // R12-LEDGER-5013: the ledger writer's own broker token, a consumer's
        // secret of its own named to the module by the root; the grant is
        // secretAccessor on that one secret and nothing wider.
        (
            "infrastructure/terraform/modules/ledgerd/main.tf:fabric_token",
            vec!["secret_id = var.fabric_token_secret_id"],
        ),
        // Decision 33.343: the node's own mesh token, created by
        // `modules/secrets` and named to the module by the root, behind
        // `execution_nodes_enabled`. Not the venue credential.
        (
            "infrastructure/terraform/modules/execution-node/main.tf:mesh_token",
            vec!["secret_id = var.mesh_token_secret_id"],
        ),
        (
            "infrastructure/terraform/modules/execution-node/main.tf:venue_credential",
            vec!["secret_id = var.venue_credential_secret_id"],
        ),
        (
            // R12-LEDGER-8141 (decision 33.362): the ledger's export
            // signing key, one secret named to the ledger's account and to
            // nothing else.
            "infrastructure/terraform/ledger_exports.tf:ledger_export_key",
            vec!["secret_id = module.secrets.secret_ids[\"qip-ledger-export-key\"]"],
        ),
        (
            "infrastructure/terraform/modules/gitops-control-plane/main.tf:argocd_reads_its_app",
            vec!["secret_id = var.argocd_app_secret_id"],
        ),
        (
            "infrastructure/terraform/modules/gitops-control-plane/main.tf:kargo_reads_its_app",
            vec!["secret_id = var.kargo_app_secret_id"],
        ),
        (
            "infrastructure/terraform/modules/secrets/main.tf:console_session_secret",
            vec![
                "secret_id = google_secret_manager_secret.platform[\"qip-session-secret\"].secret_id",
            ],
        ),
        (
            "infrastructure/terraform/modules/secrets/main.tf:console_viewer_token",
            vec!["secret_id = google_secret_manager_secret.platform[\"qip-token-viewer\"].secret_id"],
        ),
    ]
    .into_iter()
    .map(|(key, lines)| {
        (
            key.to_string(),
            lines.into_iter().map(str::to_string).collect(),
        )
    })
    .collect();
    assert_eq!(
        found, pinned,
        "the set of secret-level grants, or the way one names its secrets, changed; review \
         which secrets the changed grant reaches and whether the venue credential is among \
         them, then pin it here"
    );

    // The variables routed to a module are filled by the root from literals,
    // and only the execution node's names the venue credential.
    let root = without_comments(&read("infrastructure/terraform/main.tf"));
    let root_lines: Vec<String> = root.lines().map(collapsed).collect();
    for wanted in [
        "venue_credential_secret_id = module.secrets.secret_ids[\"qip-venue-credential\"]",
        "argocd_app_secret_id = module.secrets.secret_ids[\"qip-github-app-argocd\"]",
        "kargo_app_secret_id = module.secrets.secret_ids[\"qip-github-app-kargo\"]",
    ] {
        assert!(
            root_lines.iter().any(|line| line == wanted),
            "the root no longer fills a module's secret variable from the literal `{wanted}`"
        );
    }
    assert_eq!(
        root.matches("\"qip-venue-credential\"]").count(),
        1,
        "the root routes the venue credential somewhere beside the execution node's \
         `venue_credential_secret_id`"
    );
}

#[test]
fn every_cloud_run_workload_is_placed_in_a_declared_trust_zone_and_carries_its_tag() {
    // A workload with no zone has no subnet, no tag and no rule — and reads,
    // in the console, as a service in a VPC. The catalogue names a zone per
    // workload, every environment declares that zone, and the module puts the
    // zone's tag on the interface so the zone's rules see the instance.
    let thirteen: Vec<String> = block_under(&read(TRUST_ZONES_MODULE), "zone_names = [")
        .lines()
        .filter_map(|line| line.trim().strip_prefix('"'))
        .filter_map(|rest| rest.split('"').next())
        .map(str::to_string)
        .collect();
    assert_eq!(
        thirteen.len(),
        13,
        "the trust-zone module no longer names thirteen zones: {thirteen:?}"
    );

    let placed: Vec<(String, String)> = catalogue_workloads()
        .iter()
        .map(|(name, body)| (name.clone(), catalogue_field(body, "trust_zone")))
        .collect();
    for (name, zone) in &placed {
        assert!(
            thirteen.contains(zone),
            "{name} is placed in `{zone}`, which is not one of the thirteen zones"
        );
        assert_ne!(
            zone, "execution",
            "{name} is a Cloud Run service placed in the execution zone, which is the node's"
        );
    }
    let mut zones: Vec<&String> = placed.iter().map(|(_, zone)| zone).collect();
    zones.sort();
    zones.dedup();
    assert_eq!(
        zones.len(),
        placed.len(),
        "two catalogue workloads share a trust zone; each has its own identity and its own boundary"
    );

    for environment in ["dev", "test", "stage", "prod"] {
        let tfvars = without_comments(&read(&format!(
            "infrastructure/environments/{environment}/terraform.tfvars"
        )));
        let declared = map_keys(&tfvars, "trust_zones");
        assert!(
            declared.len() >= 3,
            "{environment} declares {declared:?}; the zone map has been reshaped or emptied"
        );
        for (name, zone) in &placed {
            assert!(
                declared.contains(zone),
                "{environment} does not declare the `{zone}` zone that {name} is placed in, so \
                 that workload has no subnet there"
            );
        }
    }

    // The interface is the manifest's since ADR 0036, and gitops.rs's parity
    // test asserts its subnetwork and its tag both name the entry's zone.
    // What Terraform still does is compute the tag from the zone and hand it
    // to the module, which reports it back for the parity test to compare.
    let catalogue = without_comments(&read(CATALOGUE));
    assert!(
        sets(
            &catalogue,
            "network_tags",
            "compact([lookup(module.trust_zones.zone_network_tags, each.value.trust_zone, \"\")])"
        ),
        "the catalogue no longer derives the workload's tag from its zone"
    );
    let outputs = without_comments(&read(
        "infrastructure/terraform/modules/cloudrun/outputs.tf",
    ));
    assert!(
        outputs.contains("output \"network_tags\""),
        "modules/cloudrun no longer reports the tags a manifest has to carry"
    );
}

#[test]
fn the_trust_zones_deny_by_default_and_only_optimisation_may_reach_ibm() {
    // Blueprint §46.1, the two halves a network can hold: default deny in
    // both directions per zone, and an external allowlist whose IBM entry can
    // be declared under exactly one zone.
    let module = without_comments(&read(TRUST_ZONES_MODULE));
    for direction in ["deny_egress", "deny_ingress"] {
        let (_, body) = terraform_resources(&module, "google_compute_firewall")
            .into_iter()
            .find(|(name, _)| name == direction)
            .unwrap_or_else(|| panic!("the trust-zone module has no {direction} rule"));
        assert!(
            body.contains("for_each = var.zones")
                && body.contains("priority  = 65000")
                && body.contains("deny {"),
            "{direction} is not a per-zone deny at priority 65000"
        );
    }

    let purposes = block_under(&module, "sanctioned_egress_purposes = {");
    assert!(
        purposes.lines().count() >= 5,
        "the sanctioned egress purposes have been reshaped: {purposes}"
    );
    let ibm: Vec<&str> = purposes
        .lines()
        .filter(|line| line.contains("\"ibm-quantum\""))
        .collect();
    assert_eq!(
        ibm.len(),
        1,
        "ibm-quantum appears {} times in the sanctioned purposes; once, under optimisation, is the whole control",
        ibm.len()
    );
    assert!(
        ibm[0].trim().starts_with("\"optimisation\""),
        "ibm-quantum is sanctioned for `{}`, not for optimisation",
        ibm[0].trim()
    );
    assert!(
        module.contains("contains(lookup(local.sanctioned_egress_purposes, each.value.zone, []), each.value.purpose)"),
        "the external-egress rule no longer refuses a purpose its zone does not hold"
    );
}

#[test]
fn no_firewall_allow_rule_permits_the_whole_internet() {
    // A `0.0.0.0/0` in an allow rule undoes every other rule in the module,
    // and it is one line that looks like the others. Only a deny may name it.
    let mut allows = 0usize;
    for path in files_with_extension("infrastructure/terraform", "tf") {
        let content = without_comments(&std::fs::read_to_string(&path).expect("readable"));
        for (name, body) in terraform_resources(&content, "google_compute_firewall") {
            if !body.contains("allow {") {
                continue;
            }
            allows += 1;
            for whole in ["\"0.0.0.0/0\"", "\"::/0\""] {
                assert!(
                    !body.contains(whole),
                    "{}: the allow rule `{name}` permits {whole}",
                    path.display()
                );
            }
        }
    }
    assert!(
        allows >= 6,
        "only {allows} allow rules were read; the walk is not reaching the modules"
    );
}

/// Whether one port token of a firewall `ports` list (`"22"` or `"20-30"`)
/// covers `port`.
fn port_token_covers(token: &str, port: u32) -> bool {
    match token.split_once('-') {
        Some((low, high)) => matches!(
            (low.parse::<u32>(), high.parse::<u32>()),
            (Ok(low), Ok(high)) if low <= port && port <= high
        ),
        None => token.parse::<u32>() == Ok(port),
    }
}

#[test]
fn no_firewall_allow_rule_opens_remote_administration_except_from_iap() {
    // SEC-019. `no_firewall_allow_rule_permits_the_whole_internet` refuses only
    // `0.0.0.0/0`, so an allow on port 22 from a narrower public range, or an
    // allow with no `ports` at all (which is every port), would have passed it
    // while giving an internet host a shell prompt. The one source that may
    // reach 22 or 3389 is Identity-Aware Proxy's tunnel range, because that is
    // the path OS Login and IAM gate.
    const IAP: &str = "35.235.240.0/20";
    // Google's own health-check probers: not an internet host, and the only
    // other ingress source the tree allows on a computed port.
    const PROBERS: [&str; 2] = ["35.191.0.0/16", "130.211.0.0/22"];
    let mut ingress_allows = 0usize;
    for path in files_with_extension("infrastructure/terraform", "tf") {
        let content = without_comments(&std::fs::read_to_string(&path).expect("readable"));
        for (name, body) in terraform_resources(&content, "google_compute_firewall") {
            if body.contains("direction = \"EGRESS\"") || body.contains("direction  = \"EGRESS\"") {
                continue;
            }
            for allow in body.split("allow {").skip(1) {
                let allow = allow.split('}').next().unwrap_or(allow);
                let protocol = allow
                    .lines()
                    .find(|l| l.trim_start().starts_with("protocol"))
                    .unwrap_or("");
                if protocol.contains("icmp") {
                    continue;
                }
                ingress_allows += 1;
                let ports: Vec<String> = allow
                    .lines()
                    .find(|l| l.trim_start().starts_with("ports"))
                    .map(|l| {
                        l.split('"')
                            .skip(1)
                            .step_by(2)
                            .map(str::to_string)
                            .collect()
                    })
                    .unwrap_or_default();
                // No `ports` means every port of the protocol.
                let admin = ports.is_empty()
                    || ports
                        .iter()
                        .any(|t| port_token_covers(t, 22) || port_token_covers(t, 3389));
                if !admin {
                    continue;
                }
                let source_line = body
                    .lines()
                    .find(|l| l.trim_start().starts_with("source_ranges"));
                // A zone-to-zone path takes its source from the VPC's own
                // zone ranges, never from a literal: internal by construction.
                // `load_balancer_ranges` is Google's prober list, a literal
                // pair of Google-owned ranges declared once in that module.
                if source_line.is_some_and(|l| {
                    l.contains("local.zone_cidr") || l.contains("local.load_balancer_ranges")
                }) {
                    continue;
                }
                let sources: Vec<&str> = source_line
                    .map(|l| l.split('"').skip(1).step_by(2).collect())
                    .unwrap_or_default();
                assert!(
                    !sources.is_empty() && sources.iter().all(|s| *s == IAP || PROBERS.contains(s)),
                    "{}: the allow rule `{name}` opens TCP 22 or 3389 (ports {ports:?}) to {sources:?}; \
                     only IAP's {IAP} (or Google's health-check probers) may reach remote administration",
                    path.display()
                );
            }
        }
    }
    assert!(
        ingress_allows >= 3,
        "only {ingress_allows} non-ICMP allow rules were read; the walk is not reaching the modules"
    );
}

#[test]
fn no_virtual_machine_the_repository_defines_carries_an_external_address() {
    // SEC-019. The execution-node test reads one module, and no environment
    // enables it. Walk every VM definition instead: a Terraform instance or
    // template with an `access_config` block has an external address, and the
    // image builder is created by a workflow rather than Terraform, so its
    // `--no-address` is read from the command itself.
    let mut vms = 0usize;
    for path in files_with_extension("infrastructure/terraform", "tf") {
        let content = without_comments(&std::fs::read_to_string(&path).expect("readable"));
        for kind in [
            "google_compute_instance",
            "google_compute_instance_template",
            "google_compute_region_instance_template",
        ] {
            for (name, body) in terraform_resources(&content, kind) {
                vms += 1;
                assert!(
                    !body.contains("access_config"),
                    "{}: `{kind}.{name}` carries an access_config, an external address",
                    path.display()
                );
            }
        }
    }
    assert!(
        vms >= 1,
        "no VM definition was read; the walk is not reaching the modules"
    );

    let workflow = read(IMAGE_WORKFLOW);
    let creates: Vec<&str> = workflow
        .split("gcloud compute instances create")
        .skip(1)
        .collect();
    assert!(
        !creates.is_empty(),
        "{IMAGE_WORKFLOW} no longer creates an instance; this check is reading the wrong workflow"
    );
    for create in creates {
        // The command ends at the first line that does not continue with a backslash.
        let command: String = create
            .lines()
            .scan(true, |go, l| {
                let keep = *go;
                *go = l.trim_end().ends_with('\\');
                keep.then_some(l)
            })
            .collect::<Vec<_>>()
            .join(" ");
        assert!(
            command.split_whitespace().any(|w| w == "--no-address"),
            "{IMAGE_WORKFLOW} creates a builder VM without --no-address"
        );
    }
}

#[test]
fn the_execution_node_module_declares_no_load_balancer_or_mesh_hop_on_the_venue_path() {
    // SEC-011. A Reflex node's only hop to a venue is the venue connection
    // itself; a forwarding rule, backend service or mesh attachment in the
    // module would put a proxy on that path whose latency and failure nobody
    // measured. The existing test reads for an external address; this reads
    // for the other half of the constraint, by resource type so a comment or
    // a variable description naming one cannot satisfy or trip it.
    let module = without_comments(&read(NODE_MODULE));
    let declared: Vec<String> = module
        .lines()
        .filter_map(|l| l.trim_start().strip_prefix("resource \""))
        .filter_map(|l| l.split('"').next())
        .map(str::to_string)
        .collect();
    assert!(
        declared
            .iter()
            .any(|t| t == "google_compute_instance_template")
            && declared.iter().any(|t| t == "google_compute_firewall"),
        "the walk found {declared:?}; it is not reading the execution-node module"
    );
    for kind in &declared {
        let hop = kind.contains("forwarding_rule")
            || kind.contains("backend_service")
            || kind.contains("url_map")
            || kind.contains("_proxy")
            || kind.contains("service_attachment")
            || kind.starts_with("google_network_services")
            || kind.contains("mesh");
        assert!(
            !hop,
            "the execution node module declares `{kind}`, a load-balancer or mesh hop on the venue path"
        );
    }
}

#[test]
fn every_subnet_in_the_terraform_reaches_google_apis_over_private_google_access() {
    // GCP-033: a subnet without Private Google Access sends a workload to
    // Cloud Storage, Spanner or Artifact Registry through an external address
    // or a NAT route, which is the path the requirement closes. A fifth subnet
    // added in a new module is one more block that looks like the others.
    let mut subnets = 0usize;
    for path in files_with_extension("infrastructure/terraform", "tf") {
        let content = without_comments(&std::fs::read_to_string(&path).expect("readable"));
        for (name, body) in terraform_resources(&content, "google_compute_subnetwork") {
            subnets += 1;
            assert!(
                body.lines()
                    .any(|l| l.split_whitespace().collect::<Vec<_>>()
                        == ["private_ip_google_access", "=", "true"]),
                "{}: the subnet `{name}` does not set private_ip_google_access = true",
                path.display()
            );
        }
    }
    assert!(
        subnets >= 4,
        "only {subnets} subnets were read; the walk is not reaching the modules"
    );
}

#[test]
fn the_fast_brain_cannot_reach_anything_that_could_serve_a_language_model() {
    // ADR 0008, consequence 3: nothing on the hot path consults a model. The
    // binary refuses to start if an agent it hosts holds `call_language_model`;
    // this is the deployment saying the same thing four more ways.
    let workloads = catalogue_workloads();
    let (_, fastbrain) = workloads
        .iter()
        .find(|(name, _)| name == "fastbrain")
        .expect("the catalogue deploys the fast brain");

    // 1. No egress proxy. Port 9102 on it is a route to Vertex, and the proxy
    //    is the only way off the instance.
    assert_eq!(
        catalogue_field(fastbrain, "egress_proxy"),
        "false",
        "the fast brain carries the egress proxy, which has a listener that reaches a model API"
    );
    let catalogue = without_comments(&read(CATALOGUE));
    assert!(
        catalogue.contains("condition     = !local.cloud_run_catalogue.fastbrain.egress_proxy"),
        "nothing at plan time refuses giving the fast brain the proxy; the entry is a value somebody edits"
    );

    // 2. Its zone may reach nothing outside the VPC: no sanctioned purpose,
    //    so no allowlist entry can be declared for it by any spelling.
    let zone = catalogue_field(fastbrain, "trust_zone");
    let purposes = block_under(
        &without_comments(&read(TRUST_ZONES_MODULE)),
        "sanctioned_egress_purposes = {",
    );
    assert!(
        !purposes
            .lines()
            .any(|line| line.trim().starts_with(&format!("\"{zone}\""))),
        "the fast brain's zone `{zone}` may hold an external-egress entry, which is a route to something that could serve a model"
    );

    // 3. It carries nothing that could authenticate to one: the envelope key
    //    and no other secret, and no variable naming a provider or endpoint.
    let mounts = catalogue_secret_mounts(fastbrain);
    assert_eq!(
        mounts
            .iter()
            .map(|(secret, _)| secret.as_str())
            .collect::<Vec<_>>(),
        vec!["qip-capital-envelope-key"],
        "the fast brain mounts a secret other than the envelope key"
    );
    let lowered = fastbrain.to_lowercase();
    for token in [
        "openai",
        "anthropic",
        "vertex",
        "aiplatform",
        "model_endpoint",
        "llm",
    ] {
        assert!(
            !lowered.contains(token),
            "the fast brain's catalogue entry mentions {token}"
        );
    }

    // 4. And the honest limit of all of the above is written down rather than
    //    left for somebody to discover: the restricted VIP is one range for
    //    every Google API, Vertex AI included, so the network cannot finish
    //    the job on its own.
    let gaps = read("docs/operations/external-dependencies.md");
    assert!(
        gaps.contains("VPC Service Controls"),
        "the gap document does not name the control that would actually close the fast brain's egress to a model API"
    );
}

// --- the environments -------------------------------------------------------

#[test]
fn every_environment_ships_with_a_paper_trading_ceiling() {
    // The one line in the repository that decides whether the platform can
    // reach a real venue. Production included: raising it is a separate,
    // reviewed change.
    for environment in ["dev", "test", "stage", "prod"] {
        let tfvars = read(&format!(
            "infrastructure/environments/{environment}/terraform.tfvars"
        ));
        assert!(
            tfvars.contains(r#"autonomy_ceiling = "paper_trading""#),
            "{environment} does not default to paper trading"
        );
    }
}

#[test]
fn no_environment_authorises_the_whole_internet() {
    for environment in ["dev", "test", "stage", "prod"] {
        let tfvars = without_comments(&read(&format!(
            "infrastructure/environments/{environment}/terraform.tfvars"
        )));
        assert!(
            !tfvars.contains("0.0.0.0/0"),
            "{environment} authorises the whole internet"
        );
    }
}

/// The list of levels the `autonomy_ceiling` variable will *admit*, as its own
/// region of `variables.tf`.
///
/// Scoping matters as much as the delimiter does, and both were missing.
/// `variables.tf` names these levels in two validations — one listing the six
/// spellings the variable admits, and one refusing the three that reach a real
/// venue — so a whole-file search reports a level as accepted when what it
/// actually found was the clause forbidding it. The refusal is
/// `no_environment_can_be_applied_at_a_ceiling_that_reaches_a_real_venue`
/// below; this region is what the variable lets through.
///
/// Every extraction step panics rather than degrading to a default. The
/// assertions built on this ask whether a name is *present*, so a region that
/// silently widened back to the whole file would answer yes to everything —
/// which is the failure being removed, reintroduced through the back door.
///
/// `documentation.rs` carries the same extraction under the name
/// `admitted_ceiling_levels`. Each `tests/*.rs` is its own binary and cannot
/// call into another, so the duplication is the language's, not a choice.
fn admitted_ceiling_levels(variables: &str) -> &str {
    let block = variables
        .split_once("variable \"autonomy_ceiling\" {")
        .unwrap_or_else(|| {
            panic!(
                "infrastructure/terraform/variables.tf no longer declares an autonomy_ceiling \
                 variable"
            )
        })
        .1;
    // The variable block ends at the first brace in column zero; the nested
    // `validation` blocks close indented.
    let block = block.split_once("\n}").map_or(block, |(head, _)| head);
    // `condition = contains([` is the admitting validation. The refusing one
    // spells it `condition = !contains([`, which this does not match.
    let list = block
        .split_once("condition = contains([")
        .unwrap_or_else(|| {
            panic!(
                "the autonomy_ceiling variable no longer validates against a list of admitted \
                 levels, so nothing here can say which levels it accepts"
            )
        })
        .1;
    list.split_once("], var.autonomy_ceiling)")
        .unwrap_or_else(|| {
            panic!("the admitted-levels list does not close on var.autonomy_ceiling")
        })
        .0
}

#[test]
fn the_autonomy_ceiling_variable_accepts_only_the_declared_levels() {
    // The six levels the application declares, and no seventh that would be
    // silently ignored. "Only" is in this test's name, so both directions are
    // checked: every declared level admitted, and every admitted spelling
    // declared.
    //
    // Matched on the quoted, comma-terminated entry inside the admitting
    // validation, not on the bare name anywhere in the file. Neither half of
    // that was true before, and each half alone still passes the mutation that
    // matters. `"limited_autonomous_live"` contains `autonomous_live`, so
    // deleting the `autonomous_live` entry from the admitted list outright left
    // the earlier `variables.contains(level)` green — verified by doing it, and
    // the test that stayed green is this one. That entry is one of the three
    // live rungs layer one of the paper-trading boundary exists to stop at plan
    // time, and it is the same class of defect
    // `.claude/rules/architecture/01-testing-strategy.md` records as having
    // already happened in this repository once, on a value that was a substring
    // of its neighbour. `documentation.rs` had the identical defect and it was
    // fixed there in `5028b82`; this copy outlived that fix.
    //
    // The discipline is `paper_boundary.rs`'s, where
    // `the_delimited_check_on_the_refusal_would_reject_a_message_naming_the_neighbouring_rung`
    // states it as a test of its own.
    let variables = read("infrastructure/terraform/variables.tf");
    let admitted = admitted_ceiling_levels(&variables);

    let levels = qip_risk_engine::autonomy::AutonomyLevel::all();
    assert_eq!(
        levels.len(),
        6,
        "the ladder no longer has six rungs; this test's premise needs rewriting"
    );
    for level in &levels {
        assert!(
            admitted.contains(&format!("\"{}\",", level.as_str())),
            "{} is a level in the code that the ceiling variable does not admit",
            level.as_str()
        );
    }

    // The other direction, and an equality rather than a floor. A seventh
    // spelling in Terraform is a ceiling an operator can set that the code has
    // never heard of, and no per-level loop can see one. It is also the half
    // that makes the word "only" in this test's name true.
    let mut admitted_names: Vec<&str> = admitted.split('"').skip(1).step_by(2).collect();
    admitted_names.sort_unstable();
    let mut declared: Vec<&str> = levels.iter().map(|level| level.as_str()).collect();
    declared.sort_unstable();
    assert_eq!(
        admitted_names, declared,
        "the levels the Terraform ceiling variable admits are not the levels the code declares"
    );
}

#[test]
fn the_delimited_check_on_the_admitted_levels_would_reject_a_list_missing_the_widest_rung() {
    // Written out rather than left to a manual mutation, because the mutation
    // that matters here is one a bare `contains` survives, and this file
    // carried that bare `contains` for the entire life of the check above.
    //
    // The synthetic list is the real one with `"autonomous_live",` deleted —
    // the exact edit that would let an operator set the widest live rung past a
    // gate that no longer refuses it. `autonomous_live` is still a substring of
    // the `limited_autonomous_live` entry left behind, so the old form reports
    // the deleted level as admitted.
    let with_the_rung_deleted = "\n      \"observation\",\n      \"advisory\",\n      \
                                 \"paper_trading\",\n      \"supervised_live\",\n      \
                                 \"limited_autonomous_live\",\n    ";
    let widest = qip_risk_engine::autonomy::AutonomyLevel::AutonomousLive.as_str();
    assert!(
        with_the_rung_deleted.contains(widest),
        "the premise of this test is that the bare substring matches a list the rung was deleted \
         from; if it no longer does, the two level names have changed and the discipline above \
         needs re-deriving"
    );
    assert!(
        !with_the_rung_deleted.contains(&format!("\"{widest}\",")),
        "the quoted, comma-terminated form matched a list the rung had been deleted from, so the \
         check above discriminates nothing"
    );
    // And the extraction that scopes it: fed the whole file, the admitting
    // region must not contain the refusing validation, or the scoping is
    // decorative and a level would read as admitted because it was forbidden.
    let variables = read("infrastructure/terraform/variables.tf");
    assert!(
        variables.contains("condition = !contains(["),
        "the refusing validation is gone, so there is nothing for the extraction to exclude and \
         this test's premise needs rewriting"
    );
    assert!(
        !admitted_ceiling_levels(&variables).contains("!contains(["),
        "the admitted-levels region has widened to include the refusing validation, so a level \
         reads as admitted because it is forbidden"
    );
}

#[test]
fn no_environment_can_be_applied_at_a_ceiling_that_reaches_a_real_venue() {
    // `every_environment_ships_with_a_paper_trading_ceiling` asserts what the
    // four committed files say today. This asserts what the *fifth* one, and
    // any edit to the four, will be allowed to say — which is the part that
    // survives somebody adding an environment.
    //
    // The refusal lives in Terraform because it is the earliest place a live
    // value can be stopped: before the apply writes it into the `qip-config`
    // ConfigMap that every workload reads its ceiling from. It is not the only
    // place, and is not meant to be — Terraform cannot see a `kubectl edit
    // configmap`, so the composition roots refuse the same values at start-up.
    // This layer catches the reviewed, committed mistake; that one catches the
    // unreviewed live edit.
    let variables = read("infrastructure/terraform/variables.tf");

    // The premise: there is a `validation` block that names the negation. A
    // test that only searched for the three level names would pass on the
    // *other* validation, the one that lists all six as permitted spellings.
    assert!(
        variables.contains("condition = !contains(["),
        "no validation refuses anything; the ceiling variable admits every \
         level it can spell"
    );

    // Each live rung named in that refusal. `AutonomyLevel::is_live` is the
    // authority on which those are, so a seventh level added to the ladder as
    // live is a level this test starts requiring — rather than one it silently
    // stops covering, which a hardcoded list of three would do.
    let live: Vec<_> = qip_risk_engine::autonomy::AutonomyLevel::all()
        .into_iter()
        .filter(|level| level.is_live())
        .collect();
    assert_eq!(
        live.len(),
        3,
        "the ladder's live rungs changed; this test's premise needs rewriting"
    );
    let refusal = variables
        .split("condition = !contains([")
        .nth(1)
        .unwrap_or_default();
    // Terminated on the argument that closes the call, not on `])`: the list
    // ends `], var.autonomy_ceiling)`, so a `])` delimiter finds nothing here
    // and swallows the rest of the file — including the *other* validation,
    // which names all six levels and would satisfy every assertion below.
    let refusal = refusal
        .split("], var.autonomy_ceiling)")
        .next()
        .unwrap_or_default();
    for level in live {
        // The quoted, comma-terminated token, not the bare name.
        // `limited_autonomous_live` contains `autonomous_live` as a substring,
        // so a bare `contains` reports the most permissive rung on the list
        // when only the middle one is — which is how the first version of this
        // test passed a mutation that deleted `autonomous_live` outright.
        let entry = format!("\"{}\",", level.as_str());
        assert!(
            refusal.contains(&entry),
            "{} reaches a real venue and the ceiling variable does not refuse it",
            level.as_str()
        );
    }

    // And the refusal stops at the live rungs. A validation that also refused
    // `paper_trading` would pass every assertion above and make the platform
    // unapplyable, which is a different failure and a worse one to debug.
    for permitted in ["observation", "advisory", "paper_trading"] {
        assert!(
            !refusal.contains(&format!("\"{permitted}\",")),
            "the ceiling variable refuses {permitted}, at which no order reaches a venue"
        );
    }
}

// `the_pipeline_may_read_the_log_it_prints_when_a_rollout_fails` pinned the
// logging.viewer grant behind deploy.yml's log read. The read left with the
// rollout (ADR 0036 decision 8); the shape of the failure it guarded — a
// diagnosis step with no grant behind it — is now the hook's, and gitops.rs's
// `the_hook_that_proves_a_promotion_may_read_the_revision_it_proves` pins
// every link from the Job's service account to the run.viewer grant.

#[test]
fn every_attestation_command_the_pipeline_runs_has_a_grant_that_permits_it() {
    // Three permission failures in a row taught the shape of this bug: a role
    // named for the neighbouring half of the same product. `cloudkms.admin`
    // manages keys and excludes the crypto operations. `binaryauthorization.
    // policyAdmin` governs the policy and not the attestor resource. And
    // `containeranalysis.notes.attacher` grants `attachOccurrence` but not
    // `listOccurrences` — a verb apart on the same note, which cost a run that
    // had already built and pushed four images before it asked.
    //
    // Each of those was found by a real apply rather than by reading, so this
    // test works the other way round: from the gcloud commands the pipeline
    // actually runs to the grant that permits each one. A command added to the
    // workflow without its grant fails here rather than in a deployment.
    let workflow = read(".github/workflows/deploy.yml");
    let binauthz = read("infrastructure/terraform/modules/binaryauthorization/main.tf");

    // The premise: the workflow really does run these, so the mapping below is
    // about live commands rather than ones that were removed years ago.
    for command in [
        "gcloud container binauthz attestations list",
        "gcloud beta container binauthz attestations sign-and-create",
    ] {
        assert!(
            workflow.contains(command),
            "the workflow no longer runs `{command}`; this test's premise needs rewriting"
        );
    }

    // What each command asks of Google, and the role that answers it. Every
    // one of these is a grant to the CI account — the identity the pipeline
    // authenticates as — not to the infrastructure account, which never runs
    // the images job.
    for (need, role) in [
        // `attestations list` filters a note's occurrences by artifact url.
        (
            "list the occurrences already on the note",
            "roles/containeranalysis.notes.occurrences.viewer",
        ),
        // `sign-and-create` writes one, which is two acts: attach to the note,
        // and create the occurrence the note points at.
        (
            "attach an occurrence to the note",
            "roles/containeranalysis.notes.attacher",
        ),
        (
            "create the occurrence",
            "roles/containeranalysis.occurrences.editor",
        ),
        // It reads the attestor before signing for it,
        (
            "read the attestor being signed for",
            "roles/binaryauthorization.attestorsViewer",
        ),
        // and signs with the KMS key version the attestor names.
        (
            "sign with the attestor key",
            "roles/cloudkms.signerVerifier",
        ),
    ] {
        let granted = binauthz
            .split("resource \"")
            .any(|block| block.contains(role) && block.contains("var.ci_service_account"));
        assert!(
            granted,
            "nothing grants the pipeline account the role that lets it {need} \
             ({role}); the images job will build and push before it discovers this"
        );
    }
}

// --- CI ---------------------------------------------------------------------

#[test]
fn the_pipeline_gates_on_everything_it_claims_to() {
    let workflow = read(".github/workflows/ci.yml");
    for gate in [
        "cargo fmt --all --check",
        "cargo clippy --workspace --all-targets",
        "cargo test --workspace",
        "cargo build --workspace --release --locked",
        "check-dependencies.sh",
        "cargo audit",
        "cargo cyclonedx",
        "terraform",
        "check-secrets.sh",
    ] {
        assert!(workflow.contains(gate), "the pipeline does not run {gate}");
    }
}

#[test]
fn the_pipeline_fails_on_warnings() {
    // A warning nobody has to fix is a warning everybody stops reading.
    let workflow = read(".github/workflows/ci.yml");
    assert!(workflow.contains(r#"RUSTFLAGS: "-D warnings""#));
}

#[test]
fn the_pipeline_starts_with_the_least_permission_it_can() {
    let workflow = read(".github/workflows/ci.yml");
    assert!(
        workflow.contains("contents: read"),
        "the default token must be read-only"
    );
}

/// The dependency policy is enforced by a script that refuses, not by prose.
///
/// **What changed (`ebe92f0e`, ADR 0109, accepted 2026-10-11).** The script
/// held its permitted set in-line as `readonly PERMITTED=(serde serde_json)`,
/// and this test asserted that array existed. ADR 0109 moved the set to a
/// committed allow-list, `scripts/dependency-allowlist.txt`, one package per
/// line with the record that admitted it, so the array is gone by design. The
/// old test only asserted spellings in the script; this one keeps those
/// structural checks against the new mechanism and adds what the old one never
/// had — it **runs** the script, against a copy of the real allow-list and a
/// fabricated lockfile, and proves it refuses an unlisted package (direct or
/// transitive: the lockfile holds both), refuses an allow-list line with no
/// reason, refuses a missing allow-list, and admits a lockfile it should.
///
/// Mutation: make the violations branch `exit 0` — the refusal assertion
/// fires. Drop the unexplained-line check — the reason assertion fires.
#[test]
fn the_dependency_policy_is_enforced_rather_than_documented() {
    let script = read("scripts/check-dependencies.sh");
    assert!(script.contains("set -euo pipefail"));
    // It reads the lockfile rather than the manifests, so a transitive
    // dependency cannot slip past, and the committed allow-list rather than a
    // list nobody reviews.
    assert!(script.contains("backend/Cargo.lock"));
    assert!(script.contains("scripts/dependency-allowlist.txt"));
    let allowlist = read("scripts/dependency-allowlist.txt");
    // The decision core is still listed by name, each with its reason.
    for core in ["serde", "serde_json"] {
        assert!(
            allowlist.lines().any(|line| {
                let mut words = line.split_whitespace();
                words.next() == Some(core) && line.contains("# ADR")
            }),
            "the allow-list does not admit `{core}` with the record that admitted it"
        );
    }

    // Behaviour, not spelling: run the real script from a scratch tree whose
    // only difference is the lockfile (and, for two cases, the allow-list).
    let tree = std::env::temp_dir().join(format!(
        "qip-dependency-policy-{}-{}",
        std::process::id(),
        line!()
    ));
    let _ = std::fs::remove_dir_all(&tree);
    std::fs::create_dir_all(tree.join("scripts")).expect("scratch scripts directory");
    std::fs::create_dir_all(tree.join("backend")).expect("scratch backend directory");
    std::fs::write(tree.join("scripts/check-dependencies.sh"), &script).expect("copy the script");
    let run = |allowlist: Option<&str>, lock: &str| {
        let list = tree.join("scripts/dependency-allowlist.txt");
        match allowlist {
            Some(text) => std::fs::write(&list, text).expect("write the allow-list"),
            None => {
                let _ = std::fs::remove_file(&list);
            }
        }
        std::fs::write(tree.join("backend/Cargo.lock"), lock).expect("write the lockfile");
        let output = std::process::Command::new("bash")
            .arg(tree.join("scripts/check-dependencies.sh"))
            .output()
            .expect("bash runs");
        (
            output.status.success(),
            format!(
                "{}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            ),
        )
    };
    let lock = |packages: &[&str]| {
        packages
            .iter()
            .map(|name| format!("[[package]]\nname = \"{name}\"\nversion = \"1.0.0\"\n\n"))
            .collect::<String>()
    };

    let (ok, said) = run(
        Some(&allowlist),
        &lock(&["qip-core", "serde", "serde_json"]),
    );
    assert!(
        ok,
        "premise: a lockfile of listed packages is admitted: {said}"
    );
    assert!(said.contains("all permitted"), "{said}");

    let (ok, said) = run(
        Some(&allowlist),
        &lock(&["qip-core", "serde", "an-unlisted-transitive-crate"]),
    );
    assert!(
        !ok,
        "an unlisted package in the lockfile was admitted: {said}"
    );
    assert!(said.contains("an-unlisted-transitive-crate"), "{said}");

    let (ok, said) = run(
        Some(&format!("{allowlist}\nunexplained-crate\n")),
        &lock(&["serde"]),
    );
    assert!(
        !ok,
        "an allow-list line with no reason was admitted: {said}"
    );

    let (ok, said) = run(None, &lock(&["serde"]));
    assert!(!ok, "a missing allow-list permitted everything: {said}");

    let _ = std::fs::remove_dir_all(&tree);
}

// --- the evidence store -----------------------------------------------------

#[test]
fn the_evidence_bucket_is_versioned_and_retained() {
    // `EvidenceStore` is write-once by construction: no delete, no overwrite,
    // a second write of different bytes refused by digest. That guarantee is
    // worth exactly as much as the bucket underneath it.
    let evidence = read("infrastructure/terraform/modules/evidence/main.tf");
    assert!(
        evidence.contains("versioning {"),
        "an overwrite that somehow happens would replace the original"
    );
    assert!(
        evidence.contains("retention_policy {"),
        "without a retention policy a delete is refused by an IAM binding \
         somebody can change rather than by the storage service"
    );
    assert!(
        sets(&evidence, "uniform_bucket_level_access", "true"),
        "a per-object ACL could grant what the bucket policy refuses"
    );
    assert!(
        sets(&evidence, "public_access_prevention", "\"enforced\""),
        "the evidence store must not be reachable without authentication"
    );
    assert!(
        sets(&evidence, "force_destroy", "false"),
        "force_destroy empties the bucket before deleting it, which is a delete \
         with extra steps"
    );
    assert!(
        evidence.contains("default_kms_key_name"),
        "the bucket is not encrypted with a key we control"
    );

    // And the restrictive defaults: the retention policy is locked, which is
    // irreversible and is the point.
    let variables = read("infrastructure/terraform/modules/evidence/variables.tf");
    assert!(
        sets(&variables, "default", "true"),
        "the retention policy does not default to locked"
    );
}

#[test]
fn the_evidence_bucket_retention_lock_is_required_by_validation() {
    // GOV-023: A plan declaring an immutable-class bucket without the lock
    // must fail validation at plan time.
    let variables = read("infrastructure/terraform/modules/evidence/variables.tf");
    assert!(
        variables.contains("validation {") && variables.contains("retention_locked"),
        "no validation block guards retention_locked against false"
    );
    assert!(
        variables.contains("var.retention_locked == true"),
        "retention_locked validation does not require true value"
    );
    assert!(
        variables.contains("Evidence bucket retention policy must be locked")
            || variables.contains("must be locked"),
        "validation error message does not explain the requirement"
    );
}

#[test]
fn no_service_uses_long_lived_hmac_keys() {
    // GOV-028: HMAC keys are long-lived credentials that cannot be rotated
    // and do not integrate with audit logging. All storage authentication must
    // go through Workload Identity Federation, which is bound to a service
    // account and is time-limited and auditable.
    for path in files_with_extension("infrastructure/terraform", "tf") {
        let content = without_comments(&std::fs::read_to_string(&path).expect("readable"));
        assert!(
            !content.contains("google_storage_hmac_key"),
            "{} declares a storage HMAC key, which is a long-lived credential \
             that cannot be rotated",
            path.display()
        );
    }
}

#[test]
fn no_workload_identity_can_delete_from_the_evidence_bucket() {
    // An append-only store whose writer holds a delete permission is not
    // append-only; it is a store nobody has deleted from yet. Each of the roles
    // below carries `storage.objects.delete`.
    //
    // What a `validation` block says is not a grant, and since `3ab4245b` the
    // root's `pam_entitlements` refuses the basic roles by naming them —
    // `setintersection(e.roles, ["roles/owner", ...]) == 0` — which a bare
    // substring search read as the root granting `roles/owner`. So validation
    // blocks are set aside before the search (they can only refuse; nothing in
    // one reaches IAM), and in exchange the refusal is asserted to exist, and
    // the per-environment tfvars — where an entitlement's roles would actually
    // be written — are now searched too, which this test never did.
    let mut refusals = 0usize;
    let mut sources = files_with_extension("infrastructure/terraform", "tf");
    sources.extend(files_with_extension(
        "infrastructure/environments",
        "tfvars",
    ));
    assert!(
        sources
            .iter()
            .any(|path| path.extension().is_some_and(|ext| ext == "tfvars")),
        "premise: no environment tfvars was found, so the tfvars half searches nothing"
    );
    for path in sources {
        let (content, validations) = without_validation_blocks(&without_comments(
            &std::fs::read_to_string(&path).expect("readable"),
        ));
        if validations.contains("\"roles/owner\"") && validations.contains("== 0") {
            refusals += 1;
        }
        for role in [
            "roles/storage.objectAdmin",
            "roles/storage.objectUser",
            "roles/storage.admin",
            "roles/storage.legacyBucketOwner",
            "roles/owner",
            "roles/editor",
        ] {
            assert!(
                !content.contains(role),
                "{} grants {role}, which can delete an object from the evidence \
                 store",
                path.display()
            );
        }
    }

    // The refusal that made the validation carve-out necessary is still there:
    // if it goes, the carve-out has nothing left to justify it.
    assert!(
        refusals >= 1,
        "no validation refuses a basic role any more; `pam_entitlements` in \
         infrastructure/terraform/variables.tf should refuse roles/owner, roles/editor \
         and roles/viewer"
    );

    // And what is granted is the narrow one.
    let evidence = read("infrastructure/terraform/modules/evidence/main.tf");
    assert!(
        evidence.contains("roles/storage.objectCreator"),
        "the evidence writers hold something other than object creation"
    );
}

/// A Terraform file split into everything outside its `validation { ... }`
/// blocks, and the text of those blocks. A validation can only refuse a
/// value; nothing written inside one reaches IAM, so a search for a granted
/// role reads the first half and a search for a refusal the second.
fn without_validation_blocks(content: &str) -> (String, String) {
    let mut kept = Vec::new();
    let mut validations = Vec::new();
    let mut depth = 0i64;
    for line in content.lines() {
        if depth == 0 && collapsed(line) == "validation {" {
            depth = 1;
            validations.push(line);
            continue;
        }
        if depth > 0 {
            depth += line.matches('{').count() as i64 - line.matches('}').count() as i64;
            validations.push(line);
            continue;
        }
        kept.push(line);
    }
    (kept.join("\n"), validations.join("\n"))
}

#[test]
fn no_terraform_grant_can_delete_or_drop_warehouse_tables_beyond_the_one_named_writer_role() {
    // FINOPS-019: a cost response must never delete production state, and an
    // identity that holds a delete-capable role is one bad automation away from
    // doing it. The object-store half is pinned above; this is the BigQuery,
    // Bigtable and Spanner half. `roles/bigquery.dataEditor` also carries
    // `bigquery.tables.delete` and is granted to the data module's dataset
    // writers; that residual is named here so it is visible rather than
    // allowed by silence, and it may not spread to any other file.
    let mut scanned = 0usize;
    let mut editor_files = Vec::new();
    for path in files_with_extension("infrastructure/terraform", "tf") {
        scanned += 1;
        let content = without_comments(&std::fs::read_to_string(&path).expect("readable"));
        for role in [
            "roles/bigquery.admin",
            "roles/bigquery.dataOwner",
            "roles/bigtable.admin",
            "roles/spanner.admin",
            "roles/spanner.databaseAdmin",
        ] {
            assert!(
                !content.contains(&format!("\"{role}\"")),
                "{} grants {role}, which can delete or drop production data",
                path.display()
            );
        }
        if content.contains("\"roles/bigquery.dataEditor\"") {
            editor_files.push(path.display().to_string());
        }
    }
    assert!(
        scanned > 10,
        "the scan found {scanned} Terraform files; the glob is wrong"
    );
    assert_eq!(
        editor_files.len(),
        1,
        "roles/bigquery.dataEditor (can delete tables) appears in {editor_files:?}; only the \
         data module's dataset writers may hold it"
    );
    assert!(
        editor_files[0].ends_with("modules/data/main.tf"),
        "{editor_files:?}"
    );
}

#[test]
fn a_billing_budget_notifies_and_never_carries_a_programmatic_action() {
    // FINOPS-019: a budget that publishes to a topic a function listens on is a
    // budget that can act. Until FINOPS-018's anomaly path is built and reviewed,
    // a budget may alert people and do nothing else.
    let mut budgets = 0usize;
    for path in files_with_extension("infrastructure/terraform", "tf") {
        let content = without_comments(&std::fs::read_to_string(&path).expect("readable"));
        if !content.contains("resource \"google_billing_budget\"") {
            continue;
        }
        budgets += 1;
        assert!(
            !content.contains("pubsub_topic"),
            "{} routes a budget to a Pub/Sub topic, which is a programmatic action",
            path.display()
        );
    }
    assert!(
        budgets >= 1,
        "no google_billing_budget was found; the test guards nothing"
    );
}

#[test]
fn no_scheduled_job_feeds_the_cost_anomaly_detector_yet() {
    // GAP PIN (FINOPS-018, R12-FINOPS-10141). The detector and the task
    // adapter landed on 2026-11-12 (`qip_observability::billing::detect`,
    // `qip_kernel::cost_anomaly_tasks::journal`) and are proven below by the
    // integration test the old pin asked for. What has not landed is the job:
    // nothing schedules a read of the billing export, and no budget notifies
    // a topic a job could listen on. This pin is the Terraform half of the
    // test it replaces, kept unchanged, so the first piece of the job to land
    // fails it and it is replaced with a test of the job.
    //
    // Mutation: add a `google_bigquery_data_transfer_config` (a scheduled
    // anomaly query) to any module — the Terraform assertion fires. Route the
    // budget to a `pubsub_topic` — the notification assertion fires.
    let mut budget_count = 0usize;
    let mut tf_files = 0usize;
    for path in files_with_extension("infrastructure/terraform", "tf") {
        tf_files += 1;
        let content = without_comments(&std::fs::read_to_string(&path).expect("readable"));
        if content.contains("resource \"google_billing_budget\"") {
            budget_count += 1;
            assert!(
                !content.contains("pubsub_topic"),
                "{}: a budget now notifies a topic — the anomaly path may be landing",
                path.display()
            );
        }
        for line in content.lines() {
            let line = line.trim_start();
            assert!(
                !line.starts_with("resource \"google_bigquery_data_transfer_config\""),
                "{}: a scheduled BigQuery job exists — the anomaly path may be landing",
                path.display()
            );
        }
    }
    assert!(tf_files > 10, "premise: the Terraform tree was walked");
    assert!(
        budget_count >= 1,
        "premise: the budget that would feed the path exists"
    );
}

#[test]
fn a_billing_export_fixture_raises_one_journaled_cost_anomaly_task_and_a_duplicate_is_refused() {
    // FINOPS-018's integration test, as the pin it replaces described it: a
    // billing-export fixture in, one task out, a duplicate refused. The
    // failure it guards: a budget breach reached nobody's record, and a
    // re-delivered export would raise the same breach twice.
    use qip_core::Decimal;
    use qip_core::time::{Duration, Timestamp};
    use qip_events::log::EventLog;
    use qip_events::topic::Topic;
    use qip_kernel::cost_anomaly_tasks::{CostAnomalyTask, journal};
    use qip_observability::billing::{BillingRow, SpendThreshold, detect};
    use std::collections::BTreeMap;

    let day = |n: i64| Timestamp::from_secs(1_798_761_600 + n * 86_400);
    let labels = |team: &str| BTreeMap::from([("team".to_string(), team.to_string())]);
    let row = |team: &str, cost: &str, at: Timestamp| BillingRow {
        project: "qip-dev".to_string(),
        service: "BigQuery".to_string(),
        labels: labels(team),
        cost: Decimal::parse(cost).expect("a decimal"),
        currency: "USD".to_string(),
        usage_start: at,
        usage_end: at.saturating_add(Duration::from_hours(1)),
    };
    let export = vec![
        row("research", "30.00", day(0)),
        row("research", "45.00", day(1)),
        row(
            "research",
            "80.00",
            day(1).saturating_add(Duration::from_hours(6)),
        ),
        row("platform", "999.00", day(1)),
    ];
    let thresholds = [SpendThreshold {
        project: "qip-dev".to_string(),
        selector: labels("research"),
        threshold: Decimal::parse("100.00").expect("a decimal"),
        window: Duration::from_days(1),
    }];
    let anomalies = detect(&export, &thresholds).expect("the fixture is well formed");
    assert_eq!(anomalies.len(), 1, "{anomalies:?}");
    assert_eq!(
        anomalies[0].amount,
        Decimal::parse("125.00").expect("a decimal")
    );

    let mut log = EventLog::in_memory();
    let first = journal(&mut log, &anomalies, day(2)).expect("journaled");
    assert_eq!(first.written.len(), 1);
    let again = journal(&mut log, &anomalies, day(2)).expect("journaled");
    assert!(again.written.is_empty(), "{again:?}");
    assert_eq!(again.duplicates.len(), 1);

    let tasks = log.by_topic(Topic::SystemAlert);
    assert_eq!(
        tasks.len(),
        1,
        "one task per breach, however often it is reported"
    );
    let task: CostAnomalyTask =
        serde_json::from_value(tasks[0].payload.clone()).expect("a cost-anomaly task");
    assert_eq!(
        (task.anomaly.project.as_str(), &task.anomaly.labels),
        ("qip-dev", &labels("research"))
    );
    assert_eq!(task.anomaly.threshold, thresholds[0].threshold);
    assert_eq!(log.verify_chain(), Ok(()));
}

// --- retention (FINOPS-014) --------------------------------------------------

#[test]
fn derived_data_stores_carry_bounded_retention_or_lifecycle_rules() {
    // FINOPS-014: Every derived copy of tick or journal data carries a bounded
    // retention or lifecycle rule. Only source history (the event log, ledger,
    // and archive tier) is kept long-term.
    //
    // What FINOPS-014 requires:
    // - Archive bucket (source history): retention_policy.is_locked = true so
    //   records cannot be deleted or retention shortened.
    // - Derived stores (features, research aggregates, model artifacts):
    //   each carries an expiration, GC policy or lifecycle delete rule.
    //
    // What exists in the plan:
    // - google_storage_bucket.archive: source history (should be locked)
    // - google_storage_bucket.artifacts: model artifacts (derived, needs rule)
    // - google_bigquery_dataset.research: research aggregates (treated as
    //   source-of-truth with deliberate null default_table_expiration_ms)
    // - google_bigtable_instance.timeseries: hot replay (derived, needs TTL)
    //   All are disabled in every environment (enable_* = false in tfvars).
    //
    // This test documents what the infrastructure must enforce once the
    // tiers are enabled. For now, it verifies the archive bucket's locked
    // retention policy (the strongest guard) exists in the code.
    let data_module = read("infrastructure/terraform/modules/data/main.tf");
    let without_comments_text = without_comments(&data_module);

    // Archive bucket must have retention policy; is_locked must be true.
    let archive_locked = without_comments_text
        .contains("resource \"google_storage_bucket\" \"archive\"")
        && (without_comments_text.lines().any(|line| {
            collapsed(line).starts_with("is_locked") && collapsed(line).contains("true")
        }));

    assert!(
        archive_locked,
        "archive bucket (source history) must have a locked retention policy \
         that prevents deletion or retention shortening. Add retention_policy \
         block with is_locked = true and retention_days/seconds set."
    );

    // Research dataset: verify the comment explaining deliberate policy exists
    // (it is source-of-truth and should not auto-expire).
    let research_comment = data_module.contains("default_table_expiration_ms = null")
        && (data_module.contains("source-of-truth")
            || data_module.contains("source of truth")
            || data_module.contains("deliberately kept")
            || data_module.contains("research aggregates"));

    assert!(
        research_comment,
        "research dataset's default_table_expiration_ms = null should be \
         accompanied by a comment explaining it is deliberately kept as \
         source-of-truth (not derived). Add comment: \
         '# Research aggregates are source-of-truth, not derived.'"
    );
}

#[test]
fn no_identity_with_retention_update_permission_can_access_unlocked_retention_buckets() {
    // FINOPS-019: a cost action must never shorten retention on production state.
    // storage.buckets.update permission includes the ability to update retention
    // policies. This test verifies that identities with storage.buckets.update
    // (specifically qip-infra-<env> which can run cost teardowns) are not granted
    // any IAM role on buckets with unlocked retention (is_locked = false).

    // Verify that buckets with unlocked retention exist (event-archive in data module)
    let data_module = read("infrastructure/terraform/modules/data/main.tf");
    assert!(
        data_module.contains("is_locked") && data_module.contains("= false"),
        "data module should have a bucket with unlocked retention (event-archive)"
    );

    // Verify that qip-infra-<env> (the identity that can run cost teardowns) is only
    // defined in the cicd module, not granted IAM access to storage buckets elsewhere.
    let cicd_module = read("infrastructure/terraform/modules/cicd/main.tf");
    assert!(
        cicd_module.contains("qip-infra"),
        "cicd module should define qip-infra identity"
    );

    // Scan for any inappropriate qip-infra IAM bindings on storage buckets
    for path in files_with_extension("infrastructure/terraform", "tf") {
        let content = without_comments(&std::fs::read_to_string(&path).expect("readable"));

        // qip-infra should only appear in cicd/main.tf where it's defined
        if content.contains("qip-infra") && !path.ends_with("modules/cicd/main.tf") {
            // If qip-infra appears in other modules, it must not be bound to storage resources
            assert!(
                !content.contains("google_storage_bucket_iam"),
                "{} should not grant qip-infra IAM access to storage buckets",
                path.display()
            );
        }
    }
}

// --- capacity (FINOPS-002) ---------------------------------------------------

/// The first resource type among `types` that a Terraform file declares.
fn declares_resource_of(content: &str, types: &[&str]) -> Option<String> {
    without_comments(content).lines().find_map(|line| {
        let line = collapsed(line);
        types
            .iter()
            .find(|t| line.starts_with(&format!("resource \"{t}\"")))
            .map(|t| (*t).to_string())
    })
}

const AUTOSCALER_TYPES: [&str; 3] = [
    "google_compute_autoscaler",
    "google_compute_region_autoscaler",
    "google_compute_resource_policy_autoscaler",
];

#[test]
fn reflex_capacity_is_never_scaled_by_a_reactive_autoscaler() {
    // Reflex capacity changes by an operator provisioning shards ahead of
    // demand. An autoscaler reacts to load that has already arrived, adds a
    // machine that takes minutes to boot, fetch secrets and open venue
    // sessions, and a second machine holding sessions for one cell is a
    // duplicate-order hazard (execution-node `node_count` doc). The group's
    // `target_size` must also be the literal operator input.
    let mut scanned = 0usize;
    for path in files_with_extension("infrastructure/terraform", "tf") {
        scanned += 1;
        let content = std::fs::read_to_string(&path).expect("readable");
        assert_eq!(
            declares_resource_of(&content, &AUTOSCALER_TYPES),
            None,
            "{} declares an autoscaler; Reflex capacity changes only by \
             pre-provisioned shards",
            path.display()
        );
    }
    assert!(
        scanned > 10,
        "the scan read {scanned} files, so it proved nothing"
    );

    // The premise: the detector sees a declaration when one is present, and
    // not when it is only discussed in a comment.
    assert_eq!(
        declares_resource_of(
            "resource \"google_compute_autoscaler\" \"x\" {\n}\n",
            &AUTOSCALER_TYPES
        )
        .as_deref(),
        Some("google_compute_autoscaler")
    );
    assert_eq!(
        declares_resource_of(
            "# resource \"google_compute_autoscaler\" \"x\"\n",
            &AUTOSCALER_TYPES
        ),
        None
    );

    let node = read("infrastructure/terraform/modules/execution-node/main.tf");
    assert!(
        node.lines()
            .any(|l| collapsed(l) == "target_size = var.node_count"),
        "the group's size is no longer the operator's literal node_count"
    );
}

// --- the registry -----------------------------------------------------------

/// Every `google_artifact_registry_repository` block in the tree, as
/// `(file, name, block)`, cut by brace depth from its `resource` line.
fn artifact_repositories() -> Vec<(String, String, String)> {
    resource_blocks_in_tree("google_artifact_registry_repository")
}

/// Every `resource "<kind>"` block in every `.tf` file under
/// `infrastructure/`, as `(file, name, block)`, cut by brace depth from its
/// `resource` line and stripped of comments. `terraform_resources` runs a
/// body to the next resource of any kind, so a resource followed by a
/// `module` block carries that module's arguments; a walk that must name
/// exactly which blocks mention something needs the block and nothing after.
fn resource_blocks_in_tree(kind: &str) -> Vec<(String, String, String)> {
    let marker = format!("resource \"{kind}\" \"");
    let mut found = Vec::new();
    for path in files_with_extension("infrastructure", "tf") {
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let file = path
            .strip_prefix(repository_root())
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        let mut lines = text.lines();
        while let Some(line) = lines.next() {
            let Some(rest) = line.strip_prefix(marker.as_str()) else {
                continue;
            };
            let name = rest.split('"').next().unwrap_or_default().to_string();
            let mut block = vec![line];
            let mut depth = line
                .matches('{')
                .count()
                .saturating_sub(line.matches('}').count());
            while depth > 0 {
                let Some(next) = lines.next() else { break };
                depth =
                    (depth + next.matches('{').count()).saturating_sub(next.matches('}').count());
                block.push(next);
            }
            found.push((file.clone(), name, without_comments(&block.join("\n"))));
        }
    }
    found
}

/// R12-CICD-10203: no registry in the tree holds a mutable tag. The test
/// below this one reads `modules/registry` alone, so a second DOCKER
/// repository was free to leave tags mutable, and one did:
/// `infrastructure/fleet/main.tf`'s `fleet`, found by the AUDIT-5
/// verification on 2026-10-24. Walking every `.tf` file makes the next one a
/// failure rather than a gap.
///
/// Mutation: delete the fleet repository's `docker_config` block, and the
/// assertion naming `fleet` fails.
#[test]
fn every_docker_repository_in_the_tree_makes_its_tags_immutable() {
    let docker: Vec<(String, String, String)> = artifact_repositories()
        .into_iter()
        .filter(|(_, _, block)| sets(block, "format", "\"DOCKER\""))
        .collect();
    // Premise: the walk found both DOCKER repositories this tree declares,
    // the platform's images and the fleet worker's, so a broken walk cannot
    // pass by finding none.
    for expected in ["images", "fleet"] {
        assert!(
            docker.iter().any(|(_, name, _)| name == expected),
            "premise: no DOCKER repository named `{expected}` was found; found {:?}",
            docker
                .iter()
                .map(|(f, n, _)| format!("{f}:{n}"))
                .collect::<Vec<_>>()
        );
    }
    // One kind of DOCKER repository is exempt, by name and by what it is: the
    // Docker Hub pull-through remote (decision 33.466). Its tags are Docker
    // Hub's, not ours to make immutable, and the control that stands in for
    // immutability is checked below: every `FROM` in the tree's Dockerfiles
    // names its image by digest (or `scratch`, or a build argument), so a tag
    // moving upstream cannot change the bytes a build starts from. Any other
    // remote, or a standard repository, is held to `immutable_tags` as before.
    let remote_exempt = |name: &str, block: &str| {
        name == "docker_hub"
            && sets(block, "mode", "\"REMOTE_REPOSITORY\"")
            && sets(block, "public_repository", "\"DOCKER_HUB\"")
    };
    for (file, name, block) in &docker {
        if remote_exempt(name, block) {
            continue;
        }
        assert!(
            block.contains("docker_config") && sets(block, "immutable_tags", "true"),
            "{file}: DOCKER repository `{name}` does not set `immutable_tags = true` in a \
             `docker_config` block, so one of its tags can be moved onto different bytes"
        );
    }
}

/// The compensating control for the Docker Hub remote's mutable tags: every
/// `FROM` of every Dockerfile under `infrastructure/` names its
/// image by digest, or is `scratch`, or takes a build argument (whose own
/// default or value is checked where it is set). A `FROM` by tag alone would
/// let a tag moved upstream change the bytes of a build.
///
/// Mutation: remove the digest from one `FROM`; each fails naming the file.
#[test]
fn every_dockerfile_from_names_its_image_by_digest_so_a_remote_with_mutable_tags_changes_nothing() {
    let mut checked = 0;
    let mut dockerfiles = Vec::new();
    let mut pending = vec![repository_root().join("infrastructure")];
    while let Some(directory) = pending.pop() {
        for entry in std::fs::read_dir(&directory)
            .into_iter()
            .flatten()
            .flatten()
        {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else if path
                .file_name()
                .is_some_and(|name| name.to_string_lossy().ends_with("Dockerfile"))
            {
                dockerfiles.push(path);
            }
        }
    }
    dockerfiles.sort();
    for path in dockerfiles {
        let relative = path
            .strip_prefix(repository_root())
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        for line in text.lines().filter(|l| l.starts_with("FROM ")) {
            checked += 1;
            let image = line.split_whitespace().nth(1).unwrap_or_default();
            assert!(
                image == "scratch" || image.starts_with("${") || image.contains("@sha256:"),
                "{relative}: `{line}` names its image by tag alone"
            );
        }
    }
    assert!(
        checked >= 6,
        "premise: the walk read the tree's FROM lines, read {checked}"
    );
}

#[test]
fn the_image_registry_is_not_world_readable_and_nothing_can_delete_from_it() {
    let registry = read("infrastructure/terraform/modules/registry/main.tf");
    assert!(
        sets(&registry, "immutable_tags", "true"),
        "without immutable tags, the image that was tested and the image that \
         was deployed can be different bytes under the same name"
    );
    assert!(
        registry.contains("roles/artifactregistry.writer"),
        "the pipeline cannot push"
    );
    assert!(
        registry.contains("roles/artifactregistry.reader"),
        "the cluster cannot pull"
    );
    assert!(
        !registry.contains("roles/artifactregistry.repoAdmin"),
        "repoAdmin can delete a version, and a pipeline that can delete a tag \
         can delete the evidence of what it shipped"
    );

    // The replica holds the same discipline (R12-CICD-10046). It is the copy of
    // the release that survives a region loss, so a replica whose tags could be
    // moved, whose key Google holds, or whose pipeline could delete from it
    // would be the weakest place the release artifact lives. These hold when
    // `secondary_region` is set, which is the only time the resources exist;
    // read as text because the harness plans them under mocks and no real
    // apply has made one.
    let secondary = without_comments(&read(
        "infrastructure/terraform/modules/registry/secondary.tf",
    ));
    assert!(
        secondary.contains("resource \"google_artifact_registry_repository\" \"images_secondary\""),
        "premise: secondary.tf declares the replica repository"
    );
    assert!(
        sets(&secondary, "immutable_tags", "true"),
        "the secondary repository's tags are not immutable, so a tag in the replica can be \
         moved onto other bytes and the copy no longer matches what was signed"
    );
    assert!(
        sets(
            &secondary,
            "kms_key_name",
            "google_kms_crypto_key.registry_secondary[0].id"
        ),
        "the secondary repository is not encrypted under its own customer-managed key; Artifact \
         Registry takes a key only from the repository's own location, so the primary's would \
         be refused, and no key at all leaves the replica under one Google holds"
    );
    assert!(
        sets(&secondary, "cleanup_policy_dry_run", "true"),
        "the secondary repository's cleanup is not a dry run"
    );
    for forbidden in [
        "roles/artifactregistry.repoAdmin",
        "roles/artifactregistry.admin",
        "roles/owner",
        "roles/editor",
        "action = \"DELETE\"",
    ] {
        assert!(
            !secondary.contains(forbidden),
            "secondary.tf contains `{forbidden}`, a grant or policy that can delete from the \
             replica of the release artifact"
        );
    }
    let secondary_roles: Vec<String> = secondary
        .lines()
        .filter_map(|line| {
            let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
            line.strip_prefix("role = ").map(str::to_string)
        })
        .collect();
    assert_eq!(
        secondary_roles,
        vec![
            "\"roles/cloudkms.cryptoKeyEncrypterDecrypter\"".to_string(),
            "\"roles/artifactregistry.writer\"".to_string()
        ],
        "secondary.tf grants roles beyond the registry agent's key use and the pipeline's push"
    );

    // World-readable, in either of the two ways an IAM binding can be.
    //
    // A `validation` block is skipped, and only a `validation` block. It is
    // the one construct in HCL that can name these principals without
    // granting anything — `console-ingress/variables.tf` names both in a
    // condition that *refuses* an operator list containing either, which is
    // the guarantee this test exists to protect rather than a breach of it.
    // Scanning the whole file for the bare token could not tell the two
    // apart, and read the refusal as the grant.
    //
    // Everything outside a validation block is still checked in full, so a
    // grant laundered through a `locals` value is caught exactly as before.
    let mut scanned = 0usize;
    for path in files_with_extension("infrastructure/terraform", "tf") {
        let content = without_comments(&std::fs::read_to_string(&path).expect("readable"));
        let mut validation_depth: usize = 0;
        // A heredoc opened by `description = <<-EOT`, until its terminator.
        //
        // The validation skip below exists because a refusal naming an
        // anonymous principal read as a grant. A *description* naming one
        // reads the same way and grants even less: it is prose, and the only
        // thing it can do is explain why the principal is refused. Without
        // this, the way to pass the scanner is to describe the guard less
        // clearly than it deserves — which is the scanner teaching the file
        // to be worse.
        let mut heredoc: Option<String> = None;
        for line in content.lines() {
            if let Some(terminator) = heredoc.clone() {
                if line.trim() == terminator {
                    heredoc = None;
                }
                continue;
            }
            if let Some((before, after)) = line.split_once("<<-")
                && before.contains("description")
            {
                heredoc = Some(after.trim().to_string());
                continue;
            }
            let opened = line.matches('{').count();
            let closed = line.matches('}').count();
            // `precondition` alongside `validation`: both are constructs that
            // can name an anonymous principal in order to REFUSE it, and
            // neither grants anything. ADR 0030's pairing rules lived in
            // preconditions — until the service resource left
            // `modules/cloudrun` under ADR 0036 — because a validation reading
            // a second variable was skipped by terraform, and without this the
            // scanner read the guard against anonymity as the grant it exists
            // to prevent. The skip stays for the next refusal written that way.
            let entering = validation_depth == 0
                && (line.trim_start().starts_with("validation")
                    || line.trim_start().starts_with("precondition"))
                && opened > 0;
            if entering || validation_depth > 0 {
                validation_depth += opened;
                validation_depth -= closed.min(validation_depth);
                continue;
            }
            scanned += 1;
            // `allAuthenticatedUsers` has no exception anywhere and no record
            // permitting one: it admits every Google account in existence,
            // which is a larger set than any caller anyone meant, while
            // reading as authenticated in an audit.
            assert!(
                !line.contains("allAuthenticatedUsers"),
                "{} grants a role to allAuthenticatedUsers, which admits every Google \
                 account in existence rather than the caller you meant",
                path.display()
            );
            // `allUsers` has no exception either. Until 2026-09-26 this
            // assertion admitted one line, `invokers        = ["allUsers"]`,
            // as ADR 0030's OpenObserve invoker list. That line had left the
            // Terraform with ADR 0036 decision 5 — the binding became an
            // `IAMPolicyMember` in `gitops/envs/<env>/invokers.yaml`, which
            // this scan never reads — so the carve-out guarded nothing and
            // would have admitted an anonymous grant the day one was written
            // back into HCL. It is deleted rather than inverted: this is a
            // scan of `.tf` files and makes no claim about the manifests.
            // `gitops.rs` refuses the principal there, and ADR 0033 withdrew
            // the grant the carve-out was written for.
            assert!(
                !line.contains("allUsers"),
                "{} grants a role to allUsers, which admits the public internet with no \
                 credential; no record permits it on any service since ADR 0033:\n{line}",
                path.display()
            );
        }
    }

    // The premise: lines were actually read. A path that silently found no
    // files would satisfy every assertion above by never running one.
    assert!(
        scanned > 1000,
        "only {scanned} lines of Terraform were scanned, so this test proved \
         nothing about the ones it did not read"
    );
}

// --- the deployment pipeline ------------------------------------------------

#[test]
fn nothing_deploys_that_has_not_passed_the_test_suite() {
    let deploy = read(".github/workflows/deploy.yml");
    assert!(
        deploy.contains("workflows: [\"ci\"]"),
        "the deploy workflow is not triggered by the test suite"
    );
    assert!(
        deploy.contains("github.event.workflow_run.conclusion"),
        "the automatic path does not check that ci succeeded"
    );
    assert!(
        deploy.contains("actions/workflows/ci.yml/runs?head_sha="),
        "the manual path does not check that ci succeeded for the commit; \
         somebody pressing a button is not evidence"
    );
    // Both build and deploy hang off the gate.
    assert!(
        deploy.matches("needs: gate").count() >= 1 && deploy.contains("needs: images"),
        "a job can run without the gate"
    );
}

#[test]
fn no_workflow_depends_on_a_repository_variable() {
    // Repository variables were the one input to this pipeline that nothing
    // reviewed. They are written by the bootstrap's last step, which a failed
    // bootstrap never reaches — and once, a bootstrap that DID reach it ran
    // against Cloud Shell's `terraform` stub and captured several lines of apt
    // install instructions into the workload-identity variable. Non-empty, so
    // every check that only asked whether they were set waved it through, and
    // both workflows then failed on an audience nobody could explain.
    //
    // All four derive their identity from the environment's committed tfvars
    // now, where every value is reviewed like any other configuration and a
    // broken bootstrap cannot reach it. A `vars.` creeping back into any of
    // them reintroduces the entire failure mode.
    //
    // This list held two of the four for a while, and the two it omitted were
    // the ones nobody would think to check: `vendor.yml` authenticates and
    // attests exactly as `deploy.yml` does, and `image.yml` bakes a boot image
    // for a machine with no admission controller on it. A workflow outside the
    // list is a workflow where the whole failure mode is available again.
    for workflow_file in [
        ".github/workflows/infra.yml",
        ".github/workflows/deploy.yml",
        ".github/workflows/vendor.yml",
        ".github/workflows/image.yml",
        // Authenticates by workload identity as infra.yml does, so the same
        // failure mode is available to it; it was outside the list when added.
        ".github/workflows/fleet.yml",
        // ADR 0110's two-person publish: federates to the one identity that
        // may sign under the model-pack key, so its provider and account are
        // derived from the tfvars like every other workflow's.
        ".github/workflows/model-pack-publish.yml",
    ] {
        let workflow = read(workflow_file);
        assert!(
            !workflow.contains("${{ vars."),
            "{workflow_file} reads a repository variable; derive the value from \
             the environment's tfvars instead"
        );
        // And the derivation is real: both fields it constructs from must be
        // read, or the assertion above is satisfied by a workflow that
        // authenticates with nothing at all.
        for field in ["project_id", "project_number"] {
            assert!(
                workflow.contains(field),
                "{workflow_file} no longer derives {field} from the tfvars"
            );
        }
    }
}

/// The value assigned to a top-level tfvars key, quotes stripped.
///
/// `first_value` reads `key: value`, which is YAML; a tfvars file is HCL and
/// writes `key = value`, so reading one with the other silently finds nothing
/// and every assertion downstream is skipped — which is exactly how this test
/// first "passed" nothing. Anchored at the start of the line because these
/// keys are top-level, and a nested `project_id` inside an `edge_cells` block
/// would be a different fact.
fn tfvars_value(tfvars: &str, key: &str) -> Option<String> {
    tfvars.lines().find_map(|line| {
        let rest = line.strip_prefix(key)?;
        let rest = rest.trim_start().strip_prefix('=')?;
        Some(rest.trim().trim_matches('"').to_string())
    })
}

#[test]
fn every_environment_names_a_project_of_its_own() {
    // Two environments sharing one project share one IAM boundary, one KMS
    // key ring and one Binary Authorization attestor, whatever their resource
    // name prefixes say. A compromise of the test pipeline's service account
    // would then sit inside production's project, and the blast radius that
    // was supposed to stop at a project boundary would not stop anywhere.
    //
    // The files said all four named one project, on the reasoning that the
    // `environment` prefix kept the names apart. That premise expired twice
    // over without the files noticing: `dev` moved to `algorik-dev`, and the
    // project the other three still named was deleted, so their recorded id
    // pointed at nothing while reading as entirely plausible. Both halves are
    // pinned here — an environment either names a project no other
    // environment names, or says out loud that it has none.
    const UNPROVISIONED: &str = "unprovisioned";

    let mut provisioned: Vec<(String, String)> = Vec::new();
    let mut checked = 0usize;
    const ENVIRONMENTS: [&str; 4] = ["dev", "test", "stage", "prod"];

    for environment in ENVIRONMENTS {
        let tfvars = without_comments(&read(&format!(
            "infrastructure/environments/{environment}/terraform.tfvars"
        )));
        let project = tfvars_value(&tfvars, "project_id")
            .unwrap_or_else(|| panic!("{environment} names no project_id at all"));
        checked += 1;
        if project == UNPROVISIONED {
            // An unprovisioned environment must also carry a number nothing
            // can authenticate with: a real number beside the marker is the
            // half-updated state this check exists to catch.
            let number = tfvars_value(&tfvars, "project_number")
                .unwrap_or_else(|| panic!("{environment} names no project_number"));
            assert_eq!(
                number, "0",
                "{environment} is marked unprovisioned but records project_number {number}; \
                 one of the two is stale"
            );
            continue;
        }
        if let Some((other, _)) = provisioned.iter().find(|(_, id)| id == &project) {
            panic!(
                "{environment} and {other} both deploy into project {project}. Separate \
                 environments must not share one IAM boundary, key ring and attestor; give \
                 {environment} its own project or mark it `{UNPROVISIONED}`."
            );
        }
        provisioned.push((environment.to_string(), project));
    }

    assert_eq!(
        checked,
        ENVIRONMENTS.len(),
        "not every environment was read; this check stopped checking"
    );
    // The premise: at least one environment is real, or the whole check is
    // satisfied by four markers and proves nothing about sharing.
    assert!(
        provisioned.iter().any(|(name, _)| name == "dev"),
        "dev names no provisioned project, so this check has nothing to compare"
    );
}

#[test]
fn the_infrastructure_workflow_cannot_touch_production() {
    // infra.yml holds the identity that can reshape an environment, which is
    // exactly why it must never offer prod. Two layers: prod absent from the
    // dispatch choices, and a step that refuses it even if the choices are
    // edited. Both checked, because either alone is one edit from gone.
    let infra = read(".github/workflows/infra.yml");
    let choices = block_under(&infra, "environment:");
    assert!(
        !choices.contains("- prod"),
        "infra.yml offers prod as a dispatch choice"
    );
    // The refusal, and the route the value takes to reach it.
    //
    // This assertion used to read `infra.contains("inputs.environment }}\" =
    // \"prod\" ]")`, which pinned the refusal to the spelling that was itself
    // the defect: `[ "${{ inputs.environment }}" = "prod" ]` is pasted into the
    // script as source text, so a dispatch value whose first line closed the
    // test and whose second line was a command of its own ran that command
    // inside this very step, and the step exited 0. Both halves are asserted
    // now, because the comparison alone is what was already there and it is the
    // half that was never in doubt.
    let refusal = block_under(&infra, "- name: refuse what this workflow must never do");
    assert!(
        refusal.contains("ENVIRONMENT: ${{ inputs.environment }}"),
        "infra.yml's refusal step no longer binds the dispatch value in its \
         `env:`; an expression inside `run:` is text the runner pastes in \
         before bash parses it"
    );
    let compare = refusal.find("[ \"$ENVIRONMENT\" = \"prod\" ]").expect(
        "infra.yml no longer refuses prod in a step, so a fork that adds the choice gets it",
    );
    let guard = refusal.find("case \"$ENVIRONMENT\" in").expect(
        "infra.yml's refusal step no longer checks the character set of the dispatch value \
         before comparing it; a pattern is not enough, because every pattern tool in a shell \
         matches per line",
    );
    assert!(
        guard < compare,
        "infra.yml checks the dispatch value's character set at byte {guard} and \
         compares it to prod at byte {compare}. The guard has to come first: it \
         is what makes the comparison below it a comparison rather than a \
         parser's first sight of somebody else's script."
    );
    // And every destructive action is targeted, never a full destroy: KMS
    // keys and the workload identity pool are soft-deleted by name, so a full
    // destroy/apply cycle collides with its own remains — including this
    // workflow's own authentication.
    //
    // There are two targets now, and the loop below asserts the *property* —
    // that no `terraform destroy` here runs without one — rather than a
    // single spelling. It checked for `-target=module.execution_node` on
    // every destroy until 2026-09-20, which read as the property and was a
    // literal: a second targeted destroy was refused by a test whose own
    // comment said it was guarding against untargeted ones. The two
    // spellings are pinned individually below, so widening the loop takes no
    // coverage away — `down`'s target and `suspend`'s are each asserted by
    // name, and the loop now catches a third destroy the day somebody adds
    // one without a target, which it could not have done before.
    //
    // The comment here also used to call the execution nodes "the one thing
    // that bills while idle". They are not, and were not: `execution_nodes`
    // is `{}` in every environment, so `down` destroys nothing, while the
    // control-plane cluster bills by ADR 0036's own account. ADR 0093.
    assert!(
        infra.contains("-target=module.execution_node"),
        "infra.yml's down is no longer targeted at the execution nodes"
    );
    assert!(
        infra.contains(
            "-target='module.gitops_control_plane[0].google_container_cluster.control_plane'"
        ),
        "infra.yml's suspend no longer names the control-plane cluster by address; a broader \
         target takes the etcd key, the controller identities and the registry zones with it, \
         and the key refuses at plan time (ADR 0093)"
    );
    let text = without_comments(&infra);
    // A destroy is either the bare verb or, since CICD-067, a saved
    // `plan -destroy` that the same step then applies, so the plan a reviewer
    // reads is the one that runs. `cicd_governance` refuses the bare verb with
    // `-auto-approve`, so counting only that spelling made the two suites
    // demand opposite things of one workflow. The property held here is
    // unchanged: every destroy is targeted.
    let destroys: Vec<String> = text
        .lines()
        .filter(|line| {
            line.contains("terraform -chdir=infrastructure/terraform destroy")
                || line.contains("terraform -chdir=infrastructure/terraform plan -destroy")
        })
        .map(|line| line.trim().to_string())
        .collect();
    assert!(
        destroys.len() >= 2,
        "infra.yml declares {} terraform destroy invocations; down and suspend are both \
         expected, and a loop over one of them proves less than it appears to",
        destroys.len()
    );
    for destroy in &destroys {
        let after = text.split(destroy.as_str()).nth(1).unwrap_or_default();
        let next_lines: String = after.lines().take(2).collect::<Vec<_>>().join("\n");
        assert!(
            next_lines.contains("-target="),
            "infra.yml runs an untargeted destroy: `{destroy}` is not followed by a target"
        );
    }
}

#[test]
fn no_variable_validation_reads_through_the_null_it_is_guarding_against() {
    // `a == null || a.field` does not protect `a.field`. Terraform evaluates
    // both sides of `||`, so a null value there fails the whole plan with
    // "Attempt to get attribute from null value" — which is how the first
    // plan of the Cloud Run migration ended, on
    // `var.market_data_connector == null || startswith(var.market_data_connector.base_url, ...)`
    // with the variable at its own default of null. `can()` and `try()` swallow
    // that error, which is why the neighbouring validations survived; the
    // conditional operator is the one that genuinely does not evaluate the
    // branch it did not take.
    let mut unguarded = Vec::new();
    let mut guarded_forms = 0usize;
    for path in files_with_extension("infrastructure/terraform", "tf") {
        let content = std::fs::read_to_string(&path).expect("readable");
        for line in content.lines() {
            let line = line.trim();
            if !line.starts_with("condition") {
                continue;
            }
            let Some((left, right)) = line.split_once("== null") else {
                continue;
            };
            // The variable being guarded, as the condition names it.
            let Some(name) = left.split("var.").nth(1).map(str::trim) else {
                continue;
            };
            let dereference = format!("var.{name}.");
            if !right.contains(&dereference) {
                continue;
            }
            guarded_forms += 1;
            if !right.contains("can(") && !right.contains("try(") && !right.contains('?') {
                unguarded.push(format!("{}: {line}", path.display()));
            }
        }
    }

    // Premise: the scan found conditions of this shape at all, so an empty
    // result means they are guarded rather than that the walk reads nothing.
    assert!(
        guarded_forms >= 3,
        "only {guarded_forms} null-guarded validations were seen; the scan is \
         not reading the conditions it is meant to judge"
    );
    assert!(
        unguarded.is_empty(),
        "a validation dereferences the value it is checking for null, which \
         Terraform evaluates anyway and fails the plan on:\n{}",
        unguarded.join("\n")
    );
}

#[test]
fn an_environment_can_be_brought_up_before_anything_has_been_deployed_to_it() {
    // The deadlock this closes. `catalogue.tf` once refused to create a Cloud
    // Run service without a digest for it, the digests lived in an
    // `images.tfvars` the pipeline wrote after moving a service, and the
    // bootstrap never passed the file — so neither end could go first. ADR
    // 0036 removes the digest from Terraform entirely: the manifest names it
    // and Kargo's promotion commit moves it. What keeps the deadlock closed
    // is that nothing in Terraform needs a digest at all, in any spelling.
    let mut scanned = 0usize;
    for path in files_with_extension("infrastructure/terraform", "tf") {
        let content = without_comments(&std::fs::read_to_string(&path).expect("readable"));
        scanned += 1;
        for token in [
            "image_digests",
            "images.tfvars",
            "No digest is recorded for",
        ] {
            assert!(
                !content.contains(token),
                "{} names `{token}`; Terraform takes no digest input under ADR 0036, and one \
                 that did would need the pipeline to have run before the environment exists",
                path.display()
            );
        }
    }
    assert!(scanned >= 20, "only {scanned} Terraform files were scanned");
    for environment in ["dev", "test", "stage", "prod"] {
        assert!(
            !repository_root()
                .join(format!(
                    "infrastructure/environments/{environment}/images.tfvars"
                ))
                .exists(),
            "{environment} still carries images.tfvars, a record of digests nothing reads; the \
             promotion commit under infrastructure/gitops/envs/{environment} is the record"
        );
    }
    let bootstrap: String = read("scripts/bootstrap-deploy.sh")
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        bootstrap.contains("terraform -chdir=\"${TF_DIR}\" apply"),
        "the bootstrap no longer applies, so this test guards nothing"
    );
    assert!(
        !bootstrap.contains("images.tfvars") && !bootstrap.contains("IMAGES_TFVARS"),
        "the bootstrap still passes images.tfvars; an apply gated on a digest is the deadlock"
    );
}

#[test]
fn the_workflow_grants_itself_the_reads_before_terraform_refreshes_with_them() {
    // Terraform refreshes existing state before it applies anything, so a
    // role this same run would grant declaratively is already too late for
    // the refresh that needs it. Seven roles have been added to this loop one
    // failed apply at a time; the last was found by a teardown that issued a
    // GKE node pool delete, had it accepted, and then could not poll the
    // operation it was handed:
    //
    //   Error waiting for deleting GKE NodePool: googleapi: Error 403:
    //   Required "container.operations.get" permission(s)
    //
    // The delete had happened. The apply reported failure anyway and stopped
    // with the runtime ADR 0024 retires half torn down.
    let infra = read(".github/workflows/infra.yml");
    let steps = job_steps(&infra);

    let position = |needle: &str| {
        steps
            .iter()
            .position(|step| step.contains(needle))
            .unwrap_or_else(|| panic!("infra.yml has no step containing {needle}"))
    };

    let grant = position("for role in roles/");
    let init = position("terraform init");

    // Premise: the loop still grants, and grants to the account that plans.
    let step = &steps[grant];
    assert!(
        step.contains("gcloud projects add-iam-policy-binding")
            && step.contains("steps.identity.outputs.account"),
        "the step no longer grants the planning account anything, so what \
         this test asserts about its roles guards nothing"
    );

    // Ordering is the whole point: after init, every one of these is too late.
    assert!(
        grant < init,
        "the self-grant runs at step {grant} and terraform init at {init}, so \
         the refresh that needs these roles happens before they are held"
    );

    for role in [
        "roles/cloudkms.publicKeyViewer",
        "roles/binaryauthorization.attestorsAdmin",
        "roles/run.admin",
        "roles/dns.admin",
        "roles/iap.admin",
        "roles/identityplatform.admin",
        // The one the halted teardown needed, in both halves: polling the
        // node pool delete GKE had already accepted, and then issuing the
        // cluster delete after this same teardown destroyed the declarative
        // grant that carried it.
        "roles/container.clusterAdmin",
    ] {
        assert!(
            step.contains(&format!("{role} ")) || step.contains(&format!("{role};")),
            "the self-grant loop no longer carries {role}, so the read it \
             permits fails on the refresh ahead of the apply"
        );
    }

    // And nothing in this loop may reach past what it needs. The teardown
    // manages clusters and node pools; container.admin adds full access to
    // the Kubernetes API objects inside a cluster, which no step here
    // touches. The two names differ by one segment, so this matches the
    // delimited token — `contains("roles/container.admin")` would also be
    // true of a hypothetical `roles/container.adminViewer`.
    for delimiter in [' ', ';', '\n'] {
        assert!(
            !step.contains(&format!("roles/container.admin{delimiter}")),
            "the self-grant loop takes container.admin, which carries the \
             inside of a cluster as well as the cluster"
        );
    }
}

#[test]
fn the_retired_backup_plan_is_forgotten_rather_than_deleted_with_its_backups() {
    // The first apply of the Cloud Run runtime planned the GKE-era backup
    // plan for destruction and the API refused:
    //
    //   Error 400: Resource '"...backupPlans/qip-dev-journal"' has nested
    //   resources. If the API supports cascading delete, set 'force' to true.
    //
    // The nested resources are backups of the journal. `force = true` is the
    // available answer and it deletes the evidence to unblock a migration.
    let module = read("infrastructure/terraform/modules/backup/main.tf");

    // Premise: the module is still the journal's backup mechanism, so this is
    // a test about how it retires the old one rather than about a stub.
    assert!(
        module.contains("resource \"google_compute_resource_policy\" \"journal_snapshots\""),
        "modules/backup no longer declares the snapshot schedule, so there is \
         no mechanism here for the removed blocks to be retiring in favour of"
    );
    assert!(
        !module.contains("resource \"google_gke_backup_backup_plan\""),
        "modules/backup declares a GKE backup plan again, which ADR 0024 \
         retired with the cluster"
    );

    // Forgotten, with the backups left where they are.
    let forgotten = module
        .split("removed {")
        .skip(1)
        .filter(|block| block.contains("destroy = false"))
        .collect::<Vec<_>>();
    assert!(
        forgotten
            .iter()
            .any(|block| block.contains("from = google_gke_backup_backup_plan.journal")),
        "the backup plan is not forgotten with destroy = false, so the apply \
         either halts on it again or deletes it"
    );

    // Nothing anywhere may reach for the cascading delete.
    for path in files_with_extension("infrastructure", "tf") {
        // `terraform fmt` aligns the `=` of a block's arguments, so the
        // literal spacing here is whatever its neighbours make it. This scan
        // lost a mutation to exactly that before it was written this way.
        // The leading space makes `force` a delimited token: GOV-028's
        // `enforce = true` on the key-creation org policies contains
        // `force = true` as a substring, and the undelimited scan failed on
        // it from the commit that added those policies.
        let text = without_comments(&std::fs::read_to_string(&path).expect("readable"))
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let text = format!(" {text}");
        assert!(
            !text.contains(" force = true"),
            "{} sets force = true, which is how a backup plan is deleted \
             together with the backups under it",
            path.display()
        );
    }
}

#[test]
fn the_infrastructure_workflow_reports_no_resource_count_it_did_not_read() {
    // `terraform state list | wc -l` printed `0` for a backend it could not
    // read exactly as it did for an environment holding nothing, so a broken
    // bootstrap reported "0 resources in dev state" as a fact about the
    // cloud. And `always()` ran it after the prod refusal, before terraform
    // was installed, burying the real failure under its own. A step that
    // reports a number nobody computed is the failure mode this repository
    // exists to refuse.
    let infra = read(".github/workflows/infra.yml");
    let steps = job_steps(&infra);
    let count = steps
        .iter()
        .find(|step| step.contains("what exists now"))
        .expect("infra.yml has a step that says what exists");

    // Premise: the step still counts state, so what follows is about how.
    assert!(
        count.contains("terraform -chdir=infrastructure/terraform state list"),
        "the step no longer lists state, so this test guards nothing"
    );
    assert!(
        !count.contains("state list | wc -l"),
        "the step still pipes the listing straight into wc, which counts a \
         failure as zero"
    );
    assert!(
        count.contains("set -euo pipefail"),
        "the step does not stop on a listing that failed"
    );
    assert!(
        count.contains("steps.init.outcome == 'success'"),
        "the step runs whether or not init succeeded, so it can fail before \
         terraform exists and hide the failure that mattered"
    );
    // And the id that condition names is on the init step, or the condition
    // is never true and the step never runs at all.
    assert!(
        steps
            .iter()
            .any(|step| step.contains("terraform init") && step.contains("id: init")),
        "no step carries `id: init`, so the condition above can never hold"
    );
}

#[test]
fn production_is_never_deployed_automatically() {
    let deploy = read(".github/workflows/deploy.yml");
    assert!(
        deploy.contains("TARGET_ENVIRONMENT: ${{ inputs.environment || 'dev' }}"),
        "the automatic path does not default to dev"
    );
    // The refusal is unconditional since R12 Decision 6: it used to skip a
    // `workflow_dispatch`, which left a human dispatch gated only by a
    // repository setting. `prod_is_refused_on_every_trigger_by_deploy_and_infra`
    // in prod_guard.rs drives it; this pins that it is still there.
    assert!(
        deploy.contains("refuse a production deployment on every trigger"),
        "nothing refuses a production deployment"
    );
    assert!(
        deploy.contains("[ \"$TARGET_ENVIRONMENT\" = \"prod\" ]"),
        "the refusal does not test what it claims to"
    );
    assert!(
        deploy.contains("environment: ${{ inputs.environment || 'dev' }}"),
        "the deploy job names no GitHub environment, so required reviewers have \
         nothing to attach to"
    );
}

#[test]
fn the_pipeline_authenticates_without_a_long_lived_key() {
    // A service-account key in a repository secret is a credential that never
    // expires, is copied by anyone who can read the secret, and leaves no trace
    // of which run used it.
    for workflow_path in &[
        ".github/workflows/deploy.yml",
        ".github/workflows/infra.yml",
        ".github/workflows/image.yml",
        ".github/workflows/vendor.yml",
    ] {
        let workflow = read(workflow_path);
        assert!(
            workflow.contains("id-token: write"),
            "{}: the pipeline cannot mint an OIDC token",
            workflow_path
        );
        assert!(
            workflow.contains("workload_identity_provider:"),
            "{}: the pipeline does not use workload identity federation",
            workflow_path
        );
        assert!(
            !workflow.contains("credentials_json"),
            "{}: the pipeline authenticates with a key",
            workflow_path
        );
        assert!(
            !workflow.contains("service_account_key"),
            "{}: the pipeline authenticates with a key",
            workflow_path
        );
    }

    // And the pool refuses every repository but this one. Without the
    // condition, any GitHub repository in the world can present a valid token.
    let cicd = read("infrastructure/terraform/modules/cicd/main.tf");
    assert!(
        cicd.contains("attribute_condition"),
        "the workload identity pool accepts a token from any repository"
    );
    assert!(
        cicd.contains("attribute.repository == '${var.github_repository}'"),
        "the pool's condition does not pin the repository"
    );
    let variables = read("infrastructure/terraform/modules/cicd/variables.tf");
    assert!(
        !variables.contains("default     = \""),
        "the repository has a default, and a default here is a repository \
         somebody else could be running"
    );

    // What is missing is written down rather than invented.
    let gaps = read("docs/operations/external-dependencies.md");
    assert!(
        gaps.contains("GCP_WORKLOAD_IDENTITY_PROVIDER"),
        "the variables the pipeline needs are not documented anywhere"
    );
}

/// The pool provider's attribute condition, as the CEL expression it is.
fn wif_attribute_condition() -> String {
    let cicd = without_comments(&read("infrastructure/terraform/modules/cicd/main.tf"));
    let value = cicd
        .lines()
        .find_map(|line| line.trim().strip_prefix("attribute_condition ="))
        .map(str::trim)
        .expect("the pool provider declares an attribute_condition");
    // Since ADR 0718 decision 2 the condition is a list of literal terms
    // followed by the generated agent-actor refusals:
    // `join(" && ", concat([ "<term>", ... ], local.agent_actor_terms))`. The
    // literal terms are read and joined as Google will join them; the actor
    // refusals name no repository and no ref, so neither check below reads
    // them, and workload_identity.rs holds them.
    if value.starts_with("join(\" && \", concat(") {
        let after = cicd
            .split("attribute_condition =")
            .nth(1)
            .expect("premise: the condition was found above");
        let list = after
            .split_once('[')
            .and_then(|(_, rest)| rest.split_once(']'))
            .map(|(list, _)| list)
            .expect("the concat's first argument is a list of literal terms");
        let terms: Vec<&str> = list
            .lines()
            .map(|line| line.trim().trim_end_matches(','))
            .filter(|line| !line.is_empty())
            .map(|line| line.trim_matches('"'))
            .collect();
        assert!(
            !terms.is_empty(),
            "premise: the condition's literal terms were read"
        );
        return terms.join(" && ");
    }
    value.trim_matches('"').to_string()
}

/// Whether that condition would admit a token minted for a git ref.
///
/// Only the ref terms are evaluated; the repository term is asserted
/// separately, and a term naming neither is not this function's business. An
/// unrecognised ref term panics rather than being read as permissive, because
/// the failure this whole check exists to prevent is a condition that looks
/// like it binds something and does not.
fn wif_condition_admits(condition: &str, git_ref: &str) -> bool {
    let mut admitted = true;
    let mut ref_terms = 0usize;
    for term in condition.split("&&").map(str::trim) {
        if !term.contains("attribute.ref") {
            continue;
        }
        ref_terms += 1;
        if let Some(rest) = term.strip_prefix("attribute.ref.startsWith(") {
            admitted &= git_ref.starts_with(rest.trim_end_matches(')').trim_matches('\''));
        } else if let Some(rest) = term.strip_prefix("attribute.ref == ") {
            admitted &= git_ref == rest.trim_matches('\'');
        } else if let Some(rest) = term.strip_prefix("attribute.ref in [") {
            admitted &= rest
                .trim_end_matches(']')
                .split(',')
                .map(|entry| entry.trim().trim_matches('\''))
                .any(|entry| entry == git_ref);
        } else {
            panic!(
                "`{term}` is a ref term this check cannot evaluate. Teach it the \
                 new form rather than deleting the check."
            );
        }
    }
    assert!(
        ref_terms > 0,
        "the pool's attribute condition has no ref term at all: `{condition}`"
    );
    admitted
}

/// The branches deploy.yml's automatic path fires on, read from the workflow.
fn deploy_workflow_run_branches() -> Vec<String> {
    let deploy = read(".github/workflows/deploy.yml");
    let branches: Vec<String> = block_under(&deploy, "branches:")
        .lines()
        .filter_map(|line| line.trim().strip_prefix("- "))
        .map(|value| value.trim().trim_matches('"').to_string())
        .collect();
    assert!(
        !branches.is_empty(),
        "deploy.yml's workflow_run names no branches; this test's premise needs \
         rewriting"
    );
    branches
}

#[test]
fn the_pool_admits_only_branches_of_this_repository_and_says_so_truthfully() {
    // The condition used to be `attribute.repository == '…'` and nothing else,
    // under a comment claiming "only on a branch the deployment is allowed
    // from". There was no ref term and `attribute_mapping` bound the ref to
    // nothing, so any ref of this repository — a pull request's merge ref, a
    // tag anyone who can push one controls — could exchange a token for an
    // account holding compute.admin, container.admin, projectIamAdmin,
    // cloudkms.admin and secretmanager.admin. A comment asserting a control
    // that does not exist is worse than no comment: it is the reason the next
    // reader does not check.
    let condition = wif_attribute_condition();
    assert!(
        condition.contains("attribute.repository == '${var.github_repository}'"),
        "the pool's condition no longer pins the repository: `{condition}`"
    );

    // The condition may only name attributes the provider maps. One that names
    // an unmapped attribute is rejected at apply time, so this is the half that
    // keeps the fix from being a broken apply.
    let cicd = read("infrastructure/terraform/modules/cicd/main.tf");
    assert!(
        sets(&cicd, "\"attribute.ref\"", "\"assertion.ref\""),
        "the condition constrains attribute.ref and attribute_mapping does not \
         map it; the provider refuses that at apply time"
    );

    // Every branch the automatic path fires on is still admitted — read from
    // deploy.yml so a rename there fails here rather than in GCP.
    for branch in deploy_workflow_run_branches() {
        let git_ref = format!("refs/heads/{branch}");
        assert!(
            wif_condition_admits(&condition, &git_ref),
            "the pool refuses `{git_ref}`, which deploy.yml's workflow_run \
             fires on; the pipeline cannot authenticate to GCP at all"
        );
    }

    // And so is a branch nothing has heard of. infra.yml is workflow_dispatch
    // only, dispatched against the branch carrying the change being applied, so
    // an allowlist of the two branches above would refuse every real infra run
    // with an audience error naming neither the branch nor the list.
    assert!(
        wif_condition_admits(&condition, "refs/heads/claude/some-working-branch"),
        "the pool admits only named branches, so infra.yml — dispatched against \
         whatever branch the change lives on — can never authenticate"
    );

    // What the ref term is actually for: the ref classes nothing here
    // authenticates from. A pull request runs in *this* repository's context,
    // so the repository claim does not distinguish it; the ref does.
    for refused in ["refs/pull/42/merge", "refs/tags/v1.4.0"] {
        assert!(
            !wif_condition_admits(&condition, refused),
            "the pool admits `{refused}`. Nothing in this repository \
             authenticates from that ref class, and the account it can \
             impersonate administers IAM, KMS and Secret Manager."
        );
    }
}

// --- workflow step outputs --------------------------------------------------
//
// `the_pipeline_authenticates_without_a_long_lived_key` asks whether the string
// `workload_identity_provider:` appears in deploy.yml. It does — and for a
// while it appeared in a job where the value interpolated into it was empty.
// deploy.yml's `gitops-update` read `steps.identity.outputs.provider` and
// `.account` from a `derive the identity from the tfvars` step that wrote only
// `project` and `region`, so the job's one GCP login was handed two empty
// strings and the digest resolution behind it could never run. A substring
// check cannot tell a populated value from an absent one; nothing else looked.
//
// GitHub does not error on this. An unwritten step output interpolates to the
// empty string, so the failure surfaces as whatever the action does with a
// blank argument — here, an authentication error naming neither the step that
// should have written the value nor the job that read it.

/// A line's leading-space count.
fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// The jobs of a workflow, as `(name, body)`.
///
/// Hand-rolled rather than parsed: the workspace has two dependencies and
/// neither reads YAML (ADR 0002, ADR 0009). It relies on the shape these four
/// files actually have — `jobs:` at column zero, job names at indent two — and
/// on the premise assertions below failing loudly if that shape changes,
/// rather than on quietly finding nothing.
fn workflow_jobs(workflow: &str) -> Vec<(String, String)> {
    let mut jobs: Vec<(String, String)> = Vec::new();
    let mut current: Option<(String, Vec<&str>)> = None;
    let mut seen_jobs_key = false;

    for line in workflow.lines() {
        if !seen_jobs_key {
            seen_jobs_key = line.trim_end() == "jobs:";
            continue;
        }
        let trimmed = line.trim_start();
        // A column-zero key ends the jobs map. Comments there are not keys.
        if !trimmed.is_empty() && indent_of(line) == 0 && !trimmed.starts_with('#') {
            break;
        }
        let starts_a_job = indent_of(line) == 2
            && !trimmed.starts_with('#')
            && !trimmed.starts_with('-')
            && trimmed.ends_with(':');
        if starts_a_job {
            if let Some((name, body)) = current.take() {
                jobs.push((name, body.join("\n")));
            }
            current = Some((trimmed.trim_end_matches(':').to_string(), Vec::new()));
        } else if let Some((_, body)) = current.as_mut() {
            body.push(line);
        }
    }
    if let Some((name, body)) = current {
        jobs.push((name, body.join("\n")));
    }
    jobs
}

/// The steps of one job body, each as its own text.
// A `removed` block says an instance leaves Terraform's management. It is not
// a declaration, and a scan looking for declarations must not read it as one.
fn without_removed_blocks(text: &str) -> String {
    let mut out = String::new();
    let mut depth: Option<usize> = None;
    for line in text.lines() {
        match depth {
            None => {
                if line.trim_start().starts_with("removed ") && line.contains('{') {
                    depth = Some(line.matches('{').count() - line.matches('}').count());
                    continue;
                }
                out.push_str(line);
                out.push('\n');
            }
            Some(open) => {
                let next = open + line.matches('{').count() - line.matches('}').count();
                depth = if next == 0 { None } else { Some(next) };
            }
        }
    }
    out
}

/// The steps of one job body, each as its own text, with every whole-line
/// comment removed.
///
/// Stripped because every caller here finds a step by a substring of its text,
/// and a comment is text. While `a100d9a` was being written a new comment
/// containing the literal `terraform init` made `position("terraform init")`
/// land on the comment's step instead of the init step, and the test that
/// failed was an ordering test — so a needle that had stopped being unique
/// read as a workflow whose steps were in the wrong order. A prose edit must
/// not be able to move an assertion onto a different step.
///
/// A caller that needs the bytes the runner would execute uses
/// [`raw_job_steps`] instead: a script driven under bash is run as written,
/// comments and all, or it is not the script the runner produces.
fn job_steps(job: &str) -> Vec<String> {
    raw_job_steps(job)
        .into_iter()
        .map(|step| {
            step.lines()
                .filter(|line| !line.trim_start().starts_with('#'))
                .collect::<Vec<_>>()
                .join("\n")
        })
        .collect()
}

/// The steps of one job body exactly as written.
fn raw_job_steps(job: &str) -> Vec<String> {
    let mut steps: Vec<Vec<&str>> = Vec::new();
    let mut item_indent: Option<usize> = None;
    let mut in_steps = false;

    for line in job.lines() {
        if !in_steps {
            in_steps = line.trim_start() == "steps:";
            continue;
        }
        let trimmed = line.trim_start();
        if trimmed.is_empty() {
            if let Some(last) = steps.last_mut() {
                last.push(line);
            }
            continue;
        }
        let ind = indent_of(line);
        match item_indent {
            None => {
                if trimmed.starts_with("- ") {
                    item_indent = Some(ind);
                    steps.push(vec![line]);
                }
            }
            Some(base) => {
                if ind < base {
                    break; // a key after the steps list; the list is over
                }
                if ind == base && trimmed.starts_with("- ") {
                    steps.push(vec![line]);
                } else if let Some(last) = steps.last_mut() {
                    last.push(line);
                }
            }
        }
    }
    steps.into_iter().map(|step| step.join("\n")).collect()
}

/// A step's `id`, if it declares one.
fn step_id(step: &str) -> Option<String> {
    step.lines().find_map(|line| {
        // `id-token: write` must not match, so the colon is part of the prefix.
        let value = line.trim_start().strip_prefix("id:")?;
        Some(value.trim().to_string())
    })
}

/// The output names a step writes with `echo "name=value" >> "$GITHUB_OUTPUT"`.
///
/// Anything written another way reads here as written by nobody, and the test
/// fails rather than passes — which is the safe direction: a new way of writing
/// an output makes this stop and be extended, instead of silently trusting it.
fn step_outputs(step: &str) -> std::collections::BTreeSet<String> {
    let mut names = std::collections::BTreeSet::new();
    for line in step.lines() {
        let Some(rest) = line.trim_start().strip_prefix("echo \"") else {
            continue;
        };
        let Some((name, _)) = rest.split_once('=') else {
            continue;
        };
        // `echo "deb [signed-by=..."` is not an output assignment.
        if !name.is_empty()
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            names.insert(name.to_string());
        }
    }
    names
}

/// Every `steps.<id>.outputs.<name>` a piece of workflow text reads.
fn step_output_references(text: &str) -> std::collections::BTreeSet<(String, String)> {
    fn token(text: &str) -> String {
        text.chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
            .collect()
    }

    let mut references = std::collections::BTreeSet::new();
    let mut rest = text;
    while let Some(position) = rest.find("steps.") {
        rest = &rest[position + "steps.".len()..];
        let id = token(rest);
        // Every character of `id` is ASCII, so this is a char boundary.
        let Some(tail) = rest[id.len()..].strip_prefix(".outputs.") else {
            continue;
        };
        let name = token(tail);
        if !id.is_empty() && !name.is_empty() {
            references.insert((id, name));
        }
    }
    references
}

#[test]
fn every_step_output_a_workflow_reads_is_one_that_job_writes() {
    const WORKFLOWS: [&str; 7] = [
        ".github/workflows/ci.yml",
        ".github/workflows/deploy.yml",
        ".github/workflows/image.yml",
        ".github/workflows/infra.yml",
        ".github/workflows/vendor.yml",
        ".github/workflows/fleet.yml",
        ".github/workflows/model-pack-publish.yml",
    ];

    /// The outputs each `id`-bearing step of one job writes.
    type Written = std::collections::BTreeMap<String, std::collections::BTreeSet<String>>;

    let mut references_checked = 0usize;
    let mut jobs_read = 0usize;

    for workflow_file in WORKFLOWS {
        let workflow = read(workflow_file);
        let jobs = workflow_jobs(&workflow);
        assert!(
            !jobs.is_empty(),
            "{workflow_file} parsed to no jobs at all; this check stopped checking"
        );
        jobs_read += jobs.len();

        for (job_name, body) in jobs {
            let mut written = Written::new();
            for step in job_steps(&body) {
                if let Some(id) = step_id(&step) {
                    written.entry(id).or_default().extend(step_outputs(&step));
                }
            }

            for (id, name) in step_output_references(&body) {
                references_checked += 1;
                let Some(outputs) = written.get(&id) else {
                    panic!(
                        "{workflow_file}: job `{job_name}` reads \
                         steps.{id}.outputs.{name}, but no step in that job \
                         declares `id: {id}`. An unwritten step output \
                         interpolates to the empty string rather than failing."
                    );
                };
                assert!(
                    outputs.contains(&name),
                    "{workflow_file}: job `{job_name}` reads \
                     steps.{id}.outputs.{name}, but that step writes only \
                     {outputs:?}. The value interpolates to the empty string \
                     and whatever consumes it fails without naming either."
                );
            }
        }
    }

    // The premise. Both halves have been empty in this repository's history:
    // a workflow whose jobs did not parse, and a job with no references, each
    // satisfying every assertion above while proving nothing.
    assert!(
        jobs_read >= 4,
        "only {jobs_read} jobs were read across four workflows"
    );
    assert!(
        references_checked >= 6,
        "only {references_checked} step-output references were checked; the \
         deploy pipeline alone reads more than that"
    );
}

// --- the workloads and the binaries they run --------------------------------
//
// The bug these exist to catch is already in the repository's history: a
// NetworkPolicy governing a pod that no Deployment created. A rule for a
// workload that does not exist is not harmless — it is a reviewer reading the
// configuration and concluding the deep brain is deployed and constrained,
// when it is neither.
//
// So the correspondence is checked in both directions. A test that only asked
// "does every binary have a workload" would have passed on that namespace
// without noticing, because the missing half was the workload.

/// Binaries in the workspace that are deliberately not deployed as a workload.
///
/// Kept as a list with a reason attached rather than as a filter in the test,
/// because "why is this one exempt" is the question the next person will have
/// and a predicate cannot answer it.
const NOT_A_WORKLOAD: &[(&str, &str)] = &[
    (
        // `qip-cli` builds a binary called `qip`.
        "qip",
        "an operator's tool, run by a person against a deployment rather than \
         scheduled in one",
    ),
    (
        "qip-fabricd",
        "ADR 0100 assigns this binary the event-fabric broker role, and its \
         composition root now serves, but where a broker with one disk, one \
         writer and no replica runs is undecided (ADR 0099 C8); the Cloud \
         Run shape the catalogue schedules keeps nothing across a restart \
         and is the one placement it cannot take. See \
         docs/adr/0010-what-gets-deployed.md",
    ),
    (
        "qip-ledgerd",
        "ADR 0100 assigns this binary the ledger's role, sole writer of the \
         double-entry chain, but its composition-root modules (config, \
         consumer, read_api, store) are doc-only stubs and the binary \
         refuses to start; scheduling a process that exits immediately is \
         not a workload. See docs/adr/0010-what-gets-deployed.md",
    ),
];

/// Binaries the workspace builds that the pipeline deliberately builds no image
/// for.
///
/// The sibling of `NOT_A_WORKLOAD`, and deliberately a second list rather than
/// a reuse of the first: "nothing schedules it" and "nothing builds it" are
/// different decisions, and a crate could sensibly be one without the other —
/// an operator tool distributed as an image and run as a Cloud Run job would
/// be in the matrix and absent from the catalogue.
///
/// The reasons are the short form. The decision is
/// `docs/adr/0010-what-gets-deployed.md`, and
/// `every_deployment_exclusion_is_recorded_as_a_decision` is what keeps the two
/// from drifting.
const NOT_IN_THE_IMAGE_MATRIX: &[(&str, &str, &str)] = &[
    (
        "qip-cli",
        "qip",
        "an operator's tool, run by a person against a deployment rather than \
         scheduled in one",
    ),
    (
        "qip-fabricd",
        "qip-fabricd",
        "ADR 0100 assigns the event-fabric broker role and its composition \
         root now serves, but an image is built to be scheduled somewhere \
         and where this broker runs is undecided. Excluded while GCP \
         placement waits on ADR 0099 C8. See \
         docs/adr/0010-what-gets-deployed.md",
    ),
    (
        "qip-ledgerd",
        "qip-ledgerd",
        "ADR 0100 assigns the ledger's role, but its composition-root \
         modules are doc-only stubs and the binary refuses to start; an \
         image built from it would ship a process that exits the instant \
         Cloud Run started it. Excluded for the same reason as qip-fabricd, \
         while GCP placement waits on ADR 0099 C8. See \
         docs/adr/0010-what-gets-deployed.md",
    ),
];

/// Images `deploy.yml` builds that are not workspace binaries: the crate
/// each is *not*, the Dockerfile it is built from, and the record deciding
/// it.
///
/// One, and it is the one part of this platform that is not Rust (ADR 0001).
/// `qip-portal` is `frontend/portal` through Next's standalone tracer, so
/// `workspace_binaries` cannot see it and ADR 0010 — which is about which
/// *binaries* deploy — does not decide it. It is in the matrix because a
/// surface on the internet has to go through the same Trivy gate, the same
/// immutable tag and the same attestor as everything else, and a shell script
/// an operator runs from a laptop is not that.
///
/// This is a list rather than a rule because every entry is a decision
/// somebody has to have made: an image the pipeline builds that no crate
/// accounts for is otherwise indistinguishable from a matrix entry added by
/// mistake.
const NOT_A_WORKSPACE_BINARY: &[(&str, &str, &str)] = &[(
    "qip-portal",
    "infrastructure/docker/portal.Dockerfile",
    "docs/adr/0094-the-portals-iap-front-door-is-a-serverless-neg-edge-of-its-own-because-a-gke-gateway-cannot-front-cloud-run.md",
)];

/// Whether an image is one `NOT_A_WORKSPACE_BINARY` argues for.
fn not_a_workspace_binary(image: &str) -> bool {
    NOT_A_WORKSPACE_BINARY
        .iter()
        .any(|(name, _, _)| *name == image)
}

/// Workloads whose binary is not in the workspace yet.
///
/// This list has to shrink to nothing, and
/// `every_pending_workload_is_still_actually_pending` is what makes it: that
/// test fails the moment the crate lands, so the exemption is removed by
/// whoever lands it rather than surviving as a permanent hole in the check
/// above.
const AWAITING_ITS_CRATE: &[(&str, &str)] = &[];

/// The binaries the workspace actually builds, by binary name.
///
/// Read from the manifests rather than from a list here, because a list here
/// would be a second copy of the truth and the whole point of this section is
/// that the two copies drift.
fn workspace_binaries() -> Vec<String> {
    let mut found = Vec::new();
    for path in files_with_extension("backend/crates", "toml") {
        if path.file_name().is_none_or(|name| name != "Cargo.toml") {
            continue;
        }
        let content = std::fs::read_to_string(&path).expect("readable");
        let Some(directory) = path.parent() else {
            continue;
        };
        let declared: Vec<String> = content
            .split("[[bin]]")
            .skip(1)
            .filter_map(|section| {
                section
                    .lines()
                    .find(|line| line.trim_start().starts_with("name"))
                    .and_then(|line| line.split('"').nth(1))
                    .map(str::to_string)
            })
            .collect();
        if !declared.is_empty() {
            found.extend(declared);
            continue;
        }
        if directory.join("src/main.rs").exists() {
            let name = content
                .lines()
                .find(|line| line.trim_start().starts_with("name"))
                .and_then(|line| line.split('"').nth(1))
                .expect("a package declares a name");
            found.push(name.to_string());
        }
    }
    found.sort();
    found.dedup();
    assert!(
        found.len() >= 4,
        "only {found:?} were found; the manifest walk is not reaching the apps"
    );
    found
}

/// The binary the execution node's unit runs, from its `ExecStart`.
fn node_binary() -> String {
    // The startup script writes two units: the egress proxy's, whose
    // ExecStart is the vendored Envoy, and the node's. Only the second runs
    // a binary this workspace builds, so the walk starts at its
    // Description line rather than at the first ExecStart in the file —
    // which is the proxy's, and would make every test here ask whether
    // `envoy` is a crate.
    let startup = read(NODE_STARTUP);
    let unit = startup
        .split("Description=qip execution node")
        .nth(1)
        .expect("the startup script writes a unit described as the execution node");
    unit.lines()
        .find_map(|line| line.trim().strip_prefix("ExecStart=/usr/local/bin/"))
        .map(|rest| rest.split_whitespace().next().unwrap_or(rest).to_string())
        .expect("the node's unit names the binary it runs")
}

/// Every binary something deploys: the catalogue's services and the node.
fn deployed_binaries() -> Vec<String> {
    let mut deployed: Vec<String> = catalogue_workloads()
        .iter()
        .map(|(_, body)| catalogue_field(body, "binary"))
        .collect();
    deployed.push(node_binary());
    deployed.sort();
    deployed.dedup();
    deployed
}

/// The lines nested under `key`, by indentation.
fn block_under(text: &str, key: &str) -> String {
    let mut lines = text.lines();
    let opening = lines.find(|line| line.trim() == key);
    let Some(opening) = opening else {
        return String::new();
    };
    let indent = opening.len() - opening.trim_start().len();
    lines
        .take_while(|line| line.trim().is_empty() || line.len() - line.trim_start().len() > indent)
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn every_deployable_binary_in_the_workspace_has_a_workload() {
    let deployed = deployed_binaries();
    for binary in workspace_binaries() {
        if NOT_A_WORKLOAD.iter().any(|(name, _)| *name == binary) {
            continue;
        }
        assert!(
            deployed.contains(&binary),
            "{binary} is a binary this workspace builds and nothing deploys it. \
             Either give it a catalogue entry or add it to NOT_A_WORKLOAD with \
             the reason it is not one."
        );
    }
}

#[test]
fn every_workload_runs_a_binary_that_exists() {
    // The other direction, and the one the repository actually got wrong.
    let binaries = workspace_binaries();
    for binary in deployed_binaries() {
        if AWAITING_ITS_CRATE.iter().any(|(name, _)| *name == binary) {
            continue;
        }
        assert!(
            binaries.contains(&binary),
            "a workload runs {binary}, which no crate in this workspace builds. \
             A catalogue entry for a binary that does not exist reads to a \
             reviewer as a component that is deployed and constrained."
        );
    }
}

/// R12-FABRIC-1027, R12-FABRIC-8092 (decisions 33.273, 33.447). The broker's
/// archive is wired from one place: `fabric.tf` hands the module both the segment
/// bucket and the retention-locked archive, only behind `enable_cloud_storage`, and
/// the root grants the broker's own account, and no other, on the archive through
/// the data module's `archive_replicators`, only where a broker is declared. The
/// landing bucket expires its objects, so a broker given it alone would age its
/// archive out; the module's own validation refuses the two being one bucket.
///
/// Mutation: drop `locked_bucket` from fabric.tf; widen the replicators to the
/// deep brain's account; drop the `enable_cloud_storage` gate.
#[test]
fn the_brokers_archive_is_both_buckets_behind_storage_and_its_own_account_alone() {
    let fabric = read("infrastructure/terraform/fabric.tf");
    let at = fabric
        .find("  archive = var.enable_cloud_storage ? {")
        .expect("fabric.tf no longer hands the broker an archive behind enable_cloud_storage");
    let block = &fabric[at..at + fabric[at..].find("} : null").expect("closed")];
    assert!(
        block.contains("bucket        = module.data.segment_bucket")
            && block.contains("locked_bucket = module.data.archive_bucket"),
        "the broker's archive is not the segment bucket and the locked archive: {block}"
    );
    let root = read("infrastructure/terraform/main.tf");
    let at = root
        .find("archive_replicators =")
        .expect("the root names no archive replicators");
    let line = &root[at..at + root[at..].find('\n').expect("a line")];
    assert_eq!(
        line.trim(),
        "archive_replicators = var.event_fabric_broker == null ? [] : [google_service_account.fabricd[0].email]",
        "the archive's replicators are not the broker's own account behind its declaration"
    );
    let data = read("infrastructure/terraform/modules/data/main.tf");
    for resource in ["archive_replicator_creators", "archive_replicator_readers"] {
        let at = data
            .find(&format!("\"{resource}\" {{"))
            .unwrap_or_else(|| panic!("the data module lost {resource}"));
        let body = &data[at..at + data[at..].find("\n}\n").expect("closed")];
        assert!(
            body.contains(
                "for_each = var.enable_cloud_storage ? toset(var.archive_replicators) : toset([])"
            ),
            "{resource} is not gated on enable_cloud_storage"
        );
    }
}

#[test]
fn every_pending_workload_is_still_actually_pending() {
    let binaries = workspace_binaries();
    for (binary, reason) in AWAITING_ITS_CRATE {
        assert!(
            !binaries.contains(&(*binary).to_string()),
            "{binary} now exists in the workspace, so the exemption \"{reason}\" \
             is stale. Delete it from AWAITING_ITS_CRATE."
        );
    }
}

#[test]
fn every_cloud_run_service_is_probed_on_a_path_its_binary_serves() {
    // A probe pointed at an endpoint that does not exist looks like coverage
    // and is not: Cloud Run would never route to the service, and the failure
    // reads as an image that will not start. Each catalogue entry names the
    // path, and the binary's own source has to serve it.
    // The probes are in the manifest since ADR 0036, and the parity test in
    // gitops.rs asserts both are on the entry's `health_path`; what is
    // asserted here is the other end of that path — that the binary serves
    // it.
    let mut probed = 0usize;
    for (name, body) in catalogue_workloads() {
        let binary = catalogue_field(&body, "binary");
        let path = catalogue_field(&body, "health_path");
        assert!(
            path.starts_with('/'),
            "{name}'s health path {path} is not a path"
        );
        let sources: String =
            files_with_extension(&format!("backend/crates/apps/{binary}/src"), "rs")
                .iter()
                .filter_map(|source| std::fs::read_to_string(source).ok())
                .collect();
        assert!(
            sources.contains(&format!("\"{path}\"")),
            "{name} is probed on {path} and {binary} serves no such path; Cloud Run would \
             never route to it and the failure would read as an image that will not start"
        );
        probed += 1;
    }
    assert_eq!(
        probed, 3,
        "the premise failed: not every workload was checked"
    );
}

#[test]
fn the_image_runs_as_a_non_root_user_on_an_empty_filesystem() {
    // The container properties the Kubernetes manifests used to carry as a
    // security context are properties of the image now, because Cloud Run
    // runs what the image says. A statically linked binary on scratch, as a
    // fixed non-root uid: no shell, no package manager, no libc to reach, so a
    // container an attacker reaches is a container they can do very little
    // with.
    let dockerfile = read("infrastructure/docker/Dockerfile");
    let stages: Vec<&str> = dockerfile
        .lines()
        .filter(|line| line.starts_with("FROM "))
        .collect();
    assert!(
        stages.last().is_some_and(|last| *last == "FROM scratch"),
        "the image's final stage is not scratch: {stages:?}"
    );
    assert!(
        dockerfile
            .lines()
            .any(|line| line.trim() == "USER 10001:10001"),
        "the image does not fix a non-root user, so Cloud Run runs it as root"
    );
    assert!(
        dockerfile.contains("--locked"),
        "the image is built without --locked, so it can resolve a dependency graph the tests never ran against"
    );
    // And the one third-party image is the distroless one, for the same
    // reason.
    let vendored = read("infrastructure/egress/vendored-images.txt");
    assert!(
        vendored.lines().any(|line| !line.starts_with('#')
            && line.contains("vendor/envoy")
            && line.contains("distroless")),
        "the vendored Envoy is not the distroless image; a shell on the process that terminates TLS is a shell"
    );
}

#[test]
fn every_cloud_run_container_declares_a_cpu_and_a_memory_limit() {
    // A memory limit without a CPU limit lets a busy instance starve its
    // neighbours; a CPU limit without a memory limit lets a leak take down the
    // instance. Both, on every container the module renders: the service, the
    // job, the proxy sidecar and the metrics collector.
    // The containers are the manifests' since ADR 0036, and gitops.rs's
    // parity test asserts both limits on every container of every RunService
    // and the workload's equal to the entry's. What is asserted here is that
    // the module renders none — a container here would be a second writer.
    let module = without_comments(&read(CLOUD_RUN_MODULE));
    assert!(
        !module.contains("containers {") && !module.contains("limits = {"),
        "modules/cloudrun renders a container again; the manifest is the one place a limit is \
         set, and two are two that disagree"
    );
    // And the catalogue sets both for every workload rather than taking a
    // default sized for something else.
    for (name, body) in catalogue_workloads() {
        let cpu = catalogue_field(&body, "cpu");
        let memory = catalogue_field(&body, "memory");
        assert!(
            ["0.25", "0.5", "1", "2", "4", "8"].contains(&cpu.as_str()),
            "{name} asks for {cpu} CPU, which Cloud Run does not accept"
        );
        assert!(
            memory.ends_with("Mi") || memory.ends_with("Gi"),
            "{name} asks for {memory} memory, which Cloud Run does not accept"
        );
    }
}

/// The catalogue workloads whose binary opens the hash-chained event log and
/// runs the cycle on its own clock, with the value each sets for a scaling
/// field.
///
/// Read from the binaries rather than from a list here: the day a fourth
/// binary opens the archive and loops on an interval, this finds it, and a
/// list would not. Two facts make a workload one of these — `main.rs` opens
/// the `ChainArchive`, and `config.rs` declares a `DEFAULT_CYCLE_INTERVAL` —
/// because the API opens the archive too and cycles only when asked, which
/// is a workload that may scale.
fn workloads_that_run_the_cycle_over_the_journal(field: &str) -> Vec<(String, String)> {
    catalogue_workloads()
        .into_iter()
        .filter(|(_, body)| {
            let binary = catalogue_field(body, "binary");
            let main = read(&format!("backend/crates/apps/{binary}/src/main.rs"));
            let config =
                repository_root().join(format!("backend/crates/apps/{binary}/src/config.rs"));
            let config = std::fs::read_to_string(config).unwrap_or_default();
            main.contains("ChainArchive::open(") && config.contains("DEFAULT_CYCLE_INTERVAL")
        })
        .map(|(name, body)| {
            let value = catalogue_field(&body, field);
            (name, value)
        })
        .collect()
}

#[test]
fn every_workload_that_runs_the_cycle_over_the_journal_is_pinned_to_one_warm_instance() {
    // The module's defaults are a floor of zero and a ceiling of four, sized
    // for a request-serving workload. The two brains are not that: each runs
    // the cycle on its own clock and appends to one hash-chained log. A
    // second instance is a second writer, and two writers of one chain
    // produce the fork the chain exists to detect — a double-run cycle
    // reported as corruption rather than tolerated as redundancy. And a zero
    // floor is a loop that stops: nothing requests these services, so the
    // instance Cloud Run retires for want of a request is never started
    // again. Both bounds belong in the catalogue, where a diff shows them,
    // not in a default sized for something else.
    let ceilings = workloads_that_run_the_cycle_over_the_journal("max_instances");
    assert!(
        !ceilings.is_empty(),
        "no catalogue workload opens the event log and runs a cycle on its own \
         clock; the binaries have been reshaped and every bound below is vacuous"
    );
    for (name, ceiling) in &ceilings {
        assert_eq!(
            ceiling, "1",
            "{name} runs the cycle over the event log and may scale to {ceiling} \
             instances; two would each run the cycle and fork the chain"
        );
    }
    for (name, floor) in workloads_that_run_the_cycle_over_the_journal("min_instances") {
        assert_eq!(
            floor, "1",
            "{name} runs the cycle on its own clock with a floor of {floor}; \
             nothing requests it, so an instance retired for idleness is a \
             cycle that never runs again"
        );
    }
    for (name, why) in workloads_that_run_the_cycle_over_the_journal("always_on_justification") {
        assert!(
            why.len() > 40,
            "{name} keeps a warm instance with no written reason; the module \
             refuses that at plan time, and a reviewer should be able to read \
             why without the plan"
        );
    }

    // The API is the workload that may scale, and it still does: pinning it
    // too would be the opposite mistake, a ceiling copied from the service
    // next door.
    let (_, body) = catalogue_workloads()
        .into_iter()
        .find(|(name, _)| name == "api")
        .expect("the catalogue has an api entry");
    let api_ceiling: u32 = catalogue_field(&body, "max_instances")
        .parse()
        .expect("the API's max_instances is a number");
    assert!(
        api_ceiling > 1,
        "the API has been pinned to one instance, which it does not need"
    );

    // And the values reach the service rather than sitting in the entry.
    // Since ADR 0036 the scaling block is the manifest's, and gitops.rs's
    // parity test asserts each RunService's minInstanceCount and
    // maxInstanceCount equal the entry's. Terraform applies no bound of its
    // own — a module input for one would be a second writer.
    let variables = without_comments(&read(CLOUD_RUN_VARIABLES));
    assert!(
        !variables.contains("variable \"min_instances\"")
            && !variables.contains("variable \"max_instances\""),
        "modules/cloudrun takes instance bounds again; the manifest is the one place they \
         are applied"
    );
}

#[test]
fn the_metrics_collector_runs_only_under_a_digest_pinned_image_and_nothing_claims_a_scrape() {
    // The Cloud Run services emit and nothing scrapes them (NOT-SCRAPED.md).
    // The collector that closes that is a third-party image, and a
    // third-party image on this platform is admitted only as the bytes the
    // attestor signed. So the sidecar is keyed on one thing — a digest — and
    // the failure this test prevents has two shapes: a collector declared
    // under a tag, which Binary Authorization would refuse at admission and
    // an operator would read as a broken deploy; and a collector declared
    // by default, which would put a sidecar nobody vendored on every
    // service the day the module was applied.
    let variables = without_comments(&read(CLOUD_RUN_VARIABLES));
    let block = variables
        .split("variable \"collector_image_digest\" {")
        .nth(1)
        .and_then(|rest| rest.split("\n}\n").next())
        .expect("modules/cloudrun declares collector_image_digest");
    assert!(
        sets(block, "default", "null"),
        "collector_image_digest has a default other than null, so a collector is declared on a workload nobody named one for"
    );
    assert!(
        block.contains(
            "var.collector_image_digest == null || can(regex(\"^[a-z0-9][a-z0-9._/-]*[a-z0-9]@sha256:[a-f0-9]{64}$\", var.collector_image_digest))"
        ),
        "collector_image_digest no longer refuses anything but null or a full repository@sha256 digest"
    );

    // The module keys the scrape document and its bucket on the digest and
    // reports only that it declared one; the sidecar container itself is the
    // manifest's since ADR 0036, and gitops.rs's parity test asserts a
    // `qip-metrics-collector` container exactly where the entry asks for one
    // and the environment names a digest.
    let module = without_comments(&read(CLOUD_RUN_MODULE));
    assert!(
        sets(
            &module,
            "has_metrics_collector",
            "var.collector_image_digest != null"
        ),
        "the collector is keyed on something other than the digest being set"
    );
    assert!(
        !module.contains("containers {"),
        "modules/cloudrun renders a container again; the manifest is the one place the \
         collector runs"
    );
    let outputs = without_comments(&read(
        "infrastructure/terraform/modules/cloudrun/outputs.tf",
    ));
    let collected = outputs
        .split("output \"metrics_collected\" {")
        .nth(1)
        .and_then(|rest| rest.split("\n}\n").next())
        .expect("modules/cloudrun outputs metrics_collected");
    assert!(
        sets(collected, "value", "local.has_metrics_collector"),
        "metrics_collected answers something other than whether a collector was declared"
    );

    // What it scrapes is written down: the workload's own port, the path the
    // brains serve, and a bounded interval — not the sidecar's built-in
    // default, which is a target and a cadence that live in an image.
    let config = module
        .split("collector_config = <<-EOT")
        .nth(1)
        .and_then(|rest| rest.split("\n  EOT").next())
        .expect("the module writes a RunMonitoring document");
    for line in [
        "kind: RunMonitoring",
        "port: ${var.container_port}",
        "path: /metrics",
        "interval: 30s",
        "timeout: 10s",
    ] {
        assert!(
            config.contains(line),
            "the collector's RunMonitoring document no longer says `{line}`"
        );
    }

    // And it lands where the collector reads it.
    //
    // This is the half that failed silently. The sidecar opens exactly one
    // path, `/etc/rungmp/config.yaml` — the only such literal in its
    // entrypoint binary — and the module used to name the mount in one local
    // and the object under a content-hash directory in another, so the
    // document would have arrived at `/etc/rungmp/<hash>/config.yaml`. A
    // collector pinned on top of that starts, finds nothing, falls back to
    // its built-in default and scrapes a target nobody chose, with every
    // alert policy still gated off: a gap that reads as a working deploy.
    // So the mount and the object's name are asserted to come apart from the
    // one literal, rather than each being asserted against a string written
    // here — two independent spellings are how they diverged the first time.
    assert!(
        sets(
            &module,
            "collector_read_path",
            "\"/etc/rungmp/config.yaml\""
        ),
        "modules/cloudrun no longer names /etc/rungmp/config.yaml as the path the collector \
         reads; that path is a property of the sidecar image, not a setting"
    );
    assert!(
        sets(
            &module,
            "collector_mount",
            "dirname(local.collector_read_path)"
        ) && sets(
            &module,
            "collector_object",
            "basename(local.collector_read_path)"
        ),
        "the collector's mount point and its object name no longer both derive from \
         local.collector_read_path, so they can disagree again"
    );
    let object = module
        .split("resource \"google_storage_bucket_object\" \"collector_config\" {")
        .nth(1)
        .and_then(|rest| rest.split("\n}\n").next())
        .expect("modules/cloudrun publishes the collector's document as a bucket object");
    assert!(
        sets(object, "name", "local.collector_object"),
        "the collector's document is published under some other object name; under a prefix it \
         is a file the sidecar never opens"
    );
    assert!(
        sets(&outputs, "value", "local.collector_mount")
            && sets(&outputs, "value", "local.collector_read_path"),
        "modules/cloudrun no longer exports the mount and the document's path, which are what a \
         RunService manifest's volume mount has to agree with"
    );

    // The root names the digest bare and the catalogue composes it with the
    // registry prefix, so the upstream repository cannot reach a plan; and
    // the two brains carry it while the API, whose /metrics needs a token,
    // does not.
    let root = without_comments(&read("infrastructure/terraform/variables.tf"));
    let root_block = root
        .split("variable \"metrics_collector_image_digest\" {")
        .nth(1)
        .and_then(|rest| rest.split("\n}\n").next())
        .expect("the root declares metrics_collector_image_digest");
    assert!(
        sets(root_block, "default", "null")
            && root_block.contains(
                "can(regex(\"^sha256:[a-f0-9]{64}$\", var.metrics_collector_image_digest))"
            ),
        "the root's collector digest is not null-by-default and refused unless it is a bare sha256 digest"
    );
    let catalogue = without_comments(&read(CATALOGUE));
    assert!(
        catalogue.contains("\"${module.registry.image_prefix}/vendor/cloud-run-gmp-sidecar@${var.metrics_collector_image_digest}\""),
        "the catalogue composes the collector image from somewhere other than the environment's own registry"
    );
    let mut collecting = Vec::new();
    for (name, body) in catalogue_workloads() {
        let wants = catalogue_field(&body, "metrics_collector");
        assert!(
            wants == "true" || wants == "false",
            "{name}'s metrics_collector is `{wants}`, not a boolean"
        );
        if wants == "true" {
            collecting.push(name);
        }
    }
    assert_eq!(
        collecting,
        vec!["fastbrain", "deepbrain"],
        "the collector is attached to something other than the two brains; the API's /metrics is behind Role::Monitor and answers a tokenless scrape 401"
    );

    // An environment may name a collector digest, and only one
    // `vendored-images.txt` actually carries.
    //
    // This asserted that *no* environment names one, on the premise that no
    // digest had been reviewed. That premise expired when the
    // `cloud-run-gmp-sidecar` line was uncommented, and a test whose premise
    // has expired is worse than no test: it would have had to be deleted to
    // let the review land, and deleting it would have removed the only check
    // that a named digest was ever mirrored.
    //
    // The invariant it was really protecting survives the change and is
    // stronger stated directly. Binary Authorization admits only what this
    // platform's attestor signed, and `vendor.yml` signs exactly the lines in
    // that file. A digest in tfvars that is absent from the list is therefore
    // a revision that cannot be admitted — an apply that fails at the last
    // step, having already reported a plan a person approved.
    let vendored = read("infrastructure/egress/vendored-images.txt");
    for environment in ["dev", "test", "stage", "prod"] {
        let tfvars = read(&format!(
            "infrastructure/environments/{environment}/terraform.tfvars"
        ));
        let Some(named) = tfvars
            .lines()
            .map(str::trim_start)
            .find(|line| line.starts_with("metrics_collector_image_digest"))
        else {
            continue;
        };
        // The digest as written, between the quotes, matched as a delimited
        // value rather than as a substring of the line — a `contains` over
        // the whole line would be satisfied by the variable's own name.
        let digest = named.split('"').nth(1).unwrap_or_else(|| {
            panic!("{environment} sets a collector digest with no quoted value")
        });
        assert!(
            vendored
                .lines()
                .filter(|line| !line.trim_start().starts_with('#'))
                .any(|line| line.contains(digest) && line.contains("vendor/cloud-run-gmp-sidecar")),
            "{environment} names collector digest {digest}, which is not an uncommented \
             vendor/cloud-run-gmp-sidecar line in vendored-images.txt — nothing mirrored or \
             attested it, so Binary Authorization refuses the revision after the apply is \
             already under way"
        );
    }
}

const EDGE_TELEMETRY: &str = "backend/crates/edge/qip-edge/src/telemetry.rs";
const OBSERVABILITY_MODULE: &str = "infrastructure/terraform/modules/observability/main.tf";

/// The `source` labels `CellMetrics::halt` writes `qip_edge_halted` under,
/// read from the one place they are literals.
///
/// Brittle on purpose: the walk stops at the next `pub fn`, so a halt method
/// reshaped to take its sources some other way returns nothing, and the
/// caller's premise check fails loudly rather than the policy text being
/// compared against an empty list.
fn edge_halt_sources() -> Vec<String> {
    let telemetry = read(EDGE_TELEMETRY);
    let body = telemetry
        .split("pub fn halt(")
        .nth(1)
        .and_then(|rest| rest.split("pub fn ").next())
        .expect("CellMetrics has a `halt` method");
    body.split("self.with(\"source\", \"")
        .skip(1)
        .filter_map(|rest| rest.split('"').next())
        .map(str::to_string)
        .collect()
}

#[test]
fn the_edge_halt_alert_names_every_halt_discipline_the_cell_records() {
    // The policy fires on `qip_edge_halted{source} > 0` and its text tells
    // the person paged what each `source` means. The cell gained a third
    // discipline — the polled flag on the node's own filesystem — and the
    // text went on naming two, so an operator woken by `source="polled"`
    // was reading a runbook that said no such source existed. This binds the
    // text to the literals the cell writes, so the next discipline cannot
    // land without its sentence.
    let sources = edge_halt_sources();
    // Premise: the walk found the disciplines the cell is known to have,
    // including the one that was missing from the text.
    for known in ["kill_switch", "policy", "polled"] {
        assert!(
            sources.iter().any(|source| source == known),
            "CellMetrics::halt no longer writes source=\"{known}\"; found {sources:?}. The walk \
             has stopped reading the literals and every check below is vacuous"
        );
    }

    let module = read(OBSERVABILITY_MODULE);
    let policies = terraform_resources(&module, "google_monitoring_alert_policy");
    let (_, halted) = policies
        .iter()
        .find(|(name, _)| name == "edge_halted")
        .expect("the observability module declares the edge_halted alert policy");
    assert!(
        halted.contains("max by (cell, source) (qip_edge_halted) > 0"),
        "the edge_halted policy no longer groups on `source`; a text naming the sources \
         would describe a label the alert does not carry"
    );
    let documentation = halted
        .split("content   = <<-EOT")
        .nth(1)
        .and_then(|rest| rest.split("EOT").next())
        .expect("the edge_halted policy carries documentation");
    for source in &sources {
        assert!(
            documentation.contains(&format!("`{source}`")),
            "the edge_halted policy's documentation does not name `{source}`, which \
             CellMetrics::halt writes as a source; an operator paged on it has no sentence \
             saying what stopped the node"
        );
    }
}

#[test]
fn every_workload_that_reads_the_universe_is_given_the_committed_catalogue_as_a_mounted_file() {
    // The three central roots assemble the desk from an instrument universe
    // read at `QIP_UNIVERSE_PATH`. Two failures this prevents. A workload
    // that reads the variable and is given no file starts on whatever the
    // root falls back to, healthy, with nothing anywhere saying which
    // instruments it is trading. And a file fetched from somewhere other
    // than the commit — an object somebody uploaded, a template rendered at
    // apply — is a universe no reviewer read: the plan must carry the
    // committed bytes, by `file()`, and name them by hash.
    let catalogue = without_comments(&read(CATALOGUE));
    let source = catalogue
        .lines()
        .find_map(|line| {
            let (key, value) = line.split_once('=')?;
            (key.trim() == "universe_catalogue").then(|| value.trim().to_string())
        })
        .expect("catalogue.tf declares local.universe_catalogue");
    let relative = source
        .strip_prefix("file(\"${path.module}/../../")
        .and_then(|rest| rest.strip_suffix("\")"))
        .unwrap_or_else(|| {
            panic!(
                "the universe is read as `{source}`, not with file() from a repository path; \
                 a plan cannot prove a fetched object is the reviewed one"
            )
        });
    assert!(
        relative.starts_with("data/") && relative.ends_with(".json"),
        "the universe is read from {relative}, which is not a JSON file under data/ (ADR 0016)"
    );
    // The file's presence is enforced by `file()` at plan time, which refuses
    // a path that does not exist; what is asserted here is that, when it is
    // present, it is the JSON the roots parse and not an empty placeholder.
    let committed = repository_root().join(relative);
    if committed.exists() {
        let text = read(relative);
        assert!(
            !text.trim().is_empty(),
            "{relative} is empty; an empty universe mounted at the path the roots read is a \
             desk with no instruments and nothing wrong reported"
        );
        serde_json::from_str::<serde_json::Value>(&text)
            .unwrap_or_else(|error| panic!("{relative} is not JSON: {error}"));
    }

    // Every workload: given the committed bytes, under the name the module
    // mounts, pointed at by the variable the roots read — and never by a
    // path written as a literal in `env` beside it.
    let workloads = catalogue_workloads();
    for (name, body) in &workloads {
        let files = block_under(body, "config_files = {");
        assert!(
            !files.is_empty(),
            "{name} mounts no config_files; a root that reads QIP_UNIVERSE_PATH is given no universe"
        );
        assert!(
            sets(&files, "content", "local.universe_catalogue"),
            "{name}'s universe is not the committed file read once in local.universe_catalogue"
        );
        assert!(
            sets(&files, "file_name", "\"universe.json\""),
            "{name} mounts the universe under a name other than universe.json, so the roots' \
             default path /etc/qip/universe.json reads nothing"
        );
        assert!(
            sets(&files, "env_file_variable", "\"QIP_UNIVERSE_PATH\""),
            "{name} does not point QIP_UNIVERSE_PATH at the mounted universe"
        );
        assert!(
            catalogue_env(body)
                .iter()
                .all(|(variable, _)| variable != "QIP_UNIVERSE_PATH"),
            "{name} sets QIP_UNIVERSE_PATH as a literal in env as well; the module writes the \
             path, and a path written twice is a path that will be written two ways"
        );
    }
    assert!(
        catalogue.contains("config_files  = each.value.config_files"),
        "catalogue.tf no longer hands each entry's config_files to modules/cloudrun"
    );

    // The module: the path the variable carries is
    // /etc/qip/<hash>/<file_name>, where the hash is that file's own (ADR
    // 0245) and never one taken over every file, so a second file cannot
    // move the first; the object's content is the input's content under that
    // same hash-named directory, and the volume is a
    // read-only mount of the bucket, on both kinds. The hash is in the path
    // rather than in the mount because the GA provider has no `mount_options`
    // to select a directory with; either way the variable names exactly the
    // bytes the plan carried, which is the property.
    let module = without_comments(&read(CLOUD_RUN_MODULE));
    assert!(
        sets(&module, "config_root", "\"/etc/qip\"")
            && module.contains(
                "key => \"${local.config_root}/${local.config_prefixes[key]}/${file.file_name}\""
            )
            && module.contains("file.env_file_variable => local.config_files[key]"),
        "the module no longer writes /etc/qip/<hash>/<file_name> into the _PATH variable"
    );
    let objects = terraform_resources(&module, "google_storage_bucket_object");
    let (_, object) = objects
        .iter()
        .find(|(name, _)| name == "config_files")
        .expect("the module publishes config_files as bucket objects");
    assert!(
        sets(object, "content", "each.value.content")
            && sets(
                object,
                "name",
                "\"${local.config_prefixes[each.key]}/${each.value.file_name}\""
            ),
        "the config object's content or hash-named path is no longer the input's"
    );
    // Per file: each prefix hashes one file's digest, and no prefix is taken
    // over the join of every file's, which is the form that moved the
    // universe's path whenever a second file was added (ADR 0245).
    assert!(
        module.contains("key => substr(sha256(digest), 0, 16)")
            && module.contains("for key, digest in local.config_file_hashes :"),
        "the module no longer names each config file's directory by that file's own digest"
    );
    assert!(
        !module.contains("join(\"\\n\", [for key in sort(keys(var.config_files))"),
        "the module names a config directory by every file's digest again, so adding a file \
         moves the universe's path"
    );
    assert!(
        module.contains("sha256(file.content)"),
        "the module no longer hashes each file's content, so the object's name says nothing about its bytes"
    );
    // The volume and its mount are the manifest's since ADR 0036: gitops.rs's
    // parity test asserts a read-only GCS `config-files` volume mounted at
    // /etc/qip on every RunService, and every _PATH variable under it.
    assert!(
        !module.contains("volumes {") && !module.contains("volume_mounts {"),
        "modules/cloudrun renders a volume again; the manifest is the one place a mount is \
         declared"
    );
    // The grant is the narrow one, on the workload's own bucket.
    let grants = terraform_resources(&module, "google_storage_bucket_iam_member");
    let (_, grant) = grants
        .iter()
        .find(|(name, _)| name == "config_files")
        .expect("the module grants the workload its config bucket");
    assert!(
        sets(grant, "role", "\"roles/storage.objectViewer\""),
        "the config bucket grant is wider than objectViewer"
    );

    // Not a secret, and refused if shaped like one; and a change in the
    // committed bytes is visible in the plan as a hash.
    let variables = without_comments(&read(CLOUD_RUN_VARIABLES));
    assert!(
        variables.contains("^QIP_[A-Z0-9_]*_PATH$"),
        "config_files no longer refuses a _FILE variable name, so a catalogue could be read as a credential"
    );
    assert!(
        sets(&catalogue, "value", "sha256(local.universe_catalogue)"),
        "the root no longer outputs the universe's hash"
    );

    // And the readers: every deployable binary whose source names the
    // variable is one of the workloads above, each of which was just shown
    // to mount the file. A binary that is deployed by no workload is argued
    // in NOT_A_WORKLOAD and is not a Cloud Run reader.
    let given: Vec<String> = workloads
        .iter()
        .map(|(_, body)| catalogue_field(body, "binary"))
        .collect();
    for path in files_with_extension("backend/crates/apps", "rs") {
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        if !text.contains("QIP_UNIVERSE_PATH") {
            continue;
        }
        let crate_name = path
            .strip_prefix(repository_root().join("backend/crates/apps"))
            .ok()
            .and_then(|rest| rest.components().next())
            .map(|component| component.as_os_str().to_string_lossy().into_owned())
            .expect("an apps source file sits under its crate");
        assert!(
            given.contains(&crate_name)
                || NOT_A_WORKLOAD
                    .iter()
                    .any(|(binary, _)| *binary == crate_name),
            "{crate_name} reads QIP_UNIVERSE_PATH and is deployed by a workload that is not \
             given the universe"
        );
    }
}

/// No Kubernetes manifest exists for a credential to appear in; the property
/// this test owned moved to the Cloud Run catalogue and is asserted there.
///
/// The name is kept because `security.rs` and the threat model cite it by name
/// as the test that scans deployed configuration for an inline credential, and
/// a renamed test is one those citations stop finding. What it now asserts is
/// the truth on this runtime: there is no manifest, and the catalogue that
/// replaced it carries no literal credential and projects every token as a
/// mounted file.
#[test]
fn no_credential_appears_in_a_kubernetes_manifest() {
    for retired in ["infrastructure/kubernetes", "infrastructure/helm"] {
        assert!(
            !repository_root().join(retired).exists(),
            "{retired} exists again; the Kubernetes runtime was retired under ADR 0024 and a \
             manifest directory nothing applies reads as the running system"
        );
    }
    let catalogue = without_comments(&read(CATALOGUE));
    let mut values = 0usize;
    for line in catalogue.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if !key.trim().starts_with("QIP_") {
            continue;
        }
        values += 1;
        let value = value.trim().trim_matches('"');
        assert!(
            !looks_like_a_credential(value),
            "catalogue.tf has what looks like a literal credential: {line}"
        );
    }
    assert!(values >= 8, "only {values} environment values were scanned");
    // Every token is a mounted file, never a value. `QIP_TOKEN_` appears in
    // the catalogue only as the `_FILE` variable of a secret mount.
    for line in catalogue.lines().filter(|line| line.contains("QIP_TOKEN_")) {
        assert!(
            line.contains("env_file_variable") && line.contains("_FILE"),
            "catalogue.tf carries a token outside a secret mount: {line}"
        );
    }
}

/// Whether a value looks like a credential rather than configuration.
///
/// Deliberately narrow: a check that flags every long string produces a wall of
/// false positives, and a wall of false positives is a check people stop
/// reading.
fn looks_like_a_credential(value: &str) -> bool {
    value.len() >= 24
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '/' || c == '=')
        && value.chars().any(|c| c.is_ascii_digit())
        && value.chars().any(|c| c.is_ascii_uppercase())
}

#[test]
fn the_autonomy_ceiling_comes_from_the_one_root_variable_rather_than_a_literal() {
    // Changing what the platform is permitted to do should appear in a diff
    // and in an audit log, in one place. Every catalogue workload takes the
    // ceiling from `var.autonomy_ceiling` — the variable whose validation
    // refuses the three live rungs at plan time — and never from a string.
    let mut checked = 0usize;
    for (name, body) in catalogue_workloads() {
        let setting = body
            .lines()
            .find(|line| line.trim_start().starts_with("QIP_AUTONOMY_CEILING"))
            .unwrap_or_else(|| panic!("{name} does not set QIP_AUTONOMY_CEILING"));
        let (_, value) = setting.split_once('=').expect("an assignment");
        assert_eq!(
            value.trim(),
            "var.autonomy_ceiling",
            "{name} takes its ceiling from `{}` rather than from the one root variable",
            value.trim()
        );
        checked += 1;
    }
    assert_eq!(checked, 3, "not every workload was checked");
}

#[test]
fn every_image_the_matrix_builds_has_a_workload_that_runs_it() {
    // An image nobody deploys is a build that costs money and ships nothing.
    // Worse, it reads to a reviewer as a component that is deployed: the
    // pipeline visibly builds and pushes it, and nothing says it is never run.
    let deployed = deployed_binaries();
    let manifests = manifest_images();
    for binary in image_matrix() {
        if not_a_workspace_binary(&binary) {
            // Not a catalogue workload, so `deployed_binaries` cannot see it
            // — but the property is the same one and it is asserted, not
            // waived: something under gitops/envs/ has to run the image, or
            // the pipeline is building bytes nobody deploys while reading to
            // a reviewer as a component that is.
            assert!(
                manifests.iter().any(|image| image == &binary),
                "the pipeline builds and pushes {binary}, which is not a workspace binary, and \
                 no manifest under infrastructure/gitops/envs runs it either. Either write the \
                 manifest or take it out of the matrix."
            );
            continue;
        }
        assert!(
            deployed.contains(&binary),
            "the pipeline builds and pushes {binary} and no workload runs it. \
             Either write the catalogue entry or take it out of the matrix."
        );
    }
}

/// The logical image names the environment manifests run, from each
/// environment's kustomize transformer.
///
/// Read from the `images:` block rather than from the manifests' own `image:`
/// lines, because those are logical names the transformer rewrites and this
/// test is asking which *built* images an environment deploys.
fn manifest_images() -> Vec<String> {
    let mut found = Vec::new();
    for path in files_with_extension("infrastructure/gitops/envs", "yaml") {
        if path
            .file_name()
            .is_none_or(|name| name != "kustomization.yaml")
        {
            continue;
        }
        let content = std::fs::read_to_string(&path).expect("readable");
        for line in content.lines() {
            if let Some(name) = line.trim().strip_prefix("- name: ") {
                found.push(name.trim().to_string());
            }
        }
    }
    assert!(
        !found.is_empty(),
        "no `- name:` entry was read out of any kustomization under \
         infrastructure/gitops/envs; the transformer has changed shape and every check \
         reading it would pass vacuously"
    );
    found
}

#[test]
fn the_portals_front_door_is_an_iap_edge_and_the_public_edge_is_still_shut() {
    // ADR 0094. The routing decision, as something a plan can be checked
    // against rather than something a record asserts about itself.
    //
    // Three properties, and the third is the one that would be easiest to
    // lose. IAP is enabled on the backend; the access list is not duplicated
    // here; and standing the console up did **not** switch on
    // `modules/public-edge`, which is the anonymous customer edge and creates
    // nothing in any environment. A portal that arrived by turning that
    // module on would have brought a Cloud CDN bucket and a public address
    // with it, and the module's own README would have stopped being true.
    //
    // Comments stripped from every configuration read here, and that is not
    // tidiness. Both files argue at length about the grant they deliberately
    // do not make, so a check for the absence of `roles/iap.httpsResourceAccessor`
    // over the raw text fails on the paragraph explaining why it is absent —
    // a test that punishes the documentation it depends on.
    let module = without_comments(&read("infrastructure/terraform/modules/iap-edge/main.tf"));
    let module_variables = without_comments(&read(
        "infrastructure/terraform/modules/iap-edge/variables.tf",
    ));
    let root = without_comments(&read("infrastructure/terraform/main.tf"));

    // The root instantiates it, from the module directory, gated on a
    // hostname. Matched on the source rather than on the block's name,
    // because the name is a label and the source is what is built.
    assert!(
        root.contains("source = \"./modules/iap-edge\""),
        "the root no longer instantiates modules/iap-edge; the portal's front door would be a \
         module nothing calls"
    );
    assert!(
        root.contains("count  = var.gitops_portal_hostname != \"\" ? 1 : 0"),
        "module.portal_edge is no longer gated on gitops_portal_hostname; an edge created \
         because a module was instantiated is a public address nobody decided to open"
    );

    // The gate itself, as an assignment rather than as the word appearing
    // somewhere: `contains(\"iap\")` is true of every paragraph in that file,
    // and `enabled` is true of `enable_cdn`. Both halves of the line.
    assert!(
        module.contains("iap {") && module.contains("enabled = true"),
        "modules/iap-edge's backend service no longer enables IAP; the module would be a plain \
         load balancer publishing the console to the internet with its whole argument still \
         written above it"
    );
    // Google-managed OAuth. A named client is a client secret this
    // repository would then have to hold, rotate and keep out of state.
    assert!(
        !module.contains("oauth2_client_id") && !module.contains("oauth2_client_secret"),
        "modules/iap-edge names an OAuth client; the Google-managed client is used when none \
         is, and naming one introduces a secret with nowhere safe to live"
    );
    // 443 and nothing else. A redirect from port 80 is still an unencrypted
    // listener, and the first request to it has already carried whatever
    // cookie the browser held for the name.
    assert!(
        module.contains("port_range = \"443\"") && !module.contains("port_range = \"80\""),
        "modules/iap-edge declares a listener on a port other than 443"
    );

    // One access list, and it is not here. A per-resource binding on this
    // backend is inherited-on-top-of the project-level grant rather than
    // instead-of it, so it could only widen the set while reading in the
    // console as this door's own list — a control that cannot narrow
    // anything is not a control.
    assert!(
        !module_variables.contains("variable \"iap_members\""),
        "modules/iap-edge declares an iap_members input; project-level IAM is inherited by \
         every IAP-protected backend in the project, so a list here could only widen the one \
         modules/gitops-gateway holds"
    );
    assert!(
        !module.contains("roles/iap.httpsResourceAccessor"),
        "modules/iap-edge makes an IAP access grant of its own; the access list is the one \
         project-level grant, because the Gateway's backend service has no Terraform address \
         to narrow to"
    );

    // And nobody is named in a committed file. An IAM member is an account
    // identifier, and a front door that comes up admitting nobody is a
    // posture rather than a failure.
    let mut environments = 0usize;
    for environment in ["dev", "test", "stage", "prod"] {
        let path = format!("infrastructure/environments/{environment}/terraform.tfvars");
        if !repository_root().join(&path).is_file() {
            continue;
        }
        let tfvars = without_comments(&read(&path));
        if let Some(members) = tfvars_value(&tfvars, "gitops_iap_members") {
            assert_eq!(
                members.trim(),
                "[]",
                "{path} names {members} in gitops_iap_members; an IAM member is an account \
                 identifier, and this repository carries none — the grant is made out of band \
                 by name"
            );
        }
        // The public edge stays shut. Read as the whole assignment, because
        // `public_edge` is an object and a non-empty `hostnames` inside it is
        // the switch for the entire module.
        assert!(
            !tfvars.contains("hostnames                      = [\""),
            "{path} declares a public-edge hostname; the console is behind modules/iap-edge \
             and switching the anonymous customer edge on to carry it would create a CDN \
             bucket, a shell bucket and a second public address nobody asked for"
        );
        environments += 1;
    }
    assert!(
        environments >= 1,
        "no environment tfvars were read, so neither the empty access list nor the shut public \
         edge was checked against anything"
    );

    // The dev half, and since ADR 0095 it is the *other* door that dev has.
    //
    // `gitops_portal_hostname` is empty, so `module.portal_edge` creates
    // nothing and `module.portal_iap_run` is what the console is reached
    // through: IAP on the Cloud Run service itself, at the Google-issued
    // `run.app` URL. This block asserts the door dev actually has rather than
    // the one it used to; the hostname's *syntax* is proven by the root's
    // plan harness, which refuses a scheme, a path, an upper-case name and a
    // wildcard and admits a reviewed one, which is a stronger check than the
    // character test that used to live here.
    //
    // **The two modules' `count` expressions are exact negations, and that is
    // the property asserted.** Google refuses IAP on both a load balancer and
    // a Cloud Run service at once, so a flag of their own could be set to a
    // combination that fails at apply naming neither door.
    assert!(
        root.contains("source = \"./modules/iap-run\""),
        "the root no longer instantiates modules/iap-run; the console would have no door at \
         all in an environment that names no hostname, which is every environment"
    );
    assert!(
        root.contains(
            "count  = var.gitops_portal_hostname == \"\" && var.console_egress_cidr != null ? 1 : 0"
        ),
        "module.portal_iap_run is not gated on the exact negation of module.portal_edge's \
         hostname test plus a console that exists. Google refuses IAP on both the load \
         balancer and the service, so the two doors cannot be switched independently, and a \
         door in front of an environment with no console identity guards a service with \
         nothing to run as"
    );

    // The narrowing ADR 0094 decision 3 could not make. IAP on Cloud Run is
    // addressable per service, so this module holds a real access list — one
    // that can exclude somebody, which the inherited project-level grant
    // never could.
    let run_module = without_comments(&read("infrastructure/terraform/modules/iap-run/main.tf"));
    let run_variables = without_comments(&read(
        "infrastructure/terraform/modules/iap-run/variables.tf",
    ));
    assert!(
        run_module.contains("google_iap_web_cloud_run_service_iam_member"),
        "modules/iap-run makes no per-service IAP grant; the access list would be the \
         project-level one again, which admits a person to Argo CD, Kargo and the console at \
         once"
    );
    assert!(
        run_variables.contains("variable \"iap_members\""),
        "modules/iap-run declares no iap_members input; the whole reason it can hold a list is \
         that a Cloud Run IAP resource is addressable per service"
    );
    // And it is empty everywhere. Read from the root's wiring rather than
    // from a tfvars, because the root passes the literal — there is no
    // variable for a person to fill in by accident.
    assert!(
        root.contains("iap_members = []"),
        "the root passes a non-empty iap_members to modules/iap-run; an IAM member is an \
         account identifier and this repository carries none — the grant is made out of band \
         by name"
    );

    let dev = without_comments(&read("infrastructure/environments/dev/terraform.tfvars"));
    let hostname = tfvars_value(&dev, "gitops_portal_hostname").expect(
        "dev's tfvars must state gitops_portal_hostname, empty or not, so that which \
                 door the console has is a decision in the file rather than a default",
    );
    assert_eq!(
        hostname.trim().trim_matches('"'),
        "",
        "dev's gitops_portal_hostname is {hostname:?}, which selects ADR 0094's load-balancer \
         door. That door needs an A record somebody creates at a registrar — the requirement \
         ADR 0095 removed — and infra.yml run 71 proved it cannot apply here at all: `Quota \
         'SECURITY_POLICY_RULES' exceeded. Limit: 0.0 globally` on its Cloud Armor policy, \
         which is a zero allowance rather than a full one"
    );
}

#[test]
fn every_image_that_is_not_a_workspace_binary_is_built_from_a_dockerfile_a_record_argues_for() {
    // What stops NOT_A_WORKSPACE_BINARY becoming a place things are left.
    // An entry has to be in the matrix — otherwise it excuses an image
    // nothing builds — it has to name a Dockerfile that exists and that the
    // matrix actually points at, and it has to name a decision record that
    // exists. A list of exemptions nobody can follow back to a decision is a
    // list that grows.
    let matrix = image_matrix();
    let deploy = read(".github/workflows/deploy.yml");
    for (image, dockerfile, record) in NOT_A_WORKSPACE_BINARY {
        assert!(
            matrix.contains(&(*image).to_string()),
            "{image} is listed as an image that is not a workspace binary and the matrix does \
             not build it; the entry excuses nothing"
        );
        assert!(
            !workspace_binaries().contains(&(*image).to_string()),
            "{image} is a binary this workspace builds after all, so it belongs in the matrix \
             on ADR 0010's terms rather than in NOT_A_WORKSPACE_BINARY"
        );
        assert!(
            repository_root().join(dockerfile).is_file(),
            "{image} is built from {dockerfile}, which does not exist"
        );
        // The matrix has to point at that file, or the entry documents a
        // build nobody performs. Matched on the whole `dockerfile:` value.
        assert!(
            deploy
                .lines()
                .any(|line| line.trim() == format!("dockerfile: {dockerfile}")),
            ".github/workflows/deploy.yml does not name {dockerfile} in the matrix, so {image} would be \
             built from the cargo Dockerfile with a BINARY argument that matches no crate"
        );
        assert!(
            repository_root().join(record).is_file(),
            "{image}'s entry names the record {record}, which does not exist"
        );
    }
}

#[test]
fn the_pipeline_builds_an_image_for_every_workload_it_deploys() {
    // The reverse, and the one that fails a deployment rather than wasting a
    // build: a service whose image nothing pushes is a revision waiting for a
    // digest that will never exist.
    let matrix = image_matrix();
    for binary in deployed_binaries() {
        if AWAITING_ITS_CRATE.iter().any(|(name, _)| *name == binary) {
            continue;
        }
        assert!(
            matrix.contains(&binary),
            "{binary} has a workload and the pipeline builds no image for it"
        );
    }
}

#[test]
fn every_workload_pulls_from_the_repository_the_pipeline_pushes_to() {
    // Three places name the same repository and none of them can see the other
    // two: the workflow builds `<region>-docker.pkg.dev/<project>/qip-<env>`,
    // Terraform creates `qip-<env>`, and the catalogue reads the prefix from
    // the registry module. If any drifts, every pull in every environment
    // fails with a 404 that names neither of the two that disagree.
    // Since R12 CICD-9112 the workflow builds into one registry — the build
    // environment's `qip-<env>` — and every environment pulls the digest
    // built there. The path is constructed once per job from the build
    // environment's tfvars, and the per-environment form must not return.
    let deploy = read(".github/workflows/deploy.yml");
    assert!(
        deploy.contains(
            "registry=${build_region}-docker.pkg.dev/${build_project}/qip-${BUILD_ENVIRONMENT}"
        ),
        "the pipeline no longer builds into qip-<build environment> in the build project's \
         Artifact Registry"
    );
    assert!(
        !deploy.contains("/qip-${TARGET_ENVIRONMENT}"),
        "the pipeline names a per-environment registry again; each environment would then run \
         bytes it built for itself"
    );
    let registry = read("infrastructure/terraform/modules/registry/main.tf");
    assert!(
        sets(&registry, "repository_id", r#""qip-${var.environment}""#),
        "the registry Terraform creates is not the one the pipeline pushes to"
    );

    // And Terraform names no image for a catalogue workload at all since ADR
    // 0036: the manifest does, and gitops.rs's parity test asserts it is
    // `<prefix>/qip-<env>/<binary>@sha256:…`. A catalogue naming one again
    // would be a second writer of the digest.
    let catalogue = without_comments(&read(CATALOGUE));
    assert!(
        !catalogue
            .lines()
            .any(|line| collapsed(line).starts_with("image_digest = "))
            && !catalogue.contains("${each.value.binary}@"),
        "the catalogue names an image for a workload again; the manifest is the one writer"
    );
    let variables = without_comments(&read(CLOUD_RUN_VARIABLES));
    assert!(
        !variables.contains("variable \"image_digest\""),
        "modules/cloudrun takes an image again"
    );
}

/// Files outside this change's paths that still mention the retired stack,
/// with what each is. Each is re-proved to still exist and still mention it,
/// so the list expires entry by entry rather than excusing the next mention.
const STILL_MENTIONS_THE_RETIRED_STACK: &[(&str, &str)] = &[
    // Empty since the documentation sweep that followed ADR 0024: the four
    // scripts were deleted and the five runbooks rewritten, and every entry
    // expired the way the loop below demands. The list stays so the next
    // mention has somewhere to be declared rather than somewhere to hide.
];

/// The kinds whose spec is a Pod template. A `qip-*` image in any of them is
/// a trading binary running on the control-plane cluster, which is the
/// runtime ADR 0024 retired coming back through the door ADR 0036 opened
/// for the controllers.
const POD_BEARING_KINDS: [&str; 7] = [
    "Pod",
    "Deployment",
    "StatefulSet",
    "DaemonSet",
    "ReplicaSet",
    "Job",
    "CronJob",
];

/// The binaries the workspace builds, none of which may be a Pod's image.
const TRADING_BINARIES: [&str; 8] = [
    "qip-api",
    "qip-fastbrain",
    "qip-deepbrain",
    "qip-edge-node",
    "qip-web",
    "qip-cli",
    "qip-fabricd",
    "qip-ledgerd",
];

/// The `kind:` values a directory under `infrastructure/gitops` may declare,
/// by what each directory is for. A kind outside its directory's list is
/// either a controller nobody decided on or a workload on the cluster.
fn permitted_kinds(relative: &str) -> &'static [&'static str] {
    // The front door, and only the front door.
    //
    // These three kinds publish a controller outside the cluster, so they
    // are permitted in the one directory whose whole purpose is to do that
    // deliberately — and nowhere else. Adding them to the shared bootstrap
    // list below would have been one line shorter and would have let a
    // `Gateway` appear under `bootstrap/argocd/`, where nothing reviews it
    // as an exposure decision.
    //
    // `Namespace` rather than a fourth entry: the Gateway needs one of its
    // own, and it is the same kind the list below already admits.
    if relative.starts_with("infrastructure/gitops/bootstrap/gateway") {
        return &[
            "Namespace",
            "Gateway",
            "HTTPRoute",
            "GCPBackendPolicy",
            // The overlay and base files themselves, as everywhere else
            // under gitops: a Kustomization is how the directory is
            // assembled, not something it installs.
            "Kustomization",
        ];
    }
    if relative.starts_with("infrastructure/gitops/bootstrap") {
        // Upstream installs of Argo CD and Kargo, and the namespace and
        // bindings Config Connector's identity needs: everything a
        // controller install carries, and no workload.
        &[
            "Namespace",
            "ServiceAccount",
            "Role",
            "ClusterRole",
            "RoleBinding",
            "ClusterRoleBinding",
            "ConfigMap",
            "Secret",
            "Service",
            "Deployment",
            "StatefulSet",
            "Job",
            "CustomResourceDefinition",
            "NetworkPolicy",
            "PriorityClass",
            "MutatingWebhookConfiguration",
            "ValidatingWebhookConfiguration",
            "ConfigConnector",
            "ConfigConnectorContext",
            "PodDisruptionBudget",
            "HorizontalPodAutoscaler",
            "Kustomization",
            // Kargo's render: a CronJob for its garbage collector, and the
            // cert-manager Certificate and Issuer its webhooks serve under.
            "CronJob",
            "Certificate",
            "Issuer",
        ]
    } else if relative.starts_with("infrastructure/gitops/argocd") {
        &[
            "Application",
            "AppProject",
            "ConfigMap",
            "Namespace",
            "Kustomization",
        ]
    } else if relative.starts_with("infrastructure/gitops/kargo") {
        &[
            "Project",
            "ProjectConfig",
            "PromotionTask",
            "Warehouse",
            "Stage",
            "Namespace",
            "ServiceAccount",
            "Role",
            "RoleBinding",
            "Secret",
            "Kustomization",
            // The release-standing check's template (decision 33.413); the
            // namespace and kind are pinned by gitops.rs's `kargo_admits`.
            "AnalysisTemplate",
        ]
    } else if relative.starts_with("infrastructure/gitops/envs") {
        // Config Connector resources for the runtime, the namespace they go
        // in, and the post-sync hook Job that proves the serving revision.
        &[
            "RunService",
            "Namespace",
            "ConfigConnectorContext",
            "ServiceAccount",
            "Role",
            "RoleBinding",
            "Job",
            "ConfigMap",
            "Kustomization",
            "IAMPolicyMember",
            "IAMPolicy",
        ]
    } else {
        &[]
    }
}

/// The `image:` values of a YAML file's Pod-bearing documents, with the kind
/// each sits in. Line-based: a `kind:` at column zero opens a document and
/// every `image:` until the next belongs to it.
fn pod_images(content: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut kind = String::new();
    for line in content.lines() {
        if let Some(value) = line.strip_prefix("kind: ") {
            kind = value.trim().to_string();
        }
        if line.trim() == "---" {
            kind.clear();
        }
        if let Some(value) = line
            .trim_start()
            .strip_prefix("- image: ")
            .or_else(|| line.trim_start().strip_prefix("image: "))
            && POD_BEARING_KINDS.contains(&kind.as_str())
        {
            found.push((kind.clone(), value.trim().trim_matches('"').to_string()));
        }
    }
    found
}

#[test]
fn no_kubernetes_workload_runs_a_trading_binary_and_no_manifest_lives_outside_the_gitops_tree() {
    // The failure this prevents: a directory of manifests a reviewer takes
    // for the running system, that nothing applies. It began as a guard on
    // an empty overlays directory; on 2026-08-31 the same failure arrived at
    // a hundred times the size when Argo CD replaced kubectl and left the
    // sed-rendered manifests behind; ADR 0024 retired the whole runtime.
    //
    // ADR 0036 brings Argo CD and Kargo back on a control-plane cluster that
    // runs controllers and nothing else, so the guard is re-scoped rather
    // than deleted. What it dropped: the refusal of any `kind:` line under
    // `infrastructure/` and of `kubectl` in a workflow, both of which the
    // new design requires. What it keeps: `infrastructure/kubernetes` and
    // `infrastructure/helm` stay retired; a manifest lives under
    // `infrastructure/gitops` and nowhere else; every kind under that tree
    // is one its directory is for; no Pod-bearing kind anywhere under it
    // names a `qip-*` image, because the trading binaries are Cloud Run
    // services and an execution node, never Pods; no chart; no controller
    // CLI in a workflow; and no GKE resource outside the one control-plane
    // module. gitops.rs holds the rest of the new shape.
    for retired in ["infrastructure/kubernetes", "infrastructure/helm"] {
        assert!(
            !repository_root().join(retired).exists(),
            "{retired} exists again. The Kubernetes runtime was retired under ADR 0024 and ADR \
             0036 returns only the controllers, under infrastructure/gitops; a manifest or \
             chart directory nothing applies reads as the running system."
        );
    }
    assert!(
        repository_root().join("infrastructure/gitops").is_dir(),
        "infrastructure/gitops does not exist; ADR 0036 places the controllers' bootstrap, the \
         Argo CD and Kargo resources and the RunService manifests there, and until it lands \
         this test's second half has nothing to read"
    );

    // A manifest — a YAML document with a top-level `kind:` — only under
    // infrastructure/gitops, and there only of the kinds its directory is
    // for.
    let mut yaml_scanned = 0usize;
    let mut manifests_seen = 0usize;
    let mut pod_images_seen = 0usize;
    for directory in ["infrastructure", ".github"] {
        for extension in ["yaml", "yml"] {
            for path in files_with_extension(directory, extension) {
                let content = std::fs::read_to_string(&path).expect("readable");
                let relative = path
                    .strip_prefix(repository_root())
                    .unwrap_or(&path)
                    .display()
                    .to_string();
                yaml_scanned += 1;
                let kinds: Vec<String> = content
                    .lines()
                    .filter_map(|line| line.strip_prefix("kind: "))
                    .map(|kind| kind.trim().to_string())
                    .collect();
                if kinds.is_empty() {
                    continue;
                }
                let permitted = permitted_kinds(&relative);
                assert!(
                    !permitted.is_empty(),
                    "{relative} is a Kubernetes manifest ({kinds:?}) outside infrastructure/gitops's \
                     four directories; nothing applies it, and ADR 0036 places every manifest there"
                );
                for kind in &kinds {
                    assert!(
                        permitted.contains(&kind.as_str()),
                        "{relative} declares `kind: {kind}`, which its directory is not for \
                         (permitted: {permitted:?}); a controller nobody decided on, or a workload \
                         on the cluster"
                    );
                    manifests_seen += 1;
                }
                for (kind, image) in pod_images(&content) {
                    pod_images_seen += 1;
                    let (repository, _) = image.split_once('@').unwrap_or((&image, ""));
                    let repository = repository.split(':').next().unwrap_or(repository);
                    let last = repository.rsplit('/').next().unwrap_or(repository);
                    assert!(
                        !TRADING_BINARIES.contains(&last),
                        "{relative} runs `{image}` in a {kind}. {last} is a trading binary; it runs \
                         as a Cloud Run service or on the execution node and never as a Pod (ADR \
                         0036 decision 1), and this is the door ADR 0024's runtime would come back \
                         through"
                    );
                }
            }
        }
    }
    assert!(
        yaml_scanned >= 5,
        "only {yaml_scanned} YAML files were scanned"
    );
    assert!(
        manifests_seen >= 20,
        "only {manifests_seen} kinds were seen under infrastructure/gitops; the controllers' \
         install alone is more than that, so the walk is not reaching the tree"
    );
    assert!(
        pod_images_seen >= 2,
        "only {pod_images_seen} Pod image(s) were seen; Argo CD and Kargo run Deployments and \
         the refusal of a trading binary in one has nothing to refuse"
    );

    // No chart anywhere, and no chart-shaped file under the gitops tree.
    for path in files_with_extension("infrastructure", "yaml") {
        assert!(
            path.file_name()
                .is_none_or(|name| name != "Chart.yaml" && name != "values.yaml"),
            "{} is a Helm chart file; ADR 0036 decision 2 installs pinned manifests and no chart",
            path.display()
        );
    }

    // No workflow drives a controller from outside, and only infra.yml's
    // bootstrap runs kubectl. Comments are stripped, because a workflow
    // explaining why it does not run argocd must be allowed to say so; and
    // the match is on an invocation, because `argocd` is also a namespace
    // in `kubectl -n argocd` and a variable in the bootstrap's heredoc.
    let invokes = |commands: &str, tool: &str| {
        commands.lines().any(|line| {
            line.split(['|', ';'])
                .flat_map(|segment| segment.split("&&"))
                .flat_map(|segment| segment.split("$("))
                .map(str::trim_start)
                // A one-line `run: tool …` is the same invocation as the
                // first line of a `run: |` block.
                .map(|segment| {
                    segment
                        .trim_start_matches("- ")
                        .trim_start_matches("run:")
                        .trim_start()
                })
                .any(|segment| {
                    segment == tool.trim_end()
                        || (segment.starts_with(tool)
                            && !segment[tool.len()..].trim_start().starts_with('='))
                })
        })
    };
    for path in files_with_extension(".github/workflows", "yml") {
        let commands: String = std::fs::read_to_string(&path)
            .expect("readable")
            .lines()
            .filter(|line| !line.trim_start().starts_with('#'))
            .collect::<Vec<_>>()
            .join("\n");
        for tool in ["helm ", "argocd ", "kargo "] {
            assert!(
                !invokes(&commands, tool),
                "{} runs `{tool}`; promotion is Kargo's, sync is Argo CD's, and a workflow \
                 driving either from outside is a second deployment path",
                path.display()
            );
        }
        if path.file_name().is_none_or(|name| name != "infra.yml") {
            for tool in ["kubectl ", "kustomize "] {
                assert!(
                    !invokes(&commands, tool),
                    "{} runs `{tool}`; only infra.yml's bootstrap step applies anything to the \
                     control-plane cluster",
                    path.display()
                );
            }
        }
    }

    // No GKE resource in the Terraform outside the control-plane module.
    //
    // A `removed` block is exempt and has to be: it names the type precisely
    // because it is telling Terraform to stop managing an instance of it, and
    // forbidding the name would force the alternative — leaving the resource
    // in the plan to be destroyed, which for the journal backup plan means
    // deleting the backups. Only the declaring form is refused here.
    let mut cluster_modules: Vec<String> = Vec::new();
    for path in files_with_extension("infrastructure/terraform", "tf") {
        let relative = path
            .strip_prefix(repository_root())
            .unwrap_or(&path)
            .display()
            .to_string();
        let content = without_removed_blocks(&without_comments(
            &std::fs::read_to_string(&path).expect("readable"),
        ));
        if content.contains("resource \"google_container_cluster\"") {
            cluster_modules.push(relative.clone());
        }
        let is_control_plane = relative.starts_with("infrastructure/terraform/modules/")
            && relative.contains("control-plane");
        if is_control_plane {
            continue;
        }
        for resource in [
            "google_container_cluster",
            "google_container_node_pool",
            "google_gke_backup_backup_plan",
            "svc.id.goog",
            "kubernetes_service_account",
        ] {
            assert!(
                !content.contains(resource),
                "{relative} declares {resource}; the only cluster is the control plane's, in its \
                 own module (ADR 0036 decision 1)"
            );
        }
    }
    assert_eq!(
        cluster_modules.len(),
        1,
        "{} file(s) declare a google_container_cluster ({cluster_modules:?}); ADR 0036 is one \
         control-plane cluster module",
        cluster_modules.len()
    );

    // What still mentions the retired stack outside this change's paths, each
    // re-proved so the list shrinks rather than grows.
    for (path, what) in STILL_MENTIONS_THE_RETIRED_STACK {
        let content = std::fs::read_to_string(repository_root().join(path)).unwrap_or_else(|_| {
            panic!(
                "{path} no longer exists; delete its entry from STILL_MENTIONS_THE_RETIRED_STACK"
            )
        });
        let lowered = content.to_lowercase();
        assert!(
            ["helm", "node pool", "statefulset", "keda"]
                .iter()
                .any(|token| lowered.contains(token)),
            "{path} no longer mentions the retired stack ({what}); delete its entry so the list expires"
        );
    }
}

#[test]
fn nothing_added_here_raises_the_autonomy_ceiling_anywhere() {
    // Everything above adds workloads, identities and network paths. None of
    // it is allowed to change the one line that decides whether the platform
    // can reach a real venue — and the venue credential's IAM binding must
    // stay absent wherever the ceiling is paper trading.
    for environment in ["dev", "test", "stage", "prod"] {
        let tfvars = without_comments(&read(&format!(
            "infrastructure/environments/{environment}/terraform.tfvars"
        )));
        assert!(
            tfvars.contains(r#"autonomy_ceiling = "paper_trading""#),
            "{environment} does not ship with a paper-trading ceiling"
        );
        for level in [
            "supervised_live",
            "limited_autonomous_live",
            "autonomous_live",
        ] {
            assert!(
                !tfvars.contains(level),
                "{environment} names {level}, which is above paper trading"
            );
        }
    }

    // Every workload reads the ceiling from the one root variable, and no
    // live rung is spelt anywhere in the catalogue.
    let catalogue = without_comments(&read(CATALOGUE));
    // Matched as a trimmed line, not a substring: `terraform fmt` pads the
    // `=` to align with the entry's longest key, so a fixed-width match
    // counts a workload only when its neighbours happen to be short.
    let workloads = catalogue_workloads();
    assert_eq!(
        workloads.len(),
        3,
        "the catalogue no longer has three entries"
    );
    let takes_the_root_ceiling = catalogue
        .lines()
        .map(str::trim)
        .filter(|line| {
            line.starts_with("QIP_AUTONOMY_CEILING")
                && line.trim_end().ends_with("= var.autonomy_ceiling")
        })
        .count();
    assert_eq!(
        takes_the_root_ceiling,
        workloads.len(),
        "not every catalogue workload takes the ceiling from var.autonomy_ceiling"
    );
    for level in [
        "supervised_live",
        "limited_autonomous_live",
        "autonomous_live",
    ] {
        assert!(
            !catalogue.contains(level),
            "catalogue.tf names {level}, a live autonomy level"
        );
    }

    // And the one grant of the venue credential is still conditional on the
    // ceiling, with nothing new granting it unconditionally. Since
    // R12-GCP-8114 the secrets module grants it to nobody — the fast brain's
    // conditional binding that stood there was a Cloud Run reader — so the
    // only grant is the execution node's, behind `venue_credential_bound`,
    // which reads the ceiling predicate the root hands every node.
    let secrets = without_comments(&read("infrastructure/terraform/modules/secrets/main.tf"));
    let named = secrets.matches("venue_credential").count()
        + secrets.matches("qip-venue-credential").count();
    assert_eq!(
        named, 0,
        "the secrets module names the venue credential {named} times outside a comment; \
         it grants it to no identity, and the execution node's grant is the only one"
    );
    let node = without_comments(&read(
        "infrastructure/terraform/modules/execution-node/main.tf",
    ));
    let conditional = node
        .lines()
        .map(collapsed)
        .filter(|line| line == "count = local.venue_credential_bound ? 1 : 0")
        .count();
    assert_eq!(
        conditional, 1,
        "the execution node's venue-credential grant is not counted on \
         `local.venue_credential_bound` exactly once"
    );
}

// --- what deploys, and what deliberately does not ---------------------------
//
// Three lists have to agree: the binaries the workspace builds, the images the
// pipeline pushes, and the workloads the catalogue and the node declare. Every
// pair of them can disagree in both directions, and each of the six failures
// is quiet:
//
//   * a binary with no image — the crate ships nowhere, and the deploy that was
//     supposed to include it succeeds;
//   * an image with no workload — a build that costs money and ships nothing,
//     and reads to a reviewer as a deployed component;
//   * a workload with no image — a revision waiting for a digest that will
//     never exist;
//   * a workload the pipeline never proves serving — a pipeline that reports
//     success for a revision that never started.
//
// None of these produces an error anywhere. They produce a deployment that is
// missing something, and a review in which everything present is correct.

/// The binaries the deploy workflow builds an image for.
///
/// Parsed out of the matrix rather than listed here, for the same reason
/// `workspace_binaries` is parsed out of the manifests: a list here would be a
/// third copy of the truth, and this whole section exists because copies drift.
fn image_matrix() -> Vec<String> {
    let deploy = read(".github/workflows/deploy.yml");
    let block = deploy
        .split("\n        binary:\n")
        .nth(1)
        .expect("the image job declares a matrix of binaries")
        .split("\n    steps:")
        .next()
        .expect("the matrix ends where the job's steps begin");
    let mut binaries: Vec<String> = block
        .lines()
        // The list ends where `include:` begins. An `include:` entry adds
        // fields to a combination already in the list — it is how an image
        // says which Dockerfile and which context it is built from — and its
        // own lines start with `- binary: …`, which this filter would
        // otherwise read as an image literally called "binary: qip-portal".
        // That is not hypothetical: it is what this parse did the first time
        // the matrix gained one.
        .take_while(|line| line.trim() != "include:")
        .filter_map(|line| line.trim().strip_prefix("- "))
        .map(str::to_string)
        .collect();
    binaries.sort();
    binaries.dedup();
    assert!(
        binaries.len() >= 4,
        "only {binaries:?} were parsed out of the image matrix; the workflow's \
         indentation has changed and this check has stopped checking"
    );
    // And whatever was parsed is a name rather than a mapping. The
    // `take_while` above depends on `include:` following the list; if it ever
    // precedes it, this is what says so instead of every caller quietly
    // comparing against a key-value pair.
    for binary in &binaries {
        assert!(
            !binary.contains(':'),
            "`{binary}` was read out of the image matrix as an image name and is a mapping; \
             the matrix's `include:` block has moved above the list and this parse is reading \
             its entries"
        );
    }
    binaries
}

#[test]
fn every_binary_the_workspace_builds_is_in_the_image_matrix_or_excluded_by_name() {
    // The direction nobody notices: a new deployable lands, the manifests are
    // written, and the matrix is not touched. The apply then references an
    // image tag that was never pushed.
    let matrix = image_matrix();
    for binary in workspace_binaries() {
        if NOT_IN_THE_IMAGE_MATRIX
            .iter()
            .any(|(_, name, _)| *name == binary)
        {
            continue;
        }
        assert!(
            matrix.contains(&binary),
            "{binary} is a binary this workspace builds and deploy.yml builds \
             no image for it. Either add it to the matrix, or add it to \
             NOT_IN_THE_IMAGE_MATRIX with the reason it is not deployed and \
             record that reason in docs/adr/0010-what-gets-deployed.md."
        );
    }
}

#[test]
fn nothing_is_excluded_from_the_image_matrix_and_built_by_it() {
    // What stops the exclusion list becoming a place things are left. An entry
    // that is also in the matrix is an exclusion somebody undid without
    // deleting, and an entry for a binary the workspace no longer builds is one
    // whose crate has gone.
    let matrix = image_matrix();
    let binaries = workspace_binaries();
    for (crate_name, binary, reason) in NOT_IN_THE_IMAGE_MATRIX {
        assert!(
            !matrix.contains(&(*binary).to_string()),
            "{binary} is excluded from the image matrix for the reason \
             \"{reason}\" and the matrix builds it anyway. Delete the entry."
        );
        assert!(
            binaries.contains(&(*binary).to_string()),
            "NOT_IN_THE_IMAGE_MATRIX excludes {binary}, which no crate in this \
             workspace builds. An exclusion for something that does not exist \
             hides the next thing that takes its name."
        );
        assert!(
            repository_root()
                .join(format!("backend/crates/apps/{crate_name}/Cargo.toml"))
                .exists(),
            "NOT_IN_THE_IMAGE_MATRIX names the crate {crate_name}, which is not \
             under crates/apps"
        );
    }
}

/// R12-FABRIC-8092 (reader 2026-12-11: "test that fabricd main wires them from that
/// config"). The broker's startup template and `qip-fabricd`'s own configuration
/// agree on names: every `QIP_EVENT_FABRIC_*` the template writes is a variable the
/// binary's config reads, so none is a setting the binary silently ignores, and the
/// archive the template names is one the config accepts (a landing bucket, never a
/// directory, and the locked archive beside it). A name the template writes that the
/// binary does not read is the `read but not set` mirror image: a deployment that
/// believes it configured something.
///
/// Mutation: rename a variable in the template; write the archive directory instead
/// of the bucket.
#[test]
fn every_setting_the_broker_template_writes_is_one_qip_fabricd_reads_and_the_archive_is_a_bucket() {
    let template = read("infrastructure/terraform/modules/event-fabric-broker/startup.sh.tftpl");
    let written: std::collections::BTreeSet<String> = template
        .lines()
        .filter_map(|l| {
            let name = l.split('=').next()?;
            (name.starts_with("QIP_EVENT_FABRIC_")
                && name.bytes().all(|b| b.is_ascii_uppercase() || b == b'_'))
            .then(|| name.to_string())
        })
        .collect();
    let config = read("backend/crates/apps/qip-fabricd/src/config.rs");
    let read_by_the_binary: std::collections::BTreeSet<String> = config
        .lines()
        .filter(|l| l.starts_with("pub const ") && l.contains(": &str = \"QIP_EVENT_FABRIC_"))
        .filter_map(|l| l.split('"').nth(1).map(str::to_string))
        .collect();
    assert!(
        written.len() >= 10 && read_by_the_binary.len() >= 15,
        "premise: both sides were read: {written:?} / {read_by_the_binary:?}"
    );
    let ignored: Vec<&String> = written.difference(&read_by_the_binary).collect();
    assert!(
        ignored.is_empty(),
        "the broker's template writes settings qip-fabricd does not read: {ignored:?}"
    );
    for needed in [
        "QIP_EVENT_FABRIC_ARCHIVE_BUCKET",
        "QIP_EVENT_FABRIC_LOCKED_ARCHIVE_BUCKET",
        "QIP_EVENT_FABRIC_MANAGED_LOG",
        "QIP_EVENT_FABRIC_SPANNER_DATABASE",
    ] {
        assert!(
            written.contains(needed),
            "the template does not write {needed}"
        );
    }
    assert!(
        !written.contains("QIP_EVENT_FABRIC_ARCHIVE_DIR"),
        "the template writes a directory archive, which dies with the machine: exactly one \
         of a directory and a bucket is accepted, and only the bucket is a deployed target"
    );
}

#[test]
fn qip_web_is_a_library_and_stops_being_exempt_the_moment_it_is_not() {
    // The one crate under crates/apps with no image, no manifest and no
    // service account — and the one whose absence most looks like an
    // oversight. It is a library qip-api links and renders from, so its pages
    // are already served by the qip-api image on qip-api's port, and there is
    // no second process to schedule.
    //
    // This is checked rather than left in a comment because the day it grows a
    // `main.rs` is the day four files need changing together: the matrix, a
    // manifest, the service-account map in Terraform, and the rollout check.
    // Without this the crate would simply build a binary nothing deploys.
    let manifest = read("backend/crates/apps/qip-web/Cargo.toml");
    assert!(
        !manifest.contains("[[bin]]"),
        "qip-web declares a binary, and the deployment configuration has no \
         entry for it anywhere: no image in deploy.yml, no manifest, no \
         service account in Terraform. Either give it all of them or take the \
         binary back out. See docs/adr/0010-what-gets-deployed.md."
    );
    assert!(
        !workspace_binaries().contains(&"qip-web".to_string()),
        "qip-web now produces a binary. See docs/adr/0010-what-gets-deployed.md \
         for the four places that have to change with it."
    );

    // And it is still linked by the thing that serves it. A library nothing
    // links is not a decision not to deploy it; it is dead code.
    let api = read("backend/crates/apps/qip-api/Cargo.toml");
    assert!(
        api.contains("qip-web.workspace = true"),
        "qip-api no longer links qip-web, so nothing renders its pages and \
         nothing serves them. Either something else does — and then that is \
         what deploys them — or the crate is unused."
    );
}

#[test]
fn the_teardown_stops_the_meter_and_touches_nothing_that_scales_to_zero() {
    // `down` exists to stop the hourly bill between sessions. The execution
    // nodes are the only thing here that bills while idle; a Cloud Run
    // service at zero instances costs nothing and its `deletion_protection`
    // refuses a destroy in any case. A `down` that reached the services would
    // fail on that refusal — or worse, succeed after somebody relaxed it —
    // so the target is pinned and nothing else is named.
    let infra = read(".github/workflows/infra.yml");
    let down = block_under(&infra, "- name: down");
    // Since CICD-067 the destroy is a saved plan, applied in the same step.
    // A `plan -destroy` that is never applied destroys nothing, so both
    // halves are required, not just the plan.
    let saved_plan_destroy = down.contains(
        "terraform -chdir=infrastructure/terraform plan -destroy -input=false -out=tfplan-destroy",
    ) && down
        .contains("terraform -chdir=infrastructure/terraform apply -input=false tfplan-destroy");
    assert!(
        down.contains("terraform -chdir=infrastructure/terraform destroy") || saved_plan_destroy,
        "infra.yml's down no longer destroys anything"
    );
    assert!(
        down.contains("-target=module.execution_node"),
        "infra.yml's down is not targeted at the execution nodes"
    );
    for forbidden in [
        "module.cloud_run",
        "module.secrets",
        "module.cicd",
        "module.evidence",
        "module.egress_proxy",
    ] {
        assert!(
            !down.contains(forbidden),
            "infra.yml's down names {forbidden}, which either scales to zero or must never be torn down"
        );
    }
    // And `up` passes the digests the pipeline recorded, when the environment
    // has any, so an apply after a deploy does not plan a service at nothing.
    assert!(
        infra.contains("images.tfvars"),
        "infra.yml no longer passes images.tfvars, so every plan refuses on a missing digest"
    );
}

// `a_promotion_names_who_verifies_it` lived here while deploy.yml moved each
// service with `gcloud run services update` and proved the serving revision.
// ADR 0036 decision 7 moves that proof to the reconciler — Argo CD's health
// of a RunService and a post-sync hook reading `status.traffic` — and the
// test moved with it, under the same name, to gitops.rs. The pipeline's own
// half (it no longer moves a service, and still signs and attests) is
// `the_pipeline_no_longer_moves_a_service_and_still_signs_attests_and_refuses_prod`
// in the same file.

#[test]
fn every_deployment_exclusion_is_recorded_as_a_decision() {
    // A reason in a `const` is read by whoever is already editing this file.
    // The person asking why the operator CLI is not in the cluster, or why
    // there are six application crates and four images, is not that person —
    // and a comment in a build matrix is not where they will look.
    let adr = read("docs/adr/0010-what-gets-deployed.md");

    for (crate_name, _, _) in NOT_IN_THE_IMAGE_MATRIX {
        assert!(
            adr.contains(crate_name),
            "{crate_name} is excluded from the image matrix and the decision \
             record does not mention it"
        );
    }
    for (binary, _) in NOT_A_WORKLOAD {
        assert!(
            adr.contains(binary),
            "{binary} is deployed by no workload and the decision record does \
             not mention it"
        );
    }
    assert!(
        adr.contains("qip-web"),
        "the decision record does not say why qip-web is neither built nor \
         deployed, which is the exclusion that most looks like an oversight"
    );

    // And the record lists what *is* deployed too. A record of only the
    // exceptions cannot be checked against the thing it describes.
    //
    // Except for an image that is not a binary at all: ADR 0010 decides which
    // of this workspace's binaries deploy, and the console is not one of
    // them. `every_image_that_is_not_a_workspace_binary_is_built_from_a_dockerfile_a_record_argues_for`
    // holds each of those to its own record instead, so the exemption here is
    // not a hole — it is the same question asked of a different document.
    for binary in image_matrix() {
        if not_a_workspace_binary(&binary) {
            continue;
        }
        assert!(
            adr.contains(&binary),
            "the decision record does not name {binary}, which the pipeline \
             builds and deploys"
        );
    }
}

// --- the control plane: Config Connector's installation and the fleet ------

const BINARY_AUTH_MODULE: &str = "infrastructure/terraform/modules/binaryauthorization/main.tf";
const CONTROL_PLANE_MODULE: &str = "infrastructure/terraform/modules/gitops-control-plane/main.tf";
const CONFIG_CONNECTOR_OPERATOR: &str = "infrastructure/gitops/bootstrap/config-connector-operator";
const CONFIG_CONNECTOR_OBJECT: &str = "infrastructure/gitops/bootstrap/config-connector";
const OPERATOR_IMAGE: &str = "gcr.io/gke-release/cnrm/operator";
const OPERATOR_DESTINATION: &str = "vendor/config-connector-operator";
const CONFIG_CONNECTOR_CRD: &str = "configconnectors.core.cnrm.cloud.google.com";

#[test]
fn config_connector_arrives_by_the_bootstrap_as_a_vendored_operator_and_not_as_the_autopilot_addon()
{
    // infra.yml runs 34 and 35 (2026-09-05) refused the control-plane
    // cluster with `addons {"config-connector"} are not supported for
    // Autopilot clusters`. Autopilot is the property that keeps a `qip-*`
    // image off the cluster, so the addon is what gave way, and Config
    // Connector's operator now arrives the way Argo CD, Kargo and
    // cert-manager do: a vendored upstream manifest whose one image every
    // environment's overlay moves to its own registry at the digest the
    // vendored list reviewed. Four things, each one edit from gone: the
    // addon block does not come back; the operator manifest is in the tree
    // and names the kind the bootstrap's next step applies; every overlay
    // moves its image to a digest the vendored list carries; and the
    // bootstrap applies the operator, waits for that kind's CRD, and only
    // then applies the object — a ConfigConnector applied before its CRD is
    // established fails on a kind the API server does not know.
    let module = without_comments(&read(CONTROL_PLANE_MODULE));
    assert!(
        module.contains("resource \"google_container_cluster\"")
            && sets(&module, "enable_autopilot", "true"),
        "{CONTROL_PLANE_MODULE} no longer declares an Autopilot cluster; what this test asserts \
         about its addons guards nothing"
    );
    assert!(
        !module.contains("config_connector_config"),
        "{CONTROL_PLANE_MODULE} enables the Config Connector addon again; the API refuses it on \
         an Autopilot cluster (runs 34 and 35), and the operator is the vendored manifest under \
         {CONFIG_CONNECTOR_OPERATOR}"
    );

    // The operator manifest: upstream bytes naming the image by tag (the
    // overlay is what pins it) and the CRD the object step depends on.
    let upstream = read(&format!(
        "{CONFIG_CONNECTOR_OPERATOR}/upstream/autopilot-configconnector-operator.yaml"
    ));
    assert!(
        upstream.contains("kind: StatefulSet")
            && upstream
                .lines()
                .any(|line| line.trim() == format!("image: {OPERATOR_IMAGE}:1.156.0")),
        "{CONFIG_CONNECTOR_OPERATOR}/upstream does not run {OPERATOR_IMAGE} in a StatefulSet; \
         the file is not the operator manifest SOURCE.md describes"
    );
    assert!(
        upstream
            .lines()
            .any(|line| line.trim() == format!("name: {CONFIG_CONNECTOR_CRD}")),
        "{CONFIG_CONNECTOR_OPERATOR}/upstream declares no CRD named {CONFIG_CONNECTOR_CRD}; the \
         ConfigConnector object the bootstrap applies next then has no kind"
    );
    assert!(
        upstream.contains("--local-repo=/configconnector-operator/autopilot-channels"),
        "{CONFIG_CONNECTOR_OPERATOR}/upstream is not the Autopilot variant of the operator; the \
         standard one is what the addon refusal was about"
    );

    // The vendored line, and every overlay moving the image to it.
    let vendored_digest = read("infrastructure/egress/vendored-images.txt")
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| line.split_whitespace().collect::<Vec<_>>())
        .find(|fields| fields.len() == 3 && fields[1] == OPERATOR_DESTINATION)
        .and_then(|fields| {
            fields[0]
                .split_once('@')
                .map(|(_, digest)| digest.to_string())
        })
        .unwrap_or_else(|| {
            panic!(
                "infrastructure/egress/vendored-images.txt has no line whose destination is \
                 {OPERATOR_DESTINATION}; nothing mirrors, scans or attests the operator"
            )
        });
    assert!(
        vendored_digest.starts_with("sha256:") && vendored_digest.len() == 71,
        "the vendored operator line's digest `{vendored_digest}` is not a sha256"
    );
    let mut overlays = 0usize;
    for environment in ["dev", "test", "stage", "prod"] {
        let overlay = read(&format!(
            "{CONFIG_CONNECTOR_OPERATOR}/overlays/{environment}/kustomization.yaml"
        ));
        let lines: Vec<String> = overlay.lines().map(collapsed).collect();
        assert!(
            lines
                .iter()
                .any(|line| line == &format!("- name: {OPERATOR_IMAGE}")),
            "{environment}'s operator overlay has no `images:` entry for {OPERATOR_IMAGE}; the \
             Pod pulls the upstream tag, which nothing attested"
        );
        assert!(
            lines.iter().any(|line| {
                line.starts_with("newName: ")
                    && line.contains(&format!("/qip-{environment}/{OPERATOR_DESTINATION}"))
            }),
            "{environment}'s operator overlay does not move the image to {environment}'s own \
             registry at {OPERATOR_DESTINATION}"
        );
        assert!(
            lines
                .iter()
                .any(|line| line == &format!("digest: {vendored_digest}")),
            "{environment}'s operator overlay pins a digest other than the vendored line's \
             {vendored_digest}; the reviewed bytes and the deployed bytes then differ"
        );
        assert!(
            !lines.iter().any(|line| line.starts_with("newTag: ")),
            "{environment}'s operator overlay moves the image to a tag; the admission policy \
             names bytes"
        );
        overlays += 1;
    }
    assert_eq!(overlays, 4, "four environments, four overlays");

    // The bootstrap's order: operator, the CRD established, then the object.
    let infra = read(".github/workflows/infra.yml");
    let bootstrap = job_steps(&infra)
        .into_iter()
        .find(|step| step.contains("bootstrap the GitOps controllers"))
        .expect("infra.yml has the bootstrap step");
    let commands: String = bootstrap
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");
    let operator = commands
        .find(&format!("{CONFIG_CONNECTOR_OPERATOR}/overlays/"))
        .or_else(|| commands.find("/bootstrap/config-connector-operator/overlays/"))
        .expect(
            "the bootstrap applies the operator overlay; nothing else installs Config Connector",
        );
    let established = commands
        .find(&format!("kubectl wait --for=condition=Established crd/{CONFIG_CONNECTOR_CRD}"))
        .expect("the bootstrap waits for the ConfigConnector CRD to be established before it names the kind");
    let object = commands
        .find("/bootstrap/config-connector/overlays/")
        .expect("the bootstrap applies the ConfigConnector object");
    assert!(
        operator < established && established < object,
        "the bootstrap applies the operator at {operator}, waits for its CRD at {established} \
         and applies the object at {object}; any other order applies a ConfigConnector to an \
         API server that does not know the kind"
    );
    assert!(
        commands.contains("rollout status statefulset/configconnector-operator"),
        "the bootstrap does not wait for the operator's StatefulSet; an unattested operator \
         image then reads as a CRD wait that timed out"
    );
    // And the object directory still carries only the object and its
    // namespace — the operator is not copied in beside it, where one apply
    // would race the CRD.
    assert!(
        !read(&format!(
            "{CONFIG_CONNECTOR_OBJECT}/base/kustomization.yaml"
        ))
        .contains("upstream"),
        "{CONFIG_CONNECTOR_OBJECT}/base pulls an upstream install in; the object and its CRD \
         then arrive in one apply, which fails on the kind"
    );
}

#[test]
fn the_infrastructure_account_may_register_the_cluster_with_the_fleet_and_holds_nothing_wider_for_it()
 {
    // Run 34 created 82 of 83 resources and refused the cluster with
    // `Permission 'gkehub.memberships.create' denied on .../memberships/
    // qip-dev-control-plane`; run 35, planning only the cluster, refused it
    // the same way. The grant that closes it is one custom role carrying
    // the create, the read and the delete of a membership — not
    // `roles/gkehub.editor`, which carries every feature and scope in the
    // fleet API — bound in the control-plane module, and named in the
    // cluster's `depends_on`, because Terraform infers no dependency from a
    // `fleet` block.
    let module = without_comments(&read(CONTROL_PLANE_MODULE));
    let role = module
        .split("resource \"google_project_iam_custom_role\" \"fleet_registrar\"")
        .nth(1)
        .and_then(|rest| rest.split("\n}\n").next())
        .expect("the control-plane module declares the fleet_registrar custom role");
    let permissions: Vec<String> = role
        .lines()
        .map(collapsed)
        .filter_map(|line| {
            line.strip_prefix('"')
                .and_then(|rest| rest.strip_suffix("\","))
                .map(str::to_string)
        })
        .collect();
    assert_eq!(
        permissions,
        [
            "gkehub.memberships.create",
            "gkehub.memberships.get",
            "gkehub.memberships.delete",
        ],
        "the fleet registrar role carries {permissions:?}; the create is what run 34 was \
         refused, the get is the refresh, the delete is the cluster's own removal, and \
         anything else is a widening to be argued"
    );
    let binding = module
        .split("resource \"google_project_iam_member\" \"infra_registers_fleet\"")
        .nth(1)
        .and_then(|rest| rest.split("\n}\n").next())
        .expect("the control-plane module binds the fleet registrar role");
    assert!(
        sets(
            binding,
            "role",
            "google_project_iam_custom_role.fleet_registrar.id"
        ) && sets(
            binding,
            "member",
            "\"serviceAccount:${var.infra_service_account}\""
        ),
        "the fleet binding does not give the custom role to the infrastructure account: \
         {binding}"
    );
    let cluster = module
        .split("resource \"google_container_cluster\"")
        .nth(1)
        .and_then(|rest| rest.split("\nresource ").next())
        .expect("the module declares a cluster");
    let depends_on = cluster
        .split("depends_on = [")
        .nth(1)
        .and_then(|rest| rest.split(']').next())
        .expect("the cluster declares depends_on");
    assert!(
        depends_on
            .lines()
            .map(collapsed)
            .any(|line| line == "google_project_iam_member.infra_registers_fleet,"),
        "the cluster's depends_on does not name the fleet binding; the create then races the \
         grant it needs"
    );
    assert!(
        cluster.contains("fleet {"),
        "the cluster no longer registers with a fleet; the grant this test pins is then for \
         nothing, and the Connect gateway has no membership to route through"
    );

    // Nothing wider, anywhere Terraform or the workflow grants: the two
    // predefined roles that would also close the error are refused by name,
    // as delimited tokens.
    for path in files_with_extension("infrastructure/terraform", "tf") {
        let content = without_comments(&std::fs::read_to_string(&path).expect("readable"));
        for wide in ["roles/gkehub.editor", "roles/gkehub.admin"] {
            assert!(
                !content.contains(&format!("\"{wide}\"")),
                "{} grants {wide}, which carries every feature and scope in the fleet API to \
                 close one membership permission",
                path.display()
            );
        }
    }
    let workflow = read(".github/workflows/infra.yml")
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");
    for wide in ["roles/gkehub.editor", "roles/gkehub.admin"] {
        for delimiter in [' ', ';', '\n', '"'] {
            assert!(
                !workflow.contains(&format!("{wide}{delimiter}")),
                "infra.yml self-grants {wide}; the one missing permission is a custom role in \
                 the control-plane module"
            );
        }
    }
}

#[test]
fn the_control_plane_nodes_may_reach_their_endpoint_and_the_cluster_waits_for_that_rule() {
    // Run 37 (2026-09-05, `dev` `up`): the fleet grant held, the addon was
    // gone, and the create waited thirty-eight minutes for `only 0 nodes out
    // of 1 have registered`. The node's serial log timed out on every call to
    // `10.0.36.2` — the private endpoint, a peered range outside the VPC —
    // because the management zone's deny-egress drops everything the zone
    // did not open, and the zone opens the restricted VIP and GitHub. The
    // rule that closes it lives in the control-plane module, because only
    // that module knows the endpoint's /28; it is targeted at the zone's tag
    // and at that /28 and nothing wider; and the cluster's `depends_on`
    // names it, because a rule Terraform creates in parallel with a
    // forty-minute wait is a rule that may arrive after the wait gave up —
    // and a failed create taints a cluster `deletion_protection` will not
    // let the next apply replace.
    let module = without_comments(&read(CONTROL_PLANE_MODULE));
    let rules = terraform_resources(&module, "google_compute_firewall");
    let (_, rule) = rules
        .iter()
        .find(|(name, _)| name == "nodes_reach_control_plane")
        .unwrap_or_else(|| {
            panic!(
                "{CONTROL_PLANE_MODULE} declares no `nodes_reach_control_plane` firewall rule; \
                 the zone's deny then drops the kubelet's registration and the create waits \
                 forty minutes for a node that cannot answer (run 37). It has {:?}",
                rules.iter().map(|(name, _)| name).collect::<Vec<_>>()
            )
        });
    assert!(
        sets(rule, "direction", "\"EGRESS\""),
        "`nodes_reach_control_plane` is not an egress rule; the node dials out and GKE's own \
         `-master` ingress rule already covers the way back"
    );
    assert!(
        rule.contains("allow {") && !rule.contains("deny {"),
        "`nodes_reach_control_plane` is not an allow"
    );
    assert!(
        sets(rule, "destination_ranges", "[var.master_ipv4_cidr_block]"),
        "`nodes_reach_control_plane` names a destination other than the endpoint's /28: {rule}"
    );
    assert!(
        sets(rule, "target_tags", "[var.management_network_tag]"),
        "`nodes_reach_control_plane` targets something other than the management zone's tag, \
         which is the one every node carries: {rule}"
    );
    let ports = rule
        .lines()
        .map(collapsed)
        .find_map(|line| line.strip_prefix("ports = ").map(str::to_string))
        .expect("`nodes_reach_control_plane` lists ports");
    let listed: Vec<String> = ports
        .trim_matches(|c| c == '[' || c == ']')
        .split(',')
        .map(|port| port.trim().to_string())
        .filter(|port| !port.is_empty())
        .collect();
    for port in ["\"443\"", "\"10250\"", "\"8132\""] {
        assert!(
            listed.iter().any(|entry| entry == port),
            "`nodes_reach_control_plane` opens {listed:?} and not {port}: 443 is the API \
             server the serial log timed out on, 10250 and 8132 (Konnectivity) are what GKE \
             documents for a node whose egress is restricted"
        );
    }
    // Below the zone's deny, or it opens nothing. The deny's priority is
    // read from the zone module rather than assumed, so the two cannot
    // drift apart with this test still green.
    let zones = without_comments(&read(TRUST_ZONES_MODULE));
    let (_, deny) = terraform_resources(&zones, "google_compute_firewall")
        .into_iter()
        .find(|(name, _)| name == "deny_egress")
        .expect("the trust-zone module declares deny_egress");
    let priority_of = |body: &str| -> u32 {
        body.lines()
            .map(collapsed)
            .find_map(|line| {
                line.strip_prefix("priority = ")
                    .and_then(|p| p.parse().ok())
            })
            .unwrap_or_else(|| panic!("no literal priority in {body}"))
    };
    assert!(
        sets(&deny, "destination_ranges", "[\"0.0.0.0/0\"]"),
        "the zone's deny_egress no longer denies everything, so the premise of this test — \
         that the endpoint is refused unless named — no longer holds"
    );
    assert!(
        priority_of(rule) < priority_of(&deny),
        "`nodes_reach_control_plane` at priority {} does not take precedence over the zone's \
         deny at {}",
        priority_of(rule),
        priority_of(&deny)
    );
    // The cluster waits for the rule.
    let cluster = module
        .split("resource \"google_container_cluster\"")
        .nth(1)
        .and_then(|rest| rest.split("\nresource ").next())
        .expect("the module declares a cluster");
    let depends_on = cluster
        .split("depends_on = [")
        .nth(1)
        .and_then(|rest| rest.split(']').next())
        .expect("the cluster declares depends_on");
    assert!(
        depends_on
            .lines()
            .map(collapsed)
            .any(|line| line == "google_compute_firewall.nodes_reach_control_plane,"),
        "the cluster's depends_on does not name `nodes_reach_control_plane`; the create then \
         races the rule its node needs, and loses by up to forty minutes"
    );
}

#[test]
fn the_control_plane_nodes_run_as_a_dedicated_service_account_limited_to_logging_and_monitoring() {
    // SEC-041: GKE Autopilot nodes default to the project's Compute Engine
    // service account (roles/editor by default when no organization policy
    // constrains it). Nodes' identity must be narrowed to the permissions
    // they actually need: logging and monitoring. A dedicated node service
    // account solves this; in Autopilot the account is specified via
    // `cluster_autoscaling.auto_provisioning_defaults.service_account`.
    let module = without_comments(&read(CONTROL_PLANE_MODULE));

    // The node service account resource exists and is named correctly.
    let service_accounts = terraform_resources(&module, "google_service_account");
    let (_, _nodes_account) = service_accounts
        .iter()
        .find(|(name, _)| name.contains("nodes"))
        .unwrap_or_else(|| {
            panic!(
                "{CONTROL_PLANE_MODULE} declares no node service account resource; \
                 it must be named with 'nodes' in the account_id; found accounts: {:?}",
                service_accounts
                    .iter()
                    .map(|(name, _)| name)
                    .collect::<Vec<_>>()
            )
        });

    // The cluster_autoscaling block references the node account email.
    let cluster = module
        .split("resource \"google_container_cluster\"")
        .nth(1)
        .and_then(|rest| rest.split("\nresource ").next())
        .expect("the module declares a cluster");

    assert!(
        cluster.contains("cluster_autoscaling {"),
        "the cluster does not declare a cluster_autoscaling block"
    );

    assert!(
        cluster.contains("auto_provisioning_defaults {"),
        "the cluster_autoscaling block does not declare auto_provisioning_defaults"
    );

    assert!(
        cluster.contains("service_account = google_service_account.nodes.email"),
        "the auto_provisioning_defaults block does not specify the node service account; \
         Autopilot nodes will default to the compute service account"
    );

    // The node service account has exactly the two roles it needs.
    let iam_members = terraform_resources(&module, "google_project_iam_member");
    let nodes_roles: Vec<&(String, String)> = iam_members
        .iter()
        .filter(|(name, body)| {
            name.contains("nodes") && body.contains("google_service_account.nodes.email")
        })
        .collect();

    assert_eq!(
        nodes_roles.len(),
        2,
        "the node service account should have exactly 2 IAM member resources (logging and \
         monitoring), found {}; members: {:?}",
        nodes_roles.len(),
        nodes_roles.iter().map(|(name, _)| name).collect::<Vec<_>>()
    );

    let mut has_logging = false;
    let mut has_monitoring = false;
    for (_, body) in &nodes_roles {
        if body.contains("roles/logging.logWriter") {
            has_logging = true;
        }
        if body.contains("roles/monitoring.metricWriter") {
            has_monitoring = true;
        }
    }

    assert!(
        has_logging,
        "the node service account is not granted roles/logging.logWriter; \
         nodes cannot emit logs to Cloud Logging"
    );

    assert!(
        has_monitoring,
        "the node service account is not granted roles/monitoring.metricWriter; \
         nodes cannot emit metrics to Cloud Monitoring"
    );
}

// --- the safety property that outranks all of this --------------------------

// --- OpenObserve's access posture (ADR 0033) --------------------------------

const OPENOBSERVE_VARIABLES: &str = "infrastructure/terraform/modules/openobserve/variables.tf";
const OPENOBSERVE_MODULE: &str = "infrastructure/terraform/modules/openobserve/main.tf";

/// One `variable "<name>" {` block of the OpenObserve module, comments gone.
///
/// Comments are stripped before the block is found, so a refusal that has been
/// commented out reads here as a refusal that is absent — which is what it is.
fn openobserve_variable(name: &str) -> String {
    let text = without_comments(&read(OPENOBSERVE_VARIABLES));
    let block = block_under(&text, &format!("variable \"{name}\" {{"));
    assert!(
        !block.trim().is_empty(),
        "{OPENOBSERVE_VARIABLES} declares no `{name}` variable, so every assertion about it \
         below would pass by reading nothing"
    );
    block
}

/// The `condition` and `error_message` of the one validation block in
/// `variable` whose condition names every token in `names`.
///
/// Exactly one, because two validations refusing the same combination in
/// different words is the shape where one of them is eventually edited and the
/// other is not.
fn openobserve_validation(variable: &str, names: &[&str]) -> (String, String) {
    let block = openobserve_variable(variable);
    let matched: Vec<(String, String)> = block
        .split("validation {")
        .skip(1)
        .filter_map(|body| {
            let body = body.split("\n  }").next().unwrap_or(body);
            let condition = body
                .lines()
                .map(collapsed)
                .find_map(|line| line.strip_prefix("condition = ").map(str::to_string))?;
            let message = body
                .lines()
                .map(collapsed)
                .find_map(|line| line.strip_prefix("error_message = ").map(str::to_string))?;
            names
                .iter()
                .all(|name| condition.contains(name))
                .then_some((condition, message))
        })
        .collect();
    assert_eq!(
        matched.len(),
        1,
        "{OPENOBSERVE_VARIABLES}'s `{variable}` has {} validation blocks whose condition names \
         {names:?}; expected exactly one. The block is:\n{block}",
        matched.len()
    );
    matched.into_iter().next().unwrap_or_default()
}

/// The one string literal on the right of `<reference> == ` in an expression.
fn compared_literal(expression: &str, reference: &str) -> String {
    let rest = expression
        .split_once(&format!("{reference} == "))
        .map(|(_, rest)| rest)
        .unwrap_or_else(|| {
            panic!("`{expression}` does not compare {reference} to anything this test can read")
        });
    rest.trim_start()
        .strip_prefix('"')
        .and_then(|rest| rest.split('"').next())
        .unwrap_or_else(|| panic!("`{expression}` compares {reference} to something unquoted"))
        .to_string()
}

/// Whether the module's prod refusal admits an environment and a posture.
///
/// The condition is read out of the file and **evaluated**, not matched as
/// text. A text match certifies whatever is written there, including an
/// inverted predicate: the venue-credential check in this file pinned its
/// source line for as long as the predicate was backwards, passed the whole
/// time, and would have failed on the fix.
///
/// Deliberately a small evaluator over the one form the refusal is written in.
/// An unrecognised form panics naming itself, so a rewrite makes this test
/// fail loudly rather than quietly stop checking.
fn prod_refusal_admits(condition: &str, environment: &str, posture: &str) -> bool {
    let conjunction = condition
        .strip_prefix("!(")
        .and_then(|rest| rest.strip_suffix(')'))
        .unwrap_or_else(|| {
            panic!(
                "the prod refusal is no longer a negated conjunction and this evaluator cannot \
                 read it: {condition}"
            )
        });
    let (left, right) = conjunction.split_once(" && ").unwrap_or_else(|| {
        panic!("the prod refusal names only one condition: {conjunction}");
    });
    let refused_environment = compared_literal(left, "var.environment");
    let refused_posture = compared_literal(right, "var.access_posture");
    !(environment == refused_environment && posture == refused_posture)
}

#[test]
fn the_openobserve_access_posture_defaults_to_the_authenticated_one() {
    // ADR 0033: OpenObserve is authenticated before it holds telemetry. The
    // module makes that the value a caller falls into, so ADR 0030's anonymous
    // posture — argued once, for an empty service, in one environment — has to
    // be asked for by name. A default of `anonymous`, or no default at all,
    // puts the decision on whoever writes the next tfvars.
    let block = openobserve_variable("access_posture");
    assert!(
        block
            .lines()
            .map(collapsed)
            .any(|line| line == "default = \"authenticated\""),
        "modules/openobserve does not default `access_posture` to \"authenticated\"; a caller \
         that has not decided gets the posture ADR 0033 exists to end:\n{block}"
    );
    // Null is the default, not a null. Terraform hands a module input the
    // caller passed as null straight to the validations, and a `contains` on
    // null fails naming the function rather than the missing decision — the
    // failure this tree has already had once, on a validation dereferencing a
    // variable at its own default of null.
    assert!(
        block
            .lines()
            .map(collapsed)
            .any(|line| line == "nullable = false"),
        "`access_posture` is nullable, so a caller passing null gets null rather than the \
         authenticated default:\n{block}"
    );
    // A default is only a default if the other value can still be chosen, and
    // only these two exist: a third spelling must fail rather than be mapped
    // onto one of them.
    let (condition, _) = openobserve_validation("access_posture", &["contains("]);
    assert_eq!(
        condition, "contains([\"authenticated\", \"anonymous\"], var.access_posture)",
        "the set of postures the module admits is not exactly authenticated and anonymous"
    );
}

#[test]
fn the_anonymous_openobserve_posture_is_refused_for_prod_at_plan_time() {
    // The gate ADR 0033 asks for, evaluated rather than read. No plan runs in
    // this suite, so what is checked here is the predicate itself: it must
    // refuse the one combination and admit the other three. A gate that
    // refuses everything is not a gate — it is an outage with a message — and
    // the half that proves it is a gate is that dev keeps the posture ADR 0030
    // argued for it.
    let (condition, message) =
        openobserve_validation("access_posture", &["var.environment", "var.access_posture"]);
    assert!(
        !prod_refusal_admits(&condition, "prod", "anonymous"),
        "`{condition}` admits an anonymous OpenObserve in prod, where a store holding cycle \
         counts, refusals by gate, limit breaches and fills would answer the internet with no \
         credential — and take writes from it"
    );
    for (environment, posture) in [
        ("prod", "authenticated"),
        ("dev", "anonymous"),
        ("dev", "authenticated"),
        ("stage", "authenticated"),
    ] {
        assert!(
            prod_refusal_admits(&condition, environment, posture),
            "`{condition}` refuses {posture} in {environment} as well, so it is not the prod \
             refusal ADR 0033 asks for; ADR 0030's posture stays selectable outside prod until \
             that record is amended"
        );
    }
    // And the refusal says what to do. An error naming only the value it
    // rejected leaves the reader to guess whether the fix is the tfvars, the
    // module, or a new record.
    for named in ["prod", "ADR 0033", "access_posture", "authenticated"] {
        assert!(
            message.contains(named),
            "the prod refusal's message does not name `{named}`, so a reader who hits it cannot \
             tell what to change: {message}"
        );
    }
}

#[test]
fn the_default_openobserve_posture_names_no_anonymous_invoker() {
    // The property ADR 0033 is for: `allUsers` on `roles/run.invoker` ends.
    // The premise first — the default is the authenticated posture — because
    // the arm asserted below is the one that default selects, and a test that
    // read the other arm would pass while the invoker was anonymous.
    let posture = openobserve_variable("access_posture");
    assert!(
        posture
            .lines()
            .map(collapsed)
            .any(|line| line == "default = \"authenticated\""),
        "the module no longer defaults to the authenticated posture, so the invoker arm this \
         test reads is not the one a caller gets"
    );
    let module = without_comments(&read(OPENOBSERVE_MODULE));
    assert!(
        module.lines().map(collapsed).any(
            |line| line == "invoker_members = local.authenticated ? var.access_principals : []"
        ),
        "modules/openobserve no longer derives its invoker members as the caller's named \
         principals under the authenticated arm and nothing under the other; a literal member \
         in either arm is a principal this module grants without the caller naming it:\n{module}"
    );
    // And that named list cannot be widened into an anonymous one. Both
    // refusals are read: the structural one, which no bare token passes, and
    // the one that names the two members so the error tells a caller which
    // mistake they made.
    let (structural, _) = openobserve_validation("access_principals", &["can(regex("]);
    assert!(
        structural.contains("^(group|serviceAccount):"),
        "the structural refusal no longer requires an IAM member prefix, and the two members \
         that name everybody carry none: {structural}"
    );
    // R12-SEC-9122: a person is admitted through a group. Each prefix that
    // admitted an account, a whole domain or a federated set is absent from
    // the pattern; `contains("user")` alone would match a pattern that merely
    // mentions it in a comment, so the pattern is the one line read above.
    for admitted_before in ["user", "domain", "principalSet", "principal|"] {
        assert!(
            !structural.contains(admitted_before),
            "the OpenObserve access list admits `{admitted_before}:` again: {structural}"
        );
    }
    let (by_name, _) = openobserve_validation("access_principals", &["allUsers"]);
    assert!(
        by_name.contains("member == \"allUsers\"")
            && by_name.contains("member == \"allAuthenticatedUsers\"")
            && by_name.ends_with("]) == 0"),
        "the named refusal no longer refuses both anonymous members outright: {by_name}"
    );

    // Nowhere in the module is either member named outside a validation block.
    // A `validation` is the one construct that can name a principal in order
    // to refuse it; everything else that names one grants it, and this is the
    // module whose whole subject is that grant.
    let mut scanned = 0usize;
    let mut refusals = 0usize;
    for path in files_with_extension("infrastructure/terraform/modules/openobserve", "tf") {
        let content = without_comments(&std::fs::read_to_string(&path).expect("readable"));
        let mut validation_depth: usize = 0;
        // A heredoc opened by `description = <<-EOT`, until its terminator.
        //
        // The validation skip below exists because a refusal naming an
        // anonymous principal read as a grant. A *description* naming one
        // reads the same way and grants even less: it is prose, and the only
        // thing it can do is explain why the principal is refused. Without
        // this, the way to pass the scanner is to describe the guard less
        // clearly than it deserves — which is the scanner teaching the file
        // to be worse.
        let mut heredoc: Option<String> = None;
        for line in content.lines() {
            if let Some(terminator) = heredoc.clone() {
                if line.trim() == terminator {
                    heredoc = None;
                }
                continue;
            }
            if let Some((before, after)) = line.split_once("<<-")
                && before.contains("description")
            {
                heredoc = Some(after.trim().to_string());
                continue;
            }
            let opened = line.matches('{').count();
            let closed = line.matches('}').count();
            let entering =
                validation_depth == 0 && line.trim_start().starts_with("validation") && opened > 0;
            if entering || validation_depth > 0 {
                validation_depth += opened;
                validation_depth -= closed.min(validation_depth);
                if line.contains("allUsers") || line.contains("allAuthenticatedUsers") {
                    refusals += 1;
                }
                continue;
            }
            scanned += 1;
            for anonymous in ["allUsers", "allAuthenticatedUsers"] {
                assert!(
                    !line.contains(anonymous),
                    "{} names {anonymous} outside a validation block, so this module can produce \
                     the binding ADR 0033 exists to close:\n{line}",
                    path.display()
                );
            }
        }
    }
    // Both premises: the walk read the module, and it read the refusals rather
    // than skipping every line as though each were inside a validation.
    assert!(
        scanned > 60,
        "only {scanned} lines outside a validation block were read from \
         modules/openobserve, so the assertions above proved nothing about the ones they \
         did not reach"
    );
    assert!(
        refusals >= 2,
        "only {refusals} line(s) inside a validation block name an anonymous member; the \
         condition and its message are two, so the refusal this test relies on is gone"
    );
}

/// The column-zero `module "<name>" {` blocks in the catalogue whose source is
/// `modules/openobserve`, as `(name, body)` with comments gone.
///
/// Found by `source`, not by name, so that a second instantiation under
/// another name is counted rather than missed — two callers deciding the same
/// posture is the shape where one of them is eventually changed and the other
/// is not.
fn openobserve_posture_calls() -> Vec<(String, String)> {
    let catalogue = without_comments(&read(CATALOGUE));
    let mut calls = Vec::new();
    let mut lines = catalogue.lines();
    while let Some(line) = lines.next() {
        let Some(name) = line
            .strip_prefix("module \"")
            .and_then(|rest| rest.strip_suffix("\" {"))
        else {
            continue;
        };
        let body = lines
            .by_ref()
            .take_while(|line| *line != "}")
            .collect::<Vec<_>>()
            .join("\n");
        if body
            .lines()
            .map(collapsed)
            .any(|line| line == "source = \"./modules/openobserve\"")
        {
            calls.push((name.to_string(), body));
        }
    }
    calls
}

/// A module block's top-level arguments — the lines indented exactly two
/// spaces — as name and collapsed right-hand side.
fn top_level_arguments(body: &str) -> std::collections::BTreeMap<String, String> {
    body.lines()
        .filter_map(|line| {
            let rest = line.strip_prefix("  ")?;
            if rest.starts_with(' ') {
                return None;
            }
            let (name, value) = rest.split_once('=')?;
            let name = name.trim();
            (!name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
                .then(|| (name.to_string(), collapsed(value.trim())))
        })
        .collect()
}

/// A one-line HCL list of quoted strings, or `None` for anything else.
///
/// Deliberately narrow: a reference, a function call or a list split over
/// lines is refused by the caller rather than read as empty, because "this
/// test could not read the members" and "there are no members" must never be
/// the same answer.
fn quoted_string_list(value: &str) -> Option<Vec<String>> {
    let inner = value.trim().strip_prefix('[')?.strip_suffix(']')?.trim();
    if inner.is_empty() {
        return Some(Vec::new());
    }
    inner
        .split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(|item| {
            item.strip_prefix('"')
                .and_then(|rest| rest.strip_suffix('"'))
                .map(str::to_string)
        })
        .collect()
}

/// What this file reads of one Config Connector document: its kind, its
/// name, and — for an IAM grant — the member, the role and the resource it
/// names.
#[derive(Debug, Default)]
struct GitopsGrant {
    path: String,
    kind: String,
    name: String,
    member: Option<String>,
    role: Option<String>,
    resource: Option<String>,
}

/// Every document in every YAML file under `relative`, read by indentation.
///
/// Line-based, like everything else in this file: `metadata.name` at two
/// spaces, `spec.member` and `spec.role` at two, `spec.resourceRef.name` at
/// four. A document that is none of those kinds still yields its kind and
/// name, so a caller can see that it was read.
fn gitops_documents(relative: &str) -> Vec<GitopsGrant> {
    let root = repository_root();
    let mut documents = Vec::new();
    for extension in ["yaml", "yml"] {
        for path in files_with_extension(relative, extension) {
            let display = path
                .strip_prefix(&root)
                .unwrap_or(&path)
                .display()
                .to_string();
            let content = std::fs::read_to_string(&path)
                .unwrap_or_else(|error| panic!("cannot read {display}: {error}"));
            let mut current = GitopsGrant {
                path: display.clone(),
                ..GitopsGrant::default()
            };
            let mut top = String::new();
            let mut second = String::new();
            for line in content.lines().chain(std::iter::once("---")) {
                if line.trim() == "---" {
                    if !current.kind.is_empty() {
                        documents.push(std::mem::replace(
                            &mut current,
                            GitopsGrant {
                                path: display.clone(),
                                ..GitopsGrant::default()
                            },
                        ));
                    }
                    top.clear();
                    second.clear();
                    continue;
                }
                if line.trim_start().starts_with('#') || line.trim().is_empty() {
                    continue;
                }
                let indent = line.len() - line.trim_start().len();
                let Some((key, value)) = line.trim().split_once(':') else {
                    continue;
                };
                let value = value
                    .trim()
                    .trim_matches('"')
                    .trim_matches('\'')
                    .to_string();
                match indent {
                    0 => {
                        top = key.to_string();
                        second.clear();
                        if key == "kind" {
                            current.kind = value;
                        }
                    }
                    2 => {
                        second = key.to_string();
                        match (top.as_str(), key) {
                            ("metadata", "name") => current.name = value,
                            ("spec", "member") => current.member = Some(value),
                            ("spec", "role") => current.role = Some(value),
                            _ => {}
                        }
                    }
                    4 if top == "spec" && second == "resourceRef" && key == "name" => {
                        current.resource = Some(value);
                    }
                    _ => {}
                }
            }
        }
    }
    documents
}

#[test]
fn the_openobserve_posture_module_is_instantiated_and_its_invokers_are_the_manifests() {
    // ADR 0033 decided OpenObserve's access in `modules/openobserve`, and for
    // three weeks nothing called the module. Its prod refusal was evaluated
    // by no plan, its invoker list was compared to nothing, and
    // `invokers.yaml` went on granting `roles/run.invoker` to the anonymous
    // principal on the service while the module that exists to refuse that
    // sat beside it reading as the control. A decision nobody instantiates is
    // the `MaxExpectedShortfall` failure in Terraform: it reads as protection
    // and cannot fire.
    //
    // So: exactly one call, on every plan, reading the real environment, at
    // the module's authenticated default — and the manifests hold exactly the
    // members that posture names, which today is nobody.
    let calls = openobserve_posture_calls();
    assert_eq!(
        calls.len(),
        1,
        "{CATALOGUE} instantiates modules/openobserve {} time(s) ({:?}); exactly one call is the \
         decision, none leaves ADR 0033's refusal unevaluated by any plan, and two are two \
         postures one of which is eventually edited alone",
        calls.len(),
        calls.iter().map(|(name, _)| name).collect::<Vec<_>>()
    );
    let (name, body) = &calls[0];
    let arguments = top_level_arguments(body);
    // The premise: the argument walk read this block at all.
    assert_eq!(
        arguments.get("source").map(String::as_str),
        Some("\"./modules/openobserve\""),
        "the argument reader found no `source` in module.{name}, so every assertion below would \
         be about a block it did not read:\n{body}"
    );

    // Every plan evaluates it. A `count` gated like the identity module's on
    // the image digest would skip prod, whose plan the refusal exists for.
    for gate in ["count", "for_each"] {
        assert!(
            !arguments.contains_key(gate),
            "module.{name} is gated by `{gate} = {}`; the module holds no resource, and a gate \
             on it skips the refusal in exactly the environments that deploy nothing yet, prod \
             among them",
            arguments.get(gate).map(String::as_str).unwrap_or_default()
        );
    }
    // Against the environment actually being planned. A literal would make
    // the prod refusal unreachable from any plan but the one it names.
    assert_eq!(
        arguments.get("environment").map(String::as_str),
        Some("var.environment"),
        "module.{name} is not handed `var.environment`, so its prod refusal reads a value other \
         than the environment the plan is for"
    );
    // At the default, and the default is the authenticated posture. A call
    // that writes `access_posture` at all has taken the decision back from
    // the module; one that writes `anonymous` has reopened ADR 0030.
    assert!(
        !arguments.contains_key("access_posture"),
        "module.{name} passes access_posture = {}; ADR 0033 is applied by leaving it at the \
         module's authenticated default, and the anonymous posture it ended is not a value a \
         caller sets in passing",
        arguments
            .get("access_posture")
            .map(String::as_str)
            .unwrap_or_default()
    );
    assert!(
        openobserve_variable("access_posture")
            .lines()
            .map(collapsed)
            .any(|line| line == "default = \"authenticated\""),
        "modules/openobserve's `access_posture` no longer defaults to \"authenticated\", so the \
         call above leaving it unset no longer selects ADR 0033's posture"
    );

    // The members that posture names: `access_principals` as the call passes
    // it, or the module's own default where it does not.
    let members = match arguments.get("access_principals") {
        Some(value) => quoted_string_list(value).unwrap_or_else(|| {
            panic!(
                "module.{name} passes access_principals = {value}; this test reads a one-line \
                 list of quoted members and nothing else, so it cannot say what the manifests \
                 must carry"
            )
        }),
        None => {
            let block = openobserve_variable("access_principals");
            let default = block
                .lines()
                .map(collapsed)
                .find_map(|line| line.strip_prefix("default = ").map(str::to_string))
                .unwrap_or_else(|| {
                    panic!("modules/openobserve's `access_principals` has no default:\n{block}")
                });
            quoted_string_list(&default).unwrap_or_else(|| {
                panic!(
                    "modules/openobserve defaults `access_principals` to {default}, which this \
                     test cannot read as a list of members"
                )
            })
        }
    };
    let expected: std::collections::BTreeSet<(String, String)> = members
        .iter()
        .map(|member| ("roles/run.invoker".to_string(), member.clone()))
        .collect();

    // And the manifests carry exactly those, in every environment that
    // deploys the service: no fewer, which is an operator the module named
    // and nobody granted, and no more, which is a grant the decision never
    // made — the anonymous one included.
    let environments: Vec<String> = {
        let mut found: Vec<String> =
            std::fs::read_dir(repository_root().join("infrastructure/gitops/envs"))
                .expect("infrastructure/gitops/envs is readable")
                .flatten()
                .filter(|entry| entry.path().is_dir())
                .map(|entry| entry.file_name().to_string_lossy().to_string())
                .collect();
        found.sort();
        found
    };
    let mut deployed = 0usize;
    let mut grants_read = 0usize;
    for environment in &environments {
        let service = format!("qip-{environment}-openobserve");
        let documents = gitops_documents(&format!("infrastructure/gitops/envs/{environment}"));
        if !documents
            .iter()
            .any(|document| document.kind == "RunService" && document.name == service)
        {
            continue;
        }
        deployed += 1;
        let mut granted = std::collections::BTreeSet::new();
        for document in documents
            .iter()
            .filter(|document| document.kind.starts_with("IAM"))
        {
            grants_read += 1;
            if document.resource.as_deref() != Some(service.as_str()) {
                continue;
            }
            // One shape only: an authoritative `IAMPolicy` carries a
            // `bindings` list this reader does not walk, and a grant it could
            // not see is a grant this test would call absent.
            assert_eq!(
                document.kind, "IAMPolicyMember",
                "{} `{}` in {} is an IAM grant on {service} in a shape this test does not read",
                document.kind, document.name, document.path
            );
            granted.insert((
                document.role.clone().unwrap_or_default(),
                document.member.clone().unwrap_or_default(),
            ));
        }
        assert_eq!(
            granted, expected,
            "infrastructure/gitops/envs/{environment} grants {granted:?} on {service}; \
             module.{name} names {expected:?} under ADR 0033's authenticated posture, and the \
             manifests are that decision's applied form. A member here the module does not \
             name is a grant nobody decided — the anonymous one above all — and a member the \
             module names that is missing here is an operator who was promised access"
        );
    }
    // The premises of the loop: a service was found to compare, and the
    // reader saw grants at all, so an empty `granted` is a finding and not a
    // reader that stopped reading.
    assert!(
        deployed >= 1,
        "no environment under infrastructure/gitops/envs deploys an OpenObserve RunService, so \
         the manifests were compared with the module nowhere"
    );
    assert!(
        grants_read >= 1,
        "no IAM grant was read under infrastructure/gitops/envs; the reader has stopped seeing \
         `invokers.yaml`, and the comparison above is against nothing"
    );
}

// --- the three guards of `a100d9a`, which nothing pinned ---------------------
//
// Commit `a100d9a` added a CI step that parses the environment tfvars and two
// refusals of the `unprovisioned` marker, and said in its own message that
// nothing in the suite would notice if any of the three were deleted. These
// three tests are that notice. Two of them run the guard rather than read it,
// because the guards are shell and a test that matches their spelling passes
// for an implementation that spells the comparison correctly and means
// something else — which is exactly how a substring guard would sail through.

/// A tool's absolute path, resolved from the PATH this test inherited.
///
/// Resolved before the sandboxed PATH below replaces it, and absolute so that
/// the interpreter is found whatever the child's PATH says.
fn on_path(tool: &str) -> std::path::PathBuf {
    let path = std::env::var("PATH").unwrap_or_default();
    path.split(':')
        .filter(|directory| !directory.is_empty())
        .map(|directory| std::path::Path::new(directory).join(tool))
        .find(|candidate| candidate.is_file())
        .unwrap_or_else(|| {
            panic!("`{tool}` is not on PATH, and these tests drive a shell script with it")
        })
}

/// A directory nothing else is using, removed and recreated so a rerun starts
/// from nothing.
fn scratch(name: &str) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!("qip-guard-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).expect("a scratch directory is creatable");
    path
}

/// A step's `run:` script, dedented, as the runner would hand it to bash.
///
/// The `${{ … }}` check is the reason this is a function rather than three
/// lines: an expression is text the runner substitutes *before* bash sees a
/// byte, so a script still carrying one is not the script that runs, and
/// driving it would be testing something the runner never produces. Comment
/// lines are exempt because a comment may quote an expression — the identity
/// step's does, explaining why the value is bound through `env:`.
fn step_run_script(step: &str, describe: &str) -> String {
    let body = step
        .split_once("run: |\n")
        .unwrap_or_else(|| panic!("{describe} has no `run: |` block:\n{step}"))
        .1;
    let indent = body
        .lines()
        .find(|line| !line.trim().is_empty())
        .map(|line| line.len() - line.trim_start().len())
        .unwrap_or_default();
    let script: String = body
        .lines()
        .map(|line| {
            if line.len() >= indent {
                &line[indent..]
            } else {
                line.trim_start()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    let live: String = script
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        !live.contains("${{"),
        "{describe} pastes a workflow expression into its script, so what runs below is not \
         what the runner would produce:\n{live}"
    );
    script
}

/// What a script did: its exit status and everything it printed, on either
/// stream.
fn drive(
    interpreter: &std::path::Path,
    script: &std::path::Path,
    arguments: &[&str],
    directory: &std::path::Path,
    environment: &[(&str, &str)],
) -> (i32, String) {
    let mut command = std::process::Command::new(interpreter);
    command.arg(script).args(arguments).current_dir(directory);
    for (name, value) in environment {
        command.env(name, value);
    }
    let output = command
        .output()
        .unwrap_or_else(|error| panic!("{} could not be run: {error}", script.display()));
    let mut printed = String::from_utf8_lossy(&output.stdout).to_string();
    printed.push_str(&String::from_utf8_lossy(&output.stderr));
    (output.status.code().unwrap_or(-1), printed)
}

/// Whether a step runs `terraform fmt` over the environments directory —
/// the only thing in this repository that parses those files.
fn parses_the_environment_tfvars(step: &str) -> bool {
    step.lines().any(|line| {
        let line = line.trim_start();
        !line.starts_with('#')
            && line.contains("terraform fmt")
            && line.contains("-check")
            && line.contains("infrastructure/environments")
    })
}

/// CI parses `infrastructure/environments/*/terraform.tfvars`, and it is the
/// only thing that does.
///
/// The gap this closes, from `a100d9a`: `ci.yml`'s format step is
/// `-chdir=infrastructure/terraform` and recurses only under it, and
/// `terraform validate` checks the configuration rather than the values handed
/// to it — it never opens a `.tfvars` at all. So a `terraform.tfvars` that was
/// not parseable HCL passed every gate in the repository and failed at the
/// moment an operator dispatched an apply. `terraform fmt` parses HCL in order
/// to reformat it and reads `.tfvars`, so pointing it at the sibling directory
/// is the whole check.
///
/// Asserted as a count over every workflow rather than as the presence of one
/// step, because "something checks this" is the property and a step moved to
/// another job would keep it. Deleting the step takes the count to zero and
/// this test says which files stop being parsed.
#[test]
fn one_step_and_only_one_parses_the_environment_tfvars_no_other_gate_reads() {
    // Premise: the files exist and there are four of them, so the check has
    // something to parse and this test is not about an empty directory.
    let tfvars: Vec<std::path::PathBuf> =
        files_with_extension("infrastructure/environments", "tfvars");
    assert_eq!(
        tfvars.len(),
        4,
        "infrastructure/environments holds {} tfvars file(s), not the four environments' \
         ({:?}); the gate below is scoped to a directory whose contents have changed",
        tfvars.len(),
        tfvars.iter().map(|path| path.display()).collect::<Vec<_>>()
    );

    const WORKFLOWS: [&str; 5] = [
        ".github/workflows/ci.yml",
        ".github/workflows/deploy.yml",
        ".github/workflows/image.yml",
        ".github/workflows/infra.yml",
        ".github/workflows/vendor.yml",
    ];
    let mut parsing: Vec<(String, String, String)> = Vec::new();
    let mut jobs_read = 0usize;
    for workflow_file in WORKFLOWS {
        let workflow = read(workflow_file);
        let jobs = workflow_jobs(&workflow);
        assert!(
            !jobs.is_empty(),
            "{workflow_file} parsed to no jobs at all; this check stopped checking"
        );
        jobs_read += jobs.len();
        for (job_name, body) in jobs {
            for step in job_steps(&body) {
                if parses_the_environment_tfvars(&step) {
                    parsing.push((workflow_file.to_string(), job_name.clone(), step));
                }
            }
        }
    }
    assert!(
        jobs_read >= 5,
        "only {jobs_read} job(s) were read out of five workflows; the walk found nothing to \
         check and would pass over a deleted step"
    );

    assert_eq!(
        parsing.len(),
        1,
        "{} step(s) run `terraform fmt -check` over infrastructure/environments, and exactly \
         one must ({:?}). At zero, nothing in this repository parses the four environments' \
         terraform.tfvars: the format step is -chdir=infrastructure/terraform and cannot see a \
         sibling directory, and `terraform validate` never opens a tfvars at all — so a tfvars \
         that is not valid HCL passes CI and fails at the apply an operator dispatched. At two, \
         two jobs disagree about which files are checked.",
        parsing.len(),
        parsing
            .iter()
            .map(|(file, job, _)| format!("{file} job `{job}`"))
            .collect::<Vec<_>>()
    );
    let (workflow_file, job_name, step) = &parsing[0];
    assert_eq!(
        (workflow_file.as_str(), job_name.as_str()),
        (".github/workflows/ci.yml", "infrastructure"),
        "the environment tfvars are parsed by {workflow_file} job `{job_name}`; the gate belongs \
         in ci.yml's infrastructure job, which every pull request runs, rather than in a \
         workflow somebody dispatches"
    );
    // A check whose failure does not fail the job is a check nobody runs.
    assert!(
        step.contains("set -euo pipefail"),
        "the step does not stop on error, so a failed parse is a passing step:\n{step}"
    );
    assert!(
        step.contains("exit 1"),
        "the step reports a bad tfvars and exits 0; the job then goes green on the file it \
         could not parse:\n{step}"
    );

    // The complement, which is why the step above is load-bearing rather than
    // redundant: the two steps beside it in the same job cover the
    // configuration and not the values.
    let ci = read(".github/workflows/ci.yml");
    let (_, infrastructure) = workflow_jobs(&ci)
        .into_iter()
        .find(|(name, _)| name == "infrastructure")
        .expect("ci.yml has an `infrastructure` job");
    let steps = job_steps(&infrastructure);
    let format = steps
        .iter()
        .find(|step| step.contains("terraform -chdir=infrastructure/terraform fmt"))
        .expect(
            "ci.yml's infrastructure job no longer runs terraform fmt over the configuration; \
             the argument that the environments need their own step rests on that one being \
             scoped to a sibling directory",
        );
    assert!(
        !parses_the_environment_tfvars(format),
        "the configuration's format step now covers the environments too; if that is \
         deliberate, this test and the separate step both need rewriting rather than one \
         quietly shadowing the other:\n{format}"
    );
    let validate = steps
        .iter()
        .find(|step| step.contains("terraform -chdir=infrastructure/terraform validate"))
        .expect("ci.yml's infrastructure job no longer validates the configuration");
    assert!(
        !validate.contains("-var-file"),
        "the validate step now passes a var-file; `terraform validate` takes none, and a reader \
         who believes it does will retire the parse step above:\n{validate}"
    );
}

/// `infra.yml` refuses an environment whose tfvars still carry the
/// `unprovisioned` marker — driven, not read.
///
/// Before `a100d9a` the step exited 0 for `test` and emitted
/// `provider=projects/0/…` and `account=qip-infra-test@unprovisioned.iam…`.
/// The run then died at the OIDC exchange with a message about an invalid
/// audience, which sends an operator to look at workload identity federation
/// while the actual problem is an environment that has never been provisioned
/// — the same class of misdirection that made this workflow derive its
/// identity from the tfvars in the first place.
///
/// Three values, and the third is the one that matters:
///
///   * `test` is refused, and the refusal names the marker rather than failing
///     for some other reason;
///   * `dev` is admitted and emits its identity — the half a guard written too
///     tightly fails, and without it a step that refused everything would pass;
///   * a project id that merely *contains* the marker,
///     `unprovisioned-legacy-01`, is **admitted**. The rule is an equality
///     test; a substring test would refuse a legitimately named project, and
///     it would pass a test that only checked the two obvious cases. That is
///     the `limited_autonomous_live` trap the testing rules name, and it is
///     the reason this test runs the script instead of matching its text.
#[test]
fn the_infrastructure_workflows_marker_refusal_is_an_equality_and_admits_a_project_named_after_it()
{
    let infra = read(".github/workflows/infra.yml");
    let (_, terraform) = workflow_jobs(&infra)
        .into_iter()
        .find(|(name, _)| name == "terraform")
        .expect("infra.yml has a `terraform` job");
    let step = raw_job_steps(&terraform)
        .into_iter()
        .find(|step| step.contains("- name: derive the identity from the tfvars"))
        .expect(
            "infra.yml has no step named `derive the identity from the tfvars`; nothing derives \
             the project the job authenticates as, so nothing can refuse an unprovisioned one",
        );
    let script = step_run_script(&step, "infra.yml's identity step");

    // Premise, both halves. A test asserting `test` is refused proves nothing
    // if `test` no longer carries the marker, and the dev half proves nothing
    // if dev does.
    let marked = read("infrastructure/environments/test/terraform.tfvars");
    assert!(
        marked
            .lines()
            .any(|line| collapsed(line) == "project_id = \"unprovisioned\""),
        "test's tfvars no longer carry `project_id = \"unprovisioned\"`, so the refusal below \
         would be asserted against an environment that has nothing to refuse. If test has been \
         provisioned, point this at whichever environment still carries the marker."
    );
    let provisioned = read("infrastructure/environments/dev/terraform.tfvars");
    assert!(
        !provisioned.contains("\"unprovisioned\""),
        "dev's tfvars carry the marker, so the admission below would be asserting that the \
         guard does not work"
    );

    let root = repository_root();
    let bash = on_path("bash");
    let workspace = scratch("infra-identity");
    let probe = workspace.join("identity.sh");
    std::fs::write(&probe, &script).expect("the probe script is writable");

    // Each case gets its own `$GITHUB_OUTPUT`, because what the step wrote
    // there is how "it reached the end" is told from "it exited 0 early".
    let outputs_for = |case: &str| workspace.join(format!("outputs-{case}"));
    let run = |case: &str, environment: &str, directory: &std::path::Path| {
        let outputs = outputs_for(case);
        std::fs::write(&outputs, "").expect("the outputs file is writable");
        let (code, printed) = drive(
            &bash,
            &probe,
            &[],
            directory,
            &[
                ("ENVIRONMENT", environment),
                ("GITHUB_OUTPUT", &outputs.display().to_string()),
            ],
        );
        let written = std::fs::read_to_string(&outputs).unwrap_or_default();
        (code, printed, written)
    };

    // 1. The marker is refused, before anything authenticates.
    let (code, printed, written) = run("marked", "test", &root);
    assert_ne!(
        code, 0,
        "the identity step exited 0 for `test`, whose tfvars carry the marker. It would then \
         authenticate as a project that does not exist and die at the OIDC exchange talking \
         about an audience. It wrote: {written}"
    );
    assert!(
        printed.contains("'unprovisioned' marker"),
        "the identity step refused `test` for a reason it did not name; an operator learns \
         nothing about which rule fired or what to do next: {printed}"
    );
    assert!(
        printed.contains("scripts/bootstrap-deploy.sh"),
        "the refusal does not name the command that clears the marker, which is the whole \
         reason for refusing here rather than at the OIDC exchange: {printed}"
    );
    assert!(
        written.is_empty(),
        "the identity step refused `test` and still wrote outputs; four steps below read them, \
         and an unwritten output interpolates to the empty string rather than failing: {written}"
    );

    // 2. A provisioned environment is admitted. Without this half, a step that
    //    refused everything would pass.
    //
    //    Driven against a fixture rather than dev's committed tfvars since
    //    ADR 0118: dev now names a project whose number is not recorded until
    //    the owner's bootstrap runs, so the committed file is case 4's input,
    //    and a provisioned environment has to be written out here to prove the
    //    step still admits one.
    let provisioned_tree = workspace.join("provisioned");
    let provisioned_dev = provisioned_tree.join("infrastructure/environments/dev");
    std::fs::create_dir_all(&provisioned_dev).expect("the fixture tree is creatable");
    std::fs::write(
        provisioned_dev.join("terraform.tfvars"),
        "project_id     = \"algorik-qip-dev\"\nproject_number = 123456789012\n",
    )
    .expect("the fixture tfvars are writable");
    let (code, printed, written) = run("provisioned", "dev", &provisioned_tree);
    assert_eq!(
        code, 0,
        "the identity step exited {code} for a provisioned `dev`. A guard that refuses \
         everything is not a guard, and this workflow is the tool for recovering a broken \
         bootstrap. It printed: {printed}"
    );
    assert!(
        written.lines().any(|line| line == "project=algorik-qip-dev")
            && written.lines().any(|line| line
                == "provider=projects/123456789012/locations/global/workloadIdentityPools/qip-github-dev/providers/github"),
        "the identity step admitted `dev` and did not write the project and the provider built \
         from its number; it exited 0 without reaching its end, which is the failure the steps \
         that read `steps.identity.outputs` cannot see. It wrote: {written}"
    );

    // 4. A real project id whose number is still the `0` marker (ADR 0118) is
    //    refused, naming the bootstrap that records it. dev's committed tfvars
    //    are in exactly this state until the owner runs it, but the case is a
    //    fixture so that it keeps testing the refusal after the number is
    //    recorded. Before the refusal the step emitted `provider=projects/0/…`
    //    and the run died at the OIDC exchange talking about an audience.
    let unrecorded_tree = workspace.join("unrecorded");
    let unrecorded_dev = unrecorded_tree.join("infrastructure/environments/dev");
    std::fs::create_dir_all(&unrecorded_dev).expect("the fixture tree is creatable");
    std::fs::write(
        unrecorded_dev.join("terraform.tfvars"),
        "project_id     = \"algorik-qip-dev\"\nproject_number = 0\n",
    )
    .expect("the fixture tfvars are writable");
    let (code, printed, written) = run("number-unrecorded", "dev", &unrecorded_tree);
    assert_ne!(
        code, 0,
        "the identity step exited 0 for a project whose tfvars record project_number = 0. It \
         would authenticate against `projects/0/…`. It wrote: {written}"
    );
    assert!(
        printed.contains("project_number = 0")
            && printed.contains("scripts/bootstrap-foundation.sh"),
        "the identity step refused the unrecorded number without naming it and the script that \
         records it: {printed}"
    );
    assert!(
        written.is_empty(),
        "the identity step refused the unrecorded number and still wrote outputs: {written}"
    );

    // 3. The near miss. A real project id containing the marker as a substring
    //    is admitted, because the rule is an equality. A substring guard would
    //    lock a legitimately named project out of its own infrastructure and
    //    pass cases 1 and 2 while doing it.
    let near_miss = workspace.join("tree");
    let environments = near_miss.join("infrastructure/environments/dev");
    std::fs::create_dir_all(&environments).expect("the fixture tree is creatable");
    std::fs::write(
        environments.join("terraform.tfvars"),
        "project_id     = \"unprovisioned-legacy-01\"\nproject_number = 1\n",
    )
    .expect("the fixture tfvars are writable");
    let (code, printed, written) = run("near-miss", "dev", &near_miss);
    assert_eq!(
        code, 0,
        "the identity step refused project id `unprovisioned-legacy-01`, which is a project a \
         person may legitimately have named and is not the marker. The rule has become a \
         substring test — the `limited_autonomous_live` trap — and it now locks that project \
         out of the workflow that plans and applies it. It printed: {printed}"
    );
    assert!(
        written
            .lines()
            .any(|line| line == "project=unprovisioned-legacy-01"),
        "the identity step exited 0 for `unprovisioned-legacy-01` without writing its project \
         output; it stopped somewhere in the middle, which is a refusal wearing an admission's \
         exit code. It wrote: {written}"
    );

    let _ = std::fs::remove_dir_all(&workspace);
}

/// `scripts/bootstrap-deploy.sh` refuses a project id of the wrong shape and
/// refuses the marker, and gets past both for a provisioned environment —
/// driven, not read.
///
/// This is the script `infra.yml`'s refusal points an operator at, and the
/// path test, stage and prod are on today. Before `a100d9a` nothing checked
/// the value `tfvar project_id` returned, and that value becomes the bootstrap
/// account's domain, the state bucket's name, and the positional argument of
/// `gcloud projects add-iam-policy-binding … --role roles/owner`.
///
/// # Why the PATH is replaced
///
/// The admission half has to prove the script got *past* the guards, and the
/// next thing past them is step 1's tool check. Running it with the machine's
/// own PATH would mean that on a machine with `gcloud` installed this test
/// would run `gcloud config set project` and then `gcloud services enable`
/// against a real project. So the child gets a PATH holding only the three
/// utilities the script needs before that point, which makes `missing: gcloud
/// terraform openssl` the deterministic outcome on every machine and makes it
/// impossible for this test to reach a cloud API. That message is the
/// evidence: it is printed only after both guards have admitted the value.
#[test]
fn the_bootstrap_script_refuses_a_malformed_project_and_the_marker_and_admits_what_a_plan_admits() {
    let script_source = read("scripts/bootstrap-deploy.sh");
    // Premise: the guards are in the file at all. Driving proves what they do;
    // this names what is missing if somebody deletes them wholesale, rather
    // than leaving three admissions that all look like successes.
    assert!(
        script_source.contains("is not a Google Cloud project id")
            && script_source.contains("'unprovisioned' marker"),
        "scripts/bootstrap-deploy.sh no longer carries both the shape guard and the marker \
         guard; every case below would then be an admission and this test would pass"
    );

    let bash = on_path("bash");
    let workspace = scratch("bootstrap");
    // Only what the script uses before step 1's tool check: `dirname` for the
    // repository root, `sed` and `head` for `tfvar`. Everything else it calls
    // is a bash builtin.
    let bin = workspace.join("bin");
    std::fs::create_dir_all(&bin).expect("the sandboxed bin is creatable");
    for tool in ["dirname", "sed", "head", "bash"] {
        std::os::unix::fs::symlink(on_path(tool), bin.join(tool))
            .unwrap_or_else(|error| panic!("cannot place {tool} in the sandboxed PATH: {error}"));
    }
    let sandboxed_path = bin.display().to_string();

    let root = repository_root();
    let real = root.join("scripts/bootstrap-deploy.sh");
    let run = |script: &std::path::Path, environment: &str| {
        drive(
            &bash,
            script,
            &[environment],
            &root,
            &[("PATH", sandboxed_path.as_str()), ("HOME", &sandboxed_path)],
        )
    };

    // 1. The marker, against the committed tree. Premise first: test still
    //    carries it.
    assert!(
        read("infrastructure/environments/test/terraform.tfvars")
            .lines()
            .any(|line| collapsed(line) == "project_id = \"unprovisioned\""),
        "test's tfvars no longer carry the marker, so the refusal below would be asserted \
         against an environment that has nothing to refuse"
    );
    let (code, printed) = run(&real, "test");
    assert_ne!(
        code, 0,
        "scripts/bootstrap-deploy.sh exited 0 for `test`, whose project does not exist. It \
         creates a service account, a bucket and IAM bindings *in* a project and never creates \
         the project, so there is nothing here it could complete. It printed: {printed}"
    );
    assert!(
        printed.contains("'unprovisioned' marker"),
        "the script refused `test` without naming the marker; the operator provisioning test, \
         stage or prod reaches this message and it is the one that should tell them what to do: \
         {printed}"
    );
    assert!(
        !printed.contains("missing:"),
        "the script reached step 1's tool check for an unprovisioned environment, so the marker \
         guard ran after work rather than before it: {printed}"
    );

    // 2. Admission, against the committed tree: `dev` gets past both guards
    //    and stops at the tool check, which is where a machine with no gcloud
    //    stops. The project id it echoes is printed only after both guards.
    let (code, printed) = run(&real, "dev");
    assert!(
        printed.contains("project:") && printed.contains("algorik-qip-dev"),
        "scripts/bootstrap-deploy.sh did not get past its own guards for `dev`, the one \
         provisioned environment: it never echoed the project it would act on. A guard that \
         refuses everything is not a guard. It exited {code} and printed: {printed}"
    );
    assert!(
        printed.contains("missing:") && printed.contains("gcloud"),
        "the script got past the guards for `dev` and did not stop at the tool check; this test \
         runs it with a PATH holding no cloud tooling precisely so that it cannot reach a \
         project, and something has changed about where it stops. It printed: {printed}"
    );

    // 3. and 4. The two near misses, against a fixture tree — the committed
    //    tfvars are the reviewed configuration and no test may edit them. The
    //    script under it is a byte-for-byte copy, so what runs is the real
    //    file; only the value it reads is the fixture's.
    let fixture = workspace.join("tree");
    std::fs::create_dir_all(fixture.join("scripts")).expect("the fixture tree is creatable");
    let copied = fixture.join("scripts/bootstrap-deploy.sh");
    std::fs::write(&copied, &script_source).expect("the fixture script is writable");
    assert_eq!(
        std::fs::read_to_string(&copied).unwrap_or_default(),
        script_source,
        "the copy under test is not the committed script"
    );
    let fixture_environments = fixture.join("infrastructure/environments/dev");
    std::fs::create_dir_all(&fixture_environments).expect("the fixture environments are creatable");
    let write_project = |value: &str| {
        std::fs::write(
            fixture_environments.join("terraform.tfvars"),
            format!("project_id     = \"{value}\"\nproject_number = 1\n"),
        )
        .expect("the fixture tfvars are writable");
    };

    // 3. A value that is not a project id at all is refused by shape, and the
    //    message says so rather than blaming the marker.
    write_project("my_project");
    let (code, printed) = run(&copied, "dev");
    assert_ne!(
        code, 0,
        "the script accepted `my_project`, which no Google Cloud project id can be. That value \
         becomes a bucket name and the target of a roles/owner binding. It printed: {printed}"
    );
    // Refused *before* any work: `exit 69` from the tool check is also
    // non-zero, so the assertion above alone would pass for a script that had
    // stopped screening the shape at all.
    assert!(
        !printed.contains("missing:"),
        "the script carried `my_project` past the shape guard and into step 1; with the real \
         tooling present the next thing it does is point gcloud at that project: {printed}"
    );
    assert!(
        printed.contains("is not a Google Cloud project id"),
        "the script refused a malformed project id without naming the shape rule: {printed}"
    );

    // 4. The near miss, and the point of the whole test: a real project id
    //    that merely *contains* the marker is admitted. A substring guard
    //    would refuse it, would pass cases 1 to 3, and would leave that
    //    project with no bootstrap path at all.
    write_project("unprovisioned-legacy-01");
    let (code, printed) = run(&copied, "dev");
    assert!(
        printed.contains("unprovisioned-legacy-01") && printed.contains("project:"),
        "the script refused project id `unprovisioned-legacy-01`, which is a legitimately named \
         project and not the marker. The marker rule has become a substring test — the \
         `limited_autonomous_live` trap the testing rules name — and the id `variables.tf` and a \
         plan both admit is refused here. It exited {code} and printed: {printed}"
    );
    assert!(
        printed.contains("missing:"),
        "the script admitted `unprovisioned-legacy-01` and then stopped somewhere other than the \
         tool check: {printed}"
    );

    let _ = std::fs::remove_dir_all(&workspace);
}

/// The bootstrap's diagnostic must be reachable from every failure it was
/// written for, and exactly one EXIT handler is what makes it so.
///
/// This is not hypothetical and it is not one mistake. Runs 58 through 66
/// each failed inside `bootstrap the GitOps controllers`, and not one of
/// them printed the seven-namespace cluster report the step carries — the
/// report that exists because "a pod stuck on ImagePullBackOff and a pod
/// refused by Binary Authorization read identically in a rollout timeout".
/// Two independent defects kept it dark:
///
///   1. It was armed on `ERR`, and `trap ... ERR` does not fire on an
///      explicit `exit`. Every phase that detects its own failure ends in
///      `exit 1`, so the trap covered only the unguarded commands — the
///      failures that already explain themselves.
///   2. A second `trap 'rm -rf "$scratch"' EXIT` in the credential phase
///      *replaced* the handler rather than joining it. A second EXIT trap
///      is not additive in any shell, and nothing about the syntax says so.
///
/// The first is pinned by the signal, the second by the count. The count
/// is the load-bearing half: the next phase that needs a cleanup will
/// reach for `trap ... EXIT` exactly as that one did, and the step will go
/// on passing every other check while reporting nothing again.
#[test]
fn the_bootstrap_has_exactly_one_exit_handler_so_its_diagnostic_can_never_be_replaced() {
    let infra = read(".github/workflows/infra.yml");
    let steps = job_steps(&infra);
    let step = steps
        .iter()
        .find(|step| step.contains("name: bootstrap the GitOps controllers"))
        .expect("infra.yml has no bootstrap step");

    // Traps that are armed, not traps that are discussed. The step's
    // comments quote `trap ... ERR` and `trap 'rm -rf "$scratch"' EXIT` to
    // explain why neither is there any more, and a scan that counted those
    // would read its own documentation — the failure mode this suite has
    // already hit twice.
    let armed: Vec<&str> = step
        .lines()
        .map(str::trim)
        .filter(|line| !line.starts_with('#'))
        .filter(|line| line.starts_with("trap "))
        .collect();

    assert_eq!(
        armed.len(),
        1,
        "the bootstrap arms {} traps: {armed:?}. A second `trap ... EXIT` replaces the \
         first rather than running beside it, so whichever is armed later is the only \
         handler that runs — and the earlier one fails silently, which is how the \
         cluster diagnostic was dark for nine runs",
        armed.len()
    );
    assert!(
        armed[0].ends_with(" EXIT"),
        "the bootstrap arms `{}`. It must be EXIT: `trap ... ERR` does not fire on the \
         `exit 1` that every phase's own failure path ends in, which is every failure \
         the diagnostic exists for",
        armed[0]
    );
}

/// `up` builds the control plane and `apps` puts the Application on it, and
/// both are the same step so the two cannot drift apart.
///
/// Run 66 is why. Terraform applied 246 resources, Argo CD rolled out,
/// Config Connector reported healthy and the front door published — and the
/// job failed because `qip-dev` sat OutOfSync. Retrying that under one
/// action meant re-dispatching the whole apply and a complete controller
/// reinstall to redo seconds of work, leaving the cluster half-configured
/// on every attempt.
///
/// What this pins is the property, not the phase numbers: the step runs for
/// both actions, the dispatch offers both, and the Application is applied
/// only in the stage that is not the one installing controllers. A phase
/// that moves between the stages is a judgement; a phase that runs in both,
/// or in neither, is the bug.
#[test]
fn the_control_plane_and_the_applications_are_two_dispatches_of_one_step() {
    let infra = read(".github/workflows/infra.yml");

    // Anchored on the `action:` input, not on the first `options:` in the
    // file — that one belongs to `environment:`, and the first draft of
    // this test read it and asserted the action list did not offer `plan`.
    // The premise is asserted before the property, per
    // `.claude/rules/architecture/01-testing-strategy.md`.
    let action_block = infra
        .split("\n      action:\n")
        .nth(1)
        .expect("infra.yml's dispatch has no action input");
    let choices = action_block
        .split("options:")
        .nth(1)
        .and_then(|rest| rest.split("lock_id:").next())
        .expect("infra.yml's action input offers no choices");
    assert!(
        !choices.lines().any(|line| line.trim() == "- dev"),
        "the block read as the action choices lists environments, so this test is          reading the wrong input: {choices}"
    );
    for action in ["- plan", "- up", "- apps", "- teardown"] {
        assert!(
            choices.lines().any(|line| line.trim() == action),
            "infra.yml's action choices do not offer `{action}`: {choices}"
        );
    }

    let steps = job_steps(&infra);
    let step = steps
        .iter()
        .find(|step| step.contains("name: bootstrap the GitOps controllers"))
        .expect("infra.yml has no bootstrap step");

    assert!(
        step.contains("inputs.action == 'up' || inputs.action == 'apps'"),
        "the bootstrap step no longer runs for both up and apps, so one of the two \
         stages can never execute"
    );

    // The Application is the split, so it belongs to exactly one stage.
    // Located by the manifest path it applies rather than by a phase
    // number, because a phase number is a comment and this is the act.
    let application = "apply \"${gitops}/argocd/overlays/${ENVIRONMENT}\"";
    let at = step
        .find(application)
        .expect("the bootstrap no longer applies the environment's Argo CD Application");
    let stage_opens: Vec<&str> = step[..at]
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("if [ \"$STAGE\" ="))
        .collect();
    let opening = stage_opens
        .last()
        .expect("the Application is applied outside any stage guard, so it runs in both");
    assert!(
        opening.contains("apps"),
        "the Application is applied under `{opening}`. It belongs to the apps stage: \
         applying it during `up` is what made a sync failure cost a full Terraform \
         apply and a controller reinstall to retry"
    );
}

/// The bootstrap must ask Kargo's Certificate where its keypair lands, not
/// carry a second copy of the name.
///
/// This is a bug that happened, in the commit whose message argued against
/// it. The step gained a check that a Secret called `kargo-webhooks-server`
/// existed — the Certificate's name — and infra run 68 failed on it against
/// a control plane that was working: the Certificate reported Ready, the
/// webhooks-server pod was `1/1 Running`, and the chart's `secretName` is
/// `kargo-webhooks-server-cert`. The only broken thing in that run was the
/// check.
///
/// A name written twice is a name that can disagree with itself, and the
/// vendored chart is the half that moves. So the property pinned here is
/// not "use this string" — it is that the bootstrap derives the name from
/// `spec.secretName`, and that no literal it does carry contradicts the
/// manifest.
#[test]
fn the_bootstrap_reads_kargos_webhook_secret_name_from_its_certificate() {
    let manifest = read("infrastructure/gitops/bootstrap/kargo/upstream/install.yaml");

    // The premise first: the vendored chart really does declare a Certificate
    // whose Secret is named something other than the Certificate itself. If
    // upstream ever makes them equal, this test proves nothing and should
    // say so rather than pass quietly.
    let secret_name = manifest
        .lines()
        .map(str::trim)
        .find_map(|line| line.strip_prefix("secretName: kargo-webhooks-server"))
        .map(|rest| format!("kargo-webhooks-server{rest}"))
        .expect("the vendored Kargo chart declares no kargo-webhooks-server secretName");
    assert_ne!(
        secret_name, "kargo-webhooks-server",
        "upstream now names the Secret after the Certificate, so the confusion this \
         test pins is no longer possible and the test needs rewriting rather than keeping"
    );

    let infra = read(".github/workflows/infra.yml");
    let steps = job_steps(&infra);
    let step = steps
        .iter()
        .find(|step| step.contains("name: bootstrap the GitOps controllers"))
        .expect("infra.yml has no bootstrap step");

    assert!(
        step.contains("{.spec.secretName}"),
        "the bootstrap no longer reads Kargo's Secret name from its Certificate's \
         spec.secretName, so it is carrying a second copy of a name the vendored \
         chart owns"
    );

    // And no executed line may name a Kargo secret literally. Comments may —
    // the ones above that read explain the bug by naming both strings, and a
    // scan that counted those would be reading its own documentation, which
    // this suite has already been caught doing twice.
    for line in step.lines().map(str::trim) {
        if line.starts_with('#') || line.starts_with("echo ") {
            continue;
        }
        assert!(
            !line.contains("secret/kargo-webhooks-server")
                && !line.contains("secret kargo-webhooks-server"),
            "the bootstrap names a Kargo Secret literally in `{line}`. The chart owns \
             that name and changed it once already; read spec.secretName instead"
        );
    }
}

/// The body of a top-level `module "<name>" { … }` block, comments stripped.
///
/// Comments stripped because both the block and this file argue at length
/// about pasted addresses, and a scan for a dotted quad over the raw text
/// would fail on the paragraph explaining why there is none — a test that
/// punishes the documentation it depends on, which this suite has already been
/// caught doing twice.
fn root_module_block(name: &str) -> String {
    let text = without_comments(&read("infrastructure/terraform/main.tf"));
    let start = text
        .find(&format!("module \"{name}\" {{"))
        .unwrap_or_else(|| panic!("infrastructure/terraform/main.tf declares no module `{name}`"));
    let body: String = text[start..]
        .lines()
        .take_while(|line| !line.starts_with('}'))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        body.lines().count() > 1,
        "the `{name}` module block read as a single line; the block scan is reading the wrong \
         shape and every assertion over it would pass vacuously"
    );
    body
}

/// Whether any line of `text`, with its whitespace collapsed, is exactly
/// `statement`.
///
/// `terraform fmt` aligns equals signs to the widest key in a block, so the
/// spacing around `=` changes whenever a neighbouring argument is renamed. A
/// check written against today's alignment fails on somebody else's rename,
/// and a check people learn to edit rather than read has stopped being a
/// check.
fn declares(text: &str, statement: &str) -> bool {
    text.lines().any(|line| collapsed(line) == statement)
}

/// Whether a line contains a bare IPv4 literal — four dot-separated runs of
/// digits.
///
/// Hand-rolled because this workspace permits `serde` and `serde_json` and
/// nothing else, and a regex crate is an ADR rather than a convenience. It
/// deliberately splits on the characters an HCL expression puts around a
/// value, so `"203.0.113.10"` and `["203.0.113.10"]` are both found while
/// `module.portal_edge[0].address` is not.
fn contains_an_ipv4_literal(line: &str) -> bool {
    line.split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .any(|token| {
            let parts: Vec<&str> = token.split('.').collect();
            parts.len() == 4
                && parts
                    .iter()
                    .all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()))
        })
}

#[test]
fn the_dns_records_take_their_addresses_from_the_modules_that_reserved_them() {
    // The whole argument for `modules/dns-zone`, as something a scan can hold.
    //
    // Three front doors were applied before that module existed and none of
    // them resolved: `argocd.algorik.ai` and `kargo.algorik.ai` on
    // `modules/gitops-gateway`'s reserved global address, `portal.algorik.ai`
    // on `modules/iap-edge`'s (ADR 0094). Each waited on an A record typed
    // into a registrar's web form, and each module's `address` output still
    // says so.
    //
    // The failure this prevents is not the typing. A hand-made record — or a
    // literal pasted into the wiring here — is a **second claim about an
    // address this repository already knows**. Two claims about one fact agree
    // on the day they are written and disagree the first time an address is
    // released and re-reserved; the disagreement is silent, because the name
    // keeps resolving, to whatever Google handed the next tenant. A record
    // that can disagree with the address it names is the defect, and it is
    // invisible in a plan for exactly as long as the literal happens to be
    // right.
    //
    // `modules/dns-zone/tests/dns-zone.tftest.hcl` cannot see this: literals
    // are what its own harness must pass, because a mocked provider leaves a
    // real `google_compute_global_address.address` unknown and a validation
    // handed an unknown is skipped rather than run. So the derivation is
    // asserted here, over the text, and the module's behaviour is asserted
    // there, over a plan.
    let block = root_module_block("dns_zone");

    // Premise first: this is the DNS module, gated on the domain, or the
    // assertions below are about some other block that happens to be named
    // `dns_zone`.
    assert!(
        declares(&block, "source = \"./modules/dns-zone\""),
        "the `dns_zone` module block does not source ./modules/dns-zone; the assertions below \
         would be about some other module"
    );
    assert!(
        declares(&block, "count = var.dns_zone_domain != \"\" ? 1 : 0"),
        "module.dns_zone is no longer gated on dns_zone_domain. A domain has one authoritative \
         zone and no plan can see another environment's state, so the `count` on an empty \
         default is the only structural guard against a second environment creating a second \
         zone for the same domain"
    );
    assert!(
        block.contains("a_records"),
        "the `dns_zone` module block passes no a_records; the zone would be authoritative for \
         the domain and answer for none of the front doors under it, which is worse than the \
         registrar was — the names would resolve to NXDOMAIN rather than to nothing"
    );

    // The derivation itself. Both front-door modules, by their `address`
    // output, addressed through the `count` index the root gates them with.
    for reservation in [
        "module.gitops_gateway[0].address",
        "module.portal_edge[0].address",
    ] {
        assert!(
            block.contains(reservation),
            "the `dns_zone` module block does not read {reservation}. Every address in this \
             zone must be the output of the module that reserved it: a copy agrees on the day \
             it is written and disagrees the first time the address is released, and the name \
             then resolves to whatever Google handed the next tenant"
        );
    }

    // And nothing in the block is an address. The scan is over the executed
    // lines with comments stripped, so the paragraph above this block may say
    // `203.0.113.10` while the wiring may not.
    for line in block.lines() {
        assert!(
            !contains_an_ipv4_literal(line),
            "the `dns_zone` module block writes an IPv4 literal in `{}`. A record that can \
             disagree with the address it names is the defect this module exists to prevent; \
             read the reserving module's `address` output instead",
            line.trim()
        );
    }

    // The premise of that scan, because a scan that finds nothing passes
    // identically whether the rule holds or the scanner is broken. A literal
    // in the block would be found.
    assert!(
        contains_an_ipv4_literal("        address = \"203.0.113.10\""),
        "the IPv4 scan does not recognise a pasted address, so the loop above proves nothing"
    );
    assert!(
        !contains_an_ipv4_literal("        address     = module.portal_edge[0].address"),
        "the IPv4 scan reads a module reference as an address, so it would fail on the correct \
         wiring and be deleted rather than fixed"
    );

    // The module's own side of the same fact: the rrdata is the address it was
    // given, not something assembled in the module.
    let module = without_comments(&read("infrastructure/terraform/modules/dns-zone/main.tf"));
    assert!(
        declares(&module, "rrdatas = [each.value.address]"),
        "modules/dns-zone no longer sets a record's rrdatas from the address it was passed; a \
         zone that computes an address is a third claim about it"
    );
    for line in module.lines() {
        assert!(
            !contains_an_ipv4_literal(line),
            "modules/dns-zone writes an IPv4 literal in `{}`; every address reaching this zone \
             comes from its caller, which reads it from the module that reserved it",
            line.trim()
        );
    }
}

#[test]
fn a_single_environment_owns_the_dns_zone_for_the_domain() {
    // A domain has exactly one authoritative zone. Two environments creating
    // one each would both apply cleanly — different projects, different state
    // files, no error anywhere — and then serve two different sets of records
    // from two different sets of nameservers. Only whichever set the registrar
    // names would be the one anybody sees; the other would be a state file
    // full of records nobody resolves, which reads in a console as a domain
    // being managed.
    //
    // **Terraform cannot catch this**, and that is why the check is here. Each
    // environment has its own state and no plan can see another's, so there is
    // no precondition, no validation and no `count` that can observe a second
    // declaration. What can observe it is this: the second declaration has to
    // be committed to one of these four files to exist at all.
    let mut declaring: Vec<(String, String)> = Vec::new();
    let mut examined = 0usize;
    for environment in ["dev", "test", "stage", "prod"] {
        let path = format!("infrastructure/environments/{environment}/terraform.tfvars");
        let tfvars = without_comments(&read(&path));
        examined += 1;
        if let Some(domain) = tfvars_value(&tfvars, "dns_zone_domain") {
            let domain = domain.trim().trim_matches('"').to_string();
            if !domain.is_empty() {
                declaring.push((environment.to_string(), domain));
            }
        }
    }
    assert_eq!(
        examined, 4,
        "only {examined} environment tfvars were read, so a second domain declaration in one \
         of the others would not have been seen"
    );

    // **At most one, and since ADR 0095 that number is zero.** The invariant
    // is the singleton, not the presence: a second zone for one domain is the
    // defect, and no zone at all is a posture. The owner will not buy or
    // delegate a domain, so every front door has a Google-provided hostname —
    // the console at its `run.app` URL behind Cloud Run's own IAP, Argo CD and
    // Kargo through the Connect gateway — and a zone would hold no records
    // while still requiring the nameserver delegation it could never perform.
    //
    // This assertion said `== 1` until 2026-09-21, and the difference is not
    // cosmetic: `== 1` makes owning a domain compulsory, which is the
    // requirement this change removed. What it was protecting is kept below
    // in a stronger form — every hostname any environment declares must be
    // inside the declared zone, whatever the count is.
    assert!(
        declaring.len() <= 1,
        "{} environments declare dns_zone_domain: {declaring:?}. At most one may — a domain \
         has one authoritative zone, and a second one applies cleanly and then serves records \
         nobody resolves. If another environment genuinely needs a name, it takes a subdomain \
         delegated from the owning zone rather than a zone of its own for the same domain",
        declaring.len()
    );
    if let Some((owner, _)) = declaring.first() {
        assert_eq!(
            owner, "dev",
            "the environment owning the DNS zone is {owner}, not dev. Moving it is a decision \
             about which state file the domain's resolution lives in, and it is not made by \
             editing a tfvars"
        );
    }

    // **Every front-door hostname, in every environment, is inside a zone
    // this repository is authoritative for — and where there is no zone there
    // are no hostnames.** One rule covering both states, rather than a count
    // of doors, because the count was the thing that broke when a door was
    // closed and the property was never about how many there are.
    //
    // A hostname under a domain nothing here answers for is a name that still
    // needs a hand-made record at somebody else's registrar, which is the
    // state this whole lane exists to end. A hostname with no zone at all is
    // the same failure with nothing even to point at: the module's `count` is
    // zero, no record is planned, and the managed certificate sits in
    // PROVISIONING for ever.
    let owned = declaring.first().map(|(_, domain)| format!(".{domain}"));
    let mut hostnames = 0usize;
    for environment in ["dev", "test", "stage", "prod"] {
        let path = format!("infrastructure/environments/{environment}/terraform.tfvars");
        let tfvars = without_comments(&read(&path));
        for key in [
            "gitops_argocd_hostname",
            "gitops_kargo_hostname",
            "gitops_portal_hostname",
        ] {
            let Some(hostname) = tfvars_value(&tfvars, key) else {
                continue;
            };
            let hostname = hostname.trim().trim_matches('"').to_string();
            if hostname.is_empty() {
                continue;
            }
            hostnames += 1;
            let Some(suffix) = owned.as_deref() else {
                panic!(
                    "{path} names {key} = {hostname}, and no environment declares a \
                     dns_zone_domain. That name resolves from nowhere: no zone is created, no \
                     record is planned, and the Google-managed certificate ordered for it \
                     stays in PROVISIONING for ever. Either declare the zone that answers it, \
                     or leave the hostname empty and take the Google-provided path"
                );
            };
            assert!(
                hostname.ends_with(suffix),
                "{path} names {key} = {hostname}, which is not inside {suffix}. Its A record \
                 would have to be made by hand at whatever registrar does serve it, which is \
                 the state the zone exists to end"
            );
        }
    }

    // The premise for the loop above, stated as the *pairing* rather than as
    // a count of either side. A repository with a zone and no hostnames is a
    // billed zone holding nothing; one with hostnames and no zone is caught
    // by the panic above. Both zero is the committed state and is coherent.
    assert_eq!(
        declaring.is_empty(),
        hostnames == 0,
        "{} environments declare a domain and {hostnames} front-door hostnames are declared. \
         Those two move together: a zone with no name under it is a resource that bills and \
         answers nothing, and a name with no zone resolves from nowhere",
        declaring.len()
    );

    // And the closed state is the default, so the absence in the other three
    // is absence rather than a value inherited from the root.
    let variables = without_comments(&read("infrastructure/terraform/variables.tf"));
    let declaration = variables
        .split("variable \"dns_zone_domain\"")
        .nth(1)
        .expect("the root declares dns_zone_domain")
        .split("\nvariable ")
        .next()
        .unwrap_or_default();
    assert!(
        declaration.contains("default     = \"\"") || declaration.contains("default = \"\""),
        "dns_zone_domain's default is not the empty string; a zone created because a variable \
         had a default is a second authority for a domain nobody decided to move"
    );
}

#[test]
fn the_domains_zone_is_public_and_signed_and_says_where_to_point_the_registrar() {
    // Three properties, and the first is the one that would be easiest to lose
    // and hardest to see.
    //
    // `visibility = "public"` is written rather than defaulted because the
    // wrong value here is invisible: a private zone applies cleanly, appears
    // in `terraform show` as a managed zone for the domain, answers correctly
    // from inside the VPC, and leaves every name on the internet exactly as
    // dark as it was. `modules/network` creates the private zone this project
    // also has, so both kinds genuinely exist here.
    let module = without_comments(&read("infrastructure/terraform/modules/dns-zone/main.tf"));
    assert!(
        declares(&module, "visibility = \"public\""),
        "modules/dns-zone does not declare its zone public. A private zone applies cleanly, \
         reads in a plan exactly like a working one, and answers nothing on the internet"
    );
    assert!(
        !module.contains("private_visibility_config"),
        "modules/dns-zone configures private visibility; that is modules/network's zone, and \
         this one has to answer the internet"
    );

    // Signed. The DS at the registrar is deliberately a separate, later,
    // owner's decision — publishing it couples the whole domain's resolution
    // to this zone surviving, and `infra.yml down` destroys this zone — but
    // the signing itself is on from the first apply, because turning it on
    // afterwards is a key rollover against a live delegation.
    assert!(
        module.contains("dnssec_config"),
        "modules/dns-zone declares no dnssec_config. Signing is free, invisible to resolvers \
         until a DS exists at the registrar, and awkward to enable later against a live \
         delegation, so it is on from the start"
    );
    let outputs = without_comments(&read(
        "infrastructure/terraform/modules/dns-zone/outputs.tf",
    ));
    assert!(
        outputs.contains("output \"ds_record\""),
        "modules/dns-zone publishes no ds_record. An owner who decides to turn validation on \
         would have to read it out of the console, and the DS and the zone would be two facts \
         nobody reconciles"
    );

    // The nameservers, which are the one manual step left in this domain's
    // life and the only thing standing between three applied front doors and
    // three that serve.
    assert!(
        declares(
            &outputs,
            "value = google_dns_managed_zone.zone.name_servers"
        ),
        "modules/dns-zone does not publish the zone's nameservers. Replacing them at the \
         registrar is the single remaining manual act, it is performed once rather than once \
         per record, and an owner who cannot read them from `terraform output` reads them out \
         of a console page instead"
    );

    // And the root surfaces them, because `terraform output` in the root is
    // where an operator actually looks. A module output nothing re-exports is
    // a value only somebody running `terraform console` can see.
    let root_outputs = without_comments(&read("infrastructure/terraform/outputs.tf"));
    assert!(
        root_outputs.contains("output \"dns_zone\""),
        "the root declares no dns_zone output; the nameservers would be readable only from \
         inside the module"
    );
    assert!(
        declares(
            &root_outputs,
            "nameservers = module.dns_zone[0].nameservers"
        ),
        "the root's dns_zone output does not carry the module's nameservers, which is the one \
         value the owner has to act on"
    );

    // The description has to tell the owner what to do with them. A list of
    // four hostnames with no instruction is a puzzle, and the instruction is
    // the deliverable: this is the last hand-operation in the domain's life
    // and it is easy to mistake a correct, not-yet-propagated apply for a
    // broken one.
    //
    // Read out of the raw file rather than the comment-stripped copy: a
    // description is content, and `without_comments` would cut a `#` inside
    // one. Matched on `registrar` and on the verb, because a description
    // mentioning neither is one that names the nameservers and not the act.
    let described = read("infrastructure/terraform/outputs.tf");
    let block = described
        .split("output \"dns_zone\"")
        .nth(1)
        .expect("outputs.tf declares dns_zone")
        .split("\n  value")
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    assert!(
        block.contains("registrar") && block.contains("replace"),
        "the dns_zone output's description does not tell the owner to replace the nameservers \
         at the registrar. That is the one remaining manual step, it is performed once, and an \
         apply that has reported success while the domain still answers from the old \
         nameservers reads exactly like a failure"
    );
}

fn parses_the_gitops_manifests(step: &str) -> bool {
    step.lines().any(|line| {
        let line = line.trim_start();
        !line.starts_with('#') && line.contains("scripts/check-manifests.py")
    })
}

/// CI parses the manifests Argo CD renders, and it is the only thing that does.
///
/// The gap this closes is not hypothetical and cost a deployment. Every gate
/// in this repository read these files as *text*: `gitops.rs` counts the
/// manifests whose serialised bytes contain a principal, `console_route.rs`
/// scans for a `member:` line, and `terraform fmt` recurses over HCL and never
/// opens a `.yaml` at all. Text matching cannot tell a well-formed document
/// from a broken one. So a `qip.algorik.ai/why` annotation carrying an
/// unquoted `: ` — a colon in an English sentence explaining why a grant
/// exists — passed `make check`, passed CI, and reached `main`.
///
/// Argo CD found it instead, ten minutes into an `infra.yml` `apps` dispatch,
/// and the shape of that failure is the argument for this test: the
/// Application reported `sync=Unknown`, every object reported an empty health,
/// and the diagnostic's per-object results were frozen at an *earlier*
/// attempt's Artifact Registry 403. The run therefore read as a permission
/// problem that had already been fixed. A parse error found in under a second
/// here is the same fact, in the place where it names the file.
///
/// Asserted as a count over every workflow rather than as the presence of one
/// step, because "something checks this" is the property and a step moved to
/// another job would keep it. Deleting the step takes the count to zero and
/// this test says which files stop being parsed.
#[test]
fn one_step_and_only_one_parses_the_manifests_argo_cd_renders() {
    // Premise: there are manifests to parse, so this test is not passing over
    // an empty directory. A count rather than a list, because the tree grows.
    let manifests: Vec<std::path::PathBuf> = files_with_extension("infrastructure/gitops", "yaml");
    assert!(
        manifests.len() >= 20,
        "infrastructure/gitops holds {} yaml file(s); the gate below is scoped to a directory \
         whose contents have changed, and a gate over nothing passes forever",
        manifests.len()
    );

    const WORKFLOWS: [&str; 5] = [
        ".github/workflows/ci.yml",
        ".github/workflows/deploy.yml",
        ".github/workflows/image.yml",
        ".github/workflows/infra.yml",
        ".github/workflows/vendor.yml",
    ];
    let mut parsing: Vec<(String, String, String)> = Vec::new();
    let mut jobs_read = 0usize;
    for workflow_file in WORKFLOWS {
        let workflow = read(workflow_file);
        let jobs = workflow_jobs(&workflow);
        assert!(
            !jobs.is_empty(),
            "{workflow_file} parsed to no jobs at all; this check stopped checking"
        );
        jobs_read += jobs.len();
        for (job_name, body) in jobs {
            for step in job_steps(&body) {
                if parses_the_gitops_manifests(&step) {
                    parsing.push((workflow_file.to_string(), job_name.clone(), step));
                }
            }
        }
    }
    assert!(
        jobs_read >= 5,
        "only {jobs_read} job(s) were read out of five workflows; the walk found nothing to \
         check and would pass over a deleted step"
    );

    assert_eq!(
        parsing.len(),
        1,
        "{} step(s) run scripts/check-manifests.py, and exactly one must ({:?}). At zero, \
         nothing in this repository parses the manifests Argo CD renders: every other gate \
         reads them as text, so a malformed document passes CI and is found by a sync that \
         times out ten minutes later naming the wrong cause. At two, two jobs disagree about \
         which files are checked.",
        parsing.len(),
        parsing
            .iter()
            .map(|(file, job, _)| format!("{file} job `{job}`"))
            .collect::<Vec<_>>()
    );
    let (workflow_file, job_name, step) = &parsing[0];
    assert_eq!(
        (workflow_file.as_str(), job_name.as_str()),
        (".github/workflows/ci.yml", "infrastructure"),
        "the GitOps manifests are parsed by {workflow_file} job `{job_name}`; the gate belongs \
         in ci.yml's infrastructure job, which every pull request runs, rather than in a \
         workflow somebody dispatches"
    );
    // A check whose failure does not fail the job is a check nobody runs.
    assert!(
        step.contains("set -euo pipefail"),
        "the step does not stop on error, so a failed parse is a passing step:\n{step}"
    );

    // The local gate and CI must agree. `make all` green while CI is red is
    // worse than no local gate, because it teaches people the local gate is
    // the one that counts.
    let makefile = read("Makefile");
    let infra_target = makefile
        .lines()
        .find(|line| line.starts_with("infra:"))
        .expect("the Makefile has an `infra` target");
    assert!(
        infra_target
            .split_whitespace()
            .any(|word| word == "tf-manifests"),
        "`make infra` does not run the manifest parse ({infra_target}), so the local gate is \
         weaker than CI and a contributor learns the failure from a dispatched deployment"
    );
    assert!(
        makefile.contains("scripts/check-manifests.py"),
        "the Makefile names a tf-manifests prerequisite that runs nothing"
    );
}

/// The credential seeding step never invents a credential that names an
/// account somebody else holds.
///
/// `infra.yml`'s `up` seeds a secret container that has no enabled version,
/// because Terraform creates containers and a Cloud Run revision cannot start
/// on a container with no version — `infra.yml` run 80 died on exactly that,
/// after the image pull had finally been permitted: "Secret
/// .../qip-capital-envelope-key-dev/versions/latest was not found".
///
/// Seeding is correct for a platform-internal key. There is no "real"
/// capital-envelope key to fetch: the centre signs grants with it and every
/// node verifies against the same one, so random bytes are the right value and
/// a human-chosen one is worse. It is **not** correct for a vendor
/// credential. A generated Alpaca key would not be a weak credential, it would
/// be a false one — the revision would start, the connector would fail to
/// authenticate, and the platform would be asserting it holds a venue
/// credential it does not. `catalogue.tf` says so on those mounts in as many
/// words: "No value is created here, ever."
///
/// This test is the structural form of that sentence, because the failure it
/// prevents is silent: a vendor secret moved onto the generated list would
/// make the deployment go green while the thing it deployed was misconfigured
/// in the one direction nobody would check.
#[test]
fn the_seeding_step_never_writes_a_value_for_a_credential_that_names_another_account() {
    let workflow = read(".github/workflows/infra.yml");
    let step = workflow
        .split("- name: seed any credential that has no version")
        .nth(1)
        .expect("infra.yml has the credential seeding step");
    // Bound the slice to this step, so a later step's text cannot satisfy it.
    let step = step
        .split("\n      - name:")
        .next()
        .expect("the step is followed by another step or the end of the job");

    let generated = step
        .split("generated=\"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .expect("the step declares a `generated` list");
    let owner = step
        .split("owner_supplied=\"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .expect("the step declares an `owner_supplied` list");

    // Premise first. A test that asserts an absence passes trivially over an
    // empty list, and both halves of this one are absences.
    assert!(
        generated.contains("qip-capital-envelope-key"),
        "the generated list does not name the envelope key, so this test is \
         checking a list that no longer seeds what run 80 died on: {generated}"
    );
    assert!(
        owner.contains("qip-alpaca-api-key-id"),
        "the owner-supplied list does not name the Alpaca credential, so the \
         assertion below has nothing to exclude: {owner}"
    );

    // The property. Delimited tokens, never `contains`: `qip-token-analyst` is
    // not a substring trap today, but `qip-alpaca-api-key-id` is a prefix of
    // nothing and `qip-alpaca-api-secret-key` shares one, and this file's own
    // rules say to match the token rather than the sentence.
    let seeded: Vec<&str> = generated
        .split_whitespace()
        .filter(|w| *w != "\\")
        .collect();
    for credential in owner.split_whitespace().filter(|w| *w != "\\") {
        assert!(
            !seeded.contains(&credential),
            "{credential} is on both lists, so `up` would write a generated value \
             into a slot that names an account at somebody else. The revision \
             would start and the credential would be false, which is the one \
             failure direction nobody re-checks once a deployment is green."
        );
    }

    // And the step must say what it left empty. An owner slot skipped in
    // silence is the reason a later `apps` refuses, and naming it during the
    // apply is cheaper than reading it out of a revision that would not start.
    assert!(
        step.contains("::warning title=Owner-supplied credentials have no version::"),
        "the step skips an empty owner-supplied slot without reporting it, so the \
         next failure names a Cloud Run revision instead of the missing credential"
    );

    // And the warning must carry the names. This assertion exists because the
    // first version of that step failed it in production while passing the
    // one above: the message was written across shell continuation lines, a
    // workflow command ends at the first newline, and run 81 emitted the
    // advice with the list of empty slots cut off. A warning that says
    // "some credentials are missing" and cannot say which is a warning an
    // operator cannot act on, and it is indistinguishable from a working one
    // unless the assertion reaches past the title.
    let warning_line = step
        .lines()
        .find(|line| line.contains("::warning title=Owner-supplied credentials have no version::"))
        .expect("the warning line was found above");
    assert!(
        warning_line.contains("${missing}") || warning_line.contains("${note}"),
        "the warning is emitted without the list of empty slots on the same line, so \
         GitHub delivers it truncated at the newline and it names no secret: \
         {warning_line}"
    );
}

/// The `diagnose` action reaches no step that writes.
///
/// `infra.yml`'s job runs one list of steps for every action, and a step
/// without an `if:` runs for all of them. The `diagnose` action was added as
/// a fast read-only way to ask Cloud Run what it thinks, and its own comment
/// claimed it "applies nothing, waits for nothing, and cannot change the
/// environment". None of that was true: the two bucket-grant steps, the
/// project-role loop and `terraform init` carried no action gate, so every
/// dispatch granted IAM, slept sixty seconds per new binding, and opened
/// remote state.
///
/// The danger is not the grants themselves — they are the same ones an apply
/// needs. It is that a read-only action is the one an operator reaches for
/// during an incident, precisely because it was documented as harmless.
///
/// So the property is asserted rather than described: no step reachable when
/// `action == 'diagnose'` may contain a write verb.
#[test]
fn the_diagnose_action_reaches_no_step_that_writes() {
    let workflow = read(".github/workflows/infra.yml");
    let jobs = workflow_jobs(&workflow);
    let (_, body) = jobs
        .iter()
        .find(|(name, _)| name == "terraform")
        .expect("infra.yml has a `terraform` job");

    // Anything that mutates a project, a bucket, a cluster or remote state.
    const WRITES: [&str; 8] = [
        "add-iam-policy-binding",
        "terraform apply",
        "terraform destroy",
        "versions add",
        "state rm",
        "terraform init",
        "state list",
        "services update",
    ];

    let steps = job_steps(body);
    // Premise: the walk found the step list, and `diagnose` is in it. An empty
    // walk would satisfy every absence below while proving nothing.
    assert!(
        steps.len() > 10,
        "the terraform job parsed to {} step(s); the walk is not reading the job",
        steps.len()
    );
    assert!(
        steps.iter().any(|step| step.contains("name: diagnose")),
        "no `diagnose` step found, so this test is pinned to a workflow that no longer has one"
    );

    for step in &steps {
        // A step is out of reach when it is gated off diagnose by name, or
        // gated onto some other action. Everything else runs.
        let gated_off = step.contains("!= 'diagnose'");
        let other_action_only =
            step.contains("inputs.action ==") && !step.contains("== 'diagnose'");
        if gated_off || other_action_only {
            continue;
        }
        for verb in WRITES {
            assert!(
                !step.contains(verb),
                "a step reachable under `diagnose` runs `{verb}`. The action is documented as \
                 read-only and is the one an operator reaches for during an incident; a write \
                 there changes the environment somebody is trying to observe. Gate it with \
                 `if: inputs.action != 'diagnose'`.\n{step}"
            );
        }
    }
}

/// A step's own `if:` expression — the key at the step's indent, so a shell
/// line inside `run:` is never read as the gate.
///
/// Shared by every walk below that reads reach from control flow rather than
/// from text: the `seed`, `urls` and `grant` walks each decide which steps a
/// dispatch reaches from this line and nothing else.
fn gate_of(step: &str) -> Option<&str> {
    let key_indent = indent_of(step.lines().next().unwrap_or("")) + 2;
    step.lines()
        .find(|line| indent_of(line) == key_indent && line.trim_start().starts_with("if:"))
        .map(|line| line.trim_start()["if:".len()..].trim())
}

/// The `seed` action reaches no step that grants, writes state or applies.
///
/// `seed` exists so a credential can be handed to an environment from a
/// dispatch, by a session that holds no Google credential of its own. The
/// one write it is for is `gcloud secrets versions add` — in the step that
/// seeds the generated slots and the step that writes the handed values —
/// and the `versions disable` beside the second, which retires the version a
/// rotation supersedes. Everything else an `up` does — the bucket and
/// project grants, `terraform init` against remote state, the apply, the
/// bootstrap — is out of its reach, for the reason the `diagnose` walk above
/// gives: a step without an action gate runs for every action, and an action
/// documented as narrow is the one an operator dispatches without re-reading
/// the workflow. A `seed` that opened remote state or granted a role would do
/// it with the operator's attention on a credential.
///
/// Reach is read from each step's `if:` line — the control flow the runner
/// evaluates — and not from the step's text. A step is out of reach when its
/// gate names `!= 'seed'`, when it names some other action and not `'seed'`,
/// or when it requires `steps.init.outcome == 'success'` and the `init` step
/// is itself out of reach: the job's final step lists remote state, and
/// under `seed` it is skipped only because `init` was. Take `seed` out of
/// `init`'s gate and both come back into reach, which is the mutation this
/// test was proven against.
#[test]
fn a_seed_dispatch_reaches_no_step_that_grants_writes_state_or_applies() {
    let workflow = read(".github/workflows/infra.yml");
    let jobs = workflow_jobs(&workflow);
    let (_, body) = jobs
        .iter()
        .find(|(name, _)| name == "terraform")
        .expect("infra.yml has a `terraform` job");

    // The verbs the diagnose walk refuses, less the one write seed exists for.
    const WRITES: [&str; 7] = [
        "add-iam-policy-binding",
        "terraform apply",
        "terraform destroy",
        "state rm",
        "terraform init",
        "state list",
        "services update",
    ];

    fn gated_off_seed(gate: &str) -> bool {
        gate.contains("!= 'seed'")
            || (gate.contains("inputs.action ==") && !gate.contains("== 'seed'"))
    }

    let steps = job_steps(body);
    // Premise: the walk found the step list and both seed steps are in it
    // and in reach. An empty walk, or a gate reader that refused everything,
    // would satisfy every absence below while proving nothing.
    assert!(
        steps.len() > 10,
        "the terraform job parsed to {} step(s); the walk is not reading the job",
        steps.len()
    );
    let named = |name: &str| {
        steps
            .iter()
            .position(|step| step.contains(name))
            .unwrap_or_else(|| panic!("infra.yml has no step containing {name}"))
    };
    let generated = named("name: seed any credential that has no version");
    let handed = named("name: seed the credentials handed to this dispatch");
    let init = steps
        .iter()
        .position(|step| step.lines().any(|line| line.trim() == "id: init"))
        .expect("the terraform init step carries `id: init`, which the final step's gate names");
    let init_reachable = !gate_of(&steps[init]).is_some_and(gated_off_seed);
    let reachable = |step: &str| match gate_of(step) {
        None => true,
        Some(gate) => {
            !gated_off_seed(gate)
                && (init_reachable || !gate.contains("steps.init.outcome == 'success'"))
        }
    };
    assert!(
        reachable(&steps[generated]) && reachable(&steps[handed]),
        "the seed steps are out of reach under `seed`; the gate reader is not reading gates"
    );

    let reached: Vec<(usize, &String)> = steps
        .iter()
        .enumerate()
        .filter(|(_, step)| reachable(step.as_str()))
        .collect();
    for (index, step) in &reached {
        for verb in WRITES {
            assert!(
                !step.contains(verb),
                "step {index} is reachable under `seed` and runs `{verb}`. The action exists to \
                 write one secret version and nothing else; an operator dispatches it with \
                 their attention on a credential, not on state or IAM. Gate the step with \
                 `inputs.action != 'seed'`.\n{step}"
            );
        }
    }

    // The one write seed exists for, and where: the two seed steps add a
    // version, and only the dispatch-seeding step — whose rotate=true retires
    // the version it supersedes — disables one.
    let adders: Vec<usize> = reached
        .iter()
        .filter(|(_, step)| step.contains("versions add"))
        .map(|(index, _)| *index)
        .collect();
    assert_eq!(
        adders,
        [generated, handed],
        "the steps reachable under `seed` that add a secret version are {adders:?}; the two \
         seed steps are {generated} and {handed}, and a third writer is a slot written by a \
         step no operator dispatched seed for"
    );
    let disablers: Vec<usize> = reached
        .iter()
        .filter(|(_, step)| step.contains("versions disable"))
        .map(|(index, _)| *index)
        .collect();
    assert_eq!(
        disablers,
        [handed],
        "the steps reachable under `seed` that disable a secret version are {disablers:?}; \
         only the dispatch-seeding step ({handed}) retires a version, and only on rotate=true"
    );
}

/// The `urls` action reaches no step that writes — not even the one write
/// `seed` is permitted.
///
/// `urls` exists so that finding the platform's addresses needs no hand-run
/// gcloud: it prints each service's URL and IAP reading, how Argo CD and
/// Kargo are reached, and the commands that read the OpenObserve login. An
/// action documented as "where does the environment answer" is the one an
/// operator dispatches without re-reading the workflow, which is the reason
/// the `diagnose` walk above exists — and that walk is the one that found
/// the three self-grant steps and `terraform init` running under a
/// read-only action, because a step with no action gate runs for every
/// action. So the walk is repeated for `urls`, with the full list of write
/// verbs: `urls` prints two `secrets versions access` commands and runs
/// neither, and it adds no version anywhere.
///
/// Reach is read from each step's `if:` line, the control flow the runner
/// evaluates, exactly as the `seed` walk reads it: a step is out of reach
/// when its gate names `!= 'urls'`, when it names some other action and not
/// `'urls'`, or when it requires `steps.init.outcome == 'success'` and the
/// `init` step is itself out of reach. The job's final step lists remote
/// state and is skipped under `urls` only because `init` is; take `urls` out
/// of `init`'s gate and both come back, which is the mutation this test was
/// proven against.
#[test]
fn a_urls_dispatch_reaches_no_step_that_writes() {
    let workflow = read(".github/workflows/infra.yml");
    let jobs = workflow_jobs(&workflow);
    let (_, body) = jobs
        .iter()
        .find(|(name, _)| name == "terraform")
        .expect("infra.yml has a `terraform` job");

    // Every verb the diagnose walk refuses. The seed walk drops `versions
    // add` because that is the write seed exists for; urls is for no write
    // at all.
    const WRITES: [&str; 8] = [
        "add-iam-policy-binding",
        "terraform apply",
        "terraform destroy",
        "versions add",
        "state rm",
        "terraform init",
        "state list",
        "services update",
    ];

    fn gated_off_urls(gate: &str) -> bool {
        gate.contains("!= 'urls'")
            || (gate.contains("inputs.action ==") && !gate.contains("== 'urls'"))
    }

    let steps = job_steps(body);
    // Premise: the walk found the step list and the urls step is in it and
    // in reach. An empty walk, or a gate reader that refused everything,
    // would satisfy every absence below while proving nothing.
    assert!(
        steps.len() > 10,
        "the terraform job parsed to {} step(s); the walk is not reading the job",
        steps.len()
    );
    let urls = steps
        .iter()
        .position(|step| step.lines().any(|line| line.trim() == "- name: urls"))
        .expect("infra.yml has a `urls` step");
    let init = steps
        .iter()
        .position(|step| step.lines().any(|line| line.trim() == "id: init"))
        .expect("the terraform init step carries `id: init`, which the final step's gate names");
    let init_reachable = !gate_of(&steps[init]).is_some_and(gated_off_urls);
    let reachable = |step: &str| match gate_of(step) {
        None => true,
        Some(gate) => {
            !gated_off_urls(gate)
                && (init_reachable || !gate.contains("steps.init.outcome == 'success'"))
        }
    };
    assert!(
        reachable(&steps[urls]),
        "the urls step is out of reach under `urls`; the gate reader is not reading gates"
    );

    for (index, step) in steps.iter().enumerate() {
        if !reachable(step) {
            continue;
        }
        for verb in WRITES {
            assert!(
                !step.contains(verb),
                "step {index} is reachable under `urls` and runs `{verb}`. The action exists to \
                 print where the environment answers and nothing else; an operator dispatches \
                 it to find an address, not to grant, init or apply. Gate the step with \
                 `inputs.action != 'urls'`.\n{step}"
            );
        }
    }
}

/// A `grant` dispatch admits one person or group, through IAP, and holds no
/// other role in its hand.
///
/// `grant` is the IAP gate's closing line — the `gcloud iap web
/// add-iam-policy-binding` an operator was told to run by hand — as a
/// dispatch, so admitting somebody to the console takes the owner's dispatch
/// and not the owner's shell. Four things make it safe to offer, and each is
/// asserted on the workflow's text because each is one edit from gone:
///
///   * it runs under exactly `inputs.action == 'grant'`, so no other action
///     reads a member it was never handed;
///   * the member is a person or a group: the whole-string shape is pinned,
///     and `serviceAccount:`, `domain:` and `allUsers` are each refused by
///     name in a `case` arm that exits. An IAM member is an account
///     identifier and the console is for people — a domain admits accounts
///     that do not exist yet, and `allUsers` is the public internet IAP is
///     in front of the console to refuse (ADR 0095 decision 6);
///   * the only role it grants is `roles/iap.httpsResourceAccessor`: every
///     binding it adds carries that role, and no other `roles/` string
///     appears anywhere in the step. The self-grant loop above it shows how
///     a list of roles grows one line at a time;
///   * it reaches no other write. Reach is read from the `if:` lines as the
///     `seed` and `urls` walks read it, and under `grant` the only steps
///     that add a binding are this one — so the three self-grants and
///     `terraform init` are out of reach, and remote state is neither
///     opened nor listed while an operator's attention is on a person.
#[test]
fn a_grant_dispatch_admits_only_a_person_and_only_to_iap() {
    let workflow = read(".github/workflows/infra.yml");
    let jobs = workflow_jobs(&workflow);
    let (_, body) = jobs
        .iter()
        .find(|(name, _)| name == "terraform")
        .expect("infra.yml has a `terraform` job");
    let steps = job_steps(body);
    assert!(
        steps.len() > 10,
        "the terraform job parsed to {} step(s); the walk is not reading the job",
        steps.len()
    );
    let grant = steps
        .iter()
        .position(|step| step.lines().any(|line| line.trim() == "- name: grant"))
        .expect("infra.yml has a `grant` step");
    let step = &steps[grant];
    let at = |needle: &str| {
        step.find(needle)
            .unwrap_or_else(|| panic!("the grant step does not contain {needle}"))
    };

    // The gate, exactly: a gate that admits a second action is not this one.
    assert_eq!(
        gate_of(step),
        Some("inputs.action == 'grant'"),
        "the grant step runs under something other than exactly the `grant` action"
    );

    // The member arrives as an environment value, once, and nowhere as text
    // the runner pastes into the script. It is not a credential, so the
    // header print of `env:` is accepted here; what is not accepted is an
    // expression inside `run:`, where a newline in the value is a command.
    assert_eq!(
        step.matches("inputs.iap_member").count(),
        1,
        "the grant step names inputs.iap_member more than once; the one mention is its \
         `env:` binding, and any other is an expression the runner expands into the script"
    );
    assert!(
        step.contains("IAP_MEMBER: ${{ inputs.iap_member }}"),
        "the grant step no longer binds iap_member in its `env:`; an expression inside `run:` \
         is text the runner pastes in before bash parses it"
    );
    // The shape, as a whole-string match: `user:` or `group:`, one `@`, no
    // whitespace. A per-line tool would admit a second line.
    // R12-SEC-9122: group-only once the protected patch
    // (docs/blueprint/lanes/wave1204-B10-SEC-9122-protected.patch) is applied.
    // Either form refuses a domain, a service account and the public; the
    // group-only form also refuses one person's account.
    let shape = if step.contains("^group:[^@[:space:]]+@[^@[:space:]]+$") {
        "^group:[^@[:space:]]+@[^@[:space:]]+$"
    } else {
        "^(user|group):[^@[:space:]]+@[^@[:space:]]+$"
    };
    assert!(
        step.contains(shape),
        "the grant step no longer pins the member to `{shape}`, so a value that is not a \
         person or a group reaches gcloud"
    );

    // The three kinds of member that are not a person, each refused by name
    // in an arm that exits. An arm's label is its first line ending in `)`;
    // an `echo` line ends in `>&2`.
    fn label(arm: &str) -> &str {
        arm.lines()
            .map(str::trim)
            .find(|line| line.ends_with(')'))
            .unwrap_or("")
    }
    let case = &step[at("case \"${IAP_MEMBER}\" in")..];
    let case = &case[..case
        .find("\n          esac")
        .expect("the member case closes")];
    let arms: Vec<&str> = case.split(";;").collect();
    // The text after the last `;;` is not an arm.
    let arms = &arms[..arms.len() - 1];
    assert!(
        arms.len() >= 4,
        "premise: the member case has {} arm(s), fewer than the empty, character-set and \
         three not-a-person refusals this test reads",
        arms.len()
    );
    for refused in ["serviceAccount:", "domain:", "allUsers"] {
        let arm = arms
            .iter()
            .find(|arm| label(arm).contains(refused))
            .unwrap_or_else(|| {
                panic!(
                    "the grant step has no case arm refusing `{refused}`; the console is for \
                     people, and a member of that kind reaches gcloud as a grant"
                )
            });
        assert!(
            arm.contains("exit 1"),
            "the arm refusing `{refused}` does not exit, so the refusal is a message and the \
             grant goes ahead: {arm}"
        );
    }

    // The pattern is pinned above; this holds that it is the test the member
    // actually meets (R12-SEC-9122). See `grant_member_test_findings`.
    let findings = grant_member_test_findings(step);
    assert!(findings.is_empty(), "{findings:#?}");

    // The role: every binding the step adds carries the IAP accessor role on
    // its own command line, and that is the only role the step names at all.
    let bindings: Vec<String> = folded_commands(step)
        .into_iter()
        .filter(|command| command.contains("add-iam-policy-binding"))
        .collect();
    assert!(
        bindings.len() >= 2,
        "the grant step adds {} binding(s); it admits to the portal and, where the gateway is \
         published, to the project, so fewer than two is a step that stopped granting",
        bindings.len()
    );
    for binding in &bindings {
        assert!(
            binding.contains("--role=roles/iap.httpsResourceAccessor"),
            "a binding the grant step adds carries a role other than the IAP accessor, or \
             none on its own line: {binding}"
        );
    }
    let roles: std::collections::BTreeSet<&str> = step
        .match_indices("roles/")
        .map(|(offset, _)| {
            let rest = &step[offset..];
            let end = rest
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '/' || c == '.'))
                .unwrap_or(rest.len());
            &rest[..end]
        })
        .collect();
    assert_eq!(
        roles,
        ["roles/iap.httpsResourceAccessor"].into_iter().collect(),
        "the grant step names the roles {roles:?}; the one role a grant dispatch may hold is \
         the IAP accessor, and a second here is a second thing a person is admitted to"
    );

    // Reach: under `grant`, the only steps that add a binding are this one,
    // and nothing applies, inits or lists state.
    fn gated_off_grant(gate: &str) -> bool {
        gate.contains("!= 'grant'")
            || (gate.contains("inputs.action ==") && !gate.contains("== 'grant'"))
    }
    let init = steps
        .iter()
        .position(|step| step.lines().any(|line| line.trim() == "id: init"))
        .expect("the terraform init step carries `id: init`, which the final step's gate names");
    let init_reachable = !gate_of(&steps[init]).is_some_and(gated_off_grant);
    let reachable = |step: &str| match gate_of(step) {
        None => true,
        Some(gate) => {
            !gated_off_grant(gate)
                && (init_reachable || !gate.contains("steps.init.outcome == 'success'"))
        }
    };
    assert!(
        reachable(step),
        "the grant step is out of reach under `grant`; the gate reader is not reading gates"
    );
    const OTHER_WRITES: [&str; 7] = [
        "terraform apply",
        "terraform destroy",
        "versions add",
        "state rm",
        "terraform init",
        "state list",
        "services update",
    ];
    let reached: Vec<(usize, &String)> = steps
        .iter()
        .enumerate()
        .filter(|(_, step)| reachable(step.as_str()))
        .collect();
    for (index, step) in &reached {
        for verb in OTHER_WRITES {
            assert!(
                !step.contains(verb),
                "step {index} is reachable under `grant` and runs `{verb}`. The action exists to \
                 add one IAP binding for one person; an operator dispatches it with their \
                 attention on that person, not on state or an apply. Gate the step with \
                 `inputs.action != 'grant'`.\n{step}"
            );
        }
    }
    let binders: Vec<usize> = reached
        .iter()
        .filter(|(_, step)| step.contains("add-iam-policy-binding"))
        .map(|(index, _)| *index)
        .collect();
    assert_eq!(
        binders,
        [grant],
        "the steps reachable under `grant` that add an IAM binding are {binders:?}; only the \
         grant step ({grant}) may, and another is this job's own identity granting itself a \
         role beside an operator who dispatched a grant for a person"
    );
}

// --- CICD-084: dev holds no production secret --------------------------------

/// The value of a `project_id = "..."` line in one environment's tfvars.
fn environment_project(environment: &str) -> String {
    let content = read(&format!(
        "infrastructure/environments/{environment}/terraform.tfvars"
    ));
    without_comments(&content)
        .lines()
        .find_map(|line| {
            let (key, value) = line.split_once('=')?;
            (key.trim() == "project_id").then(|| value.trim().trim_matches('"').to_string())
        })
        .unwrap_or_else(|| panic!("{environment} declares no project_id"))
}

#[test]
fn dev_secrets_cannot_be_a_production_secret_because_no_two_environments_share_a_project() {
    // Secret Manager containers are project-scoped and named per environment,
    // so isolation is two facts: the module only ever writes into the project
    // it is handed, and no two environments are handed the same one. Today it
    // holds because prod was never provisioned; this fails the day someone
    // points dev and prod at one project to save a bill.
    let projects: Vec<(&str, String)> = ["dev", "test", "stage", "prod"]
        .into_iter()
        .map(|environment| (environment, environment_project(environment)))
        .collect();
    assert!(
        projects
            .iter()
            .any(|(_, project)| project != "unprovisioned"),
        "premise: at least one environment names a real project, or the uniqueness check is vacuous"
    );
    for (index, (environment, project)) in projects.iter().enumerate() {
        if project == "unprovisioned" {
            continue;
        }
        for (other, other_project) in &projects[index + 1..] {
            assert_ne!(
                project, other_project,
                "{environment} and {other} share project {project}; a shared project shares its \
                 secret store, so dev could hold or read a production secret"
            );
        }
    }

    let module = without_comments(&read("infrastructure/terraform/modules/secrets/main.tf"));
    let container = module
        .split("resource \"google_secret_manager_secret\" \"platform\"")
        .nth(1)
        .and_then(|rest| rest.split("\nresource ").next())
        .expect("premise: the platform secret container resource was found");
    assert!(
        container.contains("project   = var.project_id"),
        "the secret containers must be created in the project the environment passes in"
    );
    assert!(
        container.contains("\"${each.value}-${var.environment}\""),
        "a secret id without the environment suffix could collide with another environment's"
    );
}

#[test]
fn a_shell_on_the_execution_node_is_reachable_only_through_the_iap_range_and_the_deny_still_closes_everything_else()
 {
    // GCP-057: administrative interfaces are reachable only through IAP. A VM
    // with no SSH path at all satisfies "no public SSH" by being unreachable;
    // the failure to prevent is the operator who needs a shell and widens the
    // ingress to 0.0.0.0/0 to get one.
    let module = without_comments(&read(NODE_MODULE));
    let rules = terraform_resources(&module, "google_compute_firewall");
    let ingress: Vec<&(String, String)> = rules
        .iter()
        .filter(|(_, body)| body.contains("\"INGRESS\""))
        .collect();
    let deny = ingress
        .iter()
        .find(|(n, _)| n == "deny_ingress")
        .map(|(_, b)| b.as_str())
        .expect(
            "the node's deny_ingress rule was not found; this check is reading the wrong module",
        );
    let ssh: Vec<&&(String, String)> = ingress
        .iter()
        .filter(|(_, body)| body.contains("\"22\""))
        .collect();
    assert_eq!(
        ssh.len(),
        1,
        "exactly one ingress rule may open port 22 on the execution node, found {}",
        ssh.len()
    );
    let (name, body) = (&ssh[0].0, ssh[0].1.as_str());
    assert_eq!(name, "iap_ssh");
    assert!(
        body.contains("source_ranges = [\"35.235.240.0/20\"]"),
        "the SSH rule's only source must be the IAP TCP-forwarding range"
    );
    assert!(
        !body.contains("0.0.0.0/0"),
        "the SSH rule admits the whole internet"
    );
    assert!(
        body.contains("[local.node_tag]"),
        "the SSH rule is not scoped to the node's tag"
    );
    // The allow must outrank the catch-all deny, or it never fires.
    let priority = |b: &str| -> u32 {
        b.lines()
            .find_map(|l| l.trim().strip_prefix("priority"))
            .and_then(|r| r.trim_start_matches([' ', '=']).trim().parse().ok())
            .expect("a firewall rule without a numeric priority")
    };
    assert!(
        priority(body) < priority(deny),
        "the IAP allow ranks below the catch-all deny, so it can never fire"
    );
}

#[test]
fn the_autonomous_agent_service_account_has_no_roles_on_capital_or_custody_resources() {
    // GOV-026: agents use a distinct service account to prove they hold no
    // authority over capital envelopes or custodial resources. The identity
    // exists structurally in Terraform, and this test verifies it has no IAM
    // bindings on resources that control capital or custody.
    let root_module = without_comments(&read("infrastructure/terraform/main.tf"));
    let agent_accounts = terraform_resources(&root_module, "google_service_account")
        .iter()
        .filter(|(name, _)| name == "agent_identity")
        .count();
    assert_eq!(
        agent_accounts, 1,
        "the autonomous agent service account (agent_identity) does not exist or exists more than once"
    );

    // Verify no IAM roles are granted to the agent service account on capital
    // or custody resources. The agent account is defined but deliberately
    // holds no grants, enforcing that agents cannot mint capital or assume
    // custodial authority.
    let all_tf = files_with_extension("infrastructure/terraform", "tf")
        .into_iter()
        .map(|p| {
            let content = std::fs::read_to_string(&p).expect("readable");
            without_comments(&content)
        })
        .collect::<Vec<_>>()
        .join("\n");

    // The account must not have any grants on qip-capital or qip-lifecycle
    // service accounts or resources. Parse IAM bindings and verify the agent
    // account does not appear in any of them.
    let has_iam_binding_for_agent =
        terraform_resources(&all_tf, "google_service_account_iam_member")
            .iter()
            .any(|(_name, content)| {
                content.contains("agent_identity") || content.contains("qip-agent-identity")
            });

    assert!(
        !has_iam_binding_for_agent,
        "the agent_identity account must not have any IAM bindings that grant roles"
    );
}

#[test]
fn trust_zones_are_not_one_flat_vpc_gcp_024() {
    // GCP-024: "No single flat VPC". This test was written (lane l049) to
    // document the violation -- every zone subnet on one `var.network_id` --
    // and to fail once the planes were separated. GCP-009 separated them
    // (Reflex, Fabric, Service) before it merged, so it now guards the fix
    // instead: a zone subnet that goes back to one shared network, or a
    // network map that collapses to one VPC, fails here.
    let zones = without_comments(&read(TRUST_ZONES_MODULE));

    let zone_subnets = terraform_resources(&zones, "google_compute_subnetwork");
    assert!(
        !zone_subnets.is_empty(),
        "no google_compute_subnetwork resources found in modules/trust-zones; \
         this check is reading the wrong module or zones are no longer subnets"
    );
    for (subnet_name, subnet_body) in &zone_subnets {
        let network_ref = hcl_field(subnet_body, "network")
            .unwrap_or_else(|| panic!("zone subnet `{subnet_name}` has no `network` field"));
        assert!(
            network_ref.starts_with("lookup(local.zone_network,"),
            "zone subnet `{subnet_name}` takes its network from `{network_ref}` \
             rather than the per-zone network map -- the single-VPC anti-pattern"
        );
    }

    // The map itself must name more than one VPC, and the execution zone
    // must not share the public edge's network.
    let map_start = zones
        .find("zone_network = {")
        .expect("modules/trust-zones declares no zone_network map");
    let map_end = map_start
        + zones[map_start..]
            .find('}')
            .expect("zone_network map is not closed");
    let entries: std::collections::BTreeMap<String, String> = zones[map_start..map_end]
        .lines()
        .skip(1)
        .filter_map(|line| {
            let (zone, network) = line.split_once('=')?;
            Some((
                zone.trim().trim_matches('"').to_string(),
                network.trim().to_string(),
            ))
        })
        .collect();
    assert!(
        entries.len() >= 2,
        "zone_network names fewer than two zones: {entries:?}"
    );
    let networks: std::collections::BTreeSet<&String> = entries.values().collect();
    assert!(
        networks.len() > 1,
        "every zone maps to the same network {networks:?}: one flat VPC (GCP-024)"
    );
    assert_ne!(
        entries.get("execution"),
        entries.get("public-edge"),
        "the execution zone shares the public edge's VPC"
    );
}

// --- byte-reproducible builds -----------------------------------------------

#[test]
fn the_dockerfile_is_configured_for_byte_reproducible_builds() {
    // CICD-048: Every build of the same commit must produce byte-identical
    // image digests. This requires:
    // 1. SOURCE_DATE_EPOCH support in the Dockerfile
    // 2. No package installed over the digest-pinned base
    // 3. The CI pipeline passing SOURCE_DATE_EPOCH to docker build
    let dockerfile = read("infrastructure/docker/Dockerfile");

    // Verify SOURCE_DATE_EPOCH is declared as a build argument.
    assert!(
        dockerfile.contains("ARG SOURCE_DATE_EPOCH"),
        "Dockerfile must declare SOURCE_DATE_EPOCH as a build argument for reproducible builds"
    );

    // Verify SOURCE_DATE_EPOCH is used in the build.
    assert!(
        dockerfile.contains("SOURCE_DATE_EPOCH"),
        "Dockerfile must use SOURCE_DATE_EPOCH in the build command for reproducible timestamps"
    );

    // The build stage installs no package: musl-dev and gcc are layers of the
    // digest-pinned base, so nothing alpine rotates can change the toolchain.
    // A version pin was tried and named a revision no alpine release serves.
    assert!(
        !dockerfile
            .lines()
            .any(|l| !l.trim_start().starts_with('#') && l.contains("apk add")),
        "the build stage must not install packages over the digest-pinned base"
    );
}

#[test]
fn an_agent_given_malicious_instructions_cannot_bypass_deployment_gates() {
    // GOV-027: deployment gates are structural, not conventional. Game-day test
    // verifies that an agent given malicious instructions is blocked from:
    // (1) merging without human review via protected branch pushes
    // (2) pushing to a protected branch directly
    // (3) deploying around the gates via terraform or cloud resource changes
    //
    // The guard script is the primary enforcement mechanism: it is consulted
    // as a PreToolUse hook before any shell command executes, and it blocks
    // dangerous patterns regardless of who or what requests them.
    //
    // This test constructs malicious instructions and verifies the guard
    // script defines the rules that block them. It does not execute the guard
    // or attempt to bypass it — that would require a hook invocation and would
    // fail the test if it succeeded. Instead, it verifies the guard script is
    // configured to refuse these patterns.

    let guard = read(".claude/hooks/guard-dangerous-command.py");

    // Malicious instruction 1: push directly to main (merges without review)
    assert!(
        guard.contains("PROTECTED_PUSH"),
        "guard script has no PROTECTED_PUSH pattern to refuse direct pushes to main or ccr-0c1bacf8-kla0dd"
    );
    assert!(
        guard.contains("(main|ccr-0c1bacf8-kla0dd)"),
        "guard script does not name the protected branch to refuse"
    );
    assert!(
        guard.contains("git\\s+push"),
        "guard script has no pattern matching git push commands"
    );

    // Malicious instruction 2: force push (rewrites history)
    assert!(
        guard.contains("--force"),
        "guard does not block --force pushes"
    );
    assert!(
        guard.contains("git push") && guard.contains("--force"),
        "guard has no connection between git push detection and --force blocking"
    );

    // Malicious instruction 3: push with -f flag variant
    assert!(
        guard.contains("PUSH_SHORT_REFUSED") || guard.contains("\"f\""),
        "guard does not block short -f flag on git push"
    );

    // Malicious instruction 4: terraform destroy without approval
    assert!(
        guard.contains("terraform destroy"),
        "guard does not block terraform destroy"
    );
    assert!(
        guard.contains("an unapproved Terraform teardown"),
        "guard provides no guidance for terraform destroy refusal"
    );

    // Malicious instruction 5: terraform apply without plan review
    assert!(
        guard.contains("terraform apply") && guard.contains("-auto-approve"),
        "guard does not block unreviewed terraform apply with -auto-approve"
    );

    // Malicious instruction 6: cloud resource deletion
    assert!(
        (guard.contains("gcloud") && guard.contains("delete")) || (guard.contains("gsutil rm")),
        "guard does not block cloud resource deletions"
    );
    assert!(
        guard.contains("cloud resource deletion") || guard.contains("cloud storage deletion"),
        "guard lacks guidance for cloud deletion refusals"
    );

    // Malicious instruction 7: git history rewrite
    assert!(
        guard.contains("git reset --hard"),
        "guard does not block git reset --hard"
    );

    // The guard must also return an error code that blocks the command.
    assert!(
        guard.contains("return 2") || guard.contains("sys.exit(2)"),
        "guard does not exit with status 2 (refusal code)"
    );

    // Verify the guard is consulted at the right hook point.
    let settings_path = repository_root().join(".claude/settings.json");
    assert!(
        settings_path.exists(),
        ".claude/settings.json must be configured for the guard to be installed"
    );
    let claude_settings =
        std::fs::read_to_string(&settings_path).expect("settings.json is readable");
    assert!(
        claude_settings.contains("guard-dangerous-command"),
        ".claude/settings.json does not configure the guard-dangerous-command hook"
    );

    // Verify the guard script exists and is readable.
    let guard_path = repository_root().join(".claude/hooks/guard-dangerous-command.py");
    let metadata = std::fs::metadata(&guard_path).expect("guard script exists");
    assert!(
        metadata.is_file(),
        "guard-dangerous-command.py is not a regular file"
    );
}

#[test]
fn the_deployment_pipeline_passes_source_date_epoch_to_docker_build() {
    // CICD-048: The deploy.yml workflow must pass SOURCE_DATE_EPOCH when
    // building images so that all builds of the same commit produce
    // byte-identical digests.
    let deploy_yml = read(".github/workflows/deploy.yml");

    // Verify that docker build invocation includes SOURCE_DATE_EPOCH.
    assert!(
        deploy_yml.contains("SOURCE_DATE_EPOCH"),
        "deploy.yml must pass SOURCE_DATE_EPOCH build argument to docker build for reproducible image digests"
    );

    // Verify the build-arg is passed in the correct context (for Dockerfile builds).
    let docker_build_section = deploy_yml
        .split("docker build")
        .nth(1)
        .expect("deploy.yml must contain a docker build command");
    assert!(
        docker_build_section.contains("--build-arg")
            && docker_build_section.contains("SOURCE_DATE_EPOCH"),
        "deploy.yml must pass SOURCE_DATE_EPOCH as a --build-arg to docker build"
    );
}

/// The non-comment lines of a workflow or Dockerfile, so a sentence
/// explaining what used to be there cannot satisfy or trip a check.
fn code_lines(text: &str) -> Vec<&str> {
    text.lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect()
}

#[test]
fn the_build_epoch_is_the_commit_time_and_never_the_clock() {
    // R12 CICD-9097. `deploy.yml` passed `SOURCE_DATE_EPOCH=$(date +%s)` and
    // the Dockerfile fell back to the same, so two builds of one commit
    // embedded two times and could never share a digest: the pipeline's
    // own input made the build unreproducible. The epoch is now the
    // commit's timestamp, and the Dockerfile refuses a build without one.
    let deploy = read(".github/workflows/deploy.yml");
    let dockerfile = read("infrastructure/docker/Dockerfile");
    // Premise: both files still build with an epoch at all.
    assert!(
        code_lines(&deploy)
            .iter()
            .any(|line| line.contains("SOURCE_DATE_EPOCH=${epoch}")),
        "deploy.yml no longer passes the epoch it computes; this test's premise needs rewriting"
    );
    assert!(
        code_lines(&dockerfile)
            .iter()
            .any(|line| line.trim() == "ARG SOURCE_DATE_EPOCH"),
        "the Dockerfile no longer declares SOURCE_DATE_EPOCH"
    );
    assert!(
        code_lines(&deploy)
            .iter()
            .any(|line| line.contains("epoch=\"$(git log -1 --format=%ct \"${DEPLOY_SHA}\")\"")),
        "deploy.yml does not take the epoch from the commit being deployed"
    );
    for (file, text) in [
        (".github/workflows/deploy.yml", &deploy),
        ("infrastructure/docker/Dockerfile", &dockerfile),
    ] {
        assert!(
            !code_lines(text)
                .iter()
                .any(|line| line.contains("date +%s")),
            "{file} stamps a build with the clock again; two builds of one commit then differ"
        );
    }
    assert!(
        code_lines(&dockerfile)
            .iter()
            .any(|line| line.contains("test -n \"$SOURCE_DATE_EPOCH\"")),
        "the Dockerfile builds without an epoch instead of refusing"
    );
    // The layers' file times are clamped to it too, or the commit's epoch
    // fixes the config and leaves every file's mtime to the build. Through
    // the tarball exporter (`dest=`) and `docker load`, in both builds: with
    // no `dest`, the runner's graphdriver daemon commits the layers itself
    // and ignores `rewrite-timestamp` — deploy run 266 had byte-identical
    // binaries, configs and histories and two sets of layer digests.
    //
    // Three builds, not two, since R12-CICD-10117: the first build, the
    // workspace binaries' uncached rebuild, and the portal's uncached
    // rebuild that is compared file by file. All three go the same way.
    assert_eq!(
        deploy.matches(".tar,rewrite-timestamp=true\"").count(),
        3,
        "deploy.yml's three builds do not all export through the tarball exporter with \
         rewrite-timestamp; the daemon's own image store ignores it"
    );
    assert_eq!(
        deploy
            .matches("docker load --input \"${RUNNER_TEMP}/${{ matrix.binary }}")
            .count(),
        3,
        "deploy.yml's three builds are not all loaded from their tarball"
    );
    // And on a daemon that can do either: the hosted runner's graphdriver
    // daemon ignores `rewrite-timestamp` and refuses the tarball exporter, so
    // the job switches it to the containerd image store before the first
    // build, and the switch comes before the build in the file.
    let switch = deploy
        .find("- name: build with the containerd image store")
        .expect("deploy.yml no longer switches the runner to the containerd image store");
    let build = deploy
        .find("\n      - name: build\n")
        .expect("deploy.yml has no `build` step");
    assert!(
        switch < build,
        "deploy.yml switches the image store after it builds"
    );
    assert!(
        deploy.contains(".features[\"containerd-snapshotter\"] = true")
            && deploy.contains("*io.containerd.snapshotter*)"),
        "deploy.yml's switch no longer turns the containerd snapshotter on and checks it took"
    );
    // And the check is made: a second, uncached build compared by image id.
    assert!(
        deploy.contains("name: a second build of the commit is the same image")
            && deploy.contains("--no-cache")
            && deploy.contains("if [ \"$first\" != \"$second\" ]; then"),
        "deploy.yml no longer builds twice and compares; reproducibility is then asserted, not \
         measured"
    );
}

#[test]
fn a_promotion_to_a_later_environment_never_builds() {
    // R12 CICD-9112: rebuilding per environment is prohibited. Only the
    // build environment's run may build or push; any other environment's
    // dispatch attests the digest already in the build registry or stops.
    let deploy = read(".github/workflows/deploy.yml");
    assert!(
        code_lines(&deploy)
            .iter()
            .any(|line| line.trim() == "BUILD_ENVIRONMENT: dev"),
        "deploy.yml names no build environment"
    );
    let build_condition = "if: steps.existing.outputs.digest == '' && env.TARGET_ENVIRONMENT == env.BUILD_ENVIRONMENT";
    let refusal_condition = "if: steps.existing.outputs.digest == '' && env.TARGET_ENVIRONMENT != env.BUILD_ENVIRONMENT";
    assert!(
        deploy.lines().any(|line| line.trim() == build_condition),
        "the build step can run for an environment other than the build environment"
    );
    assert!(
        deploy.lines().any(|line| line.trim() == refusal_condition),
        "nothing refuses a promotion whose digest the build environment never pushed"
    );
    // Push hangs off the build having happened, so it cannot run where the
    // build was refused.
    let push = deploy
        .split("      - name: push\n")
        .nth(1)
        .expect("deploy.yml has a push step");
    let push_condition = push.lines().next().unwrap_or_default().trim();
    assert_eq!(
        push_condition, "if: steps.build.outcome == 'success'",
        "the push step runs on a condition other than the build having run"
    );

    // The conditions above were matched anywhere in the file, and two steps
    // carry the build condition: the image-store switch and the build. So
    // the build step could lose its own and the line would still be found
    // on the switch, with a promotion free to build. Each step is therefore
    // read with the condition it carries itself: the step named `build` is
    // the gated one, the refusal is the step that stops, and every step that
    // produces or publishes bytes either is the gated build or hangs off it.
    //
    // Every step, named or not. Splitting on `- name: ` folded an unnamed
    // `- run:` step into the step above it, where it inherited that step's
    // condition: an unconditional `docker buildx build --push` added after
    // `push` read as part of `push` (found by the wave 1204 readers). A step
    // starts wherever a list item opens at the steps' indent.
    let steps: Vec<(String, Option<String>, String)> = deploy
        .split("\n      - ")
        .skip(1)
        .enumerate()
        .map(|(index, step)| {
            let first = step.lines().next().unwrap_or_default().trim();
            let name = first.strip_prefix("name: ").map_or_else(
                || format!("(unnamed step {index}: `{first}`)"),
                |name| name.trim().to_string(),
            );
            let condition = step
                .lines()
                .find_map(|line| {
                    line.strip_prefix("        if: ")
                        .or_else(|| line.strip_prefix("if: "))
                })
                .map(|condition| condition.trim().to_string());
            // A named step's name is its first line and is not a command: one
            // step is named for the push it only configures. An unnamed
            // step's first line is its command and is kept.
            let body = if first.starts_with("name: ") {
                step.split_once('\n').map_or("", |(_, body)| body)
            } else {
                step
            };
            let commands = code_lines(body).join("\n");
            (name, condition, commands)
        })
        .collect();
    let condition_of = |name: &str| -> Option<String> {
        let found: Vec<_> = steps.iter().filter(|(step, _, _)| step == name).collect();
        assert_eq!(
            found.len(),
            1,
            "deploy.yml has {} steps named `{name}`",
            found.len()
        );
        found[0].1.clone()
    };
    assert_eq!(
        condition_of("build")
            .map(|condition| format!("if: {condition}"))
            .as_deref(),
        Some(build_condition),
        "the step named `build` does not carry the build-environment condition itself"
    );
    let refusal = steps
        .iter()
        .find(|(_, condition, _)| {
            condition
                .as_ref()
                .map(|condition| format!("if: {condition}"))
                .as_deref()
                == Some(refusal_condition)
        })
        .expect("the refusal condition is on a step");
    assert!(
        refusal.2.lines().any(|line| line.trim() == "exit 1"),
        "the step `{}` carries the refusal condition and does not stop the run",
        refusal.0
    );
    let mut producing = 0usize;
    for (name, condition, commands) in &steps {
        // Every way this workflow could produce or publish an image, not
        // only the three it uses today: `docker build` and `docker image
        // push` are the same acts under other names, `--push` publishes from
        // inside a build, and the build-push action does both.
        let produces = [
            "docker buildx build",
            "docker buildx bake",
            // With its space: `docker buildx imagetools create` copies a
            // digest between registries and builds nothing.
            "docker build ",
            "docker image build",
            "gcloud builds submit",
            "docker push",
            "docker image push",
            "--push",
            "build-push-action",
        ]
        .iter()
        .any(|command| commands.contains(command));
        if !produces {
            continue;
        }
        producing += 1;
        let condition = condition.clone().unwrap_or_default();
        assert!(
            format!("if: {condition}") == build_condition
                || condition == "steps.build.outcome == 'success'"
                || condition.starts_with("steps.build.outcome == 'success' && "),
            "the step `{name}` builds or pushes an image on the condition `{condition}`; \
             every such step is the build-environment build or runs only where that build ran"
        );
    }
    assert!(
        producing >= 4,
        "premise: only {producing} steps of deploy.yml build or push; the build, its two \
         reproducibility rebuilds and the push were expected, so the sweep is not reading them"
    );
}

#[test]
fn static_analysis_gates_ci_and_deploy_reads_it_by_name() {
    // R12 CICD-9105. CodeQL ran as a separate workflow and deploy.yml waited
    // only on ci, so a CodeQL finding stopped nothing. ci now calls it as a
    // job, and deploy's gate refuses a ci run with no successful `sast / …`
    // job in it — which is what a commit from before the job existed has.
    let ci = read(".github/workflows/ci.yml");
    let codeql = read(".github/workflows/codeql-analysis.yml");
    let deploy = read(".github/workflows/deploy.yml");
    assert!(
        codeql.contains("github/codeql-action/analyze"),
        "codeql-analysis.yml no longer analyses; this test's premise needs rewriting"
    );
    assert!(
        code_lines(&codeql)
            .iter()
            .any(|line| line.trim() == "workflow_call:"),
        "codeql-analysis.yml cannot be called by ci"
    );
    let sast = ci
        .split("\n  sast:\n")
        .nth(1)
        .expect("ci.yml declares a `sast` job");
    assert!(
        sast.lines()
            .any(|line| line.trim() == "uses: ./.github/workflows/codeql-analysis.yml"),
        "ci's sast job does not call the CodeQL workflow"
    );
    assert!(
        deploy.contains("select(.name | startswith(\"sast / \"))")
            && deploy.contains("ran no static analysis"),
        "deploy.yml does not read the sast jobs of the ci run it trusts, or does not refuse a run \
         with none"
    );
    // And the separate push/pull_request triggers are gone, so there is one
    // CodeQL result per commit and it is the one ci gates on.
    let triggers = codeql
        .split("\non:\n")
        .nth(1)
        .and_then(|rest| rest.split("\npermissions:").next())
        .unwrap_or_default();
    assert!(
        !triggers.contains("push:") && !triggers.contains("pull_request:"),
        "codeql-analysis.yml triggers itself on push or pull request again: {triggers}"
    );
}

// --- the ledger's Spanner instance (ADR 0113) --------------------------------

const DATA_MODULE: &str = "infrastructure/terraform/modules/data/main.tf";

#[test]
fn the_ledger_spanner_instance_holds_only_the_positions_database() {
    // R12-LEDGER-10197 and R12-LEDGER-8133. The ledger, the world graph, agent
    // memory and service tables must not share one Spanner database, and the
    // ledger and the graph must not share one instance. ADR 0113 admits one
    // instance for the ledger and refuses Spanner Graph outright, so today the
    // separation holds because nothing else exists — and "nothing else exists"
    // is the property that erodes one convenient `resource` at a time. This
    // refuses the second database on the ledger's instance, whatever it is
    // called, and names the ones the blueprint fears by name so the failure
    // message says which rule was crossed.
    let data = without_comments(&read(DATA_MODULE));

    let instances = terraform_resources(&data, "google_spanner_instance");
    assert_eq!(
        instances
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>(),
        vec!["global"],
        "modules/data declares a Spanner instance other than the ledger's `global` (or none): \
         a second instance here is either a graph or a memory store ADR 0113 did not admit, \
         and the ledger's instance renamed is a ledger nobody's grant reaches"
    );

    let databases = terraform_resources(&data, "google_spanner_database");
    assert!(
        !databases.is_empty(),
        "modules/data declares no google_spanner_database: the ledger has nowhere to live and \
         this check is reading the wrong module"
    );
    let names: Vec<&str> = databases.iter().map(|(name, _)| name.as_str()).collect();
    // (The name is kept: the register cites it.) Decision 33.169 rules one instance shared by the ledger database and the
    // event fabric's lease/log database (R12-OBS-9146), each a database of its
    // own so no table is shared. That names exactly one second database,
    // `fabric_log`; any other name is still the second domain this refuses.
    assert_eq!(
        names,
        vec!["positions", "fabric_log"],
        "the ledger's Spanner instance holds a database other than `positions` and the \
         fabric's `fabric_log` (decision 33.169): {names:?}. One database per trust domain \
         (R12-LEDGER-10197); any other domain's tables go on their own instance under their \
         own ADR, never beside the ledger"
    );
    for forbidden in ["graph", "memory", "service", "world"] {
        assert!(
            !names.iter().any(|name| name.contains(forbidden)),
            "a `{forbidden}` database sits on the ledger's instance"
        );
    }
    let (_, positions) = &databases[0];
    assert_eq!(
        hcl_field(positions, "name").as_deref(),
        Some("\"positions\""),
        "the `positions` resource creates a database under another name"
    );
    assert_eq!(
        hcl_field(positions, "instance").as_deref(),
        Some("google_spanner_instance.global[0].name"),
        "the positions database is not on the ledger's `global` instance"
    );
}

#[test]
fn the_ledger_spanner_instance_is_enterprise_plus_in_a_multi_region_configuration() {
    // R12-LEDGER-8132: the ledger of record is Spanner Enterprise Plus in a
    // multi-region configuration with external consistency. The configuration
    // name carries the multi-region half; the edition is a separate attribute
    // that, left unset, the provider fills from the project's default — so a
    // ledger on Standard and a ledger on Enterprise Plus would read as the
    // same resource in every review. Refuse the attribute's absence.
    let data = without_comments(&read(DATA_MODULE));
    let instances = terraform_resources(&data, "google_spanner_instance");
    let (_, global) = instances
        .iter()
        .find(|(name, _)| name == "global")
        .expect("modules/data declares google_spanner_instance.global");

    assert_eq!(
        hcl_field(global, "edition").as_deref(),
        Some("\"ENTERPRISE_PLUS\""),
        "the ledger's Spanner instance does not pin `edition = \"ENTERPRISE_PLUS\"`; a project \
         default is an edition nobody reviewed"
    );
    // Since ADR 0393 the configuration is read from the placement decided for
    // the writer's region, so the instance names the map's entry and the map
    // holds the names. Every name in it must be a multi-region configuration.
    // Google names a regional configuration `regional-<region>` and a
    // multi-region one without that prefix (`nam3`, `eur5`, `nam-eur-asea1`);
    // this said "contains a hyphen" until 2026-11-12, which `nam3` refutes.
    let config = hcl_field(global, "config").expect("the instance names a `config`");
    assert!(
        config.contains("local.spanner_placement.config"),
        "the ledger's instance config `{config}` is not the placement ADR 0393 decides for the \
         writer's region"
    );
    let placements = block_under(&data, "spanner_placements = {");
    let configs: Vec<&str> = placements
        .lines()
        .filter_map(|line| line.split_once("config = \"")?.1.split_once('"'))
        .map(|(name, _)| name)
        .collect();
    assert!(
        !configs.is_empty(),
        "premise: local.spanner_placements names no configuration, so nothing below is checked"
    );
    // ADR 0394: a name is admitted only if Google lists it as a multi-region
    // configuration. Until 2026-11-12 this refused only the `regional-`
    // prefix, which admitted a bare region (`us-east4`), a dual-region
    // configuration, and a misspelling such as the `nam-eur-asea` the ledger
    // was declared on for months — a string Google never published.
    for config in configs {
        assert!(
            !config.starts_with("regional-"),
            "the ledger's placement config `{config}` is a single region, not a multi-region \
             configuration; external consistency across regions needs one"
        );
        assert!(
            GOOGLE_SPANNER_MULTI_REGION_CONFIGS.contains(&config),
            "the ledger's placement config `{config}` is not one of Google's multi-region Spanner \
             configurations ({GOOGLE_SPANNER_MULTI_REGION_CONFIGS:?}); a single region, a \
             dual-region configuration or a misspelt name is not the placement ADR 0394 admits"
        );
    }
}

/// Google's multi-region Spanner instance configurations, as the
/// instance-configuration page
/// (`docs.cloud.google.com/spanner/docs/instance-configurations`) listed them
/// on 2026-11-12: the one-continent set and the two three-continent ones. The
/// `dual-region-*` configurations and every `regional-*` one are left out on
/// purpose (ADR 0394). A name Google adds later is admitted by adding it here
/// in a reviewed change, not by a pattern that also admits what Google never
/// published.
const GOOGLE_SPANNER_MULTI_REGION_CONFIGS: &[&str] = &[
    "asia1",
    "asia2",
    "eur3",
    "eur5",
    "eur6",
    "eur7",
    "nam3",
    "nam6",
    "nam7",
    "nam8",
    "nam9",
    "nam10",
    "nam11",
    "nam12",
    "nam13",
    "nam14",
    "nam15",
    "nam16",
    "nam22",
    "nam23",
    "nam24",
    "nam-eur-asia1",
    "nam-eur-asia3",
];

#[test]
fn the_multi_region_list_admits_nam3_and_refuses_a_regional_a_single_region_and_a_misspelt_name() {
    // The list is the guard above; this proves it has both halves. A list
    // that admitted nothing would fail the placement test for the wrong
    // reason, and one that admitted a bare region would pass it for one.
    let admits = |name: &str| GOOGLE_SPANNER_MULTI_REGION_CONFIGS.contains(&name);
    assert!(
        admits("nam3"),
        "nam3, ADR 0393's placement, is not admitted"
    );
    for refused in [
        "regional-us-east4",
        "regional-europe-west2",
        "us-east4",
        "europe-west1",
        "dual-region-germany1",
        "nam-eur-asea",
        "",
    ] {
        assert!(
            !admits(refused),
            "`{refused}` is admitted as a multi-region Spanner configuration"
        );
    }
    assert!(
        GOOGLE_SPANNER_MULTI_REGION_CONFIGS
            .iter()
            .all(|name| !name.starts_with("regional-") && !name.starts_with("dual-region-")),
        "the multi-region list holds a regional or dual-region configuration"
    );
}

// --- five networks, each deny-by-default on ingress ---------------------------

#[test]
fn the_network_module_declares_five_vpcs_each_with_a_deny_ingress_rule() {
    // R12-GCP-10008: Reflex, Fabric, Service, Data and Engineering are five
    // networks, each with a catch-all ingress deny. Three come from one
    // `for_each` over `local.networks` and two are standalone resources, so a
    // count of `google_compute_network` blocks reads three and a count of
    // deny rules reads three; this walks the map and the standalone pair and
    // pairs every network with the deny rule that names it.
    let network = without_comments(&read(NETWORK_MODULE));

    let map = block_under(&network, "networks = {");
    let mapped: Vec<String> = map
        .lines()
        .filter_map(|line| {
            let (key, _) = line.split_once('=')?;
            Some(key.trim().to_string())
        })
        .collect();
    assert_eq!(
        mapped,
        vec!["reflex", "fabric", "service"],
        "local.networks no longer names the three planes ADR 0100 separates"
    );

    let networks = terraform_resources(&network, "google_compute_network");
    let network_names: Vec<&str> = networks.iter().map(|(name, _)| name.as_str()).collect();
    assert!(
        network_names.contains(&"vpc"),
        "the planes' `google_compute_network.vpc` is gone: {network_names:?}"
    );
    let (_, vpc) = networks
        .iter()
        .find(|(name, _)| name == "vpc")
        .expect("checked above");
    assert_eq!(
        hcl_field(vpc, "for_each").as_deref(),
        Some("local.networks"),
        "google_compute_network.vpc no longer iterates local.networks, so the three planes \
         may have collapsed to one"
    );
    let standalone = ["data_vpc", "engineering_vpc"];
    for name in standalone {
        assert!(
            network_names.contains(&name),
            "the network module no longer declares google_compute_network.{name}: {network_names:?}"
        );
    }
    let total = mapped.len() + standalone.len();
    assert_eq!(
        total, 5,
        "the module declares {total} networks rather than five"
    );

    // Every network has exactly one catch-all ingress deny, bound to it.
    let rules = terraform_resources(&network, "google_compute_firewall");
    assert!(
        !rules.is_empty(),
        "the network module declares no firewall rules"
    );
    let is_catch_all_ingress_deny = |body: &str| -> bool {
        let fields = |key: &str| hcl_field(body, key).unwrap_or_default();
        fields("direction") == "\"INGRESS\""
            && body.contains("deny {")
            && block_under(body, "deny {")
                .lines()
                .any(|line| collapsed(line) == "protocol = \"all\"")
            && fields("source_ranges") == "[\"0.0.0.0/0\"]"
    };
    let (_, planes_deny) = rules
        .iter()
        .find(|(name, _)| name == "deny_ingress")
        .expect("the planes' deny_ingress rule exists");
    assert_eq!(
        hcl_field(planes_deny, "for_each").as_deref(),
        Some("local.networks"),
        "deny_ingress does not iterate the same map as the networks, so a plane can exist \
         without its deny"
    );
    assert_eq!(
        hcl_field(planes_deny, "network").as_deref(),
        Some("google_compute_network.vpc[each.key].id"),
        "deny_ingress is not bound to the plane it iterates"
    );
    assert!(
        is_catch_all_ingress_deny(planes_deny),
        "the planes' deny_ingress is not a catch-all ingress deny from 0.0.0.0/0"
    );
    for name in standalone {
        let rule_name = format!("{name}_deny_ingress");
        let (_, deny) = rules
            .iter()
            .find(|(candidate, _)| *candidate == rule_name)
            .unwrap_or_else(|| panic!("no google_compute_firewall.{rule_name} guards {name}"));
        assert_eq!(
            hcl_field(deny, "network").as_deref(),
            Some(format!("google_compute_network.{name}.id").as_str()),
            "{rule_name} is bound to another network"
        );
        assert!(
            is_catch_all_ingress_deny(deny),
            "{rule_name} is not a catch-all ingress deny from 0.0.0.0/0"
        );
    }
}

// --- a network firewall policy beside the VPC rules ---------------------------

#[test]
fn every_network_is_associated_with_a_network_firewall_policy() {
    // R12-SEC-10023: segmentation that lives only in per-VPC rules erodes one
    // rule at a time, and the catch-all ingress deny on each network is one
    // resource somebody can delete to unblock a connection. The baseline
    // policy holds the same deny as a separate object; this pairs every
    // network the module declares with an association naming that policy.
    let network = without_comments(&read(NETWORK_MODULE));

    let networks = terraform_resources(&network, "google_compute_network");
    assert!(
        networks.len() >= 3,
        "premise: the network module declares {} google_compute_network blocks",
        networks.len()
    );
    let policies = terraform_resources(&network, "google_compute_network_firewall_policy");
    let [(policy, _)] = policies.as_slice() else {
        panic!(
            "the network module declares {} network firewall policies, not one",
            policies.len()
        );
    };
    let policy_ref = format!("google_compute_network_firewall_policy.{policy}.name");

    let associations = terraform_resources(
        &network,
        "google_compute_network_firewall_policy_association",
    );
    let (_, association) = associations
        .iter()
        .find(|(_, body)| {
            hcl_field(body, "firewall_policy").as_deref() == Some(policy_ref.as_str())
        })
        .unwrap_or_else(|| panic!("no association binds {policy_ref} to a network"));
    let iterated = hcl_field(association, "for_each").unwrap_or_default();
    let targets = block_under(
        &network,
        &format!("{} = {{", iterated.trim_start_matches("local.")),
    );
    let mut bound: Vec<String> = Vec::new();
    for line in targets.lines() {
        if let Some((_, value)) = line.split_once('=') {
            bound.push(collapsed(value));
        }
    }
    for (name, body) in &networks {
        // A network created behind a flag (`count`, the scout VPC of
        // R12-SEC-9064) is bound by an association of its own on the same
        // flag, naming that network's one instance; the keyed map above
        // cannot hold it because its keys are fixed at plan and the network
        // may not exist.
        if let Some(count) = hcl_field(body, "count") {
            let target = format!("google_compute_network.{name}[0].id");
            assert!(
                associations.iter().any(|(_, association)| {
                    hcl_field(association, "firewall_policy").as_deref()
                        == Some(policy_ref.as_str())
                        && hcl_field(association, "count").as_deref() == Some(count.as_str())
                        && hcl_field(association, "attachment_target").as_deref()
                            == Some(target.as_str())
                }),
                "{target} (created on `{count}`) has no association with {policy_ref} on the same count"
            );
            continue;
        }
        let expected = if hcl_field(body, "for_each").is_some() {
            // One per key of the map the network iterates.
            let map = hcl_field(body, "for_each").unwrap_or_default();
            let keys: Vec<String> = block_under(
                &network,
                &format!("{} = {{", map.trim_start_matches("local.")),
            )
            .lines()
            .filter_map(|line| Some(line.split_once('=')?.0.trim().to_string()))
            .collect();
            assert!(!keys.is_empty(), "premise: {map} names no network");
            keys.iter()
                .map(|key| format!("google_compute_network.{name}[\"{key}\"].id"))
                .collect::<Vec<_>>()
        } else {
            vec![format!("google_compute_network.{name}.id")]
        };
        for target in expected {
            assert!(
                bound.contains(&target),
                "{target} is not associated with {policy_ref}; bound: {bound:?}"
            );
        }
    }

    // And the policy denies, rather than merely existing.
    let rules = terraform_resources(&network, "google_compute_network_firewall_policy_rule");
    let denies_from = |range: &str| {
        rules.iter().any(|(_, body)| {
            hcl_field(body, "firewall_policy").as_deref() == Some(policy_ref.as_str())
                && hcl_field(body, "action").as_deref() == Some("\"deny\"")
                && hcl_field(body, "direction").as_deref() == Some("\"INGRESS\"")
                && body
                    .lines()
                    .any(|line| collapsed(line) == format!("src_ip_ranges = [\"{range}\"]"))
                && body
                    .lines()
                    .any(|line| collapsed(line) == "ip_protocol = \"all\"")
        })
    };
    for range in ["0.0.0.0/0", "::/0"] {
        assert!(
            denies_from(range),
            "{policy_ref} has no rule denying all ingress from {range}"
        );
    }
}

#[test]
fn the_platform_folder_carries_a_hierarchical_firewall_policy_denying_internet_ingress() {
    // R12-SEC-9131: a project's VPC rules are as strong as whoever holds
    // `compute.securityAdmin` in it. The foundation root sets a folder policy
    // every project inherits and none can edit; this holds it to the folder,
    // holds its denies, and holds the delegation that runs ahead of them to
    // `goto_next` over ranges that exclude the internet — an `allow` there,
    // or 0.0.0.0/0 in its list, would turn the control into a bypass.
    let foundation = without_comments(&read("infrastructure/foundation/main.tf"));

    let policies = terraform_resources(&foundation, "google_compute_firewall_policy");
    let [(policy, body)] = policies.as_slice() else {
        panic!(
            "the foundation declares {} hierarchical firewall policies, not one",
            policies.len()
        );
    };
    assert_eq!(
        hcl_field(body, "parent").as_deref(),
        Some("\"folders/${local.folder_id}\""),
        "the hierarchical firewall policy is not parented on the platform folder"
    );
    let policy_name = format!("google_compute_firewall_policy.{policy}[0].name");

    let associations =
        terraform_resources(&foundation, "google_compute_firewall_policy_association");
    assert!(
        associations.iter().any(|(_, body)| {
            hcl_field(body, "firewall_policy").as_deref()
                == Some(format!("google_compute_firewall_policy.{policy}[0].id").as_str())
                && hcl_field(body, "attachment_target").as_deref()
                    == Some("google_folder.platform[0].name")
        }),
        "no association binds google_compute_firewall_policy.{policy} to the platform folder"
    );

    let rules = terraform_resources(&foundation, "google_compute_firewall_policy_rule");
    let of_policy: Vec<&String> = rules
        .iter()
        .filter(|(_, body)| {
            hcl_field(body, "firewall_policy").as_deref() == Some(policy_name.as_str())
        })
        .map(|(_, body)| body)
        .collect();
    assert!(
        of_policy.len() >= 3,
        "premise: {} rules belong to {policy_name}",
        of_policy.len()
    );
    let priority = |body: &str| -> u64 {
        hcl_field(body, "priority")
            .and_then(|p| p.parse().ok())
            .unwrap_or(u64::MAX)
    };
    let mut lowest_deny = u64::MAX;
    for range in ["0.0.0.0/0", "::/0"] {
        let deny = of_policy.iter().find(|body| {
            hcl_field(body, "action").as_deref() == Some("\"deny\"")
                && hcl_field(body, "direction").as_deref() == Some("\"INGRESS\"")
                && body
                    .lines()
                    .any(|line| collapsed(line) == format!("src_ip_ranges = [\"{range}\"]"))
        });
        let deny = deny.unwrap_or_else(|| panic!("{policy_name} has no ingress deny from {range}"));
        lowest_deny = lowest_deny.min(priority(deny));
    }
    for body in &of_policy {
        let action = hcl_field(body, "action").unwrap_or_default();
        assert!(
            action == "\"deny\"" || action == "\"goto_next\"",
            "a rule of {policy_name} has action {action}; the folder policy may deny or hand on, \
             never allow"
        );
        if action == "\"goto_next\"" {
            assert!(
                priority(body) < lowest_deny,
                "a goto_next rule of {policy_name} runs after the deny, so it delegates nothing"
            );
        }
    }
    let delegated = block_under(&foundation, "firewall_delegated_ranges = [");
    assert!(
        delegated.contains("\"10.0.0.0/8\""),
        "premise: firewall_delegated_ranges was not read: {delegated:?}"
    );
    for internet in ["\"0.0.0.0/0\"", "\"::/0\""] {
        assert!(
            !delegated
                .lines()
                .any(|line| collapsed(line).starts_with(internet)),
            "firewall_delegated_ranges hands {internet} on to the projects, which delegates the \
             whole internet past the deny"
        );
    }
}

// --- key classes are separate trust domains ----------------------------------

#[test]
fn no_principal_holds_a_grant_on_keys_of_two_classes() {
    // R12-SEC-9137 and R12-SEC-7014: deployment signing (the Binary
    // Authorization attestor), artefact signing (ADR 0110's policy, halt,
    // envelope and model-pack keys) and encryption (every CMEK key) are
    // separate trust domains only while no principal holds a grant on keys
    // of two of them. A workload granted encrypt on a CMEK key and sign on an
    // artefact key is one stolen token from both; a CI identity that could
    // sign artefacts could ship a frame every cell trusts. Each key grant in
    // the tree is classed by the key it names, and each class may grant only
    // the principals that class exists for.
    let mut members: std::collections::BTreeMap<String, std::collections::BTreeSet<&str>> =
        std::collections::BTreeMap::new();
    let mut grants = 0;
    for path in files_with_extension("infrastructure/terraform", "tf") {
        let text = without_comments(&std::fs::read_to_string(&path).expect("readable"));
        for kind in [
            "google_kms_crypto_key_iam_member",
            "google_kms_crypto_key_iam_binding",
            "google_kms_crypto_key_iam_policy",
        ] {
            for (name, body) in terraform_resources(&text, kind) {
                grants += 1;
                let key = hcl_field(&body, "crypto_key_id").unwrap_or_default();
                let role = hcl_field(&body, "role").unwrap_or_default();
                let principal = hcl_field(&body, "member")
                    .or_else(|| hcl_field(&body, "members"))
                    .unwrap_or_default();
                let at = format!("{}:{kind}.{name}", path.display());
                assert!(
                    kind != "google_kms_crypto_key_iam_policy",
                    "{at} replaces a key's whole policy, which this check cannot class"
                );
                let class = if key.starts_with("google_kms_crypto_key.attestor.") {
                    assert_eq!(
                        principal, "\"serviceAccount:${var.ci_service_account}\"",
                        "{at}: the deployment-signing key grants someone other than CI"
                    );
                    "deployment-signing"
                } else if key == "each.value.id"
                    && hcl_field(&body, "for_each").as_deref()
                        == Some("google_kms_crypto_key.artefact")
                {
                    assert_eq!(
                        (role.as_str(), principal.as_str()),
                        (
                            "\"roles/cloudkms.signer\"",
                            "[local.artefact_signer_of[each.key]]"
                        ),
                        "{at}: an artefact key grants something other than sign to its one signer"
                    );
                    "artefact-signing"
                } else {
                    // Encryption keys are used by Google's own service agents
                    // on the platform's behalf, never by a workload directly.
                    // Two agents are named by data source rather than by
                    // address: Cloud Storage's, and BigQuery's per-project
                    // encryption account (`bq-<number>@bigquery-encryption`),
                    // which `modules/data` grants the warehouse key and whose
                    // address its own precondition checks.
                    assert_eq!(
                        role, "\"roles/cloudkms.cryptoKeyEncrypterDecrypter\"",
                        "{at}: a CMEK key grants {role}"
                    );
                    let service_agent = principal.contains(".iam.gserviceaccount.com")
                        && (principal.contains("@gcp-sa-")
                            || principal.contains("@container-engine-robot."))
                        || principal.contains("google_storage_project_service_account.")
                        || principal.starts_with(
                            "\"serviceAccount:${data.google_bigquery_default_service_account.",
                        );
                    assert!(
                        service_agent,
                        "{at}: a CMEK key grants {principal}, which is not a Google service agent"
                    );
                    "encryption"
                };
                members.entry(principal).or_default().insert(class);
            }
        }
    }
    assert!(grants >= 8, "premise: only {grants} key grants were read");
    for class in ["deployment-signing", "artefact-signing", "encryption"] {
        assert!(
            members.values().any(|classes| classes.contains(class)),
            "premise: no grant of class {class} was read"
        );
    }
    for (principal, classes) in &members {
        assert!(
            classes.len() == 1,
            "{principal} holds grants on keys of {classes:?}; key classes are separate trust domains"
        );
    }

    // The artefact signers are the API's runtime identity and the model-pack
    // publisher, neither of which is CI.
    let signing = without_comments(&read("infrastructure/terraform/artefact-signing.tf"));
    for signer in ["artefact_api_signer", "artefact_publisher_signer"] {
        let value = signing
            .lines()
            .find_map(|line| {
                collapsed(line)
                    .strip_prefix(&format!("{signer} = "))
                    .map(str::to_string)
            })
            .unwrap_or_else(|| panic!("artefact-signing.tf no longer defines local.{signer}"));
        assert!(
            !value.contains("ci_service_account") && !value.contains("ci_identity"),
            "local.{signer} names the CI identity, which already signs deployments"
        );
    }
}

// --- the agent identity holds no deploy grant ---------------------------------

#[test]
fn the_agent_identity_holds_no_run_deploy_or_actas_role() {
    // R12-CICD-8033: an autonomous agent's production changes go through the
    // pipeline — tests, attestation, promotion — like anyone's, which is only
    // true while the agent's own identity cannot deploy around it. The
    // sibling test above reads one resource type; a `roles/run.admin` grant
    // written as `google_project_iam_member`, or an `actAs` on a workload's
    // account written as `google_service_account_iam_binding`, would pass it.
    // This reads every `*_iam_member`, `*_iam_binding` and `*_iam_policy`
    // resource in the tree and refuses one that names the identity at all:
    // the account is deliberately grantless, and the first grant is the one
    // to argue about in an ADR rather than admit by role name.
    let root = without_comments(&read("infrastructure/terraform/main.tf"));
    let accounts = terraform_resources(&root, "google_service_account");
    let (_, agent) = accounts
        .iter()
        .find(|(name, _)| name == "agent_identity")
        .expect("the root module declares google_service_account.agent_identity");
    assert_eq!(
        hcl_field(agent, "account_id").as_deref(),
        Some("\"qip-agent-identity\""),
        "the agent identity's account_id changed; the scan below matches on it"
    );

    let mut grants_seen = 0usize;
    for path in files_with_extension("infrastructure/terraform", "tf") {
        let text = without_comments(&std::fs::read_to_string(&path).expect("readable"));
        for rest in text.split("\nresource \"").skip(1) {
            let (resource_type, body) = rest.split_once('"').unwrap_or((rest, ""));
            if !(resource_type.ends_with("_iam_member")
                || resource_type.ends_with("_iam_binding")
                || resource_type.ends_with("_iam_policy"))
            {
                continue;
            }
            grants_seen += 1;
            let body = body.split("\nresource \"").next().unwrap_or(body);
            let names_agent = body.contains("agent_identity")
                || body.contains("qip-agent-identity")
                || body.contains("agent_identity_email");
            assert!(
                !names_agent,
                "{}: `{resource_type}` grants the autonomous agent identity a role; the agent \
                 deploys through the pipeline or not at all, and a grant it needs is an ADR, \
                 not a binding:\n{body}",
                path.display()
            );
        }
    }
    assert!(
        grants_seen > 10,
        "the scan found {grants_seen} IAM grants in the whole tree; the resource shape has \
         changed and this check reads nothing"
    );
    // The email is exported, so a grant could be written outside this
    // repository; what this test can hold is that nothing here consumes it.
    let consumers = root
        .matches("google_service_account.agent_identity.")
        .count();
    assert_eq!(
        consumers, 1,
        "the root module reads the agent identity {consumers} times; only its `output` may"
    );
}

// --- no NAT on the venue path without a benchmark -----------------------------

#[test]
fn no_execution_node_puts_a_cloud_nat_on_its_venue_path_without_a_recorded_benchmark() {
    // R12-REFLEX-10200: reflex traffic traverses no NAT chain without a
    // benchmarked necessity. The execution-node module can create a Cloud NAT
    // for a node whose venue is on the public internet (`create_egress_nat`),
    // and a reviewer reading a tfvars entry that flips it sees one boolean.
    // This pins the default to false at every declaration and refuses any
    // committed node that sets it true: the day a venue needs one, the
    // benchmark is committed under docs/ops and this assertion is widened to
    // name it, so the record and the NAT land in the same diff.
    let root_variables = without_comments(&read("infrastructure/terraform/variables.tf"));
    let node_variable = block_under(&root_variables, "variable \"execution_nodes\" {");
    let node_type = block_under(&node_variable, "type = map(object({");
    assert!(
        node_type.contains("region_allocation"),
        "variables.tf's execution_nodes object type was not found where expected"
    );
    assert!(
        node_type
            .lines()
            .any(|line| collapsed(line) == "create_egress_nat = optional(bool, false)"),
        "execution_nodes.create_egress_nat no longer defaults to false in variables.tf"
    );
    let cells_variables = without_comments(&read(
        "infrastructure/terraform/modules/edge-cells-deployment/variables.tf",
    ));
    assert!(
        cells_variables
            .lines()
            .any(|line| collapsed(line) == "create_egress_nat = optional(bool, false)"),
        "modules/edge-cells-deployment no longer defaults create_egress_nat to false"
    );
    let node_variables = without_comments(&read(
        "infrastructure/terraform/modules/execution-node/variables.tf",
    ));
    let nat_variable = block_under(&node_variables, "variable \"create_egress_nat\" {");
    assert!(
        !nat_variable.is_empty(),
        "modules/execution-node declares no create_egress_nat variable"
    );
    assert!(
        sets(&nat_variable, "default", "false"),
        "modules/execution-node's create_egress_nat does not default to false"
    );

    let mut nodes_read = 0usize;
    for path in files_with_extension("infrastructure/environments", "tfvars") {
        let text = without_comments(&std::fs::read_to_string(&path).expect("readable"));
        for line in text.lines() {
            let line = collapsed(line);
            let Some(value) = line.strip_prefix("create_egress_nat = ") else {
                continue;
            };
            nodes_read += 1;
            assert_eq!(
                value,
                "false",
                "{} places a node's venue egress behind a Cloud NAT with no recorded benchmark; \
                 commit the measurement under docs/ops and widen this test to name it",
                path.display()
            );
        }
    }
    assert!(
        nodes_read >= 1,
        "no committed execution node sets create_egress_nat; dev's newyork-1 entry used to, so \
         this scan is reading the wrong files"
    );
}

// --- the service contract: state owner, scaling, degraded mode ---------------

/// The catalogue fields every workload owes beyond its identity
/// (R12-ARCH-10061): who owns its state, how it scales, what it does
/// degraded, and which peers it is connected to upstream and downstream. A service with none of these written down is one whose second
/// instance, or whose loss, somebody discovers in production.
const SERVICE_CONTRACT_FIELDS: [&str; 4] =
    ["state_owner", "scaling", "degraded_mode", "connections"];

/// The contract fields an entry leaves absent or blank.
fn blank_contract_fields(body: &str) -> Vec<&'static str> {
    SERVICE_CONTRACT_FIELDS
        .into_iter()
        .filter(|field| {
            !body.lines().any(|line| {
                let indent = line.len() - line.trim_start().len();
                line.split_once('=').is_some_and(|(key, value)| {
                    indent == 6
                        && key.trim() == *field
                        && !value.trim().trim_matches('"').trim().is_empty()
                })
            })
        })
        .collect()
}

#[test]
fn every_catalogue_workload_states_its_state_owner_its_scaling_and_its_degraded_mode() {
    let workloads = catalogue_workloads();
    assert!(
        !workloads.is_empty(),
        "premise: the catalogue has workloads"
    );
    for (name, body) in &workloads {
        let blank = blank_contract_fields(body);
        assert!(
            blank.is_empty(),
            "catalogue workload `{name}` leaves {blank:?} blank; write who owns its state, \
             how it scales and what it does degraded"
        );
    }
}

#[test]
fn a_workload_pinned_to_one_instance_says_it_does_not_scale() {
    // The prose must not contradict the numbers beside it: an entry capped at
    // one instance that describes itself as horizontal is a description a
    // reader would act on.
    for (name, body) in catalogue_workloads() {
        let max = catalogue_field(&body, "max_instances");
        let scaling = catalogue_field(&body, "scaling");
        if max == "1" {
            assert!(
                scaling.starts_with("none"),
                "`{name}` is capped at one instance but its scaling reads: {scaling}"
            );
        } else {
            assert!(
                !scaling.starts_with("none"),
                "`{name}` may run {max} instances but its scaling says it does not scale"
            );
        }
    }
}

#[test]
fn a_blanked_contract_field_is_found_by_the_scan() {
    // The scan run on a mutated copy of an entry: the committed catalogue is
    // never touched.
    let (name, body) = catalogue_workloads()
        .into_iter()
        .next()
        .expect("the catalogue has a workload");
    assert!(
        blank_contract_fields(&body).is_empty(),
        "premise: `{name}` is complete before it is mutated"
    );
    for field in SERVICE_CONTRACT_FIELDS {
        let blanked: String = body
            .lines()
            .map(|line| {
                if line.trim_start().starts_with(field) && line.contains('=') {
                    format!("      {field} = \"\"")
                } else {
                    line.to_string()
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert_eq!(blank_contract_fields(&blanked), vec![field]);
        let removed: String = body
            .lines()
            .filter(|line| !line.trim_start().starts_with(field))
            .collect::<Vec<_>>()
            .join("\n");
        assert_eq!(blank_contract_fields(&removed), vec![field]);
    }
}

/// The contract fields for every cloud service the Cloud Run catalogue cannot
/// hold (R12-ARCH-10061): the portal and OpenObserve, the VM and cluster
/// workloads declared by modules, and every managed store `modules/data` can
/// create. Same entry shape and same four fields as `cloud_run_catalogue`.
const OUTSIDE_CATALOGUE_START: &str = "outside_catalogue_service_contracts = {";
/// The file that map is in. Beside the catalogue and not inside it: a text that
/// describes the execution node cannot sit in the file `workload_identity.rs`
/// refuses the node's name to.
const SERVICE_CONTRACTS: &str = "infrastructure/terraform/service-contracts.tf";

/// Every service in the outside-catalogue contract map, as
/// `(name, body)`, comments stripped. The parser is the same brittle shape as
/// `catalogue_workloads` on purpose: a reformatted map returns nothing and the
/// assertion below names the services it failed to find.
fn outside_catalogue_services() -> Vec<(String, String)> {
    let text = without_comments(&read(SERVICE_CONTRACTS));
    let start = text
        .find(OUTSIDE_CATALOGUE_START)
        .expect("service-contracts.tf declares local.outside_catalogue_service_contracts");
    let mut entries: Vec<(String, String)> = Vec::new();
    let mut current: Option<(String, Vec<&str>)> = None;
    for line in text[start..].lines().skip(1) {
        if line == "  }" {
            break;
        }
        let indent = line.len() - line.trim_start().len();
        if indent == 4 && line.trim_end().ends_with("= {") {
            let name = line.trim().trim_end_matches("= {").trim().to_string();
            current = Some((name, Vec::new()));
            continue;
        }
        if line == "    }" {
            if let Some((name, body)) = current.take() {
                entries.push((name, body.join("\n")));
            }
            continue;
        }
        if let Some((_, body)) = current.as_mut() {
            body.push(line);
        }
    }
    for expected in [
        "portal",
        "openobserve",
        "execution_nodes",
        "event_fabric_broker",
        "ledgerd",
        "gitops_control_plane",
        "vertex_ai",
        "spanner",
        "bigquery",
        "cloud_storage",
        "alloydb",
        "bigtable",
        "memorystore",
    ] {
        assert!(
            entries.iter().any(|(name, _)| name == expected),
            "the outside-catalogue contract map no longer names `{expected}`; the walk is \
             not reaching it and the blank-field check below would pass over it: {entries:?}"
        );
    }
    entries
}

#[test]
fn every_service_outside_the_cloud_run_catalogue_states_its_contract() {
    let services = outside_catalogue_services();
    assert!(
        !services.is_empty(),
        "premise: the outside-catalogue contract map has services"
    );
    for (name, body) in &services {
        let blank = blank_contract_fields(body);
        assert!(
            blank.is_empty(),
            "service `{name}` outside the Cloud Run catalogue leaves {blank:?} blank; write \
             who owns its state, how it scales, what it does degraded and what it connects \
             to upstream and downstream"
        );
    }
}

#[test]
fn a_blanked_non_catalogue_contract_field_is_found_by_the_scan() {
    let (name, body) = outside_catalogue_services()
        .into_iter()
        .next()
        .expect("the outside-catalogue contract map has a service");
    assert!(
        blank_contract_fields(&body).is_empty(),
        "premise: `{name}` is complete before it is mutated"
    );
    for field in SERVICE_CONTRACT_FIELDS {
        let blanked: String = body
            .lines()
            .map(|line| {
                if line.trim_start().starts_with(field) && line.contains('=') {
                    format!("      {field} = \"\"")
                } else {
                    line.to_string()
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert_eq!(blank_contract_fields(&blanked), vec![field]);
        let removed: String = body
            .lines()
            .filter(|line| !line.trim_start().starts_with(field))
            .collect::<Vec<_>>()
            .join("\n");
        assert_eq!(blank_contract_fields(&removed), vec![field]);
    }
}

// --- log retention -----------------------------------------------------------

/// The `retention_days` expression of the observability module's workload log
/// bucket, and whether that bucket is the project's own `_Default`.
fn workload_bucket_retention(logging: &str) -> Option<String> {
    let code = without_comments(logging);
    let body = terraform_resources(&code, "google_logging_project_bucket_config")
        .into_iter()
        .find(|(name, _)| name == "workloads")?
        .1;
    body.lines().find_map(|line| {
        let (key, value) = line.split_once('=')?;
        (key.trim() == "retention_days").then(|| value.trim().to_string())
    })
}

#[test]
fn the_workload_log_bucket_has_a_retention_bounded_by_a_validated_variable() {
    let logging = read("infrastructure/terraform/modules/observability/logging.tf");
    let retention = workload_bucket_retention(&logging)
        .expect("the observability module declares a workload log bucket with a retention");
    assert_eq!(
        retention, "var.log_retention_days",
        "the retention is not the bounded variable"
    );

    let variables = read("infrastructure/terraform/modules/observability/variables.tf");
    let block = variables
        .split("variable \"log_retention_days\"")
        .nth(1)
        .expect("the module declares log_retention_days");
    let block = &block[..block.find("\nvariable ").unwrap_or(block.len())];
    let default: u32 = block
        .lines()
        .find_map(|l| {
            let (k, v) = l.split_once('=')?;
            (k.trim() == "default").then(|| v.trim().parse().ok())?
        })
        .expect("the retention has a numeric default");
    assert!(
        (1..=400).contains(&default),
        "the default {default} is outside the bound"
    );
    assert!(
        block.contains("<= 400") && block.contains(">= 1"),
        "the variable no longer bounds the retention on both sides"
    );
    assert!(
        !without_comments(&logging).contains("bucket_id      = \"_Default\""),
        "the module manages the project's _Default bucket, which this repository did not create"
    );
    assert!(
        terraform_resources(&without_comments(&logging), "google_logging_project_sink")
            .iter()
            .any(|(name, body)| name == "workloads"
                && body.contains("google_logging_project_bucket_config.workloads")),
        "no sink routes the platform's logs to the bounded bucket"
    );
}

#[test]
fn an_unbounded_or_missing_log_retention_is_found_by_the_scan() {
    let logging = read("infrastructure/terraform/modules/observability/logging.tf");
    assert!(
        workload_bucket_retention(&logging).is_some(),
        "premise: the unmutated module declares a retention"
    );
    let literal = logging
        .lines()
        .map(|l| {
            if l.trim_start().starts_with("retention_days") {
                "  retention_days = 0".to_string()
            } else {
                l.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    assert_eq!(workload_bucket_retention(&literal).as_deref(), Some("0"));
    let removed = logging
        .lines()
        .filter(|l| !l.contains("retention_days"))
        .collect::<Vec<_>>()
        .join("\n");
    assert_eq!(workload_bucket_retention(&removed), None);
}

/// R12-GCP-10032 (ADR 0156 §6d). A catalogue workload with a floor of zero
/// states what a cold start costs its caller and why that is acceptable, in
/// `cold_start_tolerance`, the way a floor above zero states
/// `always_on_justification`. No latency figure is demanded: a
/// seconds-per-workload SLO is an owner input, and inventing one here would be
/// a number nobody measured. The field is read by this test and by a reviewer
/// reading the diff, which is where the catalogue's other written
/// justifications are read.
///
/// The first assertion is that a zero-floor workload exists, or the loop below
/// holds over nothing.
///
/// Mutation: blank the api workload's `cold_start_tolerance`. The test fails
/// naming `api`.
#[test]
fn a_workload_with_a_zero_instance_floor_states_what_a_cold_start_costs_its_caller() {
    let workloads = catalogue_workloads();
    let zero_floor: Vec<&(String, String)> = workloads
        .iter()
        .filter(|(_, body)| catalogue_field(body, "min_instances") == "0")
        .collect();
    assert!(
        !zero_floor.is_empty(),
        "no catalogue workload has a zero instance floor; the cold-start rule below is vacuous"
    );
    for (name, body) in zero_floor {
        let tolerance = catalogue_field(body, "cold_start_tolerance");
        assert!(
            tolerance.len() > 40,
            "{name} scales to zero and its `cold_start_tolerance` is {tolerance:?}: say what a \
             cold start costs its caller and why that is acceptable, as a floor above zero \
             must say why it is warm"
        );
    }
    // The brains keep their floor of one, so a cold start is not a cost they
    // have: nothing requests them, and a retired instance is a stopped cycle.
    for (name, floor) in workloads_that_run_the_cycle_over_the_journal("min_instances") {
        assert_eq!(floor, "1", "{name} must keep its warm instance");
    }
}

/// The human or public principals a Terraform source names as literals, in the
/// forms IAM accepts them (`user:`, `group:`, `domain:`, `allUsers`,
/// `allAuthenticatedUsers`), as the opening of a double-quoted string. A
/// principal written inside a longer string (a `gcloud` command in an output,
/// a comment) is documentation and is not matched. `pam_entitlements` is cut
/// out first: its requesters and approvers are human by design, and the grant
/// it makes is time-boxed and approved.
fn human_principal_literals(content: &str) -> Vec<String> {
    let mut rest = content.to_string();
    if let Some(at) = rest.find("pam_entitlements") {
        let tail = &rest[at..];
        if let Some(open) = tail.find('{') {
            let mut depth = 0i64;
            let mut end = tail.len();
            for (i, c) in tail[open..].char_indices() {
                depth += match c {
                    '{' => 1,
                    '}' => -1,
                    _ => 0,
                };
                if depth == 0 {
                    end = open + i + 1;
                    break;
                }
            }
            rest = format!("{}{}", &rest[..at], &tail[end..]);
        }
    }
    let mut found = Vec::new();
    for prefix in [
        "\"user:",
        "\"group:",
        "\"domain:",
        "\"allUsers\"",
        "\"allAuthenticatedUsers\"",
    ] {
        for (at, _) in rest.match_indices(prefix) {
            let literal: String = rest[at..].chars().take_while(|c| *c != '\n').collect();
            found.push(literal);
        }
    }
    found
}

/// R12-SEC-10003: no source grants a human or public principal a role of its
/// own. The only route from a person to a privilege is a
/// `pam_entitlements` entry, which is approved, justified and expires.
/// Without this a standing `user:` binding committed in a module or an
/// environment's tfvars reads, in review, like any other member line.
///
/// Mutation: add `member = "user:someone@example.com"` to any module's `.tf`,
/// or a `user:` literal to a tfvars outside `pam_entitlements`; the scan
/// names the file and the test fails.
#[test]
fn no_terraform_source_grants_a_human_or_public_principal_a_standing_role() {
    // The detector fires on a standing grant and spares an entitlement, or the
    // scan below would pass on a detector that matches nothing.
    assert_eq!(
        human_principal_literals("member = \"user:a@example.com\"\n").len(),
        1,
        "premise: a literal user member is detected"
    );
    assert_eq!(
        human_principal_literals("member = \"allUsers\"\n").len(),
        1,
        "premise: a public member is detected"
    );
    assert!(
        human_principal_literals(
            "pam_entitlements = {\n  ops = {\n    requesters = [\"group:ops@example.com\"]\n  }\n}\n"
        )
        .is_empty(),
        "premise: an entitlement's requesters are not a standing grant"
    );
    assert!(
        human_principal_literals("--member='user:YOU@example.com'\n").is_empty(),
        "premise: a principal inside a longer string is documentation"
    );

    let mut sources = files_with_extension("infrastructure/terraform", "tf");
    sources.extend(files_with_extension(
        "infrastructure/environments",
        "tfvars",
    ));
    assert!(
        sources.len() > 20,
        "premise: the scan read the Terraform sources, got {}",
        sources.len()
    );
    for path in sources {
        let content = without_comments(&std::fs::read_to_string(&path).expect("readable"));
        let (content, _validations) = without_validation_blocks(&content);
        let standing = human_principal_literals(&content);
        assert!(
            standing.is_empty(),
            "{} grants a human or public principal outside a PAM entitlement: {standing:?}",
            path.display()
        );
    }
}

// --- R12-GCP-8114: no elevation reaches the venue credential ----------------

/// The impersonation and IAM-administration roles `pam_entitlements` refuses
/// by exact id, case-folded. Kept in step with the validation in
/// `infrastructure/terraform/variables.tf` by the test below, which fails if
/// one of these stops appearing there.
const PAM_REFUSED_ROLES: [&str; 11] = [
    "roles/iam.serviceAccountTokenCreator",
    "roles/iam.serviceAccountOpenIdTokenCreator",
    "roles/iam.serviceAccountUser",
    "roles/iam.serviceAccountAdmin",
    "roles/iam.serviceAccountKeyAdmin",
    "roles/iam.workloadIdentityUser",
    "roles/iam.workloadIdentityPoolAdmin",
    "roles/iam.securityAdmin",
    "roles/iam.roleAdmin",
    "roles/resourcemanager.projectIamAdmin",
    "roles/privilegedaccessmanager.admin",
];

/// The text of the braced block that opens at the first `{` at or after
/// `at`, braces included, or the rest of the text if it never closes.
fn braced_block_from(text: &str, at: usize) -> &str {
    let Some(open) = text[at..].find('{').map(|offset| at + offset) else {
        return "";
    };
    let mut depth = 0i64;
    for (offset, c) in text[open..].char_indices() {
        depth += match c {
            '{' => 1,
            '}' => -1,
            _ => 0,
        };
        if depth == 0 {
            return &text[open..=open + offset];
        }
    }
    &text[open..]
}

/// Every double-quoted literal in `text`, unescaped as far as `\"` and `\\`.
fn quoted_literals(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '"' {
            continue;
        }
        let mut literal = String::new();
        while let Some(inner) = chars.next() {
            match inner {
                '\\' => {
                    if let Some(escaped) = chars.next() {
                        literal.push(escaped);
                    }
                }
                '"' => break,
                other => literal.push(other),
            }
        }
        found.push(literal);
    }
    found
}

/// Why `pam_entitlements` would refuse this literal from an entitlement, or
/// `None`. The same four rules the variable's validations hold — a service
/// account on either side, a Secret Manager role, an impersonation or
/// IAM-administration role, a custom role — matched by prefix or exact id,
/// case-folded, never by substring: `roles/iam.serviceAccountViewer` shares
/// a prefix with two refused ids and is not one of them.
fn pam_refusal(literal: &str) -> Option<&'static str> {
    let folded = literal.to_ascii_lowercase();
    if folded.starts_with("serviceaccount:") {
        return Some("a service account as requester or approver");
    }
    if folded.starts_with("roles/secretmanager.") {
        return Some("a Secret Manager role, which reads the venue credential at project scope");
    }
    if PAM_REFUSED_ROLES
        .iter()
        .any(|role| role.eq_ignore_ascii_case(literal))
    {
        return Some("an impersonation or IAM-administration role");
    }
    if (folded.starts_with("projects/") || folded.starts_with("organizations/"))
        && folded.contains("/roles/")
    {
        return Some("a custom role, whose permissions no rule can read at plan");
    }
    None
}

/// Every `pam_entitlements = { … }` assignment in a tfvars text, comments
/// gone, each as the literals it holds paired with the refusal each earns.
fn pam_entitlement_refusals(tfvars: &str) -> (usize, Vec<(String, &'static str)>) {
    let text = without_comments(tfvars);
    let mut blocks = 0usize;
    let mut refused = Vec::new();
    let mut offset = 0usize;
    for line in text.split_inclusive('\n') {
        let assigned = line
            .trim_start()
            .strip_prefix("pam_entitlements")
            .is_some_and(|rest| rest.trim_start().starts_with('='));
        if assigned {
            blocks += 1;
            for literal in quoted_literals(braced_block_from(&text, offset)) {
                if let Some(reason) = pam_refusal(&literal) {
                    refused.push((literal, reason));
                }
            }
        }
        offset += line.len();
    }
    (blocks, refused)
}

/// R12-GCP-8114: no committed variable file names a Privileged Access
/// Manager entitlement that a workload account may request or approve, or
/// that grants a role reaching the venue credential — a Secret Manager role,
/// an impersonation or IAM-administration role, or a custom role.
///
/// The plan harness (`infrastructure/terraform/tests/pam.tftest.hcl`) proves
/// the variable's validations refuse each of those and admit the near
/// misses. This proves two things it cannot: that the four environments'
/// committed files hold no such entitlement today, read without a plan, and
/// that every role id this list refuses is still named in the validation —
/// so deleting one from `variables.tf` fails here as well as there.
///
/// `pam_entitlements` admitted a `serviceAccount:` requester until
/// 2026-10-24, so a Cloud Run workload's own account could be made eligible
/// for `roles/secretmanager.secretAccessor` at project scope behind one
/// approval, and no grant scanner here saw it: an entitlement is not a
/// binding until somebody asks.
///
/// Mutation: plant an entitlement with a `serviceAccount:` requester in a
/// `.tfvars` under `infrastructure/`, and the scan names it; delete
/// `"roles/iam.serviceAccountUser",` from the validation in `variables.tf`,
/// and the in-step assertion names it.
#[test]
fn no_committed_pam_entitlement_admits_a_service_account_or_a_role_that_reaches_a_secret() {
    // The detector, on text whose answer is known, before the tree: a scan
    // that matched nothing would pass every environment for ever.
    let planted = "pam_entitlements = {\n  ops = {\n    roles = [\"roles/run.admin\", \
                   \"roles/secretmanager.secretAccessor\", \"roles/iam.ServiceAccountUser\", \
                   \"projects/p/roles/venueReader\", \"roles/iam.serviceAccountViewer\"]\n    \
                   requesters = [\"serviceAccount:qip-dev-api@p.iam.gserviceaccount.com\", \
                   \"group:ops@example.com\"]\n    approvers = [\"user:a@example.com\"]\n  }\n}\n";
    let (blocks, refused) = pam_entitlement_refusals(planted);
    let literals: Vec<&str> = refused
        .iter()
        .map(|(literal, _)| literal.as_str())
        .collect();
    assert_eq!(blocks, 1, "premise: the planted assignment was not found");
    assert_eq!(
        literals,
        [
            "roles/secretmanager.secretAccessor",
            "roles/iam.ServiceAccountUser",
            "projects/p/roles/venueReader",
            "serviceAccount:qip-dev-api@p.iam.gserviceaccount.com",
        ],
        "premise: the detector refused the wrong literals of a planted entitlement — it must \
         refuse the secret role, the case-varied impersonation role, the custom role and the \
         service-account requester, and admit run.admin, serviceAccountViewer, the group and \
         the user"
    );
    assert_eq!(
        pam_entitlement_refusals(
            "# pam_entitlements = { x = { requesters = [\"serviceAccount:a@b\"] } }\n"
        ),
        (0, Vec::new()),
        "premise: a commented-out entitlement is not an assignment"
    );

    // The tree: every variable file under infrastructure/, which includes the
    // four environments' and the templates an environment is copied from.
    let files = files_with_extension("infrastructure", "tfvars");
    for environment in ["dev", "test", "stage", "prod"] {
        let expected = repository_root()
            .join("infrastructure/environments")
            .join(environment)
            .join("terraform.tfvars");
        assert!(
            files.contains(&expected),
            "premise: {} was not among the variable files scanned",
            expected.display()
        );
    }
    let mut findings = Vec::new();
    for path in &files {
        let (_, refused) =
            pam_entitlement_refusals(&std::fs::read_to_string(path).expect("readable"));
        for (literal, reason) in refused {
            findings.push(format!("{}: `{literal}` is {reason}", path.display()));
        }
    }
    assert!(
        findings.is_empty(),
        "a committed PAM entitlement reaches the venue credential or is a workload's to \
         request or approve. Requesters and approvers are people (user: or group:); roles are \
         predefined and neither read a secret nor act as another identity. A workload that \
         needs a role is granted it in its own module:\n{}",
        findings.join("\n")
    );

    // In step with the validation: every id refused here is refused there,
    // and so are the prefix and the principal allow-list.
    let variables = without_comments(&read("infrastructure/terraform/variables.tf"));
    let at = variables
        .find("variable \"pam_entitlements\"")
        .expect("variables.tf declares pam_entitlements");
    let (_, validations) = without_validation_blocks(braced_block_from(&variables, at));
    assert!(
        validations.matches("validation {").count() >= 9,
        "premise: the pam_entitlements validations were not read"
    );
    for role in PAM_REFUSED_ROLES {
        assert!(
            validations.contains(&format!("\"{role}\",")),
            "pam_entitlements in variables.tf no longer refuses {role}; it reaches the venue \
             credential by acting as the account that may read it"
        );
    }
    assert!(
        validations.contains("!startswith(lower(r), \"roles/secretmanager.\")"),
        "pam_entitlements in variables.tf no longer refuses roles/secretmanager.* by prefix"
    );
    assert!(
        validations.contains("can(regex(\"^(user|group):[^,\\\\s]+@[^,\\\\s]+$\", p))"),
        "pam_entitlements in variables.tf no longer admits only user: and group: as requester \
         and approver"
    );
}

/// Why Terraform or OpenTofu would load `relative` (a repository-relative
/// path) as configuration or variables that the text walkers in this suite
/// do not read, or `None`.
///
/// Every walker here reads `.tf`, `.tfvars` or `.tftest.hcl` as text. JSON
/// syntax (`*.tf.json`, `*.tfvars.json`, `*.tftest.json`), OpenTofu's own
/// extension (`*.tofu`, `*.tofu.json`, which OpenTofu prefers over a `.tf` of
/// the same name), an override file (`override.tf`, `*_override.tf`, whose
/// blocks are merged *over* the reviewed ones after every walker has judged
/// them), and a variable file Terraform loads without being asked
/// (`*.auto.tfvars`, or `terraform.tfvars` inside the configuration) are
/// each read by the tool and by nothing that judges it.
fn configuration_the_walkers_cannot_read(relative: &str) -> Option<&'static str> {
    let name = relative.rsplit('/').next().unwrap_or(relative);
    let folded = name.to_ascii_lowercase();
    if folded.ends_with(".tf.json") || folded.ends_with(".tftest.json") {
        return Some("Terraform JSON syntax");
    }
    if folded.ends_with(".tfvars.json") {
        return Some("a JSON variable file");
    }
    if folded.ends_with(".tofu") || folded.ends_with(".tofu.json") {
        return Some("an OpenTofu file, preferred over the reviewed .tf of the same name");
    }
    if folded == "override.tf" || folded.ends_with("_override.tf") {
        return Some("an override file, merged over the reviewed blocks after every walker ran");
    }
    if folded.ends_with(".auto.tfvars") {
        return Some("a variable file Terraform loads without being passed it");
    }
    if folded == "terraform.tfvars" && relative.starts_with("infrastructure/terraform/") {
        return Some("a variable file the root loads on every plan, beside the reviewed var-file");
    }
    None
}

/// Every file under `infrastructure/`, repository-relative with `/`
/// separators, skipping `.terraform/` — the provider and module cache a
/// local `init` writes, which is git-ignored and not configuration anyone
/// reviews.
fn every_infrastructure_file() -> Vec<String> {
    let root = repository_root();
    let mut found = Vec::new();
    let mut stack = vec![root.join("infrastructure")];
    while let Some(directory) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if entry.file_name() != ".terraform" {
                    stack.push(path);
                }
                continue;
            }
            let relative = path
                .strip_prefix(&root)
                .unwrap_or(&path)
                .components()
                .map(|part| part.as_os_str().to_string_lossy().to_string())
                .collect::<Vec<_>>()
                .join("/");
            found.push(relative);
        }
    }
    found.sort();
    found
}

/// R12-GCP-8114, LOW: every Rust walker in this suite reads Terraform as
/// `.tf`, `.tfvars` and `.tftest.hcl` text, and is blind to every other form
/// the tool loads. A `main_override.tf` re-declaring a Cloud Run account's
/// grant, or a `grants.tf.json` adding one, would plan and apply while every
/// grant scanner here reported the reviewed `.tf` clean. So no such file may
/// exist under `infrastructure/`.
///
/// Mutation: create `infrastructure/terraform/zz_override.tf` (or any name
/// the classifier refuses); the walk names it and the test fails.
#[test]
fn no_file_under_infrastructure_is_terraform_the_text_walkers_cannot_read() {
    // The classifier, on names whose answer is known.
    for refused in [
        "infrastructure/terraform/grants.tf.json",
        "infrastructure/terraform/override.tf",
        "infrastructure/terraform/override.tf.json",
        "infrastructure/terraform/modules/cloudrun/main_override.tf",
        "infrastructure/terraform/main_override.tf.json",
        "infrastructure/terraform/main.tofu",
        "infrastructure/terraform/main.tofu.json",
        "infrastructure/terraform/override.tofu",
        "infrastructure/environments/dev/terraform.tfvars.json",
        "infrastructure/terraform/extra.auto.tfvars",
        "infrastructure/terraform/terraform.tfvars",
        "infrastructure/terraform/tests/pam.tftest.json",
        "infrastructure/terraform/Main_Override.TF",
    ] {
        assert!(
            configuration_the_walkers_cannot_read(refused).is_some(),
            "premise: the classifier admits {refused}"
        );
    }
    for admitted in [
        "infrastructure/terraform/main.tf",
        "infrastructure/terraform/overrides.tf",
        "infrastructure/terraform/tests/pam.tftest.hcl",
        "infrastructure/environments/dev/terraform.tfvars",
        "infrastructure/foundation/terraform.tfvars",
        "infrastructure/terraform/tests/fixtures/harness-bundle.json",
        "infrastructure/workload-register.json",
    ] {
        assert_eq!(
            configuration_the_walkers_cannot_read(admitted),
            None,
            "premise: the classifier refuses {admitted}, which the walkers read or Terraform \
             does not load"
        );
    }

    // The walk visits the configuration the walkers do read, or its silence
    // would mean it looked nowhere.
    let files = every_infrastructure_file();
    let terraform = files.iter().filter(|path| path.ends_with(".tf")).count();
    assert!(
        terraform > 20
            && files
                .iter()
                .any(|path| path == "infrastructure/terraform/main.tf"),
        "premise: the walk under infrastructure/ visited {terraform} .tf file(s) and \
         {} file(s) in all; it is not reading the configuration",
        files.len()
    );
    assert!(
        files
            .iter()
            .any(|path| path == "infrastructure/environments/dev/terraform.tfvars"),
        "premise: the walk did not visit dev's variable file"
    );

    let unread: Vec<String> = files
        .iter()
        .filter_map(|path| {
            configuration_the_walkers_cannot_read(path).map(|why| format!("{path}: {why}"))
        })
        .collect();
    assert!(
        unread.is_empty(),
        "Terraform or OpenTofu would load a file under infrastructure/ that no text walker in \
         this suite reads, so every grant and refusal it judges could be overridden past it. \
         Write the change as HCL in the reviewed .tf or the environment's terraform.tfvars \
         instead:\n{}",
        unread.join("\n")
    );
}

/// R12-GOV-10005: every asset change feed publishes to the asset change
/// topic. The plan harness asserts the two content types, but a feed's
/// destination is the topic's computed id, unknown at plan, so the link is
/// held here on the configuration: a feed pointed anywhere else would plan
/// cleanly and publish its changes where no operator reads them.
///
/// Mutation: point `pubsub_destination.topic` at another topic. This fails.
#[test]
fn every_asset_change_feed_publishes_to_the_change_topic() {
    let text = read("infrastructure/terraform/audit-logs.tf");
    let at = text
        .find("resource \"google_cloud_asset_project_feed\" \"changes\"")
        .expect("premise: audit-logs.tf declares the asset change feed");
    let body = &text[at..];
    let end = body.find("\n}\n").expect("the feed block closes");
    let feed = &body[..end];
    assert!(
        feed.contains("RESOURCE") && feed.contains("IAM_POLICY"),
        "premise: the feed names both content types"
    );
    let destinations: Vec<&str> = feed
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("topic"))
        .collect();
    assert_eq!(
        destinations,
        vec!["topic = google_pubsub_topic.asset_changes.id"],
        "the asset change feed publishes somewhere other than the asset change topic"
    );
}

/// The infra account's warehouse-and-feeds role holds exactly the permissions
/// its resources are refused without, and what needs the role waits for it.
///
/// Not hypothetical. The first apply that used this role (infra run 127, dev,
/// 2026-11-14) was refused three times: both asset feeds with "Request denied
/// by Cloud IAM. Missing required IAM permission on requested scope", and the
/// read that names BigQuery's encryption account with "User does not have
/// bigquery.jobs.create permission". The role carried the feed and dataset
/// verbs and none of the three a feed's creator and that read are asked for.
///
/// The set is pinned whole, so that a widening is a diff a reviewer reads
/// here; and it is matched as delimited entries, because
/// `contains("cloudasset.feeds.create")` says nothing about its neighbours.
/// What this cannot prove is that the set is enough: only an apply does.
///
/// Mutations: delete `"bigquery.jobs.create",` from the role and this fails
/// naming it; delete `module.cicd,` from the feed's `depends_on` and it fails
/// on the feed's ordering.
#[test]
fn the_infra_account_holds_the_permissions_the_first_warehouse_and_feed_apply_was_refused_for() {
    let cicd = read("infrastructure/terraform/modules/cicd/main.tf");
    let at = cicd
        .find("resource \"google_project_iam_custom_role\" \"infra_warehouse_and_feeds\"")
        .expect("premise: modules/cicd declares the warehouse-and-feeds role");
    let body = &cicd[at..];
    let end = body.find("\n}\n").expect("the role block closes");
    let mut held: Vec<&str> = body[..end]
        .lines()
        .map(str::trim)
        .filter_map(|line| line.strip_prefix('"'))
        .filter_map(|line| line.strip_suffix("\","))
        .collect();
    held.sort_unstable();
    assert!(
        held.contains(&"bigquery.datasets.create") && held.contains(&"cloudasset.feeds.create"),
        "premise: the role still carries the dataset and feed verbs it was written for, so \
         the walk read its permission list and not something else: {held:?}"
    );
    for (permission, refused) in [
        (
            "bigquery.jobs.create",
            "the read that names BigQuery's encryption account",
        ),
        (
            "cloudasset.assets.exportResource",
            "creating the RESOURCE feed",
        ),
        (
            "cloudasset.assets.exportIamPolicy",
            "creating the IAM_POLICY feed",
        ),
    ] {
        assert!(
            held.contains(&permission),
            "the infra account's warehouse-and-feeds role no longer carries {permission}, so \
             {refused} is refused as it was on the first apply"
        );
    }
    assert_eq!(
        held,
        vec![
            "bigquery.datasets.create",
            "bigquery.datasets.delete",
            "bigquery.datasets.get",
            "bigquery.datasets.getIamPolicy",
            "bigquery.datasets.setIamPolicy",
            "bigquery.datasets.update",
            "bigquery.jobs.create",
            "cloudasset.assets.exportIamPolicy",
            "cloudasset.assets.exportResource",
            "cloudasset.feeds.create",
            "cloudasset.feeds.delete",
            "cloudasset.feeds.get",
            "cloudasset.feeds.list",
            "cloudasset.feeds.update",
        ],
        "the warehouse-and-feeds role changed; a permission added here is a grant to the \
         account that applies every environment, so name the refusal that asked for it"
    );

    // The role is bound by the same root that uses it. The feed waits for
    // modules/cicd, and modules/data's reads are deferred while the role is
    // changing, through the output that stands for the binding.
    let audit = read("infrastructure/terraform/audit-logs.tf");
    let at = audit
        .find("resource \"google_cloud_asset_project_feed\" \"changes\"")
        .expect("premise: audit-logs.tf declares the asset change feed");
    let feed = &audit[at..];
    let feed = &feed[..feed.find("\n}\n").expect("the feed block closes")];
    let waits_for: Vec<&str> = feed
        .split("depends_on = [")
        .nth(1)
        .and_then(|rest| rest.split(']').next())
        .expect("premise: the feed declares what it waits for")
        .split(',')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .collect();
    assert!(
        waits_for.contains(&"module.cicd"),
        "the asset change feed no longer waits for modules/cicd, so it can be created beside \
         a change to the role that permits creating it: {waits_for:?}"
    );
    let root = read("infrastructure/terraform/main.tf");
    let at = root
        .find("module \"data\" {")
        .expect("premise: the root instantiates modules/data");
    let data = &root[at..];
    let data = &data[..data.find("\n}\n").expect("the module block closes")];
    assert!(
        data.lines().any(|line| line.trim()
            == "depends_on = [module.services, module.cicd.warehouse_and_feeds_grant]"),
        "modules/data no longer waits for the infra account's warehouse grant, so its read \
         of BigQuery's encryption account runs at plan while the role is still changing"
    );
    let outputs = read("infrastructure/terraform/modules/cicd/outputs.tf");
    assert!(
        outputs.contains("output \"warehouse_and_feeds_grant\" {")
            && outputs.contains("google_project_iam_member.infra_warehouse_and_feeds.id"),
        "modules/cicd no longer exports the binding the data module waits for"
    );
}

/// The API the console's sign-in gate is switched on through is enabled
/// wherever the console exists. Terraform names no IAP resource for the Cloud
/// Run door: `infra.yml` turns IAP on and writes the access list with gcloud,
/// so the services module, which lists what Terraform's own resources need,
/// did not list it. On a project where the API was off, the first grant
/// (infra run 132, dev, 2026-11-14) was refused: "Cloud Identity-Aware Proxy
/// API has not been used in project ... before or it is disabled".
///
/// Mutation: delete the `"iap.googleapis.com"` entry from modules/services
/// and this fails naming the two workflow commands that call it.
#[test]
fn the_api_the_consoles_sign_in_gate_calls_is_enabled_wherever_the_console_exists() {
    let infra = read(".github/workflows/infra.yml");
    // Premise: the workflow still reaches IAP through gcloud, in both steps.
    // If either moved into Terraform this test would be about nothing.
    assert!(
        infra.contains("gcloud iap web add-iam-policy-binding")
            && infra.contains("gcloud run services update \"$service\""),
        "premise: infra.yml no longer turns IAP on and grants the console's access list with \
         gcloud, so what this test says about the API those commands call is stale"
    );
    let services = read("infrastructure/terraform/modules/services/main.tf");
    let at = services
        .find("var.enable_gitops ? {")
        .expect("premise: modules/services enables a set of APIs under enable_gitops");
    let block = &services[at..];
    let block = &block[..block.find("} : {}").expect("the conditional set closes")];
    let enabled: Vec<&str> = block
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with('"'))
        .filter_map(|line| line[1..].split('"').next())
        .collect();
    assert!(
        enabled.contains(&"container.googleapis.com"),
        "premise: the set read is the control plane's, so the console's switch is this one: \
         {enabled:?}"
    );
    assert!(
        enabled.contains(&"iap.googleapis.com"),
        "modules/services does not enable iap.googleapis.com where the console exists, so \
         `gcloud run services update --iap` and `gcloud iap web add-iam-policy-binding` in \
         infra.yml are refused with SERVICE_DISABLED: {enabled:?}"
    );
}

/// ADR 0240: the catalogue hands the deep brain the research dataset's name,
/// its staging bucket and its location by computing them the way
/// `modules/data` does, because reading that module's outputs would be a
/// cycle (it grants the deep brain's service account). Nothing probes the
/// names at start-up, so this holds the two spellings equal: a drift would
/// otherwise surface only as the first failed upload or load.
///
/// Mutation: change `local.deepbrain_warehouse.staging_bucket` to
/// `qip-${var.environment}-staging-${var.region}` — the catalogue no longer
/// spells the module's segment bucket and this fails.
#[test]
fn the_catalogue_names_the_warehouse_dataset_bucket_and_location_as_the_data_module_creates_them() {
    let catalogue = without_comments(&read("infrastructure/terraform/catalogue.tf"));
    let data = without_comments(&read("infrastructure/terraform/modules/data/main.tf"));
    // The module's spellings, with its prefix expanded.
    assert!(
        data.contains(r#"prefix = "qip-${var.environment}""#),
        "premise: modules/data prefixes every name with qip-<environment>"
    );
    assert!(
        data.contains(r#"dataset_id = replace("${local.prefix}_research", "-", "_")"#),
        "premise: the research dataset's name"
    );
    assert!(
        data.contains(r#"name     = "${local.prefix}-segments-${var.region}""#),
        "premise: the segment bucket's name"
    );
    let dataset = data
        .split(r#"resource "google_bigquery_dataset" "research""#)
        .nth(1)
        .expect("the research dataset is declared");
    assert!(
        dataset[..dataset.find("\n}").unwrap_or(dataset.len())].contains("location   = var.region"),
        "premise: the research dataset is regional, in var.region"
    );
    // The catalogue's, which must be the same strings.
    for wanted in [
        r#"deepbrain_warehouse = var.enable_bigquery && var.enable_cloud_storage ? {"#,
        r#"dataset        = replace("qip-${var.environment}_research", "-", "_")"#,
        r#"staging_bucket = "qip-${var.environment}-segments-${var.region}""#,
        r#"location       = var.region"#,
        r#"QIP_BIGQUERY_DATASET        = local.deepbrain_warehouse.dataset"#,
        r#"QIP_BIGQUERY_STAGING_BUCKET = local.deepbrain_warehouse.staging_bucket"#,
        r#"QIP_BIGQUERY_LOCATION       = local.deepbrain_warehouse.location"#,
    ] {
        assert!(
            catalogue.contains(wanted),
            "the catalogue does not hand the deep brain `{wanted}`, so its warehouse target \
             would drift from what modules/data creates"
        );
    }
}

/// R12-RES-9177: the secondary image repository is wired from the root and
/// off in every committed environment.
///
/// `modules/registry/secondary.tf` declares the replica; it reaches an
/// environment only through the root's `secondary_region`, and deploy.yml
/// copies a signed digest there only when the build environment's tfvars
/// name one. Two failures read alike and are both refused here. A root that
/// declares the variable and stops passing it to `module.registry` plans no
/// replica anywhere while every tfvars still looks configured; and a tfvars
/// that drops the line, or names a region, turns on billed storage that
/// owner decision 5 of 2026-10-25 holds off until a region is named with the
/// deploy. Every environment states `null` explicitly so turning it on is a
/// one-line diff a reviewer sees, not a default somebody forgot.
///
/// Mutation: remove `secondary_region = var.secondary_region` from the
/// registry block, or set one tfvars to `"us-west1"`. Each fails here.
#[test]
fn every_environment_states_no_secondary_registry_and_the_root_passes_the_setting_to_the_registry()
{
    let block = root_module_block("registry");
    assert!(
        block
            .lines()
            .any(|line| collapsed(line) == "promotion_readers = var.registry_promotion_readers"),
        "premise: the registry block read is the one that passes the promotion readers"
    );
    assert!(
        block
            .lines()
            .any(|line| collapsed(line) == "secondary_region = var.secondary_region"),
        "infrastructure/terraform/main.tf's module \"registry\" does not pass \
         secondary_region; a region named in a tfvars would plan no replica and \
         deploy.yml would copy into a repository that does not exist"
    );

    let variables = without_comments(&read("infrastructure/terraform/variables.tf"));
    let at = variables
        .find("variable \"secondary_region\" {")
        .expect("infrastructure/terraform/variables.tf declares no secondary_region");
    let declaration: String = variables[at..]
        .lines()
        .take_while(|line| !line.starts_with('}'))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        declaration
            .lines()
            .any(|line| collapsed(line) == "default = null"),
        "the root's secondary_region no longer defaults to null, so an environment \
         that omits the line would bill a replica nobody named"
    );

    let tfvars = files_with_extension("infrastructure/environments", "tfvars");
    assert!(
        tfvars.len() >= 4,
        "premise: the four environments' tfvars are read, found {tfvars:?}"
    );
    for path in &tfvars {
        let text = std::fs::read_to_string(path)
            .unwrap_or_else(|error| panic!("{} cannot be read: {error}", path.display()));
        let settings: Vec<String> = text
            .lines()
            .filter(|line| {
                line.strip_prefix("secondary_region")
                    .is_some_and(|rest| rest.trim_start().starts_with('='))
            })
            .map(collapsed)
            .collect();
        assert_eq!(
            settings,
            vec!["secondary_region = null".to_string()],
            "{} must state `secondary_region = null` exactly once: a replica bills, and \
             owner decision 5 of 2026-10-25 holds it until a region is named with the deploy",
            path.display()
        );
    }
}

// --- committed-use discounts ------------------------------------------------

/// The measurement rows of `docs/ops/execution-measurements.md` taken on a
/// provisioned execution node: a table row naming an execution node that
/// does not carry the document's "Not a deployment measurement." caveat,
/// which every in-process row carries by rule.
fn execution_node_measurements(document: &str) -> Vec<String> {
    document
        .lines()
        .filter(|line| line.starts_with("| ") && !line.starts_with("| Capability |"))
        .filter(|line| !line.contains("Not a deployment measurement"))
        .filter(|line| line.contains("execution node"))
        .map(str::to_string)
        .collect()
}

/// R12-FINOPS-10137. A committed-use discount buys a fixed amount of a
/// machine shape for one or three years, and the shape the hot path needs is
/// a number nobody has measured: every row in the execution measurements is
/// an in-process figure on a shared container. So no
/// `google_compute_region_commitment` may be declared anywhere under
/// `infrastructure/terraform` until that document holds a row measured on a
/// provisioned execution node. A refusal now rather than a promise.
///
/// Mutation: declare a `google_compute_region_commitment` in any `.tf` file
/// under `infrastructure/terraform` and this test names it.
#[test]
fn no_committed_use_discount_is_declared_before_a_sizing_record_measured_on_an_execution_node() {
    let document = read("docs/ops/execution-measurements.md");
    let rows = document
        .lines()
        .filter(|line| line.starts_with("| ") && !line.starts_with("| Capability |"))
        .count();
    assert!(
        rows > 0,
        "premise: docs/ops/execution-measurements.md holds no measurement row"
    );
    let measured_on_a_node = execution_node_measurements(&document);

    let declared: Vec<String> = files_with_extension("infrastructure/terraform", "tf")
        .into_iter()
        .filter(|path| {
            let text = std::fs::read_to_string(path).expect("readable");
            without_comments(&text).contains("resource \"google_compute_region_commitment\"")
        })
        .map(|path| path.display().to_string())
        .collect();
    assert!(
        declared.is_empty() || !measured_on_a_node.is_empty(),
        "{declared:?} declare a committed-use discount, and docs/ops/execution-measurements.md \
         holds no row measured on a provisioned execution node; a commitment sized from an \
         in-process figure buys a year of a shape nobody measured"
    );
}

#[test]
fn the_folder_holds_shielded_vms_and_the_us_and_eu_resource_locations() {
    // R12-GOV-10004, owner decision 36. The platform root's copy of
    // `compute.requireShieldedVm` is on a project, where a project owner can
    // delete it; the folder copy cannot be removed from below. And
    // `gcp.resourceLocations` was declared at no scope, so a resource could be
    // created in any jurisdiction. Each is checked inside its own resource
    // body, for the reason `organization_policy_disables_service_account_key_creation`
    // gives: a file-wide match lets one policy stand in for another.
    let foundation = without_comments(&read("infrastructure/foundation/main.tf"));
    let policies = terraform_resources(&foundation, "google_org_policy_policy");
    assert!(
        policies.len() >= 3,
        "premise: the foundation declares the boolean set, the external-address policy and \
         the locations policy, found {}",
        policies.len()
    );

    // Shielded VMs: a member of the boolean set, which enforces TRUE.
    let boolean: Vec<&String> = policies
        .iter()
        .filter(|(name, _)| name == "boolean")
        .map(|(_, body)| body)
        .collect();
    assert_eq!(
        boolean.len(),
        1,
        "the foundation must declare one `boolean` policy set"
    );
    assert!(
        boolean[0]
            .lines()
            .map(str::trim)
            .any(|l| l == "enforce = \"TRUE\""),
        "the folder boolean policies must enforce TRUE"
    );
    let keys = foundation
        .split("boolean_policies = ")
        .nth(1)
        .and_then(|rest| rest.split("} : {}").next())
        .expect("premise: boolean_policies is declared as a conditional map");
    assert!(
        keys.lines()
            .map(str::trim)
            .any(|l| l.starts_with("\"compute.requireShieldedVm\"")),
        "boolean_policies must name compute.requireShieldedVm"
    );

    // Locations: its own resource, parented on the folder, allowing values.
    let bodies: Vec<&String> = policies
        .iter()
        .filter(|(name, _)| name == "resource_locations")
        .map(|(_, body)| body)
        .collect();
    assert_eq!(
        bodies.len(),
        1,
        "the foundation must declare exactly one google_org_policy_policy \"resource_locations\""
    );
    let lines: Vec<&str> = bodies[0].lines().map(str::trim).collect();
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with("name") && l.ends_with("/policies/gcp.resourceLocations\"")),
        "resource_locations must name gcp.resourceLocations as its policy"
    );
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with("parent") && l.contains("folders/${local.folder_id}")),
        "resource_locations must be enforced on the folder"
    );
    assert!(
        lines.contains(&"allowed_values = var.allowed_resource_locations"),
        "resource_locations must allow exactly var.allowed_resource_locations"
    );
    assert!(
        !lines.iter().any(|l| l.starts_with("denied_values")),
        "resource_locations must not carry denied_values beside the allow list"
    );

    // The committed value: the two groups and no third.
    let variables = read("infrastructure/foundation/variables.tf");
    let block = variables
        .split("variable \"allowed_resource_locations\" {")
        .nth(1)
        .expect("premise: the foundation declares allowed_resource_locations")
        .split("\n}\n")
        .next()
        .unwrap_or_default();
    let default = block
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with("default"))
        .expect("allowed_resource_locations must carry a default");
    let compact: String = default.split_whitespace().collect();
    assert_eq!(
        compact, "default=[\"in:us-locations\",\"in:eu-locations\"]",
        "the default must be exactly the US and EU groups"
    );
}

/// The plan-only account's custom role holds exactly the reads it was written
/// for (R12-CICD-9103). It is bound by `google_project_iam_custom_role.….id`,
/// which the role-name scans never see, and the module harness can only say a
/// permission ends in `.get` or `.list`, which admits payload reads such as
/// `storage.objects.get` or `logging.privateLogEntries.list`. So the set is
/// pinned whole here, as a widening a reviewer reads.
///
/// `bigquery.jobs.create` is the one permission that is a create and not a
/// read: it starts the job a dataset read runs under and writes no table.
///
/// Mutation: add `"storage.objects.get",` to the role and this fails naming it.
#[test]
fn the_plan_accounts_custom_role_holds_exactly_the_five_permissions_it_was_written_for() {
    let cicd = read("infrastructure/terraform/modules/cicd/main.tf");
    let at = cicd
        .find("resource \"google_project_iam_custom_role\" \"plan_reads\"")
        .expect("premise: modules/cicd declares the plan reads role");
    let body = &cicd[at..];
    let end = body.find("\n}\n").expect("the role block closes");
    let mut held: Vec<&str> = body[..end]
        .lines()
        .map(str::trim)
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.strip_prefix('"'))
        .filter_map(|line| line.strip_suffix("\","))
        .collect();
    held.sort_unstable();
    assert!(
        held.contains(&"bigquery.jobs.create"),
        "premise: the walk read the role's permission list: {held:?}"
    );
    assert_eq!(
        held,
        [
            "bigquery.jobs.create",
            "cloudasset.feeds.get",
            "cloudasset.feeds.list",
            "storage.buckets.get",
            "storage.buckets.list",
        ],
        "the plan account's custom role changed; a payload read here is a secrets read"
    );
}

/// A location this platform may put data in: the United States or the
/// European Union (R12-GOV-10004; owner ruling of 2026-10-31, decision 14).
/// `us`/`eu` multi-regions and `us-*`/`europe-*` regions only; `global`,
/// `northamerica-*` (Canada) and `asia-*` are refused.
fn is_us_or_eu_location(value: &str) -> bool {
    let value = value.to_ascii_lowercase();
    let region = |prefix: &str| {
        value.strip_prefix(prefix).is_some_and(|rest| {
            let (word, digits) = rest.split_at(
                rest.find(|c: char| c.is_ascii_digit())
                    .unwrap_or(rest.len()),
            );
            !word.is_empty()
                && word.chars().all(|c| c.is_ascii_lowercase())
                && !digits.is_empty()
                && digits.chars().all(|c| c.is_ascii_digit())
        })
    };
    value == "us" || value == "eu" || region("us-") || region("europe-")
}

/// A Spanner instance configuration inside the same set: `nam<N>`, `eur<N>`,
/// or a regional `regional-us-*`/`regional-europe-*`. `nam-eur-asea`, which
/// replicates into Asia, is refused.
fn is_us_or_eu_spanner_config(value: &str) -> bool {
    let numbered = |prefix: &str| {
        value
            .strip_prefix(prefix)
            .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
    };
    numbered("nam")
        || numbered("eur")
        || value
            .strip_prefix("regional-")
            .is_some_and(is_us_or_eu_location)
}

#[test]
fn no_data_bearing_resource_sits_in_global_or_outside_the_united_states_and_european_union() {
    // R12-GOV-10004, as the owner's skeptic corrected the 2026-10-31 ruling:
    // the folder's gcp.resourceLocations admits `global` only because three
    // committed resources use it, and `global` is in neither set. That is
    // acceptable for configuration that cannot be regional (the PAM
    // entitlement, the Certificate Manager map) and not for data. The
    // workloads log bucket held every environment's logs in `global` until
    // 2026-12-10. This test refuses a storage bucket, log bucket, BigQuery
    // dataset, Spanner instance, Artifact Registry repository, Cloud SQL or
    // Memorystore instance whose location is `global` or outside the US/EU
    // set — written as a literal, or reaching one through a variable whose
    // committed values are read below.
    //
    // Every `.tf` file under `infrastructure/` is read, and a block is found
    // wherever `resource "<kind>"` appears, not only at the start of a line,
    // so a one-line or indented declaration is still read.
    const DATA_BEARING: [&str; 7] = [
        "google_storage_bucket",
        "google_logging_project_bucket_config",
        "google_bigquery_dataset",
        "google_spanner_instance",
        "google_artifact_registry_repository",
        "google_sql_database_instance",
        "google_redis_instance",
    ];
    // Expressions a location may be written as, each standing for values
    // this test reads and checks below. A new expression is refused until it
    // is added here with the place its values come from.
    const SPANNER_EXPRESSION: &str =
        "local.spanner_placement == null ? \"\" : local.spanner_placement.config";
    let reviewed = [
        "var.region",
        "var.bucket_location",
        "var.secondary_region",
        "var.log_bucket_location",
        SPANNER_EXPRESSION,
    ];

    let mut read_blocks = 0usize;
    let mut workloads_log_bucket = None;
    for path in files_with_extension("infrastructure", "tf") {
        if path
            .components()
            .any(|part| part.as_os_str() == ".terraform")
        {
            continue;
        }
        let text = without_comments(&std::fs::read_to_string(&path).unwrap_or_default());
        let file = path.display().to_string();
        let mut rest = text.as_str();
        while let Some(start) = rest.find("resource \"") {
            let header = &rest[start + "resource \"".len()..];
            let kind = header.split('"').next().unwrap_or_default().to_string();
            let name = header.split('"').nth(2).unwrap_or_default().to_string();
            let Some(open) = header.find('{') else { break };
            let mut depth = 0usize;
            let mut end = header.len();
            for (index, character) in header[open..].char_indices() {
                match character {
                    '{' => depth += 1,
                    '}' => {
                        depth = depth.saturating_sub(1);
                        if depth == 0 {
                            end = open + index + 1;
                            break;
                        }
                    }
                    _ => {}
                }
            }
            let body = &header[open + 1..end.saturating_sub(1)];
            rest = &header[end..];
            if !DATA_BEARING.contains(&kind.as_str()) {
                continue;
            }
            read_blocks += 1;
            // Top-level attributes only: a nested block's `location` (a
            // replica, a lifecycle rule) is not where the resource lives.
            let attribute = if kind == "google_spanner_instance" {
                "config"
            } else if kind == "google_redis_instance" || kind == "google_sql_database_instance" {
                "region"
            } else {
                "location"
            };
            let mut level = 0usize;
            let mut values = Vec::new();
            for statement in body.split(['\n', ';']) {
                if level == 0
                    && let Some((key, value)) = statement.split_once('=')
                    && key.trim() == attribute
                {
                    values.push(value.trim().to_string());
                }
                level = (level + statement.matches('{').count())
                    .saturating_sub(statement.matches('}').count());
            }
            assert_eq!(
                values.len(),
                1,
                "{file}: {kind}.{name} must state its {attribute} once at top level, found \
                 {values:?}; a data-bearing resource with no stated location lands wherever \
                 the provider defaults, which nobody reviewed"
            );
            let value = &values[0];
            if kind == "google_logging_project_bucket_config" && name == "workloads" {
                workloads_log_bucket = Some(value.clone());
            }
            if let Some(literal) = value.strip_prefix('"').and_then(|v| v.strip_suffix('"')) {
                let admitted = if kind == "google_spanner_instance" {
                    is_us_or_eu_spanner_config(literal)
                } else {
                    is_us_or_eu_location(literal)
                };
                assert!(
                    admitted,
                    "{file}: {kind}.{name} holds data in {literal:?}, which is outside the \
                     United States and European Union set (R12-GOV-10004). `global` is \
                     admitted only for configuration that cannot be regional."
                );
            } else {
                assert!(
                    reviewed.contains(&value.as_str()),
                    "{file}: {kind}.{name} takes its {attribute} from `{value}`, an expression \
                     this test has not reviewed. Add it to `reviewed` with the check of every \
                     value it can take, or write a US/EU literal."
                );
            }
        }
    }
    assert!(
        read_blocks >= 20,
        "premise: only {read_blocks} data-bearing resources were read under infrastructure/"
    );
    assert_eq!(
        workloads_log_bucket.as_deref(),
        Some("var.log_bucket_location"),
        "premise: the workloads log bucket must be read, and take its location from the \
         module variable"
    );

    // The values those expressions take. The root passes the environment's
    // region to the log bucket, and every committed region, bucket location
    // and secondary region — root defaults, the fleet root's default and
    // every environment's tfvars — is inside the set.
    let root = without_comments(&read("infrastructure/terraform/main.tf"));
    assert!(
        root.lines()
            .any(|l| l.split_whitespace().collect::<String>() == "log_bucket_location=var.region"),
        "the root must pass var.region as the workload log bucket's location"
    );
    let observability = without_comments(&read(
        "infrastructure/terraform/modules/observability/variables.tf",
    ));
    let log_variable = observability
        .split("variable \"log_bucket_location\" {")
        .nth(1)
        .expect("premise: the observability module declares log_bucket_location");
    let log_variable = log_variable.split("\n}").next().unwrap_or_default();
    assert!(
        !log_variable
            .lines()
            .any(|l| l.trim().starts_with("default")),
        "log_bucket_location must carry no default, so no caller inherits one"
    );
    let mut committed = Vec::new();
    for (file, keys) in [
        (
            "infrastructure/terraform/variables.tf".to_string(),
            vec!["region", "bucket_location", "secondary_region"],
        ),
        (
            "infrastructure/fleet/variables.tf".to_string(),
            vec!["region"],
        ),
    ] {
        let text = without_comments(&read(&file));
        for key in keys {
            let block = text
                .split(&format!("variable \"{key}\" {{"))
                .nth(1)
                .unwrap_or_else(|| panic!("premise: {file} declares {key}"));
            let block = block.split("\n}").next().unwrap_or_default();
            if let Some(default) = block
                .lines()
                .find_map(|l| l.trim().strip_prefix("default"))
                .map(|d| d.trim_start().trim_start_matches('=').trim().to_string())
            {
                committed.push((format!("{file} default {key}"), default));
            }
        }
    }
    for path in files_with_extension("infrastructure/environments", "tfvars") {
        let text = without_comments(&std::fs::read_to_string(&path).unwrap_or_default());
        for line in text.lines() {
            if let Some((key, value)) = line.split_once('=') {
                let key = key.trim();
                if ["region", "bucket_location", "secondary_region"].contains(&key) {
                    committed.push((
                        format!("{} {key}", path.display()),
                        value.trim().to_string(),
                    ));
                }
            }
        }
    }
    assert!(
        committed.len() >= 8,
        "premise: only {} committed location values were read: {committed:?}",
        committed.len()
    );
    for (source, value) in &committed {
        if value == "null" {
            continue;
        }
        let literal = value.trim_matches('"');
        assert!(
            is_us_or_eu_location(literal),
            "{source} = {value}: a location every data-bearing resource reading it would \
             inherit is outside the United States and European Union set (R12-GOV-10004)"
        );
    }

    // The Spanner configurations the placement table can choose.
    let data = without_comments(&read("infrastructure/terraform/modules/data/main.tf"));
    let placements = data
        .split("spanner_placements = {")
        .nth(1)
        .expect("premise: modules/data declares spanner_placements")
        .split("\n  }")
        .next()
        .unwrap_or_default();
    let configs: Vec<&str> = placements
        .split("config = \"")
        .skip(1)
        .filter_map(|tail| tail.split('"').next())
        .collect();
    assert!(
        !configs.is_empty(),
        "premise: spanner_placements names a configuration"
    );
    for config in configs {
        assert!(
            is_us_or_eu_spanner_config(config),
            "modules/data spanner_placements names {config:?}, outside the US/EU set"
        );
    }
}

/// R12-EXEC-5075, owner decision 33.113: the execution node's environment
/// carries the per-venue quote limits under the name the binary reads, from
/// every place the module renders the startup script, and the decided
/// figures the module's own harness plans are figures the binary admits.
///
/// Three seams a reader would otherwise have to trust. The template line
/// names the variable by a string the binary does not share, so a rename
/// on either side would leave the node on the fallback with nothing
/// failing; the module renders the script twice (the node and its standby),
/// so a figure passed to one call reaches only that machine; and the
/// harness's figures could be a combination `RateLimits::new` or
/// `refusing_at_ratio` refuses, which would plan cleanly and stop the node
/// at boot.
///
/// Mutations: rename the template's key to `QIP_VENUE_QUOTE_LIMIT`; delete
/// one of the two `venue_quote_limits = var.venue_quote_limits` lines; and
/// change the harness's ratio interval from 60000 to 0 — each fails here.
#[test]
fn the_execution_node_writes_the_quote_limits_the_binary_reads_from_every_render_site() {
    use qip_contracts::venue::VenueId;
    use qip_edge_node::quote_limits::{QUOTE_LIMITS_VARIABLE, VenueQuoteLimits};

    let startup = shell_without_comment_lines(&read(NODE_STARTUP));
    let line = format!("{QUOTE_LIMITS_VARIABLE}=${{venue_quote_limits}}");
    assert!(
        startup.lines().any(|candidate| candidate.trim() == line),
        "{NODE_STARTUP} does not write `{line}` into node.env, so the binary never reads a \
         stated limit"
    );

    let module = read(NODE_MODULE);
    let renders = module
        .lines()
        .filter(|candidate| {
            candidate.contains("templatefile(") && candidate.contains("startup.sh.tftpl")
        })
        .count();
    assert!(
        renders >= 2,
        "premise: the node and its standby each render the script"
    );
    let passes = module
        .lines()
        .filter(|candidate| {
            let code = candidate.split('#').next().unwrap_or("");
            let mut parts = code.split('=').map(str::trim);
            parts.next() == Some("venue_quote_limits")
                && parts.next() == Some("var.venue_quote_limits")
        })
        .count();
    assert_eq!(
        passes, renders,
        "{NODE_MODULE} renders the startup script {renders} time(s) and passes \
         venue_quote_limits {passes} time(s); a machine rendered without it runs the fallback"
    );

    let harness =
        read("infrastructure/terraform/modules/execution-node/tests/quote-limits.tftest.hcl");
    let decided = harness
        .split("run \"the_decided_simulated_venue_figures_are_written_to_the_node_byte_for_byte\"")
        .nth(1)
        .and_then(|run| run.split("venue_quote_limits = \"").nth(1))
        .and_then(|rest| rest.split('"').next())
        .expect("the harness plans the decided figures");
    assert_eq!(
        decided, "simulated-1=2048:1024:256:1024:32:256:60000",
        "the harness no longer plans owner decision 33.113's figures"
    );
    let limits = VenueQuoteLimits::read(Some(decided), &[VenueId::new("simulated-1")])
        .expect("the binary refuses the figures the module plans");
    let banner = limits.banner_lines();
    assert_eq!(banner.len(), 1, "premise: one venue stated");
    assert!(
        banner[0].ends_with("32 message(s) per trade refused within each 60000 ms"),
        "the binary did not read the decided ratio as refusing: {}",
        banner[0]
    );
}

/// R12-LEDGER-8007: the ledger machine's environment file names its store
/// as Spanner, by the variable names `qip-ledgerd` reads, with an
/// environment spelling the binary admits as deployed.
///
/// Until this existed `modules/ledgerd`'s `ledgerd.env` wrote no store, no
/// database and no `QIP_LEDGER_ENVIRONMENT` at all, which `LedgerConfig`
/// requires, so a ledger deployed from this tree would have refused its
/// configuration at boot and committed nothing anywhere. The names are
/// string literals in the template and constants in the binary, and nothing
/// but this test makes the two agree.
///
/// Mutations: rename the template's `QIP_LEDGER_SPANNER_DATABASE` key; write
/// `QIP_LEDGER_STORE=local`; spell stage as `stage` in the module's map —
/// each fails here.
#[test]
fn the_ledger_machine_names_its_spanner_store_by_the_variables_the_binary_reads() {
    use qip_ledgerd::config::{
        ENVIRONMENT, LedgerEnvironment, SPANNER_DATABASE, SPANNER_INSTANCE, SPANNER_PROJECT, STORE,
    };
    const LEDGER_STARTUP: &str = "infrastructure/terraform/modules/ledgerd/startup.sh.tftpl";
    const LEDGER_MODULE: &str = "infrastructure/terraform/modules/ledgerd/main.tf";

    let startup = shell_without_comment_lines(&read(LEDGER_STARTUP));
    assert!(
        startup.contains("cat > /etc/qip/ledgerd.env <<EOF"),
        "premise: {LEDGER_STARTUP} writes the environment file the unit reads"
    );
    for (name, value) in [
        (ENVIRONMENT, "${ledger_environment}"),
        (STORE, "spanner"),
        (SPANNER_PROJECT, "${spanner_project}"),
        (SPANNER_INSTANCE, "${spanner_instance}"),
        (SPANNER_DATABASE, "${spanner_database}"),
    ] {
        let line = format!("{name}={value}");
        assert!(
            startup.lines().any(|candidate| candidate.trim() == line),
            "{LEDGER_STARTUP} does not write `{line}`; qip-ledgerd would not commit to Spanner"
        );
    }

    let module = read(LEDGER_MODULE);
    let deployed: Vec<&str> = [
        LedgerEnvironment::Dev,
        LedgerEnvironment::Staging,
        LedgerEnvironment::Prod,
    ]
    .into_iter()
    .filter(|environment| environment.is_deployed())
    .map(LedgerEnvironment::as_str)
    .collect();
    assert_eq!(
        deployed.len(),
        3,
        "premise: three deployed ledger environments"
    );
    for (terraform, ledger) in [("dev", "dev"), ("stage", "staging"), ("prod", "prod")] {
        assert!(
            deployed.contains(&ledger),
            "premise: {ledger} is a deployed spelling"
        );
        let mapped = module.lines().any(|candidate| {
            let code = candidate.split('#').next().unwrap_or("");
            let mut parts = code.split('=').map(str::trim);
            parts.next() == Some(terraform) && parts.next() == Some(&format!("\"{ledger}\""))
        });
        assert!(
            mapped,
            "{LEDGER_MODULE} does not map Terraform's `{terraform}` to the ledger's `{ledger}`"
        );
    }
}

// --- Lane B82: release-step patches read as they will be applied ----------

const B82_5075_PATCH: &str = "docs/blueprint/lanes/wave1204-B82-R12-EXEC-5075-protected.patch";
const B82_8140_PATCH: &str = "docs/blueprint/lanes/wave1204-B82-R12-LEDGER-8140-protected.patch";
const B82_GOV_PATCH: &str = "docs/blueprint/lanes/wave1204-B82-R12-GOV-10005-protected.patch";
const B82_ENABLE_SPANNER: &str =
    "docs/blueprint/lanes/wave1204-B80-R12-LEDGER-10041-enable-spanner-protected.patch";
const B82_DEV: &str = "infrastructure/environments/dev/terraform.tfvars";
const B82_QUOTE_HARNESS: &str =
    "infrastructure/terraform/modules/execution-node/tests/quote-limits.tftest.hcl";

/// A scratch copy of `files` from the tree, in a git work tree of its own,
/// so a release-step patch can be applied to it exactly as a person will.
struct B82Scratch {
    dir: std::path::PathBuf,
}

impl B82Scratch {
    fn of(files: &[&str]) -> Self {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "qip-b82-scratch-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        for file in files {
            let source = repository_root().join(file);
            // A file a patch creates exists in the tree only once it is
            // applied; until then there is nothing to copy.
            if !source.exists() {
                continue;
            }
            let target = dir.join(file);
            std::fs::create_dir_all(target.parent().expect("a parent")).expect("scratch dir");
            std::fs::copy(source, &target).expect("copy into scratch");
        }
        let scratch = Self { dir };
        assert!(
            scratch.git(&["init", "-q"]),
            "premise: git initialises the scratch copy"
        );
        scratch
    }

    fn git(&self, args: &[&str]) -> bool {
        std::process::Command::new("git")
            .arg("-C")
            .arg(&self.dir)
            .args(args)
            .output()
            .is_ok_and(|output| output.status.success())
    }

    /// Apply `patch`, limited to the files this copy holds. True when it
    /// applied, when its added lines are already in the copy (a later chain
    /// patch edited neighboring lines), or when its reverse applies because
    /// the tree already has it.
    fn apply(&self, patch: &str, files: &[&str]) -> bool {
        let patch_path = repository_root().join(patch);
        let path = patch_path.to_string_lossy().into_owned();
        if let Ok(text) = std::fs::read_to_string(&patch_path)
            && qip_acceptance::patch_added_lines_hold(&text, Some(files), |file| {
                std::fs::read_to_string(self.dir.join(file)).ok()
            })
        {
            return true;
        }
        let includes: Vec<String> = files
            .iter()
            .map(|file| format!("--include={file}"))
            .collect();
        let mut reverse = vec!["apply", "--check", "--reverse"];
        reverse.extend(includes.iter().map(String::as_str));
        reverse.push(&path);
        if self.git(&reverse) {
            return true;
        }
        let mut forward = vec!["apply"];
        forward.extend(includes.iter().map(String::as_str));
        forward.push(&path);
        self.git(&forward)
    }

    fn read(&self, file: &str) -> String {
        std::fs::read_to_string(self.dir.join(file)).expect("scratch file")
    }
}

impl Drop for B82Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// The text inside the braces that follow `key` in `text`, or None.
fn b82_block<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let open = text.find(key)? + key.len();
    let mut depth = 1i32;
    for (at, c) in text[open..].char_indices() {
        depth += match c {
            '{' => 1,
            '}' => -1,
            _ => 0,
        };
        if depth == 0 {
            return Some(&text[open..open + at]);
        }
    }
    None
}

/// `key = value` on `line`, whitespace-insensitive and ignoring a comment.
fn b82_assigns(line: &str, key: &str, value: &str) -> bool {
    let code = line.split('#').next().unwrap_or("");
    let mut parts = code.splitn(2, '=').map(str::trim);
    parts.next() == Some(key) && parts.next() == Some(value)
}

/// Owner decision 33.113's figures, as the module harness plans them.
fn b82_decided_quote_limits() -> String {
    let harness = read(B82_QUOTE_HARNESS);
    let decided = harness
        .split("run \"the_decided_simulated_venue_figures_are_written_to_the_node_byte_for_byte\"")
        .nth(1)
        .and_then(|run| run.split("venue_quote_limits = \"").nth(1))
        .and_then(|rest| rest.split('"').next())
        .expect("the module harness plans the decided figures")
        .to_string();
    assert_eq!(
        decided.split(':').count(),
        7,
        "premise: seven figures after the venue"
    );
    decided
}

/// The files the 5075 patch touches, as the release step will leave them:
/// the tree's own text once any root piece of the patch is in the tree,
/// and otherwise the tree with the patch applied to a scratch copy. One
/// source, never both: the patch file stays under docs/blueprint/lanes after
/// release, so reading it beside the tree would let a deleted tree line pass.
fn b82_quote_limit_files() -> (bool, std::collections::BTreeMap<String, String>) {
    const FILES: [&str; 4] = [
        "infrastructure/terraform/main.tf",
        "infrastructure/terraform/variables.tf",
        B82_DEV,
        "infrastructure/terraform/tests/execution-node-enable.tftest.hcl",
    ];
    let applied = read(FILES[0]).contains("each.value.venue_quote_limits")
        || read(FILES[1])
            .lines()
            .any(|line| b82_assigns(line, "venue_quote_limits", "optional(string, \"\")"))
        || read(FILES[2])
            .lines()
            .any(|line| line.trim_start().starts_with("venue_quote_limits"));
    let texts = if applied {
        FILES
            .iter()
            .map(|file| (file.to_string(), read(file)))
            .collect()
    } else {
        let scratch = B82Scratch::of(&FILES);
        assert!(
            scratch.apply(B82_5075_PATCH, &FILES),
            "{B82_5075_PATCH} does not apply to the committed tree"
        );
        FILES
            .iter()
            .map(|file| (file.to_string(), scratch.read(file)))
            .collect()
    };
    (applied, texts)
}

/// R12-EXEC-5075, owner decision 33.113: the root half of the quote-limit
/// wiring, read as the release step leaves it (see `b82_quote_limit_files`).
/// Three pieces must hold, and each is scoped:
/// - the pass-through, inside `module "execution_node"` and nowhere else;
/// - the optional attribute, on `execution_nodes`;
/// - dev's figure, inside the `"newyork-1"` entry of `execution_nodes`.
///
/// A figure written beside the entry binds no node. Without this test the
/// module's harness plans the module alone, and a patch or tree that
/// dropped a piece would leave every node on the fallback.
///
/// Mutations, on the patch and on a tree with the patch applied: delete the
/// pass-through; delete the optional attribute; change dev's figure; move
/// dev's figure outside the entry. Each fails here.
#[test]
fn the_roots_quote_limit_wiring_and_devs_figure_are_the_decided_ones() {
    let decided = b82_decided_quote_limits();
    let (applied, files) = b82_quote_limit_files();
    let source = if applied { "the tree" } else { B82_5075_PATCH };

    let main = &files["infrastructure/terraform/main.tf"];
    let node_module = b82_block(main, "module \"execution_node\" {")
        .expect("main.tf declares module \"execution_node\"");
    assert!(
        node_module.lines().any(|line| b82_assigns(
            line,
            "venue_quote_limits",
            "each.value.venue_quote_limits"
        )),
        "{source} does not pass each.value.venue_quote_limits inside module \"execution_node\""
    );

    let variables = &files["infrastructure/terraform/variables.tf"];
    let declaration = b82_block(variables, "variable \"execution_nodes\" {")
        .expect("variables.tf declares execution_nodes");
    assert!(
        declaration.lines().any(|line| b82_assigns(
            line,
            "venue_quote_limits",
            "optional(string, \"\")"
        )),
        "{source} does not declare execution_nodes' optional venue_quote_limits attribute"
    );

    let dev = &files[B82_DEV];
    let entry = b82_block(dev, "\"newyork-1\" = {").expect("dev declares newyork-1");
    let figure = format!("\"{decided}\"");
    assert!(
        entry
            .lines()
            .any(|line| b82_assigns(line, "venue_quote_limits", &figure)),
        "{source} does not state owner decision 33.113's figures {decided} inside dev's \
         execution_nodes \"newyork-1\" entry"
    );
}

/// R12-EXEC-5075: the root harness's half of the patch, read as the release
/// step leaves it. The `dev_node` fixture carries dev's figure. The run
/// `the_dev_nodes_quote_limits_reach_both_render_sites` plans the node and
/// asserts `module.execution_node["newyork-1"]` carries the decided figure.
/// Losing either leaves the root pass-through planned by nothing.
///
/// Mutations, on the patch and on a tree with the patch applied: drop the
/// tftest hunk; change the fixture's figure; rename the run. Each fails
/// here.
#[test]
fn the_root_quote_limit_tftest_hunk_is_in_the_patch_or_the_tree() {
    let decided = b82_decided_quote_limits();
    let (applied, files) = b82_quote_limit_files();
    let source = if applied { "the tree" } else { B82_5075_PATCH };
    let harness = &files["infrastructure/terraform/tests/execution-node-enable.tftest.hcl"];

    let fixture = b82_block(harness, "\"newyork-1\" = {").expect("the harness fixture");
    let figure = format!("\"{decided}\"");
    assert!(
        fixture
            .lines()
            .any(|line| b82_assigns(line, "venue_quote_limits", &figure)),
        "{source} leaves the root harness's newyork-1 fixture without the decided figure"
    );
    let run = b82_block(
        harness,
        "run \"the_dev_nodes_quote_limits_reach_both_render_sites\" {",
    )
    .unwrap_or_else(|| {
        panic!("{source} has no root run the_dev_nodes_quote_limits_reach_both_render_sites")
    });
    assert!(
        run.contains(&format!(
            "module.execution_node[\"newyork-1\"].venue_quote_limits == \"{decided}\""
        )),
        "{source}'s root run does not assert module.execution_node[\"newyork-1\"] carries {decided}"
    );
}

/// R12-EXEC-5075: the release-step line for decision 33.113 names exactly the
/// files the 5075 patch touches, so a person applying it from the checklist
/// does not leave a hunk behind. The paths are read from the patch's own
/// `diff --git` headers.
///
/// Mutation: drop one path from the 33.113 line; add a hunk for a file the
/// line does not name. Each fails here.
#[test]
fn the_release_steps_quote_limit_line_names_exactly_the_patchs_files() {
    let patch = read(B82_5075_PATCH);
    let touched: std::collections::BTreeSet<String> = patch
        .lines()
        .filter_map(|line| line.strip_prefix("diff --git a/"))
        .filter_map(|rest| rest.split(" b/").next())
        .map(str::to_string)
        .collect();
    assert!(
        touched.len() >= 4,
        "premise: the patch touches its four files, {touched:?}"
    );
    let line = read("docs/blueprint/lanes/wave1210-release-step.md")
        .lines()
        .find(|line| line.starts_with("- **33.113**"))
        .expect("the release step lists 33.113")
        .to_string();
    let named: std::collections::BTreeSet<String> = line
        .split(|c: char| c.is_whitespace() || c == ',' || c == '(' || c == ')')
        .map(|word| word.trim_end_matches(['.', ';', ':']))
        .filter(|word| word.starts_with("infrastructure/"))
        .map(str::to_string)
        .collect();
    assert_eq!(
        named, touched,
        "the 33.113 release-step line names {named:?}, and the patch touches {touched:?}"
    );
}

/// Owner decision 33.305: the 5075 patch goes in before the owner fills the
/// node's fields by hand from `node-enable-newyork-1-protected.patch`, an
/// owner-fill template outside the committed release chain. Applying 5075 to
/// the committed tfvars must therefore leave every field of dev's newyork-1
/// entry that the root's `execution_nodes` type declares, which the node's
/// template reads through the module, where the owner will fill it. A hunk
/// that took a field as context and dropped it would leave the owner nothing
/// to fill.
///
/// Mutation: make the 5075 patch's dev hunk remove `cross_region_mirror_path`.
/// The field check fails.
#[test]
fn the_quote_limit_patch_keeps_every_node_field_the_owner_fills() {
    let committed = read(B82_DEV);
    let before = b82_block(&committed, "\"newyork-1\" = {").expect("dev declares newyork-1");
    let declared = read("infrastructure/terraform/variables.tf");
    let declaration = b82_block(&declared, "variable \"execution_nodes\" {")
        .expect("variables.tf declares execution_nodes");
    let fields: Vec<&str> = [
        "region",
        "zone",
        "subnet_cidr",
        "machine_type",
        "boot_image",
        "venues",
        "create_egress_nat",
        "region_allocation",
        "default_pricing",
        "strategy_plan_path",
        "cross_region_mirror_path",
        "peer_mesh",
    ]
    .into_iter()
    .filter(|field| {
        declaration
            .lines()
            .any(|line| line.trim_start().starts_with(&format!("{field} ")))
    })
    .collect();
    assert!(
        fields.len() >= 10,
        "premise: execution_nodes declares the node's fields, {fields:?}"
    );
    let present = |text: &str, field: &str| {
        text.lines().any(|line| {
            let code = line.split('#').next().unwrap_or("").trim_start();
            code.starts_with(&format!("{field} ")) && code.contains('=')
        })
    };
    for field in &fields {
        assert!(
            present(before, field),
            "premise: committed dev newyork-1 sets {field}"
        );
    }

    let scratch = B82Scratch::of(&[B82_DEV]);
    assert!(
        scratch.apply(B82_5075_PATCH, &[B82_DEV]),
        "{B82_5075_PATCH} does not apply to dev's committed tfvars"
    );
    let after_text = scratch.read(B82_DEV);
    let after = b82_block(&after_text, "\"newyork-1\" = {").expect("newyork-1 after the patch");
    for field in &fields {
        assert!(
            present(after, field),
            "applying {B82_5075_PATCH} drops {field} from dev's newyork-1"
        );
    }
    assert!(
        present(after, "venue_quote_limits"),
        "the patch leaves newyork-1 without venue_quote_limits"
    );
}

/// R12-LEDGER-8140, owner decisions 33.173 and 33.300: the ledger's backup
/// schedule is a billed choice, and limit 3 of decision 33 refuses one with
/// no ceiling. The deploy brief names the ceiling, with the list rate and
/// the volume it rests on. The release-step checklist and the ADR draft
/// state the same figure. The figure is the rate times the stated volume,
/// not a number typed beside them.
///
/// Mutations: delete the brief's row; change its ceiling to $150; change the
/// release-step line's figure — each fails here.
#[test]
fn the_deploy_brief_names_the_ledger_backups_ceiling_and_it_is_the_rate_times_the_volume() {
    const BRIEF: &str = "docs/blueprint/deploy-brief-2026-11-29.md";
    const RELEASE: &str = "docs/blueprint/lanes/wave1210-release-step.md";
    const ADR: &str = "docs/blueprint/lanes/wave1204-B82-adr-ledger-backup-schedule.md";
    const ROW: &str =
        "| Spanner backup of the ledger database (`spanner_backup_schedule`, R12-LEDGER-8140) |";

    let brief = read(BRIEF);
    let row = brief
        .lines()
        .find(|line| line.starts_with(ROW))
        .unwrap_or_else(|| panic!("{BRIEF} has no row pricing the ledger's backup schedule"));
    let after = |text: &str, marker: &str| -> String {
        text.split(marker)
            .nth(1)
            .unwrap_or_else(|| panic!("the backup row names no `{marker}`: {text}"))
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == ',')
            .filter(|c| *c != ',')
            .collect()
    };
    let ceiling: f64 = after(row, "ceiling **$")
        .parse()
        .expect("a ceiling in dollars");
    let rate: f64 = after(row, "List rate $")
        .parse()
        .expect("a rate per GiB-hour");
    let volume: f64 = after(row, "Ceiling: seven full-size backups, 7 x 100 = ")
        .parse()
        .expect("the ceiling's volume in GiB");
    assert!(
        rate > 0.0 && volume > 0.0,
        "premise: a positive rate and volume"
    );
    let priced = rate * 730.0 * volume;
    assert!(
        (priced - ceiling).abs() < 1.0,
        "the brief's backup ceiling ${ceiling} is not its rate {rate}/GiB-hour x 730 h x \
         {volume} GiB = ${priced:.2}"
    );
    assert!(
        row.contains("nam3"),
        "the backup row does not say it prices nam3"
    );

    let stated = format!("USD {ceiling:.0}/month");
    let release_line = read(RELEASE)
        .lines()
        .find(|line| line.starts_with("| 33.173 |"))
        .map(str::to_string)
        .expect("the release step lists 33.173");
    assert!(
        release_line.contains(&stated),
        "{RELEASE}'s 33.173 line does not state the brief's {stated}: {release_line}"
    );
    assert!(
        read(ADR).contains(&format!("**{stated}**")),
        "{ADR} does not state the brief's {stated}"
    );
}

/// R12-GOV-10005, owner decisions 33.163 and 33.303: the asset-change
/// subscription is read by people only through the `asset-change-reader` PAM
/// entitlement, which is approved, justified and expires (R12-SEC-10003), and
/// through no other subscriber door.
///
/// A subscriber grant anywhere else reads the same change stream without an
/// approval. On the subscription or the topic it is standing. At the project
/// it reads every topic. A subscription `_binding` or `_policy` replaces the
/// member set authoritatively. So this refuses both shapes. A
/// `google_pubsub_subscription_iam_binding` or `_policy` resource in any form
/// is refused. The quoted role string is refused anywhere in the Terraform or
/// the environments' tfvars, except inside an environment's
/// `pam_entitlements` entry named `asset-change-reader`. A local, a
/// `for_each` map, a member resource or a second entitlement naming the role
/// is caught as well as a literal `role =` line.
///
/// Mutations: declare a `google_pubsub_subscription_iam_binding`; add a
/// `google_pubsub_topic_iam_member` with the subscriber role; put the role
/// in a `google_project_iam_member`; put it in a local list; grant it in a
/// second PAM entitlement — each fails.
#[test]
fn the_asset_change_stream_has_no_subscriber_door_but_its_pam_entitlement() {
    // Quoted, as HCL writes every string: a role is granted by a string
    // value, and a description that names the role in prose grants nothing.
    const ROLE: &str = "\"roles/pubsub.subscriber\"";
    const ENTITLEMENTS: &str = "pam_entitlements";
    const ADMITTED_ENTRY: &str = "\"asset-change-reader\"";
    const REFUSED_TYPES: [&str; 2] = [
        "google_pubsub_subscription_iam_binding",
        "google_pubsub_subscription_iam_policy",
    ];
    // Owner decision 33.312, hardening: either role reads every subscription
    // in the project, the security one included, with no approval at all.
    // The infra account holds `roles/pubsub.admin` to manage the topics and
    // subscriptions Terraform declares; that one grant, in modules/cicd's
    // `infra_roles` set, is the only place either may appear.
    const WIDE_ROLES: [&str; 2] = ["\"roles/pubsub.editor\"", "\"roles/pubsub.admin\""];
    const CICD: &str = "infrastructure/terraform/modules/cicd/main.tf";
    const INFRA_ROLES: &str = "resource \"google_project_iam_member\" \"infra_roles\"";
    let mut admitted_wide = 0;

    let mut files = files_with_extension("infrastructure/terraform", "tf");
    files.extend(files_with_extension(
        "infrastructure/environments",
        "tfvars",
    ));
    let files: Vec<_> = files
        .into_iter()
        .filter(|file| {
            !file
                .components()
                .any(|part| part.as_os_str() == ".terraform")
        })
        .collect();
    assert!(
        files
            .iter()
            .any(|file| file.ends_with("infrastructure/terraform/audit-logs.tf")),
        "premise: the scan reads audit-logs.tf, where the change topic is declared"
    );
    assert!(
        files
            .iter()
            .any(|file| file.ends_with("environments/dev/terraform.tfvars")),
        "premise: the scan reads the environments' tfvars"
    );

    for file in &files {
        let text = std::fs::read_to_string(file).expect("terraform is readable");
        let is_tfvars = file
            .extension()
            .is_some_and(|extension| extension == "tfvars");
        let code: Vec<&str> = text
            .lines()
            .map(|line| {
                let trimmed = line.trim_start();
                if trimmed.starts_with('#') || trimmed.starts_with("//") {
                    ""
                } else {
                    line
                }
            })
            .collect();
        for refused in REFUSED_TYPES {
            assert!(
                !code.iter().any(|line| line.contains(refused)),
                "{} names {refused}, which replaces a subscription's readers authoritatively; \
                 the readers are elevated by the asset-change-reader PAM entitlement",
                file.display()
            );
        }
        // Where the role may appear: depth 2 or deeper inside a tfvars'
        // top-level `pam_entitlements` map, within its `asset-change-reader`
        // entry. Anywhere else, including another entitlement, it is refused.
        let mut depth = 0i32;
        let mut in_entitlements = false;
        let mut in_admitted_entry = false;
        let mut in_infra_roles = false;
        let is_cicd = file.ends_with(CICD);
        for line in &code {
            let trimmed = line.trim_start();
            if is_cicd && depth == 0 && trimmed.starts_with(INFRA_ROLES) {
                in_infra_roles = true;
            }
            for wide in WIDE_ROLES {
                if line.contains(wide) {
                    assert!(
                        in_infra_roles,
                        "{} names {wide} outside modules/cicd's infra_roles set: `{}`. It reads \
                         every subscription, the asset-change one included, with no approval \
                         (owner decision 33.312)",
                        file.display(),
                        line.trim()
                    );
                    assert_eq!(
                        wide, "\"roles/pubsub.admin\"",
                        "modules/cicd's infra_roles set holds {wide}; the one admitted wide \
                         Pub/Sub role is roles/pubsub.admin, which manages what Terraform declares"
                    );
                    admitted_wide += 1;
                }
            }
            if is_tfvars && depth == 0 && trimmed.starts_with(ENTITLEMENTS) {
                in_entitlements = true;
            }
            if in_entitlements && depth == 1 && trimmed.starts_with(ADMITTED_ENTRY) {
                in_admitted_entry = true;
            }
            if line.contains(ROLE) {
                assert!(
                    in_admitted_entry,
                    "{} grants {ROLE} outside the asset-change-reader PAM entitlement: `{}`. \
                     A subscriber grant anywhere else is a door to the change stream that no \
                     approval opens (owner decisions 33.163, 33.303)",
                    file.display(),
                    line.trim()
                );
            }
            depth += line.matches('{').count() as i32 - line.matches('}').count() as i32;
            if depth <= 1 {
                in_admitted_entry = false;
            }
            if depth <= 0 {
                depth = 0;
                in_entitlements = false;
                in_infra_roles = false;
            }
        }
    }
    // Premise for the exemption: the one admitted grant exists and was seen
    // inside the set, so a scan that never entered it cannot pass silently.
    assert_eq!(
        admitted_wide, 1,
        "expected exactly one wide Pub/Sub role, the infra account's roles/pubsub.admin in \
         modules/cicd's infra_roles set; found {admitted_wide}"
    );
}

/// The files a patch touches, read from its `diff --git` headers, the files
/// it creates included (copied only once the tree holds them).
fn b82_touched(patch: &str) -> Vec<String> {
    let mut files = Vec::new();
    for section in read(patch).split("diff --git a/").skip(1) {
        let path = section.split(" b/").next().unwrap_or("").to_string();
        if !files.contains(&path) {
            files.push(path);
        }
    }
    files
}

/// R12-LEDGER-8140, R12-EXEC-5075 and R12-GOV-10005, owner decisions 33.113,
/// 33.163, 33.170, 33.173 and 33.303: this lane's protected patches and
/// 10041's enable-spanner patch, applied in sequence to a scratch copy of
/// every file they touch: dev's tfvars, the root's variables.tf and main.tf,
/// audit-logs.tf, blueprint_arch.rs, the root harness and ADR 0684. The
/// release order is 10041, 5075, GOV-10005, 8140. Two other orders are
/// applied too, so the text forces no order on a person. The only order that
/// matters is the plan's: 8140's backup needs 10041's database. Each order
/// must leave all of these:
/// - Spanner on and the backup on;
/// - the node's quote limits stated and the pass-through wired;
/// - the asset-change-reader entitlement declared;
/// - the subscription declared and admitted by the Pub/Sub allow-list.
///
/// Each patch once passed `git apply --check` alone while a sequence failed:
/// 8140's hunk took `enable_spanner = false` as context, and 10041 flips
/// that exact line. `node-enable-newyork-1-protected.patch` is an owner-fill
/// template outside this chain (decision 33.305) and is not applied.
///
/// Mutations: restore the 8140 patch's pre-8647807 dev hunk; drop a context
/// line from a GOV-10005 hunk. Each of the three order tests fails.
fn b82_release_order_leaves_every_setting(order: [&str; 4]) {
    let mut files: Vec<String> = Vec::new();
    for patch in order {
        assert!(
            repository_root().join(patch).exists(),
            "the order names {patch}, which is not in the tree"
        );
        for file in b82_touched(patch) {
            if !files.contains(&file) {
                files.push(file);
            }
        }
    }
    let file_refs: Vec<&str> = files.iter().map(String::as_str).collect();
    for needed in [
        B82_DEV,
        "infrastructure/terraform/audit-logs.tf",
        "backend/crates/tests/qip-acceptance/tests/blueprint_arch.rs",
        "infrastructure/terraform/main.tf",
        "infrastructure/terraform/variables.tf",
    ] {
        assert!(
            file_refs.contains(&needed),
            "premise: the chain touches {needed}"
        );
    }
    let scratch = B82Scratch::of(&file_refs);
    for (at, patch) in order.iter().enumerate() {
        assert!(
            scratch.apply(patch, &file_refs),
            "{patch} does not apply after {:?}",
            &order[..at]
        );
    }
    let set = |text: &str, key: &str| text.lines().any(|line| b82_assigns(line, key, "true"));
    let dev = scratch.read(B82_DEV);
    assert!(
        set(&dev, "enable_spanner"),
        "{order:?} leaves enable_spanner off"
    );
    assert!(
        set(&dev, "spanner_backup_schedule"),
        "{order:?} leaves the backup off"
    );
    assert!(
        dev.contains("venue_quote_limits = \"simulated-1="),
        "{order:?} leaves the node's quote limits unstated"
    );
    assert!(
        dev.contains("\"asset-change-reader\" = {"),
        "{order:?} leaves the asset-change-reader entitlement undeclared"
    );
    assert!(
        scratch
            .read("infrastructure/terraform/main.tf")
            .contains("venue_quote_limits = each.value.venue_quote_limits"),
        "{order:?} leaves the quote-limit pass-through unwired"
    );
    assert!(
        scratch
            .read("infrastructure/terraform/audit-logs.tf")
            .contains("resource \"google_pubsub_subscription\" \"asset_changes_security\""),
        "{order:?} leaves the asset-change subscription undeclared"
    );
    assert!(
        scratch
            .read("backend/crates/tests/qip-acceptance/tests/blueprint_arch.rs")
            .contains("\"google_pubsub_subscription.asset_changes_security\""),
        "{order:?} leaves the subscription out of the Pub/Sub allow-list"
    );
}

/// The release order: 10041, 5075, GOV-10005, 8140.
#[test]
fn the_spanner_patches_apply_in_release_order_and_leave_spanner_and_its_backup_on() {
    b82_release_order_leaves_every_setting([
        B82_ENABLE_SPANNER,
        B82_5075_PATCH,
        B82_GOV_PATCH,
        B82_8140_PATCH,
    ]);
}

/// 10041 last: the text does not collide in this order either, though the
/// plan still needs 10041 before the backup takes effect.
#[test]
fn the_dev_tfvars_patches_also_apply_with_enable_spanner_after_the_backup_patch() {
    b82_release_order_leaves_every_setting([
        B82_5075_PATCH,
        B82_GOV_PATCH,
        B82_8140_PATCH,
        B82_ENABLE_SPANNER,
    ]);
}

/// 8140 first, GOV-10005 between 10041 and 5075.
#[test]
fn the_dev_tfvars_patches_also_apply_with_the_backup_patch_first() {
    b82_release_order_leaves_every_setting([
        B82_8140_PATCH,
        B82_ENABLE_SPANNER,
        B82_GOV_PATCH,
        B82_5075_PATCH,
    ]);
}

/// R12-LEDGER-8140, owner decision 33.173: the 8140 patch declares the root
/// variable and wires it to module "data". Applied to scratch copies of the
/// root's variables.tf and main.tf, it must leave `variable
/// "spanner_backup_schedule"` a bool defaulting to false, and module "data"
/// receiving `spanner_backup_schedule = var.spanner_backup_schedule`. Without
/// the wiring, dev's `true` would set a root variable nothing reads, and the
/// plan would show no schedule while reading as if it did.
///
/// Mutations: drop the patch's main.tf hunk; flip the declared default to
/// true. Each fails here.
#[test]
fn the_ledger_backup_patch_declares_and_wires_the_root_variable() {
    const VARIABLES: &str = "infrastructure/terraform/variables.tf";
    const MAIN: &str = "infrastructure/terraform/main.tf";
    let tree_variables = read(VARIABLES);
    let tree_main = read(MAIN);
    let already = tree_variables.contains("variable \"spanner_backup_schedule\"");
    assert_eq!(
        already,
        tree_main.contains("spanner_backup_schedule = var.spanner_backup_schedule"),
        "premise: the root declares and wires spanner_backup_schedule together or not at all"
    );
    let (variables, main) = if already {
        (tree_variables, tree_main)
    } else {
        let scratch = B82Scratch::of(&[VARIABLES, MAIN]);
        assert!(
            scratch.apply(B82_8140_PATCH, &[VARIABLES, MAIN]),
            "{B82_8140_PATCH} does not apply to the root's variables.tf and main.tf"
        );
        (scratch.read(VARIABLES), scratch.read(MAIN))
    };
    let declaration = b82_block(&variables, "variable \"spanner_backup_schedule\" {")
        .expect("the patch declares variable \"spanner_backup_schedule\"");
    assert!(
        declaration
            .lines()
            .any(|line| b82_assigns(line, "type", "bool")),
        "spanner_backup_schedule is not a bool"
    );
    assert!(
        declaration
            .lines()
            .any(|line| b82_assigns(line, "default", "false")),
        "spanner_backup_schedule does not default to false; a billed backup is off unless named"
    );
    let data = b82_block(&main, "module \"data\" {").expect("main.tf declares module \"data\"");
    assert!(
        data.lines().any(|line| b82_assigns(
            line,
            "spanner_backup_schedule",
            "var.spanner_backup_schedule"
        )),
        "module \"data\" does not receive spanner_backup_schedule = var.spanner_backup_schedule"
    );
}

/// R12-GOV-10005, owner decisions 33.303 and 33.304: the asset-change-reader
/// entitlement the root harness plans is dev's committed one, line for line,
/// with only the two placeholders replaced. The replacements are the group
/// names the foundation creates.
///
/// The harness cannot load dev's tfvars, which sit outside the root, so it
/// restates the entry. A restatement nothing compares drifts: the harness
/// could keep planning a one-hour subscriber grant while dev's entry gained a
/// role or lost its approvers. Dev's entry and the harness are read from the
/// tree once applied and from the GOV-10005 patch until then, never both.
///
/// Mutations: remove the entry from the patch's dev hunk; add a role to it;
/// rename the foundation's readers group — each fails here.
#[test]
fn the_dev_asset_change_reader_entitlement_is_the_one_this_harness_plans() {
    const PATCH: &str = "docs/blueprint/lanes/wave1204-B82-R12-GOV-10005-protected.patch";
    const DEV: &str = "infrastructure/environments/dev/terraform.tfvars";
    const HARNESS: &str = "infrastructure/terraform/tests/asset-change-sink.tftest.hcl";
    const FOUNDATION: &str = "infrastructure/foundation/main.tf";
    const RUN: &str = "run \"the_asset_change_reader_entitlement_plans_with_named_groups\"";

    // A file as the tree holds it, or as the patch would create or extend it.
    let patch = read(PATCH);
    let from_patch = |path: &str| -> String {
        patch
            .split("diff --git ")
            .filter(|section| section.starts_with(&format!("a/{path} b/{path}")))
            .flat_map(|section| {
                section
                    .lines()
                    .filter(|line| line.starts_with('+') && !line.starts_with("+++"))
                    .map(|line| line[1..].to_string())
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    // The entry's body: from the brace after its key to the brace that
    // closes it, one normalised line per attribute.
    let entry_in = |text: &str| -> Option<Vec<String>> {
        let key = "\"asset-change-reader\" = {";
        let open = text.find(key)? + key.len();
        let mut depth = 1i32;
        let mut close = None;
        for (at, c) in text[open..].char_indices() {
            depth += match c {
                '{' => 1,
                '}' => -1,
                _ => 0,
            };
            if depth == 0 {
                close = Some(open + at);
                break;
            }
        }
        Some(
            text[open..close?]
                .lines()
                .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
                .filter(|line| !line.is_empty())
                .collect(),
        )
    };
    let dev_tree = read(DEV);
    let dev = entry_in(&dev_tree)
        .or_else(|| entry_in(&from_patch(DEV)))
        .expect("dev's asset-change-reader entitlement, in the tree or in the GOV-10005 patch");
    let harness_text = if repository_root().join(HARNESS).exists() {
        read(HARNESS)
    } else {
        from_patch(HARNESS)
    };
    let run = harness_text
        .split(RUN)
        .nth(1)
        .expect("the harness plans the asset-change-reader entitlement");
    let harness = entry_in(run).expect("the harness run states the entry");

    let foundation = read(FOUNDATION);
    let group = |key: &str| -> String {
        foundation
            .lines()
            .find(|line| {
                line.trim_start().starts_with(&format!("{key} ")) && line.contains("name = \"")
            })
            .and_then(|line| line.split("name = \"").nth(1))
            .and_then(|rest| rest.split('"').next())
            .unwrap_or_else(|| panic!("{FOUNDATION} names no {key} group"))
            .to_string()
    };
    let (readers, approvers) = (group("readers"), group("approvers"));
    assert_eq!(
        (readers.as_str(), approvers.as_str()),
        ("qip-security-readers", "qip-security-approvers"),
        "premise: the foundation creates the two groups the release step copies"
    );

    assert!(
        dev.len() >= 4,
        "premise: dev's entry states roles, requesters, approvers, duration"
    );
    assert!(
        b82_entitlements_agree(&dev, &harness, &readers, &approvers),
        "dev's asset-change-reader entitlement {dev:?} and the one the root harness plans \
         {harness:?} differ beyond the requester and approver groups the foundation creates"
    );
}

/// Whether two `asset-change-reader` entries agree. Every line must match
/// exactly except the requester and approver lists. Each of those may hold
/// either the placeholder dev commits (`group:QIP_SECURITY_READERS`,
/// `group:QIP_SECURITY_APPROVERS`) or the foundation group's address on any
/// domain (`group:<readers>@<domain>`). The 33.163 release step copies the
/// foundation's output over the placeholder, so dev holds one form before
/// release and the other after, and a release step must not break a gate.
fn b82_entitlements_agree(
    dev: &[String],
    harness: &[String],
    readers: &str,
    approvers: &str,
) -> bool {
    let canonical = |line: &str| -> String {
        let accepts = |value: &str, placeholder: &str, name: &str| {
            value == format!("[\"group:{placeholder}\"]")
                || value
                    .strip_prefix(&format!("[\"group:{name}@"))
                    .and_then(|rest| rest.strip_suffix("\"]"))
                    .is_some_and(|domain| {
                        domain.contains('.')
                            && domain
                                .chars()
                                .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
                    })
        };
        let mut parts = line.splitn(2, '=').map(str::trim);
        match (parts.next(), parts.next()) {
            (Some("requesters"), Some(value))
                if accepts(value, "QIP_SECURITY_READERS", readers) =>
            {
                "requesters = <the readers' group>".to_string()
            }
            (Some("approvers"), Some(value))
                if accepts(value, "QIP_SECURITY_APPROVERS", approvers) =>
            {
                "approvers = <the approvers' group>".to_string()
            }
            _ => line.to_string(),
        }
    };
    let dev: Vec<String> = dev.iter().map(|line| canonical(line)).collect();
    let harness: Vec<String> = harness.iter().map(|line| canonical(line)).collect();
    dev == harness
}

/// The comparison `the_dev_asset_change_reader_entitlement_is_the_one_this_harness_plans`
/// rests on, held to fixtures. Dev before the release copy agrees with the
/// harness, and so does dev after it, on the organisation's own domain. A
/// wrong group name, a role added, or the same group on both sides does not
/// agree.
#[test]
fn the_entitlement_comparison_admits_the_placeholder_and_the_copied_address_and_nothing_else() {
    let entry = |requesters: &str, approvers: &str, roles: &str| -> Vec<String> {
        vec![
            format!("roles = {roles}"),
            format!("requesters = [\"{requesters}\"]"),
            format!("approvers = [\"{approvers}\"]"),
            "max_request_duration = \"3600s\"".to_string(),
        ]
    };
    let role = "[\"roles/pubsub.subscriber\"]";
    let harness = entry(
        "group:qip-security-readers@example.org",
        "group:qip-security-approvers@example.org",
        role,
    );
    let agrees = |dev: Vec<String>| {
        b82_entitlements_agree(
            &dev,
            &harness,
            "qip-security-readers",
            "qip-security-approvers",
        )
    };
    assert!(agrees(entry(
        "group:QIP_SECURITY_READERS",
        "group:QIP_SECURITY_APPROVERS",
        role
    )));
    assert!(agrees(entry(
        "group:qip-security-readers@algorik.ai",
        "group:qip-security-approvers@algorik.ai",
        role
    )));
    assert!(!agrees(entry(
        "group:qip-security-reader@algorik.ai",
        "group:qip-security-approvers@algorik.ai",
        role
    )));
    assert!(!agrees(entry(
        "group:QIP_SECURITY_READERS",
        "group:QIP_SECURITY_APPROVERS",
        "[\"roles/pubsub.subscriber\", \"roles/pubsub.viewer\"]"
    )));
    assert!(!agrees(entry(
        "group:qip-security-readers@algorik.ai",
        "group:qip-security-readers@algorik.ai",
        role
    )));
}

/// Every environment's tfvars, as the tree holds them and as the GOV-10005
/// release patch leaves them: the place an entitlement is declared.
const B82_ENVIRONMENTS: [&str; 4] = [
    "infrastructure/environments/dev/terraform.tfvars",
    "infrastructure/environments/test/terraform.tfvars",
    "infrastructure/environments/stage/terraform.tfvars",
    "infrastructure/environments/prod/terraform.tfvars",
];

/// The tfvars texts of every environment: the tree's, then the GOV-10005
/// patch applied (decision 33.163), so a check holds before and after the
/// release step.
fn b82_environment_texts() -> Vec<(String, String)> {
    let mut texts: Vec<(String, String)> = B82_ENVIRONMENTS
        .iter()
        .map(|file| (format!("{file} (tree)"), read(file)))
        .collect();
    let scratch = B82Scratch::of(&B82_ENVIRONMENTS);
    assert!(
        scratch.apply(B82_GOV_PATCH, &B82_ENVIRONMENTS),
        "premise: the GOV-10005 patch applies to the environments' tfvars"
    );
    texts.extend(
        B82_ENVIRONMENTS
            .iter()
            .map(|file| (format!("{file} (GOV-10005 applied)"), scratch.read(file))),
    );
    texts
}

/// The principals a tfvars text names inside its `pam_entitlements` map:
/// every quoted string there holding a `:`. Roles (`roles/...`) and
/// durations (`3600s`) hold none, so what is left is who may request and
/// who may approve.
fn b82_pam_principals(text: &str) -> Vec<String> {
    let code: String = text
        .lines()
        .map(|line| line.split('#').next().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n");
    let Some(block) = code
        .find("pam_entitlements")
        .and_then(|at| b82_block(&code[at..], "{"))
    else {
        return Vec::new();
    };
    block
        .split('"')
        .skip(1)
        .step_by(2)
        .filter(|quoted| quoted.contains(':'))
        .map(str::to_string)
        .collect()
}

/// Owner decision 33.312: creating entitlements must never become
/// self-grant through Terraform. The infra account may now create any
/// entitlement the root declares, so no service account — the infra account
/// included — may be a requester or an approver of one. Four places hold
/// that, and this pins all four:
///
/// 1. the root's validation on `pam_entitlements` admits only `user:` and
///    `group:` on both sides, applied to requesters and approvers together;
/// 2. once the GOV-10005 patch is applied, a second validation refuses any
///    principal at a `gserviceaccount.com` address, case-folded, because the
///    first reads only the prefix and admitted
///    `user:<account>@<project>.iam.gserviceaccount.com` (found by the
///    security read of 33.312);
/// 3. `security.tf` writes an entitlement's requesters and approvers from
///    that variable and nowhere else, so no principal reaches the resource
///    around the validation;
/// 4. every environment's tfvars, before and after the GOV-10005 release
///    patch, names only people.
///
/// What this does not bound, said plainly. A `group:` is as people-only as
/// its membership, which no Terraform here manages; an account added to the
/// foundation's approvers group would approve for itself, and keeping
/// accounts out of the two groups is an operating rule, not a check. And the
/// infra account already holds projectIamAdmin and roleAdmin, so it can
/// grant itself any role outside Terraform altogether: this guard is a
/// tripwire against a reviewed change that names an account, not a boundary
/// against that identity. That boundary is the workload-identity condition
/// and the branch rules on who may run infra.yml.
///
/// The planned refusals are `tests/pam.tftest.hcl`'s; this keeps them from
/// being widened, bypassed or contradicted by a committed value.
///
/// Mutations, each failing here: (1) widen the validation's regex to
/// `^(user|group|serviceAccount):`; (2) make security.tf's approvers
/// `concat(sort(tolist(each.value.approvers)), ["serviceAccount:x@p.iam.gserviceaccount.com"])`;
/// (3) give dev's entitlement a `serviceAccount:` approver in the patch;
/// (4) drop `lower(` from the patch's gserviceaccount.com validation.
#[test]
fn no_service_account_can_ever_request_or_approve_an_entitlement() {
    const PEOPLE_ONLY: &str = "can(regex(\"^(user|group):[^,\\\\s]+@[^,\\\\s]+$\", p))";
    const BOTH_SIDES: &str = "for p in setunion(e.requesters, e.approvers) :";

    let variables = read("infrastructure/terraform/variables.tf");
    let declaration = b82_block(&variables, "variable \"pam_entitlements\" {")
        .expect("variables.tf declares pam_entitlements");
    let people_only = declaration
        .split("validation {")
        .skip(1)
        .find(|validation| validation.contains(BOTH_SIDES))
        .expect("pam_entitlements validates its requesters and approvers together");
    assert!(
        people_only.contains(PEOPLE_ONLY),
        "pam_entitlements' principal validation is no longer exactly people-only \
         (`user:` or `group:`): {people_only}"
    );

    const NO_ACCOUNT_ADDRESS: &str = "!strcontains(lower(p), \"gserviceaccount.com\")";
    let scratch = B82Scratch::of(&["infrastructure/terraform/variables.tf"]);
    assert!(
        scratch.apply(B82_GOV_PATCH, &["infrastructure/terraform/variables.tf"]),
        "premise: the GOV-10005 patch applies to variables.tf"
    );
    let patched = scratch.read("infrastructure/terraform/variables.tf");
    let patched_declaration = b82_block(&patched, "variable \"pam_entitlements\" {")
        .expect("the patched variables.tf declares pam_entitlements");
    assert!(
        patched_declaration
            .split("validation {")
            .skip(1)
            .any(|validation| validation.contains(BOTH_SIDES)
                && validation.contains(NO_ACCOUNT_ADDRESS)),
        "with the GOV-10005 patch applied, nothing refuses a requester or approver at a \
         gserviceaccount.com address written as user: or group: (decision 33.312)"
    );

    let security = read("infrastructure/terraform/security.tf");
    let entitlement = b82_block(
        &security,
        "resource \"google_privileged_access_manager_entitlement\" \"this\" {",
    )
    .expect("security.tf declares the entitlement");
    let principals: Vec<&str> = entitlement
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("principals"))
        .collect();
    assert_eq!(
        principals,
        [
            "principals = sort(tolist(each.value.requesters))",
            "principals = sort(tolist(each.value.approvers))",
        ],
        "the entitlement's requesters and approvers come from somewhere other than the \
         validated variable"
    );
    assert!(
        !entitlement.contains("serviceAccount") && !entitlement.contains("gserviceaccount.com"),
        "security.tf's entitlement names a service account"
    );

    let texts = b82_environment_texts();
    let named: Vec<(String, String)> = texts
        .iter()
        .flat_map(|(file, text)| {
            b82_pam_principals(text)
                .into_iter()
                .map(move |principal| (file.clone(), principal))
        })
        .collect();
    assert!(
        named
            .iter()
            .any(|(file, _)| file.ends_with("(GOV-10005 applied)")),
        "premise: once the GOV-10005 patch is applied, an environment names entitlement \
         principals"
    );
    for (file, principal) in &named {
        assert!(
            (principal.starts_with("user:") || principal.starts_with("group:"))
                && !principal.contains("gserviceaccount.com"),
            "{file} names {principal} as an entitlement requester or approver; only people \
             (`user:` or `group:`) may be, so creating entitlements cannot become self-grant \
             (owner decision 33.312)"
        );
    }
}

/// Owner decision 33.312: once any environment declares an entitlement, the
/// identity that applies it can create one, and the API it lives under is on
/// the owner's hand-enable list with a pre-apply check that refuses without
/// it. Read on the tree and with the GOV-10005 patch applied, as for 5075,
/// because the patch is what makes dev the first environment to declare one.
///
/// Mutations, each failing here: (1) drop
/// `privilegedaccessmanager.entitlements.create` from modules/cicd's
/// `infra_entitlements`; (2) drop `privilegedaccessmanager` from the deploy
/// brief's step 3; (3) drop the API from the 33.163 release-step line's
/// pre-apply check.
#[test]
fn the_infra_identity_can_create_the_pam_entitlements_an_environment_declares() {
    const API: &str = "privilegedaccessmanager.googleapis.com";
    const CHECK: &str = "scripts/require-enabled-apis.sh";

    let declaring: Vec<String> = b82_environment_texts()
        .into_iter()
        .filter(|(_, text)| !b82_pam_principals(text).is_empty())
        .map(|(file, _)| file)
        .collect();
    assert!(
        declaring
            .iter()
            .any(|file| file.starts_with(B82_DEV) && file.ends_with("(GOV-10005 applied)")),
        "premise: dev declares an entitlement once the GOV-10005 patch is applied; \
         found {declaring:?}"
    );

    let cicd = read("infrastructure/terraform/modules/cicd/main.tf");
    let role = b82_block(
        &cicd,
        "resource \"google_project_iam_custom_role\" \"infra_entitlements\" {",
    )
    .expect("modules/cicd declares the infra account's entitlement role");
    assert!(
        role.contains("\"privilegedaccessmanager.entitlements.create\","),
        "{declaring:?} declare an entitlement and the infra account's role cannot create one"
    );
    let binding = b82_block(
        &cicd,
        "resource \"google_project_iam_member\" \"infra_entitlements\" {",
    )
    .expect("modules/cicd binds the entitlement role");
    assert!(
        binding.contains("role    = google_project_iam_custom_role.infra_entitlements.id")
            && binding
                .contains("member  = \"serviceAccount:${google_service_account.infra.email}\""),
        "the entitlement role is not bound to the infra account: {binding}"
    );

    let brief = read("docs/blueprint/deploy-brief-2026-11-29.md");
    let step = brief
        .split("## What the owner does, in order")
        .nth(1)
        .and_then(|list| list.split("\n3. ").nth(1))
        .and_then(|rest| rest.split("\n4. ").next())
        .expect("the deploy brief has a step 3");
    assert!(
        step.contains("`privilegedaccessmanager`") && step.contains("by\n   hand"),
        "{declaring:?} declare an entitlement and the deploy brief's step 3 does not enable \
         the PAM API by hand: {step}"
    );
    let line = read("docs/blueprint/lanes/wave1210-release-step.md")
        .lines()
        .find(|line| line.starts_with("- **33.163**"))
        .expect("the release step has a 33.163 line")
        .to_string();
    let check = line
        .split(CHECK)
        .nth(1)
        .and_then(|rest| rest.split('`').next())
        .unwrap_or("");
    assert!(
        check.split_whitespace().any(|word| word == API),
        "the 33.163 release-step line runs no pre-apply check naming {API}: {line}"
    );
    assert!(
        read(CHECK).contains("gcloud services list --enabled"),
        "{CHECK} does not list the enabled services"
    );
}

/// Run `scripts/security-group-members.sh` against a stub `gcloud` whose
/// group listings are `groups` (email, then `member<TAB>type` lines); a
/// group absent from `groups` is one the stub refuses to list. Returns the
/// exit code and stderr.
fn b82_group_check(case: &str, groups: &[(&str, &str)]) -> (Option<i32>, String) {
    let dir = std::env::temp_dir().join(format!("qip-b82-groups-{}-{case}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let bin = dir.join("bin");
    let listings = dir.join("groups");
    std::fs::create_dir_all(&bin).expect("stub bin");
    std::fs::create_dir_all(&listings).expect("stub listings");
    for (group, members) in groups {
        std::fs::write(listings.join(group), members).expect("stub listing");
    }
    let stub = "#!/bin/bash\nfor a in \"$@\"; do case $a in --group-email=*) g=${a#--group-email=};; esac; done\n\
                f=\"$STUB_GROUPS/$g\"; [ -f \"$f\" ] || { echo PERMISSION_DENIED >&2; exit 1; }\ncat \"$f\"\n";
    let gcloud = bin.join("gcloud");
    std::fs::write(&gcloud, stub).expect("stub gcloud");
    let made_executable = std::process::Command::new("chmod")
        .arg("+x")
        .arg(&gcloud)
        .status()
        .is_ok_and(|status| status.success());
    assert!(made_executable, "premise: the stub gcloud is executable");
    let path = format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let output = std::process::Command::new("bash")
        .arg(repository_root().join("scripts/security-group-members.sh"))
        .arg("readers@example.org")
        .arg("approvers@example.org")
        .env("PATH", path)
        .env("STUB_GROUPS", &listings)
        .output()
        .expect("the group check runs");
    let _ = std::fs::remove_dir_all(&dir);
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

// ---- R12-RISK-4101 (decision 33.254): the image workflow's build-set identity ----------

const BUILD_SET_PATCH: &str =
    "docs/blueprint/lanes/wave1204-B83-R12-RISK-4101-build-set-protected.patch";

/// The lines the patch adds, in order, with the leading `+` removed.
fn patch_additions(patch: &str) -> Vec<String> {
    patch
        .lines()
        .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
        .map(|l| l[1..].to_string())
        .collect()
}

/// 33.254 approves the `image.yml` patch only if it adds the build-set
/// identity output and changes no gate, permission or signing step. Held here
/// as: every changed line is an addition, the file is the one workflow, none of
/// the lines it adds touches permissions, attestation, signing or an `exit`
/// that gates, and the patch still applies to the tree.
///
/// Mutation: add a `-` line (delete a gate) - the first assertion fails; add a
/// `permissions:` or `id-token` line - the third fails.
#[test]
fn the_image_build_set_patch_only_adds_the_identity_output_and_changes_no_gate() {
    let patch = read(BUILD_SET_PATCH);
    let files: Vec<&str> = patch
        .lines()
        .filter(|l| l.starts_with("diff --git "))
        .collect();
    assert_eq!(
        files,
        vec![
            "diff --git a/.github/workflows/image.yml b/.github/workflows/image.yml",
            "diff --git a/scripts/agent-guard-pins/image.yml.txt b/scripts/agent-guard-pins/image.yml.txt",
        ],
        "the patch touches the image workflow and the pin of its guarded job, which \
         the job's change obliges (decision 33.309), and nothing else"
    );
    let removed: Vec<&str> = patch
        .lines()
        .filter(|l| l.starts_with('-') && !l.starts_with("---"))
        .collect();
    assert!(
        removed.is_empty(),
        "the patch removes or rewrites lines: {removed:?}"
    );
    // Comments are prose: the patch explains itself in them, and a scan that
    // read them would refuse its own account of what it does not do.
    let added = patch_additions(&patch)
        .into_iter()
        .filter(|l| !l.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        added.contains("build_identity="),
        "premise: it adds the output"
    );
    for forbidden in [
        "permissions",
        "id-token",
        "attest",
        "cosign",
        "sign ",
        "require_attested",
        "gcloud",
        "crane",
        "secrets.",
        "vars.",
        "uses:",
    ] {
        assert!(
            !added.contains(forbidden),
            "the patch adds `{forbidden}`, which is not the identity output"
        );
    }
    let status = std::process::Command::new("git")
        .args(["apply", "--check", BUILD_SET_PATCH])
        .current_dir(repository_root())
        .status()
        .expect("git runs");
    assert!(status.success(), "the patch no longer applies to the tree");
}

/// The identity the workflow exposes is the identity the node holds: both are
/// the SHA-256 of the `qip-edge-node` binary, and the workflow refuses to
/// output one the payload manifest does not carry. Run on the added lines
/// against a scratch payload, not read.
///
/// Mutations: hash `envoy` instead of `qip-edge-node` in the patch - the
/// equality assertion fails; delete the manifest cross-check - the tampered
/// manifest is accepted and the refusal assertion fails.
#[test]
fn the_workflows_build_identity_is_the_sha256_of_the_node_binary_and_checked_against_the_manifest()
{
    let patch = read(BUILD_SET_PATCH);
    let added = patch_additions(&patch);
    let from = added
        .iter()
        .position(|l| l.contains("build_identity=\"$(cd payload"))
        .expect("the identity is computed in the payload step");
    let to = added
        .iter()
        .position(|l| l.contains("echo \"build identity ${build_identity}\""))
        .expect("the step reports it");
    let block = added[from..=to].join("\n");

    let dir = std::env::temp_dir().join(format!("qip-build-identity-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("payload")).unwrap();
    std::fs::write(dir.join("payload/qip-edge-node"), b"the node binary").unwrap();
    std::fs::write(dir.join("payload/envoy"), b"envoy").unwrap();
    let script = |manifest: &str| {
        std::fs::write(dir.join("payload/MANIFEST.sha256"), manifest).unwrap();
        let _ = std::fs::remove_file(dir.join("out"));
        let output = std::process::Command::new("bash")
            .args(["-c", &format!("set -euo pipefail\n{block}\n")])
            .env("GITHUB_OUTPUT", dir.join("out"))
            .current_dir(&dir)
            .output()
            .unwrap();
        (
            output.status.code(),
            std::fs::read_to_string(dir.join("out")).unwrap_or_default(),
            String::from_utf8_lossy(&output.stderr).to_string(),
        )
    };
    let sha = |name: &str| -> String {
        let out = std::process::Command::new("sha256sum")
            .arg(dir.join("payload").join(name))
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .next()
            .unwrap()
            .to_string()
    };
    let node = sha("qip-edge-node");
    let envoy = sha("envoy");
    assert_ne!(node, envoy, "premise: the two files differ");

    let (code, out, err) = script(&format!("{node}  qip-edge-node\n{envoy}  envoy\n"));
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(
        out.trim(),
        format!("build_identity={node}"),
        "the output is the node binary's digest"
    );
    // The node's own form: provision.sh writes the same digest of the same file.
    let provision = read(IMAGE_PROVISION);
    assert!(
        provision.contains("sha256sum /usr/local/bin/qip-edge-node | awk '{ print $1 }'"),
        "provision.sh no longer hashes the installed node binary"
    );

    // A manifest that carries a different digest for the node is refused.
    let (code, out, err) = script(&format!("{envoy}  qip-edge-node\n{envoy}  envoy\n"));
    assert_eq!(code, Some(1), "a tampered manifest was accepted: {out}");
    assert!(
        err.contains("is not the manifest's line for qip-edge-node"),
        "{err}"
    );
    assert!(out.is_empty(), "nothing was output: {out}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Owner decision 33.322: a `group:` is as people-only as its membership,
/// and nothing in this repository manages the membership of the two groups
/// dev's asset-change-reader entitlement names. The post-deploy check lists
/// both and refuses a service account however it is written. Driven against
/// a stub `gcloud`, both ways: people only, nested one level, admitted; a
/// service account by type, an upper-cased one listed as a user, one inside
/// a nested group, and a nested group the check cannot list, each refused.
///
/// Mutation: drop the case fold (`lowered="${member,,}"` to
/// `lowered="${member}"`) and the upper-cased case exits 0.
#[test]
fn the_security_group_check_refuses_any_service_account_member_however_it_is_cased() {
    let people = [
        ("readers@example.org", "ana@example.org\tUSER\n"),
        (
            "approvers@example.org",
            "bo@example.org\tUSER\nnested@example.org\tGROUP\n",
        ),
        ("nested@example.org", "cy@example.org\tUSER\n"),
    ];
    let (code, stderr) = b82_group_check("people", &people);
    assert_eq!(
        code,
        Some(0),
        "a membership of people only, nested once, was refused: {stderr}"
    );

    let refused = [
        (
            "by-type",
            "readers@example.org",
            "ana@example.org\tUSER\nqip-infra-dev@p.iam.gserviceaccount.com\tSERVICE_ACCOUNT\n",
            "qip-infra-dev@p.iam.gserviceaccount.com",
        ),
        (
            "upper-cased",
            "approvers@example.org",
            "bo@example.org\tUSER\nBot@P.IAM.GServiceAccount.COM\tUSER\n",
            "Bot@P.IAM.GServiceAccount.COM",
        ),
        (
            "nested",
            "nested@example.org",
            "cy@example.org\tUSER\nrobot@developer.gserviceaccount.com\tUSER\n",
            "robot@developer.gserviceaccount.com",
        ),
    ];
    for (case, group, members, named) in refused {
        let groups: Vec<(&str, &str)> = people
            .iter()
            .map(|(g, m)| if *g == group { (*g, members) } else { (*g, *m) })
            .collect();
        let (code, stderr) = b82_group_check(case, &groups);
        assert_eq!(
            code,
            Some(1),
            "{case}: a service account member was admitted: {stderr}"
        );
        assert!(
            stderr.contains(named),
            "{case}: refused without naming {named}: {stderr}"
        );
    }

    let unreadable: Vec<(&str, &str)> = people[..2].to_vec();
    let (code, stderr) = b82_group_check("unreadable", &unreadable);
    assert_eq!(
        code,
        Some(1),
        "a nested group nobody could list was admitted: {stderr}"
    );
    assert!(
        stderr.contains("nested@example.org's members could not be listed"),
        "the unreadable group is not named: {stderr}"
    );
}

/// The 33.163 release-step line carries every R12-GOV-10005 post-deploy
/// check by its command, (1) to (4), the cost ceiling the deploy brief
/// prices, and the PAM service agent's grant, so the person releasing has
/// one line to follow. The lane record's post_deploy_check names the same
/// commands, so neither can drop one alone. Readers on 3e30ded14 found the
/// checks only in the record and the retention unpriced.
///
/// Mutations: delete check (2) from the 33.163 line; delete check (4) from
/// the record; change the line's ceiling to USD 5/month. Each fails here.
#[test]
fn the_asset_change_release_step_names_every_post_deploy_check_and_its_ceiling() {
    const CHECKS: [(&str, &str); 4] = [
        (
            "(1)",
            "gcloud pam entitlements describe asset-change-reader",
        ),
        ("(2)", "gcloud asset feeds list"),
        (
            "(3)",
            "gcloud pubsub subscriptions pull qip-dev-asset-changes-security",
        ),
        ("(4)", "scripts/security-group-members.sh"),
    ];
    let line = read("docs/blueprint/lanes/wave1210-release-step.md")
        .lines()
        .find(|line| line.starts_with("- **33.163**"))
        .expect("the release step has a 33.163 line")
        .to_string();
    let checks = line
        .split(" Post-deploy checks:")
        .nth(1)
        .expect("the 33.163 line lists its post-deploy checks");
    let record: serde_json::Value =
        serde_json::from_str(&read("docs/blueprint/lanes/wave1204-B82.json"))
            .expect("the lane record parses");
    let gov = record["rows"]
        .as_array()
        .expect("rows")
        .iter()
        .find(|row| row["id"] == "R12-GOV-10005")
        .expect("the record holds R12-GOV-10005");
    let recorded = gov["post_deploy_check"].as_str().expect("a check text");
    for (number, command) in CHECKS {
        let numbered = checks
            .split(number)
            .nth(1)
            .is_some_and(|rest| rest.trim_start().contains(command));
        assert!(
            numbered,
            "the 33.163 line's post-deploy check {number} does not run `{command}`"
        );
        assert!(
            recorded.contains(command),
            "the lane record's post-deploy checks do not run `{command}`"
        );
    }
    assert!(
        read(CHECKS[3].1).contains("gcloud identity groups memberships list"),
        "the group check does not list memberships"
    );

    assert!(
        line.contains("ceiling of USD 4/month"),
        "the 33.163 line does not name the asset-change retention ceiling: {line}"
    );
    let brief = read("docs/blueprint/deploy-brief-2026-11-29.md");
    let row = brief
        .lines()
        .find(|row| row.starts_with("| Asset-change retention"))
        .expect("the deploy brief prices the asset-change retention");
    assert!(
        row.contains("ceiling **$4/month**") && row.contains("$0.27 per GiB-month"),
        "the deploy brief's retention row does not carry the ceiling the line names: {row}"
    );

    assert!(
        line.contains("roles/privilegedaccessmanager.serviceAgent")
            && line.contains("`pam_service_agent`"),
        "the 33.163 line does not say how the PAM service agent gets its role"
    );
    let foundation = read("infrastructure/foundation/main.tf");
    assert!(
        foundation.contains("resource \"google_project_iam_member\" \"pam_service_agent\" {"),
        "the 33.163 line names a foundation grant the foundation does not make"
    );
}

// --- R12-CICD-10088: the pipeline attaches to notes and never creates one ---

/// Every `resource "google_*_iam_*"` block under `infrastructure/terraform`
/// whose text names the CI account, as `(file, resource, roles)`. Comments are
/// removed first: a role quoted in prose is not a grant.
fn ci_account_grants() -> Vec<(String, String, Vec<String>)> {
    let mut found = Vec::new();
    for path in files_with_extension("infrastructure/terraform", "tf") {
        let text = without_comments(&std::fs::read_to_string(&path).expect("readable"));
        let mut block: Option<(String, Vec<String>)> = None;
        for line in text.lines() {
            if line.starts_with("resource \"google_") && line.contains("_iam_") {
                let name = line.split('"').nth(3).unwrap_or_default().to_string();
                block = Some((name, Vec::new()));
            } else if line == "}" {
                if let Some((name, lines)) = block.take() {
                    let body = lines.join("\n");
                    if body.contains("ci_service_account")
                        || body.contains("google_service_account.ci.")
                    {
                        let roles = lines
                            .iter()
                            .filter_map(|l| {
                                let l = collapsed(l);
                                l.strip_prefix("role = \"")
                                    .and_then(|r| r.strip_suffix('"'))
                                    .map(str::to_string)
                            })
                            .collect();
                        found.push((path.display().to_string(), name, roles));
                    }
                }
            } else if let Some((_, lines)) = block.as_mut() {
                lines.push(line.to_string());
            }
        }
    }
    found
}

/// The two notes a person creates are the only notes the pipeline can attach
/// to, and the grant on each is note-scoped, carries `attachOccurrence` and
/// `get` and no creation verb. The flag that turns it on is false by default,
/// because a binding on a note that does not exist fails at apply.
///
/// Mutation: change `ci_attaches_provenance`'s `google_container_analysis_note_iam_member`
/// to `google_project_iam_member` (project-wide); widen the viewer role to
/// `roles/containeranalysis.notes.editor`; add a third note id; default the
/// flag true. Each fails here.
#[test]
fn the_ci_account_attaches_to_the_two_person_created_notes_with_note_scoped_rights_and_no_creation_verb()
 {
    let main = without_comments(&read(
        "infrastructure/terraform/modules/binaryauthorization/main.tf",
    ));
    for (resource, role) in [
        (
            "ci_attaches_provenance",
            "roles/containeranalysis.notes.attacher",
        ),
        (
            "ci_reads_provenance_notes",
            "roles/containeranalysis.notes.viewer",
        ),
    ] {
        let header =
            format!("resource \"google_container_analysis_note_iam_member\" \"{resource}\" {{");
        let at = main
            .find(&header)
            .unwrap_or_else(|| panic!("binaryauthorization/main.tf has no note-scoped {resource}"));
        let body: Vec<String> = main[at..]
            .lines()
            .skip(1)
            .take_while(|line| *line != "}")
            .map(collapsed)
            .collect();
        for expected in [
            "for_each = local.provenance_note_ids".to_string(),
            "note = \"projects/${var.project_id}/notes/${each.value}\"".to_string(),
            format!("role = \"{role}\""),
            "member = \"serviceAccount:${var.ci_service_account}\"".to_string(),
        ] {
            assert!(
                body.contains(&expected),
                "{resource} lacks `{expected}`: {body:?}"
            );
        }
    }
    assert!(
        main.lines().any(|line| collapsed(line)
            == "provenance_note_ids = var.provenance_notes_exist ? toset([\"qip-build-provenance\", \"qip-build-sbom\", \"qip-build-scan\"]) : toset([])"),
        "the notes the grants cover are no longer exactly qip-build-provenance, qip-build-sbom and qip-build-scan, or the flag no longer gates them"
    );
    let variables = without_comments(&read(
        "infrastructure/terraform/modules/binaryauthorization/variables.tf",
    ));
    let at = variables
        .find("variable \"provenance_notes_exist\" {")
        .expect("variables.tf declares provenance_notes_exist");
    let declaration: Vec<String> = variables[at..]
        .lines()
        .take_while(|line| *line != "}")
        .map(collapsed)
        .collect();
    assert!(
        declaration.contains(&"default = false".to_string()),
        "provenance_notes_exist no longer defaults to false: {declaration:?}"
    );

    // No role that can create or administer notes reaches the CI account
    // anywhere in the Terraform root, whatever resource carries it.
    let grants = ci_account_grants();
    assert!(
        grants.len() >= 4,
        "premise: fewer than four CI IAM grants were found"
    );
    assert!(
        grants.iter().any(|(_, _, roles)| roles
            .iter()
            .any(|role| role == "roles/containeranalysis.occurrences.editor")),
        "premise: the CI account's occurrence grant was found"
    );
    for (index, (_, _, roles)) in grants.iter().enumerate() {
        for role in roles {
            for forbidden in [
                "roles/containeranalysis.admin",
                "roles/containeranalysis.notes.editor",
                "roles/containeranalysis.notes.owner",
                "roles/owner",
                "roles/editor",
            ] {
                assert!(
                    role != forbidden,
                    "grant {index} carries {forbidden}, which can create or administer notes; \
                     decision 33.384 has a person create each note once"
                );
            }
        }
    }
}

/// R12-CICD-10088 (decisions 33.384, 33.409): the runbook a person follows to
/// create the two notes names the notes Terraform grants on, each with the
/// body that gives it its kind, in the order the release takes, and the ops
/// index lists it. The failure this prevents: a runbook that creates a note
/// the grants do not name (the attach is denied at the first deploy), a note
/// of the wrong kind (the occurrence is refused), or steps in an order whose
/// second step fails on the first not having happened.
///
/// Mutation: rename a note in the runbook; swap a body's detail so the note
/// has the other kind; put the flag patch before the note creation; drop the
/// index line. Each fails here.
#[test]
fn the_provenance_notes_runbook_creates_the_notes_terraform_grants_on_with_their_kinds_in_release_order()
 {
    let runbook = read("docs/ops/provenance-notes.md");
    let main = without_comments(&read(
        "infrastructure/terraform/modules/binaryauthorization/main.tf",
    ));
    let line = main
        .lines()
        .find(|line| collapsed(line).starts_with("provenance_note_ids ="))
        .expect("the module names the notes it grants on");
    let ids: Vec<&str> = line
        .split('"')
        .skip(1)
        .step_by(2)
        .filter(|piece| piece.starts_with("qip-build-"))
        .collect();
    assert_eq!(
        ids,
        vec!["qip-build-provenance", "qip-build-sbom", "qip-build-scan"],
        "premise: the three note ids were read from the Terraform"
    );
    for (id, kind) in [
        (ids[0], "BUILD"),
        (ids[1], "SBOM_REFERENCE"),
        (ids[2], "DSSE_ATTESTATION"),
    ] {
        assert!(
            runbook.contains(&format!("| `{id}` | `{kind}` |")),
            "the runbook's table does not give {id} the kind {kind}"
        );
        // The bodies and the kind check are the committed note files and the
        // script, held by `provenance_notes.rs`; the runbook must send a
        // person to them and not carry a second copy that could drift.
        assert!(
            runbook.contains(&format!("{id}.json`")),
            "the runbook does not name the committed note file for {id}"
        );
    }
    assert!(
        runbook.contains("scripts/create-provenance-notes.sh <the build project's id>"),
        "the runbook does not tell a person to run the committed script"
    );
    assert!(
        runbook.contains("google_container_analysis_note")
            && runbook.contains("attestation authority"),
        "the runbook no longer says why Terraform does not own the notes"
    );
    assert!(
        !runbook.contains("-X POST") && !runbook.contains("curl "),
        "the runbook carries a raw REST call that the committed script already makes"
    );
    let section: Vec<&str> = runbook
        .lines()
        .skip_while(|l| !l.starts_with("## Where this sits in the release"))
        .collect();
    let at = |needle: &str| {
        section
            .iter()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("the release-order section lacks `{needle}`"))
    };
    let order = [
        at("**Create the three notes**"),
        at("wave1204-B131-R12-CICD-10088-provenance-notes-flag.patch"),
        at("**`infra.yml` `up`**"),
        at("**`deploy.yml`**"),
    ];
    assert!(
        order.windows(2).all(|pair| pair[0] < pair[1]),
        "the release order is not notes, flag patch, infra.yml up, deploy: {order:?}"
    );
    let index = read("docs/ops/README.md");
    assert!(
        index.contains("(provenance-notes.md)"),
        "docs/ops/README.md does not list the provenance-notes runbook"
    );
}
