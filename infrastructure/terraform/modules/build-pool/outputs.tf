output "worker_pool_id" {
  description = "The pool `deploy.yml` submits to: projects/<project>/locations/<region>/workerPools/qip-<env>-build."
  value       = google_cloudbuild_worker_pool.pool.id
}

output "build_service_account" {
  description = "The identity builds run as. Reads staged source, writes its saved image under out/; no registry write, no secret."
  value       = google_service_account.build.email
}

output "staging_bucket" {
  description = "Where `gcloud builds submit` stages the checkout, and where the pool leaves the saved image."
  value       = google_storage_bucket.staging.name
}

output "peered_network" {
  description = "The network the pool's workers are peered into, as planned."
  value       = google_cloudbuild_worker_pool.pool.network_config[0].peered_network
}

output "docker_hub_remote" {
  description = "The Docker Hub remote repository's name, as a one-element list, or empty while it is not created."
  value       = google_artifact_registry_repository.docker_hub[*].repository_id
}

output "egress_rules" {
  description = "The names of the pool's egress rules (allow, then deny), or empty while restrict_egress is false."
  value = concat(
    google_compute_network_firewall_policy_rule.pool_egress_allow[*].rule_name,
    google_compute_network_firewall_policy_rule.pool_egress_deny[*].rule_name,
  )
}

output "docker_hub_remote_named" {
  description = "The Docker Hub remote repository the pool was told to use, as stated; null while the workers have public addresses."
  value       = var.docker_hub_remote
}
