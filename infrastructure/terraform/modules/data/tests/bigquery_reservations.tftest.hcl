# Terraform test: the BigQuery reservations hold the decision's cap
# (R12-FINOPS-9186, decision 33.139)
#
# Three Standard-edition autoscaling reservations, baseline 0 and at most 50
# slots each, off by default. The assertions read the plan, against a mocked
# provider. Each refusal run has an admitting twin (the first run), because a
# gate that only refuses is indistinguishable from one that refuses everything.
mock_provider "google" {}

variables {
  project_id           = "test-project"
  environment          = "test"
  region               = "us-central1"
  enable_cloud_storage = false
  enable_bigtable      = false
  enable_alloydb       = false
  enable_memorystore   = false
  enable_spanner       = false
  enable_bigquery      = true
  key_ring_id          = "projects/test-project/locations/us-central1/keyRings/test"
  network_id           = "projects/test-project/global/networks/default"
  labels               = {}
}

run "three_reservations_plan_standard_at_a_zero_baseline_and_fifty_slots_and_cost_at_most_the_cap" {
  command = plan

  variables {
    bigquery_reservations = {
      research = { assignee = "projects/qip-research" }
      backtest = { assignee = "projects/qip-backtest" }
      bi       = { assignee = "projects/qip-bi" }
    }
  }

  override_data {
    target = data.google_bigquery_default_service_account.bigquery[0]
    values = {
      email = "bq-123456789012@bigquery-encryption.iam.gserviceaccount.com"
    }
  }

  assert {
    condition     = length(google_bigquery_reservation.this) == 3 && length(google_bigquery_reservation_assignment.this) == 3
    error_message = "Premise: three reservations and three assignments were not planned, so nothing below is read."
  }

  assert {
    condition = alltrue([
      for r in values(google_bigquery_reservation.this) :
      r.edition == "STANDARD" && r.slot_capacity == 0 && r.autoscale[0].max_slots == 50 && r.ignore_idle_slots == false
    ])
    error_message = "A reservation is not Standard edition at baseline 0 and 50 slots with idle slots not lent."
  }

  assert {
    condition     = alltrue([for a in values(google_bigquery_reservation_assignment.this) : a.job_type == "QUERY"])
    error_message = "An assignment is not for QUERY jobs."
  }

  # 150 slots x $0.04 x 730 hours = $4,380, the owner's hard cap.
  assert {
    condition     = sum([for r in values(google_bigquery_reservation.this) : r.autoscale[0].max_slots]) * 0.04 * 730 <= 4380
    error_message = "The reservations' ceilings add up to more than the $4,380 a month hard cap."
  }
}

run "no_reservation_is_planned_by_default" {
  command = plan

  override_data {
    target = data.google_bigquery_default_service_account.bigquery[0]
    values = {
      email = "bq-123456789012@bigquery-encryption.iam.gserviceaccount.com"
    }
  }

  assert {
    condition     = length(google_bigquery_reservation.this) == 0 && length(google_bigquery_reservation_assignment.this) == 0
    error_message = "A reservation was planned with none named."
  }
}

run "a_ceiling_above_fifty_slots_is_refused" {
  command = plan

  variables {
    bigquery_reservations = {
      research = { assignee = "projects/qip-research", max_slots = 51 }
    }
  }

  override_data {
    target = data.google_bigquery_default_service_account.bigquery[0]
    values = {
      email = "bq-123456789012@bigquery-encryption.iam.gserviceaccount.com"
    }
  }

  expect_failures = [var.bigquery_reservations]
}

run "a_fourth_reservation_name_is_refused" {
  command = plan

  variables {
    bigquery_reservations = {
      adhoc = { assignee = "projects/qip-adhoc" }
    }
  }

  override_data {
    target = data.google_bigquery_default_service_account.bigquery[0]
    values = {
      email = "bq-123456789012@bigquery-encryption.iam.gserviceaccount.com"
    }
  }

  expect_failures = [var.bigquery_reservations]
}

run "two_reservations_for_one_assignee_are_refused" {
  command = plan

  variables {
    bigquery_reservations = {
      research = { assignee = "projects/qip-shared" }
      bi       = { assignee = "projects/qip-shared" }
    }
  }

  override_data {
    target = data.google_bigquery_default_service_account.bigquery[0]
    values = {
      email = "bq-123456789012@bigquery-encryption.iam.gserviceaccount.com"
    }
  }

  expect_failures = [var.bigquery_reservations]
}

run "an_assignee_that_is_not_a_resource_name_is_refused" {
  command = plan

  variables {
    bigquery_reservations = {
      research = { assignee = "qip-research" }
    }
  }

  override_data {
    target = data.google_bigquery_default_service_account.bigquery[0]
    values = {
      email = "bq-123456789012@bigquery-encryption.iam.gserviceaccount.com"
    }
  }

  expect_failures = [var.bigquery_reservations]
}

run "reservations_without_a_warehouse_plan_nothing_rather_than_slots_for_nothing" {
  command = plan

  variables {
    enable_bigquery = false
    bigquery_reservations = {
      research = { assignee = "projects/qip-research" }
    }
  }

  assert {
    condition     = length(google_bigquery_reservation.this) == 0
    error_message = "A reservation was planned with no warehouse."
  }
}
