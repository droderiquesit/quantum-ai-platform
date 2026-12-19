# R12-FABRIC-1027, R12-FABRIC-8092, R12-DATA-8125: the broker that writes the
# locked archive itself holds exactly what it needs: object creator, object
# viewer (it reads each segment back before the segment counts as archived).
# Nothing on the warehouse, nothing on the key (the Cloud Storage service agent
# holds that, and a workload holding a key role is refused elsewhere), and no
# role that could delete or overwrite an object.

mock_provider "google" {}

variables {
  project_id           = "test-project"
  region               = "us-central1"
  environment          = "test"
  labels               = { env = "test" }
  key_ring_id          = "projects/p/locations/l/keyRings/kr"
  network_id           = "projects/p/global/networks/n"
  enable_cloud_storage = true
  bucket_location      = "US"
}

run "a_replicator_holds_creator_and_viewer_on_the_archive_and_nothing_else" {
  command = plan

  variables {
    archive_replicators = ["qip-test-fabricd@test-project.iam.gserviceaccount.com"]
  }

  assert {
    condition = (
      google_storage_bucket_iam_member.archive_replicator_creators["qip-test-fabricd@test-project.iam.gserviceaccount.com"].role == "roles/storage.objectCreator"
      && google_storage_bucket_iam_member.archive_replicator_readers["qip-test-fabricd@test-project.iam.gserviceaccount.com"].role == "roles/storage.objectViewer"
    )
    error_message = "the archive's replicator does not hold creator and viewer on the archive"
  }

  assert {
    condition     = length(google_bigquery_dataset_iam_member.writers) == 0 && length(google_bigquery_dataset_iam_member.readers) == 0
    error_message = "a replicator was given a warehouse role it has no use for"
  }
}

run "no_replicator_means_no_grant" {
  command = plan

  assert {
    condition     = length(google_storage_bucket_iam_member.archive_replicator_creators) == 0
    error_message = "a grant exists with no replicator named"
  }
}

run "a_replicator_that_is_not_a_service_account_is_refused" {
  command = plan

  variables {
    archive_replicators = ["someone@example.com"]
  }

  expect_failures = [var.archive_replicators]
}

run "nothing_is_granted_where_storage_is_off" {
  command = plan

  variables {
    enable_cloud_storage = false
    archive_replicators  = ["qip-test-fabricd@test-project.iam.gserviceaccount.com"]
  }

  assert {
    condition     = length(google_storage_bucket_iam_member.archive_replicator_creators) == 0
    error_message = "a grant names a bucket that was never created"
  }
}
