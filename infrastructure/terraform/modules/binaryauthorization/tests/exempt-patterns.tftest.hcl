# The exemption list's match-all refusal, planned (R12-CICD-8030).
#
# `exempt_image_patterns` is the one way an image runs unsigned. Its
# validation refuses a pattern that would exempt every image. Until this file
# existed the refusal was held only by a Rust test that searched
# variables.tf for the condition's text, which a `true ||` in front of the
# condition satisfies while turning the refusal off. A plan is what shows
# whether the refusal fires; and the admitting runs below show it does not
# refuse everything.
#
# Mocked provider and `command = plan`: no credential, no project, nothing
# created.

mock_provider "google" {
  mock_data "google_kms_crypto_key_version" {
    defaults = {
      id = "projects/p/locations/l/keyRings/r/cryptoKeys/k/cryptoKeyVersions/1"
      public_key = [{
        pem       = "-----BEGIN PUBLIC KEY-----\nMOCK\n-----END PUBLIC KEY-----\n"
        algorithm = "RSA_SIGN_PKCS1_4096_SHA512"
      }]
    }
  }
}

variables {
  project_id         = "binauthz-plan-harness"
  environment        = "dev"
  labels             = {}
  key_ring_id        = "projects/p/locations/l/keyRings/r"
  ci_service_account = "ci@binauthz-plan-harness.iam.gserviceaccount.com"
}

run "no_exemption_is_the_default" {
  command = plan

  assert {
    condition     = length(var.exempt_image_patterns) == 0
    error_message = "exemptions no longer default empty"
  }
}

run "one_exact_repository_is_admitted" {
  command = plan

  variables {
    exempt_image_patterns = ["us-docker.pkg.dev/vendor/images/tool"]
  }
}

run "a_bare_star_is_refused" {
  command = plan

  variables {
    exempt_image_patterns = ["*"]
  }

  expect_failures = [var.exempt_image_patterns]
}

run "a_double_star_is_refused" {
  command = plan

  variables {
    exempt_image_patterns = ["**"]
  }

  expect_failures = [var.exempt_image_patterns]
}

run "a_star_slash_star_is_refused" {
  command = plan

  variables {
    exempt_image_patterns = ["*/*"]
  }

  expect_failures = [var.exempt_image_patterns]
}

run "a_star_slash_double_star_is_refused" {
  command = plan

  variables {
    exempt_image_patterns = ["*/**"]
  }

  expect_failures = [var.exempt_image_patterns]
}

run "surrounding_whitespace_does_not_hide_a_match_all" {
  command = plan

  variables {
    exempt_image_patterns = ["  *  "]
  }

  expect_failures = [var.exempt_image_patterns]
}

run "one_match_all_among_good_patterns_refuses_the_list" {
  command = plan

  variables {
    exempt_image_patterns = ["us-docker.pkg.dev/vendor/images/tool", "*"]
  }

  expect_failures = [var.exempt_image_patterns]
}
