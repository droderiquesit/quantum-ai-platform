# R12-GCP-8035 (decisions 33.153, 33.174): production declares two of its
# three execution regions -- Americas and Europe -- and enables none of them.
# The third, APAC (tokyo-1, asia-northeast1), is NOT declared: the committed
# data-residency guard (R12-GOV-10004, `infrastructure.rs`
# `no_data_bearing_resource_sits_in_global_or_outside_the_united_states_and_european_union`)
# refuses any `region` outside the United States and European Union in a
# tfvars, and an execution node's journal is data-bearing. Declaring it needs a
# residency ruling nobody has made; the proposed ruling is in the lane record,
# and the most restrictive reading is built meanwhile.
#
# The entry here is the one the prod tfvars patch
# (docs/blueprint/lanes/wave1204-B132-R12-GCP-8035-prod-regions-protected.patch)
# commits, copied field for field because `terraform test` cannot read a
# tfvars file. Per ADR 0069 the harness proves both halves: the declaration is
# admitted and creates nothing while the flag is off; and the flag cannot be
# flipped on for it while a node lacks its baked image or its chosen
# allocation, so the regions stay "re-chosen from the dev node's measured
# venue RTT, market-data RTT and residency before any node outside us-east4 is
# enabled". The environment is `dev` in the fixture because the
# artefact-bundle gate above is environment-sensitive and this harness is
# about the node map. Mutations are listed beside each run.

mock_provider "google" {}
mock_provider "google-beta" {}

override_module {
  target = module.ai
  outputs = {
    training_bucket         = "harness-training"
    metadata_store_id       = "projects/node-plan-harness/locations/us-east4/metadataStores/harness"
    serving_endpoint_id     = null
    reachable_by_this_build = false
  }
}

override_module {
  target = module.evidence
  outputs = {
    bucket_name       = "harness-evidence"
    bucket_url        = "gs://harness-evidence"
    encryption_key_id = "projects/node-plan-harness/locations/us-east4/keyRings/harness/cryptoKeys/evidence"
  }
}

override_module {
  target = module.registry
  outputs = {
    repository_id   = "projects/node-plan-harness/locations/us-east4/repositories/harness"
    repository_name = "harness"
    image_prefix    = "us-east4-docker.pkg.dev/node-plan-harness/harness"
  }
}

variables {
  project_id        = "node-plan-harness"
  project_number    = 123456789012
  environment       = "dev"
  owner             = "platform"
  region            = "us-east4"
  github_repository = "example/example"

  # The zones dev declares, so the catalogue's placement preconditions pass
  # and a run fails only on what it is about. None overlaps the node's /20.
  trust_zones = {
    "application-identity" = { region = "us-east4", subnet_cidr = "10.0.32.0/24" }
    "cognition"            = { region = "us-east4", subnet_cidr = "10.0.33.0/24" }
    "intelligence"         = { region = "us-east4", subnet_cidr = "10.0.34.0/24" }
    "management"           = { region = "us-east4", subnet_cidr = "10.0.35.0/24" }
  }

  # What every node needs beside it (ADR 0110, ADR 0112): the keys and the
  # committed bundle it verifies against, the pinned Google roots, and the CA
  # its certificate is issued from — set for every run so each refusal below
  # fails on its own validation alone; the run that proves this one's refusal
  # sets them null. The bundle and roots are the harness fixtures.
  artefact_signing = {
    bundle_not_after = "2099-01-01T00:00:00Z"
  }
  artefact_trust_bundle_file = "infrastructure/terraform/tests/fixtures/node-harness-bundle.json"
  google_tls_roots_file      = "infrastructure/terraform/tests/fixtures/harness-roots.pem"
  certificate_authority = {
    location     = "us-east4"
    organization = "Algorik"
  }

  execution_nodes = {
    "newyork-1" = {
      region                   = "us-east4"
      zone                     = "us-east4-a"
      subnet_cidr              = "10.67.0.0/20"
      machine_type             = "c4-highcpu-8"
      boot_image               = null
      venues                   = { "simulated-1" = { cidr = "192.0.2.0/24", port = 443 } }
      create_egress_nat        = false
      region_allocation        = null
      default_pricing          = ""
      strategy_plan_path       = ""
      cross_region_mirror_path = ""
      peer_mesh                = null
    }
    "london-1" = {
      region                   = "europe-west2"
      zone                     = "europe-west2-a"
      subnet_cidr              = "10.68.0.0/20"
      machine_type             = "c4-highcpu-8"
      boot_image               = null
      venues                   = { "simulated-1" = { cidr = "192.0.2.0/24", port = 443 } }
      create_egress_nat        = false
      region_allocation        = null
      default_pricing          = ""
      strategy_plan_path       = ""
      cross_region_mirror_path = ""
      peer_mesh                = null
    }
  }
}

# Mutation: make the root's for_each unconditional on var.execution_nodes.
run "two_declared_regions_plan_no_node_while_the_flag_is_off" {
  command = plan

  assert {
    condition     = var.execution_nodes_enabled == false
    error_message = "premise: the committed default, the flag off"
  }

  assert {
    condition     = length(var.execution_nodes) == 2
    error_message = "premise: two nodes are declared; with fewer, 'nothing planned' proves less"
  }

  assert {
    condition     = toset([for n in values(var.execution_nodes) : n.region]) == toset(["us-east4", "europe-west2"])
    error_message = "the declared regions are not the Americas and Europe choices of decision 33.153; APAC is held for the residency ruling"
  }

  assert {
    condition     = length(module.execution_node) == 0
    error_message = "a node was planned with execution_nodes_enabled false; declaring a region must not provision it"
  }
}

# Allocations chosen, images not: isolates the boot_image check. Mutation:
# make the boot_image check in execution-nodes-enabled.tf `true`.
run "enabling_the_two_regions_with_no_baked_images_is_refused" {
  command = plan

  variables {
    execution_nodes_enabled = true
    execution_nodes = {
      "newyork-1" = {
        region                   = "us-east4"
        zone                     = "us-east4-a"
        subnet_cidr              = "10.67.0.0/20"
        machine_type             = "c4-highcpu-8"
        boot_image               = null
        venues                   = { "simulated-1" = { cidr = "192.0.2.0/24", port = 443 } }
        create_egress_nat        = false
        region_allocation        = "1000000"
        default_pricing          = ""
        strategy_plan_path       = ""
        cross_region_mirror_path = ""
        peer_mesh                = null
      }
      "london-1" = {
        region                   = "europe-west2"
        zone                     = "europe-west2-a"
        subnet_cidr              = "10.68.0.0/20"
        machine_type             = "c4-highcpu-8"
        boot_image               = null
        venues                   = { "simulated-1" = { cidr = "192.0.2.0/24", port = 443 } }
        create_egress_nat        = false
        region_allocation        = "1000000"
        default_pricing          = ""
        strategy_plan_path       = ""
        cross_region_mirror_path = ""
        peer_mesh                = null
      }
    }
  }

  expect_failures = [var.execution_nodes_enabled]
}

# Images chosen, allocations not: isolates the allocation check. Mutation:
# make the region_allocation check admit null.
run "enabling_the_two_regions_with_no_chosen_allocation_is_refused" {
  command = plan

  variables {
    execution_nodes_enabled = true
    execution_nodes = {
      "newyork-1" = {
        region                   = "us-east4"
        zone                     = "us-east4-a"
        subnet_cidr              = "10.67.0.0/20"
        machine_type             = "c4-highcpu-8"
        boot_image               = "projects/node-plan-harness/global/images/qip-execution-node-c4-highcpu-8-0123456789ab-r7"
        venues                   = { "simulated-1" = { cidr = "192.0.2.0/24", port = 443 } }
        create_egress_nat        = false
        region_allocation        = null
        default_pricing          = ""
        strategy_plan_path       = ""
        cross_region_mirror_path = ""
        peer_mesh                = null
      }
      "london-1" = {
        region                   = "europe-west2"
        zone                     = "europe-west2-a"
        subnet_cidr              = "10.68.0.0/20"
        machine_type             = "c4-highcpu-8"
        boot_image               = "projects/node-plan-harness/global/images/qip-execution-node-c4-highcpu-8-0123456789ab-r7"
        venues                   = { "simulated-1" = { cidr = "192.0.2.0/24", port = 443 } }
        create_egress_nat        = false
        region_allocation        = null
        default_pricing          = ""
        strategy_plan_path       = ""
        cross_region_mirror_path = ""
        peer_mesh                = null
      }
    }
  }

  expect_failures = [var.execution_nodes_enabled]
}

# Two regions sharing one subnet range route to whichever was created first.
# Mutation: delete the distinct-subnet validation.
run "two_regions_sharing_a_subnet_range_are_refused" {
  command = plan

  variables {
    execution_nodes = {
      "newyork-1" = {
        region                   = "us-east4"
        zone                     = "us-east4-a"
        subnet_cidr              = "10.67.0.0/20"
        machine_type             = "c4-highcpu-8"
        boot_image               = null
        venues                   = { "simulated-1" = { cidr = "192.0.2.0/24", port = 443 } }
        create_egress_nat        = false
        region_allocation        = null
        default_pricing          = ""
        strategy_plan_path       = ""
        cross_region_mirror_path = ""
        peer_mesh                = null
      }
      "london-1" = {
        region                   = "europe-west2"
        zone                     = "europe-west2-a"
        subnet_cidr              = "10.67.0.0/20"
        machine_type             = "c4-highcpu-8"
        boot_image               = null
        venues                   = { "simulated-1" = { cidr = "192.0.2.0/24", port = 443 } }
        create_egress_nat        = false
        region_allocation        = null
        default_pricing          = ""
        strategy_plan_path       = ""
        cross_region_mirror_path = ""
        peer_mesh                = null
      }
    }
  }

  expect_failures = [var.execution_nodes]
}
