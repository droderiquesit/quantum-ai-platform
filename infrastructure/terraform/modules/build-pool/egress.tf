# What the pool's workers may reach once they have no public address
# (decision 33.466, widened by the reader r115 finding that a build needs more
# than its inputs): six hosts by name, the Google APIs by their address range,
# and the metadata server, each on the one port it uses, and nothing else.
#
# The reviewed set, and why each member is in it:
#
#   index.crates.io, static.crates.io    the crates a locked cargo build fetches.
#   <region>-docker.pkg.dev              the Docker Hub remote the base images
#                                        come through (remote.tf).
#   registry.npmjs.org                   the packages `npm ci` installs in the portal's
#                                        and landing's builds: frontend/package-lock.json
#                                        and frontend/landing/package-lock.json resolve
#                                        every package from this host (444 of 444 in the
#                                        first), over https. An Artifact Registry npm
#                                        remote would need a build-time credential and is
#                                        a later decision (33.521).
#   dl-cdn.alpinelinux.org               the packages `apk add` installs in the portal's
#                                        final stage (libcrypto3, libssl3, musl, zlib;
#                                        portal.Dockerfile). The pinned base's
#                                        /etc/apk/repositories (Alpine 3.24.1, read from
#                                        the registry on 2026-12-20) is
#                                        https://dl-cdn.alpinelinux.org/alpine/v3.24/main
#                                        and /community, so 443 serves it and port 80 is
#                                        never opened; a test refuses an http repository.
#   gcr.io                               the build step's own image,
#                                        `gcr.io/cloud-builders/docker@sha256:..`
#                                        in infrastructure/cloudbuild/build-image.yaml,
#                                        which the worker pulls before step one.
#   199.36.153.4/30, tcp 443             Google APIs (Cloud Logging for the
#                                        build's log, Cloud Storage for the
#                                        staged source and the saved image) by
#                                        the restricted VIP: the Engineering
#                                        VPC's private googleapis.com zone
#                                        (modules/network) already answers every
#                                        *.googleapis.com name with it, so a
#                                        wildcard host is neither needed nor
#                                        admitted. Private Google Access docs:
#                                        restricted.googleapis.com is
#                                        199.36.153.4/30, and the VIPs need
#                                        private DNS because the public records
#                                        for them cannot be used.
#   169.254.169.254/32, tcp 80           the metadata server, which a build run
#                                        as a named service account mints its
#                                        token from.
#
# What the documentation does not say, and this file does not claim: that a
# private pool's traffic traverses this VPC's firewall at all (the Cloud Build
# private-pool pages do not name Private Google Access, Cloud NAT or the VIPs),
# that the restricted VIP serves `*.gcr.io` and `*.pkg.dev` (the pages list those
# domains only under the private VIP, which is why they are allowed by host and
# not by the VIP), and whether the metadata server is subject to this policy at
# all. Each is a first-build observation, and the rule for it is harmless if the
# traffic never reaches it: a destination only these rules name can be reached.
#
# Four rules in the Engineering network's firewall policy, all from the range
# reserved for the pool: three allows, and the deny that follows them, which
# takes every other destination from the same range so a rule added to the
# policy later for another reason cannot widen what a build can reach by
# accident. The host rule names its hosts by FQDN, which the provider's
# `match.dest_fqdns` carries (hashicorp/google 6.50.0, read from the schema in
# the lock, not from memory); the two address rules name ranges, because an FQDN
# cannot carry a wildcard and the metadata server has no name worth trusting.
locals {
  allowed_egress_hosts = [
    "index.crates.io",
    "static.crates.io",
    "${var.region}-docker.pkg.dev",
    "gcr.io",
    "registry.npmjs.org",
    "dl-cdn.alpinelinux.org",
  ]
  # The restricted VIP the Engineering VPC's googleapis.com zone resolves to.
  google_apis_vip = "199.36.153.4/30"
  metadata_server = "169.254.169.254/32"
  pool_range      = "${google_compute_global_address.pool.address}/${google_compute_global_address.pool.prefix_length}"
}

resource "google_compute_network_firewall_policy_rule" "pool_egress_allow" {
  count = var.restrict_egress ? 1 : 0

  project         = var.project_id
  firewall_policy = var.egress_firewall_policy
  rule_name       = "${local.pool_name}-egress-allow"
  description     = "The private build pool may reach crates.io, the npm registry, the Alpine package mirror, this region's Artifact Registry and the build step image host on 443."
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

resource "google_compute_network_firewall_policy_rule" "pool_egress_allow_google_apis" {
  count = var.restrict_egress ? 1 : 0

  project         = var.project_id
  firewall_policy = var.egress_firewall_policy
  rule_name       = "${local.pool_name}-egress-allow-google-apis"
  description     = "The private build pool may reach Google APIs on the restricted VIP the Engineering VPC resolves googleapis.com to, on 443."
  priority        = var.egress_rule_priority + 1
  direction       = "EGRESS"
  action          = "allow"
  enable_logging  = true

  match {
    src_ip_ranges  = [local.pool_range]
    dest_ip_ranges = [local.google_apis_vip]

    layer4_configs {
      ip_protocol = "tcp"
      ports       = ["443"]
    }
  }
}

resource "google_compute_network_firewall_policy_rule" "pool_egress_allow_metadata" {
  count = var.restrict_egress ? 1 : 0

  project         = var.project_id
  firewall_policy = var.egress_firewall_policy
  rule_name       = "${local.pool_name}-egress-allow-metadata"
  description     = "The private build pool may reach the metadata server on 80, where a build run as a named service account gets its token."
  priority        = var.egress_rule_priority + 2
  direction       = "EGRESS"
  action          = "allow"
  enable_logging  = true

  match {
    src_ip_ranges  = [local.pool_range]
    dest_ip_ranges = [local.metadata_server]

    layer4_configs {
      ip_protocol = "tcp"
      ports       = ["80"]
    }
  }
}

resource "google_compute_network_firewall_policy_rule" "pool_egress_deny" {
  count = var.restrict_egress ? 1 : 0

  project         = var.project_id
  firewall_policy = var.egress_firewall_policy
  rule_name       = "${local.pool_name}-egress-deny"
  description     = "Everything else the private build pool's range tries to reach is refused."
  priority        = var.egress_rule_priority + 3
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
