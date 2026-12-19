variable "project_id" {
  description = "The project the pool, its identity and its staging bucket live in."
  type        = string
}

variable "region" {
  description = "Where the pool and its staging bucket live: the build registry's region, so the saved image never leaves it."
  type        = string
}

variable "environment" {
  description = "dev, test, stage or prod. Only the build environment builds (deploy.yml's BUILD_ENVIRONMENT)."
  type        = string
}

variable "labels" {
  description = "The labels every resource carries."
  type        = map(string)
  default     = {}
}

variable "peered_network_id" {
  description = <<-EOT
    The VPC the pool's workers are peered into: the Engineering/build plane
    network `modules/network` creates for exactly this (GCP-051), and never
    the service network. A build worker peered into the network the
    platform's workloads sit on would be a route from untrusted build input
    to every workload subnet.
  EOT
  type        = string

  validation {
    condition     = can(regex("^projects/[a-z][a-z0-9-]{4,28}[a-z0-9]/global/networks/[a-z]([a-z0-9-]{0,61}[a-z0-9])?$", var.peered_network_id))
    error_message = "peered_network_id must be a network id: projects/<project>/global/networks/<name>."
  }
}

variable "peering_prefix_length" {
  description = <<-EOT
    The size of the range reserved for the pool's workers in the peered
    network. Google requires at least a /24 for a Cloud Build private pool;
    /24 is that floor and is what a single build environment needs.
  EOT
  type        = number
  default     = 24

  validation {
    condition     = var.peering_prefix_length >= 16 && var.peering_prefix_length <= 24
    error_message = "peering_prefix_length must be between 16 and 24: Cloud Build refuses a peered range smaller than a /24."
  }
}

variable "machine_type" {
  description = "The worker shape. A release build of the workspace is CPU-bound; e2-standard-8 is the shape the GitHub runner it replaces approximates."
  type        = string
  default     = "e2-standard-8"

  validation {
    condition     = can(regex("^e2-(standard|highcpu)-(4|8|16|32)$", var.machine_type))
    error_message = "machine_type must be an e2 standard or highcpu shape with 4 to 32 vCPUs, which is what Cloud Build private pools offer."
  }
}

variable "disk_size_gb" {
  description = "Worker disk. Two uncached builds of the workspace and their layers, side by side, for the reproducibility check."
  type        = number
  default     = 200

  validation {
    condition     = var.disk_size_gb >= 100 && var.disk_size_gb <= 4000
    error_message = "disk_size_gb must be between 100 and 4000."
  }
}

variable "no_external_ip" {
  description = <<-EOT
    Whether the workers have no public address. False by default, and the
    reason is stated rather than hidden: the build pulls its base image from
    Docker Hub by digest and its crates from crates.io (`cargo build
    --locked`), and a worker with no address has no route to either — Cloud
    NAT does not translate a peered producer network. True is correct once
    both are served from inside the project (a pull-through Artifact Registry
    remote for each); until then it is a pool that cannot build.

    True is therefore refused unless `pull_through_remotes` names both
    remotes (decision 33.40). The refusal is the point: a flag set to true on
    a pool whose base image and crates have nowhere to come from produces no
    error at plan time and a build that fails at its first `cargo fetch`.
  EOT
  type        = bool
  default     = false

  validation {
    condition     = !var.no_external_ip || var.pull_through_remotes != null
    error_message = "no_external_ip = true needs pull_through_remotes naming both the Docker Hub and the crates.io remote repositories: a worker with no public address has no other route to its base image or its crates, so the pool could not build."
  }
}

variable "pull_through_remotes" {
  description = <<-EOT
    The two Artifact Registry remote repositories, in this project and this
    region, that a worker with no public address pulls through: `docker_hub`
    serves the base image (still named by digest) and `crates_io` serves the
    crates `cargo build --locked` fetches. Each is a repository id,
    `projects/<project>/locations/<region>/repositories/<name>`. Null while the
    workers have public addresses.

    This module names them and refuses a pool that needs them without them;
    it does not create them, and nothing here makes the build read from them.
    Both are stated in the pool ADR draft as what must be true before
    `no_external_ip` is turned on in an environment.
  EOT
  type = object({
    docker_hub = string
    crates_io  = string
  })
  default = null

  validation {
    condition = var.pull_through_remotes == null ? true : alltrue([
      for id in [var.pull_through_remotes.docker_hub, var.pull_through_remotes.crates_io] :
      can(regex("^projects/[a-z][a-z0-9-]{4,28}[a-z0-9]/locations/[a-z]+-[a-z]+[0-9]+/repositories/[a-z]([a-z0-9-]{0,61}[a-z0-9])?$", id))
    ])
    error_message = "pull_through_remotes must name repositories as projects/<project>/locations/<region>/repositories/<name>."
  }

  validation {
    condition = var.pull_through_remotes == null ? true : alltrue([
      for id in [var.pull_through_remotes.docker_hub, var.pull_through_remotes.crates_io] :
      startswith(id, "projects/${var.project_id}/locations/${var.region}/repositories/")
    ])
    error_message = "Both pull-through remotes must be repositories of this project in this region: a remote served from elsewhere is a route out of the build plane, not one inside it."
  }

  validation {
    condition     = var.pull_through_remotes == null ? true : var.pull_through_remotes.docker_hub != var.pull_through_remotes.crates_io
    error_message = "docker_hub and crates_io name the same repository. One remote repository mirrors one upstream, so naming it twice leaves one of the two without a source."
  }
}

variable "ci_service_account" {
  description = "The pipeline's identity (modules/cicd). It submits builds into the pool and runs them as the build identity; it gains nothing else here."
  type        = string
}

variable "key_ring_id" {
  description = "The environment's KMS key ring (modules/secrets). The staging bucket's key is created in it (SEC-046)."
  type        = string
}

variable "kms_protection_level" {
  description = "Protection level for the staging bucket's key. Set from the root's single value so the platform cannot be HSM for one key and software for another."
  type        = string
  default     = "SOFTWARE"

  validation {
    # Defended here as well as at the root, as `modules/evidence` does: this
    # module is callable on its own.
    condition     = contains(["SOFTWARE", "HSM"], var.kms_protection_level)
    error_message = "kms_protection_level must be exactly \"SOFTWARE\" or \"HSM\"."
  }
}
