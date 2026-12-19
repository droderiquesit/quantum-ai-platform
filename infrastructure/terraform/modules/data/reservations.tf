# Standard-edition BigQuery reservations (R12-FINOPS-9186, decision 33.139).
#
# Research, backtest and BI each get an autoscaling reservation with a
# baseline of zero and at most 50 slots, assigned to the project or folder
# that runs the queries. A baseline of zero is the point: slots are billed
# only while the autoscaler holds them, so an idle reservation costs nothing
# and the bill is bounded by the sum of the ceilings, not by how busy the
# warehouse is. At the decision's rate of $0.04 per slot-hour over 730 hours,
# three reservations at 50 slots cost at most 150 x $0.04 x 730 = $4,380 a
# month, the hard cap the owner confirmed in the deploy brief.
#
# Off by default and empty: `bigquery_reservations = {}` plans nothing, and
# setting it without `enable_bigquery` plans nothing either, rather than
# slots over a warehouse that does not exist.
#
# Why each refusal exists, because every one is a way the cap stops holding:
#   - an edition other than STANDARD is not offered: Enterprise slots cost
#     half as much again, and the cap above is a Standard figure;
#   - a baseline is not a variable: any non-zero baseline is billed whether or
#     not a query runs;
#   - a reservation's ceiling above 50 is refused, and so is a name outside the
#     three the decision funds, so a fourth reservation cannot be added under
#     a sentence that says three;
#   - two reservations assigned to one assignee are refused, because BigQuery
#     takes one reservation per assignee and job type and the second would be
#     an assignment that fails at apply, after the first has been billed.

variable "bigquery_reservations" {
  description = <<-EOT
    Standard-edition autoscaling reservations, keyed `research`, `backtest` or
    `bi` (decision 33.139). Each is a baseline of 0 slots and at most
    `max_slots` (50 at most) autoscaled, assigned for QUERY jobs to
    `assignee`: `projects/<id>`, `folders/<id>` or `organizations/<id>`. Empty
    (the default) plans none. Requires `enable_bigquery`. Three at 50 slots is
    the $4,380 a month hard cap; no figure here may raise it without a new
    decision.
  EOT
  type = map(object({
    assignee  = string
    max_slots = optional(number, 50)
  }))
  default = {}

  validation {
    condition     = alltrue([for name in keys(var.bigquery_reservations) : contains(["research", "backtest", "bi"], name)])
    error_message = "bigquery_reservations is keyed research, backtest or bi: decision 33.139 funds those three and a fourth would sit outside the $4,380 cap."
  }

  validation {
    condition     = alltrue([for r in values(var.bigquery_reservations) : r.max_slots >= 1 && r.max_slots <= 50 && floor(r.max_slots) == r.max_slots])
    error_message = "A reservation's max_slots is a whole number from 1 to 50: 3 x 50 slots x $0.04 x 730 hours is the $4,380 hard cap."
  }

  validation {
    condition     = alltrue([for r in values(var.bigquery_reservations) : can(regex("^(projects|folders|organizations)/[A-Za-z0-9._-]+$", r.assignee))])
    error_message = "A reservation's assignee is projects/<id>, folders/<id> or organizations/<id>."
  }

  validation {
    condition     = length(distinct([for r in values(var.bigquery_reservations) : r.assignee])) == length(var.bigquery_reservations)
    error_message = "Two reservations name the same assignee. BigQuery takes one reservation per assignee and job type, so the second assignment would fail at apply."
  }
}

resource "google_bigquery_reservation" "this" {
  for_each = var.enable_bigquery ? var.bigquery_reservations : {}

  project  = var.project_id
  name     = "${local.prefix}-${each.key}"
  location = var.region
  edition  = "STANDARD"

  # Zero baseline: nothing is billed while no query needs a slot.
  slot_capacity = 0

  autoscale {
    max_slots = each.value.max_slots
  }

  # A reservation must not lend slots it is not using to another one, or the
  # per-workload ceiling stops meaning what it says.
  ignore_idle_slots = false
}

resource "google_bigquery_reservation_assignment" "this" {
  for_each = google_bigquery_reservation.this

  assignee    = var.bigquery_reservations[each.key].assignee
  job_type    = "QUERY"
  reservation = each.value.id
}
