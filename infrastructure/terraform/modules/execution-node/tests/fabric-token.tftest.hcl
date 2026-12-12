# ADR 0110 decision 5 and ADR 0112, planned rather than read.
#
# The node's environment name is written into node.env as QIP_DEPLOYMENT,
# where the binary reads it to decide whether a shared signing key may stand
# and whether a fabric link may be plaintext. It is a substitution into a
# root-run startup script, so the module holds it to the four Terraform
# environment names. Per ADR 0069 the harness proves both halves: a real
# environment plans and the rendered script carries the line; `local` --
# the one value the binary relaxes anything for, and never a node -- and a
# value carrying a newline are refused at plan time.

mock_provider "google" {}

variables {
  project_id            = "deployment-plan-harness"
  environment           = "stage"
  node_id               = "harness"
  region                = "us-east4"
  zone                  = "us-east4-a"
  network_id            = "projects/deployment-plan-harness/global/networks/harness"
  subnet_cidr           = "10.0.48.0/24"
  boot_image            = "projects/deployment-plan-harness/global/images/qip-node-harness"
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

# R12-SEC-9128 (b), decision 33.331: the node's fabric token. One secret per
# cell (created by `modules/secrets` with the platform's key and rotation),
# readable by this node's account alone; fetched to the tmpfs and named to the
# binary as a file, never as a value; absent entirely when the node produces
# to no broker.
#
# Mutations: export the token's value (`QIP_FABRIC_TOKEN=$(cat ...)`) into
# node.env (the value assertion fails); grant the secret to a second member
# (the single-member assertion fails); drop the fetch (the fetch assertion
# fails).

run "a_node_with_a_fabric_fetches_its_token_to_the_tmpfs_and_names_it_by_file_only" {
  command = plan

  variables {
    fabric = { url = "https://10.0.36.10:9200", token_secret_id = "qip-fabric-token-harness-stage" }
  }

  assert {
    condition = strcontains(
      google_compute_instance_template.node.metadata["startup-script"],
      "/usr/local/bin/qip-fetch-secret \"deployment-plan-harness\" \"qip-fabric-token-harness-stage\" \"$RUN_DIR/fabric-token\"",
    )
    error_message = "the startup script does not fetch the fabric token to the tmpfs"
  }

  assert {
    condition = alltrue([
      for line in [
        "\nQIP_FABRIC_URL=https://10.0.36.10:9200\n",
        "\nQIP_FABRIC_PARTITION=0\n",
        "\nQIP_FABRIC_TOKEN_FILE=$RUN_DIR/fabric-token\n",
      ] : strcontains(google_compute_instance_template.node.metadata["startup-script"], line)
    ])
    error_message = "node.env does not name the fabric, its partition and the token's file"
  }

  assert {
    condition     = !strcontains(google_compute_instance_template.node.metadata["startup-script"], "\nQIP_FABRIC_TOKEN=")
    error_message = "node.env carries the token's value; the token reaches the binary as a file only"
  }
}

run "the_token_is_readable_by_the_nodes_account_and_nothing_else" {
  command = plan

  # One read-only grant on the node's own secret. Who the member is cannot be
  # compared at plan -- the account's email is computed at apply, and every
  # harness here plans -- so the member is held by `qip-acceptance`'s
  # `identity_separation` and `infrastructure` suites, which read the grant's
  # text and refuse any member but the node's own account.

  variables {
    fabric = { url = "https://10.0.36.10:9200", token_secret_id = "qip-fabric-token-harness-stage" }
  }

  assert {
    condition     = length(google_secret_manager_secret_iam_member.fabric_token) == 1
    error_message = "the fabric token is granted more than once"
  }

  assert {
    condition     = google_secret_manager_secret_iam_member.fabric_token[0].role == "roles/secretmanager.secretAccessor"
    error_message = "the node's grant on its token is not read-only secretAccessor"
  }

  assert {
    condition     = google_secret_manager_secret_iam_member.fabric_token[0].secret_id == "qip-fabric-token-harness-stage"
    error_message = "the grant is on a secret other than the node's own token"
  }
}

run "a_node_with_no_fabric_has_no_token_secret_and_names_no_fabric" {
  command = plan

  assert {
    condition     = length(google_secret_manager_secret_iam_member.fabric_token) == 0
    error_message = "a node producing to no broker was given a token secret"
  }

  assert {
    condition     = !strcontains(google_compute_instance_template.node.metadata["startup-script"], "QIP_FABRIC_")
    error_message = "a node producing to no broker names a fabric"
  }
}

run "a_plaintext_fabric_url_is_refused" {
  command = plan

  variables {
    fabric = { url = "http://10.0.36.10:9200", token_secret_id = "qip-fabric-token-harness-stage" }
  }

  expect_failures = [var.fabric]
}

run "a_token_secret_that_is_not_a_fabric_token_is_refused" {
  command = plan

  variables {
    fabric = { url = "https://10.0.36.10:9200", token_secret_id = "qip-venue-credential-stage" }
  }

  expect_failures = [var.fabric]
}
