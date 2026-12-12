variable "project_id" {
  type = string
}

variable "environment" {
  type = string
}

variable "github_repository" {
  description = <<-EOT
    The repository permitted to impersonate the pipeline account, as
    `owner/name`.

    There is no default. A default here would be a repository somebody else
    could be running, and the failure mode of getting it wrong is that their
    pipeline can deploy to this project.
  EOT

  type = string

  validation {
    condition     = can(regex("^[A-Za-z0-9._-]+/[A-Za-z0-9._-]+$", var.github_repository))
    error_message = "The repository is owner/name, with no scheme and no trailing path."
  }
}

variable "default_branch" {
  description = <<-EOT
    The branch every impersonation member is pinned to (decision 33.321): a
    token reaches the CI, infrastructure or plan account only when its
    `job_workflow_ref` names that account's workflow file at
    `refs/heads/<default_branch>`. A branch's own copy of a workflow, or a
    new file that borrows a bound file's `name:`, reaches nothing. No
    default: a default here is a value nobody chose.
  EOT
  type        = string

  validation {
    condition     = can(regex("^[A-Za-z0-9._/-]+$", var.default_branch))
    error_message = "The default branch is a branch name, not a ref and not a pattern."
  }
}
