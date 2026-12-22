# R12-GCP-10060: the root declares Connectivity Tests for the machines that
# exist, and for nothing else.
#
# The module was built and tested on its own and nothing instantiated it, so
# no plan of any environment could ever show a test. The root now builds the
# map from the fabric and ledger modules' outputs. These runs hold three
# things: the map is empty while neither machine is declared (a test for a
# path nobody has is the thing the owner's ruling refuses), a declared
# machine gets an intended and a forbidden path, and the intended path's
# destination is the range the zone's own egress rule admits.
#
# Mocked providers and `command = plan` throughout: no credential, no
# project, nothing created. The three module overrides are the ones every
# root harness here carries.

mock_provider "google" {}
mock_provider "google-beta" {}

override_module {
  target = module.ai
  outputs = {
    training_bucket         = "harness-training"
    metadata_store_id       = "projects/connectivity-plan-harness/locations/us-east4/metadataStores/harness"
    serving_endpoint_id     = null
    reachable_by_this_build = false
  }
}

override_module {
  target = module.evidence
  outputs = {
    bucket_name       = "harness-evidence"
    bucket_url        = "gs://harness-evidence"
    encryption_key_id = "projects/connectivity-plan-harness/locations/us-east4/keyRings/harness/cryptoKeys/evidence"
  }
}

override_module {
  target = module.registry
  outputs = {
    repository_id   = "projects/connectivity-plan-harness/locations/us-east4/repositories/harness"
    repository_name = "harness"
    image_prefix    = "us-east4-docker.pkg.dev/connectivity-plan-harness/harness"
  }
}

# The ledger's database, as modules/data publishes it under enable_spanner.
# Overridden rather than planned because this harness keeps the root's
# default region, where modules/data refuses a Spanner instance (ADR 0393),
# and what these runs prove is the fabric and the ledger machine, not the
# instance; tests/ledger-spanner.tftest.hcl plans the instance itself in the
# one region it is placed in.
override_module {
  target = module.data
  outputs = {
    spanner_instance            = "qip-dev-global"
    spanner_database            = "positions"
    spanner_fabric_log_database = "fabric_log"
  }
}

variables {
  # A deployed qip-ledgerd commits to Spanner and refuses a local store
  # (ADR 0113), and the root refuses a ledger with Spanner off, so every run
  # that names a ledger needs it on. Set here rather than per run so each
  # refusal below still fails on its own check.
  enable_spanner = true

  project_id        = "connectivity-plan-harness"
  project_number    = 123456789012
  environment       = "dev"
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

  certificate_authority = {
    location     = "us-east4"
    organization = "Algorik"
  }
  google_tls_roots_file = "infrastructure/terraform/tests/fixtures/harness-roots.pem"
}

# Nothing to test, so nothing is declared. Fails if the root declares a path
# from anything but a machine a module created.
run "no_connectivity_test_is_planned_while_no_broker_or_ledger_is_declared" {
  command = plan

  assert {
    condition     = length(module.event_fabric_broker) == 0 && length(module.ledgerd) == 0
    error_message = "Premise: this run declares neither machine."
  }

  # R12-SEC-10013 (reader r72): the API is on even here, with broker and
  # ledgerd null, because the crawler probe tests from Cloud Run revisions
  # that exist in every environment. Fails if the root gates it on the two
  # machines again, which left dev's probe needing a hand-run enable.
  assert {
    condition     = var.event_fabric_broker == null && var.ledgerd == null && contains(keys(module.services.enabled), "networkmanagement.googleapis.com")
    error_message = "The Network Management API is not enabled with broker and ledgerd null; the crawler probe in this environment would need a hand-run enable."
  }

  assert {
    condition     = length(module.connectivity_tests.intents) == 0
    error_message = "A connectivity test is planned with no machine to test from: ${jsonencode(module.connectivity_tests.intents)}"
  }
}

# A broker and a ledger each get the path they need and the path they must
# not have. Fails if either machine is left out of the map, if either half
# of a pair is dropped, or if an intent is flipped.
run "a_declared_broker_and_ledger_each_get_an_intended_and_a_forbidden_path" {
  command = plan

  variables {
    event_fabric_broker = {
      zone             = "europe-west2-a"
      boot_image       = "projects/connectivity-plan-harness/global/images/qip-fabricd-20261011"
      internal_address = "10.0.36.10"
      dns_domain       = "fabric.qip-dev.internal"
    }
    ledgerd = {
      zone             = "us-east4-a"
      boot_image       = "projects/connectivity-plan-harness/global/images/qip-ledgerd-20261011"
      internal_address = "10.0.38.10"
      account_id       = "paper-book"
    }
  }

  assert {
    condition     = length(module.event_fabric_broker) == 1 && length(module.ledgerd) == 1
    error_message = "Premise: both machines are planned."
  }

  # The API the tests are written through is on wherever a test is declared.
  assert {
    condition     = contains(keys(module.services.enabled), "networkmanagement.googleapis.com")
    error_message = "Connectivity tests are planned and networkmanagement.googleapis.com is not enabled; the apply would fail on the first test."
  }

  assert {
    condition = tomap(module.connectivity_tests.intents) == tomap({
      "broker-10-0-36-10-to-google-apis" = "reachable"
      "broker-10-0-36-10-to-internet"    = "unreachable"
      "ledger-to-google-apis"            = "reachable"
      "ledger-to-internet"               = "unreachable"
    })
    error_message = "The planned connectivity tests are not one intended and one forbidden path for each machine: ${jsonencode(module.connectivity_tests.intents)}"
  }

  # The intended path ends where the zone's Google-API egress rule points,
  # read from the same module that writes the rule. A second copy of the
  # range here could drift from the rule and test a path nothing opens.
  assert {
    condition = alltrue([
      for name, expect in module.connectivity_tests.intents :
      local.connectivity_tests[name].destination_ip == cidrhost(module.trust_zones.google_apis_range, 0)
      if expect == "reachable"
    ]) && module.trust_zones.google_apis_range == "199.36.153.4/30"
    error_message = "An intended path does not end at the first address of the range the trust zones admit Google APIs on."
  }

  # The forbidden path ends outside every range any zone may reach.
  assert {
    condition = alltrue([
      for name, expect in module.connectivity_tests.intents :
      local.connectivity_tests[name].destination_ip == "1.1.1.1" && local.connectivity_tests[name].port == 443
      if expect == "unreachable"
    ])
    error_message = "A forbidden path does not end at the public address the deny-all egress rule refuses."
  }

  # Every machine's test leaves it by name, never a bare address: the zone's
  # rules apply by network tag, and an address carries none. The node and API
  # paths are the exception decision 33.150 rules: they have no name to give,
  # and are sourced by a reserved probe address and its network instead
  # (tests/connectivity-probes.tftest.hcl holds those).
  assert {
    condition     = alltrue([for name, test in local.connectivity_tests : try(test.source_ip, null) == null if !contains(keys(local.connectivity_probe_tests), name)])
    error_message = "A connectivity test names its source by address; the firewall rules it is meant to check apply to tagged machines."
  }
}

# R12-SEC-10013, the crawler half. The crawler probe
# (scripts/probe-crawler-egress.sh) tests from Cloud Run revisions, which no
# module output names, so it runs after the apply rather than as a planned
# test; the root hands it the destinations through `crawler_egress_probe`.
# Those must be the very destinations the planned tests use, or the probe
# would ask a revision a different question from the one the root asks a
# machine. Planned with no machine declared, because the probe does not wait
# on one: a crawler exists wherever the API or the deep brain does. Fails if
# the output names its own copy of either address, the wrong port, or a
# Google-API address other than the one the zones' egress rule admits.
run "the_crawler_probe_is_handed_the_destinations_the_planned_tests_use" {
  command = plan

  assert {
    condition     = length(module.connectivity_tests.intents) == 0
    error_message = "Premise: no connectivity test is planned, so the output stands on its own."
  }

  assert {
    condition = (
      output.crawler_egress_probe.google_apis_address == cidrhost(module.trust_zones.google_apis_range, 0)
      && output.crawler_egress_probe.google_apis_address == "199.36.153.4"
    )
    error_message = "The crawler probe's Google-API destination is not the first address of the range the trust zones admit: ${jsonencode(output.crawler_egress_probe)}"
  }

  assert {
    condition = (
      output.crawler_egress_probe.forbidden_destination == local.connectivity_forbidden_destination
      && output.crawler_egress_probe.forbidden_destination == "1.1.1.1"
      && output.crawler_egress_probe.port == 443
    )
    error_message = "The crawler probe's forbidden destination or port is not the planned tests': ${jsonencode(output.crawler_egress_probe)}"
  }
}

# One machine alone is still a pair, and the other's tests do not appear
# from nowhere. The ledger is the one that can stand alone: a broker refuses
# to plan with no client to admit. Fails if the broker's entries are declared
# unconditionally.
run "a_ledger_alone_gets_its_own_two_paths_and_the_broker_gets_none" {
  command = plan

  variables {
    ledgerd = {
      zone             = "us-east4-a"
      boot_image       = "projects/connectivity-plan-harness/global/images/qip-ledgerd-20261011"
      internal_address = "10.0.38.10"
      account_id       = "paper-book"
    }
  }

  assert {
    condition     = length(module.event_fabric_broker) == 0 && length(module.ledgerd) == 1
    error_message = "Premise: only the ledger is planned."
  }

  assert {
    condition = tomap(module.connectivity_tests.intents) == tomap({
      "ledger-to-google-apis" = "reachable"
      "ledger-to-internet"    = "unreachable"
    })
    error_message = "A ledger alone did not plan exactly its own two paths: ${jsonencode(module.connectivity_tests.intents)}"
  }
}

# The forbidden path ends at an address no zone may reach, and the root
# refuses the plan that would make that untrue. Here the one zone allowed to
# reach IBM is given a range that holds the probed address, beside a declared
# ledger. Fails if the precondition is deleted or stops reading the entries.
run "an_egress_range_holding_the_forbidden_destination_is_refused" {
  command = plan

  variables {
    trust_zones = {
      "application-identity" = { region = "us-east4", subnet_cidr = "10.0.32.0/24" }
      "cognition"            = { region = "us-east4", subnet_cidr = "10.0.33.0/24" }
      "intelligence"         = { region = "us-east4", subnet_cidr = "10.0.34.0/24" }
      "management"           = { region = "us-east4", subnet_cidr = "10.0.35.0/24" }
      "control-fabric"       = { region = "us-east4", subnet_cidr = "10.0.36.0/24" }
      "ledger"               = { region = "us-east4", subnet_cidr = "10.0.38.0/24" }
      "optimisation"         = { region = "europe-west2", subnet_cidr = "10.0.39.0/24" }
    }
    ledgerd = {
      zone             = "us-east4-a"
      boot_image       = "projects/connectivity-plan-harness/global/images/qip-ledgerd-20261011"
      internal_address = "10.0.38.10"
      account_id       = "paper-book"
    }
    external_egress = {
      "ibm-quantum-runtime" = {
        zone    = "optimisation"
        cidr    = "1.1.1.0/24"
        port    = 443
        purpose = "ibm-quantum"
        note    = "A harness entry: the range holding the address the forbidden connectivity tests probe."
      }
    }
  }

  expect_failures = [terraform_data.connectivity_forbidden_destination_is_closed]
}

# And the same entry on a range that does not hold it is admitted, so the
# refusal above is about the address and not about any egress at all.
run "an_egress_range_elsewhere_is_admitted_beside_the_tests" {
  command = plan

  variables {
    trust_zones = {
      "application-identity" = { region = "us-east4", subnet_cidr = "10.0.32.0/24" }
      "cognition"            = { region = "us-east4", subnet_cidr = "10.0.33.0/24" }
      "intelligence"         = { region = "us-east4", subnet_cidr = "10.0.34.0/24" }
      "management"           = { region = "us-east4", subnet_cidr = "10.0.35.0/24" }
      "control-fabric"       = { region = "us-east4", subnet_cidr = "10.0.36.0/24" }
      "ledger"               = { region = "us-east4", subnet_cidr = "10.0.38.0/24" }
      "optimisation"         = { region = "europe-west2", subnet_cidr = "10.0.39.0/24" }
    }
    ledgerd = {
      zone             = "us-east4-a"
      boot_image       = "projects/connectivity-plan-harness/global/images/qip-ledgerd-20261011"
      internal_address = "10.0.38.10"
      account_id       = "paper-book"
    }
    external_egress = {
      "ibm-quantum-runtime" = {
        zone    = "optimisation"
        cidr    = "104.16.0.0/24"
        port    = 443
        purpose = "ibm-quantum"
        note    = "A harness entry: a range that does not hold the forbidden destination."
      }
    }
  }

  assert {
    condition     = length(terraform_data.connectivity_forbidden_destination_is_closed) == 1 && length(module.connectivity_tests.intents) == 2
    error_message = "An egress range that does not hold the forbidden destination stopped the ledger's tests from planning."
  }
}
