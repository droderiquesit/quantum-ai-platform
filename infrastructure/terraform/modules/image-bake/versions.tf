# The provider this module is planned against.
#
# The root pins `hashicorp/google ~> 6.12` and every module it calls inherits
# that range at plan time, but a module that declares nothing implies the
# provider with no constraint wherever it is initialised on its own — by a
# `tests/*.tftest.hcl` harness, by `terraform validate` in this directory, or
# by a reader checking which schema the resources were written against.
# `modules/identity` was in exactly that state and its committed lock had
# drifted to google 8.0.0. `terraform_provider_pins.rs` in qip-acceptance now
# refuses any directory that plans a `google_*` resource without this block.
terraform {
  required_version = ">= 1.9.0"

  required_providers {
    google = {
      source  = "hashicorp/google"
      version = "~> 6.12"
    }
  }
}
