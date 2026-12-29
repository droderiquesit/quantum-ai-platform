variable "project_id" {
  type        = string
  description = "The project that holds the isolated scout zone."
}

variable "environment" {
  type        = string
  description = "Deployment environment name; part of every resource name."

  validation {
    condition     = contains(["dev", "stage", "prod"], var.environment)
    error_message = "environment must be one of dev, stage or prod."
  }
}

variable "region" {
  type        = string
  description = "Region for the scout VPC subnets, router, NAT and static egress address."
  default     = "us-east4"
}

variable "name_prefix" {
  type        = string
  description = "Prefix for scout-zone resource names."
  default     = "qip"
}

variable "crawler_cidr" {
  type        = string
  description = "Primary range for the crawler fleet subnet. No direct internet route is attached to it."
  default     = "10.61.0.0/24"
}

variable "proxy_cidr" {
  type        = string
  description = "Primary range for the policy proxy subnet. Only this subnet has a Cloud NAT path."
  default     = "10.61.1.0/24"
}

variable "source_egress" {
  description = <<-EOT
    Every information source the policy proxy may reach, one entry per range,
    keyed by a short name such as `sec-edgar`.

    Empty by default, which is a zone that fetches nothing. The rules are the
    ones `modules/trust-zones` holds its `external_egress` to: a named IPv4
    range no broader than a /24, a port, and a note saying who publishes the
    range and where. Admitting a wider range is a change to this validation
    that somebody reviews, not a value somebody types.
  EOT

  type = map(object({
    cidr = string
    port = number
    note = string
  }))
  default = {}

  validation {
    condition = alltrue([
      for name in keys(var.source_egress) :
      can(regex("^[a-z][a-z0-9-]{1,23}[a-z0-9]$", name))
    ])
    error_message = "A source name is lower case, starts with a letter, contains only letters, digits and hyphens, and is at most 25 characters; it becomes part of a firewall rule name."
  }

  validation {
    condition = alltrue([
      for entry in values(var.source_egress) :
      can(regex("^([0-9]{1,3}\\.){3}[0-9]{1,3}/[0-9]{1,2}$", entry.cidr)) &&
      try(tonumber(split("/", entry.cidr)[1]) >= 24, false)
    ])
    error_message = "A source is an IPv4 range no broader than a /24. 0.0.0.0/0 is not a source: it is every destination there is, and the deny rule this zone rests on would mean nothing."
  }

  validation {
    condition = alltrue([
      for entry in values(var.source_egress) : entry.port > 0 && entry.port <= 65535
    ])
    error_message = "A source port must be a port."
  }

  validation {
    condition = alltrue([
      for entry in values(var.source_egress) : trimspace(entry.note) != ""
    ])
    error_message = "Every source carries a note naming who publishes the range and the document it came from. An entry whose provenance nobody recorded cannot be reviewed, only inherited."
  }
}

variable "fetch_audit_retention_days" {
  type        = number
  description = "How many days the fetch audit record is kept."
  default     = 30

  validation {
    condition     = var.fetch_audit_retention_days >= 1 && var.fetch_audit_retention_days <= 400
    error_message = "The fetch audit record is kept between 1 and 400 days, the bound every log bucket in this tree has."
  }
}

variable "labels" {
  type        = map(string)
  description = "Labels applied to the scout-zone resources that support them."
  default     = {}
}
