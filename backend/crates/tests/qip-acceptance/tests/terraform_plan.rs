//! What only a plan can prove, and what must be true for the plans to exist.
//!
//! `infrastructure.rs` reads the Terraform as text. That is the right tool for
//! "a service must not be `INGRESS_TRAFFIC_ALL`", and it is the wrong tool for
//! "this validation refuses a bad value and admits a good one" — because a
//! validation can read perfectly and be unable to run.
//!
//! That is not hypothetical here. `modules/network`'s `console_egress_cidr`
//! carried the guard `x == null || tonumber(split("/", x)[1]) <= 26`, which
//! looks like a null-guarded prefix check. Terraform evaluates both operands
//! of `||`, `split` refuses a null argument, and the plan died on a provider
//! error before any `error_message` was reached. The variable is null by
//! default and null in test, stage and prod, so `terraform plan` was
//! impossible in three of the four environments — a gate that refused every
//! good value while never once reporting the bad one it was written for.
//!
//! It survived because `infrastructure.rs` asserted the rule "both fires and
//! admits" by re-implementing the arithmetic in Rust and checking the mirror.
//! A mirror of an expression is not the expression. The only thing that finds
//! this class is a plan, and the plans live in `*.tftest.hcl` files run by
//! `terraform test` against a mocked provider — no credential, no project,
//! nothing created.
//!
//! This suite holds three things those plans cannot hold themselves: that no
//! other validation has the same shape, that each harness proves both halves
//! rather than only the refusal, and the handful of properties a `plan` run
//! cannot assert because the value is unknown until apply.

// The workspace denies `panic_in_result_fn` for production code, where an
// assertion that aborts a `Result`-returning function is a bug. In a test the
// assertion is the deliverable.
#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_acceptance::{files_with_extension, read, repository_root};

const TRUST_ZONES: &str = "infrastructure/terraform/modules/trust-zones/main.tf";
const PUBLIC_EDGE: &str = "infrastructure/terraform/modules/public-edge/main.tf";

/// A configuration with its comments removed.
///
/// A comment quoting a dangerous expression is not the same as writing one,
/// and a check that cannot tell the difference makes it impossible to record
/// why an expression is refused — which is most of what the files below are.
fn without_comments(content: &str) -> String {
    content
        .lines()
        .map(|line| line.split('#').next().unwrap_or("").trim_end())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Every `*.tftest.hcl` under `infrastructure/`, as its repository-relative
/// path and its text.
fn plan_harnesses() -> Vec<(String, String)> {
    let root = repository_root();
    let mut found: Vec<(String, String)> = files_with_extension("infrastructure", "hcl")
        .into_iter()
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.ends_with(".tftest.hcl"))
        })
        .map(|path| {
            let relative = path
                .strip_prefix(&root)
                .unwrap_or(&path)
                .display()
                .to_string();
            let text = std::fs::read_to_string(&path).expect("readable");
            (relative, text)
        })
        .collect();
    found.sort();
    found
}

#[test]
fn no_variable_validation_hands_the_null_it_is_guarding_against_to_a_function() {
    // The sibling of `no_variable_validation_reads_through_the_null_it_is
    // _guarding_against` in `infrastructure.rs`, and the half it does not see.
    //
    // That test looks for `var.x == null || … var.x.field …` — reading an
    // attribute off the null. There is a second way to read through a null and
    // it is the one that actually shipped: pass the value to a function.
    // `split("/", var.x)`, `length(var.x)`, `tonumber(var.x)` and
    // `regexall(p, var.x)` all refuse a null argument, and the refusal is a
    // provider-level error the validation block cannot catch and cannot
    // report. `can()` and `try()` swallow it; nothing else does.
    //
    // `modules/network`'s console_egress_cidr was in exactly this shape and
    // made `terraform plan` impossible in three of the four environments. The
    // older test passed on it throughout, because the expression dereferences
    // no attribute.
    let mut unguarded: Vec<String> = Vec::new();
    let mut inspected = 0usize;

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
            // The variable the guard names, as the condition spells it.
            let Some(name) = left.split("var.").nth(1).map(str::trim) else {
                continue;
            };
            // Does the right-hand side hand that same variable to a function?
            // `var.x)` or `var.x,` or `var.x]` — a use that is not an
            // attribute access, which the older test already covers.
            let used_whole = [")", ",", "]", " "].iter().any(|suffix| {
                right
                    .split(&format!("var.{name}"))
                    .skip(1)
                    .any(|rest| rest.starts_with(suffix))
            });
            if !used_whole {
                continue;
            }
            inspected += 1;
            if !right.contains("can(") && !right.contains("try(") {
                unguarded.push(format!("{}: {line}", path.display()));
            }
        }
    }

    // Premise first. An empty result has to mean "they are all guarded", not
    // "the walk read nothing" — which is how a check like this rots into
    // decoration after somebody reformats the file it reads.
    assert!(
        inspected >= 3,
        "only {inspected} null-guarded validations passing the whole value to a function were \
         seen. The scan is no longer reading the conditions it judges, so its silence means \
         nothing"
    );

    assert!(
        unguarded.is_empty(),
        "a validation passes the value it is checking for null to a function. Terraform \
         evaluates both operands of `||`, the function refuses the null, and the plan dies on \
         an error the validation cannot report — so the gate refuses every good value and \
         never reports a bad one. Wrap the call in `try(…, false)` or `can(…)`:\n{}",
        unguarded.join("\n")
    );
}

#[test]
fn every_plan_harness_proves_a_refusal_and_an_admission() {
    // The infrastructure rules: "a real plan proving the gate fires on a bad
    // value **and admits a good one**. The second half is what distinguishes a
    // working gate from one that refuses everything."
    //
    // A harness with only `expect_failures` runs passes while the module
    // refuses every input, and a module that refuses every input stops a
    // deployment for a reason nobody can find. A harness with only asserting
    // runs never proves the gate is there at all.
    let harnesses = plan_harnesses();

    assert!(
        harnesses.len() >= 4,
        "only {} plan harness(es) were found under infrastructure/. The zone model, the \
         console's egress range, the public edge and the autonomy ceiling each have one; a \
         walk that finds fewer is reading the wrong tree",
        harnesses.len()
    );

    for (path, text) in &harnesses {
        let body = without_comments(text);
        let refusals = body.matches("expect_failures").count();
        let admissions = body.matches("assert {").count();
        assert!(
            refusals > 0,
            "{path} runs plans and expects no failure. A harness that only admits proves the \
             configuration parses, not that any gate in it fires"
        );
        assert!(
            admissions > 0,
            "{path} expects {refusals} failure(s) and asserts nothing about a good value. A \
             gate proven only to refuse may refuse everything, which is the failure the \
             infrastructure rules name by name"
        );
        // Every run is a plan. An `apply` here would be a mocked apply rather
        // than a real one, but the rule in this repository is that an agent
        // shows a plan and a person applies, and a harness is not the place to
        // start blurring which verb is being run.
        assert!(
            !body.contains("command = apply"),
            "{path} runs `command = apply`. Every run in this repository's harnesses is a plan"
        );
        // A harness that reached a real project would be a plan against
        // infrastructure nobody approved — and, today, against a project that
        // has been torn down.
        assert!(
            body.contains("mock_provider"),
            "{path} does not mock its provider, so it would need a credential and would reach \
             a real project"
        );
    }
}

#[test]
fn the_four_gates_this_platform_cannot_read_from_text_each_have_a_plan() {
    // Named individually rather than counted, because the count above says
    // only that four files exist. These are the four gates whose correctness
    // is not visible in the HCL: the paper-trading ceiling, the zone model's
    // preconditions, the prefix check that could not run, and the refusal that
    // keeps a client off a trading zone.
    for (harness, what) in [
        (
            "infrastructure/terraform/tests/paper-boundary.tftest.hcl",
            "the first of the three paper-trading layers",
        ),
        (
            "infrastructure/terraform/modules/trust-zones/tests/zone-model.tftest.hcl",
            "the §46.1 zone model's preconditions",
        ),
        (
            "infrastructure/terraform/modules/network/tests/console-egress.tftest.hcl",
            "the console egress prefix check that could not run",
        ),
        (
            "infrastructure/terraform/modules/public-edge/tests/public-edge.tftest.hcl",
            "the refusal that keeps a client off a trading zone",
        ),
    ] {
        assert!(
            repository_root().join(harness).exists(),
            "{harness} is gone, so {what} is asserted only as text again"
        );
    }

    // The ceiling harness names all three live rungs, one run each. One run
    // naming the widest would pass with two of the three admitted:
    // `contains("autonomous_live")` is true of `"limited_autonomous_live"`,
    // which is the substring trap this repository has already been caught by.
    let ceiling = read("infrastructure/terraform/tests/paper-boundary.tftest.hcl");
    for rung in [
        "\"supervised_live\"",
        "\"limited_autonomous_live\"",
        "\"autonomous_live\"",
    ] {
        assert!(
            ceiling.contains(rung),
            "the ceiling harness does not plan {rung}. A live rung with no plan behind it is a \
             refusal nobody has watched fire"
        );
    }
}

#[test]
fn the_public_edge_attaches_every_backend_to_the_cloud_armor_policy() {
    // This cannot be asserted in the plan harness: `security_policy` holds the
    // policy's `id`, unknown until apply, and Terraform refuses a `plan` run
    // whose condition compares two unknowns rather than passing it vacuously.
    // So it is asserted on the configuration here, and the harness records
    // that the division exists.
    //
    // The failure it prevents is the one the observability rules name in
    // another domain: a control that reads as protection and is not. A Cloud
    // Armor policy attached to no backend shows in the console as a project
    // being protected while every request goes straight through.
    let module = without_comments(&read(PUBLIC_EDGE));
    assert!(
        module.contains("resource \"google_compute_security_policy\" \"edge\""),
        "the public edge declares no Cloud Armor policy"
    );
    assert!(
        module.contains("security_policy = google_compute_security_policy.edge[0].id"),
        "the public edge's backend service is not attached to its Cloud Armor policy; an \
         unattached policy protects nothing and reads in the console as protection"
    );

    // And the policy has to carry the two controls §40.14 names. A policy with
    // only its mandatory default `allow` rule is an empty policy that a
    // reviewer counting `google_compute_security_policy` resources would score
    // as present.
    assert!(
        module.contains("rate_limit_options"),
        "the Cloud Armor policy carries no rate limit; §40.14 requires one and a policy \
         without it is a default-allow rule with a name"
    );
    assert!(
        module.contains("origin.region_code"),
        "the Cloud Armor policy can express no geographic restriction; §40.14 names one"
    );
}

#[test]
fn the_public_edge_application_backend_is_reached_over_https_and_never_plain_http() {
    // A backend service defaults to HTTP when `protocol` is omitted, which
    // would put the load balancer-to-origin hop in the clear while every
    // other line of the module reads as secure. Cut the one backend service
    // out and match its own attribute, not the string anywhere in the file.
    let module = without_comments(&read(PUBLIC_EDGE));
    let header = "resource \"google_compute_backend_service\" \"application\"";
    let start = module
        .find(header)
        .unwrap_or_else(|| panic!("the public edge declares no `{header}`"));
    let rest = &module[start + header.len()..];
    let block = &rest[..rest.find("\nresource ").unwrap_or(rest.len())];
    // Premise: the cut-out is the backend service, not an empty slice.
    assert!(
        block.contains("enable_cdn"),
        "the extracted block is not the application backend service"
    );
    let protocols: Vec<&str> = block
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with("protocol") && l.contains('='))
        .collect();
    assert_eq!(
        protocols.len(),
        1,
        "expected one protocol line: {protocols:?}"
    );
    let value = protocols[0].split('=').nth(1).unwrap_or("").trim();
    assert_eq!(
        value, "\"HTTPS\"",
        "the application backend must speak HTTPS"
    );
}

#[test]
fn every_public_edge_backend_block_carries_its_own_cloud_armor_attachment() {
    // The sibling test above matches `security_policy = ...` anywhere in the
    // file, so it passed while the static shell's backend bucket carried none:
    // the one backend a browser reaches first was unprotected and the file
    // still contained the string. Here each backend resource is cut out on its
    // own and must hold its own attachment.
    let module = without_comments(&read(PUBLIC_EDGE));
    let block = |header: &str| -> String {
        let start = module
            .find(header)
            .unwrap_or_else(|| panic!("the public edge declares no `{header}`"));
        let rest = &module[start + header.len()..];
        let end = rest.find("\nresource ").unwrap_or(rest.len());
        rest[..end].to_string()
    };

    let service = block("resource \"google_compute_backend_service\" \"application\"");
    let bucket = block("resource \"google_compute_backend_bucket\" \"static_shell\"");
    // Premise: the two cut-outs are different blocks, not the same text twice.
    assert_ne!(
        service, bucket,
        "the block extraction returned one block for two resources"
    );

    assert!(
        service.contains("security_policy = google_compute_security_policy.edge[0].id"),
        "the application backend service is not attached to the Cloud Armor policy"
    );
    assert!(
        bucket.contains("edge_security_policy = google_compute_security_policy.edge_static[0].id"),
        "the static shell's backend bucket carries no Cloud Armor edge policy; it is the first \
         backend a browser reaches"
    );
    let edge_static = block("resource \"google_compute_security_policy\" \"edge_static\"");
    assert!(
        edge_static.contains("type        = \"CLOUD_ARMOR_EDGE\""),
        "a backend bucket accepts only an edge-type policy"
    );
}

#[test]
fn the_public_edge_policy_blocks_injection_and_every_backend_behind_it_carries_a_policy() {
    // GCP-054. The test above found the policy attached and the rate limit
    // present; it passed while the policy held no WAF rule at all. Each half
    // is asserted on the block it belongs to, so a string living in a
    // neighbouring resource cannot satisfy it.
    let module = without_comments(&read(PUBLIC_EDGE));
    let blocks = |kind: &str| -> Vec<(String, String)> {
        let marker = format!("resource \"{kind}\" \"");
        module
            .split(&marker)
            .skip(1)
            .map(|rest| {
                let (name, body) = rest.split_once('"').unwrap_or((rest, ""));
                let body = body.split("\nresource ").next().unwrap_or(body);
                (name.to_string(), body.to_string())
            })
            .collect()
    };

    let policies = blocks("google_compute_security_policy");
    let (_, edge) = policies
        .iter()
        .find(|(name, _)| name == "edge")
        .expect("the public edge declares its application policy");
    for set in ["sqli-v33-stable", "xss-v33-stable"] {
        let at = edge
            .find(&format!("evaluatePreconfiguredWaf('{set}'"))
            .unwrap_or_else(|| panic!("the edge policy carries no `{set}` WAF rule"));
        assert!(
            edge[..at]
                .rsplit("rule {")
                .next()
                .is_some_and(|rule| rule.contains("action   = \"deny(403)\"")),
            "the `{set}` rule does not block; a WAF rule that only allows or previews refuses nothing"
        );
    }

    let services = blocks("google_compute_backend_service");
    let buckets = blocks("google_compute_backend_bucket");
    assert!(
        !services.is_empty() && !buckets.is_empty(),
        "the walk found {} backend services and {} buckets; it is not reading the module",
        services.len(),
        buckets.len()
    );
    for (name, body) in &services {
        assert!(
            body.contains("security_policy = google_compute_security_policy.edge["),
            "backend service `{name}` sits behind the edge with no Cloud Armor policy"
        );
    }
    for (name, body) in &buckets {
        assert!(
            body.contains("edge_security_policy = google_compute_security_policy."),
            "backend bucket `{name}` sits behind the edge with no Cloud Armor edge policy"
        );
    }
}

#[test]
fn the_public_edge_can_front_only_a_zone_a_client_may_reach() {
    // §40.5's load-bearing sentence: customer traffic and trading traffic never
    // share a load balancer, an identity, a credential or a route. The plan
    // harness proves the refusal fires for `execution`, `ledger` and
    // `treasury-write` and that `application-identity` is admitted. What it
    // cannot prove is that the module's list and §46.1's list are the same
    // list — two copies of a set drift, and the copy that drifts wider is the
    // one nobody notices.
    let edge = without_comments(&read(PUBLIC_EDGE));
    let zones = without_comments(&read(TRUST_ZONES));

    let extract = |text: &str, source: &str| -> Vec<String> {
        let line = text
            .lines()
            .find(|line| line.trim_start().starts_with("client_reachable_zones"))
            .unwrap_or_else(|| panic!("{source} declares client_reachable_zones"));
        line.split('[')
            .nth(1)
            .and_then(|rest| rest.split(']').next())
            .unwrap_or("")
            .split(',')
            .map(|entry| entry.trim().trim_matches('"').to_string())
            .filter(|entry| !entry.is_empty())
            .collect()
    };

    let edge_zones = extract(&edge, "modules/public-edge");
    let model_zones = extract(&zones, "modules/trust-zones");

    // Premise: the walk found real names, so an equality below is an equality
    // between two populated sets rather than between two empty ones.
    assert_eq!(
        edge_zones,
        vec![
            "public-edge".to_string(),
            "application-identity".to_string()
        ],
        "the public edge's client-reachable zones are {edge_zones:?}; §46.1 marks exactly \
         public-edge and application-identity"
    );
    assert_eq!(
        edge_zones, model_zones,
        "the public edge would front {edge_zones:?} and the zone model marks {model_zones:?} \
         client-reachable. Two copies of this set have drifted, and the wider one decides \
         whether a browser can be given a route to a trading zone"
    );

    // The refusal is a precondition — a plan that stops — rather than a
    // `count` that silently creates nothing. A backend that vanishes because
    // its zone was wrong is a surface that reads as published and serves 404.
    assert!(
        edge.contains("precondition"),
        "the zone refusal is no longer a precondition; a plan has to stop on it"
    );
}

#[test]
fn no_environment_opens_a_public_address() {
    // Every environment leaves `public_edge` at its default, so the module
    // plans to nothing in all four. The failure this prevents is a hostname
    // added to a tfvars as documentation — the module treats a hostname as the
    // switch for the entire edge, so a name written down to show the shape of
    // the thing would allocate a global address and a forwarding rule on 443.
    let mut checked = 0usize;
    for environment in ["dev", "test", "stage", "prod"] {
        let path = format!("infrastructure/environments/{environment}/terraform.tfvars");
        let tfvars = without_comments(&read(&path));
        checked += 1;
        assert!(
            !tfvars.contains("public_edge"),
            "{path} declares public_edge. Nothing is deployed to put behind an edge, and a \
             hostname there is a public address on the internet rather than a note about one. \
             If a customer surface is genuinely being published, this test is the place to \
             record that decision"
        );
    }
    assert_eq!(checked, 4, "only {checked} environments were read");

    // And the default is the off state rather than a range or a name, so the
    // absence above is absence rather than a value inherited from the root.
    let variables = without_comments(&read("infrastructure/terraform/variables.tf"));
    let declaration = variables
        .split("variable \"public_edge\"")
        .nth(1)
        .expect("the root declares public_edge")
        .split("\nvariable ")
        .next()
        .unwrap_or_default();
    assert!(
        declaration.contains("default  = {}") || declaration.contains("default = {}"),
        "public_edge's default is not the empty object; an edge created because a variable had \
         a default is a public address nobody decided to open"
    );
}

// --- what a plan run cannot compare: ids unknown until apply -----------------
//
// Each test below holds a property a harness once asserted by comparing two
// resource ids. An id is unknown at plan, and Terraform refuses a `plan` run
// whose condition is unknown — "Unknown condition value" — rather than
// passing it; the refused run then skips every run after it in the file, so
// the property and its neighbours went unchecked together. Two harnesses
// tried `command = apply` against the mock instead, which this suite refuses.
// So each property is read off the configuration here, as the Cloud Armor
// attachment above is, and the harness that lost it names the test that
// holds it now.

const EXECUTION_NODE: &str = "infrastructure/terraform/modules/execution-node/main.tf";
const NETWORK: &str = "infrastructure/terraform/modules/network/main.tf";
const NETWORK_OUTPUTS: &str = "infrastructure/terraform/modules/network/outputs.tf";

/// The top-level block opening with `header`, through its closing brace.
///
/// `terraform fmt` puts a top-level block's closing brace in column zero and
/// every nested one deeper, so the first `\n}` after the header ends it. The
/// header carries its ` {` so `"node"` cannot find `"node_pool"`.
fn top_level_block(text: &str, header: &str) -> String {
    let start = text
        .find(header)
        .unwrap_or_else(|| panic!("the configuration read declares no `{header}`"));
    let rest = &text[start..];
    let end = rest.find("\n}").map_or(rest.len(), |at| at + 2);
    rest[..end].to_string()
}

/// Every right-hand side of `key = …` in `block`, whitespace collapsed so a
/// `terraform fmt` realignment changes nothing this reads.
fn assigned(block: &str, key: &str) -> Vec<String> {
    let prefix = format!("{key} = ");
    block
        .lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter_map(|line| line.strip_prefix(&prefix).map(str::to_string))
        .collect()
}

#[test]
fn both_execution_node_templates_run_as_the_one_node_service_account() {
    // Moved from `modules/execution-node/tests/standby.tftest.hcl`, whose run
    // compared the two templates' `service_account[0].email`. The standby is
    // promoted to hold the primary's cell, and the capital envelope key and
    // the venue grant are bound to one account; a standby under another
    // identity either cannot read them at promotion or is a second identity
    // holding them. Every template the module declares is held to it, so a
    // third added by copying would be read too.
    let module = without_comments(&read(EXECUTION_NODE));
    assert!(
        module.contains("resource \"google_service_account\" \"node\" {"),
        "{EXECUTION_NODE} no longer declares the node's service account"
    );
    let names: Vec<String> = module
        .split("resource \"google_compute_instance_template\" \"")
        .skip(1)
        .filter_map(|rest| rest.split_once('"').map(|(name, _)| name.to_string()))
        .collect();
    // Premise: both machines that hold the cell were found.
    assert!(
        names.iter().any(|n| n == "node") && names.iter().any(|n| n == "standby"),
        "{EXECUTION_NODE} declares the templates {names:?}; the primary's and the standby's \
         were both expected, so this check is reading the wrong module"
    );
    for name in &names {
        let template = top_level_block(
            &module,
            &format!("resource \"google_compute_instance_template\" \"{name}\" {{"),
        );
        let account = template
            .split("service_account {")
            .nth(1)
            .and_then(|rest| rest.split('}').next())
            .unwrap_or_else(|| {
                panic!(
                    "the `{name}` template has no service_account block, so it boots as the \
                     project's default compute identity"
                )
            });
        assert_eq!(
            assigned(account, "email"),
            vec!["google_service_account.node.email".to_string()],
            "the `{name}` execution-node template does not run as google_service_account.node, \
             the one identity the cell's envelope key and venue grant are bound to"
        );
    }
}

#[test]
fn the_console_egress_subnet_and_its_rules_attach_to_the_service_network() {
    // Moved from `modules/network/tests/three-networks.tftest.hcl` (three
    // comparisons of a `network` to `vpc["service"].id`) and from
    // `data-and-engineering-vpcs.tftest.hcl` (an apply run asserting the
    // subnet is on neither separate VPC). One `network` line naming the
    // Service network answers both: the console's egress range and the two
    // rules that confine it are meant to sit where its RunService attaches,
    // and a rule on another network confines nothing the console sends.
    let module = without_comments(&read(NETWORK));
    for (kind, name) in [
        ("google_compute_subnetwork", "console_egress"),
        ("google_compute_firewall", "console_egress_deny_egress"),
        ("google_compute_firewall", "console_egress_google_apis"),
    ] {
        let block = top_level_block(&module, &format!("resource \"{kind}\" \"{name}\" {{"));
        assert_eq!(
            assigned(&block, "network"),
            vec!["google_compute_network.vpc[\"service\"].id".to_string()],
            "{NETWORK}: `{kind}.{name}` is not on the Service network alone"
        );
    }
}

#[test]
fn each_googleapis_zone_is_bound_to_its_own_network() {
    // R12-GCP-8060. Three private googleapis.com zones answer with the
    // restricted VIP, one per network family. A zone answers only the
    // networks it is bound to, and the binding is a network id no plan
    // knows, so the plan harness can count a zone's bindings and cannot say
    // which network they name. The Data zone bound to the Engineering VPC
    // would plan and apply, and the Data VPC would resolve Google's public
    // addresses, which its egress rule refuses. Held here on the text.
    let module = without_comments(&read(NETWORK));
    for (zone, network) in [
        ("data_googleapis", "google_compute_network.data_vpc.id"),
        (
            "engineering_googleapis",
            "google_compute_network.engineering_vpc.id",
        ),
        ("googleapis", "google_compute_network.vpc[networks.key].id"),
    ] {
        let block = top_level_block(
            &module,
            &format!("resource \"google_dns_managed_zone\" \"{zone}\" {{"),
        );
        // Premise: the block was found and is the zone it is taken for.
        assert_eq!(
            assigned(&block, "dns_name"),
            vec!["\"googleapis.com.\"".to_string()],
            "{NETWORK}: `google_dns_managed_zone.{zone}` was not found, or is not the \
             googleapis.com zone"
        );
        assert_eq!(
            assigned(&block, "network_url"),
            vec![network.to_string()],
            "{NETWORK}: `google_dns_managed_zone.{zone}` is not bound to `{network}` alone"
        );
    }
}

#[test]
fn each_network_id_output_names_the_network_it_is_called_after() {
    // Moved from `modules/network/tests/three-networks.tftest.hcl` (four
    // comparisons of an output to a network's `id`). The root hands these
    // ids to the trust zones and the execution nodes, so an output naming the
    // wrong VPC puts the hot path's subnets on the Service network with
    // nothing failing — a placement error that plans clean.
    let outputs = without_comments(&read(NETWORK_OUTPUTS));
    for (output, network) in [
        ("reflex_network_id", "reflex"),
        ("fabric_network_id", "fabric"),
        ("service_network_id", "service"),
        // The name the root used before there were three networks, kept as
        // the Service network's.
        ("network_id", "service"),
    ] {
        let block = top_level_block(&outputs, &format!("output \"{output}\" {{"));
        assert_eq!(
            assigned(&block, "value"),
            vec![format!("google_compute_network.vpc[\"{network}\"].id")],
            "{NETWORK_OUTPUTS}: `{output}` does not name the {network} network's id"
        );
    }
}

#[test]
fn the_public_edge_https_proxy_presents_the_certificate_map_the_module_creates() {
    // Moved from `modules/public-edge/tests/public-edge.tftest.hcl`, which
    // compared the proxy's `certificate_map` to the map's `id` in a
    // `command = apply` run against the mock. GCP-056: the proxy resolves its
    // certificate through the module's own Certificate Manager map, and holds
    // no classic managed certificate beside it. Matched as containing the
    // map's id rather than equal to it, so the URL form the API takes for
    // that field is not decided here.
    let module = without_comments(&read(PUBLIC_EDGE));
    let proxy = top_level_block(
        &module,
        "resource \"google_compute_target_https_proxy\" \"edge\" {",
    );
    let maps = assigned(&proxy, "certificate_map");
    assert_eq!(
        maps.len(),
        1,
        "the edge's HTTPS proxy names {maps:?} as its certificate map; exactly one was expected"
    );
    assert!(
        maps[0].contains("google_certificate_manager_certificate_map.edge[0].id"),
        "the edge's HTTPS proxy presents `{}`, not the certificate map this module creates",
        maps[0]
    );
    assert!(
        assigned(&proxy, "ssl_certificates").is_empty(),
        "the edge's HTTPS proxy still names a classic managed certificate beside its map"
    );
}
