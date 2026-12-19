//! The event fabric broker's `/metrics` has a committed scrape path
//! (R12-OBS-9146, lane B133).
//!
//! `qip_event_fabric_quorum_ack_ms` was recorded by `qip-fabricd` and read by
//! a post-deploy check over SSH, and nothing collected it: the broker's
//! startup template did not even write `QIP_EVENT_FABRIC_HEALTH_LISTEN`,
//! which the binary requires, so a broker built from that template could not
//! start, let alone be scraped. This suite holds the template, the module and
//! the post-deploy check to one health port, by reading all three.

#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use std::path::PathBuf;

fn read(relative: &str) -> String {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../..");
    std::fs::read_to_string(root.join(relative)).unwrap_or_else(|e| panic!("{relative}: {e}"))
}

const TEMPLATE: &str = "infrastructure/terraform/modules/event-fabric-broker/startup.sh.tftpl";

#[test]
fn the_broker_template_writes_the_health_address_the_binary_requires_from_the_modules_port() {
    let template = read(TEMPLATE);
    let binary = read("backend/crates/apps/qip-fabricd/src/config.rs");
    assert!(
        binary.contains("\"QIP_EVENT_FABRIC_HEALTH_LISTEN\""),
        "premise: the binary reads QIP_EVENT_FABRIC_HEALTH_LISTEN"
    );
    let lines: Vec<&str> = template
        .lines()
        .filter(|l| l.starts_with("QIP_EVENT_FABRIC_HEALTH_LISTEN="))
        .collect();
    assert_eq!(
        lines,
        ["QIP_EVENT_FABRIC_HEALTH_LISTEN=127.0.0.1:${health_port}"]
    );
    let main = read("infrastructure/terraform/modules/event-fabric-broker/main.tf");
    assert!(main.contains("health_port                = var.health_port"));
}

#[test]
fn the_ops_agent_receiver_scrapes_that_same_port_at_the_metrics_path() {
    let template = read(TEMPLATE);
    assert!(
        template.contains("type: prometheus"),
        "a prometheus receiver"
    );
    assert!(template.contains("metrics_path: /metrics"));
    assert!(
        template.contains("targets: [\"127.0.0.1:${health_port}\"]"),
        "the receiver must scrape the port the env file serves health on"
    );
    assert!(
        template.contains("receivers: [qip_fabricd]"),
        "a pipeline must name the receiver"
    );
    // The image must carry the agent or the broker refuses to start, as the
    // execution node's template does, instead of serving an uncollected series.
    assert!(template.contains("google-cloud-ops-agent.service"));
}

#[test]
fn the_health_port_is_never_the_protocol_port_and_the_post_deploy_check_documents_it() {
    let variables = read("infrastructure/terraform/modules/event-fabric-broker/variables.tf");
    assert!(variables.contains("var.health_port != var.broker_port"));
    assert!(
        variables.contains("default     = 9201"),
        "premise: the default is 9201"
    );
    let check = read("scripts/post-deploy/fabric-quorum.sh");
    assert!(
        check.contains("HEALTH_ADDR=127.0.0.1:9201"),
        "the post-deploy check's example must name the module's default port"
    );
}

/// The producer the quorum check waits on is named, and is one the committed
/// tree can run: the execution node's template sets the fabric URL the check's
/// header says feeds the broker. Without a named producer a check that fails
/// "the leader acknowledged nothing" is indistinguishable from a broken broker.
///
/// Mutation: delete the header paragraph, or the node template's
/// `QIP_FABRIC_URL` line — the matching assertion fails.
#[test]
fn the_quorum_check_names_the_producer_and_the_node_template_wires_it_to_the_broker() {
    let check = read("scripts/post-deploy/fabric-quorum.sh");
    let node = read("infrastructure/terraform/modules/execution-node/templates/startup.sh.tftpl");
    assert!(check.contains("qip-edge-node") && check.contains("QIP_FABRIC_URL"));
    assert!(check.contains("the leader acknowledged nothing"));
    assert!(
        node.lines().any(|l| l.starts_with("QIP_FABRIC_URL=")),
        "the node template does not point the node at a fabric"
    );
}
