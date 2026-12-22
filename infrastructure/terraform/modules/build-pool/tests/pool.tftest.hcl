# The private build pool (R12 CICD-9097), planned.
#
# Mocked provider and `command = plan` throughout: no credential, no
# project, nothing created. Each run names the mutation of `main.tf` or
# `variables.tf` that should make it fail.

mock_provider "google" {}
mock_provider "google-beta" {}

variables {
  project_id         = "pool-plan-harness"
  region             = "us-east4"
  environment        = "dev"
  peered_network_id  = "projects/pool-plan-harness/global/networks/qip-dev-engineering"
  ci_service_account = "qip-ci-dev@pool-plan-harness.iam.gserviceaccount.com"
  key_ring_id        = "projects/pool-plan-harness/locations/us-east4/keyRings/qip-dev"
}

# The names `deploy.yml` derives from the tfvars. If either side renames
# one, the workflow submits to a pool, an identity or a bucket that does not
# exist; this run fails first. Mutation: rename `local.pool_name`.
run "the_pool_identity_and_bucket_have_the_names_the_workflow_derives" {
  command = plan

  assert {
    condition     = google_cloudbuild_worker_pool.pool.name == "qip-dev-build"
    error_message = "The pool is not named qip-<env>-build, which is the name deploy.yml submits to."
  }

  assert {
    condition     = google_service_account.build.account_id == "qip-build-dev"
    error_message = "The build identity is not qip-build-<env>, which is the account deploy.yml runs builds as."
  }

  assert {
    condition     = google_storage_bucket.staging.name == "pool-plan-harness-qip-dev-build-source"
    error_message = "The staging bucket is not <project>-qip-<env>-build-source, which is where deploy.yml stages the checkout."
  }
}

# Private networking: the pool is peered into the network it was given, on
# the range reserved there, and nowhere else. Mutation: drop
# `network_config`, which leaves a pool in Google's shared network.
run "the_pool_is_peered_into_the_engineering_network" {
  command = plan

  assert {
    condition     = google_cloudbuild_worker_pool.pool.network_config[0].peered_network == "projects/pool-plan-harness/global/networks/qip-dev-engineering"
    error_message = "The pool is not peered into the network it was given."
  }

  assert {
    condition     = google_compute_global_address.pool.purpose == "VPC_PEERING" && google_compute_global_address.pool.network == "projects/pool-plan-harness/global/networks/qip-dev-engineering"
    error_message = "The peering range is not a VPC_PEERING range in the pool's network."
  }

  assert {
    condition     = google_cloudbuild_worker_pool.pool.network_config[0].peered_network_ip_range == "/24"
    error_message = "The pool's worker range is not the /24 the harness reserved."
  }
}

# The build identity writes its own logs and its saved image under `out/`,
# reads the staged source, and nothing else: no registry write, no Secret
# Manager, no KMS, no attestor. Mutations that must fail this run: drop the
# `condition` on the output grant (the build could overwrite another
# build's staged source), or widen the project-level role.
run "the_build_identity_holds_only_what_a_build_needs" {
  command = plan

  assert {
    condition     = google_project_iam_member.build_writes_logs.role == "roles/logging.logWriter"
    error_message = "The build identity's only project-level role is not logging.logWriter."
  }

  assert {
    condition     = google_storage_bucket_iam_member.build_writes_output.role == "roles/storage.objectCreator" && length(google_storage_bucket_iam_member.build_writes_output.condition) == 1
    error_message = "The build identity's write on the staging bucket is not object create."
  }

  assert {
    condition     = strcontains(google_storage_bucket_iam_member.build_writes_output.condition[0].expression, "/objects/out/\")")
    error_message = "The build identity may write anywhere in the staging bucket, not only under out/."
  }

  assert {
    condition     = google_storage_bucket_iam_member.build_reads_source.role == "roles/storage.objectViewer"
    error_message = "The build identity cannot read the staged source."
  }
}

# The pipeline may run builds as the build identity — on that account, not
# project-wide. Mutation: replace the account-scoped binding with a project
# `iam.serviceAccountUser`, which would let the pipeline act as every account.
run "the_pipeline_acts_as_the_build_identity_alone" {
  command = plan

  assert {
    condition     = google_service_account_iam_member.ci_runs_builds_as_the_build_identity.role == "roles/iam.serviceAccountUser"
    error_message = "The pipeline cannot run builds as the build identity."
  }

  assert {
    condition     = google_service_account_iam_member.ci_runs_builds_as_the_build_identity.member == "serviceAccount:qip-ci-dev@pool-plan-harness.iam.gserviceaccount.com"
    error_message = "The actAs grant names an identity other than the pipeline's."
  }
}

# The pipeline writes only where it stages the checkout. If it could write
# under `out/`, the saved image and the id it is compared with could both
# come from the identity that compares them. Mutations that must fail this
# run: drop the `condition` on `ci_stages_source`, point it at the bucket
# root, or put `roles/storage.objectCreator` back into `ci_reads_staging`.
run "the_pipeline_writes_only_under_source_and_never_under_out" {
  command = plan

  assert {
    condition     = google_storage_bucket_iam_member.ci_stages_source.role == "roles/storage.objectCreator" && length(google_storage_bucket_iam_member.ci_stages_source.condition) == 1
    error_message = "The pipeline's write on the staging bucket carries no condition, so it reaches out/."
  }

  assert {
    condition     = google_storage_bucket_iam_member.ci_stages_source.condition[0].expression == "resource.name.startsWith(\"projects/_/buckets/pool-plan-harness-qip-dev-build-source/objects/source/\")"
    error_message = "The pipeline may write somewhere other than source/ in the staging bucket."
  }

  assert {
    condition     = !contains([for grant in google_storage_bucket_iam_member.ci_reads_staging : grant.role], "roles/storage.objectCreator") && length(google_storage_bucket_iam_member.ci_reads_staging) == 2
    error_message = "The pipeline holds an unconditioned object create on the staging bucket beside its conditioned one."
  }
}

# Admits a valid peering size, refuses one Cloud Build rejects at apply.
run "a_peering_range_smaller_than_a_slash_24_is_refused" {
  command = plan

  variables {
    peering_prefix_length = 28
  }

  expect_failures = [var.peering_prefix_length]
}

run "a_service_network_given_as_a_name_is_refused" {
  command = plan

  variables {
    peered_network_id = "qip-dev-service"
  }

  expect_failures = [var.peered_network_id]
}

# Decision 33.40: a pool whose workers have no public address needs a route
# to its base image and its crates, and the only route this design admits is
# a pull-through remote for each, in this project. `no_external_ip = true`
# with nothing named is refused at plan time, not discovered as a build that
# fails at its first fetch. Mutation: delete the validation on
# `no_external_ip`; this run then plans and fails.
run "no_external_ip_without_the_remote_is_refused" {
  command = plan

  variables {
    no_external_ip = true
  }

  expect_failures = [var.no_external_ip]
}

# The same setting with the Docker Hub remote named and the egress rules on is
# admitted, and the pool is built with no public address. Mutation: make the
# validation refuse unconditionally, or drop `no_external_ip` from
# `worker_config`; this run then fails.
run "no_external_ip_with_the_remote_and_the_egress_rules_is_admitted_and_reaches_the_pool" {
  command = plan

  variables {
    no_external_ip         = true
    docker_hub_remote      = "projects/pool-plan-harness/locations/us-east4/repositories/qip-dev-docker-hub"
    restrict_egress        = true
    egress_firewall_policy = "qip-dev-baseline"
  }

  assert {
    condition     = google_cloudbuild_worker_pool.pool.worker_config[0].no_external_ip == true
    error_message = "The pool was planned with a public address although no_external_ip was true."
  }

  assert {
    condition     = output.docker_hub_remote_named == "projects/pool-plan-harness/locations/us-east4/repositories/qip-dev-docker-hub"
    error_message = "The module does not report the remote it was given."
  }
}

# The default is the pool that exists today: workers with addresses, no
# remote, no egress rule. Mutation: default `no_external_ip` to true.
run "the_default_pool_has_public_addresses_and_names_no_remote" {
  command = plan

  assert {
    condition     = google_cloudbuild_worker_pool.pool.worker_config[0].no_external_ip == false
    error_message = "The default pool has no public address; every existing caller would stop building."
  }

  assert {
    condition     = output.docker_hub_remote_named == null
    error_message = "The default pool names a remote nobody gave it."
  }
}

# A pool with no address but no rule letting it reach crates.io has no route to
# its crates (there is no Cargo remote to serve them). Mutation: drop
# `var.restrict_egress` from the `no_external_ip` validation.
run "no_external_ip_with_the_remote_but_no_egress_rules_is_refused" {
  command = plan

  variables {
    no_external_ip    = true
    docker_hub_remote = "projects/pool-plan-harness/locations/us-east4/repositories/qip-dev-docker-hub"
  }

  expect_failures = [var.no_external_ip]
}

# The egress rules alone are not enough: the base image still needs a place to
# come from. Mutation: drop `var.docker_hub_remote != null` from the
# `no_external_ip` validation.
run "no_external_ip_with_the_egress_rules_but_no_remote_is_refused" {
  command = plan

  variables {
    no_external_ip         = true
    restrict_egress        = true
    egress_firewall_policy = "qip-dev-baseline"
  }

  expect_failures = [var.no_external_ip]
}

# The remote sits inside the build plane's project and region. A repository
# of another project is a route out of it. Mutation: delete the `startswith`
# validation.
run "a_remote_in_another_project_is_refused" {
  command = plan

  variables {
    docker_hub_remote = "projects/another-project/locations/us-east4/repositories/qip-dev-docker-hub"
  }

  expect_failures = [var.docker_hub_remote]
}

# Decision 33.466: one Docker Hub remote, off by default. Mutation: default
# `docker_hub_remote_enabled` to true.
run "the_docker_hub_remote_is_not_created_unless_asked_for" {
  command = plan

  assert {
    condition     = length(google_artifact_registry_repository.docker_hub) == 0
    error_message = "A remote repository was planned with docker_hub_remote_enabled false."
  }
}

# Asked for, it is the one Docker Hub remote, named the way the root names the
# remote it hands this module's validation. Mutations: change the preset, the
# mode or the name.
run "the_docker_hub_remote_is_a_remote_repository_with_the_docker_hub_preset_under_the_name_the_root_derives" {
  command = plan

  variables {
    docker_hub_remote_enabled = true
    project_number            = 123456789012
  }

  assert {
    condition     = google_artifact_registry_repository.docker_hub[0].mode == "REMOTE_REPOSITORY" && google_artifact_registry_repository.docker_hub[0].format == "DOCKER"
    error_message = "The Docker Hub repository is not a Docker remote repository."
  }

  assert {
    condition     = google_artifact_registry_repository.docker_hub[0].remote_repository_config[0].docker_repository[0].public_repository == "DOCKER_HUB"
    error_message = "The remote does not use the DOCKER_HUB preset."
  }

  assert {
    condition     = length(google_kms_crypto_key.docker_hub_remote) == 1 && google_kms_crypto_key_iam_member.artifact_registry_agent[0].role == "roles/cloudkms.cryptoKeyEncrypterDecrypter" && google_kms_crypto_key_iam_member.artifact_registry_agent[0].member == "serviceAccount:service-123456789012@gcp-sa-artifactregistry.iam.gserviceaccount.com"
    error_message = "The remote is not under a key of the environment's ring that the Artifact Registry service agent alone is granted."
  }

  assert {
    condition     = "projects/${google_artifact_registry_repository.docker_hub[0].project}/locations/${google_artifact_registry_repository.docker_hub[0].location}/repositories/${google_artifact_registry_repository.docker_hub[0].repository_id}" == "projects/pool-plan-harness/locations/us-east4/repositories/qip-dev-docker-hub"
    error_message = "The remote is not named qip-<env>-docker-hub in this project and region, the name the root derives."
  }
}

# The build identity reads the remote it pulls through, on that repository
# alone, and only while the remote exists (R12-CICD-10045, reader r109).
# Mutations: delete the grant; make the role a writer; point it at another
# repository; drop the `count`. The grant's member is the created account's
# email, unknown at plan on terraform 1.9.8, so build_pool_guard.rs pins it as
# text instead; an apply-mode run cannot live in this module while its keys
# carry prevent_destroy.
run "the_build_identity_reads_the_docker_hub_remote_and_nothing_else_in_the_registry" {
  command = plan

  variables {
    docker_hub_remote_enabled = true
    project_number            = 123456789012
  }

  assert {
    condition     = length(google_artifact_registry_repository_iam_member.build_reads_docker_hub) == 1
    error_message = "The build identity has no reader grant on the Docker Hub remote it pulls through."
  }

  assert {
    condition     = google_artifact_registry_repository_iam_member.build_reads_docker_hub[0].role == "roles/artifactregistry.reader"
    error_message = "The build identity's grant on the remote is not reader."
  }

  assert {
    condition     = google_artifact_registry_repository_iam_member.build_reads_docker_hub[0].repository == "qip-dev-docker-hub"
    error_message = "The reader grant names a repository other than the Docker Hub remote."
  }

  assert {
    condition     = google_artifact_registry_repository_iam_member.build_reads_docker_hub[0].project == "pool-plan-harness" && google_artifact_registry_repository_iam_member.build_reads_docker_hub[0].location == "us-east4"
    error_message = "The reader grant is not in the remote's project and region."
  }
}

run "no_reader_grant_is_written_unless_the_remote_exists" {
  command = plan

  assert {
    condition     = length(google_artifact_registry_repository_iam_member.build_reads_docker_hub) == 0
    error_message = "A registry grant was planned with docker_hub_remote_enabled false."
  }
}

# Egress rules exist only when asked for. Mutation: drop the `count`.
run "no_egress_rule_is_written_unless_restrict_egress_is_on" {
  command = plan

  assert {
    condition     = length(google_compute_network_firewall_policy_rule.pool_egress_allow) == 0 && length(google_compute_network_firewall_policy_rule.pool_egress_allow_google_apis) == 0 && length(google_compute_network_firewall_policy_rule.pool_egress_allow_metadata) == 0 && length(google_compute_network_firewall_policy_rule.pool_egress_deny) == 0
    error_message = "Egress rules were planned with restrict_egress false."
  }
}

# Rules need a policy to live in. Mutation: delete the validation.
run "restrict_egress_without_a_firewall_policy_is_refused" {
  command = plan

  variables {
    restrict_egress = true
  }

  expect_failures = [var.restrict_egress]
}

# The reviewed egress set, exactly (reader r115, decision 33.521): the host allow
# names crates.io's two hosts, registry.npmjs.org (the portal's and landing's
# `npm ci`), dl-cdn.alpinelinux.org (the portal's `apk add`), this region's Artifact Registry host and gcr.io (the build step's
# image), on 443; one rule allows the restricted Google APIs VIP on 443 and one
# the metadata server on 80; the deny takes every other destination from the same
# range and is evaluated after all three. No wildcard host is admitted: Google
# APIs are reached by address range. Mutations: add a fifth host (a wildcard, or
# ghcr.io), drop a host, widen the VIP to the private one or to a wider range,
# widen either address rule's port, allow instead of deny, give the deny a
# priority before an allow, change any rule's source.
run "the_egress_rules_allow_the_reviewed_set_on_their_ports_and_deny_everything_else_from_the_pools_range" {
  command = plan

  variables {
    restrict_egress        = true
    egress_firewall_policy = "qip-dev-baseline"
  }

  assert {
    condition     = toset(google_compute_network_firewall_policy_rule.pool_egress_allow[0].match[0].dest_fqdns) == toset(["index.crates.io", "static.crates.io", "us-east4-docker.pkg.dev", "gcr.io", "registry.npmjs.org", "dl-cdn.alpinelinux.org"]) && length(google_compute_network_firewall_policy_rule.pool_egress_allow[0].match[0].dest_fqdns) == 6
    error_message = "The host allow does not name exactly crates.io's two hosts, the npm registry, the Alpine mirror, the region's Artifact Registry host and gcr.io."
  }

  assert {
    condition     = google_compute_network_firewall_policy_rule.pool_egress_allow[0].action == "allow" && google_compute_network_firewall_policy_rule.pool_egress_allow[0].direction == "EGRESS" && google_compute_network_firewall_policy_rule.pool_egress_allow[0].match[0].layer4_configs[0].ip_protocol == "tcp" && toset(google_compute_network_firewall_policy_rule.pool_egress_allow[0].match[0].layer4_configs[0].ports) == toset(["443"])
    error_message = "The host allow is not an egress allow on tcp 443."
  }

  assert {
    condition     = google_compute_network_firewall_policy_rule.pool_egress_allow_google_apis[0].action == "allow" && toset(google_compute_network_firewall_policy_rule.pool_egress_allow_google_apis[0].match[0].dest_ip_ranges) == toset(["199.36.153.4/30"]) && toset(google_compute_network_firewall_policy_rule.pool_egress_allow_google_apis[0].match[0].layer4_configs[0].ports) == toset(["443"]) && google_compute_network_firewall_policy_rule.pool_egress_allow_google_apis[0].match[0].layer4_configs[0].ip_protocol == "tcp"
    error_message = "The Google APIs allow is not exactly the restricted VIP on tcp 443."
  }

  assert {
    condition     = google_compute_network_firewall_policy_rule.pool_egress_allow_metadata[0].action == "allow" && toset(google_compute_network_firewall_policy_rule.pool_egress_allow_metadata[0].match[0].dest_ip_ranges) == toset(["169.254.169.254/32"]) && toset(google_compute_network_firewall_policy_rule.pool_egress_allow_metadata[0].match[0].layer4_configs[0].ports) == toset(["80"]) && google_compute_network_firewall_policy_rule.pool_egress_allow_metadata[0].match[0].layer4_configs[0].ip_protocol == "tcp"
    error_message = "The metadata allow is not exactly the metadata server on tcp 80."
  }

  assert {
    condition     = google_compute_network_firewall_policy_rule.pool_egress_deny[0].action == "deny" && google_compute_network_firewall_policy_rule.pool_egress_deny[0].direction == "EGRESS" && toset(google_compute_network_firewall_policy_rule.pool_egress_deny[0].match[0].dest_ip_ranges) == toset(["0.0.0.0/0"])
    error_message = "The deny rule is not an egress deny of every destination."
  }

  assert {
    condition     = google_compute_network_firewall_policy_rule.pool_egress_deny[0].priority > google_compute_network_firewall_policy_rule.pool_egress_allow[0].priority && google_compute_network_firewall_policy_rule.pool_egress_deny[0].priority > google_compute_network_firewall_policy_rule.pool_egress_allow_google_apis[0].priority && google_compute_network_firewall_policy_rule.pool_egress_deny[0].priority > google_compute_network_firewall_policy_rule.pool_egress_allow_metadata[0].priority
    error_message = "The deny rule is not evaluated after every allow rule."
  }

  assert {
    condition     = length(toset([google_compute_network_firewall_policy_rule.pool_egress_allow[0].priority, google_compute_network_firewall_policy_rule.pool_egress_allow_google_apis[0].priority, google_compute_network_firewall_policy_rule.pool_egress_allow_metadata[0].priority, google_compute_network_firewall_policy_rule.pool_egress_deny[0].priority])) == 4
    error_message = "Two egress rules share a priority."
  }

  assert {
    condition     = length(google_compute_network_firewall_policy_rule.pool_egress_allow[0].match[0].src_ip_ranges) == 1 && length(google_compute_network_firewall_policy_rule.pool_egress_allow_google_apis[0].match[0].src_ip_ranges) == 1 && length(google_compute_network_firewall_policy_rule.pool_egress_allow_metadata[0].match[0].src_ip_ranges) == 1 && length(google_compute_network_firewall_policy_rule.pool_egress_deny[0].match[0].src_ip_ranges) == 1
    error_message = "Each rule must have exactly one source, the pool's reserved range (its address is known only after apply, so the four cannot be compared here)."
  }
}

# The priority has room for the deny after it. Mutation: delete the validation.
run "an_egress_priority_with_no_room_for_the_deny_is_refused" {
  command = plan

  variables {
    restrict_egress        = true
    egress_firewall_policy = "qip-dev-baseline"
    egress_rule_priority   = 65001
  }

  expect_failures = [var.egress_rule_priority]
}

# Asking for the remote without the project number its key grant needs is
# refused at plan, not at the grant. Mutation: delete the validation.
run "the_remote_without_the_project_number_is_refused" {
  command = plan

  variables {
    docker_hub_remote_enabled = true
  }

  expect_failures = [var.project_number]
}
