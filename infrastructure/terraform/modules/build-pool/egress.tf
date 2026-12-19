# What the pool's workers may reach once they have no public address
# (decision 33.466): crates.io's two hosts, this region's Artifact Registry
# host, on 443, and nothing else.
#
# Two rules in the Engineering network's firewall policy, both from the range
# reserved for the pool. The allow names three hosts by FQDN, which the
# provider's `match.dest_fqdns` carries (hashicorp/google 6.50.0, read from the
# schema in the lock, not from memory); the deny that follows it takes every
# other destination from the same range, so a rule added to the policy later for
# another reason cannot widen what a build can reach by accident.
locals {
  allowed_egress_hosts = [
    "index.crates.io",
    "static.crates.io",
    "${var.region}-docker.pkg.dev",
  ]
  pool_range = "${google_compute_global_address.pool.address}/${google_compute_global_address.pool.prefix_length}"
}

resource "google_compute_network_firewall_policy_rule" "pool_egress_allow" {
  count = var.restrict_egress ? 1 : 0

  project         = var.project_id
  firewall_policy = var.egress_firewall_policy
  rule_name       = "${local.pool_name}-egress-allow"
  description     = "The private build pool may reach crates.io and this region's Artifact Registry on 443."
  priority        = var.egress_rule_priority
  direction       = "EGRESS"
  action          = "allow"
  enable_logging  = true

  match {
    src_ip_ranges = [local.pool_range]
    dest_fqdns    = local.allowed_egress_hosts

    layer4_configs {
      ip_protocol = "tcp"
      ports       = ["443"]
    }
  }
}

resource "google_compute_network_firewall_policy_rule" "pool_egress_deny" {
  count = var.restrict_egress ? 1 : 0

  project         = var.project_id
  firewall_policy = var.egress_firewall_policy
  rule_name       = "${local.pool_name}-egress-deny"
  description     = "Everything else the private build pool's range tries to reach is refused."
  priority        = var.egress_rule_priority + 1
  direction       = "EGRESS"
  action          = "deny"
  enable_logging  = true

  match {
    src_ip_ranges  = [local.pool_range]
    dest_ip_ranges = ["0.0.0.0/0"]

    layer4_configs {
      ip_protocol = "all"
    }
  }
}
