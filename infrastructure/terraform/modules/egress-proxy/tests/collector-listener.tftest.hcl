# Decision 33.468: the bootstrap's collector listener and cluster name their
# host by a token this module fills from the collector's own output. Planned
# against mocks, no credential. The admission runs (host set, host null) and
# the refusal run (a host that is not run.app) are one shape each.
#
# Mutation of the substitution: drop the `replace` in `local.bootstrap`; the
# "set" run then fails on the surviving token. Mutation of the strip: drop a
# `regexreplace`; the "null" run then fails on the token and the dialled set.

mock_provider "google" {}
mock_provider "google-beta" {}

variables {
  project_id   = "egress-proxy-plan-harness"
  environment  = "dev"
  region       = "us-east4"
  labels       = {}
  image_prefix = "us-east4-docker.pkg.dev/egress-proxy-plan-harness/qip"
  allowed_upstreams = [
    "storage.googleapis.com",
    "bigquery.googleapis.com",
    "europe-west2-aiplatform.googleapis.com",
    "quantum.cloud.ibm.com",
    "api.quantum.ibm.com",
    "api.frankfurter.dev",
    "router.huggingface.co",
  ]
}

run "no_collector_renders_no_listener_and_no_cluster" {
  command = plan

  assert {
    condition     = !strcontains(output.bootstrap, "__QIP_COLLECTOR_HOST__") && !strcontains(output.bootstrap, "collector_run_app") && !strcontains(output.bootstrap, "name: collector") && !strcontains(output.bootstrap, "BEGIN collector")
    error_message = "With no collector host the rendered bootstrap still names the collector (token or section)."
  }

  assert {
    condition     = output.dialled_upstreams == sort(var.allowed_upstreams)
    error_message = "With no collector host the proxy dials something besides the allowlist."
  }

  assert {
    condition     = !contains(keys(output.endpoints), "collector")
    error_message = "With no collector host an endpoint for it is still published."
  }
}

run "a_collector_host_renders_the_listener_and_dials_only_that_host_more" {
  command = plan

  variables {
    collector_host = "qip-dev-openobserve-123456789012.us-east4.run.app"
  }

  assert {
    condition     = !strcontains(output.bootstrap, "__QIP_COLLECTOR_HOST__")
    error_message = "The token survived substitution."
  }

  assert {
    condition     = length(regexall("qip-dev-openobserve-123456789012\\.us-east4\\.run\\.app", output.bootstrap)) >= 4
    error_message = "The host is not in the listener rewrite, the cluster address, the SNI and the certificate matcher."
  }

  assert {
    condition     = output.dialled_upstreams == sort(concat(var.allowed_upstreams, ["qip-dev-openobserve-123456789012.us-east4.run.app"]))
    error_message = "The proxy does not dial exactly the allowlist plus the collector."
  }

  assert {
    condition     = output.endpoints["collector"] == "http://127.0.0.1:9107"
    error_message = "The collector listener is not published on its loopback port."
  }
}

run "a_collector_host_that_is_not_run_app_is_refused" {
  command = plan

  variables {
    collector_host = "collector.example.com"
  }

  expect_failures = [var.collector_host]
}
