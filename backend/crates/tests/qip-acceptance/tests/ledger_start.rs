//! Does the ledger machine's start-up script configure the binary it runs?
//!
//! `modules/ledgerd`'s `startup.sh.tftpl` writes the environment file the
//! unit reads, and `qip-ledgerd`'s `LedgerConfig::parse` requires a set of
//! variables nothing in either file named to the other. Until 2026-12-18 the
//! script wrote none of `QIP_LEDGER_FABRIC_URL`, `_STREAM` or `_PARTITIONS`,
//! so a deployed ledger exited at start naming the first one missing, and no
//! test could say so because the two files never met. They meet here: the
//! environment file is cut out of the template, its substitutions are given
//! the shapes the module's validations admit, and the result is handed to the
//! binary's own parser. A variable added to one side and not the other fails
//! this, which a reviewer reading one file cannot see.
//!
//! The Spanner route is held the same way: the endpoint the script writes
//! must be the loopback port the ledger's one-host bootstrap binds, and that
//! bootstrap must dial `spanner.googleapis.com` and nothing else.

#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use std::collections::BTreeMap;
use std::fs;

use qip_core::deployment::DeploymentMarkers;
use qip_ledgerd::config::LedgerConfig;

const TEMPLATE: &str = "infrastructure/terraform/modules/ledgerd/startup.sh.tftpl";
const BOOTSTRAP: &str = "infrastructure/egress/envoy-ledgerd.yaml";

fn read(relative: &str) -> String {
    fs::read_to_string(qip_acceptance::repository_root().join(relative))
        .unwrap_or_else(|error| panic!("could not read {relative}: {error}"))
}

/// What each substitution is given: the shape the module's variable
/// validations admit, never a value that makes the binary's parser easier.
fn sample(name: &str) -> &'static str {
    match name {
        "listen_port" => "8090",
        "admitted_peers" => "qip-dev-api.p.iam.gserviceaccount.com",
        "fabric_consumer_group" => "qip-ledgerd",
        "settlement_cycle_venues" => "simulated-1",
        "deployment" => "dev",
        "cas_ca_pool" => "projects/p/locations/us-east4/caPools/qip-dev-internal",
        "cas_certificate_template" => "projects/p/locations/us-east4/certificateTemplates/qip-dev",
        "cas_lifetime_secs" => "86400",
        "google_tls_roots_path" => "/etc/qip/trust/google-roots.pem",
        "ledger_environment" => "dev",
        "spanner_project" => "plan-harness",
        "spanner_instance" => "qip-dev-global",
        "spanner_database" => "positions",
        "fabric_url" => "https://10.0.30.10:9200",
        "fabric_stream" => "reflex-outcomes.local",
        "fabric_partitions" => "1",
        "egress_port" => "9101",
        "metrics_port" => "9202",
        "archive_path" | "internal_ip" => "x",
        "export_bucket" => "qip-ledger-exports-dev-p",
        "export_key_secret_id" => "qip-ledger-export-key-dev",
        other => panic!("the template substitutes `{other}` and this suite has no sample for it"),
    }
}

/// The `KEY=value` lines of the environment file, with each substitution
/// replaced. The file is the heredoc that opens `cat > /etc/qip/ledgerd.env`.
fn environment_file(template: &str) -> BTreeMap<String, String> {
    let opening = "cat > /etc/qip/ledgerd.env <<EOF\n";
    let start = template
        .find(opening)
        .expect("the template no longer writes /etc/qip/ledgerd.env as a heredoc")
        + opening.len();
    let body = &template[start..];
    let body = &body[..body
        .find("\nEOF\n")
        .expect("the environment heredoc has no terminator")];
    let mut variables = BTreeMap::new();
    for line in body.lines() {
        let (key, value) = line
            .split_once('=')
            .unwrap_or_else(|| panic!("environment line without `=`: {line}"));
        let mut rendered = value.to_string();
        while let Some(open) = rendered.find("${") {
            let close = rendered[open..].find('}').expect("unclosed substitution") + open;
            let name = rendered[open + 2..close].to_string();
            rendered.replace_range(open..=close, sample(&name));
        }
        rendered = rendered
            .replace("$archive_path", sample("archive_path"))
            .replace("$internal_ip", "10.0.38.10");
        variables.insert(key.to_string(), rendered);
    }
    variables
}

#[test]
fn the_environment_file_the_script_writes_is_one_the_binary_accepts() {
    let variables = environment_file(&read(TEMPLATE));
    // Premise first: the file must carry the three settings whose absence
    // was the defect, or a parser that accepted a smaller file would pass.
    for name in [
        "QIP_LEDGER_FABRIC_URL",
        "QIP_LEDGER_FABRIC_STREAM",
        "QIP_LEDGER_FABRIC_PARTITIONS",
    ] {
        assert!(
            variables.contains_key(name),
            "the script does not write {name}"
        );
    }
    let config = LedgerConfig::parse_with(&variables, &DeploymentMarkers::none());
    assert!(
        config.is_ok(),
        "qip-ledgerd would refuse the environment file the script writes: {}",
        config
            .err()
            .map(|e| e.message().to_string())
            .unwrap_or_default()
    );
}

#[test]
fn dropping_any_required_fabric_setting_makes_the_binary_refuse_the_file() {
    // The converse, so the test above cannot pass for a parser that asks for
    // nothing: each of the three, removed, is refused naming itself.
    let variables = environment_file(&read(TEMPLATE));
    for name in [
        "QIP_LEDGER_FABRIC_URL",
        "QIP_LEDGER_FABRIC_STREAM",
        "QIP_LEDGER_FABRIC_PARTITIONS",
    ] {
        let mut without = variables.clone();
        assert!(without.remove(name).is_some(), "{name} was not in the file");
        let refusal = LedgerConfig::parse_with(&without, &DeploymentMarkers::none())
            .expect_err("a file without a required fabric setting was accepted");
        assert!(refusal.message().contains(name), "{}", refusal.message());
    }
}

#[test]
fn a_credential_reaches_the_ledger_as_a_file_and_never_as_a_value() {
    let variables = environment_file(&read(TEMPLATE));
    let token_file = variables
        .get("QIP_LEDGER_FABRIC_TOKEN_FILE")
        .expect("the script names no fabric token file");
    assert!(token_file.starts_with('/'), "{token_file} is not a path");
    for name in variables.keys() {
        let secret_shaped = name.ends_with("_TOKEN")
            || name.ends_with("_ACCESS_TOKEN")
            || name.ends_with("_KEY")
            || name.ends_with("_PASSWORD");
        assert!(!secret_shaped, "{name} would carry a secret as a value");
    }
}

#[test]
fn the_spanner_endpoint_is_the_loopback_port_of_a_one_host_proxy() {
    let variables = environment_file(&read(TEMPLATE));
    let endpoint = variables
        .get("QIP_GCP_ENDPOINT")
        .expect("the script writes no QIP_GCP_ENDPOINT, so the Spanner client has no route");
    let port = endpoint
        .strip_prefix("http://127.0.0.1:")
        .unwrap_or_else(|| panic!("{endpoint} is not plaintext loopback"));

    let bootstrap = read(BOOTSTRAP);
    assert!(
        bootstrap.contains(&format!(
            "socket_address: {{ address: 127.0.0.1, port_value: {port} }}"
        )),
        "no listener in {BOOTSTRAP} binds the port {port} the endpoint names"
    );
    let dials: Vec<&str> = bootstrap
        .lines()
        .filter(|line| line.contains("port_value: 443"))
        .collect();
    assert_eq!(
        dials.len(),
        1,
        "the ledger's proxy must dial one upstream: {dials:?}"
    );
    assert!(
        dials[0].contains("address: spanner.googleapis.com,"),
        "{}",
        dials[0]
    );
    assert!(
        !bootstrap.contains("0.0.0.0"),
        "the ledger's proxy binds a wildcard address"
    );
    assert!(
        bootstrap.contains("timeout: 30s") && bootstrap.contains("connect_timeout: 5s"),
        "the route has no explicit timeout"
    );
}
