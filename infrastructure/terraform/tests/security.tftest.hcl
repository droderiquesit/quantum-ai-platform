# W4.6: §15's security services (R12 SEC-9123, 9128, 9129, 9134) and
# mandatory MFA, planned.
#
# Every control is off unless an environment names it; each admits a sound
# configuration and refuses the hollow one. Mocked providers and
# `command = plan`: no credential, no project, nothing created. The module
# overrides are the ones every root harness here carries.

mock_provider "google" {}
mock_provider "google-beta" {}

override_module {
  target = module.ai
  outputs = {
    training_bucket         = "harness-training"
    metadata_store_id       = "projects/security-plan-harness/locations/us-east4/metadataStores/harness"
    serving_endpoint_id     = null
    reachable_by_this_build = false
  }
}

override_module {
  target = module.evidence
  outputs = {
    bucket_name       = "harness-evidence"
    bucket_url        = "gs://harness-evidence"
    encryption_key_id = "projects/security-plan-harness/locations/us-east4/keyRings/harness/cryptoKeys/evidence"
  }
}

override_module {
  target = module.registry
  outputs = {
    repository_id   = "projects/security-plan-harness/locations/us-east4/repositories/harness"
    repository_name = "harness"
    image_prefix    = "us-east4-docker.pkg.dev/security-plan-harness/harness"
  }
}

variables {
  project_id        = "security-plan-harness"
  project_number    = 123456789012
  environment       = "dev"
  owner             = "platform"
  github_repository = "example/example"

  trust_zones = {
    "application-identity" = { region = "us-east4", subnet_cidr = "10.0.32.0/24" }
    "cognition"            = { region = "us-east4", subnet_cidr = "10.0.33.0/24" }
    "intelligence"         = { region = "us-east4", subnet_cidr = "10.0.34.0/24" }
    "management"           = { region = "us-east4", subnet_cidr = "10.0.35.0/24" }
  }
}

run "every_security_service_is_off_unless_named" {
  command = plan

  assert {
    condition = (
      length(google_privileged_access_manager_entitlement.this) == 0
      && length(google_privateca_ca_pool.internal) == 0
      && length(google_privateca_certificate_template.workload) == 0
      && length(google_access_context_manager_service_perimeter.data) == 0
      && length(google_data_loss_prevention_discovery_config.lake) == 0
      && length(google_project_service.security) == 0
    )
    error_message = "A security service, or its API, was planned with none named."
  }
}

# --- the admitting halves ----------------------------------------------------

run "every_security_service_plans_when_named_soundly" {
  command = plan

  variables {
    pam_entitlements = {
      break-glass = {
        roles      = ["roles/run.admin"]
        requesters = ["group:qip-operators@example.com"]
        approvers  = ["group:qip-approvers@example.com"]
      }
    }
    certificate_authority = {
      location     = "us-east4"
      organization = "Algorik"
    }
    vpc_service_controls = {
      access_policy      = "123456"
      ingress_identities = ["serviceAccount:qip-ci-dev@security-plan-harness.iam.gserviceaccount.com", "serviceAccount:qip-infra-dev@security-plan-harness.iam.gserviceaccount.com"]
    }
    sensitive_data_protection = {}
  }

  # Discovery is scoped to the lake bucket and the analytics dataset by name
  # (decision 33.262), so it plans only where both exist. They are given here
  # as modules/data publishes them; a mocked provider cannot plan the stores'
  # IAM, whose keys are account emails known only at apply.
  override_module {
    target = module.data
    outputs = {
      archive_bucket      = "qip-dev-event-archive"
      bigquery_dataset_id = "qip_dev_research"
    }
  }

  assert {
    condition     = length(google_privileged_access_manager_entitlement.this) == 1
    error_message = "A named entitlement was not planned."
  }

  assert {
    condition     = google_privileged_access_manager_entitlement.this["break-glass"].approval_workflow[0].manual_approvals[0].steps[0].approvals_needed == 1
    error_message = "The entitlement does not require an approval."
  }

  assert {
    condition     = google_privateca_ca_pool.internal[0].issuance_policy[0].baseline_values[0].ca_options[0].is_ca == false
    error_message = "The pool may issue a CA certificate; a leaked workload key would then mint identities."
  }

  # ADR 0112 §2: hours, not months — a day by default, at the pool and at
  # the template alike.
  assert {
    condition = (
      google_privateca_ca_pool.internal[0].issuance_policy[0].maximum_lifetime == "86400s"
      && google_privateca_certificate_template.workload[0].maximum_lifetime == "86400s"
    )
    error_message = "The pool or the workload template issues leaves for longer than a day."
  }

  # The template: no subject from the requester, exactly one service-account
  # shaped DNS SAN, never a CA.
  assert {
    condition = (
      google_privateca_certificate_template.workload[0].identity_constraints[0].allow_subject_passthrough == false
      && google_privateca_certificate_template.workload[0].identity_constraints[0].allow_subject_alt_names_passthrough == true
      && google_privateca_certificate_template.workload[0].identity_constraints[0].cel_expression[0].expression == "subject_alt_names.size() == 1 && subject_alt_names.all(san, san.type == DNS && san.value.endsWith('.iam.gserviceaccount.com'))"
      && google_privateca_certificate_template.workload[0].predefined_values[0].ca_options[0].is_ca == false
    )
    error_message = "The workload template does not confine a certificate to one SAN shaped as a service account, or may issue a CA."
  }

  # No machine is declared here, so nobody may request a certificate at all.
  assert {
    condition     = length(google_privateca_ca_pool_iam_member.requesters) == 0
    error_message = "A certificate requester was granted with no broker, ledger or node declared."
  }

  assert {
    condition     = google_access_context_manager_service_perimeter.data[0].use_explicit_dry_run_spec == false && length(google_access_context_manager_service_perimeter.data[0].status) == 1
    error_message = "The perimeter is not enforced by default; a dry-run perimeter blocks nothing."
  }

  assert {
    condition     = contains(google_access_context_manager_service_perimeter.data[0].status[0].restricted_services, "spanner.googleapis.com")
    error_message = "The perimeter does not restrict the ledger's database."
  }

  assert {
    condition     = google_data_loss_prevention_discovery_config.lake[0].status == "RUNNING"
    error_message = "Discovery is planned and not running."
  }

  assert {
    condition     = length(google_project_service.security) == 4
    error_message = "The four APIs were not enabled with their four controls."
  }

  # And MFA, which W4.6 makes mandatory, is mandatory by default.
  assert {
    condition     = var.identity_mfa_state == "MANDATORY"
    error_message = "MFA is not mandatory by default."
  }
}

# --- the refusing halves -----------------------------------------------------

run "an_entitlement_nobody_approves_is_refused" {
  command = plan

  variables {
    pam_entitlements = {
      unapproved = {
        roles      = ["roles/run.admin"]
        requesters = ["group:qip-operators@example.com"]
        approvers  = []
      }
    }
  }

  expect_failures = [var.pam_entitlements]
}

run "self_approval_is_refused" {
  command = plan

  variables {
    pam_entitlements = {
      self = {
        roles      = ["roles/run.admin"]
        requesters = ["user:operator@example.com"]
        approvers  = ["user:operator@example.com"]
      }
    }
  }

  expect_failures = [var.pam_entitlements]
}

run "an_elevation_longer_than_eight_hours_is_refused" {
  command = plan

  variables {
    pam_entitlements = {
      long = {
        roles                = ["roles/run.admin"]
        requesters           = ["group:qip-operators@example.com"]
        approvers            = ["group:qip-approvers@example.com"]
        max_request_duration = "86400s"
      }
    }
  }

  expect_failures = [var.pam_entitlements]
}

run "a_basic_role_entitlement_is_refused" {
  command = plan

  variables {
    pam_entitlements = {
      owner = {
        roles      = ["roles/owner"]
        requesters = ["group:qip-operators@example.com"]
        approvers  = ["group:qip-approvers@example.com"]
      }
    }
  }

  expect_failures = [var.pam_entitlements]
}

run "a_perimeter_restricting_nothing_is_refused" {
  command = plan

  variables {
    vpc_service_controls = {
      access_policy       = "123456"
      restricted_services = []
    }
  }

  expect_failures = [var.vpc_service_controls]
}

run "perimeter_ingress_for_a_person_is_refused" {
  command = plan

  variables {
    vpc_service_controls = {
      access_policy      = "123456"
      ingress_identities = ["user:someone@example.com"]
    }
  }

  expect_failures = [var.vpc_service_controls]
}

# R12-SEC-10055: Artifact Registry joins the perimeter only with the
# promotion path beside it. The later environments' readers are admitted by
# identity, to this project, for the registry's read permissions and nothing
# else — in the dry-run spec as well as the enforced status, because the
# first apply is a dry run and a rule missing there would log every
# promotion as a violation the review then has to explain away.
run "a_restricted_registry_admits_exactly_the_promotion_readers_to_read_it" {
  command = plan

  variables {
    registry_promotion_readers = [
      "serviceAccount:qip-ci-stage@later-harness.iam.gserviceaccount.com",
      "serviceAccount:service-210987654321@serverless-robot-prod.iam.gserviceaccount.com",
    ]
    vpc_service_controls = {
      access_policy       = "123456"
      enforced            = false
      ingress_identities  = ["serviceAccount:qip-ci-dev@security-plan-harness.iam.gserviceaccount.com", "serviceAccount:qip-infra-dev@security-plan-harness.iam.gserviceaccount.com"]
      restricted_services = ["artifactregistry.googleapis.com", "spanner.googleapis.com"]
    }
  }

  # Premise: the registry is restricted and the plan is the dry run.
  assert {
    condition     = contains(google_access_context_manager_service_perimeter.data[0].spec[0].restricted_services, "artifactregistry.googleapis.com") && length(google_access_context_manager_service_perimeter.data[0].status) == 0
    error_message = "Premise: the registry is not restricted in a dry-run spec."
  }

  assert {
    condition     = length(google_access_context_manager_service_perimeter.data[0].spec[0].ingress_policies) == 2
    error_message = "A restricted registry has no promotion rule beside the pipeline's ingress in the dry-run spec, so every promotion is a violation."
  }

  assert {
    condition = (
      toset(google_access_context_manager_service_perimeter.data[0].spec[0].ingress_policies[1].ingress_from[0].identities) == toset([
        "serviceAccount:qip-ci-stage@later-harness.iam.gserviceaccount.com",
        "serviceAccount:service-210987654321@serverless-robot-prod.iam.gserviceaccount.com",
      ])
    )
    error_message = "The promotion rule admits someone other than the promotion readers."
  }

  assert {
    condition     = toset(google_access_context_manager_service_perimeter.data[0].spec[0].ingress_policies[1].ingress_to[0].resources) == toset(["projects/123456789012"])
    error_message = "The promotion rule reaches beyond this project."
  }

  assert {
    condition     = google_access_context_manager_service_perimeter.data[0].spec[0].ingress_policies[1].ingress_to[0].operations[0].service_name == "artifactregistry.googleapis.com"
    error_message = "The promotion rule opens a service other than the registry."
  }

  assert {
    condition = (
      toset([for selector in google_access_context_manager_service_perimeter.data[0].spec[0].ingress_policies[1].ingress_to[0].operations[0].method_selectors : selector.permission]) == toset([
        "artifactregistry.repositories.downloadArtifacts",
        "artifactregistry.repositories.get",
        "artifactregistry.tags.list",
        "artifactregistry.versions.get",
      ])
    )
    error_message = "The promotion rule grants something other than the registry's read permissions."
  }

  # With readers named, there is no gap to state.
  assert {
    condition     = output.registry_promotion_gap == null
    error_message = "The plan states a promotion gap although promotion readers are named."
  }
}

# A dry run is what the seven-day violation review reads. It must hold the
# same ingress the enforced status will, or the pipeline's own calls are
# logged as violations that enforcement would allow.
run "the_dry_run_carries_the_pipelines_ingress_as_enforcement_will" {
  command = plan

  variables {
    vpc_service_controls = {
      access_policy      = "123456"
      enforced           = false
      ingress_identities = ["serviceAccount:qip-ci-dev@security-plan-harness.iam.gserviceaccount.com", "serviceAccount:qip-infra-dev@security-plan-harness.iam.gserviceaccount.com"]
    }
  }

  assert {
    condition     = length(google_access_context_manager_service_perimeter.data[0].status) == 0
    error_message = "Premise: this plan is the dry run."
  }

  assert {
    condition = anytrue([
      for policy in google_access_context_manager_service_perimeter.data[0].spec[0].ingress_policies :
      toset(policy.ingress_from[0].identities) == toset(["serviceAccount:qip-ci-dev@security-plan-harness.iam.gserviceaccount.com", "serviceAccount:qip-infra-dev@security-plan-harness.iam.gserviceaccount.com"])
    ])
    error_message = "The dry-run spec lacks the pipeline's ingress, so the review would read the pipeline's own calls as violations."
  }
}

run "an_enforced_restricted_registry_carries_the_same_promotion_rule" {
  command = plan

  variables {
    registry_promotion_readers = ["serviceAccount:qip-ci-stage@later-harness.iam.gserviceaccount.com"]
    vpc_service_controls = {
      access_policy       = "123456"
      ingress_identities  = ["serviceAccount:qip-ci-dev@security-plan-harness.iam.gserviceaccount.com", "serviceAccount:qip-infra-dev@security-plan-harness.iam.gserviceaccount.com"]
      restricted_services = ["artifactregistry.googleapis.com"]
    }
  }

  assert {
    condition     = length(google_access_context_manager_service_perimeter.data[0].status[0].ingress_policies) == 2
    error_message = "The enforced perimeter lacks either the pipeline's ingress or the promotion rule."
  }

  assert {
    condition = anytrue([
      for policy in google_access_context_manager_service_perimeter.data[0].status[0].ingress_policies :
      toset(policy.ingress_from[0].identities) == toset(["serviceAccount:qip-ci-stage@later-harness.iam.gserviceaccount.com"]) && policy.ingress_to[0].operations[0].service_name == "artifactregistry.googleapis.com" && toset(policy.ingress_to[0].resources) == toset(["projects/123456789012"])
    ])
    error_message = "The enforced perimeter has no rule admitting the promotion reader to this project's registry alone."
  }
}

# The rule exists only where the registry is restricted: readers named in an
# environment whose perimeter leaves the registry outside get no ingress at
# all, so the rule is never a door into the services that are restricted.
run "promotion_readers_gain_nothing_while_the_registry_is_outside_the_perimeter" {
  command = plan

  variables {
    registry_promotion_readers = ["serviceAccount:qip-ci-stage@later-harness.iam.gserviceaccount.com"]
    vpc_service_controls = {
      access_policy      = "123456"
      enforced           = false
      ingress_identities = ["serviceAccount:qip-ci-dev@security-plan-harness.iam.gserviceaccount.com", "serviceAccount:qip-infra-dev@security-plan-harness.iam.gserviceaccount.com"]
    }
  }

  assert {
    condition     = !contains(google_access_context_manager_service_perimeter.data[0].spec[0].restricted_services, "artifactregistry.googleapis.com")
    error_message = "Premise: the default list now restricts the registry, so this run proves nothing."
  }

  assert {
    condition     = length(google_access_context_manager_service_perimeter.data[0].spec[0].ingress_policies) == 1 && toset(google_access_context_manager_service_perimeter.data[0].spec[0].ingress_policies[0].ingress_from[0].identities) == toset(["serviceAccount:qip-ci-dev@security-plan-harness.iam.gserviceaccount.com", "serviceAccount:qip-infra-dev@security-plan-harness.iam.gserviceaccount.com"])
    error_message = "Promotion readers were admitted into a perimeter that does not restrict the registry."
  }
}

# Requesters are derived, never listed: a listed one would be an
# unconditioned grant able to request any name.
run "a_listed_certificate_requester_is_refused" {
  command = plan

  variables {
    certificate_authority = {
      location     = "us-east4"
      organization = "Algorik"
      requesters   = ["serviceAccount:qip-dev-fabricd@security-plan-harness.iam.gserviceaccount.com"]
    }
  }

  expect_failures = [var.certificate_authority]
}

run "a_workload_certificate_living_longer_than_a_day_is_refused" {
  command = plan

  variables {
    certificate_authority = {
      location                       = "us-east4"
      organization                   = "Algorik"
      max_certificate_lifetime_hours = 720
    }
  }

  expect_failures = [var.certificate_authority]
}

# The bound itself, not just a value far beyond it: 720 hours is refused by a
# limit of 24 and by a limit of 25 alike, so the run above would pass a
# validation one hour too wide. 24 is admitted by the default in
# every_security_service_plans_when_named_soundly; this pins the hour above it.
run "a_workload_certificate_living_one_hour_over_a_day_is_refused" {
  command = plan

  variables {
    certificate_authority = {
      location                       = "us-east4"
      organization                   = "Algorik"
      max_certificate_lifetime_hours = 25
    }
  }

  expect_failures = [var.certificate_authority]
}

# What the pool admits and what the template issues. A pool that accepted RSA
# 1024 or a template that dropped client authentication still planned under
# every run above, because none of them read these fields (lane B13's reader).
run "the_pool_admits_only_strong_keys_and_the_template_issues_mutual_tls_leaves" {
  command = plan

  variables {
    certificate_authority = {
      location     = "us-east4"
      organization = "Algorik"
    }
  }

  assert {
    condition = (
      length(google_privateca_ca_pool.internal[0].issuance_policy[0].allowed_key_types) == 2
      && google_privateca_ca_pool.internal[0].issuance_policy[0].allowed_key_types[0].elliptic_curve[0].signature_algorithm == "ECDSA_P256"
      && google_privateca_ca_pool.internal[0].issuance_policy[0].allowed_key_types[1].rsa[0].min_modulus_size == "3072"
    )
    error_message = "The pool's admitted key types are not exactly ECDSA P-256 and RSA of at least 3072 bits."
  }

  assert {
    condition = (
      google_privateca_certificate_template.workload[0].predefined_values[0].key_usage[0].base_key_usage[0].digital_signature == true
      && google_privateca_certificate_template.workload[0].predefined_values[0].key_usage[0].extended_key_usage[0].server_auth == true
      && google_privateca_certificate_template.workload[0].predefined_values[0].key_usage[0].extended_key_usage[0].client_auth == true
    )
    error_message = "The workload template does not issue digital-signature leaves for both server and client authentication, which mutual TLS needs."
  }
}

# R12-SEC-9128, the controls a reader found unasserted (wave 1204 lane B13
# readers, second pass): revocation, the tier that carries it, the key usage a
# TLS leaf needs, and the root itself. Each assert names one property so a
# mutation of any one fails exactly one line.
run "the_pool_publishes_revocation_and_the_root_signs_only_leaves" {
  command = plan

  variables {
    certificate_authority = {
      location     = "us-east4"
      organization = "Algorik"
    }
  }

  # ENTERPRISE is the tier that tracks issued certificates and can revoke
  # them; DEVOPS issues untracked, unrevocable certificates, and a workload
  # key that leaks would then stay trusted until its leaf expires.
  assert {
    condition     = google_privateca_ca_pool.internal[0].tier == "ENTERPRISE"
    error_message = "The pool is not ENTERPRISE tier, so an issued workload certificate cannot be revoked."
  }

  # A peer can check a leaf only against a CA certificate and a revocation
  # list it can fetch; a pool that publishes neither leaves revocation
  # unreachable to the peers that must enforce it.
  assert {
    condition     = google_privateca_ca_pool.internal[0].publishing_options[0].publish_crl == true
    error_message = "The pool does not publish a CRL, so a revoked workload certificate is still accepted by its peers."
  }

  assert {
    condition     = google_privateca_ca_pool.internal[0].publishing_options[0].publish_ca_cert == true
    error_message = "The pool does not publish its CA certificate, so a peer has no published root to verify a leaf against."
  }

  # The pool's baseline: what any certificate issued from it carries even
  # outside the template.
  assert {
    condition = (
      google_privateca_ca_pool.internal[0].issuance_policy[0].baseline_values[0].key_usage[0].base_key_usage[0].digital_signature == true
      && google_privateca_ca_pool.internal[0].issuance_policy[0].baseline_values[0].key_usage[0].base_key_usage[0].key_encipherment == true
    )
    error_message = "The pool's baseline key usage is not digital signature and key encipherment."
  }

  assert {
    condition = (
      google_privateca_ca_pool.internal[0].issuance_policy[0].baseline_values[0].key_usage[0].extended_key_usage[0].server_auth == true
      && google_privateca_ca_pool.internal[0].issuance_policy[0].baseline_values[0].key_usage[0].extended_key_usage[0].client_auth == true
    )
    error_message = "The pool's baseline does not admit both server and client authentication, which mutual TLS needs."
  }

  # An RSA leaf carries its TLS key exchange by key encipherment; a template
  # without it issues RSA certificates a TLS 1.2 RSA key exchange refuses.
  assert {
    condition     = google_privateca_certificate_template.workload[0].predefined_values[0].key_usage[0].base_key_usage[0].key_encipherment == true
    error_message = "The workload template does not set key encipherment."
  }

  # The root: self-signed in this pool, an EC P-256 key, a CA that may sign
  # leaves and revocation lists and nothing below it.
  assert {
    condition     = google_privateca_certificate_authority.internal[0].type == "SELF_SIGNED"
    error_message = "The root is not self-signed inside the pool."
  }

  assert {
    condition     = google_privateca_certificate_authority.internal[0].key_spec[0].algorithm == "EC_P256_SHA256"
    error_message = "The root's key is not EC P-256 with SHA-256."
  }

  assert {
    condition = (
      google_privateca_certificate_authority.internal[0].config[0].x509_config[0].ca_options[0].is_ca == true
      && google_privateca_certificate_authority.internal[0].config[0].x509_config[0].ca_options[0].max_issuer_path_length == 0
    )
    error_message = "The root may sign a subordinate CA; with a path length above zero a leaked intermediate could mint identities."
  }

  assert {
    condition = (
      google_privateca_certificate_authority.internal[0].config[0].x509_config[0].key_usage[0].base_key_usage[0].cert_sign == true
      && google_privateca_certificate_authority.internal[0].config[0].x509_config[0].key_usage[0].base_key_usage[0].crl_sign == true
    )
    error_message = "The root cannot sign certificates and revocation lists both."
  }

  # Deleting the root with live certificates is refused, and the grace
  # period is kept, so a mistaken destroy is recoverable.
  assert {
    condition = (
      google_privateca_certificate_authority.internal[0].ignore_active_certificates_on_deletion == false
      && google_privateca_certificate_authority.internal[0].skip_grace_period == false
    )
    error_message = "The root may be deleted with live certificates or without its grace period."
  }
}

run "a_workload_certificate_lifetime_of_zero_hours_is_refused" {
  command = plan

  variables {
    certificate_authority = {
      location                       = "us-east4"
      organization                   = "Algorik"
      max_certificate_lifetime_hours = 0
    }
  }

  expect_failures = [var.certificate_authority]
}

run "a_workload_certificate_lifetime_of_a_fraction_of_an_hour_is_refused" {
  command = plan

  variables {
    certificate_authority = {
      location                       = "us-east4"
      organization                   = "Algorik"
      max_certificate_lifetime_hours = 1.5
    }
  }

  expect_failures = [var.certificate_authority]
}

run "a_workload_certificate_lifetime_of_hours_is_admitted" {
  command = plan

  variables {
    certificate_authority = {
      location                       = "us-east4"
      organization                   = "Algorik"
      max_certificate_lifetime_hours = 8
    }
  }

  assert {
    condition     = google_privateca_ca_pool.internal[0].issuance_policy[0].maximum_lifetime == "28800s" && google_privateca_certificate_template.workload[0].maximum_lifetime == "28800s"
    error_message = "An eight-hour lifetime did not reach the pool and the template."
  }
}

run "a_discovery_scan_for_nothing_is_refused" {
  command = plan

  variables {
    sensitive_data_protection = {
      info_types = []
    }
  }

  expect_failures = [var.sensitive_data_protection]
}

run "optional_mfa_is_refused_at_the_root" {
  command = plan

  variables {
    identity_mfa_state = "ENABLED"
  }

  expect_failures = [var.identity_mfa_state]
}

# R12-GOV-10005: the asset change feed plans both content types, each
# publishing to the change topic. The feed lived in audit-logs.tf unasserted;
# a content type dropped from its map would stop half the changes being
# published and no plan would have said so.
run "the_asset_change_feed_plans_resource_and_iam_policy_changes_to_the_change_topic" {
  command = plan

  assert {
    condition     = toset([for feed in values(google_cloud_asset_project_feed.changes) : feed.content_type]) == toset(["RESOURCE", "IAM_POLICY"])
    error_message = "the asset change feed must plan exactly a RESOURCE and an IAM_POLICY feed"
  }

  # The topic's id is computed and unknown at plan, so the feed-to-topic
  # link is held on the configuration by qip-acceptance's
  # infrastructure::every_asset_change_feed_publishes_to_the_change_topic.
  assert {
    condition     = google_pubsub_topic.asset_changes.name == "qip-dev-asset-changes"
    error_message = "the asset change topic must plan under its environment's name"
  }
}

# R12-SEC-9134, decision 33.262: discovery profiles the lake bucket and the
# analytics dataset, monthly, and nothing else. The catch-alls remain only as
# disabled targets, last. Mutations each of these runs names: restore
# `others {}` / `other_tables {}` without `disabled {}`; drop the monthly
# cadence; widen a named filter to a pattern.
run "discovery_profiles_the_lake_and_the_analytics_dataset_monthly_and_nothing_else" {
  command = plan

  variables {
    sensitive_data_protection = {}
  }

  override_module {
    target = module.data
    outputs = {
      archive_bucket      = "qip-dev-event-archive"
      bigquery_dataset_id = "qip_dev_research"
    }
  }

  assert {
    condition     = length(google_data_loss_prevention_discovery_config.lake) == 1 && length(google_data_loss_prevention_discovery_config.lake[0].targets) == 4
    error_message = "Premise: discovery was not planned with its four targets, so the assertions below read nothing."
  }

  assert {
    condition = (
      google_data_loss_prevention_discovery_config.lake[0].targets[2].cloud_storage_target[0].filter[0].cloud_storage_resource_reference[0].bucket_name == "qip-dev-event-archive"
      && google_data_loss_prevention_discovery_config.lake[0].targets[2].cloud_storage_target[0].filter[0].cloud_storage_resource_reference[0].project_id == "security-plan-harness"
      && length(google_data_loss_prevention_discovery_config.lake[0].targets[2].cloud_storage_target[0].disabled) == 0
    )
    error_message = "The lake bucket is not the one bucket discovery profiles."
  }

  assert {
    condition = (
      google_data_loss_prevention_discovery_config.lake[0].targets[2].cloud_storage_target[0].generation_cadence[0].refresh_frequency == "UPDATE_FREQUENCY_MONTHLY"
      && google_data_loss_prevention_discovery_config.lake[0].targets[2].cloud_storage_target[0].generation_cadence[0].inspect_template_modified_cadence[0].frequency == "UPDATE_FREQUENCY_MONTHLY"
    )
    error_message = "The lake is not refreshed monthly; an unbounded cadence is an unbounded bill."
  }

  assert {
    condition = (
      google_data_loss_prevention_discovery_config.lake[0].targets[0].big_query_target[0].filter[0].tables[0].include_regexes[0].patterns[0].dataset_id_regex == "^qip_dev_research$"
      && google_data_loss_prevention_discovery_config.lake[0].targets[0].big_query_target[0].filter[0].tables[0].include_regexes[0].patterns[0].project_id_regex == "^security-plan-harness$"
      && google_data_loss_prevention_discovery_config.lake[0].targets[0].big_query_target[0].cadence[0].table_modified_cadence[0].frequency == "UPDATE_FREQUENCY_MONTHLY"
      && google_data_loss_prevention_discovery_config.lake[0].targets[0].big_query_target[0].cadence[0].schema_modified_cadence[0].frequency == "UPDATE_FREQUENCY_MONTHLY"
      && length(google_data_loss_prevention_discovery_config.lake[0].targets[0].big_query_target[0].disabled) == 0
    )
    error_message = "The analytics dataset is not the one dataset discovery profiles monthly."
  }

  assert {
    condition = (
      length(google_data_loss_prevention_discovery_config.lake[0].targets[1].big_query_target[0].filter[0].other_tables) == 1
      && length(google_data_loss_prevention_discovery_config.lake[0].targets[1].big_query_target[0].disabled) == 1
      && length(google_data_loss_prevention_discovery_config.lake[0].targets[3].cloud_storage_target[0].filter[0].others) == 1
      && length(google_data_loss_prevention_discovery_config.lake[0].targets[3].cloud_storage_target[0].disabled) == 1
    )
    error_message = "A catch-all target profiles: every other table or bucket would be scanned without a bound."
  }
}

# Set with no lake to scope to: refused rather than planned as a scan of
# nothing that reads as a clean lake. Mutation: delete the precondition.
run "discovery_with_no_lake_or_dataset_to_scope_is_refused" {
  command = plan

  variables {
    sensitive_data_protection = {}
  }

  override_module {
    target = module.data
    outputs = {
      archive_bucket      = null
      bigquery_dataset_id = "qip_dev_research"
    }
  }

  expect_failures = [google_data_loss_prevention_discovery_config.lake]
}

# --- Decision 33.272: the perimeter admits exactly two identities ------------
#
# The variable's validation admits any service account. The perimeter's
# precondition admits one set: qip-ci-<env> and qip-infra-<env>, in this
# project. Each half is a refusal of its own failure: a third account is a
# door nobody ruled on, and a missing one stops the deploy or the apply at
# the perimeter the first day it is enforced.

run "a_perimeter_admitting_a_third_service_account_is_refused" {
  command = plan

  variables {
    vpc_service_controls = {
      access_policy = "123456"
      ingress_identities = [
        "serviceAccount:qip-ci-dev@security-plan-harness.iam.gserviceaccount.com",
        "serviceAccount:qip-infra-dev@security-plan-harness.iam.gserviceaccount.com",
        "serviceAccount:qip-plan-dev@security-plan-harness.iam.gserviceaccount.com",
      ]
    }
  }

  expect_failures = [google_access_context_manager_service_perimeter.data]
}

run "a_perimeter_missing_the_appliers_identity_is_refused" {
  command = plan

  variables {
    vpc_service_controls = {
      access_policy      = "123456"
      ingress_identities = ["serviceAccount:qip-ci-dev@security-plan-harness.iam.gserviceaccount.com"]
    }
  }

  expect_failures = [google_access_context_manager_service_perimeter.data]
}

run "a_perimeter_admitting_another_projects_pipeline_is_refused" {
  command = plan

  variables {
    vpc_service_controls = {
      access_policy = "123456"
      ingress_identities = [
        "serviceAccount:qip-ci-dev@another-project.iam.gserviceaccount.com",
        "serviceAccount:qip-infra-dev@security-plan-harness.iam.gserviceaccount.com",
      ]
    }
  }

  expect_failures = [google_access_context_manager_service_perimeter.data]
}

run "a_perimeter_admitting_no_one_is_refused" {
  command = plan

  variables {
    vpc_service_controls = {
      access_policy = "123456"
    }
  }

  expect_failures = [google_access_context_manager_service_perimeter.data]
}

# --- The dev hunk of decisions 33.272 and 33.296, planned --------------------
#
# The value `wave1204-B83-R12-SEC-9129-protected.patch` and
# `wave1204-B83-R12-SEC-10055-protected.patch` put into dev's tfvars, held
# here byte for byte in its fields (qip-acceptance's `tenant_foundation`
# suite fails when the two drift), with dev's own project id and number. The
# placeholder access policy is replaced at release by the foundation's
# `access_policy_number`; any number plans the same.
#
# First enable: dry run (33.296), Artifact Registry restricted beside the
# promotion rule (R12-SEC-10055), the two 33.272 identities admitted.
run "the_dev_first_enable_plans_a_dry_run_with_the_registry_restricted_beside_its_rule" {
  command = plan

  variables {
    project_id     = "algorik-qip-dev"
    project_number = 101249892564
    vpc_service_controls = {
      access_policy = "123456"
      enforced      = false
      ingress_identities = [
        "serviceAccount:qip-ci-dev@algorik-qip-dev.iam.gserviceaccount.com",
        "serviceAccount:qip-infra-dev@algorik-qip-dev.iam.gserviceaccount.com",
      ]
      restricted_services = [
        "aiplatform.googleapis.com",
        "artifactregistry.googleapis.com",
        "bigquery.googleapis.com",
        "bigtable.googleapis.com",
        "secretmanager.googleapis.com",
        "spanner.googleapis.com",
        "storage.googleapis.com",
      ]
    }
  }

  # Premise: the registry is in the list the plan restricts, so the rule's
  # switch (`registry_in_perimeter`) has its input.
  assert {
    condition     = local.registry_in_perimeter
    error_message = "Premise: the dev hunk does not restrict Artifact Registry, so the promotion rule has no input."
  }

  assert {
    condition     = length(google_access_context_manager_service_perimeter.data[0].status) == 0 && length(google_access_context_manager_service_perimeter.data[0].spec) == 1 && google_access_context_manager_service_perimeter.data[0].use_explicit_dry_run_spec
    error_message = "The first enable is not a dry run (decision 33.296)."
  }

  assert {
    condition = toset(google_access_context_manager_service_perimeter.data[0].spec[0].restricted_services) == toset([
      "aiplatform.googleapis.com",
      "artifactregistry.googleapis.com",
      "bigquery.googleapis.com",
      "bigtable.googleapis.com",
      "secretmanager.googleapis.com",
      "spanner.googleapis.com",
      "storage.googleapis.com",
    ])
    error_message = "The dry run restricts a set other than the default six plus Artifact Registry."
  }

  assert {
    condition     = tolist(google_access_context_manager_service_perimeter.data[0].spec[0].resources) == tolist(["projects/101249892564"])
    error_message = "The perimeter does not hold exactly dev's project."
  }

  # Dev's own pipeline is admitted to every service it pushes, scans, signs
  # and deploys through. No later environment exists, so
  # `registry_promotion_readers` is empty and the rule admits nobody else:
  # restricting the registry stops no promotion because there is none.
  assert {
    condition = (
      length(google_access_context_manager_service_perimeter.data[0].spec[0].ingress_policies) == 1
      && toset(google_access_context_manager_service_perimeter.data[0].spec[0].ingress_policies[0].ingress_from[0].identities) == toset([
        "serviceAccount:qip-ci-dev@algorik-qip-dev.iam.gserviceaccount.com",
        "serviceAccount:qip-infra-dev@algorik-qip-dev.iam.gserviceaccount.com",
      ])
    )
    error_message = "The dev dry run admits someone other than exactly qip-ci-dev and qip-infra-dev."
  }

  assert {
    condition     = length(local.registry_promotion_identities) == 0 && length(var.registry_promotion_readers) == 0
    error_message = "Dev names promotion readers; no later environment exists for them to be."
  }

  # The consequence, stated by the plan (R12-SEC-10055): the registry is
  # restricted with no reader named, so promotion to a later environment is
  # closed until one is.
  assert {
    condition     = output.registry_promotion_gap == "artifactregistry.googleapis.com is restricted and registry_promotion_readers is empty: no later environment can read this registry across the perimeter until its CI account and Cloud Run service agent are named there"
    error_message = "The dev first enable restricts the registry with no promotion reader and the plan does not say what that closes."
  }
}

# The second hunk of 33.296: the same value with `enforced = true`. From here
# the perimeter is enforced, and the dry-run spec is gone, not kept beside it.
run "the_dev_second_hunk_enforces_the_same_perimeter_and_keeps_no_dry_run" {
  command = plan

  variables {
    project_id     = "algorik-qip-dev"
    project_number = 101249892564
    vpc_service_controls = {
      access_policy = "123456"
      enforced      = true
      ingress_identities = [
        "serviceAccount:qip-ci-dev@algorik-qip-dev.iam.gserviceaccount.com",
        "serviceAccount:qip-infra-dev@algorik-qip-dev.iam.gserviceaccount.com",
      ]
      restricted_services = [
        "aiplatform.googleapis.com",
        "artifactregistry.googleapis.com",
        "bigquery.googleapis.com",
        "bigtable.googleapis.com",
        "secretmanager.googleapis.com",
        "spanner.googleapis.com",
        "storage.googleapis.com",
      ]
    }
  }

  assert {
    condition     = length(google_access_context_manager_service_perimeter.data[0].status) == 1 && length(google_access_context_manager_service_perimeter.data[0].spec) == 0 && !google_access_context_manager_service_perimeter.data[0].use_explicit_dry_run_spec
    error_message = "The second hunk does not enforce, or keeps a dry-run spec beside the enforced status."
  }

  assert {
    condition     = contains(google_access_context_manager_service_perimeter.data[0].status[0].restricted_services, "artifactregistry.googleapis.com") && length(google_access_context_manager_service_perimeter.data[0].status[0].restricted_services) == 7
    error_message = "The enforced perimeter does not restrict the same seven services the dry run reviewed."
  }

  assert {
    condition     = length(google_access_context_manager_service_perimeter.data[0].status[0].ingress_policies) == 1
    error_message = "The enforced perimeter carries an ingress rule other than the pipeline's."
  }
}
