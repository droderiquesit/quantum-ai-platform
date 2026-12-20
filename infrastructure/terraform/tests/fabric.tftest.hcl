# W4.2: the event-fabric broker and qip-ledgerd, wired from the root.
#
# Both are off unless an environment names them, and each refuses to be
# placed outside its trust zone. Mocked providers and `command = plan`
# throughout: no credential, no project, nothing created. The three module
# overrides are the ones every root harness here carries, for the same
# reason — `for_each` inputs a mock cannot know — and none of them is on the
# fabric's path.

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
run "neither_is_provisioned_unless_an_environment_names_it" {
  command = plan

  assert {
    condition     = length(module.event_fabric_broker) == 0 && length(module.ledgerd) == 0
    error_message = "A broker or a ledger was planned with neither named."
  }

  assert {
    condition     = length(google_service_account.fabricd) == 0 && length(google_dns_managed_zone.fabric) == 0
    error_message = "The broker's identity or private zone was planned with no broker."
  }
}

# R12-GCP-8036, decision 33.447: the broker's runtime identity is the regional
# segment bucket's first writer, objectCreator on that bucket and nothing else.
# Mutations: grant objectAdmin or objectUser; point it at another bucket; drop
# the `enable_cloud_storage` gate. The member is computed, so naming another
# member is held by the acceptance test, not here.
run "the_broker_may_create_objects_in_the_segment_bucket_and_do_nothing_else_there" {
  command = plan

  variables {
    enable_cloud_storage = true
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

  override_module {
    target = module.data
    # A run's override replaces the file's, so it repeats every output the
    # file-level override gives, the fabric log's database included: with
    # Spanner on, the broker's database grant reads it.
    outputs = {
      spanner_instance            = "qip-dev-global"
      spanner_database            = "positions"
      spanner_fabric_log_database = "fabric_log"
      segment_bucket              = "qip-dev-segments-europe-west2"
      archive_bucket              = "qip-dev-event-archive-europe-west2"
    }
  }

  assert {
    condition     = length(google_storage_bucket_iam_member.fabricd_segment_writer) == 1
    error_message = "Premise: the segment writer grant was not planned with a broker and Cloud Storage on."
  }

  assert {
    condition = (
      google_storage_bucket_iam_member.fabricd_segment_writer[0].role == "roles/storage.objectCreator"
      && google_storage_bucket_iam_member.fabricd_segment_writer[0].bucket == "qip-dev-segments-europe-west2"
    )
    error_message = "The segment writer is not objectCreator on the segment bucket. (The member is the broker's computed email, unknown at plan, so it is read from the source by the acceptance test, not here.)"
  }

  # Nothing the broker holds on the project widened: its two roles are still
  # the telemetry pair.
  assert {
    condition     = toset(keys(google_project_iam_member.fabricd_telemetry)) == toset(["roles/logging.logWriter", "roles/monitoring.metricWriter"])
    error_message = "The broker's project-level roles are not the telemetry pair."
  }
}

run "no_segment_grant_is_planned_without_the_bucket_or_without_a_broker" {
  command = plan

  variables {
    enable_cloud_storage = false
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

  assert {
    condition     = length(module.event_fabric_broker) == 1 && length(google_storage_bucket_iam_member.fabricd_segment_writer) == 0
    error_message = "A segment grant was planned with Cloud Storage off, or the premise (a broker) did not hold."
  }
}

# The admitting half: named, both plan to the end.
# The brokers' zones are the root's default region's (europe-west2): the module
# refuses a broker zone outside var.region (FABRIC-008), and this harness
# leaves the region at its default because its trust bundle is keyed to it.
run "a_named_broker_and_ledger_are_provisioned_in_their_zones" {
  command = plan

  variables {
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

  assert {
    condition     = length(module.event_fabric_broker) == 1 && length(module.ledgerd) == 1
    error_message = "A named broker or ledger was not planned."
  }

  assert {
    condition     = google_dns_managed_zone.fabric[0].visibility == "private"
    error_message = "The broker's discovery zone is not private; an internal address would be published."
  }

  # Item 8: the broker admits the ledger by the one SAN the workload
  # template lets the ledger obtain, and nothing else — not itself, not any
  # certificate the pool issued.
  assert {
    condition     = local.fabric_admitted_peers == tolist(["qip-dev-ledgerd.fabric-plan-harness.iam.gserviceaccount.com"])
    error_message = "The broker admitted peers are not exactly the ledger SAN: ${jsonencode(local.fabric_admitted_peers)}"
  }

  # Each machine may request one certificate: its own, through the template.
  assert {
    condition = (
      toset(keys(google_privateca_ca_pool_iam_member.requesters)) == toset(["api", "fabricd", "ledgerd"])
      && google_privateca_ca_pool_iam_member.requesters["fabricd"].member == "serviceAccount:qip-dev-fabricd@fabric-plan-harness.iam.gserviceaccount.com"
      && google_privateca_ca_pool_iam_member.requesters["ledgerd"].member == "serviceAccount:qip-dev-ledgerd@fabric-plan-harness.iam.gserviceaccount.com"
      && alltrue([
        for key, grant in google_privateca_ca_pool_iam_member.requesters :
        grant.role == "roles/privateca.certificateRequester"
        && strcontains(grant.condition[0].expression, "api.getAttribute('privateca.googleapis.com/template', '') == 'fabric-plan-harness/-/qip-dev-workload'")
        && strcontains(grant.condition[0].expression, "hasOnly(['dns:${replace(trimprefix(grant.member, "serviceAccount:"), "@", ".")}'])")
      ])
    )
    error_message = "The broker and the ledger are not each a requester conditioned on the workload template and their own SAN."
  }
}

# Refused: either machine where the environment has no CA. Fails if the
# preconditions in fabric.tf are deleted.
run "a_broker_and_ledger_with_no_certificate_authority_are_refused" {
  command = plan

  variables {
    certificate_authority = null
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

  expect_failures = [terraform_data.event_fabric_broker_is_placed, terraform_data.ledgerd_is_placed]
}

# Refused: a broker with no client to name. qip-fabricd refuses to start
# admitting nobody, and admitting "any certificate the pool issued" is not a
# list. Fails if the admitted-peers precondition is deleted.
run "a_broker_with_no_client_to_admit_is_refused" {
  command = plan

  variables {
    event_fabric_broker = {
      zone             = "europe-west2-a"
      boot_image       = "projects/fabric-plan-harness/global/images/qip-fabricd-20261011"
      internal_address = "10.0.36.10"
      dns_domain       = "fabric.qip-dev.internal"
    }
  }

  expect_failures = [terraform_data.event_fabric_broker_is_placed]
}

# FABRIC-8096 at the root: ADR 0111's three instances in a region, behind the
# Spanner lease, plan to the end.
run "three_brokers_behind_the_spanner_lease_are_provisioned" {
  command = plan

  variables {
    event_fabric_broker = {
      zone                 = "europe-west2-a"
      boot_image           = "projects/fabric-plan-harness/global/images/qip-fabricd-20261011"
      internal_address     = "10.0.36.10"
      additional_addresses = ["10.0.36.11", "10.0.36.12"]
      additional_zones     = ["europe-west2-b", "europe-west2-c"]
      dns_domain           = "fabric.qip-dev.internal"
      managed_log = {
        spanner_database = "projects/fabric-plan-harness/instances/qip-dev/databases/fabric"
      }
    }
    ledgerd = {
      zone             = "us-east4-a"
      boot_image       = "projects/fabric-plan-harness/global/images/qip-ledgerd-20261011"
      internal_address = "10.0.38.10"
      account_id       = "paper-book"
    }
  }

  assert {
    condition     = length(module.event_fabric_broker) == 1
    error_message = "Three brokers behind the managed log were not planned."
  }

  # FABRIC-008: the root's zones reach the machines, one broker per zone.
  assert {
    condition     = length(distinct(values(module.event_fabric_broker[0].broker_zones))) == 3
    error_message = "The three brokers do not sit in three zones."
  }
}

# Three addresses and one additional zone: a broker with no zone of its own
# is refused rather than stacked into `zone`.
run "additional_brokers_without_a_zone_each_are_refused" {
  command = plan

  variables {
    event_fabric_broker = {
      zone                 = "europe-west2-a"
      boot_image           = "projects/fabric-plan-harness/global/images/qip-fabricd-20261011"
      internal_address     = "10.0.36.10"
      additional_addresses = ["10.0.36.11", "10.0.36.12"]
      additional_zones     = ["europe-west2-b"]
      dns_domain           = "fabric.qip-dev.internal"
      managed_log = {
        spanner_database = "projects/fabric-plan-harness/instances/qip-dev/databases/fabric"
      }
    }
    ledgerd = {
      zone             = "us-east4-a"
      boot_image       = "projects/fabric-plan-harness/global/images/qip-ledgerd-20261011"
      internal_address = "10.0.38.10"
      account_id       = "paper-book"
    }
  }

  expect_failures = [terraform_data.event_fabric_broker_is_placed]
}

# The refusing halves.
run "a_broker_outside_a_declared_control_fabric_zone_is_refused" {
  command = plan

  variables {
    trust_zones = {
      "application-identity" = { region = "us-east4", subnet_cidr = "10.0.32.0/24" }
      "cognition"            = { region = "us-east4", subnet_cidr = "10.0.33.0/24" }
      "intelligence"         = { region = "us-east4", subnet_cidr = "10.0.34.0/24" }
      "management"           = { region = "us-east4", subnet_cidr = "10.0.35.0/24" }
      "ledger"               = { region = "us-east4", subnet_cidr = "10.0.38.0/24" }
    }
    event_fabric_broker = {
      zone             = "europe-west2-a"
      boot_image       = "projects/fabric-plan-harness/global/images/qip-fabricd-20261011"
      internal_address = "10.0.36.10"
      dns_domain       = "fabric.qip-dev.internal"
    }
    # A client to admit, in its own declared zone, so the zone is the only
    # thing wrong with the broker.
    ledgerd = {
      zone             = "us-east4-a"
      boot_image       = "projects/fabric-plan-harness/global/images/qip-ledgerd-20261011"
      internal_address = "10.0.38.10"
      account_id       = "paper-book"
    }
  }

  expect_failures = [terraform_data.event_fabric_broker_is_placed]
}

run "a_ledger_outside_a_declared_ledger_zone_is_refused" {
  command = plan

  variables {
    trust_zones = {
      "application-identity" = { region = "us-east4", subnet_cidr = "10.0.32.0/24" }
      "cognition"            = { region = "us-east4", subnet_cidr = "10.0.33.0/24" }
      "intelligence"         = { region = "us-east4", subnet_cidr = "10.0.34.0/24" }
      "management"           = { region = "us-east4", subnet_cidr = "10.0.35.0/24" }
    }
    ledgerd = {
      zone             = "us-east4-a"
      boot_image       = "projects/fabric-plan-harness/global/images/qip-ledgerd-20261011"
      internal_address = "10.0.38.10"
      account_id       = "paper-book"
    }
  }

  expect_failures = [terraform_data.ledgerd_is_placed]
}

run "a_public_discovery_domain_is_refused" {
  command = plan

  variables {
    event_fabric_broker = {
      zone             = "europe-west2-a"
      boot_image       = "projects/fabric-plan-harness/global/images/qip-fabricd-20261011"
      internal_address = "10.0.36.10"
      dns_domain       = "fabric.algorik.ai"
    }
  }

  expect_failures = [var.event_fabric_broker]
}

# ADR 0112 §2 across the three binaries that own their sockets: with the
# broker, the ledger and a node all declared, the requesters are exactly
# their three identities, each bound to its own SAN, and the broker admits
# exactly the other two.
run "the_three_socket_owning_binaries_and_only_they_may_request_certificates" {
  command = plan

  variables {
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
    artefact_signing = {
      bundle_not_after = "2099-01-01T00:00:00Z"
    }
    artefact_trust_bundle_file = "infrastructure/terraform/tests/fixtures/fabric-harness-bundle.json"
    execution_nodes_enabled    = true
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
  }

  assert {
    condition = {
      for key, grant in google_privateca_ca_pool_iam_member.requesters : key => grant.member
      } == {
      "api"                 = "serviceAccount:qip-api-dev@fabric-plan-harness.iam.gserviceaccount.com"
      "edge-node-newyork-1" = "serviceAccount:qip-exec-newyork-1-dev@fabric-plan-harness.iam.gserviceaccount.com"
      "fabricd"             = "serviceAccount:qip-dev-fabricd@fabric-plan-harness.iam.gserviceaccount.com"
      "ledgerd"             = "serviceAccount:qip-dev-ledgerd@fabric-plan-harness.iam.gserviceaccount.com"
    }
    error_message = "The certificate requesters are not exactly qip-api's (the ledger's reader, decision 33.315), qip-fabricd's, qip-ledgerd's and the node's identities."
  }

  assert {
    condition = alltrue([
      for key, grant in google_privateca_ca_pool_iam_member.requesters :
      strcontains(grant.condition[0].expression, "hasOnly(['dns:${replace(trimprefix(grant.member, "serviceAccount:"), "@", ".")}'])")
    ])
    error_message = "A requester may obtain a certificate for a SAN other than its own."
  }

  # The ledger's read API serves qip-api (decision 33.315) and the execution
  # node (decisions 33.474 and 33.517: its reads on a person's behalf, over IAP
  # SSH, as itself): no other pool certificate reads the ledger, so not the
  # broker's, not the ledger's own, and not a desk shipper's.
  # Mutation: widen ledger_admitted_peers to every requester in fabric.tf (the
  # broker and the ledger appear); drop the node (the node is missing).
  assert {
    condition = local.ledger_admitted_peers == tolist([
      "qip-api-dev.fabric-plan-harness.iam.gserviceaccount.com",
      "qip-exec-newyork-1-dev.fabric-plan-harness.iam.gserviceaccount.com",
    ])
    error_message = "The ledger's read API does not admit exactly qip-api and the node: ${jsonencode(local.ledger_admitted_peers)}"
  }

  assert {
    condition = local.fabric_admitted_peers == tolist([
      "qip-dev-ledgerd.fabric-plan-harness.iam.gserviceaccount.com",
      "qip-exec-newyork-1-dev.fabric-plan-harness.iam.gserviceaccount.com",
    ])
    error_message = "The broker does not admit exactly the ledger and the node, by the SANs their certificates carry."
  }
}

# ADR 0113: a deployed ledger commits to Spanner. A ledger declared with
# Spanner off is refused at plan, naming the switch, rather than planned as a
# machine that can only refuse to start. Mutation: delete the
# `var.enable_spanner` precondition from `ledgerd_is_placed` in fabric.tf.
run "a_ledger_with_spanner_off_is_refused" {
  command = plan

  variables {
    enable_spanner = false
    ledgerd = {
      zone             = "us-east4-a"
      boot_image       = "projects/fabric-plan-harness/global/images/qip-ledgerd-20261011"
      internal_address = "10.0.38.10"
      account_id       = "paper-book"
    }
  }

  expect_failures = [terraform_data.ledgerd_is_placed]
}

# The ledger's own account holds databaseUser on the ledger database, and in
# an environment declaring no path to the ledger nothing else holds anything
# on it: no reader, so no analytics workload reads the book of record
# directly (R12-LEDGER-10041). Mutation: drop `ledger_writers` from the
# trust_zones call in main.tf, or merge the writer into the read members.
run "the_ledger_writer_alone_holds_a_role_on_the_ledger_database" {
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
    error_message = "Premise: the ledger was not planned, so the grants below say nothing."
  }

  # Exactly two members: the ledger's own writer, and the deep brain's account
  # for its Source Manifest Registry table (R12-DATA-8014, decision 33.169's
  # database). Nothing else, and no reader.
  assert {
    condition     = tolist(module.trust_zones.ledger_grants.append) == tolist(["writer-deepbrain", "writer-ledgerd"])
    error_message = "The ledger's writer and the deep brain's registry account are not exactly the members that hold databaseUser on the ledger database."
  }

  assert {
    condition     = length(module.trust_zones.ledger_grants.read) == 0
    error_message = "Something reads the ledger database in an environment declaring no read path to it."
  }
}

# Decision 33.315: qip-api is a certificate requester exactly when a ledger is
# declared for it to read, and never otherwise. The same broker with no
# ledger grants qip-api nothing, and qip-api is never a fabric peer.
# Mutations: drop the `var.ledgerd == null` condition on the `api` entry in
# security.tf's cas_requesters (qip-api is granted with no ledger to read);
# drop the `key != "api"` filter from fabric_admitted_peers (the broker admits
# qip-api, and the two admitted-peer assertions above fail).
run "qip_api_may_request_a_certificate_only_when_a_ledger_is_declared" {
  command = plan

  variables {
    event_fabric_broker = {
      zone             = "europe-west2-a"
      boot_image       = "projects/fabric-plan-harness/global/images/qip-fabricd-20261011"
      internal_address = "10.0.36.10"
      dns_domain       = "fabric.qip-dev.internal"
    }
    artefact_signing = {
      bundle_not_after = "2099-01-01T00:00:00Z"
    }
    artefact_trust_bundle_file = "infrastructure/terraform/tests/fixtures/fabric-harness-bundle.json"
    execution_nodes_enabled    = true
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
  }

  assert {
    condition     = length(module.ledgerd) == 0 && contains(keys(google_privateca_ca_pool_iam_member.requesters), "fabricd") && contains(keys(google_privateca_ca_pool_iam_member.requesters), "edge-node-newyork-1")
    error_message = "Premise: the broker and the node are requesters and no ledger is declared."
  }

  assert {
    condition     = !contains(keys(google_privateca_ca_pool_iam_member.requesters), "api")
    error_message = "qip-api was granted a certificate with no ledger to read."
  }
}

# R12-OBS-9146, R12-FABRIC-7136 (b): the broker's one Spanner grant. Exactly one
# binding exists, on the fabric log database alone, at the smallest predefined
# role that holds a lease and a batch commit, for the broker's own account and
# nobody else; with no broker there is none.
run "the_broker_holds_one_database_user_grant_on_the_fabric_log_and_nothing_else" {
  command = plan

  variables {
    event_fabric_broker = {
      zone                 = "europe-west2-a"
      boot_image           = "projects/fabric-plan-harness/global/images/qip-fabricd-20261011"
      internal_address     = "10.0.36.10"
      additional_addresses = ["10.0.36.11", "10.0.36.12"]
      additional_zones     = ["europe-west2-b", "europe-west2-c"]
      dns_domain           = "fabric.qip-dev.internal"
      managed_log = {
        spanner_database = "projects/fabric-plan-harness/instances/qip-dev/databases/fabric"
      }
    }
    ledgerd = {
      zone             = "us-east4-a"
      boot_image       = "projects/fabric-plan-harness/global/images/qip-ledgerd-20261011"
      internal_address = "10.0.38.10"
      account_id       = "paper-book"
    }
  }

  assert {
    condition     = length(google_spanner_database_iam_member.fabricd_fabric_log) == 1
    error_message = "The broker has no single Spanner grant on the managed log's database."
  }

  assert {
    condition     = google_spanner_database_iam_member.fabricd_fabric_log[0].role == "roles/spanner.databaseUser" && google_spanner_database_iam_member.fabricd_fabric_log[0].database == "fabric_log" && google_spanner_database_iam_member.fabricd_fabric_log[0].instance == "qip-dev-global"
    error_message = "The grant is not roles/spanner.databaseUser on the fabric_log database of the ledger's instance."
  }
}

run "no_broker_means_no_spanner_grant" {
  command = plan

  assert {
    condition     = length(google_spanner_database_iam_member.fabricd_fabric_log) == 0
    error_message = "A Spanner grant exists with no broker declared."
  }
}

# The deep brain's registry grant exists only where Spanner does, and a ledger
# is not what it hangs on: Spanner on with no ledger declared grants the deep
# brain alone; Spanner off grants nobody. Mutation: key the entry on
# `var.ledgerd == null` instead of an unconditional entry (the first run's
# member disappears), or make `ledger_database` non-null with Spanner off (the
# second run's `append` still holds the deep brain).
run "the_deep_brain_holds_the_registry_grant_with_spanner_on_and_no_ledger" {
  command = plan

  assert {
    condition     = tolist(module.trust_zones.ledger_grants.append) == tolist(["writer-deepbrain"])
    error_message = "With Spanner on and no ledger declared, the deep brain's registry account is not the one member holding databaseUser on the database."
  }
}

run "with_spanner_off_nobody_holds_a_role_on_a_ledger_database_that_does_not_exist" {
  command = plan

  variables {
    enable_spanner = false
  }

  assert {
    condition     = length(module.trust_zones.ledger_grants.append) == 0 && length(module.trust_zones.ledger_grants.read) == 0
    error_message = "A binding is planned against a ledger database that Spanner being off means does not exist."
  }
}
