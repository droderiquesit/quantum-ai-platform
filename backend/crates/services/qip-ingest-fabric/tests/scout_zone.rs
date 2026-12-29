#![allow(clippy::unwrap_used, clippy::expect_used)]

use qip_ingest_fabric::scout_zone::scout_zone_violations;
use std::path::{Path, PathBuf};

fn module_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../../infrastructure/terraform/modules/scout-zone")
}

fn module_sources() -> String {
    let directory = module_dir();
    let entries = std::fs::read_dir(&directory)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", directory.display()));
    let mut sources = Vec::new();
    for entry in entries {
        let path = entry.expect("directory entry").path();
        if path.extension().is_some_and(|extension| extension == "tf") {
            sources.push(
                std::fs::read_to_string(&path)
                    .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display())),
            );
        }
    }
    assert!(
        !sources.is_empty(),
        "no .tf files under the scout-zone module"
    );
    sources.join("\n")
}

#[test]
fn the_scout_zone_module_is_an_isolated_network_with_policy_proxied_static_egress_and_fetch_audit()
{
    let sources = module_sources();
    let found = scout_zone_violations(&sources);
    assert!(
        found.is_empty(),
        "the scout-zone module violates the isolation property: {found:?}"
    );
    assert!(
        module_dir().join("tests/scout-zone.tftest.hcl").is_file(),
        "the scout-zone module carries no terraform test harness"
    );
}

#[test]
fn adding_a_peering_vpn_route_or_weakened_nat_to_the_scout_zone_is_refused() {
    let sources = module_sources();
    for bad in [
        "resource \"google_compute_network_peering\" \"leak\" {\n  network = google_compute_network.scout.id\n}\n",
        "resource \"google_compute_vpn_tunnel\" \"leak\" {}\n",
        "resource \"google_compute_route\" \"leak\" {}\n",
        "resource \"google_network_connectivity_spoke\" \"leak\" {}\n",
    ] {
        let mutated = format!("{sources}\n{bad}");
        assert!(
            !scout_zone_violations(&mutated).is_empty(),
            "the structural check accepted an added resource: {bad}"
        );
    }
    let auto_only = sources.replace(
        "nat_ip_allocate_option = \"MANUAL_ONLY\"",
        "nat_ip_allocate_option = \"AUTO_ONLY\"",
    );
    assert_ne!(
        auto_only, sources,
        "the NAT allocation line must exist to mutate"
    );
    assert!(
        !scout_zone_violations(&auto_only).is_empty(),
        "AUTO_ONLY egress, which lets the address change, was accepted"
    );
    let crawler_nat = sources.replace(
        "name                    = google_compute_subnetwork.proxy.id",
        "name                    = google_compute_subnetwork.crawler.id",
    );
    assert_ne!(
        crawler_nat, sources,
        "the NAT subnet line must exist to mutate"
    );
    assert!(
        !scout_zone_violations(&crawler_nat).is_empty(),
        "attaching the crawler subnet directly to NAT was accepted"
    );
    // The deny once named the crawler's tag alone, which left the proxy under
    // Google's implied allow: an allow-list for it would have bounded nothing.
    let tagged_deny = sources.replace(
        "  destination_ranges = [\"0.0.0.0/0\"]\n",
        "  destination_ranges = [\"0.0.0.0/0\"]\n  target_tags        = [\"crawler\"]\n",
    );
    assert_ne!(
        tagged_deny, sources,
        "the default-deny egress line must exist to mutate"
    );
    assert!(
        !scout_zone_violations(&tagged_deny).is_empty(),
        "a default-deny egress rule that covers one tag only was accepted"
    );
}
