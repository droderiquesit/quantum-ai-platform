variable "project_id" {
  type = string
}

variable "enable_security_command_center" {
  description = <<-EOT
    Whether to create this project's Security Command Center resources.

    **Off**, and the reason is not timidity about the resources themselves —
    they are free, and two of them are detectors this platform would genuinely
    benefit from.

    It is off because everything here only ever runs if Security Command Center
    is **activated at the organisation this project belongs to**, at the
    Premium or Enterprise tier. Activation is not a project-level act, there is
    no `org_id` in this configuration, and no resource here can check it.
    Turning this on inside an organisation that has not activated SCC creates
    two custom detectors that are accepted, stored, never evaluated, and appear
    in the console as though the project is being watched.

    That is the failure this default prevents, and it is worse than the gap it
    replaces: an absent control is visibly absent, and a control that exists
    and never fires reads as a clean result.

    `ORGANISATION-SCOPED.md` lists what has to be true first, and what stays out
    of reach afterwards. Turn this on once somebody has confirmed the
    organisation's activation and tier — and check that findings actually
    appear, because "no findings" and "no detector running" look identical from
    here.
  EOT
  type        = bool
  default     = false
}

variable "location" {
  description = <<-EOT
    The Security Command Center location these resources live in.

    `global` unless a data-residency requirement says otherwise. SCC's
    regionalised endpoints exist for jurisdictions that require findings to
    stay in a region, and choosing one narrows which findings the project can
    see: a regional configuration does not observe the global one and vice
    versa. Pick this deliberately or leave it alone.
  EOT
  type        = string
  default     = "global"
}

variable "muted_findings" {
  description = <<-EOT
    Findings this deployment has decided not to act on, keyed by mute config id.

    Empty by default, and it should stay small. Every entry is a class of
    finding that will stop being shown to anybody, so the `description` is the
    load-bearing field: it is the only record of who decided and why, and it is
    what a reviewer reads when the muted thing turns out to have mattered.

    `filter` is an SCC findings filter, for example
    `category="PUBLIC_BUCKET_ACL" AND resource.name:"qip-prod-public-docs"`.
    Prefer a filter that names the specific resource. A filter matching a whole
    category mutes findings on resources that do not exist yet — including ones
    created by someone who never read this file.

    `type` is `STATIC` or `DYNAMIC`. `STATIC` mutes matching findings for good;
    `DYNAMIC` mutes them while the filter matches and lets them reappear when
    it stops. `DYNAMIC` is the default here because a mute that expires when
    the situation changes is a mute that cannot outlive its own reasoning.
  EOT

  type = map(object({
    filter      = string
    description = string
    type        = optional(string, "DYNAMIC")
  }))

  default = {}

  validation {
    condition = alltrue([
      for mute in values(var.muted_findings) : contains(["STATIC", "DYNAMIC"], mute.type)
    ])
    error_message = "A mute config type must be STATIC or DYNAMIC."
  }

  validation {
    condition = alltrue([
      for mute in values(var.muted_findings) : length(trimspace(mute.description)) >= 20
    ])
    error_message = "Every mute needs a description saying why the finding is being ignored. A mute with no reason is indistinguishable from a finding nobody saw."
  }
}

variable "finding_notifications" {
  description = <<-EOT
    Carry this project's active findings out of Security Command Center onto
    a Pub/Sub topic a responder subscribes to (R12-SEC-9132's response
    integration), or null for none. **Null everywhere.**

    `service_agent` is the SCC notification service agent the organisation's
    activation creates, as an IAM member
    (`serviceAccount:service-org-<number>@gcp-sa-scc-notification.iam.gserviceaccount.com`).
    It is granted publisher on the topic, and the notification config is
    created only after that grant: a config whose agent cannot publish is
    accepted, stores nothing, and reads as findings being delivered.

    Refused unless `enable_security_command_center` is true. A topic for an
    SCC that is off is a subscription that stays quiet for the wrong reason.
  EOT
  type = object({
    service_agent = string
  })
  default = null

  validation {
    condition     = var.finding_notifications == null || (var.key_ring_id != null && can(regex("^[1-9][0-9]*$", var.project_number)))
    error_message = "finding_notifications needs key_ring_id and project_number: the findings topic is encrypted under its own customer-managed key, and a topic under Google's key is a store this platform cannot disable or audit."
  }

  validation {
    condition     = var.finding_notifications == null || var.enable_security_command_center
    error_message = "finding_notifications needs enable_security_command_center = true: a findings topic for an SCC that is off stays quiet for the wrong reason, and a quiet topic reads as a clean project."
  }

  validation {
    condition     = var.finding_notifications == null || can(regex("^serviceAccount:service-(org-)?[0-9]+@gcp-sa-scc-notification\\.iam\\.gserviceaccount\\.com$", var.finding_notifications.service_agent))
    error_message = "finding_notifications.service_agent is the SCC notification service agent, serviceAccount:service-org-<number>@gcp-sa-scc-notification.iam.gserviceaccount.com, and nobody else: publisher on the findings topic is the right to forge a finding."
  }
}

variable "key_ring_id" {
  description = "The environment's key ring (`module.secrets.key_ring_id`), where the findings topic's own key is created. Required with finding_notifications."
  type        = string
  default     = null
}

variable "project_number" {
  description = "The project's number, naming the Pub/Sub service agent that encrypts the findings topic. Required with finding_notifications."
  type        = string
  default     = null
}

variable "kms_protection_level" {
  description = "Protection level of the findings topic's key, as the root's other keys: SOFTWARE or HSM."
  type        = string
  default     = "SOFTWARE"

  validation {
    condition     = contains(["SOFTWARE", "HSM"], var.kms_protection_level)
    error_message = "kms_protection_level is SOFTWARE or HSM."
  }
}
