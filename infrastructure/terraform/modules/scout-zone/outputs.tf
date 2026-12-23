output "network_id" {
  value       = google_compute_network.scout.id
  description = "The isolated scout VPC."
}

output "crawler_subnet_id" {
  value       = google_compute_subnetwork.crawler.id
  description = "The crawler fleet subnet; egress only to the policy proxy."
}

output "proxy_subnet_id" {
  value       = google_compute_subnetwork.proxy.id
  description = "The policy proxy subnet; the only subnet attached to Cloud NAT."
}

output "static_egress_ip" {
  value       = google_compute_address.egress_static.address
  description = "The reserved static egress address every fetch presents."
}

output "crawler_service_account" {
  value       = google_service_account.crawler.email
  description = "The static crawler fleet identity."
}

output "egress_proxy_service_account" {
  value       = google_service_account.egress_proxy.email
  description = "The policy proxy identity."
}

output "fetch_audit_bucket" {
  value       = google_storage_bucket.fetch_audit.name
  description = "The bucket receiving the fetch flow audit record."
}

output "fetch_audit_sink" {
  value       = google_logging_project_sink.fetch_audit.name
  description = "The logging sink that writes scout-zone fetch flow records."
}
