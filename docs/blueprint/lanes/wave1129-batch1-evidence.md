# Wave 1129, batch 1: build evidence

Rows decided on 2026-11-29 (docs/blueprint/owner-decisions-2026-11-29.md,
decisions 11 to 14: R12-MODEL-3090 under 11; R12-RISK-5044, R12-COMMERCE-5090
and R12-TICK-2057 under 12; R12-OBS-9164, R12-TICK-2073 and R12-REASON-3054
under 13; R12-ASSET-4065 and R12-QUANT-4050 under 14. Commits before the
citation correction cite "decision 11" for every row; that was wrong for
all but R12-MODEL-3090, and is corrected in code and here, not by amending), built on branch `wave1129-batch1` from `main` at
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

### Rework after the regrade readers (2026-11-29)

Result: NOT MET. The check clause (no dependency on execution or broker
crates) is pinned. The statement (the Asset Brain owns the economic lifecycle of
positions) is not met: the kernel drives the position lifecycle
(`Platform::begin_deliberate_close`, `position_lifecycle`), and neither
`qip-portfolio-engine` nor `qip-lifecycle` depends on `qip-portfolio`. That
is not a code change this decision covers.

As the readers asked: `qip-routing` is added to `EXECUTION_MECHANICS`, and
the test asserts that `brains()["asset"]` is exactly
`{qip-portfolio-engine, qip-lifecycle}`.

Mutations:
- `qip-routing.workspace = true` added to qip-lifecycle's `[dependencies]`:
  fired, "the Asset Brain's qip-lifecycle reaches execution mechanics
  {"qip-routing"}".
- `qip-portfolio` added to `brains()`'s asset entry: fired, "the Asset
  Brain's crates are no longer the two ADR 0127 decision 2 names".

`test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out`
(brain_closure).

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

### Rework after the regrade readers (2026-11-29)

Finding: the cycle's ensemble weight comes from `Tournament::question_weights`
through `aggregate_weights`, and each question carries exactly one
step-metered entrant, so the Steps median was the detector's own count and
latency never moved a weight the cycle forms.

Built: `influence_among` ranks step-metered forecasters among every active
step-metered forecaster in the tournament, the population the cycle weighs,
instead of only those on the question. Money-metered forecasters are still
ranked among those weighed.

Test: `a_detectors_share_of_a_questions_weight_moves_with_its_step_count_against_its_peer_detectors`
drives `aggregate_weights`, the call `observe_reasoning` forms the cycle's
consensus from. The detector "glance" answers a question beside an analyst,
and its share rises when its peer detector, which does not answer that
question, examined four times as much evidence on past ones. Mutation (rank
Steps among `active` only): fired, "glance examined less evidence than its
peer and its share did not rise: 0.5 with a level peer, 0.5 with a peer
four times as thorough".

Not proven through `run_cycle`, and why: a probe (not committed) ran the
default cycle through the 24-resolution promotion loop of
`a_consensus_is_journaled_for_every_question_and_turns_earned_once_a_forecaster_is_promoted`.
Exactly one forecaster was promoted, `detector:volatility_shift`, and every
reputation-weighted consensus held it alone at weight 1. A detector's key is
`detector:{class}`, so two detectors need two anomaly classes on the cycle,
and no committed fixture produces that. With one promoted entrant a share is
1 whatever its latency, so no ranking change can move a cycle-formed weight
on the default cycle as it stands. The row stays open on that clause.

`a_forecaster_with_unique_informative_forecasts_outweighs_a_redundant_one`:
the `* w.information` deletion survived, because calibration alone ranks
the pair. The test now also asserts that the weight ratio is the six-factor
product, and not the five without information. Re-run: fired, "the weight
ratio 3.481383927513118 against twin-a is not the six-factor product
4.265211344747735; the five without information give 3.4813839275131175".

`test result: ok. 27 passed; 0 failed; ... 20 filtered out` (learning
engine lib `tournament`).

## R12-QUANT-4050 (compiler eligibility)

Built, per decision 14 reading ADR 0190 d3: `TaskSpec::compile`
(`qip-optimization-engine/src/compute.rs`) reads the platform's Quantum
Foundry (`qip_quantum::foundry::Foundry::platform`). A QUBO is generated only
for a discrete task whose family is `Registered` (portfolio allocation).
Every form considered and withheld is a `DeclinedFormulation` on the
compiled task naming its family and citing its `NotBuilt` status: a discrete
graph search's QUBO (family `GraphSearch`), and on every task the kernel and
variational-circuit forms (family `KernelsAndVariationalModels`).

Deployed caller: `ComputeRouter::solve`, called from the kernel's
`compute_routing.rs` in the cycle; the routed `ComputeDecision.task` carries
the declined list.

Tests:
- `a_compiled_task_always_has_a_classical_formulation_and_a_quantum_one_only_where_eligible`
  (`tests/compute.rs`), GraphSearch arm tightened: only combinatorial
  optimisation is eligible; each class's declined list is exactly asserted;
  each reason starts with "<family> is NotBuilt in the Quantum Foundry: ".
- `every_routing_decision_accounts_for_every_declared_substrate`
  (`tests/optimization.rs`, assertion added): the router's compiled task
  declines exactly the kernel and variational forms.

Mutations:
- QUBO offered whatever the family's status (`Registered` check replaced by
  `is_some()`): fired, "assertion `left == right` failed: GraphSearch / left:
  true / right: false".
- kernel and variational forms not recorded: fired in both tests ("left: []"
  at `tests/compute.rs:101` and at `tests/optimization.rs:1572`).

Test results: `test result: ok. 4 passed; 0 failed` (compute),
`test result: ok. 44 passed; 0 failed` (optimization).

### Rework after the regrade readers (2026-11-29)

Test half: `TaskClass::qubo_family` mapped `SymbolicSolving` to `None`,
though `Foundry::platform` records `SymbolicCombinatorialSearch`, whose
encoder (`Problem::to_qubo`) is in-tree, as `NotBuilt`. A discrete symbolic
task's QUBO was therefore neither generated nor declined, and the test
pinned the omission. It now maps to that family, so the QUBO is recorded as
a `DeclinedFormulation` citing the NotBuilt status, and the test expects it.

Mutation: `SymbolicSolving` mapped back to `None`: fired, "assertion `left
== right` failed: SymbolicSolving / left: [(Kernel, ...), (VariationalCircuit,
...)] / right: [(Qubo, "SymbolicCombinatorialSearch"), (Kernel, ...),
(VariationalCircuit, ...)]".

`test result: ok. 4 passed; 0 failed` (compute), `test result: ok. 44
passed; 0 failed` (optimization).

Callers half, not code: committed configuration never compiles a discrete
task, because `Mandate::default` sets no `maximum_holdings` and
`quantum_on_continuous` is false. So on committed configuration no routed
task considers a QUBO, and the declined QUBO records are reached only by
tests. Setting either default would change portfolio construction under a
limit, so it is held for the owner, and neither default is changed here.

## R12-RISK-5044 (net-edge cost terms)

Built, per decision 12 (the decision text, not the superseded "document zero
impact" line): `Cell::net_edge_refusal` (`qip-edge/src/cell.rs`) now prices
cost as `feasibility::fixed_cost_fraction` + slippage of the sending price
(`charged_at`, from `sending_price`) against the intent's reference price +
square-root impact from the instrument's
`TransactionCostModel::impact_coefficient_bps` at the participation the
intent takes of its daily volume, plus the unchanged 25 bp margin.
`CellConfig::with_instrument_costs` holds an `InstrumentCosts` (model and a
positive daily volume) per instrument. An instrument with none is refused,
never priced at zero impact. The edge node's comment, which claimed "sweep
slippage" was charged, now states what is charged and that the cost terms
fire only in tests: the node configures no instrument costs, no committed
strategy states an edge, and edgeless entries are refused.

The new library edge `qip-edge` -> `qip-financial` is pinned by
`the_cost_library_the_cell_prices_impact_with_brings_the_cell_no_crate_it_did_not_already_reach`
(`brain_closure.rs`): the cell already reached `qip-financial` through
`qip-portfolio`, and `qip-financial`'s closure is exactly
`{qip-financial, qip-core, qip-events, qip-contracts}`. A first version of
this test asserted "brings nothing the cell did not reach" alone; its
`qip-ai` mutation survived, because the cell reaches `qip-financial` by other
paths, so the test was rewritten to pin the exact closure.

Deployed caller: `qip-edge-node` arms the gate (`main.rs`,
`with_net_edge_margin_bp(NET_EDGE_MARGIN_BP)` and
`with_edgeless_signals_refused`). On committed configuration every entry is
refused before the cost terms are reached; the terms run only in tests, as
the decision says to record.

Tests (`qip-edge/tests/feasibility.rs`):
- `an_edge_that_clears_fixed_cost_but_not_the_slippage_to_the_touch_is_refused`
- `an_edge_that_clears_fixed_cost_and_slippage_but_not_its_market_impact_is_refused`
- `an_entry_on_an_instrument_with_no_daily_volume_held_is_refused_rather_than_priced_at_zero_impact`
- `instrument_costs_refuse_a_daily_volume_that_is_not_positive`

Existing fixtures adapted, not weakened: the two earlier net-edge tests run
on a book two basis points either side of 100 with a million-a-day volume
held, so their bars move from ~15 and ~35 bp to ~17 and ~37 bp and their
expectations are unchanged; `reflex_forecast.rs` holds a daily volume and its
rich model's scale rose from 6 to 20 so its edge (~222 bp) still clears 100 bp
of slippage on its 99/101 book.

Mutations:
- `slippage_bp` forced to zero: fired, "the wide book's slippage was not
  charged".
- `impact_bp` forced to zero: fired, "the impact was not charged".
- a missing instrument priced at zero impact instead of refused: fired,
  "left: 0" (no refusal) in the no-daily-volume test.
- `qip-ai.workspace = true` added to qip-financial: fired, "qip-financial's
  closure changed; every crate it reaches is on the cell's hot path".
- `qip-financial.workspace = true` removed from qip-edge: fired, "premise:
  qip-edge depends on qip-financial in production".

Paper boundary: intact. The Terraform refusal in `variables.tf`,
`AutonomyLevel::deployable` in the composition roots, and the paper-only
`Cell` constructor with `Determinism::Required` are untouched; every new term
only raises the cost the gate compares, so it refuses more and admits
nothing it refused before.

Test results: `test result: ok. 13 passed; 0 failed` (feasibility),
`test result: ok. 1 passed; 0 failed` (reflex_forecast), `test result: ok.
11 passed; 0 failed` (brain_closure).

## R12-OBS-9164 (AI SLO sources)

Built, per decision 13 (its text, with the verifier's correction; the
superseded "CounterOutcome{good:"gathered"}" acquisition reading is not
built): an agent tool call is one capability invocation through
`AgentContext::authorise`.
- `AccessRecord::budget_refused` (`qip-agents/src/runtime.rs`, serde default)
  is set when the manifest grants the capability but
  `BudgetLedger::charge_tool_call` refuses; `granted` stays `true`, so it is
  not a permission violation. `AccessRecord::outcome()` reads `granted`,
  `denied` or `budget_refused`.
- `names::AGENT_TOOL_CALLS` = `qip_agent_tool_calls_total`, counted by
  outcome from every access record of every agent run REASON journals, panel
  and late phase alike, only once the run is on the log
  (`Platform::record_tool_calls`), beside `PERMISSION_DENIALS`.
- `critical_paths::ai_objectives`: agent-tool-failure reads
  `AGENT_TOOL_CALLS` with `CounterOutcome { good: "granted" }`; `denied` and
  `budget_refused` are bad. Target stays 0.99 per day. The `Unbuilt` reason
  constant is removed. `RESEARCH_ACQUISITIONS` is untouched.

Deployed caller: the kernel cycle's REASON stage on `PlatformConfig::default`;
`qip-deepbrain`'s `operations.rs` evaluates `evaluate_ai` against the same
registry each iteration.

Tests:
- `every_journaled_agent_access_is_counted_as_a_tool_call_and_the_tool_failure_objective_reads_measured`
  (`qip-kernel/tests/kernel.rs`): one default cycle; premise that journaled
  runs hold accesses; the objective reads measured; each outcome's count
  equals the journaled access records of that outcome; observations equal
  the journaled total. Its first run failed "left: 32 / right: 33" because
  the late phase's journaled run was not counted; the site was then added
  there too.
- `a_tool_call_the_budget_refuses_is_recorded_as_a_failed_call_and_not_as_a_permission_violation`
  (`qip-agents/tests/agents.rs`), and an added `outcome() == "denied"`
  assertion in `a_gated_facility_cannot_be_reached_without_its_capability`.
- `the_ai_objectives_read_unmeasured_until_their_series_is_recorded`
  (`qip-observability/tests/critical_paths.rs`, renamed from
  `..._and_agent_tool_failure_stays_unmeasured`): unmeasured before, then 98
  granted, 1 denied, 1 budget_refused read 100 observations at 0.98, not met.

Mutations:
- the recording loop in `record_tool_calls` deleted: fired, "the agent
  tool-failure objective reads unmeasured after a cycle whose agents made
  tool calls" (the requirement's "deleting a recording site makes an
  'unmeasured' assertion fire").
- `budget_refused = true` marking dropped: fired, "left: ["granted",
  "granted"] / right: ["granted", "budget_refused"]".
- the objective's rule replaced by `NotCountable`: fired, "left: 0"
  (observations) in the observability test.

Test results: `test result: ok. 1 passed; ... 46 filtered out` (kernel
`tests/kernel.rs`), `test result: ok. 57 passed; 0 failed` (qip-agents
`agents`), `test result: ok. 11 passed; 0 failed` (qip-observability
`critical_paths`).

### Rework after the regrade readers (2026-11-29)

(a) `the_calibration_objective_reads_measured_once_a_horizon_has_enough_resolutions`
(`qip-kernel/tests/now_lattice.rs`): eleven daily cycles give the day-ahead
card at least `CALIBRATION_MIN_RESOLVED` resolutions, and calibration-drift
reads measured. Mutation (delete the `CALIBRATION_CHECKS` count in
`Platform::understand_now`): fired, "the calibration objective reads
unmeasured after cycles that judged a horizon".

(b) `record_quantum_routing` (`qip-deepbrain/src/operations.rs`) is the
block `Operations::observe` ran inline, made its own function and still
called by `observe`. No committed cycle harvests a quantum job, because the
value-of-information gate declines an unmeasured one, so the test drives the
function `observe` calls with a harvested, succeeded routing, better and
then worse than its baseline:
`a_succeeded_quantum_routing_is_read_against_its_classical_baseline_and_the_delta_objective_reads_measured`.
Mutation (delete the `QUANTUM_CLASSICAL_CHECKS` count): fired, "the delta
objective reads unmeasured".

(c) `a_denied_and_a_budget_refused_tool_call_are_each_counted_under_their_own_outcome`
(`qip-kernel/tests/kernel.rs`): a run journaled by a real cycle, its accesses
replaced with one granted, one denied and one budget-refused, is passed to
`Platform::record_tool_calls` (now `pub`, the site REASON calls), and the
counts are read under the literal labels. Mutation (write "granted" for
every access): fired, "assertion `left == right` failed / left: 36 / right:
34".

`test result: ok. 1 passed; ... 15 filtered out` (now_lattice),
`test result: ok. 1 passed; ... 46 filtered out` (qip-deepbrain `research`),
`test result: ok. 1 passed; ... 47 filtered out` (kernel `kernel`).

## R12-REASON-3054 (symbolic reasoning scope)

Built in `qip-kernel/src/symbolic_stage.rs`, per decision 13:
- `physical_stage` beneath `lifecycle_stage`, and a transitive
  `advances_to` relation between physical stages, in
  `platform_knowledge_graph`; `KNOWLEDGE_GRAPH_VERSION` 1 to 2, because the
  versioned in-code vocabulary is the ontology.
- `physical_lifecycle()` (`reason/physical-lifecycle` v1): contracted,
  in_transit, in_storage, delivered; opens contracted; transit and storage in
  either order; delivered from either; nothing leaves delivered.
  `physical_lifecycle_facts()` states it as graph facts.
- `PHYSICAL_STAGE_ABSENT`: the default cycle asserts no physical stage,
  because no delivery-state source is held. `knowledge_facts` is unchanged.

Why the entailment stays advisory (for the row): ADR 0688's veto on
`outlived_by_claim` is unchanged and remains the one entailment that stops a
hypothesis. Every other entailment stays advisory because the decision keeps
it so, and the new physical stages could not feed a decision on committed
configuration anyway: nothing asserts a physical stage for any subject.

Deployed caller: `platform_knowledge_graph` closes every formed hypothesis's
facts in REASON on the default cycle; the physical lifecycle itself is
proven on a fixture and declared absent on that cycle, as decided.

Tests:
- `a_physical_unit_moves_from_contracted_to_delivered_and_never_back_out_of_delivered`
  (fixture: typing by hierarchy, transitive reach cited as
  `Derivation::Transitive`, nothing advances out of delivered, judge admits
  the forward path and names the break at index 3 from delivered, both
  deterministic).
- `the_default_cycle_asserts_no_physical_stage_because_no_delivery_state_source_is_held`.

Mutations:
- `(PHYSICAL_DELIVERED, PHYSICAL_IN_TRANSIT)` added to the moves: fired, at
  "!inference.holds(&Fact::related(PHYSICAL_DELIVERED, "advances_to",
  PHYSICAL_IN_STORAGE))", since the closure then reaches storage from
  delivered.
- an `in_stage physical/in_storage` fact pushed in `knowledge_facts`: fired,
  "the default cycle asserted Related { subject: "instrument:AAA",
  relation: "in_stage", object: "physical/in_storage" }".

Test results: `test result: ok. 15 passed; 0 failed; ... 541 filtered out`
(kernel lib `symbolic_stage`), `test result: ok. 36 passed; 0 failed`
(kernel `symbolic_federation`, after the version bump).

## R12-TICK-2073 (bar as-of admission)

First, as the decision asks, the open_time mutation on the existing test,
before any change: `PointInTimeView::bars` keyed on `bar.open_time` instead
of `bar.close_time()`. `a_decision_view_cannot_read_a_same_day_bar_before_its_close`
fired, at `twin.rs:1187`: "assertion `left == right` failed / left:
Some(Decimal(109)) / right: Some(Decimal(107))" (a view at day 4 read the
bar that opens at day 4). Restored from a copy, `cmp` identical, and the
test passed: `test result: ok. 1 passed; 0 failed; ... 28 filtered out`.

Built: `SimulationClock::with_release(Vec<(Bar, Option<Timestamp>)>, ..)`
(`qip-simulation-engine/src/clock.rs`) admits each bar at
`max(close_time, known_at)`, and at its close where it carries none.
`PointInTimeView::bars` and `available` cut on that admission instant, and
the clock's steps are admission instants. A history whose admissions run
backwards against close order is refused. `SimulationClock::new` and
`TwinMarket::new` are the no-release case; `TwinMarket::with_release`
carries release instants into the view.

Deployed caller: the kernel builds its twins with `TwinMarket::new` from the
platform's bar history, so on committed configuration every bar keeps its
close as its key, which is the decision's "a bar with none keeps
close_time". Not built: carrying a tape or feed release instant from a
deployed root into that history. The platform's bar history holds no
release instant (`Bar` has no `known_at`; `TapeFeed::poll` releases by
`known_at` but `Platform::observe` keeps only the bar), so the
release-carrying path is reached only by tests. That clause stays open.

Test: `a_decision_view_admits_a_bar_only_once_it_has_both_closed_and_been_released`
(`qip-twin/tests/twin.rs`): premise that with no release bar 3 is read at
its close; closed but unreleased reads bar 2 (105); at release reads 107; an
early release admits at the close; an out-of-order release is refused.

Mutation: admission at the close alone (`known_at` ignored): fired, "a bar
that had closed but not been released was visible / left:
Some(Decimal(107)) / right: Some(Decimal(105))".

Test results: `test result: ok. 30 passed; 0 failed` (qip-twin `twin`);
qip-simulation-engine all binaries `ok`, 0 failed.

## R12-COMMERCE-5090 (dev commerce plan figures): STOPPED, not on the branch's tree

Drafted, and saved as `docs/blueprint/lanes/wave1129-batch1-commerce-5090.patch`
rather than applied, because it leaves five committed-plan tests failing:
- the decided figures in `data/breadth/dev-commerce-paper.json` (returns
  rate 0.25, cost_per_unit 1, recovery_rate 0.95; storage_days 2 at 0.01 per
  unit per day; fees.per_unit 0.01);
- the re-pinned mount hash in `infrastructure/gitops/envs/dev/deepbrain.yaml`,
  `8395d55079b248df` to `4a4a9e81d7818d66`, computed as gitops.rs's
  `per_file_config_prefix` does (the old prefix recomputed from the old file
  matched, which confirms the scheme);
- `the_committed_dev_plan_takes_a_buyer_return_into_the_ledger` in
  `qip-deepbrain/tests/commerce.rs`, which passed on the new plan;
- updated attribute strings in
  `every_unit_received_under_the_committed_plan_tracks_the_plans_marketplace_fee_storage_and_return_rate`.

Why it stopped: five existing committed-plan tests compute their expected
figures by hand on the premise that the plan's storage, per-unit fee and
return rate are zero, and each asserts that premise
(`assert_hand_terms`; the realised-cycles test's `returns.rate == 0`; the
venue test's `fees.per_unit.is_zero()`; the twelve-attribute test's
fee/returns strings and its "takes no return" arm; the tracked-attributes
test's returned unit). With the decided figures they fail:
"left: Decimal(0.25) / right: Decimal(0)" (commerce.rs:1990),
"left: Decimal(0.01) / right: Decimal(0)" (commerce.rs:1626),
"premise: the committed plan charges an ad valorem fee and no fixed one"
(commerce.rs:1089), "left: "return rate 0.25; returned under
sale-sku-headphones-2-1 as open_box"" (commerce.rs:962), and
"left: "0.05 ad valorem, 0.01 per unit"" (commerce.rs:1403). Re-deriving
their arithmetic to include storage, the per-unit fee and returns (from
`qip-financial/src/physical.rs` cost and the resale router) was not
finished. No owner decision is needed; the work is re-deriving those five
tests, then mutation-verifying the new return test (planned mutation: the
committed `returns.rate` back to "0").

## R12-TICK-2057 (tick-lake codec default): STOPPED, not built

Nothing committed. What the decision needs, read from the tree:
- `SegmentCodec`'s serde `Default` must stay `Identity`, because
  `SegmentRecord` skips serialising an identity codec and an older record
  with no codec field must keep reading as identity. The zstd:1 default has
  to be a separate constructor used by `Lake::new` and by `parse("")`, with
  `identity` and `none` staying explicit.
- `QIP_TICK_LAKE_CODEC=zstd:1` has no line yet in
  `infrastructure/terraform/modules/execution-node/templates/startup.sh.tftpl`.
- The same change must commit bytes per partition-day under both codecs,
  drain time and spool pressure, and Amendment 1 is void if pressure rises.
  No harness in the tree measures drain time or spool pressure; one has to
  be written (for example over `LakeSink::deliver` with the simulated
  dataset) before the default may flip.
Stopped for budget, not for a missing decision.
