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

    True is therefore refused unless `docker_hub_remote` names the Docker Hub
    remote and `restrict_egress` is on, which writes the rule that lets the
    pool reach crates.io (decisions 33.40, 33.466; Artifact Registry has no
    Cargo remote). The refusal is the point: a flag set to true on a pool whose
    base image and crates have nowhere to come from produces no error at plan
    time and a build that fails at its first `cargo fetch`.
  EOT
  type        = bool
  default     = false

  validation {
    condition     = !var.no_external_ip || (var.docker_hub_remote != null && var.restrict_egress)
    error_message = "no_external_ip = true needs docker_hub_remote naming the Docker Hub remote repository and restrict_egress on: a worker with no public address has no other route to its base image, and crates.io is reachable only through the egress rule that names it, so the pool could not build."
  }
}

variable "docker_hub_remote" {
  description = <<-EOT
    The Artifact Registry remote repository, in this project and this region,
    that a worker with no public address pulls its base image through:
    `projects/<project>/locations/<region>/repositories/<name>`. Null while the
    workers have public addresses. This module can create it
    (`docker_hub_remote_enabled`); it does not make any build read from it,
    which is a release act. There is no crates.io counterpart, because Artifact
    Registry has no Cargo remote.
  EOT
  type        = string
  default     = null

  validation {
    condition     = var.docker_hub_remote == null ? true : can(regex("^projects/[a-z][a-z0-9-]{4,28}[a-z0-9]/locations/[a-z]+-[a-z]+[0-9]+/repositories/[a-z]([a-z0-9-]{0,61}[a-z0-9])?$", var.docker_hub_remote))
    error_message = "docker_hub_remote must name a repository as projects/<project>/locations/<region>/repositories/<name>."
  }

  validation {
    condition     = var.docker_hub_remote == null ? true : try(startswith(var.docker_hub_remote, "projects/${var.project_id}/locations/${var.region}/repositories/"), false)
    error_message = "The Docker Hub remote must be a repository of this project in this region: a remote served from elsewhere is a route out of the build plane, not one inside it."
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

variable "docker_hub_remote_enabled" {
  description = <<-EOT
    Whether this module creates the one Artifact Registry remote repository
    that mirrors Docker Hub (`qip-<env>-docker-hub`, the DOCKER_HUB preset).
    Off by default: nothing reads from it until the build's base image is moved
    onto it, which is a release act and not a change here (decision 33.466).

    There is no remote for crates.io. Artifact Registry offers remote
    repositories for Docker, Go, Maven, npm, Python and Apt/Yum, and none for
    Cargo, so a worker with no public address reaches crates.io only through
    the egress rule `restrict_egress` writes, to `index.crates.io` and
    `static.crates.io`, beside the other members of the reviewed set.
  EOT
  type        = bool
  default     = false
  nullable    = false
}

variable "egress_firewall_policy" {
  description = "The name of the Engineering network's firewall policy (modules/network's baseline policy), which the egress rules are added to. Null while restrict_egress is false."
  type        = string
  default     = null
}

variable "restrict_egress" {
  description = <<-EOT
    Whether the pool's reserved range may reach only `index.crates.io`,
    `static.crates.io`, `registry.npmjs.org` (the front-end builds' `npm ci`),
    `dl-cdn.alpinelinux.org` (the portal's `apk add`),
    this region's Artifact Registry host (`<region>-docker.pkg.dev`) and
    `gcr.io` (the build step's own image), on 443; Google APIs on the restricted VIP (199.36.153.4/30), on 443; and the
    metadata server (169.254.169.254), on 80; and nothing else: three allow
    rules and one deny rule on everything else from the range, in the network
    firewall policy named by `egress_firewall_policy`. See `egress.tf` for why
    each is in the set and what the documentation does not say. Off by default.

    What this does not show: the rules govern traffic that reaches the
    Engineering VPC from the range. Whether a Cloud Build private pool's
    internet-bound traffic traverses the consumer network at all is a property
    of Google's service that no test here can observe, and it is the first thing
    the release step's first pool build must show.
  EOT
  type        = bool
  default     = false
  nullable    = false

  validation {
    condition     = !var.restrict_egress || var.egress_firewall_policy != null
    error_message = "restrict_egress writes rules into a firewall policy, so egress_firewall_policy must name one."
  }
}

variable "egress_rule_priority" {
  description = "The priority of the first allow rule; the two address allows take the next two numbers and the deny rule the one after, so every allow is evaluated before it. Lower numbers win."
  type        = number
  default     = 2000

  validation {
    condition     = var.egress_rule_priority >= 100 && var.egress_rule_priority <= 65000 && floor(var.egress_rule_priority) == var.egress_rule_priority
    error_message = "egress_rule_priority must be a whole number between 100 and 65000, so the deny rule three numbers after it is a valid priority."
  }
}

variable "project_number" {
  description = "The project's number, which names the Artifact Registry service agent the remote's key is granted to. Null while docker_hub_remote_enabled is false."
  type        = number
  default     = null

  validation {
    condition     = !var.docker_hub_remote_enabled || var.project_number != null
    error_message = "docker_hub_remote_enabled needs project_number: the remote's key is granted to the Artifact Registry service agent, which the number names."
  }
}
