# Where the risk brain runs, planned (R12-GCP-8106, ADR 0114 Amendment 1).
#
# The requirement placed the risk brain in a GKE pool. ADR 0024 refuses the
# pool, and ADR 0114 Amendment 1 scores the capability on the runtime of
# record: a warm Cloud Run service in the environment's region. The workload
# is `deepbrain` (it runs SIMULATE's stress over the book it holds), and
# "warm" is its catalogue entry's floor of one instance, with a ceiling of
# one because a second instance is a second writer of the same chain.
#
# Nothing planned that. The catalogue stated the bounds and the region
# reached the module, and no plan asserted either, so an entry edited to a
# floor of zero (a brain that retires on its first idle minute and never
# runs again) or a module call handed a literal region planned exactly as
# before. These runs plan both facts.
#
# Both halves, as every harness here must show (ADR 0069). Admitting: the
# first run plans the brain in the stated region with the floor and ceiling
# at one; the second states another region and the same plan follows it, so
# the first is reading the variable and not a constant that happens to
# agree. Refusing: an environment that declares no `cognition` zone has
# nowhere to place the brain, and the last run shows the plan stops there
# rather than planning a workload with no subnet, no tag and no rule.
# The scale-to-zero workload beside it (`api`) is asserted as the contrast,
# so "one" is a fact about this entry and not about every entry.
#
# What this does not prove: anything about Google. The providers are mocked
# and every run is `command = plan`. The Cloud Run service itself is Config
# Connector's (ADR 0036); `qip-acceptance`'s `gitops` suite holds each
# environment's manifest to the catalogue's bounds, and its
# `risk_brain_placement` suite holds the manifest's location to the region
# the environment's tfvars state.

mock_provider "google" {}
mock_provider "google-beta" {}

variables {
  project_id        = "risk-brain-placement-harness"
  project_number    = 123456789012
  environment       = "dev"
  owner             = "platform"
  github_repository = "example/example"
  region            = "us-east4"

  trust_zones = {
    "application-identity" = { region = "us-east4", subnet_cidr = "10.0.32.0/24" }
    "cognition"            = { region = "us-east4", subnet_cidr = "10.0.33.0/24" }
    "intelligence"         = { region = "us-east4", subnet_cidr = "10.0.34.0/24" }
    "management"           = { region = "us-east4", subnet_cidr = "10.0.35.0/24" }
  }
}

run "the_risk_brain_plans_as_one_warm_cloud_run_service_in_the_stated_region" {
  command = plan

  override_module {
    target = module.ai
    outputs = {
      training_bucket         = "harness-training"
      metadata_store_id       = "projects/risk-brain-placement-harness/locations/us-east4/metadataStores/harness"
      serving_endpoint_id     = null
      reachable_by_this_build = false
    }
  }
  override_module {
    target = module.evidence
    outputs = {
      bucket_name       = "harness-evidence"
      bucket_url        = "gs://harness-evidence"
      encryption_key_id = "projects/risk-brain-placement-harness/locations/us-east4/keyRings/harness/cryptoKeys/evidence"
    }
  }

  assert {
    # Premise: the brain is in the catalogue and in the plan's output, or
    # every assertion below would be about a workload that does not exist.
    condition = (
      contains(keys(local.cloud_run_catalogue), "deepbrain")
      && contains(keys(output.cloud_run_services), "deepbrain")
    )
    error_message = "the catalogue or the plan no longer holds deepbrain, so this harness is asserting about a workload that does not exist"
  }
  assert {
    condition     = output.cloud_run_services["deepbrain"].uri == "https://qip-dev-deepbrain-123456789012.us-east4.run.app"
    error_message = "deepbrain does not plan as a Cloud Run service in the stated region us-east4; its planned address is not the one Cloud Run gives that service there"
  }
  assert {
    condition     = local.cloud_run_catalogue["deepbrain"].min_instances == 1
    error_message = "deepbrain's floor is not one instance: a floor of zero is a risk brain that retires when idle, and nothing requests it, so it never runs again"
  }
  assert {
    condition     = local.cloud_run_catalogue["deepbrain"].max_instances == 1
    error_message = "deepbrain's ceiling is not one instance: a second instance is a second writer of the same hash-chained log"
  }
  assert {
    # The contrast: the bound is this entry's, not every entry's.
    condition     = local.cloud_run_catalogue["api"].min_instances == 0
    error_message = "premise: the api scales to zero, so a floor of one is a fact about deepbrain and not about the catalogue"
  }
  assert {
    condition     = output.cloud_run_services["deepbrain"].trust_zone == "cognition"
    error_message = "deepbrain does not attach through the cognition zone"
  }
}

run "another_stated_region_moves_the_plan_with_it" {
  command = plan

  variables {
    region = "europe-west2"
    trust_zones = {
      "application-identity" = { region = "europe-west2", subnet_cidr = "10.0.32.0/24" }
      "cognition"            = { region = "europe-west2", subnet_cidr = "10.0.33.0/24" }
      "intelligence"         = { region = "europe-west2", subnet_cidr = "10.0.34.0/24" }
      "management"           = { region = "europe-west2", subnet_cidr = "10.0.35.0/24" }
    }
  }

  override_module {
    target = module.ai
    outputs = {
      training_bucket         = "harness-training"
      metadata_store_id       = "projects/risk-brain-placement-harness/locations/europe-west2/metadataStores/harness"
      serving_endpoint_id     = null
      reachable_by_this_build = false
    }
  }
  override_module {
    target = module.evidence
    outputs = {
      bucket_name       = "harness-evidence"
      bucket_url        = "gs://harness-evidence"
      encryption_key_id = "projects/risk-brain-placement-harness/locations/europe-west2/keyRings/harness/cryptoKeys/evidence"
    }
  }

  assert {
    condition     = output.cloud_run_services["deepbrain"].uri == "https://qip-dev-deepbrain-123456789012.europe-west2.run.app"
    error_message = "with region europe-west2 stated, deepbrain still plans somewhere else; the plan is not reading the region the environment states"
  }
}

# --- the refusing half -------------------------------------------------------

run "an_environment_with_no_cognition_zone_has_nowhere_to_place_the_risk_brain" {
  command = plan

  variables {
    trust_zones = {
      "application-identity" = { region = "us-east4", subnet_cidr = "10.0.32.0/24" }
      "intelligence"         = { region = "us-east4", subnet_cidr = "10.0.34.0/24" }
      "management"           = { region = "us-east4", subnet_cidr = "10.0.35.0/24" }
    }
  }

  # Two refusals of one mistake, both expected, for the reason
  # `zone-identities.tftest.hcl` gives: the catalogue's guard refuses the
  # workload whose zone is undeclared, and the identity guard refuses the
  # brain's service account, which would otherwise sit in no zone's grant
  # list. Listing one alone reports the other as an unexpected error.
  expect_failures = [
    terraform_data.catalogue_is_placed,
    terraform_data.identities_are_placed,
  ]
}
