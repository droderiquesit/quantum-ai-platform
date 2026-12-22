//! The event fabric broker's Spanner grant and egress (R12-OBS-9146,
//! R12-FABRIC-7136 (b) and (c), lane B133 round 3).
//!
//! The grant is one binding at one role on one database for one account; the
//! egress is the broker module running the committed proxy bootstrap beside the
//! binary only when a managed log is configured. These read the committed
//! Terraform as text, beside the planned `terraform test` runs, so a change that
//! widens either fails in the Rust gate too.
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use std::path::PathBuf;

fn read(relative: &str) -> String {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../..");
    std::fs::read_to_string(root.join(relative)).unwrap_or_else(|e| panic!("{relative}: {e}"))
}

/// Mutations: change the role to `roles/spanner.admin` or `roles/spanner.databaseAdmin`
/// (first assertion), add a second spanner grant (second), bind the project
/// (third), grant `allUsers` (fourth).
#[test]
fn the_broker_has_one_spanner_grant_at_database_user_on_the_fabric_log_for_its_own_account() {
    let fabric = read("infrastructure/terraform/fabric.tf");
    let start = fabric
        .find("resource \"google_spanner_database_iam_member\" \"fabricd_fabric_log\"")
        .expect("premise: the grant is declared");
    let block = &fabric[start..fabric[start..].find("\n}\n").map(|e| start + e).unwrap()];
    assert!(
        block.contains("role     = \"roles/spanner.databaseUser\""),
        "{block}"
    );
    assert!(
        block.contains("database = module.data.spanner_fabric_log_database"),
        "{block}"
    );
    assert!(
        block.contains("member   = \"serviceAccount:${google_service_account.fabricd[0].email}\""),
        "{block}"
    );
    assert!(!block.contains("allUsers") && !block.contains("allAuthenticatedUsers"));
    assert_eq!(
        fabric
            .matches("google_spanner_database_iam_member\"")
            .count(),
        1,
        "the broker holds exactly one Spanner database grant"
    );
    for wider in [
        "roles/spanner.admin",
        "roles/spanner.databaseAdmin",
        "roles/spanner.viewer",
        "google_spanner_instance_iam",
    ] {
        assert!(!fabric.contains(wider), "fabric.tf names {wider}");
    }
    // The module that creates the database says the grant is the root's.
    let data = read("infrastructure/terraform/modules/data/main.tf");
    assert!(data.contains("resource \"google_spanner_database\" \"fabric_log\""));
}

/// The broker's template runs the proxy unit and writes the loopback endpoint
/// and the metadata credential, all inside the `uses_proxy` branch (managed log
/// or archive); the root hands it the rendered bootstrap and the gcp listener,
/// never a hand-typed address.
///
/// Since decision 33.468 the root hands the broker the egress-proxy module's
/// rendered bootstrap rather than reading the committed file itself, because
/// the committed file carries the collector-host token and only the rendering
/// substitutes or strips it. So the pin is in two halves: the root passes the
/// module's output, and that output is the module's one reading of
/// `infrastructure/egress/envoy.yaml`. This assertion read the root's old
/// `file(...)` call until the integration gate failed on it.
///
/// Mutations: move the endpoint line out of the managed-log branch (second
/// assertion), pass a literal address from the root (the endpoint pin), hand
/// the broker the committed file again from the root (the root bootstrap pin),
/// point the module's read at another bootstrap (the committed-file pin),
/// publish something other than the rendering as the output (the output pin).
#[test]
fn the_broker_runs_the_committed_proxy_only_inside_its_managed_log_branch() {
    let template = read("infrastructure/terraform/modules/event-fabric-broker/startup.sh.tftpl");
    let root = read("infrastructure/terraform/fabric.tf");
    // The proxy unit and the loopback endpoint / metadata lines live in the
    // `uses_proxy` branch. The module sets `uses_proxy` whenever the broker has
    // a managed log or an archive (R12-OBS-9146 / R12-FABRIC-1027), so the
    // proxy reaches every managed-log deployment and nothing outside a branch
    // that needs it.
    let proxy_branch_marker = "%{ if uses_proxy ~}";
    let branch_start = template.find(proxy_branch_marker).unwrap();
    let first_branch_end = branch_start + template[branch_start..].find("%{ endif ~}").unwrap();
    let first_branch = &template[branch_start..first_branch_end];
    assert!(first_branch.contains("/usr/local/bin/envoy -c /etc/qip/egress/envoy.yaml"));
    let env_branch_start = template
        .find("QIP_GCP_ENDPOINT=${egress_endpoint}")
        .unwrap();
    let before = &template[..env_branch_start];
    assert!(
        before.rfind(proxy_branch_marker).unwrap() > before.rfind("%{ endif ~}").unwrap_or(0),
        "the endpoint line is outside the proxy branch"
    );
    let module = read("infrastructure/terraform/modules/event-fabric-broker/main.tf");
    assert!(
        module.contains("= var.managed_log != null || var.archive != null"),
        "uses_proxy must be on for a managed log or an archive"
    );
    assert!(template.contains("QIP_GCP_METADATA_SERVER=1"));
    assert!(
        root.contains("  egress_bootstrap = module.egress_proxy.bootstrap\n"),
        "the broker must run the module's rendering, not a file the root reads"
    );
    let proxy = read("infrastructure/terraform/modules/egress-proxy/main.tf");
    assert!(
        proxy.contains("  committed = file(\"${path.module}/../../../egress/envoy.yaml\")\n"),
        "the module's rendering must start from the committed bootstrap"
    );
    let outputs = read("infrastructure/terraform/modules/egress-proxy/outputs.tf");
    let output_start = outputs
        .find("output \"bootstrap\" {")
        .expect("premise: the module publishes its rendering");
    // The slice keeps the newline that closes the block's last line, so the
    // value line can be matched whole rather than as a prefix of a longer one.
    let output_end = output_start + outputs[output_start..].find("\n}\n").unwrap() + 1;
    let output_block = &outputs[output_start..output_end];
    assert!(
        output_block.contains("  value       = local.bootstrap\n"),
        "{output_block}"
    );
    assert!(root.contains("egress_endpoint  = module.egress_proxy.endpoints[\"gcp\"]"));
    // Every zone already reaches the restricted Google APIs range on 443, the
    // one network path the proxy's upstream needs; no broker-specific range.
    let zones = read("infrastructure/terraform/modules/trust-zones/main.tf");
    assert!(zones.contains("destination_ranges = [var.google_apis_range]"));
    let zone_vars = read("infrastructure/terraform/modules/trust-zones/variables.tf");
    assert!(zone_vars.contains("default     = \"199.36.153.4/30\""));
}
