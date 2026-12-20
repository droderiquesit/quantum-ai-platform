# R12-LEDGER-5018, decisions 33.473, 33.475 and 33.476: the desk's records
# shipped to the event fabric by qip-fastbrain and qip-deepbrain, behind
# `desk_ships_to_fabric` (desk-fabric-shipping.tf), which is off everywhere.
#
# The property. Off, no desk shipper exists: neither brain is a CA Service
# requester, neither is a peer the broker admits, and neither is told where
# the broker is. On, with a broker and the pool declared, exactly the fast
# brain and the deep brain are both, and nothing else is added: each is told
# the broker's address (the one the ledger's consumer is told), workload TLS
# from the pool, and is mounted the stream catalogue and the pool's roots as
# configuration files. qip-api never ships (33.475: its zone has no publish
# path to `control-fabric`), even where it is a requester for the ledger's
# reads. No shipper is given a bearer token (33.475 (3)): its identity is its
# certificate. On without a broker, or without the pool, is refused at plan.
#
# Mutations, run 2026-12-19, each file restored byte-for-byte (cmp) after:
#   - `desk_shippers` always ["fastbrain", "deepbrain"], whatever the switch
#     says: the off run fails three assertions (the locals render; a brain
#     may request a workload certificate; the broker admits more than the
#     ledger, listing both brains' SANs).
#   - the switch's validation deleted: the no-broker run fails, "Missing
#     expected failure" on var.desk_ships_to_fabric, beside the two
#     modules/cloudrun config-file errors the validation had been masking.
#     The no-pool run after it is skipped, so the next mutation isolates it.
#   - the validation's `var.certificate_authority != null` half deleted: the
#     no-pool run alone fails, "Missing expected failure" on
#     var.desk_ships_to_fabric; the no-broker run still passes.
#   NOT verified: adding "api" to `desk_shippers`, and dropping
#   `contains(local.desk_shippers, key)` from `fabric_admitted_peers` in
#   fabric.tf. Both are aimed at the switch-on run, which today errors in
#   plan before any assertion is evaluated (see the comment above that run),
#   so neither mutation can be seen to fire until that defect is resolved.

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

run "with_the_switch_off_no_desk_shipper_is_a_requester_a_peer_or_told_the_broker" {
  command = plan

  assert {
    condition = (
      length(module.event_fabric_broker) == 1
      && length(module.ledgerd) == 1
      && contains(keys(google_privateca_ca_pool_iam_member.requesters), "fabricd")
      && contains(keys(module.cloud_run), "fastbrain")
      && contains(keys(module.cloud_run), "deepbrain")
    )
    error_message = "premise: a broker, a ledger, the pool and both brains are declared, so only the switch keeps the brains off the fabric"
  }

  assert {
    condition     = length(local.desk_shippers) == 0 && length(local.desk_ship_env) == 0 && length(local.desk_ship_config_files) == 0
    error_message = "with desk_ships_to_fabric off, a desk shipper, its environment or its files are rendered: ${jsonencode(local.desk_shippers)}"
  }

  assert {
    condition = (
      !contains(keys(google_privateca_ca_pool_iam_member.requesters), "fastbrain")
      && !contains(keys(google_privateca_ca_pool_iam_member.requesters), "deepbrain")
    )
    error_message = "with desk_ships_to_fabric off, a brain may request a workload certificate"
  }

  assert {
    condition     = local.fabric_admitted_peers == tolist(["qip-dev-ledgerd.fabric-plan-harness.iam.gserviceaccount.com"])
    error_message = "with desk_ships_to_fabric off, the broker admits more than the ledger: ${jsonencode(local.fabric_admitted_peers)}"
  }

  assert {
    condition = alltrue(flatten([
      for service in ["fastbrain", "deepbrain"] : [
        for name in ["QIP_FABRIC_URL", "QIP_TLS_MODE", "QIP_CAS_CA_POOL", "QIP_CAS_CERTIFICATE_TEMPLATE", "QIP_CAS_LIFETIME_SECS", "QIP_DESK_SHIP_CATALOGUE_PATH", "QIP_TLS_TRUST_ROOTS_PATH"] :
        !contains(keys(output.cloud_run_services[service].environment), name)
      ]
    ]))
    error_message = "with desk_ships_to_fabric off, a brain is given part of the fabric link"
  }

  assert {
    condition = alltrue(flatten([
      for service in ["fastbrain", "deepbrain"] : [
        for file in ["desk-ship-catalogue", "fabric-trust-roots"] :
        !contains(keys(output.cloud_run_services[service].config_file_paths), file)
      ]
    ]))
    error_message = "with desk_ships_to_fabric off, a brain is mounted the shipper's catalogue or the pool's roots"
  }
}

run "the_switch_on_with_no_broker_is_refused" {
  command = plan

  variables {
    desk_ships_to_fabric = true
    event_fabric_broker  = null
  }

  expect_failures = [var.desk_ships_to_fabric]
}

# The pool's half of the validation, isolated: the broker is declared, so
# only the missing pool can make the switch's check fail. The broker and the
# ledger refuse a missing pool themselves (tests/fabric.tftest.hcl), and are
# named so that those refusals are expected rather than unexplained.
run "the_switch_on_with_no_certificate_authority_is_refused" {
  command = plan

  variables {
    desk_ships_to_fabric  = true
    certificate_authority = null
  }

  expect_failures = [
    var.desk_ships_to_fabric,
    terraform_data.event_fabric_broker_is_placed,
    terraform_data.ledgerd_is_placed,
  ]
}

# Last on purpose: a run that errors makes Terraform skip every run after it
# in the file, and the two refusals above must run whatever this one does.
#
# FAILS TODAY, and the failure is the finding, not the harness. Switched on,
# the plan is refused inside modules/cloudrun, once per brain: the config-file
# rule `^QIP_[A-Z0-9_]*_PATH$` (modules/cloudrun/variables.tf) rejects the
# catalogue's `env_file_variable = "QIP_DESK_SHIP_CATALOGUE_PATH"`
# (desk-fabric-shipping.tf), the name decision 33.475 (2) and qip-desk-ship's
# CATALOGUE_VARIABLE use. The switch cannot be planned on until the name and
# the rule agree; which one moves is an owner's call, not this harness's.
run "with_the_switch_on_exactly_the_two_brains_ship_by_certificate" {
  command = plan

  variables {
    desk_ships_to_fabric = true
  }

  # qip-api is a requester here, for the ledger's reads (33.315), so the
  # assertions below that keep it off the fabric are not vacuous.
  assert {
    condition = {
      for key, grant in google_privateca_ca_pool_iam_member.requesters : key => grant.member
      } == {
      "api"       = "serviceAccount:qip-api-dev@fabric-plan-harness.iam.gserviceaccount.com"
      "deepbrain" = "serviceAccount:qip-deepbrain-dev@fabric-plan-harness.iam.gserviceaccount.com"
      "fabricd"   = "serviceAccount:qip-dev-fabricd@fabric-plan-harness.iam.gserviceaccount.com"
      "fastbrain" = "serviceAccount:qip-fastbrain-dev@fabric-plan-harness.iam.gserviceaccount.com"
      "ledgerd"   = "serviceAccount:qip-dev-ledgerd@fabric-plan-harness.iam.gserviceaccount.com"
    }
    error_message = "the requesters are not exactly the broker, the ledger, qip-api (the ledger's reader) and the two brains"
  }

  assert {
    condition = alltrue([
      for key in ["fastbrain", "deepbrain"] :
      google_privateca_ca_pool_iam_member.requesters[key].role == "roles/privateca.certificateRequester"
      && strcontains(google_privateca_ca_pool_iam_member.requesters[key].condition[0].expression, "hasOnly(['dns:${replace(trimprefix(google_privateca_ca_pool_iam_member.requesters[key].member, "serviceAccount:"), "@", ".")}'])")
    ])
    error_message = "a brain may request a certificate other than its own SAN through the workload template"
  }

  assert {
    condition     = local.desk_shippers == tolist(["fastbrain", "deepbrain"])
    error_message = "the desk shippers are not exactly the fast brain and the deep brain: ${jsonencode(local.desk_shippers)}"
  }

  assert {
    condition = local.fabric_admitted_peers == tolist([
      "qip-deepbrain-dev.fabric-plan-harness.iam.gserviceaccount.com",
      "qip-dev-ledgerd.fabric-plan-harness.iam.gserviceaccount.com",
      "qip-fastbrain-dev.fabric-plan-harness.iam.gserviceaccount.com",
    ])
    error_message = "the broker does not admit exactly the ledger and the two brains, by their certificates' SANs: ${jsonencode(local.fabric_admitted_peers)}"
  }

  assert {
    condition = alltrue([
      for service in ["fastbrain", "deepbrain"] :
      output.cloud_run_services[service].environment["QIP_FABRIC_URL"] == "https://10.0.36.10:9200"
      && output.cloud_run_services[service].environment["QIP_FABRIC_URL"] == local.ledger_fabric_url
    ])
    error_message = "a brain is not told the broker's address, or is told one the ledger's consumer is not"
  }

  assert {
    condition = alltrue([
      for service in ["fastbrain", "deepbrain"] :
      output.cloud_run_services[service].environment["QIP_TLS_MODE"] == "cas"
      && output.cloud_run_services[service].environment["QIP_CAS_CA_POOL"] == local.cas_runtime.ca_pool
      && output.cloud_run_services[service].environment["QIP_CAS_CERTIFICATE_TEMPLATE"] == local.cas_runtime.template
      && output.cloud_run_services[service].environment["QIP_CAS_LIFETIME_SECS"] == tostring(local.cas_runtime.lifetime_secs)
    ])
    error_message = "a brain is not told to take its certificate from the pool"
  }

  # The roots file's path is the hash of bytes the pool holds, unknown until
  # it is applied; the catalogue's is the hash of a committed file, known now.
  assert {
    condition = alltrue([
      for service in ["fastbrain", "deepbrain"] :
      output.cloud_run_services[service].environment["QIP_DESK_SHIP_CATALOGUE_PATH"] == output.cloud_run_services[service].config_file_paths["desk-ship-catalogue"]
      && endswith(output.cloud_run_services[service].config_file_paths["desk-ship-catalogue"], "/desk-ship-streams.json")
      && contains(keys(output.cloud_run_services[service].environment), "QIP_TLS_TRUST_ROOTS_PATH")
      && contains(keys(output.cloud_run_services[service].config_file_paths), "fabric-trust-roots")
    ])
    error_message = "a brain is not mounted the stream catalogue and the pool's roots as configuration files"
  }

  # 33.490, which replaced 33.475 (3): each shipper holds a bearer token
  # beside its certificate, because 33.331 keeps both on every fabric client.
  # The token reaches the process only as a mounted file named in
  # QIP_FABRIC_TOKEN_FILE, never as an environment value, and each brain
  # mounts its own secret, so one leaked token is not both shippers' token.
  # Until 2026-12-20 this asserted 33.475 (3) -- no token at all -- and failed
  # once lane B135 wired 33.490.
  # Mutations that fail this assertion: drop deepbrain's mount; give both
  # brains one secret name. Two more fail this run earlier, in
  # modules/cloudrun's own validations, before the assertion is read: a
  # QIP_FABRIC_TOKEN value in the shipper's environment ("That name reads
  # like a credential", variables.tf:165), and a mount whose variable is
  # QIP_FABRIC_TOKEN rather than ..._FILE (variables.tf:264). The first
  # clause below is kept so the test states the rule even if those move.
  assert {
    condition = alltrue([
      for service in ["fastbrain", "deepbrain"] :
      !contains(keys(output.cloud_run_services[service].environment), "QIP_FABRIC_TOKEN")
      && lookup(output.cloud_run_services[service].environment, "QIP_FABRIC_TOKEN_FILE", "") == lookup(output.cloud_run_services[service].secret_file_paths, "fabric-token", "absent")
      && local.desk_ship_token_secret_names[service] == "qip-fabric-token-desk-${service}"
    ])
    error_message = "a desk shipper is not given its own fabric token as a mounted file, or is given one by value (33.490)"
  }

  # 33.475 (1): qip-api never ships. It keeps its NOT SHIPPED line.
  assert {
    condition = (
      !contains(local.desk_shippers, "api")
      && !contains(local.fabric_admitted_peers, "qip-api-dev.fabric-plan-harness.iam.gserviceaccount.com")
      && alltrue([
        for name in ["QIP_FABRIC_URL", "QIP_FABRIC_TOKEN", "QIP_TLS_MODE", "QIP_DESK_SHIP_CATALOGUE_PATH", "QIP_TLS_TRUST_ROOTS_PATH"] :
        !contains(keys(output.cloud_run_services["api"].environment), name)
      ])
      && !contains(keys(output.cloud_run_services["api"].config_file_paths), "desk-ship-catalogue")
      && !contains(keys(output.cloud_run_services["api"].config_file_paths), "fabric-trust-roots")
    )
    error_message = "qip-api is a desk shipper, a fabric peer, or is given part of the fabric link"
  }
}
