# Terraform test: the event fabric's managed log has a database of its own
# (R12-OBS-9146, R12-FABRIC-7136 (a), decision 33.169).
#
# The broker's lease, batch and checkpoint tables live in `fabric_log` on the
# ledger's instance, created from the committed `event-fabric/spanner.ddl`, and
# nothing exists where Spanner is off. Mocked provider, `command = plan`.
mock_provider "google" {}

variables {
  project_id           = "test-project"
  environment          = "test"
  region               = "us-east4"
  enable_cloud_storage = false
  enable_bigquery      = false
  enable_bigtable      = false
  enable_alloydb       = false
  enable_memorystore   = false
  key_ring_id          = "/projects/test-project/locations/us-east4/keyRings/test"
  network_id           = "projects/test-project/global/networks/default"
  labels               = {}
}

run "with_spanner_on_the_fabric_log_is_a_database_of_its_own_with_the_three_tables" {
  command = plan

  variables {
    enable_spanner = true
  }

  assert {
    condition     = google_spanner_database.fabric_log[0].name == "fabric_log" && google_spanner_database.fabric_log[0].name != google_spanner_database.positions[0].name
    error_message = "the fabric log is not a database of its own beside the ledger's."
  }

  assert {
    condition     = length(google_spanner_database.fabric_log[0].ddl) == 3 && alltrue([for table in ["fabric_leases", "fabric_batches", "fabric_checkpoints"] : anytrue([for statement in google_spanner_database.fabric_log[0].ddl : strcontains(statement, "CREATE TABLE ${table} ")])])
    error_message = "the fabric log's DDL is not the lease, batch and checkpoint tables of event-fabric/spanner.ddl."
  }

  assert {
    condition     = google_spanner_database.fabric_log[0].deletion_protection == true
    error_message = "the fabric log is not deletion protected: the acknowledged batches live here."
  }
}

run "with_spanner_off_there_is_no_fabric_log_database" {
  command = plan

  variables {
    enable_spanner = false
  }

  assert {
    condition     = length(google_spanner_database.fabric_log) == 0 && output.spanner_fabric_log_database == null
    error_message = "a fabric log exists with Spanner off."
  }
}

# The gate this database sits behind: a backup schedule with no database is
# refused, so the harness proves a refusal as well as the admissions above.
run "a_backup_schedule_without_spanner_is_refused" {
  command = plan

  variables {
    enable_spanner          = false
    spanner_backup_schedule = true
  }

  expect_failures = [var.spanner_backup_schedule]
}
