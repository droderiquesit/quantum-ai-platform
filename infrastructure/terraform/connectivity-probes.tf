# Reserved probe addresses: the source of the node and API connectivity tests
# (R12-GCP-10060, decisions 33.150 and 33.452).
#
# An execution node is a managed instance group whose machine's name is not
# known at plan, and the Cloud Run API is a service the manifests own, so
# neither can be a test's source by instance. Decision 33.150 rules that a
# source is a reserved internal address plus its network instead: one
# `google_compute_address` per path, in the node's subnet and in the API's
# egress subnet (the `application-identity` zone's).
#
# Decision 33.452 limits what that proves. A forbidden-path test is evidence
# only when its source is what the rules govern, and the zone's egress rules
# apply by network tag: a bare address carries none, and a Cloud Run revision
# is not a tagged instance. So these probes are ADVISORY and expect REACHABLE
# only; the module refuses an advisory source with expect = unreachable. The
# probes' answers are read after a plan by
# scripts/post-deploy/connectivity-probes.sh, and a forbidden path from the
# API is not claimed. The provider can source a test from a Cloud Run revision
# (`source.cloud_run_revision`), but a revision uri exists only after a
# deploy and changes with each one, so it cannot be committed here.
#
# Off by default. A reserved address is free while unattached, but each one
# is a resource and a test, and an environment with nothing to probe should
# plan neither. `connectivity_probes_enabled` is set in dev's tfvars by a
# patch (wave1204-B130-R12-GCP-10060-dev-tfvars-protected.patch), and the
# node paths exist only where `execution_nodes_enabled` provisions a node.

variable "connectivity_probes_enabled" {
  description = <<-EOT
    Reserve an internal probe address in each execution node's subnet and in
    the API's egress subnet (the application-identity zone's), and declare the
    node and API connectivity tests from them (R12-GCP-10060, decision
    33.150). False by default: no environment plans a probe until its tfvars
    says so. The node paths follow `execution_nodes_enabled`; the API path
    needs the application-identity zone declared.
  EOT
  type        = bool
  default     = false
  nullable    = false

  # A switch connected to nothing is the failure this refuses. With neither a
  # place for the API's probe (the application-identity zone) nor a node to
  # probe from, turning the probes on would plan no address and no test, and
  # read in a tfvars as monitoring that exists. A variable validation runs
  # before any module is evaluated, so the refusal names this variable and not
  # a precondition three modules down.
  validation {
    condition = (
      !var.connectivity_probes_enabled
      || contains(keys(var.trust_zones), "application-identity")
      || (var.execution_nodes_enabled && length(var.execution_nodes) > 0)
    )
    error_message = "connectivity_probes_enabled is true and there is nothing to probe from: trust_zones does not declare \"application-identity\" (the API's egress subnet) and no execution node is provisioned. The switch would plan no address and no test; declare the zone or a provisioned node, or leave the probes off."
  }
}

locals {
  # The API's egress subnet is its zone's. Whether the zone exists is read
  # from the declaration, never from the subnet's id: an id is known only
  # after apply, and a key derived from it is a for_each Terraform refuses.
  connectivity_probe_api = var.connectivity_probes_enabled && contains(keys(var.trust_zones), "application-identity")

  connectivity_probe_sources = merge(
    {
      for key, node in module.execution_node : "node-${key}" => {
        subnet  = node.subnet_id
        network = module.network.reflex_network_id
        region  = var.execution_nodes[key].region
      } if var.connectivity_probes_enabled
    },
    !local.connectivity_probe_api ? {} : {
      "api" = {
        subnet  = module.trust_zones.zone_subnets["application-identity"]
        network = module.network.service_network_id
        region  = var.trust_zones["application-identity"].region
      }
    },
  )
}

resource "google_compute_address" "connectivity_probe" {
  for_each = local.connectivity_probe_sources

  project      = var.project_id
  name         = "qip-${var.environment}-probe-${each.key}"
  region       = each.value.region
  subnetwork   = each.value.subnet
  address_type = "INTERNAL"
  description  = "Source address for the ${each.key} connectivity tests (R12-GCP-10060); attached to nothing."

  depends_on = [module.services]
}
