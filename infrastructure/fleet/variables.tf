variable "project_id" {
  description = "The Google Cloud project the fleet runs in (dev's project, from the environment's tfvars)."
  type        = string

  validation {
    condition     = can(regex("^[a-z][a-z0-9-]{4,28}[a-z0-9]$", var.project_id))
    error_message = "The project id must be a valid Google Cloud project identifier."
  }

  # The placeholder an environment carries before a project exists. A plausible
  # id pointing at nothing fails much later, with a message about something else.
  validation {
    condition     = var.project_id != "unprovisioned"
    error_message = "project_id is 'unprovisioned': there is no project to put the fleet in. Create one and set its id."
  }
}

variable "region" {
  description = "Region for the Job, the bucket and the image repository. The dev environment's own region."
  type        = string
  default     = "us-east4"
}

variable "environment" {
  description = "The environment label. prod is refused: the fleet is development tooling (ADR 0102)."
  type        = string
  default     = "dev"

  validation {
    condition     = contains(["dev", "test", "stage"], var.environment)
    error_message = "environment must be dev, test or stage. The fleet is never in prod."
  }
}

variable "owner" {
  description = "The owner label."
  type        = string
  default     = "research-desk"

  validation {
    condition     = can(regex("^[a-z][a-z0-9_-]{0,62}$", var.owner))
    error_message = "owner must be a valid label value: lower case letters, digits, hyphen, underscore."
  }
}

variable "cost_center" {
  description = "The cost-center label."
  type        = string
  default     = "fleet"

  validation {
    condition     = can(regex("^[a-z][a-z0-9_-]{0,62}$", var.cost_center))
    error_message = "cost_center must be a valid label value: lower case letters, digits, hyphen, underscore."
  }
}

variable "image" {
  description = "The worker image, pinned by digest: a policy that trusts a tag trusts whoever can push it. Null until one has been pushed; the Job is not created without it."
  type        = string
  default     = null

  validation {
    condition     = var.image == null || can(regex("@sha256:[0-9a-f]{64}$", var.image))
    error_message = "image must be pinned by digest (name@sha256:<64 hex>), never by tag."
  }
}

variable "gateway_enabled" {
  description = <<-EOT
    Whether model calls go through the gateway service (R12-SEC-9078, decision
    33.270). False everywhere by default: nothing here is created and the
    worker keeps `roles/aiplatform.user` as before. True: a separate identity,
    `fleet-gateway`, holds `roles/aiplatform.user` and runs the one service
    that calls Vertex AI; the worker keeps no model-call right and may only
    invoke that service. Spend inside the gateway counts inside ADR 0102's USD
    5/day non-model reserve, so the ceiling is the stated one and nothing
    extra. `worker_may_call_models = false` is still the harder stop: it
    removes the gateway's binding as it removes the worker's.
  EOT
  type        = bool
  default     = false
}

variable "gateway_image" {
  description = "The gateway service image, pinned by digest. Null until one has been pushed; the service is not created without it, and while gateway_enabled is true and this is null the worker has no model-call right at all, which fails closed."
  type        = string
  default     = null

  validation {
    condition     = var.gateway_image == null || can(regex("@sha256:[0-9a-f]{64}$", var.gateway_image))
    error_message = "gateway_image must be pinned by digest (name@sha256:<64 hex>), never by tag."
  }
}

variable "parallelism" {
  description = "Tasks run at once: the ladder's current rung (ADR 0102 decision 1). Starts at 8; 40 is the owner's ceiling."
  type        = number
  default     = 8

  validation {
    condition     = var.parallelism >= 1 && var.parallelism <= 40 && floor(var.parallelism) == var.parallelism
    error_message = "parallelism must be a whole number from 1 to 40. Forty is the owner's ceiling and is refused, not clamped, above it."
  }
}

variable "daily_usd_ceiling" {
  description = "The fleet-attributable spend ceiling per day, in USD. Handed to the dispatcher; it is not enforced by Google."
  type        = number
  default     = 25

  validation {
    condition     = var.daily_usd_ceiling > 0 && var.daily_usd_ceiling <= 25
    error_message = "daily_usd_ceiling must be above 0 and at most 25 (ADR 0102 decision 5). Raising it is an amendment to the record, not an edit here."
  }
}

variable "per_slot_usd_cap" {
  description = "The per-slot daily cap in USD: the 20 USD allowance over 40 slots."
  type        = number
  default     = 0.5

  validation {
    condition     = var.per_slot_usd_cap > 0 && var.per_slot_usd_cap <= 0.5
    error_message = "per_slot_usd_cap must be above 0 and at most 0.50 (ADR 0102 decision 5)."
  }
}

variable "task_timeout_seconds" {
  description = "Per-task wall-clock limit. A task that reaches it is stopped and its partial output judged as it is."
  type        = number
  default     = 600

  validation {
    condition     = var.task_timeout_seconds >= 30 && var.task_timeout_seconds <= 3600
    error_message = "task_timeout_seconds must be between 30 and 3600."
  }
}

variable "retention_days" {
  description = "Days packets, outputs and ledger objects are kept. HALT is never aged out."
  type        = number
  default     = 30

  validation {
    condition     = var.retention_days >= 1
    error_message = "retention_days must be at least 1."
  }
}

variable "worker_may_call_models" {
  description = "The harder stop (ADR 0102 decision 5): false removes the worker's aiplatform.user binding and stops spend at the source."
  type        = bool
  default     = true
}

variable "enable_apis" {
  description = "Whether this root enables the required APIs. False: enabling is a separate, human-run step (README.md)."
  type        = bool
  default     = false
}

variable "admitted_models" {
  description = <<-EOT
    The Vertex AI base models the fleet may call, each by its bare model id
    (for example the id ADR 0102's appendix observed, without the
    `publishers/google/models/` prefix). Empty: no model is admitted, and
    none is admitted here by default (decision 33.269). A model id enters
    only by a reviewed commit adding one line to this set, after ADR 0102
    gate 4 has observed it.

    Each admitted model gets a request quota of `parallelism` per minute in
    `global` (`google_cloud_quotas_quota_preference.model_requests`), so the
    project refuses the call a ninth concurrent slot would make at the
    first rung — a ceiling Google holds, beside the dispatcher's own.
  EOT
  type        = set(string)
  default     = []
  nullable    = false

  validation {
    condition     = alltrue([for model in var.admitted_models : can(regex("^[a-z0-9][a-z0-9.-]{0,62}[a-z0-9]$", model))])
    error_message = "An admitted model is a bare model id: lowercase letters, digits, dots and hyphens. A publisher path, a version suffix with @ or a wildcard is refused, because the quota would then name something other than the model gate 4 observed."
  }
}
