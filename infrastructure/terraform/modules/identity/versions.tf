# The provider this module is planned against.
#
# Declared here, as in `modules/registry` and `modules/network`, for the same
# reason: this module carries a `tests/*.tftest.hcl` harness, so `terraform
# init` runs in it directly. With no `required_providers` the provider was
# implied and unconstrained, and the lock committed beside it pinned
# google 8.0.0 — two majors above the `~> 6.12` the root pins and applies
# with — so the module's tests were proven against a schema no deployment
# plans. `terraform_provider_pins.rs` in qip-acceptance now refuses both the
# missing range and the drifted lock.
terraform {
  required_version = ">= 1.9.0"

  required_providers {
    google = {
      source  = "hashicorp/google"
      version = "~> 6.12"
    }
  }
}
