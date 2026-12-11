output "custom_modules" {
  description = <<-EOT
    The custom Security Health Analytics detectors this project defines, by
    name, or empty when Security Command Center is off here.
  EOT
  value = var.enable_security_command_center ? {
    binary_authorization_not_enforcing = google_scc_management_project_security_health_analytics_custom_module.binary_authorization[0].name
    cluster_control_plane_is_public    = google_scc_management_project_security_health_analytics_custom_module.private_endpoint[0].name
  } : {}
}

output "still_needs_an_organisation" {
  description = <<-EOT
    What Security Command Center cannot do from a project-scoped configuration,
    reported at plan time rather than discovered when somebody asks why the
    findings list is empty.

    The counterpart of the data module's `enabled_without_an_adapter` and the
    connectivity module's `still_needs_arranging_out_of_band`, and for the same
    reason: a gap an operator reads before applying beats one they infer from a
    console months later.
  EOT

  value = concat(
    [
      "Activation at the organisation, at Premium or Enterprise tier. Nothing in this module evaluates until that is done, and neither this module nor Terraform can check it from a project.",
      "The built-in detectors: Security Health Analytics' own library, Event Threat Detection, Container Threat Detection, VM Threat Detection. All organisation-level services.",
      "The SCC notification service agent. It is created by the organisation's activation, so finding_notifications takes it as an input; the topic, subscription, publisher grant and project notification config are built here behind that input.",
      "Security posture management and org-level mute rules, which apply across projects by definition.",
    ],
    var.enable_security_command_center ? [] : [
      "Everything above, plus: enable_security_command_center is false, so this project defines no detectors at all.",
    ],
    var.finding_notifications != null ? [] : [
      "finding_notifications is null, so no finding leaves Security Command Center for a responder.",
    ],
  )
}

output "findings_subscription" {
  description = "The subscription a responder pulls this project's active findings from, or null when finding_notifications is null."
  value       = var.finding_notifications != null ? google_pubsub_subscription.findings[0].id : null
}

output "findings_topic" {
  description = "The topic this project's active findings are streamed to, by name, or null when finding_notifications is null."
  value       = var.finding_notifications != null ? google_pubsub_topic.findings[0].name : null
}
