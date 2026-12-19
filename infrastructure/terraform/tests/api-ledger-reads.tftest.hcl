# R12-CAPITAL-4086, decision 33.342: qip-api's ledger reads, behind one
# switch that is off everywhere. Off, nothing renders: no URL, no CA Service
# settings, no roots file and no DNS answer reach qip-api. On, with a ledger
# and the pool declared, qip-api is told the ledger's certificate name on its
# read port, the pool and template, and the roots file under its own hash
# directory, and the name resolves to the ledger's address on the Service VPC
# alone. On without a ledger is refused at plan.
#
# Mutations: render the environment whatever the switch says (the off run
# fails); point the URL at the ledger's internal address (the on run's URL
# assertion fails, and rustls would refuse the ledger's certificate); make the
# zone public (the visibility assertion fails); drop the switch's validation
# (the refusal run's expected failure is missing).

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

# Off by default: no broker, no ledger, no identity, no zone.

run "with_the_switch_off_nothing_of_the_ledger_link_reaches_qip_api" {
  command = plan

  variables {
    ledgerd = {
      zone             = "us-east4-a"
      boot_image       = "projects/fabric-plan-harness/global/images/qip-ledgerd-20261011"
      internal_address = "10.0.38.10"
      account_id       = "paper-book"
    }
  }

  assert {
    condition     = length(module.ledgerd) == 1
    error_message = "premise: a ledger is declared, so only the switch keeps the link off"
  }

  assert {
    condition = alltrue([
      for name in ["QIP_LEDGERD_URL", "QIP_TLS_MODE", "QIP_CAS_CA_POOL", "QIP_CAS_CERTIFICATE_TEMPLATE", "QIP_CAS_LIFETIME_SECS", "QIP_TLS_TRUST_ROOTS_PATH"] :
      !contains(keys(output.cloud_run_services["api"].environment), name)
    ])
    error_message = "with api_reads_ledger off, qip-api is given part of the ledger link"
  }

  assert {
    condition     = length(google_dns_managed_zone.ledger_san) == 0 && length(google_dns_record_set.ledger_san) == 0
    error_message = "with api_reads_ledger off, the ledger's certificate name resolves"
  }

  assert {
    condition     = output.ledger_trust_roots_pem == null
    error_message = "with api_reads_ledger off, the roots output names bytes to seed"
  }
}

run "with_the_switch_on_qip_api_reads_the_ledger_by_its_certificate_name" {
  command = plan

  variables {
    api_reads_ledger = true
    ledgerd = {
      zone             = "us-east4-a"
      boot_image       = "projects/fabric-plan-harness/global/images/qip-ledgerd-20261011"
      internal_address = "10.0.38.10"
      account_id       = "paper-book"
    }
  }

  assert {
    condition     = output.cloud_run_services["api"].environment["QIP_LEDGERD_URL"] == "https://${module.ledgerd[0].service_account_id}.fabric-plan-harness.iam.gserviceaccount.com:8090"
    error_message = "qip-api is not told the ledger by the name its certificate carries, on its read port"
  }

  assert {
    condition = (
      output.cloud_run_services["api"].environment["QIP_TLS_MODE"] == "cas"
      && output.cloud_run_services["api"].environment["QIP_CAS_CA_POOL"] == local.cas_runtime.ca_pool
      && output.cloud_run_services["api"].environment["QIP_CAS_CERTIFICATE_TEMPLATE"] == local.cas_runtime.template
      && output.cloud_run_services["api"].environment["QIP_CAS_LIFETIME_SECS"] == tostring(local.cas_runtime.lifetime_secs)
    )
    error_message = "qip-api is not told to take its certificate from the pool"
  }

  # The path itself is the hash of bytes the pool holds, unknown until it
  # is applied; what a plan can pin is that the file is mounted at all.
  assert {
    condition     = contains(keys(output.cloud_run_services["api"].environment), "QIP_TLS_TRUST_ROOTS_PATH") && contains(keys(output.cloud_run_services["api"].config_file_paths), "ledger-trust-roots")
    error_message = "the pool's roots are not mounted for qip-api as a configuration file"
  }

  assert {
    condition     = google_dns_managed_zone.ledger_san[0].visibility == "private" && google_dns_record_set.ledger_san[0].rrdatas == tolist(["10.0.38.10"])
    error_message = "the ledger's certificate name does not resolve privately to the ledger"
  }

  assert {
    condition     = google_dns_record_set.ledger_san[0].name == "${module.ledgerd[0].service_account_id}.fabric-plan-harness.iam.gserviceaccount.com."
    error_message = "the record answers a name other than the ledger's certificate name"
  }
}

run "the_switch_on_with_no_ledger_is_refused" {
  command = plan

  variables {
    api_reads_ledger = true
  }

  expect_failures = [var.api_reads_ledger]
}
