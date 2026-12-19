# R12-GCP-10060 (decisions 33.150 and 33.452): the node and API connectivity
# tests are sourced by a reserved probe address and its network, not by
# instance name. Planned against mocks, `command = plan`, no credential. The
# preamble is execution-node-enable.tftest.hcl's, because a node needs the
# same bundle, roots and CA to plan at all.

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

# Values a mock cannot know at plan, fixed so the assertions read something:
# the networks the paths are sourced on. A probe address is computed and so
# unknown at plan; the tests assert that a test is sourced by one (the key is
# there) and not by an instance, which is what plan can show.
override_module {
  target = module.network
  outputs = {
    reflex_network_id     = "projects/node-plan-harness/global/networks/qip-dev-reflex"
    fabric_network_id     = "projects/node-plan-harness/global/networks/qip-dev-fabric"
    service_network_id    = "projects/node-plan-harness/global/networks/qip-dev-service"
    network_id            = "projects/node-plan-harness/global/networks/qip-dev-service"
    scout_vpc_id          = null
    console_egress_subnet = null
    engineering_vpc_name  = "qip-dev-engineering"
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

  # As committed in dev: declared, not enabled, image and allocation null.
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
    }
  }
}

# Off by default: a probe is a resource and a test an environment with
# nothing to probe should not plan. Fails if the flag stops gating them.
run "nothing_is_probed_by_default" {
  command = plan

  assert {
    condition     = length(google_compute_address.connectivity_probe) == 0 && length(local.connectivity_probe_tests) == 0
    error_message = "A probe address or test was planned with connectivity_probes_enabled false."
  }
}

# The API's path: one reserved address in the application-identity zone's
# subnet, on the service network, and ONE advisory reachable test (decision
# 33.452: no forbidden-path claim from an address no firewall tag governs).
# Mutations: source the test by instance; take the reflex network; restore the
# api-to-internet test.
run "the_api_path_is_sourced_by_a_reserved_address_and_its_network" {
  command = plan

  variables {
    connectivity_probes_enabled = true
  }

  assert {
    condition     = keys(google_compute_address.connectivity_probe) == ["api"]
    error_message = "Premise: the one probe address is not the API's, so nothing below is read."
  }

  assert {
    condition = (
      google_compute_address.connectivity_probe["api"].address_type == "INTERNAL"
      && google_compute_address.connectivity_probe["api"].region == "us-east4"
    )
    error_message = "The API's probe address is not an internal address in the application-identity zone's subnet."
  }

  assert {
    condition = (
      contains(keys(local.connectivity_probe_tests["api-to-google-apis"]), "source_ip")
      && !contains(keys(local.connectivity_probe_tests["api-to-google-apis"]), "source_instance")
      && local.connectivity_probe_tests["api-to-google-apis"].source_network == "projects/node-plan-harness/global/networks/qip-dev-service"
      && local.connectivity_probe_tests["api-to-google-apis"].expect == "reachable"
      && local.connectivity_probe_tests["api-to-google-apis"].evidence == "advisory"
    )
    error_message = "The API's test is not an advisory reachable test sourced by its probe address on the service network."
  }

  # Decision 33.452, the plan-time half: the API makes no forbidden-path
  # claim, because its source is not what the zone's tag-based rules govern.
  assert {
    condition     = !contains(keys(local.connectivity_probe_tests), "api-to-internet")
    error_message = "A forbidden-path test is sourced from the API's probe address, which no firewall tag governs (decision 33.452)."
  }
}

# The node's path: only where a node is provisioned, in its own subnet and on
# the Reflex network (GCP-009), never the service network.
run "a_provisioned_node_is_probed_from_its_own_subnet_on_the_reflex_network" {
  command = plan

  variables {
    connectivity_probes_enabled = true
    execution_nodes_enabled     = true
    execution_nodes = {
      "newyork-1" = {
        region                   = "us-east4"
        zone                     = "us-east4-a"
        subnet_cidr              = "10.67.0.0/20"
        machine_type             = "c4-highcpu-8"
        boot_image               = "projects/node-plan-harness/global/images/qip-execution-node-c4-highcpu-8-0123456789ab-r7"
        venues                   = { "simulated-1" = { cidr = "192.0.2.0/24", port = 443 } }
        region_allocation        = "1000000"
        default_pricing          = ""
        strategy_plan_path       = ""
        cross_region_mirror_path = ""
      }
    }
  }

  assert {
    condition     = toset(keys(google_compute_address.connectivity_probe)) == toset(["api", "node-newyork-1"])
    error_message = "The probes are not the API's and the one provisioned node's."
  }

  assert {
    condition = (
      contains(keys(local.connectivity_probe_tests["node-newyork-1-to-google-apis"]), "source_ip")
      && local.connectivity_probe_tests["node-newyork-1-to-google-apis"].source_network == "projects/node-plan-harness/global/networks/qip-dev-reflex"
      && local.connectivity_probe_tests["node-newyork-1-to-google-apis"].evidence == "advisory"
    )
    error_message = "The node's test is not an advisory test sourced from its own subnet on the Reflex network."
  }
}

# A declared node that is not provisioned has no subnet to probe from, so it
# has no probe. Fails if the probe follows `execution_nodes` instead of the
# modules that exist.
run "a_declared_but_unprovisioned_node_is_not_probed" {
  command = plan

  variables {
    connectivity_probes_enabled = true
  }

  assert {
    condition     = length(var.execution_nodes) == 1 && length(module.execution_node) == 0 && !contains(keys(google_compute_address.connectivity_probe), "node-newyork-1")
    error_message = "A node nobody provisioned was probed."
  }
}

# Decision 33.452 across every probe, node arm included: no probe-sourced test
# claims a forbidden path and every one is labelled advisory. This is the
# assertion that stops a later edit from putting an UNREACHABLE expectation
# back on an address, which would read as the rules holding.
run "no_probe_sourced_test_is_a_forbidden_path_claim" {
  command = plan

  variables {
    connectivity_probes_enabled = true
    execution_nodes_enabled     = true
    execution_nodes = {
      "newyork-1" = {
        region                   = "us-east4"
        zone                     = "us-east4-a"
        subnet_cidr              = "10.67.0.0/20"
        machine_type             = "c4-highcpu-8"
        boot_image               = "projects/node-plan-harness/global/images/qip-execution-node-c4-highcpu-8-0123456789ab-r7"
        venues                   = { "simulated-1" = { cidr = "192.0.2.0/24", port = 443 } }
        region_allocation        = "1000000"
        default_pricing          = ""
        strategy_plan_path       = ""
        cross_region_mirror_path = ""
      }
    }
  }

  assert {
    condition     = length(local.connectivity_probe_tests) == 2
    error_message = "Premise: the API and the one node were not both probed, so the loop below reads too little."
  }

  assert {
    condition     = alltrue([for t in values(local.connectivity_probe_tests) : t.expect == "reachable" && t.evidence == "advisory"])
    error_message = "A probe-sourced test is not advisory and reachable-only (decision 33.452)."
  }
}

# Decision 33.463: the 10060 patch alone (probes on, no broker, no ledger)
# plans no governed forbidden path. The advisory probes claim none, and the
# machines' own `-to-internet` tests do not exist until the machines do, so the
# post-deploy reader's "a governed UNREACHABLE must be read wherever a machine
# exists" has nothing to require here. This run records that fact; it is not a
# proof the path is closed. Mutation: give a probe an unreachable expectation,
# or build a `-to-internet` test with no machine; this run then fails.
run "the_probe_patch_alone_plans_no_governed_forbidden_path" {
  command = plan

  variables {
    connectivity_probes_enabled = true
  }

  assert {
    condition     = length(local.connectivity_sources) == 0 && length(local.connectivity_probe_tests) > 0
    error_message = "Premise: no machine should exist and the API probe should."
  }

  assert {
    condition     = length([for t in values(local.connectivity_tests) : t if t.expect == "unreachable"]) == 0
    error_message = "A forbidden-path (unreachable) test is planned with no broker or ledger machine to source it (decision 33.463)."
  }
}

# The root gate: probes enabled with nothing to probe from is refused, naming
# the variable, before any module is evaluated. The admitting twins are the
# API and node runs above (the zone declared; a provisioned node), so a
# validation that refused every enablement would fail them. Mutation: delete
# the validation; this run then plans on to a catalogue precondition and fails.
run "probes_with_no_zone_and_no_provisioned_node_are_refused" {
  command = plan

  variables {
    connectivity_probes_enabled = true
    trust_zones = {
      "cognition" = { region = "us-east4", subnet_cidr = "10.0.33.0/24" }
    }
  }

  # Removing the application-identity zone also trips the catalogue's own
  # placement checks (no workload can be placed without it), and those are named
  # beside the gate under test so that the run fails only on a failure nobody
  # listed. The probe gate is the one this run exists for: it is the entry that
  # is missing when the validation is deleted.
  expect_failures = [
    var.connectivity_probes_enabled,
    terraform_data.identities_are_placed,
    terraform_data.catalogue_is_placed,
  ]
}
