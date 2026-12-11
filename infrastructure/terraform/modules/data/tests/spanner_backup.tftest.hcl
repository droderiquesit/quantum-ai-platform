# Terraform test: the ledger's scheduled backup (R12-LEDGER-8140, owner
# decision 33.173).
#
# The requirement's check is that the plan shows a backup schedule and a
# version_retention_period. The retention was planned before this file; the
# schedule did not exist. These runs plan both with Spanner and the schedule
# on against a mocked provider, prove the schedule is absent unless named,
# and prove a schedule with no database is refused. `command = plan`
# throughout, as every harness here.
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

run "the_ledger_plans_a_daily_incremental_backup_kept_seven_days_and_seven_days_of_recovery" {
  command = plan

  variables {
    enable_spanner          = true
    spanner_backup_schedule = true
  }

  assert {
    condition     = length(google_spanner_backup_schedule.positions) == 1
    error_message = "spanner_backup_schedule = true planned no backup schedule"
  }

  assert {
    condition = (
      google_spanner_backup_schedule.positions[0].retention_duration == "604800s"
      && google_spanner_backup_schedule.positions[0].spec[0].cron_spec[0].text == "0 2 * * *"
      && length(google_spanner_backup_schedule.positions[0].incremental_backup_spec) == 1
      && length(google_spanner_backup_schedule.positions[0].full_backup_spec) == 0
      && google_spanner_backup_schedule.positions[0].encryption_config[0].encryption_type == "USE_DATABASE_ENCRYPTION"
      && google_spanner_backup_schedule.positions[0].database == "positions"
    )
    error_message = "the ledger's backup must be daily, incremental, kept seven days and encrypted as the database is"
  }

  assert {
    condition     = contains(google_spanner_database.positions[0].ddl, "ALTER DATABASE `positions` SET OPTIONS (version_retention_period = '7d')")
    error_message = "the ledger database no longer plans seven days of point-in-time recovery"
  }
}

run "no_schedule_is_planned_unless_named" {
  command = plan

  variables {
    enable_spanner = true
  }

  assert {
    condition     = length(google_spanner_backup_schedule.positions) == 0
    error_message = "a backup schedule was planned that nobody turned on; backups are billed and off by default"
  }
}

run "a_schedule_with_no_database_is_refused" {
  command = plan

  variables {
    enable_spanner          = false
    spanner_backup_schedule = true
  }

  expect_failures = [var.spanner_backup_schedule]
}
