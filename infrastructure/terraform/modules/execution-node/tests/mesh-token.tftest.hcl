# Decision 33.343, planned rather than read: the node's mesh token.
#
# qip-api serves every cell's lane on its one Cloud Run port and keeps only
# each token's sha256, refusing a lane request whose token is not the one
# for the path's cell. That check binds a lane to its cell only while each
# node can read its own token and no other, so the module admits exactly
# `qip-mesh-token-<node_id>-<environment>` and grants it to the node's own
# account. Per ADR 0069 the harness proves both halves: the node's own
# token is granted, no token grants nothing, and a neighbour's token or
# another environment's is refused at plan time.
#
# Mutations: loosen the validation to the fabric token's prefix regex (the
# neighbour's token plans instead of failing); compare only the node half of
# the name (another environment's token plans instead of failing). Making
# the grant's count unconditional fails the null run too, but on Terraform's
# own refusal of a grant with no secret rather than on its assertion, so the
# assertion there is a statement of intent the provider already enforces.

mock_provider "google" {}

variables {
  project_id            = "mesh-token-plan-harness"
  environment           = "stage"
  node_id               = "harness"
  region                = "us-east4"
  zone                  = "us-east4-a"
  network_id            = "projects/mesh-token-plan-harness/global/networks/harness"
  subnet_cidr           = "10.0.48.0/24"
  boot_image            = "projects/mesh-token-plan-harness/global/images/qip-node-harness"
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

run "a_node_is_granted_its_own_mesh_token_and_only_that_secret" {
  command = plan

  variables {
    mesh_token_secret_id = "qip-mesh-token-harness-stage"
  }

  assert {
    condition     = length(google_secret_manager_secret_iam_member.mesh_token) == 1
    error_message = "the node is not granted its own mesh token, so it cannot authenticate its lane"
  }

  assert {
    condition     = google_secret_manager_secret_iam_member.mesh_token[0].secret_id == "qip-mesh-token-harness-stage"
    error_message = "the node's mesh-token grant names a secret other than its own"
  }

  assert {
    condition     = google_secret_manager_secret_iam_member.mesh_token[0].role == "roles/secretmanager.secretAccessor"
    error_message = "the node's mesh-token grant is not read-only secretAccessor"
  }
}

run "a_node_given_no_mesh_token_is_granted_none" {
  command = plan

  assert {
    condition     = length(google_secret_manager_secret_iam_member.mesh_token) == 0
    error_message = "a node given no mesh token holds a grant on one anyway"
  }
}

run "a_node_given_a_neighbours_mesh_token_is_refused" {
  command = plan

  variables {
    mesh_token_secret_id = "qip-mesh-token-neighbour-stage"
  }

  expect_failures = [var.mesh_token_secret_id]
}

run "a_node_given_another_environments_mesh_token_is_refused" {
  command = plan

  variables {
    mesh_token_secret_id = "qip-mesh-token-harness-prod"
  }

  expect_failures = [var.mesh_token_secret_id]
}
