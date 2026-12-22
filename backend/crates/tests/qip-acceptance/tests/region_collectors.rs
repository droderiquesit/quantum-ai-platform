//! Every declared execution region renders the regional collector
//! (R12-GCP-8036, decision 33.154).
//!
//! The ruling: the regional collector is the Ops Agent Prometheus receiver on
//! each node, and an acceptance test requires each declared execution region
//! to render it. The receiver is one heredoc in the node's startup template,
//! and a region reaches it only as `${region}` and `${node_id}`. A node whose
//! region did not render would scrape under a label that names no region, and
//! a dashboard grouped by `region` would show one fewer place than the
//! deployment has, which reads as a quiet region rather than an unobserved
//! one. This suite renders the receiver once per declared node and holds the
//! result, so a second region cannot be declared without being collected.
//!
//! "Declared" is read from the four committed tfvars, not from a list here: a
//! list here would be the second copy of a fact the tfvars already hold. A
//! region added by a release patch is declared the moment its tfvars line is,
//! and this suite then covers it with no edit.
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use std::collections::BTreeSet;

const TEMPLATE: &str = "infrastructure/terraform/modules/execution-node/templates/startup.sh.tftpl";
const ENVIRONMENTS: [&str; 4] = ["dev", "test", "stage", "prod"];

/// Every `(environment, node, region)` an environment's tfvars declares.
fn declared_nodes() -> Vec<(String, String, String)> {
    let mut found = Vec::new();
    for environment in ENVIRONMENTS {
        let text = qip_acceptance::read(&format!(
            "infrastructure/environments/{environment}/terraform.tfvars"
        ));
        let mut in_block = false;
        let mut depth = 0i32;
        let mut node: Option<String> = None;
        for line in text.lines() {
            let code = line.split('#').next().unwrap_or("").trim();
            if !in_block {
                if code.split('=').next().map(str::trim) == Some("execution_nodes")
                    && code.ends_with('{')
                {
                    in_block = true;
                    depth = 1;
                }
                continue;
            }
            if depth == 1
                && code.ends_with('{')
                && let Some(name) = code.strip_prefix('"').and_then(|r| r.split('"').next())
            {
                node = Some(name.to_string());
            }
            if depth == 2 && code.starts_with("region") {
                let region = code
                    .split('=')
                    .nth(1)
                    .map(|v| v.trim().trim_matches('"').to_string())
                    .unwrap_or_default();
                found.push((
                    environment.to_string(),
                    node.clone().expect("a region outside a node entry"),
                    region,
                ));
            }
            depth += code.matches('{').count() as i32;
            depth -= code.matches('}').count() as i32;
            if depth <= 0 {
                break;
            }
        }
    }
    found
}

/// The Ops Agent configuration heredoc, as the template writes it.
fn receiver_template() -> String {
    let text = qip_acceptance::read(TEMPLATE);
    let start = text
        .find("<<OPS_AGENT_EOF\n")
        .expect("the startup template no longer writes the Ops Agent configuration")
        + "<<OPS_AGENT_EOF\n".len();
    let end = start
        + text[start..]
            .find("\nOPS_AGENT_EOF\n")
            .expect("the Ops Agent heredoc is not terminated");
    text[start..end].to_string()
}

/// The template as Terraform renders it for one node: the three values the
/// receiver reads, substituted, and nothing left unsubstituted.
fn render(template: &str, node: &str, region: &str) -> String {
    template
        .replace("${health_port}", "9464")
        .replace("${node_id}", node)
        .replace("${region}", region)
}

#[test]
fn every_declared_execution_region_renders_the_regional_collector() {
    let declared = declared_nodes();
    // Premise: dev declares ADR 0035's node. With nothing declared, "every
    // declared region renders" is true of an empty set and proves nothing.
    assert!(
        declared
            .iter()
            .any(|(env, node, region)| env == "dev" && node == "newyork-1" && region == "us-east4"),
        "premise: dev's newyork-1 in us-east4 was not read from the tfvars: {declared:?}"
    );
    let template = receiver_template();
    // A template with the region written in passes for the one region
    // declared today and fails the day a second is: render a region and a
    // node no tfvars names, and require the label to follow the input.
    let probe = render(&template, "probe-node", "region-nobody-declared");
    assert!(
        probe.contains("region: region-nobody-declared") && probe.contains("cell: probe-node"),
        "the collector's region or cell label does not follow the node it is rendered for"
    );
    let regions: BTreeSet<&str> = declared.iter().map(|(_, _, r)| r.as_str()).collect();
    assert!(!regions.is_empty());
    for (environment, node, region) in &declared {
        let rendered = render(&template, node, region);
        assert!(
            rendered.contains("type: prometheus"),
            "{environment}/{node} ({region}): the collector is not the Prometheus receiver"
        );
        assert!(
            rendered.contains(&format!("region: {region}")),
            "{environment}/{node}: the rendered collector does not carry region {region}"
        );
        assert!(
            rendered.contains(&format!("cell: {node}")),
            "{environment}/{node}: the rendered collector does not carry its cell"
        );
        assert!(
            rendered.contains("receivers: [qip_edge]"),
            "{environment}/{node} ({region}): the receiver is not wired into a pipeline, so it would be configured and never read"
        );
        assert!(
            !rendered.contains("${"),
            "{environment}/{node} ({region}): the collector has an unsubstituted value: {rendered}"
        );
    }
}

#[test]
fn the_node_module_passes_each_node_its_own_region_and_cell_to_the_template() {
    // Both renderings of the template (the instance template and the standby)
    // must pass the values the receiver reads. One that did not would render
    // `${region}` as a Terraform error at plan for a standby only, which is
    // the day a second region is declared.
    let module = qip_acceptance::read("infrastructure/terraform/modules/execution-node/main.tf");
    let renders = module
        .matches("templatefile(\"${path.module}/templates/startup.sh.tftpl\"")
        .count();
    assert!(
        renders >= 2,
        "premise: {renders} renderings of the startup template"
    );
    assert_eq!(
        module
            .matches("      region                     = var.region")
            .count(),
        renders,
        "a rendering of the startup template does not pass the node's region"
    );
    assert_eq!(
        module
            .matches("      node_id                    = var.node_id")
            .count(),
        renders,
        "a rendering of the startup template does not pass the node's id"
    );
}
