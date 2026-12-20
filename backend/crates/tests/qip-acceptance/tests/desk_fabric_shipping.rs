//! R12-LEDGER-5018, decisions 33.472, 33.473 and 33.475: the central services
//! that ship the desk's records to the fabric are the ones whose trust zone
//! holds a sanctioned `publish` path to `control-fabric`, they are CA Service
//! requesters only while the switch is on, and nothing turns it on. Terraform
//! is not run by this suite, so this holds the text; the root tftest the
//! orchestrator runs holds the plan.
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use std::fs;

fn read(relative: &str) -> String {
    fs::read_to_string(qip_acceptance::repository_root().join(relative))
        .unwrap_or_else(|error| panic!("could not read {relative}: {error}"))
}

fn code(text: &str) -> String {
    text.lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The trust zone the catalogue places `workload` in.
fn zone_of(catalogue: &str, workload: &str) -> String {
    let at = catalogue
        .find(&format!("    {workload} = {{\n      binary"))
        .unwrap_or_else(|| panic!("catalogue has no entry for {workload}"));
    catalogue[at..]
        .lines()
        .find(|line| line.trim_start().starts_with("trust_zone"))
        .and_then(|line| line.split('"').nth(1))
        .unwrap_or_else(|| panic!("{workload} names no trust zone"))
        .to_string()
}

#[test]
fn the_shippers_are_exactly_the_services_whose_zone_may_publish_to_the_fabric() {
    let shipping = code(&read("infrastructure/terraform/desk-fabric-shipping.tf"));
    // Since decision 33.512 the list is written once, as
    // `desk_shipper_services`, so the broker's client ranges and the shipper
    // set read the same two names; `desk_shippers` is that list behind the
    // switch. Whitespace is collapsed because `terraform fmt` aligns the `=`.
    // Until 2026-12-20 this matched the one-line literal form and failed when
    // lane B130 split it. Mutations: add "api" to the list; drop the switch.
    let flat = shipping.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        flat.contains("desk_shipper_services = [\"fastbrain\", \"deepbrain\"]")
            && flat.contains(
                "desk_shippers = var.desk_ships_to_fabric ? local.desk_shipper_services : []"
            ),
        "the shipper list is not exactly fastbrain and deepbrain behind the switch"
    );
    let catalogue = read("infrastructure/terraform/catalogue.tf");
    let zones = read("infrastructure/terraform/modules/trust-zones/main.tf");
    for service in ["fastbrain", "deepbrain"] {
        let zone = zone_of(&catalogue, service);
        assert!(
            zones.contains(&format!("\"{zone}->control-fabric\"")) && {
                let at = zones.find(&format!("\"{zone}->control-fabric\"")).unwrap();
                zones[at..].lines().next().unwrap().contains("publish")
            },
            "{service} runs in {zone}, which has no sanctioned publish path to control-fabric"
        );
    }
    // The services that do not: api keeps its NOT SHIPPED line.
    let service = "api";
    let zone = zone_of(&catalogue, service);
    assert!(
        !zones.contains(&format!("\"{zone}->control-fabric\"")),
        "{service} is in {zone}, which now has a publish path: add it to the shippers deliberately"
    );
}

#[test]
fn the_switch_is_off_by_default_no_environment_sets_it_and_it_needs_a_broker_and_a_pool() {
    let shipping = code(&read("infrastructure/terraform/desk-fabric-shipping.tf"));
    assert!(shipping.contains("variable \"desk_ships_to_fabric\""));
    assert!(
        shipping.contains("default     = false"),
        "the switch no longer defaults to false"
    );
    assert!(
        shipping.contains("var.event_fabric_broker != null && var.certificate_authority != null"),
        "the switch no longer requires a broker and a CA Service pool"
    );
    for environment in ["dev", "test", "stage", "prod"] {
        let tfvars = read(&format!(
            "infrastructure/environments/{environment}/terraform.tfvars"
        ));
        assert!(
            !tfvars
                .lines()
                .any(|line| line.trim_start().starts_with("desk_ships_to_fabric")),
            "{environment} turns the desk shippers on"
        );
    }
}

#[test]
fn the_requesters_the_peers_and_the_services_read_one_list_and_the_catalogue_is_mounted() {
    let security = code(&read("infrastructure/terraform/security.tf"));
    assert_eq!(
        security.matches("for name in local.desk_shippers").count(),
        2,
        "the requester ids and emails must both be written from local.desk_shippers"
    );
    let fabric = code(&read("infrastructure/terraform/fabric.tf"));
    assert!(
        fabric.contains("contains(local.desk_shippers, key)"),
        "the broker does not admit the shippers by their certificate names"
    );
    let catalogue = code(&read("infrastructure/terraform/catalogue.tf"));
    assert_eq!(
        catalogue.matches("local.desk_ship_env,").count(),
        2,
        "exactly fastbrain and deepbrain take the shipper's environment"
    );
    assert_eq!(
        catalogue.matches("local.desk_ship_config_files,").count(),
        2,
        "exactly fastbrain and deepbrain mount the shipper's catalogue"
    );
    let shipping = code(&read("infrastructure/terraform/desk-fabric-shipping.tf"));
    assert!(shipping.contains("env_file_variable = \"QIP_DESK_SHIP_CATALOGUE_PATH\""));
    assert!(shipping.contains("QIP_TLS_MODE                 = \"cas\""));
    // Decision 33.490: the shipper's token is a mounted file, never a value in
    // its environment. Every mention of the variable is the `_FILE` spelling.
    assert!(
        shipping
            .match_indices("QIP_FABRIC_TOKEN")
            .all(|(at, _)| shipping[at..].starts_with("QIP_FABRIC_TOKEN_FILE")),
        "a bearer token reached the shipper's environment as a value"
    );
    assert!(shipping.contains("env_file_variable = \"QIP_FABRIC_TOKEN_FILE\""));
    assert!(
        shipping.contains("\"qip-fabric-token-desk-${name}\""),
        "each shipping service has no secret of its own"
    );
    assert!(
        catalogue.contains("lookup(local.desk_ship_secret_mounts, each.key, {})"),
        "the services' secret mounts do not carry the shipper's token"
    );
    let root = code(&read("infrastructure/terraform/main.tf"));
    assert!(
        root.contains("values(local.desk_ship_token_secret_names)"),
        "the tokens' secrets are never created"
    );
}

/// Decision 33.485: `modules/cloudrun` accepts a configuration file's
/// `env_file_variable` only as `^QIP_[A-Z0-9_]*_PATH$`, so a switch whose file
/// is named otherwise can never be planned (the root plan harness found
/// `QIP_DESK_SHIP_CATALOGUE` could not). Held here on the text, against the
/// module's own rule, so the two cannot drift again.
///
/// Mutation: rename the variable in `desk-fabric-shipping.tf` back to
/// `QIP_DESK_SHIP_CATALOGUE` and this fails (as does the shipper's own pin).
#[test]
fn the_shippers_catalogue_variable_is_one_the_cloud_run_module_admits_as_a_file_path() {
    let module = fs::read_dir(
        qip_acceptance::repository_root().join("infrastructure/terraform/modules/cloudrun"),
    )
    .unwrap()
    .flatten()
    .filter(|entry| entry.path().extension().is_some_and(|e| e == "tf"))
    .map(|entry| fs::read_to_string(entry.path()).unwrap())
    .collect::<String>();
    assert!(
        module.contains("^QIP_[A-Z0-9_]*_PATH$"),
        "premise: the module still states its file-variable rule"
    );
    let shipping = code(&read("infrastructure/terraform/desk-fabric-shipping.tf"));
    let name = shipping
        .lines()
        .find_map(|line| {
            line.trim_start()
                .strip_prefix("env_file_variable = \"QIP_DESK_SHIP_CATALOGUE")
        })
        .map(|rest| format!("QIP_DESK_SHIP_CATALOGUE{}", rest.trim_end_matches('"')))
        .expect("the shipper's catalogue file names its variable");
    let admitted = name.starts_with("QIP_")
        && name.ends_with("_PATH")
        && name
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
    assert!(
        admitted,
        "{name} is not a variable modules/cloudrun admits for a file"
    );
    assert_eq!(name, "QIP_DESK_SHIP_CATALOGUE_PATH");
}

/// Decisions 33.268 and 33.491: the broker's SAN-to-account table is rendered
/// from the same account ids the requesters are, each shipper under the
/// identity its binary presents (`reflex:<chain>`), the ledger as `ledger`.
/// A shipper filed under another name would be refused every produce, or
/// would borrow another workload's grants.
///
/// Mutation: rename `reflex:desk` in `desk-fabric-shipping.tf` and the
/// identity assertion fails; drop `peer_accounts = local.fabric_peer_accounts`
/// from `fabric.tf` and the module assertion fails.
#[test]
fn the_brokers_table_names_each_shipper_by_the_chain_its_binary_presents() {
    let shipping = code(&read("infrastructure/terraform/desk-fabric-shipping.tf"));
    for (service, chain) in [
        ("fastbrain", qip_fastbrain::ship::PRODUCER_ID),
        ("deepbrain", qip_deepbrain::node::DESK_CHAIN),
    ] {
        assert!(
            shipping.contains(&format!("{service} = \"reflex:{chain}\"")),
            "{service} is not filed under reflex:{chain}, the identity its binary presents"
        );
    }
    let fabric = code(&read("infrastructure/terraform/fabric.tf"));
    assert!(fabric.contains("peer_accounts = local.fabric_peer_accounts"));
    assert!(fabric.contains("identity        = \"ledger\""));
    assert!(fabric.contains("identity        = local.desk_ship_identity[key]"));
    let module = read("infrastructure/terraform/modules/event-fabric-broker/startup.sh.tftpl");
    // The file is written; the setting that names it arrives with the qip-fabricd
    // image that reads it (the SEC-8100 apps patch), because the template's own
    // guard refuses a setting the unpatched binary does not read.
    assert!(module.contains("/etc/qip/fabricd-peer-accounts"));
    assert!(
        !module.contains("QIP_EVENT_FABRIC_PEER_ACCOUNTS_PATH"),
        "the template names a setting the committed qip-fabricd does not read"
    );
}
