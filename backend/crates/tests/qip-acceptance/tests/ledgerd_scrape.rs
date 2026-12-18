//! The ledger's `/metrics` has a committed scrape path (R12-OBS-9162, B133).
//!
//! The ledger's read API is mutual TLS with a key held in memory, so an Ops
//! Agent on the machine cannot present a certificate to `/metrics`. The path
//! is a loopback plaintext listener serving that one route
//! (`QIP_LEDGER_METRICS_LISTEN`, in the apps patch
//! `wave1204-B133-R12-OBS-9162-ledgerd-metrics-listener-apps.patch`) and a
//! receiver in the startup template naming the same port. This suite holds
//! module, template and patch to one port and one variable name.
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use std::path::PathBuf;

fn read(relative: &str) -> String {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../..");
    std::fs::read_to_string(root.join(relative)).unwrap_or_else(|e| panic!("{relative}: {e}"))
}

const TEMPLATE: &str = "infrastructure/terraform/modules/ledgerd/startup.sh.tftpl";

#[test]
fn the_template_names_the_listener_variable_the_patch_reads_on_the_modules_metrics_port() {
    let template = read(TEMPLATE);
    let patch =
        read("docs/blueprint/lanes/wave1204-B133-R12-OBS-9162-ledgerd-metrics-listener-apps.patch");
    assert!(
        patch.contains("\"QIP_LEDGER_METRICS_LISTEN\""),
        "premise: the patch defines QIP_LEDGER_METRICS_LISTEN"
    );
    let lines: Vec<&str> = template
        .lines()
        .filter(|l| l.starts_with("QIP_LEDGER_METRICS_LISTEN="))
        .collect();
    assert_eq!(
        lines,
        ["QIP_LEDGER_METRICS_LISTEN=127.0.0.1:${metrics_port}"]
    );
    assert!(
        read("infrastructure/terraform/modules/ledgerd/main.tf")
            .contains("metrics_port             = var.metrics_port")
    );
}

#[test]
fn the_receiver_scrapes_that_port_and_the_port_is_never_the_read_apis() {
    let template = read(TEMPLATE);
    assert!(template.contains("type: prometheus"));
    assert!(template.contains("targets: [\"127.0.0.1:${metrics_port}\"]"));
    assert!(template.contains("receivers: [qip_ledgerd]"));
    assert!(template.contains("google-cloud-ops-agent.service"));
    assert!(
        read("infrastructure/terraform/modules/ledgerd/variables.tf")
            .contains("var.metrics_port != var.listen_port")
    );
}
