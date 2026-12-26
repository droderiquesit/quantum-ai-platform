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

variable "audit_bucket_name" {
  type        = string
  description = "Globally unique Cloud Storage bucket for the fetch audit log. Defaults to a name derived from the project."
  default     = null
}

variable "labels" {
  type        = map(string)
  description = "Labels applied to the scout-zone resources that support them."
  default     = {}
}
