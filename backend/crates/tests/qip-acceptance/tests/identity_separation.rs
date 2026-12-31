//! Which identity may do what, read from the committed Terraform.
//!
//! Two separations of blueprint §15 that no single module can see, because
//! each is a property of every IAM grant in the tree at once:
//!
//! * R12-SEC-9139 — compromise of a trading service must not yield
//!   deployment-signing authority. No workload identity may hold a role that
//!   signs, attests or admits an image, or that could grant itself one.
//! * R12-SEC-9138 — compromise of an engineering agent must not yield
//!   authority to move capital. The identities development runs as (the
//!   pipeline, the infrastructure account, the build pools and the agent
//!   identity) hold no grant on a secret, so none of them can read the venue
//!   credential or the capital envelope key a workload signs with.
//!
//! Like `security_controls.rs`, these read configuration rather than a
//! deployed project: they prove the grant is not declared, not that nobody
//! added one by hand. The org policies refusing service-account keys
//! (`main.tf`) are what make "declared" and "held" the same for these
//! accounts.
#![allow(clippy::panic_in_result_fn)]

/// Every committed `.tf` file under `infrastructure/terraform`, comments
/// removed so a comment naming a role is not mistaken for a grant of it.
fn terraform_tree() -> Vec<(String, String)> {
    let root = qip_acceptance::repository_root();
    qip_acceptance::files_with_extension("infrastructure/terraform", "tf")
        .into_iter()
        .filter(|path| {
            !path
                .components()
                .any(|part| part.as_os_str() == ".terraform")
        })
        .map(|path| {
            let relative = path
                .strip_prefix(&root)
                .map_or_else(|_| path.display().to_string(), |p| p.display().to_string());
            let text = std::fs::read_to_string(&path)
                .unwrap_or_else(|error| panic!("cannot read {relative}: {error}"));
            let text = text
                .lines()
                .map(|line| line.split('#').next().unwrap_or("").trim_end())
                .collect::<Vec<_>>()
                .join("\n");
            (relative, text)
        })
        .collect()
}

/// The text between the braces of the block that opens at or after `from`.
fn braced(text: &str, from: usize) -> Option<&str> {
    let open = from + text[from..].find('{')?;
    let mut depth = 0usize;
    for (offset, character) in text[open..].char_indices() {
        match character {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(&text[open + 1..open + offset]);
                }
            }
            _ => {}
        }
    }
    None
}

/// Every IAM grant resource in the tree, as (file, kind, name, body).
///
/// A grant is any resource whose kind ends in `_iam_member` or
/// `_iam_binding`; the body is the text between its own braces, so a
/// neighbouring resource's role cannot satisfy or fail a check on this one.
fn grants() -> Vec<(String, String, String, String)> {
    let mut found = Vec::new();
    for (file, text) in terraform_tree() {
        for (at, _) in text.match_indices("resource \"") {
            let after = at + "resource \"".len();
            let Some(kind) = text[after..].split('"').next() else {
                continue;
            };
            if !(kind.ends_with("_iam_member") || kind.ends_with("_iam_binding")) {
                continue;
            }
            let rest = &text[after + kind.len() + 1..];
            let Some(name) = rest
                .trim_start()
                .strip_prefix('"')
                .and_then(|r| r.split('"').next())
            else {
                continue;
            };
            let Some(body) = braced(&text, after) else {
                continue;
            };
            found.push((
                file.clone(),
                kind.to_string(),
                name.to_string(),
                body.to_string(),
            ));
        }
    }
    found
}

/// The principal expressions a grant body names: the right-hand side of a
/// `member =` line, or every element of a `members = [...]` list.
fn principals(body: &str) -> Vec<String> {
    let mut found = Vec::new();
    for (at, _) in body.match_indices("member") {
        let rest = &body[at + "member".len()..];
        let (rest, list) = match rest.strip_prefix('s') {
            Some(after) => (after, true),
            None => (rest, false),
        };
        let Some(value) = rest.trim_start().strip_prefix('=') else {
            continue;
        };
        if list {
            let value = value.trim_start();
            let end = value.find(']').unwrap_or(value.len());
            found.extend(
                value[..end]
                    .trim_start_matches('[')
                    .split(',')
                    .map(|element| element.trim().to_string())
                    .filter(|element| !element.is_empty()),
            );
        } else {
            found.push(value.lines().next().unwrap_or("").trim().to_string());
        }
    }
    found
}

/// Roles that sign or attest an image, admit one, or can grant themselves
/// either. `projectIamAdmin`, `owner` and `editor` are here because an
/// identity that can rewrite the project's IAM holds every role in this list
/// one API call later.
const DEPLOYMENT_SIGNING_ROLES: &[&str] = &[
    "\"roles/cloudkms.signer\"",
    "\"roles/cloudkms.signerVerifier\"",
    "\"roles/cloudkms.cryptoOperator\"",
    "\"roles/cloudkms.admin\"",
    "\"roles/binaryauthorization.attestorsAdmin\"",
    "\"roles/binaryauthorization.attestorsEditor\"",
    "\"roles/binaryauthorization.policyAdmin\"",
    "\"roles/binaryauthorization.policyEditor\"",
    "\"roles/containeranalysis.notes.attacher\"",
    "\"roles/containeranalysis.occurrences.editor\"",
    "\"roles/containeranalysis.admin\"",
    "\"roles/iam.serviceAccountTokenCreator\"",
    "\"roles/iam.serviceAccountKeyAdmin\"",
    "\"roles/iam.securityAdmin\"",
    "\"roles/resourcemanager.projectIamAdmin\"",
    "\"roles/owner\"",
    "\"roles/editor\"",
];

/// The identities development and delivery run as. Every one of them is
/// impersonated through workload identity federation or runs a build; none
/// serves a request or holds a position.
const PIPELINE_IDENTITIES: &[&str] = &[
    "var.ci_service_account",
    "google_service_account.ci.email",
    "google_service_account.infra.email",
    "google_service_account.plan.email",
    "var.infra_service_account",
    "google_service_account.build.email",
    "google_service_account.builder.email",
    "google_service_account.agent_identity.email",
    "agent_identity_email",
];

/// The workload identities a trading or serving process runs as.
const WORKLOAD_IDENTITIES: &[&str] = &[
    "google_service_account.workload.email",
    "google_service_account.node.email",
    "google_service_account.ledgerd.email",
    "google_service_account.fabricd",
    "google_service_account.console",
    "google_service_account.landing",
    "var.training_service_account",
    "console_service_account_email",
];

/// `body`'s lines with their internal whitespace collapsed, so an aligned
/// `role          = "…"` compares equal to `role = "…"`.
fn normalised_lines(body: &str) -> Vec<String> {
    body.lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|line| !line.is_empty())
        .collect()
}

/// The body of `resource "<kind>" "<name>"` in the file ending `file`.
fn resource_body(tree: &[(String, String)], file: &str, kind: &str, name: &str) -> Option<String> {
    let opening = format!("resource \"{kind}\" \"{name}\"");
    tree.iter()
        .filter(|(path, _)| path.ends_with(file))
        .find_map(|(_, text)| braced(text, text.find(&opening)?).map(str::to_string))
}

/// Whether a grant is ADR 0110's artefact signer binding, and only that.
///
/// ADR 0110 (decision 1 and Amendment 1, decision 1) gives the API's runtime
/// identity `roles/cloudkms.signer` on the policy, halt and envelope keys and
/// the model-pack publisher the same role on the model-pack key. Those keys
/// sign what the centre *dispatches* to cells — frames, halts, envelopes,
/// packs — and nothing Binary Authorization reads: the attestor is a
/// different key on a different ring (`modules/binaryauthorization`, on
/// `module.secrets.key_ring_id`), and an artefact signature admits no image.
/// So the grant is not deployment-signing authority, and the test that
/// R12-SEC-9139 holds must not read it as one — but only the exact binding:
/// the one role, on the `artefact` keys alone, naming only the signer map.
/// A second role, another key, or another member makes it an ordinary
/// signing grant again, judged like every other.
fn is_artefact_signer_binding(file: &str, kind: &str, name: &str, body: &str) -> bool {
    let lines = normalised_lines(body);
    let has = |wanted: &str| lines.iter().any(|line| line == wanted);
    file.ends_with("infrastructure/terraform/artefact-signing.tf")
        && kind == "google_kms_crypto_key_iam_binding"
        && name == "artefact_signer"
        && has("for_each = google_kms_crypto_key.artefact")
        && has("crypto_key_id = each.value.id")
        && has("role = \"roles/cloudkms.signer\"")
        && has("members = [local.artefact_signer_of[each.key]]")
        && DEPLOYMENT_SIGNING_ROLES
            .iter()
            .filter(|role| body.contains(*role))
            .eq([&"\"roles/cloudkms.signer\""])
}

/// The one project-level Secret Manager role a development identity may hold
/// (R12-CICD-9103): the plan-only account's `secretmanager.viewer`, in
/// `modules/cicd/main.tf`'s `plan_roles`. It lists secrets and reads their
/// metadata and carries no payload permission, the same grant Config Connector
/// holds. Returns `body` with exactly that token removed when, and only when,
/// the grant is that block and names only the plan account; any other file,
/// block, member or secretmanager role is returned untouched, so an accessor, a
/// version adder or an admin on the plan account, or the viewer on any other
/// development identity, still trips the prefix check.
fn without_the_plan_accounts_metadata_viewer(file: &str, name: &str, body: &str) -> String {
    let only_the_plan_account = {
        let named = principals(body);
        !named.is_empty()
            && named
                .iter()
                .all(|principal| principal.contains("google_service_account.plan.email"))
    };
    if file.ends_with("infrastructure/terraform/modules/cicd/main.tf")
        && name == "plan_roles"
        && only_the_plan_account
    {
        body.replace("\"roles/secretmanager.viewer\"", "")
    } else {
        body.to_string()
    }
}

fn names_a_pipeline_identity(principal: &str) -> bool {
    PIPELINE_IDENTITIES
        .iter()
        .any(|identity| principal.contains(identity))
}

#[test]
fn no_workload_identity_holds_a_role_that_signs_attests_or_admits_a_deployment() {
    // R12-SEC-9139. The attestor key signs the attestation Binary
    // Authorization admits an image on. A trading service that could sign
    // with it could put its own build on every Cloud Run service and the
    // execution node, so the property is that only the pipeline's
    // identities appear on any grant carrying a signing role.
    let all = grants();
    let signing: Vec<_> = all
        .iter()
        .filter(|(_, _, _, body)| {
            DEPLOYMENT_SIGNING_ROLES
                .iter()
                .any(|role| body.contains(role))
        })
        .collect();

    // Premise: the grant that actually signs exists and is seen, so an empty
    // `signing` list cannot pass this by finding nothing to check.
    assert!(
        signing.iter().any(|(file, _, name, body)| {
            file.ends_with("modules/binaryauthorization/main.tf")
                && name == "ci_signs"
                && body.contains("\"roles/cloudkms.signerVerifier\"")
        }),
        "premise: the attestor key's signer grant (binaryauthorization ci_signs) was not \
         found, so this test is reading the wrong tree"
    );

    // ADR 0110's artefact signers are set aside by `is_artefact_signer_binding`,
    // and that is only sound while the artefact keys cannot be the attestor's.
    // So the separation it relies on is asserted here, where a change that
    // breaks it fails this test rather than silently widening the exemption.
    let tree = terraform_tree();
    let artefact_key = resource_body(
        &tree,
        "infrastructure/terraform/artefact-signing.tf",
        "google_kms_crypto_key",
        "artefact",
    )
    .expect("premise: ADR 0110's artefact keys (google_kms_crypto_key.artefact) were not found");
    assert!(
        normalised_lines(&artefact_key)
            .iter()
            .any(|line| line == "key_ring = google_kms_key_ring.artefacts[0].id"),
        "the artefact keys are no longer on their own `artefacts` ring; a signer on them may \
         now be a signer on the ring the attestor lives in"
    );
    let signer_map = tree
        .iter()
        .find(|(path, _)| path.ends_with("infrastructure/terraform/artefact-signing.tf"))
        .map(|(_, text)| normalised_lines(text))
        .unwrap_or_default();
    assert!(
        signer_map.iter().any(|line| line
            == "class => contains(local.artefact_classes_signed_by_the_api, class) ? \
                local.artefact_api_signer : local.artefact_publisher_signer")
            && signer_map.iter().any(|line| line
                == "artefact_api_signer = \"serviceAccount:${module.cloud_run[\"api\"].\
                    service_account_id}@${var.project_id}.iam.gserviceaccount.com\"")
            && signer_map.iter().any(|line| line
                == "artefact_publisher_signer = \"serviceAccount:qip-${var.environment}-pack-\
                    publisher@${var.project_id}.iam.gserviceaccount.com\""),
        "local.artefact_signer_of no longer maps every class to exactly the API's or the \
         publisher's account (ADR 0110 Amendment 1, decision 1); the artefact binding's member \
         is now an identity this test has not judged"
    );
    for (file, text) in &tree {
        if file.contains("modules/binaryauthorization/") {
            assert!(
                !text.contains("artefact"),
                "{file} names an artefact key or ring; the attestor must not sign with a key \
                 ADR 0110 hands to a workload"
            );
        }
    }
    let attestor_ring = tree
        .iter()
        .find(|(path, _)| path.ends_with("infrastructure/terraform/main.tf"))
        .and_then(|(_, text)| {
            let at = text.find("module \"binary_authorization\"")?;
            braced(text, at).map(normalised_lines)
        })
        .expect("premise: module \"binary_authorization\" was not found in the root");
    assert!(
        attestor_ring
            .iter()
            .any(|line| line == "key_ring_id = module.secrets.key_ring_id"),
        "the attestor key's ring is no longer the secrets module's ring, so it may be the \
         artefact ring whose signers include a workload: {attestor_ring:?}"
    );

    for (file, kind, name, body) in &signing {
        if is_artefact_signer_binding(file, kind, name, body) {
            continue;
        }
        let named = principals(body);
        assert!(
            !named.is_empty(),
            "{file}: {kind}.{name} carries a signing role but names no member this test can \
             read; a grant whose principal cannot be checked is not proven safe"
        );
        for principal in named {
            assert!(
                !WORKLOAD_IDENTITIES
                    .iter()
                    .any(|identity| principal.contains(identity)),
                "{file}: {kind}.{name} grants a deployment-signing role to workload identity \
                 {principal}; a compromised trading service could then sign and deploy its \
                 own image"
            );
            assert!(
                names_a_pipeline_identity(&principal),
                "{file}: {kind}.{name} grants a deployment-signing role to {principal}, which \
                 is not one of the pipeline identities; only the pipeline signs"
            );
        }
    }
}

#[test]
fn only_this_repositorys_github_tokens_can_act_as_the_signing_identities() {
    // R12-SEC-9139, the other door. A workload that can impersonate the
    // pipeline's account holds whatever that account holds; the grant that
    // would let it is `workloadIdentityUser`, `serviceAccountUser` or
    // `serviceAccountTokenCreator` on the pipeline account itself.
    let impersonation: Vec<_> = grants()
        .into_iter()
        .filter(|(_, kind, _, body)| {
            kind == "google_service_account_iam_member"
                && (body.contains("google_service_account.ci.name")
                    || body.contains("google_service_account.infra.name"))
        })
        .collect();
    assert!(
        impersonation.len() >= 2,
        "premise: the pipeline and infrastructure accounts' impersonation grants were not \
         both found ({} seen)",
        impersonation.len()
    );
    for (file, _, name, body) in impersonation {
        for principal in principals(&body) {
            // Since ADR 0718 decision 3 each grant names one workflow, not
            // the whole repository; still only this pool's principals.
            // Since decision 33.321 each names one workflow file at the
            // default branch, through local.member_keys.
            assert!(
                [
                    "\"principalSet://iam.googleapis.com/${google_iam_workload_identity_pool.github.name}/${local.member_keys.ci[each.value]}\"",
                    "\"principalSet://iam.googleapis.com/${google_iam_workload_identity_pool.github.name}/${local.member_keys.infra[each.value]}\"",
                ]
                .contains(&principal.as_str()),
                "{file}: {name} lets {principal} act as a pipeline account; only this \
                 repository's federated GitHub tokens may"
            );
        }
    }
}

#[test]
fn no_development_or_agent_identity_holds_a_grant_on_any_secret() {
    // R12-SEC-9138. Capital moves on two secrets: the venue credential an
    // order is placed with and the capital envelope key the execution node
    // verifies a grant with. Both are read only by the workload that uses
    // them. An engineering agent runs as one of the pipeline identities, so
    // the property is that none of those identities appears on any secret
    // grant at all — not only on those two, because a secret added later is
    // a secret nobody remembered to list here.
    // Terraform addresses and principals, never secret values; a `secret_`
    // name made CodeQL's name heuristic treat the messages below as leaks.
    let manager_grants: Vec<_> = grants()
        .into_iter()
        .filter(|(_, kind, _, _)| kind.starts_with("google_secret_manager_secret_iam"))
        .collect();

    // The capital envelope key is no longer read by the node at all: since
    // `0a392064` it verifies grants against the trust bundle baked into its
    // image (ADR 0110), and a read on the shared key would be a grant to mint
    // what that bundle verifies. So its absence is the property now, and the
    // node's only secret grant was the venue credential. This listed
    // `capital_envelope_key` as a grant that must exist until 2026-10-11.
    // Since decision 33.331 the node also reads its own fabric token, which
    // authenticates it to the broker and moves no capital;
    // `the_fabric_token_is_read_by_the_node_alone` holds who reads it.
    // Since decision 33.343 it also reads its own mesh token, which binds its
    // lane on qip-api's port to its cell and moves no capital either;
    // `spine_keyed_infrastructure::the_mesh_token_secret_is_readable_by_its_own_node_alone`
    // holds who reads it.
    let node_secret_grants: Vec<_> = manager_grants
        .iter()
        .filter(|(file, _, _, _)| file.ends_with("modules/execution-node/main.tf"))
        .map(|(_, _, name, _)| name.as_str())
        .collect();
    assert_eq!(
        node_secret_grants,
        ["venue_credential", "fabric_token", "mesh_token"],
        "the execution node holds a secret grant beside the venue credential; a node that can \
         read the capital envelope key can mint the envelopes it is meant to verify (ADR 0110)"
    );

    // Premise: the one capital-moving grant left (R12-GCP-8114 removed the
    // fast brain's from `modules/secrets`) is found, so its reader is checked.
    assert!(
        manager_grants.iter().any(|(file, _, name, _)| {
            file.ends_with("modules/execution-node/main.tf") && name == "venue_credential"
        }),
        "premise: the capital-moving secret grant modules/execution-node/main.tf \
         venue_credential was not found, so its reader cannot be checked"
    );

    for (file, kind, name, body) in &manager_grants {
        for principal in principals(body) {
            assert!(
                !names_a_pipeline_identity(&principal),
                "{file}: {kind}.{name} lets development identity {principal} read a secret; \
                 a compromised engineering agent would then hold whatever that secret moves"
            );
        }
    }
}

#[test]
fn the_fabric_token_is_read_by_the_node_alone() {
    // R12-SEC-9128 (b), decision 33.331. Each cell's fabric token is a
    // Secret Manager secret `qip-fabric-token-<cell>`, and `secretAccessor`
    // on it goes to that node's own account and to nothing else -- not the
    // broker, which holds only the token's sha256, and not any workload or
    // pipeline. A broker that could read the token could present it, and a
    // producer identity two machines can assert is not an identity.
    //
    // The terraform harness plans the grant and cannot see its member (the
    // account's email is computed at apply), so the member is held here, on
    // the text. Mutation: add a second member, or grant the token to the
    // broker's account in `modules/event-fabric-broker`, and this fails.
    let fabric_grants: Vec<_> = grants()
        .into_iter()
        .filter(|(_, kind, name, body)| {
            kind.starts_with("google_secret_manager_secret_iam")
                && (name.contains("fabric")
                    || body.contains("fabric_token")
                    || body.contains("fabric.token")
                    || body.contains("qip-fabric-token"))
        })
        .collect();
    let located: Vec<String> = fabric_grants
        .iter()
        .map(|(file, kind, name, _)| format!("{file}:{kind}.{name}"))
        .collect();
    assert_eq!(
        located,
        // The ledger writer reads the broker as a consumer, with a secret of
        // its own, `qip-fabric-token-ledgerd` (R12-LEDGER-5013): its one
        // grant is secretAccessor on that secret in `modules/ledgerd`, and
        // the broker still holds only hashes. A third location is refused.
        [
            "infrastructure/terraform/modules/execution-node/main.tf:\
          google_secret_manager_secret_iam_member.fabric_token",
            "infrastructure/terraform/modules/ledgerd/main.tf:\
          google_secret_manager_secret_iam_member.fabric_token"
        ],
        "the fabric token is granted somewhere other than the execution node's and the ledger's own grants"
    );
    let (_, _, _, body) = &fabric_grants[0];
    assert_eq!(
        principals(body),
        ["\"serviceAccount:${google_service_account.node.email}\""],
        "the fabric token's grant names someone other than the node's own account"
    );
    assert!(
        body.contains("role      = \"roles/secretmanager.secretAccessor\""),
        "the node's grant on its fabric token is not read-only secretAccessor"
    );
}

#[test]
fn the_agent_identity_and_build_identities_hold_no_project_role_over_secrets_or_keys() {
    // R12-SEC-9138, the project-level half. A project-wide
    // `secretmanager.secretAccessor` reaches every secret without naming one,
    // so the per-secret test above cannot see it. The infrastructure account
    // is the one exception and is stated rather than hidden: it holds
    // `secretmanager.admin` and `cloudkms.admin` because it creates those
    // resources, it is reachable only from `infra.yml` on manual dispatch,
    // and `modules/cicd/main.tf` records that cost. Every other development
    // identity — the deploy pipeline, the build pools and the agent identity
    // — must hold neither.
    let project_grants: Vec<_> = grants()
        .into_iter()
        .filter(|(_, kind, _, _)| kind == "google_project_iam_member")
        .collect();
    assert!(
        project_grants
            .iter()
            .any(|(_, _, name, body)| name == "deploy"
                && body.contains("google_service_account.ci.email")),
        "premise: the deploy pipeline's project grant was not found"
    );
    for (file, _, name, body) in &project_grants {
        let named = principals(body);
        let development = named.iter().any(|principal| {
            names_a_pipeline_identity(principal)
                && !principal.contains("google_service_account.infra.email")
                && !principal.contains("var.infra_service_account")
        });
        if !development {
            continue;
        }
        let body = &without_the_plan_accounts_metadata_viewer(file, name, body);
        for forbidden in [
            "\"roles/secretmanager.",
            "\"roles/cloudkms.admin\"",
            "\"roles/cloudkms.cryptoKeyDecrypter\"",
            "\"roles/cloudkms.cryptoKeyEncrypterDecrypter\"",
            "\"roles/owner\"",
            "\"roles/editor\"",
        ] {
            assert!(
                !body.contains(forbidden),
                "{file}: {name} grants a development identity ({named:?}) a project-wide \
                 {forbidden} role, which reaches every secret or key without naming one"
            );
        }
    }
}

/// The body of `variable "<name>"` in comment-free Terraform text.
fn variable_body<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let at = text.find(&format!("variable \"{name}\""))?;
    braced(text, at)
}

/// The member regexes a variable's validations hold its list to, parsed
/// rather than matched as text.
///
/// Each `validation` block whose condition walks `var.<name>` with a regex is
/// read as exactly `alltrue([for <x> in var.<name> : can(regex("<re>", <x>))])`
/// with whitespace and comments ignored, and `<re>` is returned. Anything
/// else that walks the list with a regex is returned as `Err` with the
/// condition, so the caller refuses it: a regex held in a local, a second
/// clause after `||`, or `anytrue` in place of `alltrue` is a shape this
/// reader cannot vouch for, and the earlier compact-string match would have
/// passed some of them while the list admitted a `user:`
/// (reader of 2026-12-11 on R12-SEC-10002).
fn member_regexes(body: &str, name: &str) -> Vec<Result<String, String>> {
    let text: String = body
        .lines()
        .map(|line| line.split('#').next().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n");
    let mut found = Vec::new();
    let mut from = 0usize;
    while let Some(at) = text[from..].find("validation") {
        let start = from + at;
        let Some(block) = braced(&text, start) else {
            break;
        };
        from = start + "validation".len();
        let compact: String = block.split_whitespace().collect();
        let Some(condition) = compact
            .strip_prefix("condition=")
            .and_then(|rest| rest.split("error_message=").next())
        else {
            continue;
        };
        if !condition.contains(&format!("var.{name}")) || !condition.contains("regex(") {
            continue;
        }
        let parsed = (|| {
            let rest = condition.strip_prefix("alltrue([for")?;
            let (binder, rest) = rest.split_once(&format!("invar.{name}:"))?;
            let rest = rest.strip_prefix("can(regex(\"")?;
            let (regex, rest) = rest.split_once('"')?;
            (rest == format!(",{binder}))])") && !binder.is_empty()).then(|| regex.to_string())
        })();
        found.push(parsed.ok_or_else(|| condition.to_string()));
    }
    found
}

/// `member_regexes` on its own, against fixture variable bodies. A reader on
/// 2026-12-11 asked what happens to a condition the parser does not
/// recognise. Two answers, each held here:
///
/// * a condition that walks the list with a regex in any shape but the one
///   form is returned as `Err` and refused by the caller, never skipped;
/// * a condition that does not walk the list with a regex at all (an
///   allUsers check, a length cap) is skipped, which is sound because a
///   variable's validations all have to hold: an extra one can only refuse
///   more. What a skip cannot do is stand in for the regex, because the
///   caller refuses a list with no regex validation left.
///
/// Reformatting and renaming the loop variable are not shapes; they parse.
#[test]
fn member_regexes_parses_every_spelling_of_the_one_form_and_refuses_the_rest() {
    let strict = "^group:[^@:[:space:]]+@[^@:[:space:]]+$";
    let body = |condition: &str| {
        format!(
            "variable \"iap_members\" {{\n  type = list(string)\n  validation {{\n    \
             condition = {condition}\n    error_message = \"no\"\n  }}\n}}\n"
        )
    };
    let read = |condition: &str| {
        let text = body(condition);
        let inner = variable_body(&text, "iap_members").expect("the fixture parses");
        member_regexes(inner, "iap_members")
    };

    // The one form, spelled three ways.
    for spelling in [
        format!("alltrue([for member in var.iap_members : can(regex(\"{strict}\", member))])"),
        format!(
            "alltrue([\n      for m in var.iap_members :\n      can(regex(\"{strict}\", m))\n    ])"
        ),
        format!(
            "alltrue([ # every member\n for x in var.iap_members : can(regex(\"{strict}\", x)) ])"
        ),
    ] {
        assert_eq!(
            read(&spelling),
            vec![Ok(strict.to_string())],
            "the one form, spelled {spelling:?}, did not parse to its regex"
        );
    }

    // Every other shape that walks the list with a regex is an Err.
    for shape in [
        format!("anytrue([for m in var.iap_members : can(regex(\"{strict}\", m))])"),
        format!("alltrue([for m in var.iap_members : can(regex(\"{strict}\", m))]) || true"),
        format!("alltrue([for m in var.iap_members : can(regex(\"{strict}\", m)) || true])"),
        format!("alltrue([for m in var.iap_members : can(regex(\"{strict}\", \"group:a@b\"))])"),
        "alltrue([for m in var.iap_members : can(regex(var.pattern, m))])".to_string(),
    ] {
        let parsed = read(&shape);
        assert!(
            parsed.len() == 1 && parsed[0].is_err(),
            "a shape the parser cannot vouch for was read as {parsed:?}: {shape}"
        );
    }

    // A condition with no regex is skipped, and with nothing else the list
    // has no regex to vouch for, which the caller refuses.
    assert!(
        read("length(var.iap_members) < 50").is_empty(),
        "a condition with no regex was read as a regex"
    );
}

#[test]
fn every_workforce_access_list_admits_only_managed_cloud_identity_users_and_groups() {
    // R12-SEC-10002. People reach the console and the GitOps controllers
    // through IAP, and the list of who may is a variable. A `domain:` entry
    // admits every account that domain will ever mint and a
    // `serviceAccount:` entry is a workload wearing a person's door; the
    // validation each list carries refuses both, and `allUsers`, before a
    // plan exists. The module harness (`modules/iap-run/tests`) proves it
    // fires and admits; this proves no access list ships without it.
    // Group-only (owner decision 14, R12-SEC-10002): a `user:` is a grant that
    // outlives the person's role and that nobody reviews; a group is revoked
    // by removing the member.
    let tree = terraform_tree();
    let lists = [
        (
            "infrastructure/terraform/modules/iap-run/variables.tf",
            "iap_members",
        ),
        (
            "infrastructure/terraform/modules/gitops-gateway/variables.tf",
            "iap_members",
        ),
        (
            "infrastructure/terraform/variables.tf",
            "gitops_iap_members",
        ),
    ];
    let mut group_only = 0usize;
    for (path, name) in lists {
        // The two modules are group-only (R12-SEC-9122). The root list is a
        // protected path (variables.tf) whose group-only form waits on
        // docs/blueprint/lanes/wave1204-B10-SEC-9122-protected.patch, so it
        // may still be the user-or-group form until a person applies it.
        let root = path == "infrastructure/terraform/variables.tf";
        let text = &tree
            .iter()
            .find(|(file, _)| file == path)
            .unwrap_or_else(|| panic!("premise: {path} is not in the tree"))
            .1;
        let body = variable_body(text, name)
            .unwrap_or_else(|| panic!("premise: {path} declares no variable {name}"));
        let strict = "^group:[^@:[:space:]]+@[^@:[:space:]]+$";
        let legacy = "^(user|group):[^@:[:space:]]+@[^@:[:space:]]+$";
        let regexes = member_regexes(body, name);
        assert!(
            !regexes.is_empty(),
            "{path}: {name} carries no validation that walks every member with a regex, so a \
             user, domain-wide or service-account grant would plan"
        );
        for regex in &regexes {
            let regex = regex.as_ref().unwrap_or_else(|condition| {
                panic!(
                    "{path}: {name} walks its members with a regex in a shape other than \
                     alltrue([for x in var.{name} : can(regex(\"<literal>\", x))]): {condition}"
                )
            });
            if regex == strict {
                group_only += 1;
            } else {
                // Only the root list may still carry the old form, and only
                // until the protected patch is applied; the next test holds the
                // patch to group-only.
                assert!(
                    root && regex == legacy,
                    "{path}: {name} holds its members to `{regex}`, not to a Cloud Identity \
                     group: principal, so a user, domain-wide or service-account grant would plan"
                );
            }
        }
    }
    assert!(
        group_only >= 2,
        "premise: both module access lists are group-only, found {group_only}"
    );
    let observe = &tree
        .iter()
        .find(|(file, _)| file == "infrastructure/terraform/modules/openobserve/variables.tf")
        .unwrap_or_else(|| panic!("premise: the openobserve variables are in the tree"))
        .1;
    let body = variable_body(observe, "access_principals")
        .unwrap_or_else(|| panic!("premise: openobserve declares access_principals"));
    let compact: String = body.split_whitespace().collect();
    assert!(
        compact.contains("^(group|serviceAccount):.+$")
            && !compact.contains("(user|")
            && !compact.contains("|domain|"),
        "openobserve's access_principals admits a user:, domain:, principal: or principalSet: member"
    );

    // And nothing committed grants a human surface to everyone by literal.
    for (file, _, name, body) in grants() {
        for principal in principals(&body) {
            for open in ["\"allUsers\"", "\"allAuthenticatedUsers\"", "\"domain:"] {
                assert!(
                    !principal.starts_with(open),
                    "{file}: {name} grants {principal} by literal; workforce access is a \
                     managed user or group"
                );
            }
        }
    }
}

#[test]
fn the_protected_patch_makes_the_root_access_list_group_only() {
    // The root's variables.tf is a protected path, so its half of the rule is
    // `wave1204-B12-R12-SEC-10002-protected.patch`. Held to its purpose on a
    // scratch copy (or the tree, once applied).
    let root = qip_acceptance::repository_root();
    let patch =
        root.join("docs/archive/blueprint/lanes/wave1204-B12-R12-SEC-10002-protected.patch");
    assert!(patch.is_file(), "premise: the protected patch exists");
    let scratch = std::env::temp_dir().join(format!("qip-10002-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&scratch);
    let target = scratch.join("infrastructure/terraform/variables.tf");
    std::fs::create_dir_all(target.parent().unwrap_or_else(|| panic!("a parent")))
        .expect("scratch dir");
    std::fs::copy(root.join("infrastructure/terraform/variables.tf"), &target).expect("copy");
    // Only the variables.tf hunk: the patch also carries the root's plan
    // harness and this suite's own tightening, which this scratch does not
    // hold (the release-step suite applies the whole patch).
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .args(args)
            .arg("--include=infrastructure/terraform/variables.tf")
            .arg(&patch)
            .current_dir(&scratch)
            .output()
            .expect("git runs")
            .status
            .success()
    };
    let patch_text = std::fs::read_to_string(&patch).expect("read the protected patch");
    let landed = qip_acceptance::patch_added_lines_hold(
        &patch_text,
        Some(&["infrastructure/terraform/variables.tf"]),
        |file| std::fs::read_to_string(scratch.join(file)).ok(),
    );
    if !landed && !git(&["apply", "--check", "-R"]) {
        assert!(
            git(&["apply", "--check"]),
            "the patch applies neither way: stale"
        );
        assert!(git(&["apply"]), "applying the patch");
    }
    let text = std::fs::read_to_string(&target).expect("read");
    let body = variable_body(&text, "gitops_iap_members").expect("premise: the variable exists");
    let compact: String = body.split_whitespace().collect();
    assert!(
        compact.contains("can(regex(\"^group:[^@:[:space:]]+@[^@:[:space:]]+$\",member))"),
        "the root list still admits a user: principal after the patch"
    );
}

#[test]
fn the_plan_accounts_one_secret_manager_role_is_the_metadata_viewer_and_nothing_wider() {
    // R12-CICD-9103. The exception above admits exactly one role for exactly
    // one account, by name. Both directions: the viewer passes through on the
    // committed block, and every wider Secret Manager role on the same block,
    // or the viewer on another account or in another block, is left in place
    // for the prefix check to refuse.
    const FILE: &str = "infrastructure/terraform/modules/cicd/main.tf";
    let tree = terraform_tree();
    let plan = resource_body(&tree, FILE, "google_project_iam_member", "plan_roles")
        .expect("premise: modules/cicd declares plan_roles");
    assert!(
        plan.contains("\"roles/secretmanager.viewer\"")
            && principals(&plan)
                .iter()
                .any(|p| p.contains("google_service_account.plan.email")),
        "premise: the committed block holds the viewer for the plan account"
    );
    assert!(
        !without_the_plan_accounts_metadata_viewer(FILE, "plan_roles", &plan)
            .contains("\"roles/secretmanager."),
        "the committed plan block still names a Secret Manager role after the exception"
    );
    for wider in [
        "secretAccessor",
        "secretVersionAdder",
        "secretVersionManager",
        "admin",
        "secretmanager.viewerX",
    ] {
        let widened = plan.replace(
            "\"roles/secretmanager.viewer\"",
            &format!("\"roles/secretmanager.viewer\", \"roles/secretmanager.{wider}\""),
        );
        assert!(
            without_the_plan_accounts_metadata_viewer(FILE, "plan_roles", &widened)
                .contains("\"roles/secretmanager."),
            "a plan block carrying secretmanager.{wider} passed the exception"
        );
    }
    let other = plan.replace(
        "google_service_account.plan.email",
        "google_service_account.ci.email",
    );
    assert!(
        without_the_plan_accounts_metadata_viewer(FILE, "plan_roles", &other)
            .contains("\"roles/secretmanager."),
        "the viewer passed for an account other than the plan account"
    );
    assert!(
        without_the_plan_accounts_metadata_viewer(FILE, "infra_roles", &plan)
            .contains("\"roles/secretmanager."),
        "the viewer passed in a block other than plan_roles"
    );
}
