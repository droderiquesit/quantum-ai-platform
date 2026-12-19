//! What each workload's machine identity may hold, and which compute may host
//! the execution plane (R12-SEC-10050, R12-GCP-8114).
//!
//! String checks on the HCL, like `infrastructure.rs`: they cannot evaluate
//! Terraform, but they fail when a role is added to a workload's module or
//! the execution plane stops being refused by the Cloud Run module, which is
//! the change that actually happens. The role lists are committed here, so
//! widening an identity is a diff to this file a reviewer reads, not only a
//! diff to a `main.tf`.
//!
//! Failure messages name files and roles, never an account.

use qip_acceptance::{files_with_extension, read, repository_root};
use std::collections::BTreeSet;

/// Every `"roles/..."` literal outside a comment.
fn roles_in(text: &str) -> BTreeSet<String> {
    let mut roles = BTreeSet::new();
    for line in text.lines() {
        let code = line.split('#').next().unwrap_or("");
        let mut rest = code;
        while let Some(start) = rest.find("\"roles/") {
            let after = &rest[start + 1..];
            let end = after.find('"').unwrap_or(after.len());
            roles.insert(after[..end].to_string());
            rest = &after[end..];
        }
    }
    roles
}

fn set(roles: &[&str]) -> BTreeSet<String> {
    roles.iter().map(|r| (*r).to_string()).collect()
}

/// Each file that declares a workload identity and the roles it may bind,
/// with the reason the list is that long.
fn allow_lists() -> Vec<(&'static str, BTreeSet<String>)> {
    vec![
        (
            // Telemetry, the secrets and buckets the workload mounts, and
            // the reconciler's right to act as the account (granted on it,
            // not held by it).
            "infrastructure/terraform/modules/cloudrun/main.tf",
            set(&[
                "roles/iam.serviceAccountUser",
                "roles/logging.logWriter",
                "roles/monitoring.metricWriter",
                "roles/secretmanager.secretAccessor",
                "roles/storage.objectViewer",
            ]),
        ),
        (
            // Create-only evidence writes: a writer that can delete makes an
            // append-only store a store nobody has deleted from yet.
            "infrastructure/terraform/modules/execution-node/main.tf",
            set(&[
                "roles/logging.logWriter",
                "roles/monitoring.metricWriter",
                "roles/secretmanager.secretAccessor",
                "roles/storage.objectCreator",
            ]),
        ),
        (
            // Telemetry, and read on one named secret: the ledger's own broker
            // token (decision 33.397), bound on that secret alone and never
            // project-wide, so the account can read no other secret.
            "infrastructure/terraform/modules/ledgerd/main.tf",
            set(&[
                "roles/logging.logWriter",
                "roles/monitoring.metricWriter",
                "roles/secretmanager.secretAccessor",
            ]),
        ),
        (
            "infrastructure/terraform/fabric.tf",
            // Plus the one database right the broker's managed log needs: the
            // `fabric_log` database only, never the instance (decision 33.169).
            // And the segment bucket's first writer: objectCreator, bound on
            // that one bucket and not the project, held there by
            // tests/fabric.tftest.hcl's segment-writer run (lane B130 round 9).
            set(&[
                "roles/logging.logWriter",
                "roles/monitoring.metricWriter",
                "roles/spanner.databaseUser",
                "roles/storage.objectCreator",
            ]),
        ),
        // The identities R12-SEC-10050 left uncovered on 2026-10-18. Each
        // list is the ceiling of the file today, pinned so that widening one
        // is a diff a reviewer reads here; none is a measurement that every
        // role is used, which is the half this test cannot prove.
        (
            // The CI and infra deploy identities. Wide because the infra
            // identity applies the whole root: it creates accounts, keys,
            // registries and services. Nothing here is a basic role, and
            // `roles/iam.serviceAccountKeyAdmin` is deliberately absent: no
            // key is ever minted (Workload Identity Federation only).
            "infrastructure/terraform/modules/cicd/main.tf",
            set(&[
                "roles/artifactregistry.admin",
                "roles/binaryauthorization.attestorsAdmin",
                "roles/binaryauthorization.policyAdmin",
                "roles/cloudkms.admin",
                "roles/cloudkms.publicKeyViewer",
                "roles/compute.admin",
                "roles/containeranalysis.admin",
                "roles/dns.admin",
                "roles/iam.roleAdmin",
                "roles/iam.serviceAccountAdmin",
                "roles/iam.serviceAccountUser",
                "roles/iam.workloadIdentityPoolAdmin",
                "roles/iam.workloadIdentityUser",
                "roles/logging.admin",
                "roles/logging.viewer",
                "roles/monitoring.admin",
                // The plan-only account's read roles (R12-CICD-9103): the viewer
                // side of the infra list above. Its own list is pinned in
                // `plan_roles` below.
                "roles/artifactregistry.reader",
                "roles/binaryauthorization.attestorsViewer",
                "roles/binaryauthorization.policyViewer",
                "roles/cloudkms.viewer",
                "roles/compute.viewer",
                "roles/containeranalysis.notes.viewer",
                "roles/dns.reader",
                "roles/iam.roleViewer",
                "roles/iam.securityReviewer",
                "roles/iam.serviceAccountViewer",
                "roles/iam.workloadIdentityPoolViewer",
                "roles/monitoring.viewer",
                "roles/pubsub.viewer",
                "roles/run.viewer",
                "roles/secretmanager.viewer",
                "roles/bigquery.metadataViewer",
                "roles/pubsub.admin",
                "roles/resourcemanager.projectIamAdmin",
                "roles/run.admin",
                "roles/run.developer",
                "roles/secretmanager.admin",
            ]),
        ),
        (
            // The private build pool's keyless build identity.
            "infrastructure/terraform/modules/build-pool/main.tf",
            set(&[
                "roles/cloudbuild.builds.editor",
                "roles/cloudbuild.workerPoolUser",
                "roles/cloudkms.cryptoKeyEncrypterDecrypter",
                "roles/iam.serviceAccountUser",
                "roles/logging.logWriter",
                "roles/storage.legacyBucketReader",
                "roles/storage.objectCreator",
                "roles/storage.objectViewer",
            ]),
        ),
        (
            // The image bake reads its inputs and writes nothing.
            "infrastructure/terraform/modules/image-bake/main.tf",
            set(&["roles/storage.objectViewer"]),
        ),
        (
            // Argo CD, Kargo and Config Connector on the one GKE cluster
            // (ADR 0036): they reconcile Cloud Run, so `run.admin` is the
            // job, and they hold no venue credential.
            "infrastructure/terraform/modules/gitops-control-plane/main.tf",
            set(&[
                "roles/artifactregistry.reader",
                "roles/cloudkms.cryptoKeyEncrypterDecrypter",
                "roles/gkehub.gatewayEditor",
                "roles/gkehub.viewer",
                "roles/iam.workloadIdentityUser",
                "roles/logging.logWriter",
                "roles/monitoring.metricWriter",
                // Argo CD's SLO gate reads a qip-api canary's own series
                // before the sync that put it on traffic may succeed
                // (ADR 0452). Read only.
                "roles/monitoring.viewer",
                "roles/run.admin",
                "roles/run.viewer",
                "roles/secretmanager.secretAccessor",
                "roles/secretmanager.viewer",
            ]),
        ),
        (
            // ADR 0110's artefact signers, among them the model-pack
            // publisher: each signs with exactly its own key.
            "infrastructure/terraform/artefact-signing.tf",
            set(&["roles/cloudkms.signer", "roles/iam.workloadIdentityUser"]),
        ),
        (
            // The research fleet's worker (ADR 0102).
            "infrastructure/fleet/main.tf",
            set(&[
                "roles/aiplatform.user",
                "roles/monitoring.viewer",
                // The worker's invoker right on the one gateway service
                // (R12-SEC-9078): service-scoped, and the only Cloud Run role
                // the fleet identity holds.
                "roles/run.invoker",
                "roles/storage.objectUser",
                "roles/storage.objectViewer",
            ]),
        ),
    ]
}

/// The roles in `text` that `allowed` does not name.
fn extra_roles(text: &str, allowed: &BTreeSet<String>) -> Vec<String> {
    roles_in(text).difference(allowed).cloned().collect()
}

#[test]
fn every_workload_identity_holds_only_the_roles_its_allow_list_names() {
    for (file, allowed) in allow_lists() {
        let text = read(file);
        let held = roles_in(&text);
        assert!(!held.is_empty(), "premise: {file} binds at least one role");
        let extra = extra_roles(&text, &allowed);
        assert!(
            extra.is_empty(),
            "{file} binds roles its allow list does not name: {extra:?}"
        );
        let missing: Vec<_> = allowed.difference(&held).collect();
        assert!(
            missing.is_empty(),
            "{file} no longer binds {missing:?}; narrow the allow list in this file with it"
        );
    }
}

#[test]
fn a_role_added_to_a_workload_module_is_found_by_the_scan() {
    // The scan run on a mutated copy of the input: the committed file is
    // never touched. Both the broadest role an identity could be handed and
    // a narrow one a reviewer might wave through.
    for added in ["roles/owner", "roles/storage.objectAdmin"] {
        for (file, allowed) in allow_lists() {
            let mutated = format!(
                "{}\nresource \"google_project_iam_member\" \"extra\" {{\n  role = \"{added}\"\n}}\n",
                read(file)
            );
            assert_eq!(
                extra_roles(&mutated, &allowed),
                vec![added.to_string()],
                "{file}: the added role was not the one reported"
            );
        }
    }
}

#[test]
fn a_role_named_only_in_a_comment_is_not_a_grant() {
    let text = "# never roles/owner here\nrole = \"roles/logging.logWriter\"\n";
    assert_eq!(roles_in(text), set(&["roles/logging.logWriter"]));
}

#[test]
fn the_cloud_run_module_refuses_an_execution_plane_and_no_catalogue_workload_hosts_the_edge_node() {
    let variables = read("infrastructure/terraform/modules/cloudrun/variables.tf");
    let start = variables
        .find("variable \"plane\"")
        .expect("the module declares a plane variable");
    let block = &variables[start..];
    let block = &block[..block.find("\nvariable ").unwrap_or(block.len())];
    let allowed = block
        .split("contains([")
        .nth(1)
        .and_then(|rest| rest.split("], var.plane)").next())
        .expect("the plane validation lists the planes it admits");
    assert!(
        allowed.contains("\"cognition\""),
        "premise: the admitted list is the one parsed"
    );
    assert!(
        !allowed.contains("\"execution\""),
        "the Cloud Run module admits an execution plane"
    );
    assert!(
        block.contains("`execution` is not one of them"),
        "the refusal no longer says why the execution plane is refused"
    );

    // The plan-time proof this scan cannot give: a tftest that plans the
    // refusal. Its presence is pinned here; `terraform test` runs it.
    let tftest = read("infrastructure/terraform/modules/cloudrun/tests/plane.tftest.hcl");
    assert!(
        tftest.contains("plane = \"execution\"")
            && tftest.contains("expect_failures = [var.plane]"),
        "the plane tftest no longer plans the execution refusal"
    );

    let catalogue = read("infrastructure/terraform/catalogue.tf");
    let code: String = catalogue
        .lines()
        .map(|l| l.split('#').next().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        code.contains("binary        = \"qip-api\""),
        "premise: the catalogue parsed"
    );
    assert!(
        !code.contains("qip-edge-node"),
        "a Cloud Run catalogue entry names the edge node"
    );
    assert!(
        !code.contains("plane         = \"execution\""),
        "a Cloud Run catalogue entry declares the execution plane"
    );
}

const CICD: &str = "infrastructure/terraform/modules/cicd/main.tf";

/// The roles bound by the top-level resource blocks of `text` that name
/// `google_service_account.<account>.` outside a comment, as a member or as
/// the account a binding is granted on. A block ends at a `}` in column 0.
///
/// Failure prevented: the per-file ceiling bounds the union of the CI and
/// infra identities, so a role meant for infra could be bound to the CI
/// account and pass, handing the pipeline that only updates services an
/// admin role.
fn roles_held_by(text: &str, account: &str) -> BTreeSet<String> {
    let needle = format!("google_service_account.{account}.");
    let mut held = BTreeSet::new();
    let mut block = String::new();
    for line in text.lines() {
        block.push_str(line);
        block.push('\n');
        if line == "}" {
            let code: String = block
                .lines()
                .map(|l| l.split('#').next().unwrap_or(""))
                .collect::<Vec<_>>()
                .join("\n");
            if code.contains(&needle) {
                held.extend(roles_in(&code));
            }
            block.clear();
        }
    }
    held
}

fn ci_roles() -> BTreeSet<String> {
    set(&[
        "roles/iam.workloadIdentityUser",
        "roles/logging.viewer",
        "roles/run.developer",
    ])
}

/// The plan-only account (R12-CICD-9103, ADR 0231): the viewer side of the
/// infra account's admin roles and nothing that writes. No basic role: a plan
/// that needs a permission none of these carries gets it added one at a time.
fn plan_roles() -> BTreeSet<String> {
    set(&[
        "roles/artifactregistry.reader",
        "roles/bigquery.metadataViewer",
        "roles/binaryauthorization.attestorsViewer",
        "roles/binaryauthorization.policyViewer",
        "roles/cloudkms.publicKeyViewer",
        "roles/cloudkms.viewer",
        "roles/compute.viewer",
        "roles/containeranalysis.notes.viewer",
        "roles/dns.reader",
        "roles/iam.roleViewer",
        "roles/iam.securityReviewer",
        "roles/iam.serviceAccountViewer",
        "roles/iam.workloadIdentityPoolViewer",
        "roles/iam.workloadIdentityUser",
        "roles/logging.viewer",
        "roles/monitoring.viewer",
        "roles/pubsub.viewer",
        "roles/run.viewer",
        "roles/secretmanager.viewer",
    ])
}
fn infra_roles() -> BTreeSet<String> {
    set(&[
        "roles/artifactregistry.admin",
        "roles/binaryauthorization.attestorsAdmin",
        "roles/binaryauthorization.policyAdmin",
        "roles/cloudkms.admin",
        "roles/cloudkms.publicKeyViewer",
        "roles/compute.admin",
        "roles/containeranalysis.admin",
        "roles/dns.admin",
        "roles/iam.roleAdmin",
        "roles/iam.serviceAccountAdmin",
        "roles/iam.serviceAccountUser",
        "roles/iam.workloadIdentityPoolAdmin",
        "roles/iam.workloadIdentityUser",
        "roles/logging.admin",
        "roles/logging.viewer",
        "roles/monitoring.admin",
        "roles/pubsub.admin",
        "roles/resourcemanager.projectIamAdmin",
        "roles/run.admin",
        "roles/secretmanager.admin",
    ])
}

/// Mutation-verified 2026-12-06: binding `roles/run.admin` to the CI account in
/// `modules/cicd/main.tf` failed this at the CI-roles `assert_eq!` ("the CI
/// account's roles changed"); the scan matching `zzci` instead of `ci`, and
/// the scan no longer collecting roles, each failed it too. Restored, green.
#[test]
fn the_ci_identity_holds_only_its_own_roles_and_the_infra_identity_only_its_own() {
    let text = read(CICD);
    let ci = roles_held_by(&text, "ci");
    let infra = roles_held_by(&text, "infra");
    assert!(
        !ci.is_empty() && !infra.is_empty(),
        "premise: both accounts bind roles in {CICD}"
    );
    assert_eq!(ci, ci_roles(), "the CI account's roles changed");
    assert_eq!(infra, infra_roles(), "the infra account's roles changed");
    let plan = roles_held_by(&text, "plan");
    assert!(
        !plan.is_empty(),
        "premise: the plan account binds roles in {CICD}"
    );
    assert_eq!(plan, plan_roles(), "the plan account's roles changed");
    // The three lists together are exactly the file's list, so the per-account
    // split cannot drift from the per-file ceiling above.
    let union: BTreeSet<String> = ci
        .union(&infra)
        .cloned()
        .chain(plan.iter().cloned())
        .collect();
    assert_eq!(
        union,
        roles_in(&text),
        "a role in {CICD} belongs to neither account"
    );
}

/// Mutation-verified 2026-12-06: matching the needle `zzci` instead of `ci`,
/// and dropping the `held.extend` in `roles_held_by`, each failed the
/// "premise: the CI account still binds roles" assertion. Restored, green.
#[test]
fn an_admin_role_bound_to_the_ci_account_is_found_by_the_per_account_scan() {
    let mutated = format!(
        "{}\nresource \"google_project_iam_member\" \"extra\" {{\n  role   = \"roles/run.admin\"\n  member = \"serviceAccount:${{google_service_account.ci.email}}\"\n}}\n",
        read(CICD)
    );
    let ci = roles_held_by(&mutated, "ci");
    assert!(
        !ci.is_empty(),
        "premise: the CI account still binds roles after the mutation"
    );
    assert!(
        ci.contains("roles/run.admin") && ci != ci_roles(),
        "the per-account scan missed an admin role on the CI account"
    );
}

/// The plan account is impersonated by exactly the principal set the CI account
/// is: this repository's attribute on the pool, and no wider one (R12-CICD-9103).
/// The member is built from the pool's name, which a plan cannot see, so the
/// module's harness cannot hold it; this reads the two grants' text.
///
/// Mutation: change the plan grant's member to end in `/*`; the lines differ
/// and this fails.
#[test]
fn the_plan_account_is_impersonated_by_the_same_principal_set_as_the_ci_account_and_no_wider() {
    let text = read(CICD);
    let body = |name: &str| -> Vec<String> {
        let start = text
            .find(&format!(
                "resource \"google_service_account_iam_member\" \"{name}\""
            ))
            .unwrap_or_else(|| panic!("premise: {name} is declared in {CICD}"));
        text[start..]
            .lines()
            .take_while(|l| *l != "}")
            .map(|l| {
                l.split('#')
                    .next()
                    .unwrap_or("")
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .filter(|l| l.starts_with("member =") || l.starts_with("role ="))
            .collect()
    };
    let plan = body("plan_impersonation");
    assert_eq!(
        plan.len(),
        2,
        "premise: the grant names a role and a member: {plan:?}"
    );
    assert!(
        plan.iter()
            .any(|l| l.ends_with("/${local.member_keys.plan}\"")),
        "the plan account's member is not plan.yml at the default branch: {plan:?}"
    );
    // Until 2026-12-10 this asserted the plan grant equal to the CI grant.
    // ADR 0718 decision 3 narrowed the CI grant to two named workflows, so
    // equality would now widen the CI account back to the repository. The
    // property kept is the one the equality stood for: the plan account's
    // member is exactly this repository's principal set, nothing wider, and
    // the CI account's is narrower still (held by the test below).
    // Decision 33.321: until 2026-12-12 the member was this repository's
    // whole principal set, so any branch push could read the state bucket
    // through the plan account. It is now plan.yml as the default branch
    // holds it, and nothing else.
    assert!(
        plan.contains(
            &"member = \"principalSet://iam.googleapis.com/${google_iam_workload_identity_pool.github.name}/${local.member_keys.plan}\""
                .to_string()
        ),
        "the plan account's member is not exactly plan.yml at the default branch: {plan:?}"
    );
}

/// ADR 0718 decisions 2 and 3 (R12-SEC-10201), the test the record names.
/// Every federation a write-capable account trusts refuses a token whose
/// actor matches an agent actor pattern, keeping its repository and branch
/// terms, and no binding on a write-capable account admits the whole
/// repository: the CI and infrastructure accounts are each reachable only
/// from named workflows that `dispatch_refused_for_agents` lists and whose
/// file carries the guard step and the matching `name:`.
///
/// The failure this prevents: both accounts admitted every token from this
/// repository, so a workflow anyone pushed, started by an agent account,
/// could act as the account that deploys or applies; and no federation
/// refused an agent actor at all.
///
/// Mutations: drop `local.agent_actor_terms` from the provider's condition;
/// widen `github_impersonation` back to `attribute.repository`; drop the
/// actor term from the model-pack provider; bind a workflow without the
/// guard step.
#[test]
fn every_federation_a_write_capable_account_trusts_refuses_an_agent_actor_and_no_binding_admits_the_whole_repository()
 {
    let cicd = read(CICD);
    let flat: String = cicd.split_whitespace().collect();
    let policy = read("scripts/agent-policy.json");

    // Premise: the policy names agent actor patterns.
    assert!(
        policy.contains("\"actor_patterns\""),
        "premise: scripts/agent-policy.json names actor_patterns"
    );

    // The pipeline's provider: repository, branch, then the actor terms,
    // with attribute.actor mapped.
    assert!(
        flat.contains(
            "attribute_condition=join(\"&&\",concat([\"attribute.repository=='${var.github_repository}'\",\"attribute.ref.startsWith('refs/heads/')\","
        ) && flat.contains("],local.agent_actor_terms,))"),
        "the GitHub provider's condition is not the repository term, the branch term and \
         the agent actor terms"
    );
    assert!(
        flat.contains("forpatterninlocal.agent_policy.agent_markers.actor_patterns")
            && flat.contains("\"!attribute.actor.matches('(?i)^"),
        "agent_actor_terms is not one refusal per actor pattern of the policy file"
    );
    assert!(
        flat.contains("\"attribute.actor\"=\"assertion.actor\""),
        "attribute.actor is not mapped, so a condition naming it is refused at apply"
    );

    // The model-pack publish provider takes the same terms.
    let signing: String = read("infrastructure/terraform/artefact-signing.tf")
        .split_whitespace()
        .collect();
    let provider = signing
        .split("resource\"google_iam_workload_identity_pool_provider\"\"model_pack_publish\"")
        .nth(1)
        .expect("premise: the model-pack provider is declared")
        .split("oidc{")
        .next()
        .unwrap_or_default();
    assert!(
        provider.contains("],module.cicd.agent_actor_terms))")
            && provider.contains("\"attribute.actor\"=\"assertion.actor\""),
        "the model-pack publish provider does not refuse an agent actor"
    );

    // The write-capable bindings: named workflows only.
    for (resource, expected) in [
        (
            "github_impersonation",
            "ci_workflows=[\"deploy.yml\",\"vendor.yml\"]",
        ),
        (
            "infra_impersonation",
            "infra_workflows=[\"drift.yml\",\"fleet.yml\",\"image.yml\",\"infra.yml\"]",
        ),
    ] {
        let body = flat
            .split(&format!(
                "resource\"google_service_account_iam_member\"\"{resource}\"{{"
            ))
            .nth(1)
            .unwrap_or_else(|| panic!("premise: {resource} is declared"))
            .split("resource\"")
            .next()
            .unwrap_or_default();
        assert!(
            (body.contains("/${local.member_keys.ci[each.value]}\"")
                || body.contains("/${local.member_keys.infra[each.value]}\""))
                && !body.contains("attribute.repository"),
            "{resource} admits a principal set other than one named workflow: {body}"
        );
        assert!(
            flat.contains(expected),
            "the workflows bound for {resource} are not {expected}"
        );
    }
    for workflow in ["deploy", "vendor", "drift", "fleet", "image", "infra"] {
        assert!(
            policy.contains(&format!("\"{workflow}.yml\"")),
            "{workflow}.yml is bound to a write-capable account and not listed in \
             dispatch_refused_for_agents"
        );
        // Decision 33.321: the `name:` line decides nothing now; the
        // binding is the file, so the file must exist at that path.
        assert!(
            repository_root()
                .join(format!(".github/workflows/{workflow}.yml"))
                .is_file(),
            "{workflow}.yml is bound to a write-capable account and is not a workflow file"
        );
        let file = read(&format!(".github/workflows/{workflow}.yml"));
        assert!(
            file.contains("- name: refuse an agent actor")
                && file.contains("agent-guard.mjs dispatch"),
            "{workflow}.yml is bound to a write-capable account and runs no dispatch judge"
        );
    }
}

/// Decision 33.321. No workloadIdentityUser member on the pipeline's pool is
/// keyed on the token's `workflow` claim, on the repository, or on any ref
/// but the default branch: each is keyed on `attribute.workflow_file`, which
/// the provider maps from `job_workflow_ref` only for this repository's bound
/// files at `refs/heads/<default_branch>`, and the `workflow` claim is not
/// mapped at all.
///
/// The failure this prevents, found 2026-12-12: the CI and infrastructure
/// members were keyed on `attribute.workflow`, the file's `name:` line, and
/// the provider admits any branch of this repository, so a branch push of a
/// new file declaring `name: infra` and `id-token: write` minted the
/// infrastructure account (secretmanager.admin, projectIamAdmin) with no
/// guard step; and the plan account was bound to the whole repository and
/// read the state bucket.
///
/// Mutations: key one member on `attribute.workflow` again; widen the
/// mapping's pin to any branch; bind the plan account to the repository.
#[test]
fn no_impersonation_member_is_keyed_on_a_workflow_name_the_repository_or_another_ref() {
    let cicd = read(CICD);
    let flat: String = cicd.split_whitespace().collect();
    let pool =
        "principalSet://iam.googleapis.com/${google_iam_workload_identity_pool.github.name}/";
    let members: Vec<&str> = cicd
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with("member") && l.contains(pool))
        .collect();
    assert_eq!(
        members.len(),
        3,
        "premise: the CI, infrastructure and plan members are found: {members:?}"
    );
    for member in &members {
        let key = member
            .split(pool)
            .nth(1)
            .unwrap_or_default()
            .trim_end_matches('"');
        assert!(
            key == "${local.member_keys.ci[each.value]}"
                || key == "${local.member_keys.infra[each.value]}"
                || key == "${local.member_keys.plan}",
            "a workloadIdentityUser member is keyed on {key}, not on one workflow file at the \
             default branch"
        );
    }
    // And the keys are each one workflow file, nothing else.
    assert!(
        flat.contains("ci={forfileinlocal.ci_workflows:file=>\"attribute.workflow_file/${file}\"}")
            && flat.contains(
                "infra={forfileinlocal.infra_workflows:file=>\"attribute.workflow_file/${file}\"}"
            )
            && flat.contains("plan=\"attribute.workflow_file/plan.yml\""),
        "local.member_keys is not one attribute.workflow_file key per bound file"
    );
    // Nothing else in the tree names the pipeline's pool in a member.
    for path in files_with_extension("infrastructure", "tf") {
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        if path.ends_with("modules/cicd/main.tf") || path.to_string_lossy().contains("/.terraform/")
        {
            continue;
        }
        assert!(
            !text.contains("google_iam_workload_identity_pool.github.name}/attribute."),
            "{} binds a member on the pipeline's pool outside modules/cicd",
            path.display()
        );
    }
    assert!(
        !flat.contains("\"attribute.workflow\"="),
        "the token's workflow claim (the file's name:) is mapped, so a member could be keyed on it"
    );
    assert!(
        flat.contains("\"attribute.workflow_file\"=local.workflow_file_mapping"),
        "attribute.workflow_file is not mapped from the reviewed expression"
    );
    assert!(
        flat.contains(
            "\"assertion.job_workflow_ref=='${var.github_repository}/.github/workflows/${file}@refs/heads/${var.default_branch}'?'${file}':\""
        ) && flat.contains("[\"'none'\"]"),
        "the workflow_file mapping is not each bound file of this repository at \
         refs/heads/<default_branch>, and none otherwise"
    );
    assert!(
        !flat.contains("startsWith('refs/heads/')?") && !flat.contains("@refs/heads/*"),
        "the workflow_file mapping admits a ref other than the default branch"
    );
    let root: String = read("infrastructure/terraform/main.tf")
        .split_whitespace()
        .collect();
    assert!(
        root.contains("default_branch=\"main\""),
        "the root does not pin the module to main, the repository's default branch"
    );
}

/// R12-CICD-9103 (a reader of 2026-12-12, callers lens). The plan account
/// reads the state bucket and nothing else there: its one grant in
/// `scripts/bootstrap-deploy.sh` is `roles/storage.objectViewer`. Since
/// decision 33.321 it plans a person's branch with that read, so a role that
/// can write the bucket would let a plan rewrite the state every apply
/// trusts.
#[test]
fn the_plan_account_is_granted_only_object_viewer_on_the_state_bucket() {
    let script = read("scripts/bootstrap-deploy.sh");
    let lines: Vec<&str> = script.lines().map(str::trim).collect();
    let members: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, l)| l.contains("--member=\"serviceAccount:${plan_sa}\""))
        .map(|(at, _)| at)
        .collect();
    assert_eq!(
        members.len(),
        1,
        "the plan account is granted {} times on a bucket, not once",
        members.len()
    );
    let at = members[0];
    assert!(
        at > 0
            && lines[at - 1].starts_with(
                "gcloud storage buckets add-iam-policy-binding \"gs://${STATE_BUCKET}\""
            ),
        "the plan account's grant is not on the state bucket: {}",
        lines.get(at.wrapping_sub(1)).unwrap_or(&"")
    );
    assert_eq!(
        lines.get(at + 1).copied().unwrap_or_default(),
        "--role=\"roles/storage.objectViewer\" --quiet >/dev/null",
        "the plan account's role on the state bucket is not exactly roles/storage.objectViewer"
    );
}

/// R12-CICD-9103 (round 50, callers lens). Under decision 33.321 the plan
/// account is reached only from plan.yml as the default branch holds it, and
/// the plan patch makes that workflow dispatched. The account's description,
/// the comment that argues for it and both outputs that publish it said it
/// ran "on branch pushes". That text is not inert: the first release act
/// (the modules/cicd apply) writes the account's description to the project,
/// where an operator reads it, and correcting it later needs another apply.
///
/// Each text is read whole: from the `# The plan-only identity` header to the
/// end of the account's resource, and each `plan_service_account` output
/// block. The phrases are matched without regard to case.
///
/// Mutations, each restored byte for byte (cmp) and each failing here:
/// (a) the account's description back to "Runs terraform plan on branch
/// pushes."; (b) the root output's description back to "... for a
/// branch-push plan ..."; (c) the module output's back to "the branch-push
/// plan job"; (d) the header comment back to "lets a push to any branch run a
/// real `terraform plan`".
#[test]
fn the_plan_account_text_does_not_say_it_runs_on_a_branch_push() {
    const PHRASES: [&str; 3] = ["branch push", "branch-push", "push to any branch"];
    let main = read(CICD);
    let header = main
        .find("# The plan-only identity")
        .expect("premise: the plan-only identity's header comment is in modules/cicd");
    let resource = main[header..]
        .find("resource \"google_service_account\" \"plan\"")
        .map(|at| header + at)
        .expect("premise: the plan account follows its header comment");
    let end = main[resource..]
        .find("\n}")
        .map(|at| resource + at + 2)
        .expect("premise: the plan account's resource closes");
    let account = &main[header..end];
    assert!(
        account
            .lines()
            .any(|l| l.trim_start().starts_with("description") && l.contains("plan.yml")),
        "premise: the plan account's description names plan.yml"
    );

    let output = |path: &str| -> String {
        let text = read(path);
        let start = text
            .find("output \"plan_service_account\"")
            .unwrap_or_else(|| panic!("premise: {path} declares plan_service_account"));
        let end = text[start..]
            .find("\n}")
            .map(|at| start + at + 2)
            .unwrap_or_else(|| panic!("premise: {path}'s plan_service_account closes"));
        text[start..end].to_string()
    };
    let texts = [
        (CICD, account.to_string()),
        (
            "infrastructure/terraform/modules/cicd/outputs.tf",
            output("infrastructure/terraform/modules/cicd/outputs.tf"),
        ),
        (
            "infrastructure/terraform/outputs.tf",
            output("infrastructure/terraform/outputs.tf"),
        ),
    ];
    for (path, text) in &texts {
        assert!(
            text.contains("plan.yml"),
            "premise: the plan account's text in {path} names plan.yml"
        );
        let lower = text.to_lowercase();
        for phrase in PHRASES {
            assert!(
                !lower.contains(phrase),
                "the plan account's text in {path} still says `{phrase}`; it is reached only from plan.yml dispatched from the default branch (decision 33.321)"
            );
        }
    }
}
