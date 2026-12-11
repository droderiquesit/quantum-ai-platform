output "zone_identities" {
  description = "The service accounts placed in each zone, as the root declared them — the identities every ledger and fabric grant in this module was made to."
  value       = var.zone_identities
}

output "zone_subnets" {
  description = "Each zone's subnet, keyed by zone."
  value       = { for name, subnet in google_compute_subnetwork.zone : name => subnet.id }
}

output "zone_network_tags" {
  description = <<-EOT
    The network tag every rule in this module targets, keyed by zone.

    `modules/cloudrun` puts a workload's zone tag on its VPC interface and
    `modules/execution-node` puts its own on the instance template. A
    firewall rule targeting a tag nothing carries is a rule that does
    nothing, and it does nothing silently — so this output is the contract
    between the boundary declared here and the workloads it bounds.
  EOT

  value = local.zone_tag
}

output "permitted_paths" {
  description = <<-EOT
    The zone-to-zone paths that exist, as `from->to (mode)`, sorted.

    The whole internal adjacency of the deployment in one list, which is the
    form a review is done on and the form the acceptance suite checks
    against the sanctioned paths in this module.
  EOT

  value = sort([
    for path in values(var.permitted_paths) : "${path.from}->${path.to} (${path.mode})"
  ])
}

output "external_egress_destinations" {
  description = <<-EOT
    Every destination outside the VPC any zone may reach, as
    `zone purpose cidr:port`, sorted.

    The whole external surface of the deployment in one list, which is the
    form an auditor asks for and the form a review can actually be done on.
  EOT

  value = sort([
    for entry in values(var.external_egress) :
    "${entry.zone} ${entry.purpose} ${entry.cidr}:${entry.port}"
  ])
}

output "zones_with_external_egress" {
  description = <<-EOT
    The zones that hold any route out of the VPC at all, sorted.

    Expected to be a short list and to stay one. A zone appearing here that
    was not expected to is the finding; the ports it reaches are detail.
  EOT

  value = sort(local.egress_zones)
}

output "nat_names" {
  description = "The Cloud NAT translating for each zone that declared external egress, keyed by zone. One gateway and one reserved address per zone, so no two zones leave from the same address. Empty when no zone declared external egress and none was created."
  value       = { for zone, nat in google_compute_router_nat.egress : zone => nat.name }
}

output "google_apis_range" {
  description = "The one range every zone's Google-API egress rule admits, as the module was given it. The root's connectivity tests take their intended destination from here, so the path they check is the path the rule opens and not a second copy of the range."
  value       = var.google_apis_range
}

# Who holds a role on the ledger database, by binding key, as planned: the
# zones with a `read` path, and the zones with an `append` path plus the
# ledger's own writer (`writer-<name>`). Published so the root's harness can
# assert who reads the book of record — R12-LEDGER-10041's "no analytics
# workload reads it directly" is a statement about exactly this list.
output "ledger_grants" {
  description = "The ledger database's bindings by key: `read` (databaseReader) and `append` (databaseUser). Both empty where no ledger database is declared."
  value = {
    read   = sort(keys(google_spanner_database_iam_member.ledger_read))
    append = sort(keys(google_spanner_database_iam_member.ledger_append))
  }
}
