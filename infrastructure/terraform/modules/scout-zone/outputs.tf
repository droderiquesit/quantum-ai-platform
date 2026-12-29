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

output "fetch_audit_bucket" {
  value       = google_logging_project_bucket_config.fetch_audit.id
  description = "The Cloud Logging bucket receiving the fetch flow audit record."
}

output "fetch_audit_sink" {
  value       = google_logging_project_sink.fetch_audit.name
  description = "The logging sink that writes scout-zone fetch flow records."
}
