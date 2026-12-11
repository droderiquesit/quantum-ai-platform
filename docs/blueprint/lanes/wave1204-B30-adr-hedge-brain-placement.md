# Where the Hedge Brain goes when it leaves the runtime

- **Status**: Proposed (wave 1204, lane B30; the orchestrator numbers it)
- **Amends**: ADR 0127 decision 3, ADR 0464
- **Rows**: R12-CAPITAL-7204 (stays PARTIAL on the Hedge Brain)

## Context

ADR 0127 decision 3 moved `survival.rs`, `confidence.rs` and `hedge.rs` to
`services/qip-survival`, and allowed that crate to depend on libs,
`qip-capital` and `qip-risk`. ADR 0464 moved the first two and withdrew the
`qip-risk` allowance: `qip-survival` is the Capital Brain's second crate, and
ADR 0127 decision 5 lets no brain's crate depend on another brain's except
through `qip-contracts`. `brain_closure.rs`'s
`the_capital_brain_reaches_no_alpha_and_no_other_brain_and_nothing_below_the_kernel_depends_on_it`
enforces it.

ADR 0464 named one blocker for the Hedge Brain: the scenario library sat in
the alpha-reaching `qip-simulation-engine`. Lane B30 removed it
(`qip_contracts::scenario`) and moved `tail.rs` into `qip-survival`. What it
found next is that the scenario library was not the only blocker, and that
the remaining ones are placement questions, not mechanics:

1. **`hedge.rs` is built on the Risk Brain.** It calls
   `qip_risk::hedge_search::search` and reads `qip_risk::limits::RiskState`,
   `Convexity`, `COUNTERPARTY_AXIS`, `FACTOR_AXIS`, `CAUSAL_DRIVER_AXIS` and
   `qip_risk::market_exposure`. In `qip-survival` it would put a Risk Brain
   crate in a Capital Brain crate's graph, which is what ADR 0464 withdrew.
2. **`hedge_review.rs` reaches alpha through `shared_cause.rs`**, which names
   `qip_agents::runtime::Upstream` and `qip_world_model`'s causal graph
   (`hedge_independence.rs`'s
   `shared_cause_names_exactly_the_alpha_paths_recorded_as_the_residual`).
   The shared-cause review would have to receive its graph as data, as the
   survival kernel receives `StressedWorlds`.
3. **Three kernel types**: `platform::StressReport` (replaceable by
   `StressReport::worlds`, as ADR 0464 did for the survival kernel, plus the
   library shocks from `qip_contracts::scenario`), `cycle::ExposureFinding`
   (the journaled record the hedge writes into) and
   `asset_class_registry::AssetClassRegistry` (the hedge map).

## Options

- **A. The Hedge Brain is a module of the Risk Brain** (`qip-risk-engine`,
  beside the limits it already reads). Its closure is then checked by
  `survival_independence`'s `SURVIVAL` set, which already holds
  `qip-risk-engine`, and by `brain_closure`'s Risk Brain test. Needs 2 and 3
  first. It contradicts ADR 0127 decision 3's "move to `qip-survival`", so it
  is a decision, not a refactor.
- **B. A crate of its own** (`services/qip-hedge`) as a seventh brain, with
  its own closure test and a row in `lane-placement.md`, depending on
  `qip-risk` as a lib. Needs 2 and 3, and a new brain in ADR 0127's list.
- **C. `qip-survival` with the `qip-risk` allowance restored.** Reopens ADR
  0464 and makes the Capital Brain reach the Risk Brain. Not recommended.

## Recommended restrictive choice (owner decision 33)

Until one of A or B is chosen, the Hedge Brain stays in `qip-kernel`, held by
the source scan `the_hedge_brain_imports_no_alpha_component` and by
`hedge_independence.rs`, whose named-crate closure check has no exception left
since lane B30. Nothing is relaxed. The next lane to take the row should do 2
and 3, which every option needs, and then the move the chosen option names.
