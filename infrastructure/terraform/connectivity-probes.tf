# Reserved probe addresses: the source of the node and API connectivity tests
# (R12-GCP-10060, decisions 33.148 to 33.150).
#
# An execution node is a managed instance group whose machine's name is not
# known at plan, and the Cloud Run API is a service the manifests own, so
# neither can be a test's source by instance. Decision 33.150 rules that a
# source is a reserved internal address plus its network instead: one
# `google_compute_address` per path, in the node's subnet and in the API's
# egress subnet (the `application-identity` zone's). The address is a claim
# that "a packet from this subnet" reaches or does not reach somewhere; the
# firewall rules that apply by tag are checked as far as an address can carry
# them, and the machine-sourced paths in main.tf keep naming machines.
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
