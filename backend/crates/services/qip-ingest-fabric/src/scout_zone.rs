//! Structural isolation check for the scout-zone Terraform module
//! (R13-DATA-11013).
//!
//! Terraform plan is the verification at deployment time. This pure text
//! check is what the acceptance suite can run without a Terraform binary: it
//! refuses a peering, VPN, route or connectivity spoke in the module, requires
//! the proxy-only NAT with a manually allocated static address, a default-deny
//! egress rule over the whole network, and the fetch audit sink. Adding a
//! route, narrowing the deny to one tag or attaching the crawler subnet to NAT
//! therefore fails the check before any plan runs.

/// The text of the resource `header` opens, up to the next resource.
fn block<'a>(sources: &'a str, header: &str) -> Option<&'a str> {
    let rest = &sources[sources.find(header)?..];
    Some(&rest[..rest.find("\nresource \"").unwrap_or(rest.len())])
}

/// Return the isolation violations found in the concatenated Terraform source
/// of the scout-zone module. An empty vector means the module keeps the
/// isolation property.
pub fn scout_zone_violations(sources: &str) -> Vec<String> {
    let mut found = Vec::new();

    for forbidden in [
        "google_compute_network_peering",
        "google_compute_vpn_tunnel",
        "google_compute_route",
        "google_compute_network_peering_routes_config",
        "google_compute_interconnect_attachment",
        "google_network_connectivity_spoke",
        "google_compute_ha_vpn_gateway",
        "google_compute_vpn_gateway",
    ] {
        if sources.contains(&format!("resource \"{forbidden}\"")) {
            found.push(format!("forbidden resource kind {forbidden} declared"));
        }
    }
    for forbidden in ["reflex_network", "service_network"] {
        if sources.contains(forbidden) {
            found.push(format!(
                "module references {forbidden}, a path to the reflex or service networks"
            ));
        }
    }

    for required in [
        "resource \"google_compute_network\" \"scout\"",
        "resource \"google_compute_subnetwork\" \"crawler\"",
        "resource \"google_compute_subnetwork\" \"proxy\"",
        "resource \"google_compute_address\" \"egress_static\"",
        "resource \"google_compute_router\" \"scout\"",
        "resource \"google_compute_router_nat\" \"proxy_egress\"",
        "resource \"google_compute_firewall\" \"scout_deny_egress\"",
        "resource \"google_compute_firewall\" \"crawler_to_policy_proxy\"",
        "resource \"google_logging_project_bucket_config\" \"fetch_audit\"",
        "resource \"google_logging_project_sink\" \"fetch_audit\"",
    ] {
        if !sources.contains(required) {
            found.push(format!("required declaration missing: {required}"));
        }
    }

    if !sources.contains("address_type = \"EXTERNAL\"") {
        found.push("static egress address is not EXTERNAL".to_string());
    }
    if !sources.contains("nat_ip_allocate_option = \"MANUAL_ONLY\"") {
        found.push("NAT does not allocate a static address (MANUAL_ONLY)".to_string());
    }
    if !sources.contains("source_subnetwork_ip_ranges_to_nat = \"LIST_OF_SUBNETWORKS\"") {
        found.push("NAT is not scoped to a list of subnets".to_string());
    }
    // Google's implied rule allows every egress, so the deny has to cover the
    // network: one that names a tag leaves every untagged instance, and the
    // proxy itself, free to reach anything.
    match block(
        sources,
        "resource \"google_compute_firewall\" \"scout_deny_egress\"",
    ) {
        Some(deny)
            if deny.contains("destination_ranges = [\"0.0.0.0/0\"]")
                && deny.contains("deny {")
                && !deny.contains("target_tags") => {}
        _ => found.push("the default-deny egress rule does not cover the network".to_string()),
    }
    if !sources.contains("ports    = [\"3128\"]") {
        found.push(
            "proxy listener port 3128 is not the only allowed crawler egress port".to_string(),
        );
    }
    if !sources
        .contains("logging.googleapis.com/${google_logging_project_bucket_config.fetch_audit.id}")
    {
        found.push("fetch audit sink does not write to the audit bucket".to_string());
    }

    // The NAT block must attach the proxy subnet and never the crawler subnet.
    let Some(nat_block) = block(
        sources,
        "resource \"google_compute_router_nat\" \"proxy_egress\"",
    ) else {
        return found;
    };
    if !nat_block.contains("google_compute_subnetwork.proxy.id") {
        found.push("NAT is not attached to the proxy subnet".to_string());
    }
    if nat_block.contains("google_compute_subnetwork.crawler.id")
        || sources.contains("name                    = google_compute_subnetwork.crawler.id")
    {
        found.push("NAT is attached to the crawler subnet, bypassing the proxy".to_string());
    }
    found
}
