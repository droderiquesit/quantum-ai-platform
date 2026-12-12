output "service_account_email" {
  description = "The pipeline's service account. Set as the GitHub variable GCP_DEPLOY_SERVICE_ACCOUNT."
  value       = google_service_account.ci.email
}

output "workload_identity_provider" {
  description = <<-EOT
    The provider resource name the GitHub action authenticates against. Set as
    the GitHub variable GCP_WORKLOAD_IDENTITY_PROVIDER.

    It contains the project *number*, which is why it is an output rather than
    something a workflow can construct from the project id it already knows.
  EOT

  value = google_iam_workload_identity_pool_provider.github.name
}

output "infra_service_account" {
  description = "The infrastructure account infra.yml impersonates. Set as the GitHub variable GCP_INFRA_SERVICE_ACCOUNT."
  value       = google_service_account.infra.email
}

output "deploy_attribute_condition" {
  description = <<-EOT
    The CEL condition the workload identity pool provider is planned with —
    the whole of what decides which GitHub repository may mint a token for this
    project.

    Read off `google_iam_workload_identity_pool_provider.github` rather than
    rebuilt from `var.github_repository`, so that an assertion on it is false
    the moment the variable stops reaching the provider. A condition rebuilt
    from the variable would agree with itself however the provider was
    configured, which is the failure a reviewer cannot see in a diff: a
    hardcoded repository and a threaded one read identically.

    It is a string a person may read and no credential. The repository name is
    public and the condition contains no token, key or account identifier.
  EOT

  value = google_iam_workload_identity_pool_provider.github.attribute_condition
}

output "warehouse_and_feeds_grant" {
  description = <<-EOT
    The binding that gives the infra account the research warehouse and asset
    feed permissions. An output so that what needs those permissions can be
    ordered after it, and so that a read needing one of them is deferred to
    the apply whenever the role itself is about to change: read at plan, it
    would be refused for the permission that same plan was about to add.
  EOT
  value       = google_project_iam_member.infra_warehouse_and_feeds.id

  depends_on = [google_project_iam_custom_role.infra_warehouse_and_feeds]
}

output "plan_service_account" {
  description = "The read-only account plan.yml impersonates when dispatched from the default branch (R12-CICD-9103)."
  value       = google_service_account.plan.email
}

output "agent_actor_terms" {
  description = "The attribute-condition terms that refuse a token whose actor matches an agent actor pattern in scripts/agent-policy.json (ADR 0718 decision 2). Each needs attribute.actor mapped from assertion.actor."
  value       = local.agent_actor_terms
}
