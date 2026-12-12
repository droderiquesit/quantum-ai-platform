# ADR (number to be assigned): A simulated-venue market's permissions rest on committed SIMULATED / paper records the plan carries verbatim and cites by path and SHA-256, and the deep brain refuses any factory permission that does not trace to one

- **Status**: Proposed. Drafted by wave 1204 lane B82 on 2026-12-11. The
  orchestrator numbers it at the release step (decision 33.287); a lane does
  not claim an ADR number. Accepted under owner decision 33.111 once
  numbered; its status line and index row go in the release patch.
- **Follows**: owner decisions 33.111 and 33.112
  (`docs/blueprint/owner-decisions-2026-12-10.md`), which accept this record
  only in the form `docs/blueprint/readiness-2026-11-30.md` section 18
  recommends; the 2026-10-31 owner ruling on R12-EXEC-5081 recorded in
  `docs/blueprint/assessment/R12-M5.json`; ADR 0220 decision 3; ADR 0245.
- **Rows**: R12-EXEC-5081, R12-EXEC-1169 (and, through them, R12-ARCH-1008
  and R12-CAPITAL-1020, which decision 33.111 names).

## Context

The Market Factory (`qip_execution_engine::market_creation::MarketFactory`)
creates, lists and seeds a market only under a `CreationAdmission`, which
`CreationPermissions::admit` mints only when the venue, the product rules and
the jurisdiction have each recorded a permission for the exact action, venue,
product and jurisdiction. Each recorded permission carries a `reference`: the
rulebook entry, product approval or legal opinion it rests on.

Until this record, `CreationPermissions::record` refused only a blank
reference. `"rulebook 4.2"` admitted a market as well as a rulebook would, and
nothing a reader could open stood behind it. The 2026-10-31 owner ruling kept
R12-EXEC-5081 open for exactly this: a factory section needs a venue, product
and jurisdiction register, and no register should ship whose references
nobody issued. Decision 33.111 accepts a register only where each permission
cites a committed record that itself states that permission, marked
SIMULATED / paper and cited by path and content hash, and says a venue id in a
list, an instrument in a plan, or a cell's region is not on its own a
rulebook entry, an approval or a legal opinion.

The breadth plan reaches a deployed deep brain as **one file** (ADR 0245:
`catalogue.tf` mounts `var.deepbrain_breadth_plan_file` alone under its own
content-hash directory). A reference that pointed at a second file on disk
would point at nothing in a deployment.

## Decision

1. **Three committed records, one per authority.** Under
   `data/breadth/market-factory/`:
   `simulated-venue-rulebook.json` (authority `venue`, kind
   `simulated venue rulebook entry`), `simulated-product-approval.json`
   (`product`, `simulated product approval`) and
   `simulated-jurisdiction-record.json` (`jurisdiction`,
   `simulated jurisdiction record`). Each declares
   `"posture": "SIMULATED / paper"`, the decision it was issued under, a note
   saying what it is not (no exchange, product committee or lawyer issued
   it; it permits nothing outside the simulator), and the exact
   `(action, venue, product, jurisdiction)` tuples it permits.
2. **The plan carries the records verbatim.** `FactoryPlan.records` holds
   each record's repository path and its text, byte for byte. Each
   permission's `reference` reads `<path>#sha256=<hex>`, the SHA-256 of that
   text. One mounted file therefore holds everything its permissions rest
   on, and a reader can check the carried text against the committed file
   by its path.
3. **The deep brain refuses an untraced permission.**
   `FactoryPlan::trace` (qip-kernel `market_factory_stage.rs`) refuses the
   section unless every permission's reference is well formed, names a
   carried record whose text hashes to the stated hex, and that record
   declares the SIMULATED / paper posture, the permission's own authority,
   the kind that authority rests on, a non-blank issuing decision and note,
   and lists the permission's tuple among what it permits. A record path
   must be plain and repository-relative. `qip_deepbrain::breadth::trace`
   applies it at start-up in `load` (exit 78 on refusal) and on every
   re-read in `PermissionWatch::refresh`, where a refusal revokes every
   permission so each created market is withdrawn at the next review.
   `CreationPermissions::record` keeps refusing a blank reference; the
   trace is the stricter check above it, on the one binary that installs a
   breadth plan.
4. **The approved section, and where it lives.** Decision 33.112 approves
   at most one market, one simulated venue and one product from
   already-listed instruments, paper only. The section is committed in
   `data/breadth/dev-commerce-and-factory-paper.json`: the mounted dev plan's
   commerce and event sections unchanged, plus one market in
   `OBJ00000000000000000NWSC` (listed in `data/datasets/universe.json`) on
   `simulated-venue` in jurisdiction `US`, marked by that instrument's own
   price. It is **not** written into `data/breadth/dev-commerce-paper.json`,
   which dev mounts today with `market_factory` null, and nothing mounts the
   new file. The mount moves to it only in the deploying change.
5. **Figures, all delegated (no record states them).** Reference price
   142.50 (the universe's committed price). Half spread 0.03: half the
   universe's `typical_spread_bps` of 4 at that price, 0.0285, rounded up to
   the 0.01 tick. Level step 0.01 (the tick), level size 1 (the lot), one
   level a side, inventory 1: the smallest ladder the venue admits. Tolerance
   0.01: a mark more than 1% from the reference withdraws the market, the
   tighter end of the in-tree fixtures' 0.05, chosen because a smaller band
   withdraws sooner and relaxes nothing.

## What the release patch carries, and what it waits on

Per decisions 33.111, 33.112 and ADR 0220 decision 3, in one deploying
change: this record's number, `Accepted` status line and index row; dev
`terraform.tfvars` `deepbrain_breadth_plan_file =
"data/breadth/dev-commerce-and-factory-paper.json"` (protected path); and the
`infrastructure/gitops/envs/dev/deepbrain.yaml` mount path recomputed from
the new file's hash (`/etc/qip/7ae9c3c4a7f5a7df/`, by
`modules/cloudrun`'s `substr(sha256(sha256hex(file)), 0, 16)`), which the
gitops acceptance suite checks.

**That patch is not written yet.** The deep brain installs its plan before
its first cycle, when the book holds no returns. Since owner decision 33.286
the shipped limit set refuses a ladder on a book whose tail figures cannot
be measured, so until 2026-12-11 the mount would have stopped dev's deep
brain with exit 78 at boot.

Lane B82's sixth pass removed that obstacle with a deferred install
(`Platform::install_breadth_deferring_factory` and
`install_deferred_market_factory`). A factory section offered to an
unmeasured book is held. Every check the book does not decide still stops
the process at start-up: event access, the register's create, list and
seed, each pricing rule, and the listing venue. `PermissionWatch::refresh`
offers the section to the first measured book, under the register the plan
file holds then. A refusal at that point is final for the process and is
reported on the cycle line.
`the_committed_plan_defers_its_factory_at_a_cold_start_and_installs_it_once_the_book_is_measured`
holds this. It replaces the test that pinned the exit-78 behaviour. The
change is to when a plan is honoured, not to any limit. Owner decision
33.317 accepted it, on condition that the health body names the factory's
state as deferred, installed or refused, which it does. What still blocks
the mount is the release-step patch chain, which another lane holds.

## Consequences

- A factory section whose permissions cite free text, a stale hash, another
  authority's record, a non-simulated record, or a record permitting a
  different tuple stops the deep brain at start-up, and on a re-read
  withdraws every created market.
- Editing a committed record changes its hash; the plan's carried text and
  references must be regenerated with it, and
  `the_committed_factory_plan_holds_one_listed_simulated_market_and_carries_its_records_verbatim`
  fails until they are.
- The event-markets section's permissions are not traced by this record:
  they belong to R12-COVERAGE-5107 and the event plane, and no committed plan
  holds an event-markets section.

## What it costs

**Money: nothing that rounds above a cent a month.** The decision adds no
resource. The plan, at 8,709 bytes with its three records carried inline, is
published by `modules/cloudrun` as one more object in the deep brain's
existing configuration bucket, under a directory named by its hash (ADR
0245). Its storage is a few millionths of a dollar a month, and one read
per revision start. The factory, its market, its ladder and the validity
review run inside the deep brain process dev already runs, on the simulated
venue, in memory. No Cloud Run setting, machine, API or bucket changes for
it. The PAM, Pub/Sub and Spanner figures elsewhere in the deploy brief are
other rows'; none of them is this record's.

**What it costs in other terms:**

- *Start-up strictness.* Every factory permission must rest on a carried,
  hashed SIMULATED / paper record. A plan whose record was edited without
  regenerating its hash and carried text stops the deep brain with exit 78
  instead of starting. That is deliberate, and it is a failed boot an
  operator has to read.
- *Revocation by file edit.* An operator revokes by editing the mounted plan
  and redeploying. A re-read that fails to trace revokes every permission,
  and every created market is withdrawn at its next review. One bad edit
  therefore withdraws everything, not just the entry edited.
- *A deferred factory waits.* On a cold start, the factory runs only after
  the book has two returns (owner decision 33.286), which is about three
  cycles. The health body says `deferred` meanwhile (decision 33.317). A
  factory refused when it is finally offered stays refused until the
  process restarts, and the body says `refused`.
- *Review per cycle.* The factory's legal and economic review runs in
  SIMULATE every cycle, for one market: a register lookup and one mark
  against its tolerance. It has not been timed; it is not budgeted
  separately, and a cycle that slows because of it would show in the
  cycle's own duration series.

## What would make this wrong

- A real venue, product committee or jurisdiction entering the register.
  These records permit only `simulated-venue`, and the factory refuses any
  other venue (ADR 0003, ADR 0021). A record naming a real authority would
  need its own ADR and is not admitted by this one.
- A second binary installing a breadth plan without calling
  `qip_deepbrain::breadth::trace`. Today the deep brain is the only caller
  of `Platform::install_breadth` outside tests.
