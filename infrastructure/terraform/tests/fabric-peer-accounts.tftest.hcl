# R12-SEC-8100 (reader r114): the peer-account table the broker is handed, read
# at plan. `local.fabric_peer_accounts` (fabric.tf) is what makes a certificate
# the caller's identity on the broker and a bearer token authorise nothing, so
# a table that is empty, or that maps two workloads to one identity, quietly
# turns the protection into either a closed broker or an open one.
#
# The properties. On the dev configuration (a broker and a ledger declared, the
# pool set) the table is not empty and maps the ledger's certificate name to
# its own service account and to the identity `ledger`. With the desk shippers
# on, each of the two brains is mapped to its own `desk_ship_identity`, and no
# two entries share an identity or a service account. Execution nodes are
# mapped to `reflex:cell-local` by the same table (`edge-node-*` keys). The
# first two runs declare none (dev does not enable its node); the third
# declares and enables one the way `tests/execution-node-enable.tftest.hcl`
# does, so the edge-node branch is asserted here and not only read there
# (reader r117: an earlier version of this header said that file covered it,
# which it does not: it plans a node with no broker and no table).
#
# What plan can and cannot see. Each entry's `service_account` is a module's
# `service_account_email` output, which is unknown until apply, so no plan-time
# assertion here compares it: an equality with an unknown value is itself
# unknown and fails the run as "Unknown condition value". The keys and the
# identities are known at plan and are what these runs hold. The broker
# refuses a table whose entries share a service account at start, which its
# own module tests cover.
#
# Run on the integration tree on 2026-12-20, first as the lane wrote it, which
# failed on exactly that unknown, then as below. Mutations run there:
# - empty the table's first `merge` argument, or map both shippers to one
#   identity in `desk_ship_identity`: each run fails earlier, on the broker
#   module's own validation of `peer_accounts` ("Invalid value for variable"),
#   so those two shapes are refused before these assertions are reached;
# - rename the ledger's identity in `fabric.tf`: the dev run fails its
#   exactly-the-ledger assertion;
# - map a shipper to an identity other than its `desk_ship_identity`: the
#   switch-on run fails its own-identity assertion.
#
# The refusal. Terraform test cannot expect a child module's variable
# validation to fail, so the two shapes above that the broker refuses are not
# runs here. What this harness can hold is the root gate in front of the
# table's shipper half: switching the shippers on with no broker declared puts
# the brains' certificate names in a table no broker is handed, and
# `var.desk_ships_to_fabric`'s validation (desk-fabric-shipping.tf) refuses
# that at plan. Mutation run on 2026-12-20: delete that validation block and
# the refusal run fails ("missing expected failure"); restored, it passes.

mock_provider "google" {}
mock_provider "google-beta" {}

override_module {
  target = module.ai
  outputs = {
    training_bucket         = "harness-training"
    metadata_store_id       = "projects/fabric-plan-harness/locations/us-east4/metadataStores/harness"
    serving_endpoint_id     = null
    reachable_by_this_build = false
  }
}

override_module {
  target = module.evidence
  outputs = {
    bucket_name       = "harness-evidence"
    bucket_url        = "gs://harness-evidence"
    encryption_key_id = "projects/fabric-plan-harness/locations/us-east4/keyRings/harness/cryptoKeys/evidence"
  }
}

override_module {
  target = module.registry
  outputs = {
    repository_id   = "projects/fabric-plan-harness/locations/us-east4/repositories/harness"
    repository_name = "harness"
    image_prefix    = "us-east4-docker.pkg.dev/fabric-plan-harness/harness"
  }
}

# The ledger's database, as modules/data publishes it under enable_spanner.
# Overridden for the reason tests/fabric.tftest.hcl gives: this harness keeps
# the root's default region, where modules/data refuses a Spanner instance
# (ADR 0393), and the ledger is declared here only because a broker refuses
# to be placed with no client to admit.
override_module {
  target = module.data
  outputs = {
    spanner_instance            = "qip-dev-global"
    spanner_database            = "positions"
    spanner_fabric_log_database = "fabric_log"
  }
}

variables {
  # A declared qip-ledgerd needs Spanner on (ADR 0113); set here so each
  # refusal below fails on its own check and not on that one.
  enable_spanner = true

  project_id        = "fabric-plan-harness"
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

  # The pool, set for every run so the off run proves the switch and not the
  # pool keeps the shippers out; nulled by the run refusing its absence.
  certificate_authority = {
    location     = "us-east4"
    organization = "Algorik"
  }
  google_tls_roots_file = "infrastructure/terraform/tests/fixtures/harness-roots.pem"

  # The broker and its one client, declared for every run so the off run's
  # premise is that only the switch keeps the brains off the fabric; nulled
  # by the run refusing a switch with no broker.
  event_fabric_broker = {
    zone             = "europe-west2-a"
    boot_image       = "projects/fabric-plan-harness/global/images/qip-fabricd-20261011"
    internal_address = "10.0.36.10"
    dns_domain       = "fabric.qip-dev.internal"
  }
  ledgerd = {
    zone             = "us-east4-a"
    boot_image       = "projects/fabric-plan-harness/global/images/qip-ledgerd-20261011"
    internal_address = "10.0.38.10"
    account_id       = "paper-book"
  }
}

run "the_dev_configuration_maps_the_ledgers_certificate_to_its_service_account_and_identity" {
  command = plan

  assert {
    condition     = length(module.event_fabric_broker) == 1 && length(module.ledgerd) == 1
    error_message = "premise: a broker and a ledger are declared, so the table has a peer to map"
  }

  assert {
    condition     = length(local.fabric_peer_accounts) > 0
    error_message = "the broker is handed an empty peer-account table, so every certificate is refused: ${jsonencode(local.fabric_peer_accounts)}"
  }

  assert {
    condition = (
      keys(local.fabric_peer_accounts) == [local.cas_san_of["ledgerd"]]
      && local.fabric_peer_accounts[local.cas_san_of["ledgerd"]].identity == "ledger"
    )
    error_message = "with no desk shipper, the table is not exactly the ledger's certificate name mapped to the identity `ledger`: ${jsonencode(keys(local.fabric_peer_accounts))}"
  }
}

run "with_the_shippers_on_each_brain_maps_to_its_own_identity_and_no_two_entries_share_one" {
  command = plan

  variables {
    desk_ships_to_fabric = true
  }

  assert {
    condition = alltrue([
      for key in ["fastbrain", "deepbrain"] :
      local.fabric_peer_accounts[local.cas_san_of[key]].identity == local.desk_ship_identity[key]
    ])
    error_message = "a desk shipper is not mapped to its own `desk_ship_identity`: ${jsonencode(keys(local.fabric_peer_accounts))}"
  }

  assert {
    condition = (
      length(local.fabric_peer_accounts) == 3
      && length(distinct([for entry in values(local.fabric_peer_accounts) : entry.identity])) == length(local.fabric_peer_accounts)
    )
    error_message = "the table is not the ledger and the two shippers under three distinct identities: ${jsonencode(keys(local.fabric_peer_accounts))}"
  }

  assert {
    condition     = local.fabric_peer_accounts[local.cas_san_of["ledgerd"]].identity == "ledger"
    error_message = "the ledger is no longer mapped to `ledger` once the shippers are on"
  }
}

run "an_enabled_execution_node_is_mapped_to_the_cell_local_identity_and_no_two_entries_share_one" {
  command = plan

  variables {
    # The node harness's committed trust bundle names its key versions under
    # this project and region, and the root refuses a bundle that does not
    # publish the signers' versions; borrowed with the bundle.
    project_id = "node-plan-harness"
    region     = "us-east4"

    # The broker in the same region, since a broker outside var.region is
    # refused (ADR 0111); its control-fabric subnet is in us-east4 already.
    event_fabric_broker = {
      zone             = "us-east4-b"
      boot_image       = "projects/node-plan-harness/global/images/qip-fabricd-20261011"
      internal_address = "10.0.36.10"
      dns_domain       = "fabric.qip-dev.internal"
    }

    execution_nodes_enabled = true
    execution_nodes = {
      "newyork-1" = {
        region                   = "us-east4"
        zone                     = "us-east4-a"
        subnet_cidr              = "10.67.0.0/20"
        machine_type             = "c4-highcpu-8"
        boot_image               = "projects/fabric-plan-harness/global/images/qip-execution-node-c4-highcpu-8-0123456789ab-r7"
        venues                   = { "simulated-1" = { cidr = "192.0.2.0/24", port = 443 } }
        region_allocation        = "1000000"
        default_pricing          = ""
        strategy_plan_path       = ""
        cross_region_mirror_path = ""
      }
    }
    artefact_signing = {
      bundle_not_after = "2099-01-01T00:00:00Z"
    }
    artefact_trust_bundle_file = "infrastructure/terraform/tests/fixtures/node-harness-bundle.json"
  }

  assert {
    condition     = length(module.execution_node) == 1
    error_message = "premise: the node is planned, so the table has an edge-node entry to map"
  }

  assert {
    condition = (
      contains(keys(local.fabric_peer_accounts), local.cas_san_of["edge-node-newyork-1"])
      && try(local.fabric_peer_accounts[local.cas_san_of["edge-node-newyork-1"]].identity, "") == "reflex:cell-local"
    )
    error_message = "the execution node's certificate name is not mapped to `reflex:cell-local`: ${jsonencode(keys(local.fabric_peer_accounts))}"
  }

  assert {
    condition = (
      length(distinct([for entry in values(local.fabric_peer_accounts) : entry.identity])) == length(local.fabric_peer_accounts)
      && local.fabric_peer_accounts[local.cas_san_of["ledgerd"]].identity == "ledger"
    )
    error_message = "two peers share an identity once a node is added, or the ledger lost its own: ${jsonencode({ for san, entry in local.fabric_peer_accounts : san => entry.identity })}"
  }
}

# Run on the integration side on 2026-12-20, since the lane that wrote this
# run had no Terraform binary. It first failed on the root's trust-bundle
# validation, because the node harness's bundle names its key versions under
# `node-plan-harness` in `us-east4`; this run now borrows that project and
# region, and places the broker in the same region (ADR 0111). Mutations run
# there, each restored byte for byte:
# - drop the edge-node `for` expression from the table in `fabric.tf`: the
#   run fails its cell-local assertion (the lookup is wrapped in `try` so the
#   assertion fires rather than an index error);
# - map the node to the identity `ledger`: the broker module's validation of
#   `peer_accounts` refuses the shared identity first ("Invalid value for
#   variable"), so that shape is refused before this run's assertions.

# Last on purpose: a run that errors makes Terraform skip every run after it,
# and the two admissions above must run whatever this one does.
run "the_shippers_on_with_no_broker_to_hand_the_table_to_is_refused" {
  command = plan

  variables {
    desk_ships_to_fabric = true
    event_fabric_broker  = null
  }

  expect_failures = [var.desk_ships_to_fabric]
}
