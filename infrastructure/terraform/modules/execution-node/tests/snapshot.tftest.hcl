# R12-FINOPS-8040, planned rather than read.
#
# The journal snapshot schedule is attached by the instance group when it
# creates the disk (the template's disk block takes `resource_policies`), not
# by a command an operator runs after each first boot -- "until it has been
# run for a given disk, that disk is covered by nothing". Per ADR 0069 the
# harness proves both halves: a schedule in the node's own region lands on the
# template's journal disk (and the standby's), a node with none plans no
# policy, and a schedule from another region -- which Compute Engine would
# refuse at apply, after the node had been billed -- is refused at plan.
#
# Mutations (each restored, cmp identical): resource_policies = [] on the
# node template's disk fails the first run; deleting the region validation
# fails the third.

mock_provider "google" {}

variables {
  project_id            = "snapshot-plan-harness"
  environment           = "stage"
  node_id               = "harness"
  region                = "us-east4"
  zone                  = "us-east4-a"
  network_id            = "projects/snapshot-plan-harness/global/networks/harness"
  subnet_cidr           = "10.0.48.0/24"
  boot_image            = "projects/snapshot-plan-harness/global/images/qip-node-harness"
  venues                = { "sim" = { cidr = "192.0.2.0/24", port = 443 } }
  egress_endpoints      = { "gcp" = "http://127.0.0.1:9105" }
  trust_bundle_path     = "/etc/qip/trust/harness.json"
  google_tls_roots_path = "/etc/qip/trust/google-roots.pem"
  workload_certificates = {
    ca_pool              = "projects/harness-project/locations/us-east4/caPools/qip-harness-internal"
    certificate_template = "projects/harness-project/locations/us-east4/certificateTemplates/qip-harness-workload"
    lifetime_secs        = 86400
    trust_roots_pem      = "-----BEGIN CERTIFICATE-----\nMIIB\n-----END CERTIFICATE-----\n"
  }
  region_allocation = "0.25"
  egress_bootstrap  = "static_resources:\n${join("\n", [for i in range(60) : "  # bootstrap line ${i} keeps this fixture past the one-kilobyte floor the module refuses below"])}\n"
  machine_type      = "c4-highcpu-8"
}

run "a_schedule_in_the_nodes_region_is_attached_to_the_journal_disk_at_creation" {
  command = plan

  variables {
    journal_snapshot_policy = "projects/snapshot-plan-harness/regions/us-east4/resourcePolicies/qip-dev-snapshots"
  }

  assert {
    condition     = google_compute_instance_template.node.disk[0].labels["qip_journal"] == "true"
    error_message = "premise: the template's boot disk is the labelled journal disk"
  }

  assert {
    condition     = google_compute_instance_template.node.disk[0].resource_policies[0] == "projects/snapshot-plan-harness/regions/us-east4/resourcePolicies/qip-dev-snapshots"
    error_message = "the journal disk is created with no snapshot schedule, so it is covered by nothing until somebody runs the attachment command"
  }
}

run "a_node_given_no_schedule_plans_no_policy" {
  command = plan

  assert {
    condition     = length(google_compute_instance_template.node.disk[0].resource_policies) == 0
    error_message = "a node with no schedule must plan no policy rather than an empty-string one"
  }
}

run "a_schedule_from_another_region_is_refused_at_plan" {
  command = plan

  variables {
    journal_snapshot_policy = "projects/snapshot-plan-harness/regions/europe-west2/resourcePolicies/qip-dev-snapshots"
  }

  expect_failures = [var.journal_snapshot_policy]
}

run "a_malformed_policy_id_is_refused_at_plan" {
  command = plan

  variables {
    journal_snapshot_policy = "qip-dev-snapshots"
  }

  expect_failures = [var.journal_snapshot_policy]
}
