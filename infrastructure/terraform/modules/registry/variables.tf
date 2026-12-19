variable "project_id" {
  type = string
}

variable "region" {
  type = string
}

variable "environment" {
  type = string
}

variable "labels" {
  type = map(string)
}

variable "ci_service_account" {
  description = "The pipeline's service account. Pushes; cannot delete."
  type        = string
}

variable "pull_service_accounts" {
  description = <<-EOT
    The accounts permitted to pull, keyed by the workload they belong to.
    The node service account belongs here, because the kubelet pulls as the
    node rather than as the pod.

    Empty by default: a registry nothing can read is useless and obvious, and a
    registry everything can read is useful and invisible.

    A map and not a list, and the keys are the point. These emails are
    produced by another module, so a command with no plan behind it —
    `terraform import`, which the reclaim step in `infra.yml` runs against an
    environment being rebuilt from nothing — cannot know them, and a
    `for_each` over a set of unknown strings is a refusal rather than an
    empty grant. Keys fixed here, values arriving at apply, is Terraform's
    own remedy and the shape the evidence module now uses for the same
    reason.
  EOT

  type    = map(string)
  default = {}
}

# The project number, for the Cloud Run service agent's own name.
#
# Not the project id: a service agent is named by number, and the two are
# different strings for the same project. Passed in rather than looked up
# here so this module makes no API call of its own.
variable "project_number" {
  description = "The numeric project id, used to name the Cloud Run service agent that pulls images."
  type        = number
}

# The environment's key ring, for the key the two GENERIC repositories are
# encrypted with (SEC-046). The ring is `modules/secrets`', as every other
# keyed store's is; the key itself is this module's own.
variable "key_ring_id" {
  description = "The environment's KMS key ring, as projects/<project>/locations/<region>/keyRings/<ring>. The registry's key is created in it."
  type        = string
  nullable    = false

  # Artifact Registry encrypts a repository only with a key in the
  # repository's own location, and says so at apply — after the plan has been
  # read and half the environment built. Every repository here is in
  # `var.region`, so the ring has to be there too, and the plan says so first.
  validation {
    condition     = can(regex("^projects/[^/]+/locations/${var.region}/keyRings/[^/]+$", var.key_ring_id))
    error_message = "key_ring_id must be a key ring in ${var.region} (projects/<project>/locations/${var.region}/keyRings/<ring>). Artifact Registry refuses a key from any other location, and refuses it only at apply."
  }
}

variable "kms_protection_level" {
  description = "Protection level for the registry key. Set from the root's single value so the platform cannot be HSM for one key and software for another."
  type        = string
  default     = "SOFTWARE"

  validation {
    # Defended here as well as at the root, as `modules/evidence` does: this
    # module is callable on its own. EXTERNAL and EXTERNAL_VPC need an EKM
    # connection this configuration does not declare.
    condition     = contains(["SOFTWARE", "HSM"], var.kms_protection_level)
    error_message = "kms_protection_level must be exactly \"SOFTWARE\" or \"HSM\"."
  }
}

# Later environments' principals, read-only on the image repository (R12
# CICD-9112); the grant and the reasoning are in promotion.tf.
variable "promotion_readers" {
  description = "Principals in later environments granted roles/artifactregistry.reader on the image repository, as IAM members (`serviceAccount:…`). Read only, never writer."
  type        = set(string)
  default     = []
  nullable    = false

  validation {
    condition = alltrue([
      for member in var.promotion_readers :
      can(regex("^serviceAccount:[a-z0-9-]+@[a-z0-9.-]+\\.iam\\.gserviceaccount\\.com$", member))
    ])
    error_message = "Every promotion reader is one service account, written `serviceAccount:<name>@<domain>.iam.gserviceaccount.com`. A user, a group, a domain, allUsers or allAuthenticatedUsers is refused: the build registry is read by pipelines and service agents, not by people."
  }
}

# R12-RES-9177: a release artifact must survive the loss of the registry's
# region. Null declares no second repository, which is every environment
# today; a value is a region other than `region`, where the same immutable
# image repository is declared for the release pipeline to copy each
# promoted digest into before prod is promoted.
variable "secondary_region" {
  description = "The region of the secondary image repository release artifacts are replicated to before prod promotion, or null for none. Must differ from `region`."
  type        = string
  default     = null

  validation {
    condition     = var.secondary_region == null || can(regex("^[a-z]+-[a-z]+[0-9]$", var.secondary_region))
    error_message = "secondary_region is a Google Cloud region name such as us-west1, or null."
  }

  validation {
    # A "secondary" in the primary's own region shares its failure domain:
    # the region loss it exists for takes both. Refused rather than accepted
    # as a copy that protects against nothing.
    condition     = var.secondary_region != var.region
    error_message = "secondary_region equals region; a secondary repository in the primary's region is lost with it. Name another region, or leave it null."
  }
}

variable "pack_publisher_service_account" {
  description = <<-EOT
    The model-pack publisher's service account email, or null (R12-MODEL-10084).

    When set it may write to the GENERIC `qip-deployments-<env>` repository
    and to nothing else: a signed model pack is uploaded there by
    model-pack-publish.yml after the two-person signature, never before. It
    holds the writer role, which pushes and cannot delete, on that one
    repository; it gets no grant on the image or package repositories.
  EOT
  type        = string
  default     = null

  validation {
    condition     = var.pack_publisher_service_account == null || can(regex("^[a-z][a-z0-9-]*@[a-z0-9-]+\\.iam\\.gserviceaccount\\.com$", var.pack_publisher_service_account))
    error_message = "The pack publisher is a service-account email, or null."
  }
}

variable "cleanup_policies_active" {
  description = <<-EOT
    Whether the crate and deployment-bundle repositories' cleanup policies
    delete (R12-CICD-9107, decision 33.484). True by default: a published
    version is named for the sha256 of its bytes, so a version nobody
    deployed is not a thing anybody needs after `cleanup_after_days`, and a
    repository that only grows is a cost with no bound. The container images'
    repository stays in dry-run; it is not this record's.
  EOT
  type        = bool
  default     = true
  nullable    = false
}

variable "cleanup_after_days" {
  description = "How many days a version nobody deployed is kept before the cleanup policy deletes it. 90 by decision 33.484; no shorter than 30."
  type        = number
  default     = 90
  nullable    = false

  validation {
    condition     = var.cleanup_after_days >= 30 && var.cleanup_after_days <= 3650 && floor(var.cleanup_after_days) == var.cleanup_after_days
    error_message = "cleanup_after_days is a whole number of days from 30 to 3650."
  }
}

variable "released_package_prefix" {
  description = <<-EOT
    The package-name prefix a deploy gives the copy of every crate and bundle
    version it published, once the release is deployed (`released-<package>`,
    the same version name, the same bytes), which the cleanup policies keep for
    ever (R12-CICD-9107, decision 33.484). The deploy workflow's marking step
    writes the copy and `registry_publish_step` holds that it does; the
    module's KEEP policy matches the prefix. It is a package name and not a tag
    because Artifact Registry's cleanup documentation says "Formats that don't
    support tags are treated as `untagged`" and does not say a GENERIC
    repository supports them. A version a deploy never marked is a version no
    deployed release names, and is deleted at `cleanup_after_days`.
  EOT
  type        = string
  default     = "released-"
  nullable    = false

  validation {
    condition     = can(regex("^[a-z][a-z0-9-]{0,30}-$", var.released_package_prefix))
    error_message = "released_package_prefix is a lowercase prefix ending in a dash, so it cannot match a package it was not written for."
  }
}
