variable "project_id" {
  type = string
}

variable "environment" {
  type = string
}

variable "labels" {
  type = map(string)
}

variable "notification_channels" {
  type = list(string)
}

variable "billing_budget_enabled" {
  description = "Create the monthly spend budget. False by default so no environment changes unless it opts in. A budget alerts; it does not cap spend."
  type        = bool
  default     = false
}

variable "billing_account_id" {
  description = "Billing account the budget attaches to. Required when billing_budget_enabled; supplied outside the committed tfvars."
  type        = string
  default     = null

  validation {
    condition     = var.billing_account_id == null || can(regex("^[0-9A-F]{6}-[0-9A-F]{6}-[0-9A-F]{6}$", var.billing_account_id))
    error_message = "billing_account_id must look like 012345-6789AB-CDEF01; refusing rather than guessing."
  }
}

variable "billing_budget_monthly_usd" {
  description = "Monthly budget in whole USD. 750 is 25 USD/day over 30 days."
  type        = number
  default     = 750

  validation {
    condition     = var.billing_budget_monthly_usd > 0 && var.billing_budget_monthly_usd == floor(var.billing_budget_monthly_usd)
    error_message = "billing_budget_monthly_usd must be a positive whole number of USD."
  }
}

variable "workload_metrics_exist" {
  description = <<-EOT
    Whether the platform's own Prometheus metrics have ever been scraped in
    this project.

    False until something is proven to have scraped a process. Cloud
    Monitoring refuses an alert policy naming a PromQL metric it has never
    ingested — filter conditions and PromQL both, as two failed applies
    proved — so no workload alert in this module can exist before the
    descriptors do. Flip this to true in the environment's tfvars once there
    is evidence of an ingested descriptor and re-apply; leaving it false
    thereafter silently removes the alerts, which is why the tfvars comment,
    not this default, is the reminder.

    This text said "the four workload alerts" after the module had grown past
    four, so count them here rather than believing a number in a comment:

      grep -c '^resource "google_monitoring_alert_policy"' main.tf
      grep -c 'count *=.*workload_metrics_exist'           main.tf

    Both must stay equal — a policy added without the gate is a policy that
    fails the apply on a project that has ingested nothing. Verify the count
    with the commands above before flipping this gate, and update the comment
    in the environment's tfvars with what they print.
  EOT
  type        = bool
  default     = false
}

variable "log_retention_days" {
  description = "How long the workload log bucket keeps entries. Bounded on purpose: Cloud Logging's own default for a custom bucket is thirty days, and an unbounded or very long retention on the cell's per-pass lines is a bill that grows with every pass. The event log, not this bucket, is the platform's record; this is for operating it."
  type        = number
  default     = 90

  validation {
    condition     = var.log_retention_days >= 1 && var.log_retention_days <= 400 && floor(var.log_retention_days) == var.log_retention_days
    error_message = "log_retention_days is a whole number of days from 1 to 400. Longer than that is an archive, and an archive is a bucket in Cloud Storage with a lifecycle, not a log bucket that bills by ingestion and retention."
  }
}

variable "log_bucket_location" {
  description = "Where the workload log bucket lives: the environment's region, or the `us`/`eu` multi-region (R12-GOV-10004). Never `global`, which is in neither the United States nor the European Union, and no default, so a caller cannot inherit one."
  type        = string

  validation {
    condition     = can(regex("^(us|eu|us-[a-z]+[0-9]+|europe-[a-z]+[0-9]+)$", var.log_bucket_location))
    error_message = "log_bucket_location is a United States or European Union location: us, eu, a us-* region or a europe-* region. `global` holds data outside both, so it is refused (R12-GOV-10004)."
  }
}
