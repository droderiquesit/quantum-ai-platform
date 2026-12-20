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
# mapped to `reflex:cell-local` by the same table (`edge-node-*` keys); this
# harness declares none (the nodes are not enabled on dev), so that third
# branch is read by `tests/execution-node-enable.tftest.hcl`'s configuration
# and not asserted here.
#
# NOT RUN by the lane that wrote it: no Terraform binary could be executed in
# the authoring session, so neither run has been seen to pass or fail and
# neither mutation below has been run. Mutations to run: empty the table's
# first `merge` argument (the dev run fails its non-empty assertion); map
# every shipper to one identity in `desk_ship_identity` (the switch-on run
# fails its distinct-identities assertion).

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
      && local.fabric_peer_accounts[local.cas_san_of["ledgerd"]].service_account == local.cas_requester_emails["ledgerd"]
    )
    error_message = "with no desk shipper, the table is not exactly the ledger's certificate name mapped to its service account and the identity `ledger`: ${jsonencode(local.fabric_peer_accounts)}"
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
      && local.fabric_peer_accounts[local.cas_san_of[key]].service_account == local.cas_requester_emails[key]
    ])
    error_message = "a desk shipper is not mapped to its own service account and `desk_ship_identity`: ${jsonencode(local.fabric_peer_accounts)}"
  }

  assert {
    condition = (
      length(distinct([for entry in values(local.fabric_peer_accounts) : entry.identity])) == length(local.fabric_peer_accounts)
      && length(distinct([for entry in values(local.fabric_peer_accounts) : entry.service_account])) == length(local.fabric_peer_accounts)
    )
    error_message = "two peers share an identity or a service account, which the broker refuses at start: ${jsonencode(local.fabric_peer_accounts)}"
  }

  assert {
    condition     = local.fabric_peer_accounts[local.cas_san_of["ledgerd"]].identity == "ledger"
    error_message = "the ledger is no longer mapped to `ledger` once the shippers are on"
  }
}
