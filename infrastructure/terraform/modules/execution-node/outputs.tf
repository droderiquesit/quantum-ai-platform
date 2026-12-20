output "service_account_email" {
  description = "The node's identity. Federated through the metadata server; no key exists for it and none may be created."
  value       = google_service_account.node.email
}

output "service_account_id" {
  description = "The node identity's account id: configuration, so known at plan where the email is not. The root writes the CA Service grant, the SAN and the broker's admitted peers from it."
  value       = google_service_account.node.account_id
}

output "subnet_id" {
  description = "The node's subnet."
  value       = google_compute_subnetwork.node.id
}

output "node_tag" {
  description = <<-EOT
    The network tag every rule in this module targets and the instance template
    applies.

    Exported so nothing else has to guess it. A firewall rule targeting a tag
    nothing carries is a rule that does nothing, and it does nothing silently.
  EOT

  value = local.node_tag
}

output "instance_group" {
  description = "The managed instance group, for a load balancer or a deployment that needs to name it."
  value       = google_compute_instance_group_manager.node.instance_group
}

output "isolated_cpus" {
  description = <<-EOT
    The `isolcpus` range this node's image must carry, derived from the machine
    shape.

    §41.3 assigns threads to cores 2–15, which needs a sixteen-vCPU machine. On
    an eight-vCPU shape this reads `2-7` and the assignment does not fit: the
    quote engine, the risk gate and the leg coordinator end up sharing cores
    that §41.3 gives each its own. That is a legitimate configuration for a node
    with few venues and it is not the blueprint's core assignment, so the value
    is exported rather than buried — a deployment should be able to see which of
    the two it got.
  EOT

  value = local.isolated_cpus
}

output "shadow_mode" {
  description = <<-EOT
    Whether this node is in shadow mode.

    True means no venue egress rule and no venue-credential binding exist, so
    the node cannot open a venue session. ADR 0020 step 3 closes on "a node
    holding sessions, quoting nothing, matching the pod's decisions", and this
    output is what a report of that state can cite rather than assert.
  EOT

  value = var.shadow_mode
}

output "venue_credential_bound" {
  description = <<-EOT
    Whether the venue credential is readable by this node's identity.

    False unless the environment's ceiling permits live trading *and* the node
    is out of shadow mode *and* a secret was named. Exported so that "the node
    cannot authenticate to a venue" is a value somebody can read in an output
    rather than a claim about a conditional they would have to go and check.
  EOT

  value = local.venue_credential_bound
}

output "running" {
  description = <<-EOT
    Whether this node group starts a machine.

    False means provisioned and not running: every rule, binding and template
    exists and no instance does. Exported because a group of zero is invisible
    in a plan summary that counts resources, and a report saying "the node is
    deployed" would be true of a node measuring nothing.
  EOT

  value = var.node_count > 0
}

# R12-EXEC-5075: the quote limits this module hands to both startup-script
# render sites (node and standby). The rendered script itself is unknown
# at a root plan, because it interpolates addresses only an apply knows, so
# a root harness reads the value here; the module's own quote-limits
# harness proves this value becomes the QIP_VENUE_QUOTE_LIMITS line.
output "venue_quote_limits" {
  description = "The QIP_VENUE_QUOTE_LIMITS value both startup-script render sites receive; empty when the node states none."
  value       = var.venue_quote_limits
}

# R12-MESH-1073: the stable address peers name this node by; null when the
# node fronts nothing.
output "peer_mesh_front_address" {
  description = "The reserved internal address this node holds on nic0 for its peers, or null."
  value       = length(google_compute_address.peer_mesh_front) == 0 ? null : google_compute_address.peer_mesh_front[0].address
}

# Decisions 33.517 and 33.523: the one destination the node's ledger-read egress
# rule admits, as the rule states it, or null while there is no rule. The root's
# plan harness reads it to show the address the ledger module holds is the one
# the node may reach.
output "ledger_read_destination" {
  description = "The /32 the node's ledger-read egress rule admits, or null."
  value       = length(google_compute_firewall.ledger_read_egress) == 0 ? null : one(google_compute_firewall.ledger_read_egress[0].destination_ranges)
}
