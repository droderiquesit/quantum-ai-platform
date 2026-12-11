# Amendment to ADR 0130 decision 5 (drafted, not applied): a cell fill may post an inventory movement, through the one operation path, once per fill, and only on an instrument that carries inventory

- **Status**: Proposed. Drafted by wave 1204 lane B82 on 2026-12-11 under
  owner decision 33.171 (`docs/blueprint/owner-decisions-2026-12-10.md`).
  ADR 0130 is a protected file; the amendment text below is applied to it
  at the release step by
  `docs/blueprint/lanes/wave1204-B82-R12-LEDGER-1197-protected.patch`.
- **Rows**: R12-LEDGER-1197.

## Amendment text

Decision 5 named `CommerceResearch::plane_apply` the one producer of
inventory and added no second source. It is amended to admit a cell fill as
a second source of inventory update, under three conditions, each of which
must be proven by a mutation-verified test before the producer counts:

1. **One writer.** The movement is a `PhysicalInventory` operation queued on
   ADR 0123's operation path, through the same desk-operations queue and
   journal-before-queue seam `Platform::queue_inventory_moves` uses for the
   commerce plane. No second writer of the inventory subledger exists.
2. **Once per fill.** The operation id is keyed on the fill's id
   (`<chain>:cell-fill-inventory:<fill id>`), so a fill redelivered in a
   later report, or replayed after a restart, posts once.
3. **Only where inventory exists.** A fill posts a movement only on an
   instrument that carries inventory. A fill on any other instrument posts
   none.

## What the lane found that the amendment does not fix

The only instruments a cell can fill that carry inventory are products the
Market Factory created and seeded. The factory is installed only in
`qip-deepbrain`, from a breadth plan, while cell reports reach the platform
only in `qip-api` (`Platform::ingest_cell_report`, called from
`qip-api/src/mesh.rs`). The binary that would record the fill holds no
instrument that carries inventory, and the binary that holds one receives
no fill. Built today, the producer would post nothing on any committed
configuration, which decision 23 excludes. For the producer to count, one
of two things has to happen first. (a) The factory's created-product set
reaches the process that ingests cell reports, as a recorded register. (b)
Cell reports reach the deep brain. Either is an architecture choice beyond
decision 33.171. R12-EXEC-5080's slices 2 and 3 (lane B26) are also a
precondition, because no fill on a created book exists until the simulated
broker consumes its depth.
