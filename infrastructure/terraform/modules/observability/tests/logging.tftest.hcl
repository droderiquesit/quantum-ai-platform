# Terraform test: the workload log bucket has a bounded retention
#
# R12-OBS-10058. The retention is a plan-time number, so it is read from a
# plan against a mocked provider; the variable's bound is exercised on both
# sides, because a gate that only refuses is indistinguishable from one that
# refuses everything.
mock_provider "google" {}

variables {
  project_id            = "test-project"
  environment           = "test"
  labels                = {}
  notification_channels = []
  log_bucket_location   = "europe-west2"
}

run "the_default_retention_is_planned_on_the_dedicated_bucket" {
  command = plan

  assert {
    condition     = google_logging_project_bucket_config.workloads.retention_days == 90
    error_message = "the workload log bucket is not planned with the default 90-day retention."
  }

  assert {
    condition     = google_logging_project_bucket_config.workloads.bucket_id != "_Default"
    error_message = "the module manages the project's _Default bucket, which this repository did not create."
  }
}

run "a_retention_at_the_ceiling_is_admitted" {
  command = plan

  variables {
    log_retention_days = 400
  }

  assert {
    condition     = google_logging_project_bucket_config.workloads.retention_days == 400
    error_message = "a retention of 400 days was not planned."
  }
}

run "a_retention_past_the_ceiling_is_refused" {
  command = plan

  variables {
    log_retention_days = 401
  }

  expect_failures = [var.log_retention_days]
}

run "a_zero_retention_is_refused" {
  command = plan

  variables {
    log_retention_days = 0
  }

  expect_failures = [var.log_retention_days]
}

# R12-GOV-10004: the workload logs are data, so their bucket sits inside the
# United States and European Union set. `global` is refused at plan, and a
# region inside the set is admitted, so the gate is shown to tell the two
# apart rather than to refuse everything.
run "the_workload_log_bucket_sits_in_the_region_it_is_given" {
  command = plan

  assert {
    condition     = google_logging_project_bucket_config.workloads.location == "europe-west2"
    error_message = "the workload log bucket is not planned in the location it was given."
  }
}

run "a_global_workload_log_bucket_is_refused" {
  command = plan

  variables {
    log_bucket_location = "global"
  }

  expect_failures = [var.log_bucket_location]
}

run "an_asian_workload_log_bucket_is_refused" {
  command = plan

  variables {
    log_bucket_location = "asia-east1"
  }

  expect_failures = [var.log_bucket_location]
}
