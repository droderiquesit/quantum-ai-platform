output "worker_service_account_email" {
  description = "The identity the Job runs as."
  value       = google_service_account.worker.email
}

output "worker_roles" {
  description = "Every role the worker holds, project-level and bucket-level. The fence of ADR 0102 decision 3: this list is the whole of it."
  value = concat(
    [for m in google_project_iam_member.worker : m.role],
    [
      google_storage_bucket_iam_member.worker_reads.role,
      google_storage_bucket_iam_member.worker_writes.role,
    ],
  )
}

output "worker_bucket_conditions" {
  description = "The IAM condition on each of the worker's bucket bindings, read off the resources. The narrowing of ADR 0102's amendment, item 3."
  value = {
    reads  = google_storage_bucket_iam_member.worker_reads.condition[0].expression
    writes = google_storage_bucket_iam_member.worker_writes.condition[0].expression
  }
}

output "job_egress" {
  description = "Read off the Job: ALL_TRAFFIC means every destination is routed through the fleet VPC, whose firewall admits only Google APIs. Null while there is no Job."
  value       = try(google_cloud_run_v2_job.fleet[0].template[0].template[0].vpc_access[0].egress, null)
}

output "egress_allowed_ranges" {
  description = "The destinations the fleet VPC's allow rule admits."
  value       = google_compute_firewall.allow_google_apis_egress.destination_ranges
}

output "egress_denied_ranges" {
  description = "The destinations the fleet VPC's deny rule refuses: everything the allow rule did not admit first."
  value       = google_compute_firewall.deny_all_egress.destination_ranges
}

output "bucket_name" {
  description = "The fleet bucket."
  value       = google_storage_bucket.fleet.name
}

output "bucket_uniform_access" {
  description = "Read off the bucket, not the variable."
  value       = google_storage_bucket.fleet.uniform_bucket_level_access
}

output "halt_object_uri" {
  description = "Creating this object halts dispatch and every worker's next call. Terraform never creates it."
  value       = "gs://${google_storage_bucket.fleet.name}/HALT"
}

output "job_name" {
  description = "The Cloud Run Job, or null while no image has been given."
  value       = try(google_cloud_run_v2_job.fleet[0].name, null)
}

output "job_parallelism" {
  description = "Read off the Job."
  value       = try(google_cloud_run_v2_job.fleet[0].template[0].parallelism, null)
}

output "job_max_retries" {
  description = "Read off the Job; must be 0."
  value       = try(google_cloud_run_v2_job.fleet[0].template[0].template[0].max_retries, null)
}

output "image_repository" {
  description = "Where the worker image is pushed: <this>/worker."
  value       = "${google_artifact_registry_repository.fleet.location}-docker.pkg.dev/${var.project_id}/${google_artifact_registry_repository.fleet.repository_id}"
}

output "egress_probes" {
  description = "The connectivity tests that probe the fleet's egress after apply, by name: destination address and the result the platform expects (R12-SEC-10013). Read off the test resources, not the locals."
  value = {
    for name, probe in google_network_management_connectivity_test.egress_probe : name => {
      destination = probe.destination[0].ip_address
      port        = probe.destination[0].port
      expect      = probe.labels["expect"]
    }
  }
}

output "model_request_quotas" {
  description = "Per admitted model, the requests per minute the project's quota preference allows. Empty while no model is admitted."
  value       = { for model, preference in google_cloud_quotas_quota_preference.model_requests : model => preference.quota_config[0].preferred_value }
}

output "gateway_roles" {
  description = "Every project role the gateway identity holds, read off the IAM resources. Empty unless gateway_enabled. With it, this list holds roles/aiplatform.user and worker_roles does not (R12-SEC-9078)."
  value       = [for m in google_project_iam_member.gateway : m.role]
}

output "gateway_ingress" {
  description = "The gateway service's ingress setting, read off the service. Null while there is no service."
  value       = try(google_cloud_run_v2_service.gateway[0].ingress, null)
}

output "gateway_min_instances" {
  description = "The gateway service's minimum instance count, read off the service. Null while there is no service."
  value       = try(google_cloud_run_v2_service.gateway[0].template[0].scaling[0].min_instance_count, null)
}

output "gateway_invokers" {
  description = "Who may invoke the gateway service, read off the IAM binding. Empty while there is no service."
  value       = [for m in google_cloud_run_v2_service_iam_member.worker_invokes_gateway : m.member]
}
