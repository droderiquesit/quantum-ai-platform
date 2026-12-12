# R12-EXEC-5075, owner decision 33.113, planned rather than read.
#
# The node's per-venue quote rate and message-to-trade ratio reach the binary
# as QIP_VENUE_QUOTE_LIMITS in node.env. Until this variable existed no
# environment could state them, so every node ran the fallback ceiling and a
# ratio that narrowed and never refused. Per ADR 0069 the harness proves both
# halves: the decided figures plan and the rendered script carries them byte
# for byte, and a malformed entry, a venue the node does not hold, a ratio
# interval under the decision's 1,000 ms floor, and a value that would write a
# second line into node.env are each refused at plan time.

mock_provider "google" {}

variables {
  project_id            = "quote-limits-plan-harness"
  environment           = "dev"
  node_id               = "harness"
  region                = "us-east4"
  zone                  = "us-east4-a"
  network_id            = "projects/quote-limits-plan-harness/global/networks/harness"
  subnet_cidr           = "10.0.48.0/24"
  boot_image            = "projects/quote-limits-plan-harness/global/images/qip-node-harness"
  venues                = { "simulated-1" = { cidr = "192.0.2.0/24", port = 443 } }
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

run "the_decided_simulated_venue_figures_are_written_to_the_node_byte_for_byte" {
  command = plan

  variables {
    venue_quote_limits = "simulated-1=2048:1024:256:1024:32:256:60000"
  }

  assert {
    condition     = strcontains(google_compute_instance_template.node.metadata["startup-script"], "\nQIP_VENUE_QUOTE_LIMITS=simulated-1=2048:1024:256:1024:32:256:60000\n")
    error_message = "the startup script does not write the decided QIP_VENUE_QUOTE_LIMITS line into node.env, so the ratio would only narrow"
  }
}

# The standby renders the same template from its own templatefile call, so
# a node promoted to hold the cell must carry the same limits; a figure
# reaching the primary alone would leave the standby on the fallback.
run "a_standby_is_written_the_same_figures_as_its_primary" {
  command = plan

  variables {
    standby_enabled     = true
    standby_zone        = "us-east4-c"
    standby_subnet_cidr = "10.0.49.0/24"
    fencing_lease_path  = "/var/lib/qip/fencing/lease.json"
    venue_quote_limits  = "simulated-1=2048:1024:256:1024:32:256:60000"
  }

  assert {
    condition     = strcontains(google_compute_instance_template.standby[0].metadata["startup-script"], "\nQIP_VENUE_QUOTE_LIMITS=simulated-1=2048:1024:256:1024:32:256:60000\n")
    error_message = "the standby's startup script does not carry the decided QIP_VENUE_QUOTE_LIMITS line"
  }
}

run "unset_writes_the_key_with_an_empty_value_so_the_choice_is_visible" {
  command = plan

  assert {
    condition     = strcontains(google_compute_instance_template.node.metadata["startup-script"], "\nQIP_VENUE_QUOTE_LIMITS=\n")
    error_message = "the startup script omits QIP_VENUE_QUOTE_LIMITS when unset, so nothing says the limits are the fallback"
  }
}

run "a_malformed_entry_is_refused" {
  command = plan

  variables {
    venue_quote_limits = "simulated-1=2048:1024:256:1024:32:256:60000:1"
  }

  expect_failures = [var.venue_quote_limits]
}

# A command substitution in a field the interval check never reads: only
# the form check stands between it and a root shell at boot.
run "a_shell_expansion_inside_an_entry_is_refused" {
  command = plan

  variables {
    venue_quote_limits = "simulated-1=2048:$(reboot):256:1024:32:256:60000"
  }

  expect_failures = [var.venue_quote_limits]
}

run "a_venue_the_node_does_not_hold_is_refused" {
  command = plan

  variables {
    venue_quote_limits = "XLON=2048:1024:256:1024:32:256:60000"
  }

  expect_failures = [var.venue_quote_limits]
}

run "a_ratio_interval_under_one_second_is_refused" {
  command = plan

  variables {
    venue_quote_limits = "simulated-1=2048:1024:256:1024:32:256:999"
  }

  expect_failures = [var.venue_quote_limits]
}

run "a_value_that_would_write_a_second_line_into_node_env_is_refused" {
  command = plan

  variables {
    venue_quote_limits = "simulated-1=2048:1024:256:1024:32:256:60000\nQIP_TLS_MODE=plaintext"
  }

  expect_failures = [var.venue_quote_limits]
}
