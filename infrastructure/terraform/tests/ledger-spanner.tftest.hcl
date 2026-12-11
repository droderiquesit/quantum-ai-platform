# R12-LEDGER-8132 and 8137: the ledger of record's instance, planned from the
# root as an environment with `enable_spanner = true` plans it. The harness
# is fabric.tftest.hcl's, in us-east4, the one region the ledger is placed in.
#
# Mocked providers and `command = plan` throughout: no credential, no
# project, nothing created. The three module overrides are the ones every
# root harness here carries, for `for_each` inputs a mock cannot know; none
# is on the ledger's path. A mocked plan is not the plan of a committed
# environment, which needs the dev patch applied and `infra.yml`'s plan read
# by a person (decision 33.170); this is what makes that plan's answer
# predictable and a regression in it a failed test.

mock_provider "google" {}
mock_provider "google-beta" {}

override_module {
  target = module.ai
  outputs = {
    training_bucket         = "harness-training"
    metadata_store_id       = "projects/ledger-plan-harness/locations/us-east4/metadataStores/harness"
    serving_endpoint_id     = null
    reachable_by_this_build = false
  }
}

override_module {
  target = module.evidence
  outputs = {
    bucket_name       = "harness-evidence"
    bucket_url        = "gs://harness-evidence"
    encryption_key_id = "projects/ledger-plan-harness/locations/us-east4/keyRings/harness/cryptoKeys/evidence"
  }
}

override_module {
  target = module.registry
  outputs = {
    repository_id   = "projects/ledger-plan-harness/locations/us-east4/repositories/harness"
    repository_name = "harness"
    image_prefix    = "us-east4-docker.pkg.dev/ledger-plan-harness/harness"
  }
}


variables {
  project_id        = "ledger-plan-harness"
  project_number    = 123456789012
  environment       = "dev"
  region            = "us-east4"
  regions           = ["us-east4"]
  owner             = "platform"
  github_repository = "example/example"

  trust_zones = {
    "application-identity" = { region = "us-east4", subnet_cidr = "10.0.32.0/24" }
    "cognition"            = { region = "us-east4", subnet_cidr = "10.0.33.0/24" }
    "intelligence"         = { region = "us-east4", subnet_cidr = "10.0.34.0/24" }
    "management"           = { region = "us-east4", subnet_cidr = "10.0.35.0/24" }
    "control-fabric"       = { region = "us-east4", subnet_cidr = "10.0.36.0/24" }
    "ledger"               = { region = "us-east4", subnet_cidr = "10.0.38.0/24" }
  }

  # Both machines own their sockets and speak mutual TLS on CA Service
  # certificates (ADR 0112), with the pinned Google roots baked beside the
  # binary; set for every run so each refusal below fails on its own check,
  # and nulled by the run proving that one.
  certificate_authority = {
    location     = "us-east4"
    organization = "Algorik"
  }
  google_tls_roots_file = "infrastructure/terraform/tests/fixtures/harness-roots.pem"
}


# Every committed environment has Spanner off today: nothing is planned, and
# the output says so rather than describing an instance that does not exist.
run "no_ledger_instance_is_planned_while_spanner_is_off" {
  command = plan

  variables {
    enable_spanner = false
  }

  assert {
    condition     = module.data.spanner_instance_plan == null
    error_message = "A ledger instance was planned with enable_spanner false."
  }
}

# The dev patch's value (docs/blueprint/lanes/wave1204-B80-R12-LEDGER-10041-
# enable-spanner-protected.patch): the ledger is Enterprise Plus on nam3, a
# multi-region configuration, which is the external-consistency contract the
# ledger of record is placed on Spanner for (ADR 0113, ADR 0394).
# Mutations: `edition = "ENTERPRISE"`; nam3 replaced by `regional-us-east4`
# in local.spanner_placements.
run "the_ledger_instance_is_enterprise_plus_on_the_nam3_multi_region" {
  command = plan

  variables {
    enable_spanner = true
  }

  assert {
    condition     = module.data.spanner_instance_plan != null
    error_message = "Premise: no ledger instance was planned with enable_spanner true."
  }

  assert {
    condition     = module.data.spanner_instance_plan.edition == "ENTERPRISE_PLUS"
    error_message = "The ledger instance is not Enterprise Plus."
  }

  assert {
    condition     = module.data.spanner_instance_plan.config == "nam3"
    error_message = "The ledger instance is not on the nam3 multi-region configuration."
  }
}

# R12-LEDGER-8137, decisions 33.121 and 33.169: managed autoscaling with a
# floor sized for the close, pinned min = max = 1000 processing units — the
# floor is the funded node and the ceiling admits no autoscale-up. Mutation: raise `spanner_max_processing_units`' default
# in modules/data/variables.tf to 2000.
run "the_ledger_instance_is_pinned_at_one_node_with_no_autoscale_up" {
  command = plan

  variables {
    enable_spanner = true
  }

  assert {
    condition     = module.data.spanner_instance_plan != null
    error_message = "Premise: no ledger instance was planned with enable_spanner true."
  }

  assert {
    condition     = module.data.spanner_instance_plan.min_processing_units == 1000
    error_message = "The ledger's autoscaling floor is not the funded 1000 processing units."
  }

  assert {
    condition     = module.data.spanner_instance_plan.max_processing_units == 1000
    error_message = "The ledger's autoscaler may scale above the funded node (decision 33.169: min = max = 1000)."
  }
}

# The refusing half: a ledger writer with no Spanner to commit to is refused
# at plan, because the deployed binary refuses a local store (ADR 0113 §1).
run "a_ledger_writer_with_spanner_off_is_refused" {
  command = plan

  variables {
    enable_spanner = false
    trust_zones = {
      "application-identity" = { region = "us-east4", subnet_cidr = "10.0.32.0/24" }
      "cognition"            = { region = "us-east4", subnet_cidr = "10.0.33.0/24" }
      "intelligence"         = { region = "us-east4", subnet_cidr = "10.0.34.0/24" }
      "management"           = { region = "us-east4", subnet_cidr = "10.0.35.0/24" }
      "ledger"               = { region = "us-east4", subnet_cidr = "10.0.38.0/24" }
    }
    ledgerd = {
      zone             = "us-east4-a"
      boot_image       = "projects/ledger-plan-harness/global/images/qip-ledgerd-20261011"
      internal_address = "10.0.38.10"
      account_id       = "paper-book"
    }
  }

  expect_failures = [terraform_data.ledgerd_is_placed]
}
