# The Security Command Center detectors and mute configs, planned
# (R12-SEC-9132).
#
# The paid SCC tier is an organisation activation and stays declined (decision
# 5 of 2026-10-25), so the module ships switched off in every environment.
# What the repository can assert at no cost is what it declares: the two custom
# detectors and the mute configs plan only when the switch is on, and each
# detector watches the cluster field it is named for. A detector whose
# predicate drifted onto another field would read as protection and fire on
# nothing.
#
# Mocked provider, `command = plan`: no credential, no project, nothing billed.
# Both runs carry one muted finding, so "no mute config plans when off" is not
# vacuously true of an empty map.

mock_provider "google" {}

variables {
  project_id = "scc-plan-harness"
  muted_findings = {
    harness-mute = {
      filter      = "category=\"HARNESS\""
      description = "a mute declared so the off run proves the switch, not an empty map"
    }
  }
}

run "the_two_detectors_plan_only_when_switched_on_and_watch_binary_authorization_and_the_private_endpoint" {
  command = plan

  variables {
    enable_security_command_center = true
  }

  assert {
    condition = (
      length(google_scc_management_project_security_health_analytics_custom_module.binary_authorization) == 1
      && length(google_scc_management_project_security_health_analytics_custom_module.private_endpoint) == 1
      && length(google_scc_v2_project_mute_config.muted) == 1
    )
    error_message = "with the switch on, both detectors and the declared mute config must plan"
  }

  assert {
    condition = alltrue([
      for detector in [
        google_scc_management_project_security_health_analytics_custom_module.binary_authorization[0],
        google_scc_management_project_security_health_analytics_custom_module.private_endpoint[0],
      ] : detector.enablement_state == "ENABLED" && detector.custom_config[0].resource_selector[0].resource_types == tolist(["container.googleapis.com/Cluster"])
    ])
    error_message = "each detector must be ENABLED and select GKE clusters"
  }

  assert {
    condition     = strcontains(google_scc_management_project_security_health_analytics_custom_module.binary_authorization[0].custom_config[0].predicate[0].expression, "resource.binaryAuthorization.evaluationMode")
    error_message = "the Binary Authorization detector must read binaryAuthorization.evaluationMode"
  }

  assert {
    condition     = strcontains(google_scc_management_project_security_health_analytics_custom_module.private_endpoint[0].custom_config[0].predicate[0].expression, "resource.privateClusterConfig.enablePrivateEndpoint")
    error_message = "the private-endpoint detector must read privateClusterConfig.enablePrivateEndpoint"
  }
}

run "with_the_switch_off_no_detector_and_no_mute_config_plans" {
  command = plan

  variables {
    enable_security_command_center = false
  }

  assert {
    condition = (
      length(google_scc_management_project_security_health_analytics_custom_module.binary_authorization) == 0
      && length(google_scc_management_project_security_health_analytics_custom_module.private_endpoint) == 0
      && length(google_scc_v2_project_mute_config.muted) == 0
    )
    error_message = "with the switch off, nothing billable may plan, including a declared mute"
  }
}

# The refusal half. A mute is a decision to stop looking at a class of
# finding, and its type decides whether it ever expires: anything but STATIC
# or DYNAMIC is refused at plan rather than handed to the API to interpret.
run "a_mute_config_of_an_unknown_type_is_refused" {
  command = plan

  variables {
    enable_security_command_center = true
    muted_findings = {
      harness-mute = {
        filter      = "category=\"HARNESS\""
        description = "a mute whose type is neither STATIC nor DYNAMIC"
        type        = "FOREVER"
      }
    }
  }

  expect_failures = [var.muted_findings]
}

# --- Findings carried out (R12-SEC-9132's response integration) --------------

run "findings_stream_to_a_topic_only_the_scc_agent_may_publish_to" {
  command = plan

  variables {
    enable_security_command_center = true
    key_ring_id                    = "projects/scc-plan-harness/locations/us-east4/keyRings/harness"
    project_number                 = "123456789012"
    finding_notifications = {
      service_agent = "serviceAccount:service-org-111122223333@gcp-sa-scc-notification.iam.gserviceaccount.com"
    }
  }

  assert {
    condition = (
      length(google_pubsub_topic.findings) == 1
      && length(google_kms_crypto_key.findings) == 1
      && length(google_pubsub_topic_iam_member.findings_publisher) == 1
      && length(google_scc_v2_project_notification_config.findings) == 1
    )
    error_message = "With notifications on, the topic, its key, the publisher grant and the notification config must all plan."
  }

  assert {
    condition = (
      google_pubsub_topic_iam_member.findings_publisher[0].member == "serviceAccount:service-org-111122223333@gcp-sa-scc-notification.iam.gserviceaccount.com"
      && google_pubsub_topic_iam_member.findings_publisher[0].role == "roles/pubsub.publisher"
      && google_pubsub_topic_iam_member.findings_publisher[0].topic == "qip-scc-findings"
    )
    error_message = "Publisher on the findings topic is granted to someone other than the SCC agent, as another role, or on another topic."
  }

  # Every active finding not deliberately muted, and nothing narrower: a
  # filter on one category would carry the findings somebody thought of.
  assert {
    condition     = google_scc_v2_project_notification_config.findings[0].streaming_config[0].filter == "state=\"ACTIVE\" AND mute!=\"MUTED\"" && google_scc_v2_project_notification_config.findings[0].project == "scc-plan-harness" && google_scc_v2_project_notification_config.findings[0].location == "global"
    error_message = "The notification config does not stream every active, unmuted finding of this project."
  }

  # The config names its topic through the publisher grant, so Terraform
  # cannot create it before the agent may publish. Naming the topic
  # resource directly would drop that ordering, and the topic's id is not
  # known at plan, so this assertion would not evaluate.
  assert {
    condition     = google_scc_v2_project_notification_config.findings[0].pubsub_topic == "projects/scc-plan-harness/topics/qip-scc-findings"
    error_message = "The notification config does not name its topic through the publisher grant."
  }

  assert {
    condition     = google_pubsub_topic.findings[0].message_retention_duration == "604800s"
    error_message = "Findings are retained for other than a week."
  }

  # SEC-046: the topic is encrypted under its own key, and Pub/Sub's agent,
  # named by this project's number, holds the encrypter role on it.
  assert {
    condition = (
      google_kms_crypto_key.findings[0].key_ring == "projects/scc-plan-harness/locations/us-east4/keyRings/harness"
      && google_kms_crypto_key_iam_member.findings_pubsub_agent[0].member == "serviceAccount:service-123456789012@gcp-sa-pubsub.iam.gserviceaccount.com"
      && google_kms_crypto_key_iam_member.findings_pubsub_agent[0].role == "roles/cloudkms.cryptoKeyEncrypterDecrypter"
    )
    error_message = "The findings topic's key is not on the environment's ring, or Pub/Sub's agent cannot encrypt with it."
  }

  assert {
    condition     = !contains(output.still_needs_an_organisation, "finding_notifications is null, so no finding leaves Security Command Center for a responder.")
    error_message = "The output still says findings do not leave SCC while they do."
  }
}

run "with_notifications_null_no_topic_and_no_config_plans_and_the_gap_is_said" {
  command = plan

  variables {
    enable_security_command_center = true
  }

  assert {
    condition     = length(google_pubsub_topic.findings) == 0 && length(google_kms_crypto_key.findings) == 0 && length(google_pubsub_topic_iam_member.findings_publisher) == 0 && length(google_scc_v2_project_notification_config.findings) == 0
    error_message = "A findings path planned with finding_notifications null."
  }

  assert {
    condition     = contains(output.still_needs_an_organisation, "finding_notifications is null, so no finding leaves Security Command Center for a responder.")
    error_message = "With no findings path, the output does not say so."
  }
}

run "notifications_for_an_scc_that_is_off_are_refused" {
  command = plan

  variables {
    enable_security_command_center = false
    key_ring_id                    = "projects/scc-plan-harness/locations/us-east4/keyRings/harness"
    project_number                 = "123456789012"
    finding_notifications = {
      service_agent = "serviceAccount:service-org-111122223333@gcp-sa-scc-notification.iam.gserviceaccount.com"
    }
  }

  expect_failures = [var.finding_notifications]
}

run "a_findings_publisher_other_than_the_scc_agent_is_refused" {
  command = plan

  variables {
    enable_security_command_center = true
    key_ring_id                    = "projects/scc-plan-harness/locations/us-east4/keyRings/harness"
    project_number                 = "123456789012"
    finding_notifications = {
      service_agent = "serviceAccount:qip-ci-dev@scc-plan-harness.iam.gserviceaccount.com"
    }
  }

  expect_failures = [var.finding_notifications]
}

run "notifications_without_a_customer_managed_key_are_refused" {
  command = plan

  variables {
    enable_security_command_center = true
    finding_notifications = {
      service_agent = "serviceAccount:service-org-111122223333@gcp-sa-scc-notification.iam.gserviceaccount.com"
    }
  }

  expect_failures = [var.finding_notifications]
}

# Decision 33.301: the dev hunk carries `service-org-ORG_NUMBER` until the
# release step substitutes the foundation's org_id. The placeholder must be
# refused, so a release that forgets the substitution plans nothing.
run "a_placeholder_service_agent_is_refused" {
  command = plan

  variables {
    enable_security_command_center = true
    key_ring_id                    = "projects/scc-plan-harness/locations/us-east4/keyRings/harness"
    project_number                 = "123456789012"
    finding_notifications = {
      service_agent = "serviceAccount:service-org-ORG_NUMBER@gcp-sa-scc-notification.iam.gserviceaccount.com"
    }
  }

  expect_failures = [var.finding_notifications]
}
