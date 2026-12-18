# R12-GCP-8035 (decisions 33.153, 33.174): production declares three
# execution regions -- Americas, Europe, APAC -- and enables none of them.
#
# The three-node entry here is the one the prod tfvars patch
# (docs/blueprint/lanes/wave1204-B132-R12-GCP-8035-prod-regions-protected.patch)
# commits, copied field for field because `terraform test` cannot read a
# tfvars file. A harness that proves only that the declaration plans proves
# little, so per ADR 0069 it proves both halves: the declaration is admitted
# and creates nothing while the flag is off; and the flag cannot be flipped on
# for it while any node still lacks its baked image or its chosen allocation,
# which is how the regions stay "re-chosen from the dev node's measured venue
# RTT, market-data RTT and residency before any node outside us-east4 is
# enabled" -- nothing here can be enabled by accident.
#
# The environment is `dev` in the fixture because the artefact-bundle gate
# above is environment-sensitive and this harness is about the node map, not
# that gate. Mutations are listed beside each run.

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

  # Three nodes, one per region; every image and allocation null as committed.
  execution_nodes = {
    "newyork-1" = {
      region       = "us-east4"
      zone         = "us-east4-a"
      subnet_cidr  = "10.67.0.0/20"
      machine_type = "c4-highcpu-8"
      boot_image   = null
      venues = {
        "simulated-1" = { cidr = "192.0.2.0/24", port = 443 }
      }
      create_egress_nat        = false
      region_allocation        = null
      default_pricing          = ""
      strategy_plan_path       = ""
      cross_region_mirror_path = ""
      peer_mesh                = null
    }
    "london-1" = {
      region       = "europe-west2"
      zone         = "europe-west2-a"
      subnet_cidr  = "10.68.0.0/20"
      machine_type = "c4-highcpu-8"
      boot_image   = null
      venues = {
        "simulated-1" = { cidr = "192.0.2.0/24", port = 443 }
      }
      create_egress_nat        = false
      region_allocation        = null
      default_pricing          = ""
      strategy_plan_path       = ""
      cross_region_mirror_path = ""
      peer_mesh                = null
    }
    "tokyo-1" = {
      region       = "asia-northeast1"
      zone         = "asia-northeast1-a"
      subnet_cidr  = "10.69.0.0/20"
      machine_type = "c4-highcpu-8"
      boot_image   = null
      venues = {
        "simulated-1" = { cidr = "192.0.2.0/24", port = 443 }
      }
      create_egress_nat        = false
      region_allocation        = null
      default_pricing          = ""
      strategy_plan_path       = ""
      cross_region_mirror_path = ""
      peer_mesh                = null
    }
  }
}

# The declaration plans, and plans no node while the flag is off. Mutation:
# make the root's for_each unconditional on var.execution_nodes -- the three
# declared entries then reach the module with null images and this run fails.
run "three_declared_regions_plan_no_node_while_the_flag_is_off" {
  command = plan

  assert {
    condition     = var.execution_nodes_enabled == false
    error_message = "premise: the committed default, the flag off"
  }

  assert {
    condition     = length(var.execution_nodes) == 3
    error_message = "premise: three nodes are declared; with fewer, 'nothing planned' proves less"
  }

  assert {
    condition     = toset([for n in values(var.execution_nodes) : n.region]) == toset(["us-east4", "europe-west2", "asia-northeast1"])
    error_message = "the declared regions are not the Americas, Europe and APAC choices of decision 33.153"
  }

  assert {
    condition     = length(module.execution_node) == 0
    error_message = "a node was planned with execution_nodes_enabled false; declaring a region must not provision it"
  }
}

# Refused: the flag on with an allocation chosen for every region but no baked
# image. Isolates the boot_image check: with allocations set it is the only
# validation that can fire. Mutation: make the boot_image check in
# execution-nodes-enabled.tf `true`.
run "enabling_the_three_regions_with_no_baked_images_is_refused" {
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
        region_allocation        = "1000000"
        default_pricing          = ""
        strategy_plan_path       = ""
        cross_region_mirror_path = ""
        peer_mesh                = null
      }
      "tokyo-1" = {
        region                   = "asia-northeast1"
        zone                     = "asia-northeast1-a"
        subnet_cidr              = "10.69.0.0/20"
        machine_type             = "c4-highcpu-8"
        boot_image               = null
        venues                   = { "simulated-1" = { cidr = "192.0.2.0/24", port = 443 } }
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

# Refused: the flag on with an image for every region but no chosen allocation.
# Isolates the allocation check. Mutation: make the region_allocation check in
# execution-nodes-enabled.tf admit null.
run "enabling_the_three_regions_with_no_chosen_allocation_is_refused" {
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
        region_allocation        = null
        default_pricing          = ""
        strategy_plan_path       = ""
        cross_region_mirror_path = ""
        peer_mesh                = null
      }
      "tokyo-1" = {
        region                   = "asia-northeast1"
        zone                     = "asia-northeast1-a"
        subnet_cidr              = "10.69.0.0/20"
        machine_type             = "c4-highcpu-8"
        boot_image               = "projects/node-plan-harness/global/images/qip-execution-node-c4-highcpu-8-0123456789ab-r7"
        venues                   = { "simulated-1" = { cidr = "192.0.2.0/24", port = 443 } }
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

# Refused: two regions sharing one subnet range route to whichever subnet was
# created first. Mutation: delete the distinct-subnet validation.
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
