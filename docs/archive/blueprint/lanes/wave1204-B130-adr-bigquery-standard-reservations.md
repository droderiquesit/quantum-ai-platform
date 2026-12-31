# ADR (number to be assigned): BigQuery runs on Standard-edition autoscaling reservations at a zero baseline and 50 slots each, three at most, declared behind a variable that is empty by default

- **Status**: Proposed. Drafted by wave 1204 lane B130 on 2026-12-19. The
  orchestrator numbers it at the release step (decision 33.287); a lane does
  not claim an ADR number. Accepted under owner decision 33.139 once
  numbered; its status line and index row go in the release patch.
- **Follows**: owner decision 33.139 (`docs/blueprint/owner-decisions-2026-12-10.md`),
  which accepts BigQuery as written with "autoscaling reservations baseline 0
  and max 50 slots each for research, backtest and BI, off by default, hard
  cap $4,380/month (150 x $0.04 x 730)".
- **Rows**: R12-FINOPS-9186.

## Context

Until now the research dataset is billed on demand, per byte scanned. A
backtest that scans the lake can cost whatever the lake weighs, with no
ceiling the platform itself holds. Decision 33.139 asks for slot reservations
instead, so that the cost of the warehouse is bounded by a number in
Terraform, not by how often someone runs a query.

## Decision

`modules/data/reservations.tf` declares `google_bigquery_reservation` and
`google_bigquery_reservation_assignment` from one variable,
`bigquery_reservations`, a map keyed `research`, `backtest` or `bi`:

- edition `STANDARD`, not a variable: Enterprise slots cost more and the cap is
  a Standard figure;
- `slot_capacity = 0`, not a variable: a baseline is billed whether or not a
  query runs, and the point of the design is that an idle warehouse costs
  nothing;
- autoscale `max_slots` from 1 to 50, so three reservations are at most
  150 slots x $0.04 x 730 hours = $4,380 a month;
- one assignee each, QUERY jobs, and two reservations for one assignee are
  refused, because BigQuery takes one reservation per assignee and job type;
- `ignore_idle_slots = false`, so one workload's ceiling is not spent by
  another's idleness.

The variable is empty by default and the root variable of the same name is
declared in a protected-path patch
(`wave1204-B130-R12-FINOPS-9186-bigquery-reservations-protected.patch`), which
also enables `bigqueryreservation.googleapis.com` only where a reservation is
set. Nothing is planned in any environment until a deployment's tfvars names
an assignee.

## Consequences

- The cap is held by validations the test harness exercises: a ceiling of 51,
  a fourth name, a duplicate assignee, a malformed assignee, and reservations
  with no warehouse each have a run, and the admitting case is the first run.
- A reservation does not bound a query's bytes; it bounds slots. A query that
  needs more slots than its reservation holds is slower, not dearer. That is
  the trade the owner chose.
- Assigning the project that holds the research dataset to `research` moves
  every query in it onto the reservation, including BI and backtest queries
  run from that project. The three workloads therefore need three assignees
  (projects or folders); dev today has one project, so in dev only one of the
  three can be assigned until the others have somewhere to run.

## What would make this wrong

A measured query load that the 50-slot ceiling serves too slowly to use, or a
price change that moves 150 slots above the cap: either is a decision to
revisit the numbers, not a reason to widen the variable's validation in place.
