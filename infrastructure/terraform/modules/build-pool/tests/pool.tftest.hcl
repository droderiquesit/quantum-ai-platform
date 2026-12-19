# The private build pool (R12 CICD-9097), planned.
#
# Mocked provider and `command = plan` throughout: no credential, no
# project, nothing created. Each run names the mutation of `main.tf` or
# `variables.tf` that should make it fail.

mock_provider "google" {}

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
run "no_external_ip_without_the_remotes_is_refused" {
  command = plan

  variables {
    no_external_ip = true
  }

  expect_failures = [var.no_external_ip]
}

# The same setting with both remotes named is admitted, and the pool is built
# with no public address. Mutation: make the validation refuse unconditionally,
# or drop `no_external_ip` from `worker_config`; this run then fails.
run "no_external_ip_with_both_remotes_is_admitted_and_reaches_the_pool" {
  command = plan

  variables {
    no_external_ip = true
    pull_through_remotes = {
      docker_hub = "projects/pool-plan-harness/locations/us-east4/repositories/qip-dev-docker-hub"
      crates_io  = "projects/pool-plan-harness/locations/us-east4/repositories/qip-dev-crates-io"
    }
  }

  assert {
    condition     = google_cloudbuild_worker_pool.pool.worker_config[0].no_external_ip == true
    error_message = "The pool was planned with a public address although no_external_ip was true."
  }

  assert {
    condition     = output.pull_through_remotes.crates_io == "projects/pool-plan-harness/locations/us-east4/repositories/qip-dev-crates-io"
    error_message = "The module does not report the remotes it was given."
  }
}

# The default is the pool that exists today: workers with addresses, no
# remotes. Nothing in an environment that sets neither changes. Mutation:
# default `no_external_ip` to true; this run then fails (and the first run's
# refusal is what stops any caller that relied on the default).
run "the_default_pool_has_public_addresses_and_names_no_remotes" {
  command = plan

  assert {
    condition     = google_cloudbuild_worker_pool.pool.worker_config[0].no_external_ip == false
    error_message = "The default pool has no public address; every existing caller would stop building."
  }

  assert {
    condition     = output.pull_through_remotes == null
    error_message = "The default pool names pull-through remotes nobody gave it."
  }
}

# One remote repository mirrors one upstream. Naming the same one for both
# leaves one upstream with no source and satisfies a check that only counts
# names. Mutation: delete the `docker_hub != crates_io` validation.
run "one_repository_named_for_both_remotes_is_refused" {
  command = plan

  variables {
    no_external_ip = true
    pull_through_remotes = {
      docker_hub = "projects/pool-plan-harness/locations/us-east4/repositories/qip-dev-mirror"
      crates_io  = "projects/pool-plan-harness/locations/us-east4/repositories/qip-dev-mirror"
    }
  }

  expect_failures = [var.pull_through_remotes]
}

# The remotes sit inside the build plane's project and region. A repository
# of another project is a route out of it. Mutation: delete the `startswith`
# validation.
run "a_remote_in_another_project_is_refused" {
  command = plan

  variables {
    pull_through_remotes = {
      docker_hub = "projects/another-project/locations/us-east4/repositories/qip-dev-docker-hub"
      crates_io  = "projects/pool-plan-harness/locations/us-east4/repositories/qip-dev-crates-io"
    }
  }

  expect_failures = [var.pull_through_remotes]
}
