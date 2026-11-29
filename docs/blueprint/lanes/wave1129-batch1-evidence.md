# Wave 1129, batch 1: build evidence

Rows decided on 2026-11-29 (docs/blueprint/owner-decisions-2026-11-29.md,
decisions 11 to 14), built on branch `wave1129-batch1` from `main` at
`93202c2`. Each row below names what was built, its deployed caller, its
tests, each mutation and whether it fired, and what was not run. Register
status is not edited here; the orchestrator regrades after two readers.

Every mutation below was made on a copy-backed file, the named test was run
and its failing line quoted, the file was restored from the copy, `cmp`
reported it identical, and the test was run green again.

## R12-ASSET-4065 (asset brain boundary)

Built: `the_asset_brain_reaches_no_crate_that_performs_execution_mechanics`
in `backend/crates/tests/qip-acceptance/tests/brain_closure.rs`. It walks the
production manifest graph from each of the Asset Brain's crates
(`qip-portfolio-engine`, `qip-lifecycle`, read from the file's own `brains()`
table) and asserts that neither reaches `qip-execution-engine`,
`qip-brokers`, `qip-edge` or `qip-edge-node`. Premises asserted first: each
mechanics crate is a member the walk found, and each root reaches more than
itself. `architecture.rs` is untouched.

Deployed caller: none is needed. The check is a property of the manifests
every composition root links, read by the acceptance suite.

Mutations:
- `qip-execution-engine.workspace = true` added to qip-portfolio-engine's
  `[dependencies]`: fired, "the Asset Brain's qip-portfolio-engine reaches
  execution mechanics {"qip-execution-engine"}".
- `qip-brokers.workspace = true` added to qip-lifecycle's `[dependencies]`:
  fired, "the Asset Brain's qip-lifecycle reaches execution mechanics
  {"qip-brokers", "qip-execution-engine"}".

Test result: `test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured;
0 filtered out` (brain_closure, before row 4 added its eleventh test).

## R12-MODEL-3090 (replayable entrant meter)

Built, per decision 29 of 2026-10-31 as read by decision 11:
- `TournamentForecast::latency_steps` and `ScoredForecast::latency_steps`
  (`qip-learning-engine/src/tournament.rs`), both `serde(default)`.
- `Tournament::influence_among` reads latency on the forecaster's own meter:
  milliseconds for `CostMeter::Spend`, the step count for `CostMeter::Steps`,
  each ranked against its own meter's median. The code comment states that
  for a detector the count is the same one its cost ranks, so its rank enters
  the product twice.
- `TournamentStage::observe_reasoning` (`qip-kernel/src/model_tournament.rs`)
  passes `latency_steps: Some(hypothesis.evidence.len())` for the detector;
  its wall-clock `latency` stays `None`. Specialists and the temporary
  entrant stay neutral (`latency_steps: None`).

Deployed caller: the kernel cycle's REASON stage, through
`observe_reasoning`, on `PlatformConfig::default`.

Tests:
- `a_detectors_step_count_is_its_latency_and_moves_its_weight_beyond_its_cost_factor`
  (learning engine): two step-metered detectors alike on every other factor;
  the weight ratio equals cost ratio times latency ratio and not the cost
  ratio alone.
- `model_tournament::tests::an_important_prediction_journals_a_challenge_exchange_on_its_tournament_review`
  (kernel unit, assertion added): the detector's entry carries
  `latency: None` and `latency_steps: Some(2)`.
- `the_detectors_journaled_score_records_its_work_and_its_latency_in_steps`
  (kernel `tests/model_tournament.rs`, renamed from `..._and_its_latency_as_unmetered`,
  assertion added): through `run_cycle`, the journaled detector score's
  `latency_steps` equals its `cost`.

Mutations:
- `latency_mean`'s `CostMeter::Steps` arm returns `None`: fired, "the step
  count did not move the latency factor: 0.5 against 0.5".
- `* w.latency` deleted from the influence product: fired, "the weights stand
  at 1.3333333333333333 and cost times latency at 1.7777777777777777".
- the kernel detector's `latency_steps` set to `None`: fired in both kernel
  tests ("left: None / right: Some(3.0)" through the cycle; "left: None /
  right: Some(2)" in the unit test).

Test results: `test result: ok. 26 passed; ... 20 filtered out` (learning
engine `tournament` filter), `test result: ok. 13 passed; ... 541 filtered
out` (kernel lib `model_tournament`), `test result: ok. 1 passed; ... 12
filtered out` (kernel `tests/model_tournament.rs` detector test).
