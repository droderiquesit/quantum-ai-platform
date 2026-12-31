# ADR 0747: A blind spot halves the graded weight, the self-model states its uncertainty, and the capability boundary is drawn per instrument

- **Status**: Proposed 2026-11-28, for the owner
- **Date**: 2026-11-28
- **Rows**: R12-WORLD-3036

## Context

R12-WORLD-3036 asks for a self-model of known weaknesses, blind spots,
uncertainty, stale areas, drift, operational health and capability
boundaries, which REASON scales evidence by. On 2026-11-28 the register
left three things open:

- **(a)** A blind spot, a (component, sector) cell with no graded resolved
  thesis, capped evidence at `min(UNGRADED_WEIGHT, SelfModel::factor)`. That
  is the weight the origin carries anyway, so the cap changed no weight in
  any configuration. It was a label on `blind_origins` and nothing else.
- **(b)** The shrinkage toward one half by `PSEUDO_COUNTS`, and the refusal
  below `MINIMUM_SAMPLE`, were applied but never stated.
- **(c)** The capability boundary was drawn by asset class.
  `data/datasets/universe.json` holds six common stocks in one class, so the
  boundary fired only when the whole feed had stopped.

Decision 2 of `docs/blueprint/owner-decisions-2026-11-28.md` settles the
figures and the shape. This record states how the platform carries them,
and the one journal change they need.

## Decision

1. **Blind-spot discount.** `SelfModel::blind_spot` returns
   `BLIND_SPOT_DISCOUNT × min(UNGRADED_WEIGHT, factor)`, with
   `BLIND_SPOT_DISCOUNT = 0.5` from decision 2. `Platform::synthesise` applies
   it as a cap, which is a minimum with the factor held, so it can only lower
   a weight. The REASON detail line names both figures: "where grading gives
   G; weighed at W".
2. **Uncertainty reading.** `SelfModel::uncertainty` returns an
   `UncertaintyReading` for each component the model holds. It carries
   `resolved` (the window the estimate is computed over),
   `prior_share = PSEUDO_COUNTS / (PSEUDO_COUNTS + resolved)` and
   `below_minimum_sample`. `PSEUDO_COUNTS` is made public so the reading uses
   the same figure as the estimate. `GET /cognition/self-model` serves it on
   each component row.
3. **Journaled as a change record.** `CycleJournalEntry` gains an optional
   `self_model: SelfModelJournal`, which carries:
   - the components whose reading moved since the last entry, with `null` for
     a component the model evicted;
   - the operational-health reading, only when its halted flag or its
     degraded rows changed.

   `SelfModelJournal::replay` folds the journal back into the table, and
   `replay_health` returns the newest health reading. Neither has a
   deployed caller: they are an audit helper that tests call, and this
   record does not count either toward the row. What reaches a deployed
   reader is item 5. World-model members are
   graded on nearly every cycle, so a full table in every entry would grow the
   fast brain's in-memory log by the whole table on each cycle. The field is
   skipped when absent, so the version-3 shape and older entries decode
   unchanged. No `SCHEMA_VERSION` bump is needed, which is the precedent set
   by `experience` and `risk_discovery`.
4. **Boundary per instrument.** On every REASON pass,
   `Platform::observe_served_boundary` declares the instruments the feed
   serves with fresh bars: the universe's instruments whose own newest bar
   closed within `FEED_HORIZON`. `synthesise` refuses a thesis on a universe
   instrument outside that set and takes the opportunity off the queue, as the
   class rule does. The class boundary stays as it was. A series the universe
   does not hold is never put inside.
5. **Served where a deployed reader sees it.** `GET /cognition/self-model`
   reads a platform with no feed on committed configuration, so it serves
   an empty components list, and the fast brain's journal is in memory and
   served by nothing. So each reading the journal records as changed is also
   written, once both logs took the entry, as three gauges on the platform's
   registry: `qip_self_model_resolved_theses`, `qip_self_model_prior_share`
   and `qip_self_model_below_minimum_sample`, labelled `component` (`kind:id`)
   only. The fast brain, which runs cycles on the synthetic feed, serves that
   registry at `/metrics` on its health port. The label set is the components
   the assembly registered, bounded by `MAX_COMPONENTS`. A component the
   model evicts is written as the reading over no resolved thesis, because
   the registry cannot delete a series and the last grade would be stale.
6. **The applied weight of a graded twin is on the record.** The REASON
   detail names, beside the blind-spot line, the weight every other graded
   origin was applied at ("self-model weighed graded evidence of O at W").
   Without it a discount that reached non-blind cells left the record
   unchanged.

7. **The ingestion row is observed, so unhealthy evidence can weigh 0.**
   Added 2026-11-29 under decision 23 of
   `docs/blueprint/owner-decisions-2026-11-29.md`. The owner decision of
   2026-11-23 that evidence from an unhealthy component weighs 0 reads the
   ingestion and feed rows of the self-model's health. Nothing observed the
   ingestion row: `central_degradation` starts from `fully_available`, and a
   stale subject or a stopped feed is refused at the boundary first, so the
   control could not fire. `Platform::observe_own_health` now reads the
   ingestion row stale whenever any input the feed has served has had no bar
   within `FEED_HORIZON`. The case it bites on is a thesis on a served name
   while another series has stopped. `SelfModel::shared_withholding` then
   withholds every origin, and the reason names each stopped input and the
   instant its last bar closed. The row goes into the health reading only,
   like the feed row, so it narrows no size. The arm keyed on the stale
   subject alone is removed: no cycle could reach it, because the subject is
   refused at the boundary, and a stale subject reads the ingestion row
   stale anyway. On committed configuration the reading is fresh, because
   every series the synthetic feed serves is fresh at every step. HLCX and
   RSRC have no bar at all, so they are outside the boundary and are not
   stale areas. `qip-fastbrain` `tests/self_model_metrics.rs` states both
   readings through the node's own step.

   A stopped feed is the other case, and no cycle reaches the withholding
   with it. A stopped feed leaves no input fresh, so `stage_reason`'s
   `observe_served_boundary` empties both served boundaries, and
   `Platform::synthesise` refuses every universe thesis before it asks
   `withheld_origins`. A series the universe does not hold raises no
   opportunity. So the feed row is named where the cycle meets it: the
   boundary refusal appends `SelfModel::stopped_feed`'s reason, and the
   record says the whole feed stopped, not only that a class went unserved.
   `shared_withholding` checks the feed row before the ingestion row, through
   the same function, because a stopped feed reads both stale and the
   ingestion arm checked first shadowed it. One stopped input with the feed
   flowing reads only the ingestion row and is reported as that input.

## What it costs

- A blind-spot cell now weighs half. On the shipped review that lowers some
  confidences. `qip-fastbrain` `tests/tape.rs` is the gate that the review
  still admits theses.
- Before this change, a universe instrument whose bars stopped had its
  evidence withheld at weight 0 and still formed a thesis. That thesis is now
  refused. Item 7 removes the subject-only stale arm this made unreachable,
  and moves the stale reading to the ingestion row, where a cycle test
  drives it.
- Item 7 is broad on purpose. While one input the feed served has stopped,
  every thesis has its evidence withheld, so the review admits nothing and
  the desk stops forming proposals. That holds until the input's bars resume
  or the operator takes it off the feed. This fails closed, and the REASON
  record names the stopped input rather than a silent zero.
- The kernel holds one more bounded map: the last-journaled reading, at most
  `MAX_COMPONENTS` rows.

## Not decided here

- The cycle report does not carry the health reading. The journal does.
- Sizing still reads the degradation state directly. It does not read the
  self-model's health, and nothing here moves sizing.
- Nothing here changes drift. Both kinds were modelled before this record,
  and an earlier draft of this section said data drift without a worsening
  Brier score was not, which was wrong. Model drift is
  `CapabilityEstimate::drift` (a worse Brier in the newer half of a
  component's window), read by `Capability::weight`. Data drift is
  `SelfModel::observe_input_drift`, fed every cycle from the population
  stability index `feature_statistics::measure` computes over the price
  history; an input at or past `INPUT_DRIFT_PSI` has its evidence withheld,
  whatever any component's Brier score says.

## What would make this wrong

- A measurement on the shipped review showing that half weight starves it as
  weight 0 did. The discount would then need a fresh owner figure, not a
  silent change.
- A deployment in which the feed serves an instrument on a cadence slower
  than `FEED_HORIZON`. That instrument would read outside between bars.
- A consumer that replays the journal by taking the newest `self_model`
  entry as the whole table. Entries are changes, and only the fold is the
  table.
- A committed feed that serves an instrument and then legitimately stops
  serving it, such as a delisting, as part of normal running. Item 7 would
  then withhold every thesis's evidence until somebody removes the series.
  A narrower rule, such as one scoped to the stopped input's source or
  sector, would need its own owner decision.
