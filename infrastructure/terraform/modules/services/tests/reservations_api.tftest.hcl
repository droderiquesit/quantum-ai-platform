# Terraform test: the reservation API is enabled only where reservations are
# (R12-FINOPS-9186). An API enabled for a service with no instance is a quota
# surface and an audit-log stream bought for nothing; one missing is an apply
# that fails at the first reservation. Both halves are asserted.
mock_provider "google" {}

variables {
  project_id = "test-project"
}

run "the_reservation_api_is_on_with_a_warehouse_and_reservations" {
  command = plan

  variables {
    enable_bigquery              = true
    enable_bigquery_reservations = true
  }

  assert {
    condition     = contains(keys(output.enabled), "bigqueryreservation.googleapis.com") && contains(keys(output.enabled), "bigquery.googleapis.com")
    error_message = "Reservations are on and the reservation API is not."
  }
}

run "the_reservation_api_is_off_by_default" {
  command = plan

  variables {
    enable_bigquery = false
  }

  assert {
    condition     = !contains(keys(output.enabled), "bigqueryreservation.googleapis.com")
    error_message = "The reservation API is on with no warehouse to reserve for."
  }
}

# Reservations asked for without a warehouse are refused rather than quietly
# left off. Mutation: delete the validation on enable_bigquery_reservations.
run "reservations_without_a_warehouse_are_refused" {
  command = plan

  variables {
    enable_bigquery              = false
    enable_bigquery_reservations = true
  }

  expect_failures = [var.enable_bigquery_reservations]
}

run "the_reservation_api_is_off_when_nothing_asks_for_it" {
  command = plan

  variables {
    enable_bigquery = true
  }

  assert {
    condition     = !contains(keys(output.enabled), "bigqueryreservation.googleapis.com")
    error_message = "The reservation API is on with no reservation set."
  }
}
