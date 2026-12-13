//! The infrastructure decision 33.343 builds ahead of its release, held off.
//!
//! 33.343 serves the mesh spine on `qip-api`'s one Cloud Run port and has the
//! execution node call it at the API's run.app URL as an IAM invoker, with a
//! per-cell mesh token as the second check. Two pieces of Terraform exist for
//! that now, and both must stay off until the owner provisions a node:
//!
//! * a private `run.app` zone, so a node with no external address resolves
//!   the API to the restricted VIP its egress rule admits, and
//! * one `qip-mesh-token-<cell>` secret per node, readable by that node's
//!   account alone.
//!
//! Each is gated on `execution_nodes_enabled`, the flag that provisions a
//! node, and that flag is false by default. These tests hold the gate, the
//! one network the zone may answer, and the one account the token may be read
//! by. They read the configuration as text because what they pin is not
//! visible to a plan: the network a zone is bound to and the member a grant
//! names are ids known only at apply. The plans that hold the token's naming
//! rule are in `modules/execution-node/tests/mesh-token.tftest.hcl`.

// In a test the assertion is the deliverable; the workspace denies
// `panic_in_result_fn` for production code, where it would be a bug.
#![allow(clippy::panic_in_result_fn)]

use qip_acceptance::{files_with_extension, read, repository_root};

const ROOT: &str = "infrastructure/terraform/main.tf";
const ENABLE_FLAG: &str = "infrastructure/terraform/execution-nodes-enabled.tf";
const NETWORK: &str = "infrastructure/terraform/modules/network/main.tf";
const NETWORK_VARIABLES: &str = "infrastructure/terraform/modules/network/variables.tf";
const NODE: &str = "infrastructure/terraform/modules/execution-node/main.tf";
const NODE_VARIABLES: &str = "infrastructure/terraform/modules/execution-node/variables.tf";

/// A configuration with its comments removed, so prose quoting an expression
/// is never read as the expression.
fn without_comments(content: &str) -> String {
    content
        .lines()
        .map(|line| line.split('#').next().unwrap_or("").trim_end())
        .collect::<Vec<_>>()
        .join("\n")
}

/// The top-level block opening with `header`, through its closing brace.
/// `terraform fmt` puts a top-level closing brace in column zero, so the
/// first `\n}` after the header ends the block.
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

/// The names of every `resource "<kind>"` declared in `text`.
fn resource_names(text: &str, kind: &str) -> Vec<String> {
    let header = format!("resource \"{kind}\" \"");
    text.split(&header)
        .skip(1)
        .filter_map(|rest| rest.split_once('"').map(|(name, _)| name.to_string()))
        .collect()
}

/// Every committed `.tf` file under `infrastructure/terraform`, as its
/// repository-relative path and its text with comments removed.
fn terraform_tree() -> Vec<(String, String)> {
    let root = repository_root();
    files_with_extension("infrastructure/terraform", "tf")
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
            let text = without_comments(&read(&relative));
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
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(&text[open + 1..open + offset]);
                }
            }
            _ => {}
        }
    }
    None
}

/// Every resource in the tree whose kind starts with `kind_prefix`, as
/// (file, kind, name, body).
fn resources_in_tree(kind_prefix: &str) -> Vec<(String, String, String, String)> {
    let mut found = Vec::new();
    for (file, text) in terraform_tree() {
        for (at, _) in text.match_indices("resource \"") {
            let after = at + "resource \"".len();
            let Some(kind) = text[after..].split('"').next() else {
                continue;
            };
            if !kind.starts_with(kind_prefix) {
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
    for line in body.lines() {
        let collapsed = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if let Some(value) = collapsed.strip_prefix("member = ") {
            found.push(value.to_string());
        } else if let Some(list) = collapsed.strip_prefix("members = ") {
            found.extend(
                list.trim_start_matches('[')
                    .trim_end_matches(']')
                    .split(',')
                    .map(|element| element.trim().to_string())
                    .filter(|element| !element.is_empty()),
            );
        }
    }
    found
}

#[test]
fn the_run_app_zone_renders_on_reflex_only_and_only_with_execution_nodes_enabled() {
    // Decision 33.343. A node with no external address reaches qip-api at its
    // run.app URL only if the Reflex network resolves run.app to the
    // restricted VIP. Two failures this prevents, each of which plans clean:
    // the zone bound to the Service network as well, which would move the
    // console's resolution of the same API as a side effect of provisioning a
    // node; and the zone created ungated, which would redirect run.app in
    // every environment before release proof has shown the restricted VIP
    // answers it at all.
    let network = without_comments(&read(NETWORK));

    // Premise and uniqueness: exactly one zone answers run.app. A second one,
    // copied and bound elsewhere, would escape every check on the first.
    let run_app_zones: Vec<String> = resource_names(&network, "google_dns_managed_zone")
        .into_iter()
        .filter(|name| {
            let block = top_level_block(
                &network,
                &format!("resource \"google_dns_managed_zone\" \"{name}\" {{"),
            );
            assigned(&block, "dns_name") == ["\"run.app.\""]
        })
        .collect();
    assert_eq!(
        run_app_zones,
        ["run_app"],
        "{NETWORK} does not declare exactly one run.app zone named `run_app`"
    );
    let zone = top_level_block(
        &network,
        "resource \"google_dns_managed_zone\" \"run_app\" {",
    );
    assert_eq!(
        assigned(&zone, "count"),
        ["var.run_app_private_zone ? 1 : 0"],
        "{NETWORK}: the run.app zone is not created only when run_app_private_zone is set"
    );
    assert_eq!(
        assigned(&zone, "visibility"),
        ["\"private\""],
        "{NETWORK}: the run.app zone is not private, so it would answer run.app for the world \
         rather than for one network"
    );
    assert_eq!(
        assigned(&zone, "network_url"),
        ["google_compute_network.vpc[\"reflex\"].id"],
        "{NETWORK}: the run.app zone is not bound to the Reflex network alone"
    );
    assert!(
        !zone.contains("dynamic ") && !zone.contains("for_each"),
        "{NETWORK}: the run.app zone binds its networks by iteration, so it can answer more \
         networks than the one named"
    );

    // Every record in the zone is gated the same way and points at the
    // restricted VIP's name, which the googleapis zone answers.
    let records: Vec<String> = resource_names(&network, "google_dns_record_set")
        .into_iter()
        .filter(|name| {
            let block = top_level_block(
                &network,
                &format!("resource \"google_dns_record_set\" \"{name}\" {{"),
            );
            assigned(&block, "managed_zone")
                .iter()
                .any(|zone| zone.starts_with("google_dns_managed_zone.run_app"))
        })
        .collect();
    assert_eq!(
        records,
        ["run_app_wildcard"],
        "{NETWORK}: the run.app zone does not hold exactly its one wildcard record"
    );
    let wildcard = top_level_block(
        &network,
        "resource \"google_dns_record_set\" \"run_app_wildcard\" {",
    );
    for (key, value) in [
        ("count", "var.run_app_private_zone ? 1 : 0"),
        ("name", "\"*.run.app.\""),
        ("type", "\"CNAME\""),
        ("rrdatas", "[\"restricted.googleapis.com.\"]"),
    ] {
        assert_eq!(
            assigned(&wildcard, key),
            [value],
            "{NETWORK}: the run.app wildcard's `{key}` is not `{value}`"
        );
    }
    // Premise: the CNAME's target is answered on the Reflex network, by the
    // googleapis zone iterating every platform network with the four
    // restricted-VIP addresses. Without it the wildcard resolves to nothing.
    let googleapis = top_level_block(
        &network,
        "resource \"google_dns_managed_zone\" \"googleapis\" {",
    );
    assert!(
        assigned(&googleapis, "for_each") == ["local.networks"]
            && assigned(&network, "reflex")
                .iter()
                .any(|name| name == "\"qip-${var.environment}-reflex\""),
        "premise: {NETWORK}'s googleapis zone no longer answers the Reflex network, so the \
         run.app wildcard's target does not resolve there"
    );
    let vip = top_level_block(
        &network,
        "resource \"google_dns_record_set\" \"restricted_vip\" {",
    );
    assert_eq!(
        assigned(&vip, "rrdatas"),
        ["[\"199.36.153.4\", \"199.36.153.5\", \"199.36.153.6\", \"199.36.153.7\"]"],
        "premise: restricted.googleapis.com is no longer the restricted VIP's four addresses"
    );
    // The flag is read by the two gated resources and by nothing else in the
    // module, so no third resource keys on it more loosely.
    assert_eq!(
        network.matches("var.run_app_private_zone").count(),
        2,
        "{NETWORK}: run_app_private_zone is read somewhere other than the zone and its record"
    );

    // Off by default in the module.
    let variable = top_level_block(
        &without_comments(&read(NETWORK_VARIABLES)),
        "variable \"run_app_private_zone\" {",
    );
    for (key, value) in [
        ("type", "bool"),
        ("default", "false"),
        ("nullable", "false"),
    ] {
        assert_eq!(
            assigned(&variable, key),
            [value],
            "{NETWORK_VARIABLES}: run_app_private_zone's `{key}` is not `{value}`"
        );
    }

    // And the root sets it from the provisioning flag and nothing else.
    let root = without_comments(&read(ROOT));
    let module = top_level_block(&root, "module \"network\" {");
    assert_eq!(
        assigned(&module, "run_app_private_zone"),
        ["var.execution_nodes_enabled"],
        "{ROOT}: the network module's run.app zone is not gated on execution_nodes_enabled"
    );
    let setters: Vec<String> = terraform_tree()
        .into_iter()
        .filter(|(file, text)| {
            file.as_str() != NETWORK_VARIABLES
                && text.lines().any(|line| {
                    line.split_whitespace()
                        .collect::<Vec<_>>()
                        .join(" ")
                        .starts_with("run_app_private_zone =")
                })
        })
        .map(|(file, _)| file)
        .collect();
    assert_eq!(
        setters,
        [ROOT],
        "run_app_private_zone is set somewhere other than the root's network module block"
    );
    let flag = top_level_block(
        &without_comments(&read(ENABLE_FLAG)),
        "variable \"execution_nodes_enabled\" {",
    );
    assert_eq!(
        assigned(&flag, "default"),
        ["false"],
        "premise: {ENABLE_FLAG}: execution_nodes_enabled no longer defaults to false, so the \
         gate above is open wherever an environment is silent"
    );
}

#[test]
fn the_mesh_token_secret_is_readable_by_its_own_node_alone() {
    // Decision 33.343. qip-api keeps each cell's mesh token only as a sha256
    // and refuses a lane request whose token is not the path's cell's. The
    // token binds a lane to its cell only while one account can read it, so
    // the failures this prevents are a second reader (qip-api's account, a
    // pipeline, a neighbour node), a node handed another cell's secret, and
    // a token that exists where no node does.
    //
    // Every secret-level grant in the tree is walked, so a second grant in
    // any module is found, not only one beside the node's.
    let grants: Vec<(String, String, String, String)> = resources_in_tree("google_secret_manager_")
        .into_iter()
        .filter(|(_, kind, _, _)| kind.contains("_iam_"))
        .collect();
    assert!(
        grants.len() > 2,
        "premise: the walk found {} secret-level grant(s) in the tree, which already holds \
         several; it is not reading the configuration",
        grants.len()
    );
    let mesh: Vec<&(String, String, String, String)> = grants
        .iter()
        .filter(|(_, _, name, body)| {
            name.contains("mesh_token")
                || body.contains("mesh_token")
                || body.contains("qip-mesh-token")
        })
        .collect();
    let located: Vec<String> = mesh
        .iter()
        .map(|(file, kind, name, _)| format!("{file}:{kind}.{name}"))
        .collect();
    assert_eq!(
        located,
        [format!(
            "{NODE}:google_secret_manager_secret_iam_member.mesh_token"
        )],
        "the mesh token is granted somewhere other than the execution node's own grant"
    );
    let (_, _, _, body) = mesh[0];
    assert_eq!(
        principals(body),
        ["\"serviceAccount:${google_service_account.node.email}\""],
        "the mesh token's grant names someone other than the node's own account"
    );
    // Each line whole, as `terraform fmt` writes it with whitespace collapsed.
    let grant_lines: Vec<String> = body
        .lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect();
    for wanted in [
        "count = var.mesh_token_secret_id == null ? 0 : 1",
        "secret_id = var.mesh_token_secret_id",
        "role = \"roles/secretmanager.secretAccessor\"",
    ] {
        assert!(
            grant_lines.iter().any(|line| line == wanted),
            "{NODE}: the mesh token's grant lacks `{wanted}`"
        );
    }

    // The node takes its own cell's secret and no other.
    let variable = top_level_block(
        &without_comments(&read(NODE_VARIABLES)),
        "variable \"mesh_token_secret_id\" {",
    );
    assert!(
        assigned(&variable, "condition")
            .iter()
            .any(|condition| condition.contains(
                "var.mesh_token_secret_id == \"qip-mesh-token-${var.node_id}-${var.environment}\""
            )),
        "{NODE_VARIABLES}: mesh_token_secret_id no longer refuses every secret but this node's \
         own qip-mesh-token-<node_id>-<environment>"
    );
    assert_eq!(
        assigned(&variable, "default"),
        ["null"],
        "{NODE_VARIABLES}: mesh_token_secret_id has a default other than null, so a node could \
         be granted a token nobody named for it"
    );

    // The root creates one per provisioned node, through the secrets module,
    // and only when nodes are provisioned.
    let root = without_comments(&read(ROOT));
    let root_lines: Vec<String> = root
        .lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect();
    for wanted in [
        "mesh_token_secret_names = !var.execution_nodes_enabled ? {} : {",
        "for node_id, _ in var.execution_nodes : node_id => \"qip-mesh-token-${node_id}\"",
        "values(local.mesh_token_secret_names),",
    ] {
        assert!(
            root_lines.iter().any(|line| line == wanted),
            "{ROOT} lacks `{wanted}`: the mesh token is not created per node, through \
             modules/secrets, behind execution_nodes_enabled"
        );
    }
    let secrets = top_level_block(&root, "module \"secrets\" {");
    assert!(
        secrets.contains("values(local.mesh_token_secret_names),"),
        "{ROOT}: the mesh tokens are not created by module \"secrets\", so they would lack the \
         platform's key, rotation and topic"
    );
    let node = top_level_block(&root, "module \"execution_node\" {");
    assert_eq!(
        assigned(&node, "for_each"),
        ["var.execution_nodes_enabled ? var.execution_nodes : {}"],
        "premise: {ROOT}: the execution node module is no longer gated on \
         execution_nodes_enabled, so the token's grant is not either"
    );
    assert_eq!(
        assigned(&node, "mesh_token_secret_id"),
        ["module.secrets.secret_ids[local.mesh_token_secret_names[each.key]]"],
        "{ROOT}: a node is not handed the mesh token keyed by its own id"
    );

    // Terraform never holds the value: a version in state is a token in every
    // plan anybody reads.
    let versions: Vec<String> = resources_in_tree("google_secret_manager_secret_version")
        .into_iter()
        .chain(resources_in_tree(
            "google_secret_manager_regional_secret_version",
        ))
        .filter(|(_, _, name, body)| {
            name.contains("mesh") || body.contains("mesh_token") || body.contains("qip-mesh-token")
        })
        .map(|(file, _, name, _)| format!("{file}:{name}"))
        .collect();
    assert!(
        versions.is_empty(),
        "a secret version for the mesh token is declared in Terraform: {versions:?}; its value \
         is written at release by a person and never enters state"
    );
}
