# The fleet root, planned (ADR 0102 decision 3 and the Validation section).
#
# Three properties a reader of the text cannot establish and a plan can:
#
#   1. Parallelism above 40 is refused, and 8, 40 are admitted. 41 is the
#      boundary case: a `<= 40` mistyped as `< 40` would pass 41 and refuse
#      the owner's own ceiling, so both edges are run.
#   2. The worker's bindings are exactly roles/aiplatform.user and
#      roles/monitoring.viewer at the project and prefix-conditioned object
#      access on its own bucket (ADR 0102 amendment of 2026-10-11), and none of the forbidden families
#      appears. The assertion reads `output.worker_roles`, which is built from
#      the roles on the IAM resources themselves, not from a variable, so
#      adding a binding to the resources changes the list.
#   3. The bucket is uniform-access, read off the bucket resource.
#
# Every provider is mocked and every run is `command = plan`: no credential,
# no project, nothing created. This proves the configuration is coherent and
# its refusals fire. It says nothing about what Google does with it.

mock_provider "google" {}

variables {
  project_id = "algorik-platform-dev"
  image      = "us-east4-docker.pkg.dev/algorik-platform-dev/fleet/worker@sha256:0000000000000000000000000000000000000000000000000000000000000000"
}

run "parallelism_over_forty_is_refused" {
  command = plan

  variables {
    parallelism = 41
  }

  expect_failures = [var.parallelism]
}

run "parallelism_of_forty_is_admitted" {
  command = plan

  variables {
    parallelism = 40
  }

  assert {
    condition     = output.job_parallelism == 40
    error_message = "parallelism 40 is the owner's ceiling and must be admitted and reach the Job"
  }
}

run "the_default_parallelism_is_eight_and_retries_are_off" {
  command = plan

  assert {
    condition     = output.job_parallelism == 8
    error_message = "the default rung is 8 (ADR 0102 decision 1)"
  }

  assert {
    condition     = output.job_max_retries == 0
    error_message = "the Job must not retry a task blindly (ADR 0102 decision 2)"
  }
}

run "the_unprovisioned_placeholder_is_refused" {
  command = plan

  variables {
    project_id = "unprovisioned"
  }

  expect_failures = [var.project_id]
}

run "the_ceilings_above_the_owners_are_refused" {
  command = plan

  variables {
    daily_usd_ceiling = 26
    per_slot_usd_cap  = 0.51
  }

  expect_failures = [var.daily_usd_ceiling, var.per_slot_usd_cap]
}

run "an_image_pinned_by_tag_is_refused" {
  command = plan

  variables {
    image = "us-east4-docker.pkg.dev/algorik-platform-dev/fleet/worker:latest"
  }

  expect_failures = [var.image]
}

run "the_worker_holds_aiplatform_user_read_only_telemetry_and_its_bucket_prefixes_and_nothing_else" {
  command = plan

  assert {
    condition = toset(output.worker_roles) == toset([
      "roles/aiplatform.user",
      "roles/monitoring.viewer",
      "roles/storage.objectViewer",
      "roles/storage.objectUser",
    ])
    error_message = "the worker's roles must be exactly aiplatform.user, monitoring.viewer, and objectViewer and objectUser on its bucket (ADR 0102 amendment of 2026-10-11)"
  }

  # Substring families, so a broader role in the same family is caught as well
  # as the named one: secretAccessor, cloudkms.cryptoKeyDecrypter, artifactregistry.writer,
  # run.admin, binaryauthorization.policyEditor, owner, editor.
  assert {
    condition = length([
      for r in output.worker_roles : r
      if length(regexall("secretmanager|cloudkms|artifactregistry|run\\.|binaryauthorization|iam\\.|owner|editor|source", r)) > 0
    ]) == 0
    error_message = "the worker holds a role in a forbidden family (secrets, KMS, Artifact Registry, Cloud Run, Binary Authorization, IAM, git)"
  }

  assert {
    condition     = !contains(output.worker_roles, "roles/storage.admin")
    error_message = "the worker must not hold storage.admin"
  }
}

run "the_harder_stop_removes_the_model_binding" {
  command = plan

  variables {
    worker_may_call_models = false
  }

  assert {
    condition     = toset(output.worker_roles) == toset(["roles/monitoring.viewer", "roles/storage.objectViewer", "roles/storage.objectUser"])
    error_message = "with worker_may_call_models = false the aiplatform.user binding must be gone and the read-only telemetry role must remain"
  }
}

# ADR 0102 amendment, item 3: the bucket grant is narrowed by object prefix. A
# plan cannot tell whether Google evaluates a condition as intended, but it
# can pin what is asked for, and it fails if the grant widens back to the
# whole bucket: a binding without a condition, or a condition that names a
# prefix it should not.
run "the_workers_bucket_grants_are_conditioned_on_object_prefixes" {
  command = plan

  assert {
    condition     = length(google_storage_bucket_iam_member.worker_reads.condition) == 1 && length(google_storage_bucket_iam_member.worker_writes.condition) == 1
    error_message = "both bucket bindings must carry a condition: an unconditioned objectViewer or objectUser is the whole bucket"
  }

  assert {
    condition = (
      strcontains(output.worker_bucket_conditions.reads, "/objects/packets/") &&
      strcontains(output.worker_bucket_conditions.reads, "/objects/HALT") &&
      !strcontains(output.worker_bucket_conditions.reads, "/objects/output/") &&
      !strcontains(output.worker_bucket_conditions.reads, "/objects/ledger/")
    )
    error_message = "the read grant must reach packets/ and HALT and nothing else"
  }

  assert {
    condition = (
      strcontains(output.worker_bucket_conditions.writes, "/objects/output/") &&
      strcontains(output.worker_bucket_conditions.writes, "/objects/ledger/") &&
      !strcontains(output.worker_bucket_conditions.writes, "/objects/packets/") &&
      !strcontains(output.worker_bucket_conditions.writes, "/objects/HALT")
    )
    error_message = "the write grant must reach output/ and ledger/ and never packets/ or HALT: a worker that can delete HALT can un-halt the fleet"
  }
}

# ADR 0102 amendment, item 2: egress is restricted to Google APIs. The Job
# sends all traffic through the fleet VPC; the VPC's one allow rule admits TCP
# 443 to the Private Google Access range, and a lower-priority rule denies
# everything else. Both edges are pinned: an allow widened to 0.0.0.0/0, or a
# deny that is gone, is the open egress this closes.
run "the_job_reaches_google_apis_and_nothing_else" {
  command = plan

  assert {
    condition     = output.job_egress == "ALL_TRAFFIC"
    error_message = "the Job must route all egress through the VPC; PRIVATE_RANGES_ONLY would leave the internet open"
  }

  assert {
    condition     = toset(output.egress_allowed_ranges) == toset(["199.36.153.8/30"])
    error_message = "the allow rule must admit only the private.googleapis.com range"
  }

  assert {
    condition     = toset(output.egress_denied_ranges) == toset(["0.0.0.0/0"])
    error_message = "the deny rule must refuse every other destination"
  }

  assert {
    condition     = google_compute_firewall.deny_all_egress.priority > google_compute_firewall.allow_google_apis_egress.priority
    error_message = "the deny rule must have the larger priority number, so the allow rule is evaluated first"
  }

  assert {
    condition     = google_compute_firewall.allow_google_apis_egress.direction == "EGRESS" && google_compute_firewall.deny_all_egress.direction == "EGRESS"
    error_message = "both firewall rules must be egress rules"
  }

  assert {
    condition     = google_compute_subnetwork.fleet.private_ip_google_access == true
    error_message = "the subnet must have Private Google Access, or the Job reaches no API at all"
  }
}

run "the_bucket_is_uniform_access" {
  command = plan

  assert {
    condition     = output.bucket_uniform_access == true
    error_message = "the fleet bucket must be uniform-access: per-object ACLs would let one object escape the bucket's IAM"
  }

  assert {
    condition     = google_storage_bucket.fleet.public_access_prevention == "enforced"
    error_message = "the fleet bucket must prevent public access"
  }
}

run "everything_is_labelled" {
  command = plan

  assert {
    condition = alltrue([
      for k in ["env", "service", "owner", "cost-center"] :
      contains(keys(google_storage_bucket.fleet.labels), k) && contains(keys(google_cloud_run_v2_job.fleet[0].labels), k) && contains(keys(google_artifact_registry_repository.fleet.labels), k)
    ])
    error_message = "the bucket, the Job and the image repository must carry env, service, owner and cost-center"
  }
}

# The first apply happens before any image exists: it has to create the
# repository the image is pushed to. Without this the root could only ever be
# applied by somebody who already had an image, which nobody can have.
run "without_an_image_there_is_no_job_and_the_rest_still_plans" {
  command = plan

  variables {
    image = null
  }

  assert {
    condition     = length(google_cloud_run_v2_job.fleet) == 0
    error_message = "with no image the Job must not be planned: it would name an image that does not exist"
  }

  assert {
    condition     = output.job_name == null
    error_message = "job_name must be null while there is no Job"
  }

  assert {
    condition     = google_artifact_registry_repository.fleet.format == "DOCKER"
    error_message = "the image repository must still be planned without an image, or nothing can ever be pushed"
  }

  assert {
    condition = toset(output.worker_roles) == toset([
      "roles/aiplatform.user",
      "roles/monitoring.viewer",
      "roles/storage.objectViewer",
      "roles/storage.objectUser",
    ])
    error_message = "the worker's fence must be the same with and without a Job"
  }
}

run "with_an_image_there_is_exactly_one_job" {
  command = plan

  assert {
    condition     = length(google_cloud_run_v2_job.fleet) == 1
    error_message = "a digest-pinned image must produce the one Job"
  }
}

# R12-SEC-9110: Cloud Run enforces the project's Binary Authorization policy
# only on a job that asks for it. Without the block the worker image ran
# unattested in a project whose default rule requires an attestation.
run "the_job_is_held_to_the_projects_binary_authorization_policy" {
  command = plan

  assert {
    condition     = length(google_cloud_run_v2_job.fleet[0].binary_authorization) == 1 && google_cloud_run_v2_job.fleet[0].binary_authorization[0].use_default == true
    error_message = "the fleet Job must ask for the project's Binary Authorization policy (use_default = true)"
  }

  assert {
    condition     = google_cloud_run_v2_job.fleet[0].binary_authorization[0].breakglass_justification == null
    error_message = "the fleet Job must not carry a breakglass justification"
  }
}

# R12-SEC-10013: both egress rules are audited, the allow and the deny.
run "both_fleet_egress_rules_write_firewall_logs" {
  command = plan

  assert {
    condition = alltrue([
      for rule in [
        google_compute_firewall.allow_google_apis_egress,
        google_compute_firewall.deny_all_egress,
      ] : length(rule.log_config) == 1 && rule.log_config[0].metadata == "INCLUDE_ALL_METADATA"
    ])
    error_message = "Each fleet egress firewall rule must carry a log_config with INCLUDE_ALL_METADATA, so fleet egress is audited (R12-SEC-10013)."
  }
}

# R12-SEC-10013: the runnable probe. One path the worker needs and one direct
# route that must not exist are declared as connectivity tests, from an
# address inside the fleet subnet, so that after apply Google's own analysis
# says whether a direct route fails. A suite that kept only the reachable
# probe would never notice the deny rule had gone.
run "the_fleet_egress_probe_checks_one_needed_path_and_one_direct_route" {
  command = plan

  variables {
    enable_apis = true
  }

  assert {
    condition = output.egress_probes == {
      "fleet-egress-to-google-apis" = { destination = "199.36.153.8", port = 443, expect = "reachable" }
      "fleet-egress-to-internet"    = { destination = "1.1.1.1", port = 443, expect = "unreachable" }
    }
    error_message = "The fleet must declare exactly two egress probes: Google APIs on 443 expected reachable, and 1.1.1.1 on 443 expected unreachable (R12-SEC-10013)."
  }

  assert {
    condition = alltrue([
      for probe in google_network_management_connectivity_test.egress_probe :
      probe.source[0].ip_address == "10.77.0.10" && probe.protocol == "TCP"
    ])
    error_message = "Each probe is sourced from an address inside the fleet subnet over TCP, so it analyses the rules that govern the Job."
  }

  assert {
    condition     = contains(keys(google_project_service.api), "networkmanagement.googleapis.com")
    error_message = "The probes need networkmanagement.googleapis.com among the fleet's APIs."
  }

  # The probe's forbidden destination must stay outside the one range the
  # allow rule admits, or the unreachable probe would analyse an allowed path.
  assert {
    condition     = cidrhost("1.1.1.1/30", 0) != cidrhost(one(google_compute_firewall.allow_google_apis_egress.destination_ranges), 0)
    error_message = "The forbidden probe destination lies inside the allowed range."
  }

  # Neither egress rule may be narrowed to a tag: a tagged rule would no
  # longer govern the bare address the probes are sourced from.
  assert {
    condition     = length(coalesce(google_compute_firewall.allow_google_apis_egress.target_tags, [])) == 0 && length(coalesce(google_compute_firewall.deny_all_egress.target_tags, [])) == 0 && length(coalesce(google_compute_firewall.allow_google_apis_egress.target_service_accounts, [])) == 0 && length(coalesce(google_compute_firewall.deny_all_egress.target_service_accounts, [])) == 0
    error_message = "The fleet egress rules must carry no target tag and no target service account, so they govern every address the probes can be sourced from."
  }
}

# --- The per-model request quota (R12-SEC-9077, decision 33.269) -------------
#
# No model id is admitted in the tree; these runs use a stand-in id, which is
# the point of 33.269's "tested with a stand-in id": the admission commit is
# one line in `admitted_models`, and everything it brings is proved here.

run "no_model_is_admitted_by_default_and_no_quota_is_declared" {
  command = plan

  assert {
    condition     = length(var.admitted_models) == 0 && length(google_cloud_quotas_quota_preference.model_requests) == 0
    error_message = "A model is admitted, or a quota declared, with nothing admitted in the tree."
  }
}

run "an_admitted_model_gets_a_request_quota_of_the_rungs_parallelism_per_minute" {
  command = plan

  variables {
    admitted_models = ["stand-in-model-1.0"]
    enable_apis     = true
  }

  # Premise: the first rung.
  assert {
    condition     = var.parallelism == 8
    error_message = "Premise: the default rung is not 8."
  }

  assert {
    condition     = keys(google_cloud_quotas_quota_preference.model_requests) == ["stand-in-model-1.0"]
    error_message = "The admitted model has no quota preference, or another model has one."
  }

  assert {
    condition = (
      google_cloud_quotas_quota_preference.model_requests["stand-in-model-1.0"].quota_config[0].preferred_value == "8"
      && google_cloud_quotas_quota_preference.model_requests["stand-in-model-1.0"].service == "aiplatform.googleapis.com"
      && google_cloud_quotas_quota_preference.model_requests["stand-in-model-1.0"].quota_id == "GenerateContentRequestsPerMinutePerProjectPerBaseModel"
      && google_cloud_quotas_quota_preference.model_requests["stand-in-model-1.0"].parent == "projects/algorik-platform-dev"
    )
    error_message = "The quota is not eight requests a minute on the Vertex per-base-model rate in this project, so a ninth call would not be refused."
  }

  assert {
    condition     = google_cloud_quotas_quota_preference.model_requests["stand-in-model-1.0"].dimensions == tomap({ region = "global", base_model = "stand-in-model-1.0" })
    error_message = "The quota is not scoped to exactly the admitted model in global."
  }

  assert {
    condition     = contains(keys(google_project_service.api), "cloudquotas.googleapis.com")
    error_message = "The Cloud Quotas API is not enabled with a model admitted."
  }
}

run "the_quota_follows_the_rung" {
  command = plan

  variables {
    admitted_models = ["stand-in-model-1.0"]
    parallelism     = 40
  }

  assert {
    condition     = google_cloud_quotas_quota_preference.model_requests["stand-in-model-1.0"].quota_config[0].preferred_value == "40"
    error_message = "The quota does not follow parallelism, so raising the rung leaves the old ceiling in place or the reverse."
  }
}

run "a_model_named_by_publisher_path_is_refused" {
  command = plan

  variables {
    admitted_models = ["publishers/google/models/stand-in-model-1.0"]
  }

  expect_failures = [var.admitted_models]
}

run "a_wildcard_model_is_refused" {
  command = plan

  variables {
    admitted_models = ["*"]
  }

  expect_failures = [var.admitted_models]
}

# R12-SEC-9078 (decision 33.270): the model gateway is a separate identity, and
# with it enabled the worker holds no model-call right.
#
# Four properties: off by default it creates and changes nothing (the existing
# runs above are that proof, and the first run below says it in its own name);
# on, `aiplatform.user` is the gateway's and not the worker's; the service is
# internal-only, scales to zero and is invokable by the worker alone; and the
# harder stop removes the gateway's binding too.

run "the_gateway_is_off_by_default_and_creates_nothing" {
  command = plan

  assert {
    condition     = length(output.gateway_roles) == 0 && output.gateway_ingress == null && length(output.gateway_invokers) == 0
    error_message = "gateway_enabled defaults to false and must create no identity, role or service"
  }

  assert {
    condition     = contains(output.worker_roles, "roles/aiplatform.user")
    error_message = "with the gateway off the worker keeps the pre-gateway arrangement"
  }
}

run "with_the_gateway_enabled_aiplatform_user_is_the_gateways_and_the_worker_has_none" {
  command = plan

  variables {
    gateway_enabled = true
    gateway_image   = "us-east4-docker.pkg.dev/algorik-platform-dev/fleet/gateway@sha256:1111111111111111111111111111111111111111111111111111111111111111"
  }

  assert {
    condition     = toset(output.gateway_roles) == toset(["roles/aiplatform.user"])
    error_message = "the gateway identity holds roles/aiplatform.user and nothing else at project level"
  }

  assert {
    condition     = !contains(output.worker_roles, "roles/aiplatform.user")
    error_message = "with the gateway enabled the worker must hold no model-call right (decision 33.270)"
  }

  assert {
    condition     = toset(output.worker_roles) == toset(["roles/monitoring.viewer", "roles/storage.objectViewer", "roles/storage.objectUser"])
    error_message = "the worker keeps read-only telemetry and its bucket prefixes, and nothing else"
  }
}

run "the_gateway_service_is_internal_only_scales_to_zero_and_only_the_worker_may_invoke_it" {
  # An apply against the mocked provider: it creates nothing anywhere, and it
  # is what gives an identity's email, and so the binding naming it, a value.
  command = apply

  # A plan against a mocked provider leaves a service account's email unknown,
  # and an unknown cannot be compared. Two different values let the assertion
  # below tell the worker's binding from the gateway's.
  override_resource {
    target = google_service_account.worker
    values = {
      email = "worker-identity@algorik-platform-dev.iam.gserviceaccount.com"
    }
  }
  override_resource {
    target = google_service_account.gateway[0]
    values = {
      email = "gateway-identity@algorik-platform-dev.iam.gserviceaccount.com"
    }
  }

  variables {
    gateway_enabled = true
    gateway_image   = "us-east4-docker.pkg.dev/algorik-platform-dev/fleet/gateway@sha256:1111111111111111111111111111111111111111111111111111111111111111"
  }

  assert {
    condition     = output.gateway_ingress == "INGRESS_TRAFFIC_INTERNAL_ONLY"
    error_message = "the gateway must be reachable from the fleet VPC only"
  }

  assert {
    condition     = output.gateway_min_instances == 0
    error_message = "the gateway scales to zero: its spend is inside ADR 0102's USD 5/day non-model reserve and nothing extra"
  }

  assert {
    condition     = length(output.gateway_invokers) == 1 && output.gateway_invokers[0] == "serviceAccount:worker-identity@algorik-platform-dev.iam.gserviceaccount.com"
    error_message = "the worker identity, and no one else, may invoke the gateway"
  }
}

run "a_gateway_image_must_be_pinned_by_digest" {
  command = plan

  variables {
    gateway_enabled = true
    gateway_image   = "us-east4-docker.pkg.dev/algorik-platform-dev/fleet/gateway:latest"
  }

  expect_failures = [var.gateway_image]
}

run "the_harder_stop_removes_the_gateways_model_binding_as_well" {
  command = plan

  variables {
    gateway_enabled        = true
    worker_may_call_models = false
  }

  assert {
    condition     = length(output.gateway_roles) == 0 && !contains(output.worker_roles, "roles/aiplatform.user")
    error_message = "with worker_may_call_models = false no identity holds aiplatform.user, gateway or worker"
  }
}
