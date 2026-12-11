# ADR (number to be assigned): The ledger database takes a daily incremental backup kept seven days, declared behind a variable that is off by default, amending ADR 0684's "no billed backup schedule"

- **Status**: Proposed. Drafted by wave 1204 lane B82 on 2026-12-11. The
  orchestrator numbers it at the release step (decision 33.287); a lane does
  not claim an ADR number. Accepted under owner decision 33.173 once
  numbered; its status line, its index row and the amendment line on ADR
  0684 go in the release patch
  (`docs/blueprint/lanes/wave1204-B82-R12-LEDGER-8140-protected.patch`).
- **Follows**: owner decision 33.173 (`docs/blueprint/owner-decisions-2026-12-10.md`),
  which approves the schedule and its retention and leaves the ceiling to
  the deploy brief; decision 33.121, which deferred "a billed daily backup
  schedule" until it was priced with its own ceiling; ADR 0684.
- **Rows**: R12-LEDGER-8140.

## Context

R12-LEDGER-8140 asks for scheduled Spanner backups and point-in-time
recovery; its check is that the plan shows a backup schedule and a
`version_retention_period`. ADR 0684 declared the second (seven days, the
longest Spanner admits) and declined the first because no figure for a
billed schedule had been approved. Decision 33.173 now approves one.

Point-in-time recovery and a backup cover different failures. Version
history lets a reader see the database as it was up to seven days ago, but
it lives inside the database: a dropped database, or one restored over,
takes its history with it. A backup is a separate resource that outlives
the database it copies.

## Decision

1. `modules/data` declares `google_spanner_backup_schedule.positions` on the
   ledger's `positions` database: daily at 02:00 UTC, incremental
   (`incremental_backup_spec`, which Spanner admits on the Enterprise Plus
   instance ADR 0113 and R12-LEDGER-8132 require), each backup kept seven
   days (`retention_duration = "604800s"`), encrypted with the database's
   own key (`USE_DATABASE_ENCRYPTION`).
2. It is behind `spanner_backup_schedule`, a boolean that defaults to false
   in the module and in the root, and is false in every committed
   environment. The module refuses it true while `enable_spanner` is false,
   so a schedule with no database cannot read as protection.
3. Dev turns it on in the same change that sets `enable_spanner = true`
   (decision 33.170), never before. Its own ceiling is **USD 210/month**,
   priced in the deploy brief under decision 33.300 (expected USD 48/month).
   That rests on the nam3 multi-region backup rate, $0.000410959 per
   GiB-hour, which is $0.30 per GiB-month at 730 hours
   (cloud.google.com/spanner/pricing, read 2026-12-11). It also rests on a
   delegated bound of a 100 GiB database changing at most 10 GiB a day:
   seven full-size backups are 700 GiB. Decision 33.121's USD 2,800 Spanner
   ceiling does not count backup storage. A measured database over 100 GiB
   re-prices the schedule before the flip.
4. The two windows are equal on purpose: seven days of backups beside seven
   days of version history, so neither outlasts the other without anyone
   noticing.

Figures delegated under decision 33.173 and marked so: 02:00 UTC (outside
the regional closes the ledger reconciles at) and encrypting as the
database is.

## Amendment to ADR 0684

ADR 0684's title clause "declares no billed backup schedule", and its
"What would make this wrong" sentence that an approved figure turns the
undeclared schedule into a gap to close, are superseded by this record.
The seven-day `version_retention_period` stands unchanged.

## Consequences

- A plan with Spanner and the schedule on shows both the backup schedule
  and the version retention: `modules/data/tests/spanner_backup.tftest.hcl`
  plans them, proves neither is planned unless named, and proves the
  no-database refusal fires.
- No committed environment bills a backup until the release step flips the
  variable.

## What would make this wrong

- Spanner refuses an incremental schedule with database-matching CMEK on
  the instance's configuration. The plan at release shows it; the fallback
  is `full_backup_spec`, which costs more and so needs its own price.
- The owner declines USD 210/month inside the deploy decision, or a deployed
  ledger measures over 100 GiB. The variable then stays false until it is
  re-priced, and the row stays open.
