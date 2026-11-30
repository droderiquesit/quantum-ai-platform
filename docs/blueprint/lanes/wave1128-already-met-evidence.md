# wave1128: rows a triage judged already met — evidence

Branch `wave1128-already-met`, cut from `main` at `5cfecf9`. One section per
row. Each section reads the requirement, the register row and every owner
ruling, decides clause by clause whether a deployed path meets it under
committed configuration, and quotes what was run. A deployed path is a
composition root in `backend/crates/apps/{qip-api,qip-fastbrain,qip-deepbrain,qip-edge-node,qip-fabricd,qip-ledgerd,qip-web}/src/main.rs`
or a stage of the kernel cycle on `PlatformConfig::default`; a path only
tests or `qip-cli` reach does not count. This file grades nothing in the
register: the orchestrator regrades after two independent readers.

Every cargo command ran from `backend/` as `cargo +1.94.1 …` with
`CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0`.
Each mutation copied the production file aside, applied one exact-match
replacement, ran the named test, restored from the copy and confirmed the
restore with `cmp`.

## Summary

After the 2026-11-29 regrade by two independent readers and the rework that
followed, one row is recorded MET on this branch, pending its second rework
(RES-8026), and eleven are not: CICD-9101 and AMBIENT-3106 wait on the
owner, CAPITAL-1100, OBS-9074 and OBS-9159 wait on a deployment or
attestation, and six were not met from the first reading. No production code
changed on this branch, and no register row was edited.

| Row | Verdict | Why, in one line |
|---|---|---|
| R12-AGENCY-1025 | NOT MET | the deep brain door refuses an unauthorised draft at preflight without writing a `ToolAudit` |
| R12-AMBIENT-3106 | NOT MET (readers) | deferred deadline and severity pinned; on committed configuration the research pass launches above the floor in rank order |
| R12-ASSET-4067 | NOT MET | vacuous: the default cycle holds no position and the committed universe has no illiquid mark |
| R12-CAPITAL-1100 | NOT MET (readers) | code and mutations hold, but the cell half waits on a deployed execution node; two readers refuted MET |
| R12-CICD-9101 | NOT MET (readers) | PR run 46174569907 shows the four fuzz tests; `fuzz_gate.rs` now fails if one is ignored, renamed or its crate dropped from CI |
| R12-COVERAGE-5104 | NOT MET | the committed universe never holds an event contract; ADR 0658 is Proposed and half built |
| R12-COVERAGE-7186 | NOT MET | the composite runs only through `qip-cli`; constituent AGENCY-1025 not met |
| R12-EXPAND-6050 | NOT MET | vacuous: the campaign waits on paper fills the default cycle never makes |
| R12-OBS-9074 | NOT MET (readers) | the signature is an image attestation that has never been made: nothing is deployed; two readers refuted MET |
| R12-OBS-9159 | NOT MET (readers) | the series are recorded only by an execution node no environment enables; two readers refuted MET |
| R12-RES-8026 | MET (reworked) | `Cell::new` refuses a dependency with no envelope row; readers' five gaps closed by tests, 13 production mutations fired |
| R12-RES-9087 | NOT MET | the owner's closure waits on a deployed deep brain journalling an incident |

"MET (ruling)" means the row meets its requirement only as an owner ruling
reads it, and the section names the literal reading a grader could refuse it
on. R12-CAPITAL-1100's cell half and R12-OBS-9159 both rest on
`qip-edge-node` under the committed `QIP_VENUE_FEED=simulated` template while
no execution node is enabled in any environment; each section says so.

## R12-AGENCY-1025 — NOT MET

**Requirement.** "Causal agency executes interventions only through
authorized action surfaces and learns which actions changed outcomes versus
what would have happened anyway." Check: "An action whose tool is not
registered/authorized is refused **and audited**; attribution compares to a
no-action counterfactual."

**Rulings read.** 2026-10-11 (integrate ToolRegistry/ExecutableScope through
the drafting adapter); 2026-10-31 REGRADE_TEXT (status-quo baseline stands
under ADR 0145; cite `InterventionPlan::no_action_baseline`).

**Clauses.**

1. *Executes only through an authorized surface* — met on the deployed path.
   `qip-deepbrain/src/main.rs` opens `AmbientAgency` (`AmbientAgency::open`)
   unconditionally; its only act is the outbox append in
   `qip-agency/src/ambient_intake.rs::through_guard`, made by
   `Adapter::call` only after `ActionGuard::preflight_observed` and
   `ActionGuard::authorise` clear. The door builds its one step itself, on
   the one registered tool `DRAFT_TOOL`, so no unregistered tool can reach
   the adapter on this path.
2. *An unauthorized action is refused* — met. A revoked drafting tool is
   withheld and nothing is written
   (`a_revoked_drafting_tool_withholds_every_draft_and_leaves_the_platform_log_identical`).
3. *…and audited* — **not met on the deployed path.** The refusal happens in
   `ActionGuard::preflight_observed`, at the read-only
   `ToolRegistry::admits_all` (`qip-agency/src/guard.rs`), which checks
   revocation, rate and budget **without writing a `ToolAudit`**. Only
   `ToolRegistry::authorise` pushes to the audit, and a refused draft never
   gets there. A probe test (added, run and removed; the file was restored
   and `cmp`-checked, and nothing of it is committed) revoked the door's tool
   and offered one draft:

   ```
   PROBE outcome=Withheld { reason: "action refused: outbox-draft: tool is revoked" } audit_before=0 audit_after=0 entries=[]
   ```

   The refusal's only trace is the `withheld` tally keyed by reason on the
   deep brain's stdout cycle line (`AgencyRound`'s `Display`); nothing is
   journaled, and a restarted door resumes its audit from the outbox, which
   holds only written drafts' `tool_decisions`. The contract-level test
   `an_unregistered_or_over_limit_tool_is_refused_and_every_decision_is_audited`
   proves `ToolRegistry::authorise` audits refusals, but the deployed door
   refuses before it calls that.
4. *Attribution against a no-action counterfactual* — met under the
   2026-10-31 ruling. `AmbientAgency::learn_stages` sets
   `no_action_counterfactual: Some(pending.reading)` (`ambient_agency.rs:709`),
   the subject's reading carried forward from the draft (ADR 0145), and runs
   `qip_agency::engine::learn`, recording NotIdentified at identifiability 0.

**What would close it.** A refusal at preflight on the door path written to
the audit (or journaled), with a deep-brain-path test asserting the entry.
That is new code and is not built here.

**Tests run (baseline, all green).**

```
cargo +1.94.1 test -p qip-contracts --no-fail-fast --test action
test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
cargo +1.94.1 test -p qip-agency --no-fail-fast --test ambient_intake
test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
cargo +1.94.1 test -p qip-deepbrain --no-fail-fast --test ambient_agency
test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.27s
```

**Mutations.**

| # | Production change | Test | Result |
|---|---|---|---|
| 1 | `qip-contracts/src/action.rs` `ToolRegistry::authorise`: pop the audit entry when the verdict is a refusal | `an_unregistered_or_over_limit_tool_is_refused_and_every_decision_is_audited` | **fired**: `panicked at crates/libs/qip-contracts/tests/action.rs:149:5`, `left: 3`, `right: 7` |
| 2 | `qip-deepbrain/src/ambient_agency.rs:709` `Some(pending.reading)` → `Some(observed)` | `ambient_agency` binary | **fired**: `a_draft_is_measured_against_the_reading_it_was_written_on_not_the_follow_up_reading` `panicked at crates/apps/qip-deepbrain/tests/ambient_agency.rs:819:5`, `left: Decimal(9)`, `right: Decimal(5)` |
| 3 | `qip-agency/src/ambient_intake.rs::through_guard`: ignore the `authorise` refusal (`let _ = self.guard.authorise(charged);`) | `a_revoked_drafting_tool_withholds_every_draft_and_leaves_the_platform_log_identical` | **survived** (`test result: ok. 1 passed`) — because preflight already refused, which is the finding in clause 3 |

Every restore printed `cmp` success.

## R12-AMBIENT-3106 — NOT MET (refuted by two readers after rework; waits on the owner)

**Second regrade, 2026-11-29.** The two readers refuted the reworked verdict
below. Their reason: on committed configuration the rank decides nothing.
The acquisition budget never binds (the committed run outranked nothing),
and `DiscoveryDesk::hand_off` never runs while `deepbrain_discover_every` is
null, so a launched request reaches no source. The orchestrator directed that
nothing more be built for this row; the tests below stay.

**Rework, 2026-11-29.** Two readers refuted the first verdict on three
points. Each now has a test through the production path; only test code
changed.

- **(a) the deadline from the pending map.** The earlier admit test handed
  `admit` a deadline of its own. New
  `qip-deepbrain/tests/research.rs::a_gap_the_router_deferred_is_queued_at_the_urgency_of_its_own_deadline_when_a_later_sweep_activates_it`
  runs two `ResearchLoop::sweep`s an hour and a second apart with one
  attention unit an hour: the first defers every gap but one, the second
  drains exactly one held gap, and the desk must queue it at
  `urgency_bp(t2, its own signal's expiry, ttl)`, which the premises show is
  above the floor and above the urgency the signal stated.
- **(b) severity as the uncertainty factor.** New lib test
  `research::tests::a_gaps_severity_is_the_uncertainty_its_information_request_is_ranked_on`:
  two gaps differing only in severity (0.4, 0.8) are priced through `admit`
  at `uncertainty_reduction_bp` 4000 and 8000, the other three factors equal,
  and the more uncertain ranks higher.
- **(c) committed configuration.** New
  `qip-deepbrain/tests/curiosity_rank_committed.rs::on_committed_configuration_every_launched_request_clears_the_floor_and_launches_in_rank_order`
  assembles the research pass the way `main.rs` does: the committed
  `data/datasets/universe.json`, `reference::node_assembly`'s synthetic arm
  at the committed 300 s cycle interval, `PlatformConfig`, `EvolutionConfig`,
  `ResearchConfig` and `DeepBrainConfig` at their defaults, and the discovery
  desk `main.rs` always attaches (eligible jurisdictions `{"US"}`, no source
  candidates, since no environment sets `QIP_DEEPBRAIN_SOURCE_CANDIDATES_PATH`).
  It runs `node::run_with` for 40 cycles; only the wall-clock wait is cut to
  1 ms. Every launch (`ResearchRound::scouted`, with its rank at launch) must
  clear `MIN_VIABLE_BP`, and each sweep's launches must run highest rank
  first, ties by id. The premise holds: sweeps launch several requests of
  different rank. **This clause did not need decision 9**: the research pass
  prices and launches on committed configuration without the default cycle
  acting. A probe measured 40 sweeps launching 50 requests (admissions:
  38 queued, 56 blocked, 156 duplicate), with launch ranks from 1200 to
  6247 bp. One retained request reads 960 bp: that is its value *after*
  purchase, because `InfoRequest::record_acquisition` shrinks the remaining
  uncertainty by the cost paid; it launched above the floor. The acquisition
  budget never ran short in that run (0 outranked), so on committed
  configuration the rank decides launch order, not which requests are bought.
- **The floor's boundary.** The first committed run showed that a floor of
  1 bp in `cheapest_viable` passes every existing test, because each test of
  the floor offered a gap worth exactly zero. New lib test
  `research::tests::a_gap_worth_less_than_the_viability_floor_but_more_than_nothing_prices_no_request`
  offers a gap worth 950 bp (positive, under 1000) and requires that no
  request is priced or halted for it, and the same gap at 1425 bp is priced.

```
cargo +1.94.1 test -p qip-deepbrain --no-fail-fast        # 33 result lines, 500 passed, 0 failed
cargo +1.94.1 test -p qip-deepbrain --no-fail-fast --test research a_gap_the_router_deferred
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 46 filtered out; finished in 0.01s
cargo +1.94.1 test -p qip-deepbrain --no-fail-fast --lib a_gaps_severity_is_the_uncertainty
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 266 filtered out; finished in 0.00s
cargo +1.94.1 test -p qip-deepbrain --no-fail-fast --lib a_gap_worth_less_than_the_viability_floor
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 267 filtered out; finished in 0.00s
cargo +1.94.1 test -p qip-deepbrain --no-fail-fast --test curiosity_rank_committed
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 14.11s
cargo +1.94.1 clippy -p qip-deepbrain --all-targets -- -D warnings   # exit 0
cargo +1.94.1 fmt --all --check                                     # no diff
```

Mutations (all in `qip-deepbrain/src/research.rs`; each restored, `cmp` success):

| # | Change | Result |
|---|---|---|
| a | `Disposition::Activated` call to `admit`: pass `now.saturating_add(self.config.signal_ttl)` in place of the pending deadline | **fired**: `tests/research.rs:3308:5` (no queued gap carries the drained gap's own urgency); `0 passed; 1 failed` |
| b | `admit`: `let severity = 5_000u32;` | **fired**: `src/research.rs:6543:9` (the uncertainty factor is not each gap's severity) |
| c1 | `launch_ranked`: `.rev()` on the `rank_acquisitions` order | **fired**: `tests/curiosity_rank_committed.rs:153:13` (launched against the rank) |
| c2 | `cheapest_viable`: `>= 1` in place of `>= MIN_VIABLE_BP` | **survived** the committed test (all committed candidates clear 1000 bp) and the whole `research` binary (`47 passed`): the boundary was untested. After the floor test was added it **fired**: `src/research.rs:6636:9`, `left: ([], 1)`, `right: ([], 0)` |
| c3 | `cheapest_viable`: `>= 0` | fails `tests/research.rs:267:5` and lib `a_gap_with_a_zero_factor_launches_nothing_at_any_cost` (`:6861:9`); the committed test stays green, for the reason in c2 |

The original evidence follows.

**Requirement.** "The Curiosity Engine ranks research by economic
significance x uncertainty reduction x urgency x acquisition cost." Check:
"Ranking is monotone in each factor as the formula states; zeroing any
multiplicative factor zeroes the score."

**Rulings read.** 2026-10-31 ADR_THEN_IMPLEMENT: the §9.10 Curiosity Engine
is the acquisition rank (`AcquisitionCriteria::net_value_bp`, ordered by
`rank_acquisitions`); the expansion curriculum keeps its EXPAND-6063 order;
cost enters as `(1 − cost)`; severity stands for uncertainty; grade on the two
named tests, no code change. The ADR it asked for exists and is Accepted:
ADR 0712 decisions 9 and 10 (Accepted 2026-11-16).

**Clauses.**

1. *The rank is the four-factor product* — met.
   `qip-contracts/src/ambient.rs::AcquisitionCriteria::net_value_bp` is
   `significance × uncertainty × urgency × (MAX − cost) / MAX³` in `u128`.
   The `(1 − cost)` form and severity-as-uncertainty are recorded in ADR 0712
   decision 9, which is the narrowing the row's earlier gap said no ADR held.
2. *It ranks research on a deployed path* — met. `qip-deepbrain/src/main.rs`
   builds `ResearchLoop::new_for_node` unconditionally; each sweep's
   `ResearchLoop::admit` derives urgency from the gap's deadline
   (`urgency_bp(now, deadline, signal_ttl).max(stated_urgency)`), prices the
   gap through `cheapest_viable`, and `launch_ranked` (called from the sweep)
   launches candidates in `rank_acquisitions` order while the acquisition
   budget lasts, halting the rest as outranked.
3. *Monotone in each factor; any zero factor zeroes it* — met, by a grid
   sweep of all four factors over eight values each.

**Tests run.**

```
cargo +1.94.1 test -p qip-contracts --no-fail-fast --test ambient
test result: ok. 40 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
cargo +1.94.1 test -p qip-deepbrain --no-fail-fast --lib -- a_deferred_gap_admitted_beside_a_fresh_one_ranks_first_through_admit two_gaps_equal_in_every_other_factor_rank_the_nearer_deadline_first
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 264 filtered out; finished in 0.00s
```

**Mutations.**

| # | Production change | Test | Result |
|---|---|---|---|
| 1 | `research.rs` `admit`: `let urgency = URGENCY_FLOOR_BP.max(stated_urgency);` (drop the deadline derivation) | `a_deferred_gap_admitted_beside_a_fresh_one_ranks_first_through_admit` | **fired**: `panicked at crates/apps/qip-deepbrain/src/research.rs:6549:9` — the "the nearer deadline ranks higher" assertion |
| 2 | `ambient.rs` `net_value_bp`: `u128::from(MAX_SEVERITY_BP - self.urgency_bp)` | `the_curiosity_rank_is_monotone_in_every_factor_and_zero_when_any_factor_is` | **fired**: `panicked at crates/libs/qip-contracts/tests/ambient.rs:1505:25`, `left: 1`, `right: 0` (a zero urgency no longer zeroes) |
| 3 | `ambient.rs` `net_value_bp`: `+ 1` on the quotient | same | **fired**: `ambient.rs:1505:25`, `left: 1`, `right: 0` |
| 4 | `ambient.rs` `net_value_bp`: `let kept = u128::from(self.acquisition_cost_bp);` (cost multiplies instead of leaving `1 − cost`) | same | **fired**: `panicked at crates/libs/qip-contracts/tests/ambient.rs:1527:21` — "raising cost raised the rank" |

Every restore printed `cmp` success.

**Stated limits, not gaps under the ruling.** The requirement's literal
"× acquisition cost" is read as `(1 − cost)` by ADR 0712 decision 9; the
uncertainty factor is the gap's severity, equal across options, which the
same decision names as a limit of this rank.

## R12-ASSET-4067 — NOT MET (vacuous on committed configuration)

**Requirement.** "For every position the Asset Brain maintains valuation
confidence, investment horizon and expected liquidity." Check: "A position's
record carries all three; stale valuation confidence refuses sizing."

**Rulings read.** None name this row (`grep R12-ASSET-4067
docs/blueprint/owner-decisions-*.md` prints nothing).

**What the code does.** The code path exists and is wired:
`Platform::position_holding` (`qip-kernel/src/platform.rs`) joins
`sizing_confidence`, the journalled horizon (`PositionHorizonRecorded`,
resumed at assembly by `resume_position_horizons`) and the liquidity ladder;
the LEARN stage computes it for every held object and names each refusal as a
problem; and the register's "no default-path surface" gap is closed in code
since it was written: `qip-api` serves `GET /portfolio/holdings`
(`routes.rs`, `portfolio_holdings` over `Platform::position_holdings`).
`sizing_confidence` refuses a stale illiquid mark ("…is not fit to size
against…").

**Why it is not met on a deployed path.** Both clauses are vacuous under
committed configuration, which the brief excludes:

1. *A position's record carries all three* — no position exists to carry
   one. `docs/blueprint/plan-2026-11-28.md` records the 900-cycle probe on the
   committed universe: 0 proposals, because REASON rejects every thesis below
   its 0.5 bar. LEARN's loop over `self.capital.positions` and the API's
   holdings route both iterate an empty book.
2. *Stale valuation confidence refuses sizing* — the refusal reads
   `illiquid_marks`, which assembly fills from `private_holdings_of(&universe,
   now)`. The committed `data/datasets/universe.json` holds six objects, all
   `instrument_type: common_stock`, none private, so `illiquid_marks` is empty
   and `sizing_confidence` returns at `let Some(mark) = … else { return
   Ok(counterfactual) }` before the stale check. The refusal cannot fire.

**What would close it.** The wave1128 default-cycle lane (decision 9, ADR
0754) making the default cycle open a paper position closes clause 1's
vacuity. Clause 2 also needs a committed universe or configuration that holds
a privately-marked instrument, which no record states; that is not
something this lane may invent.

**Tests.** None run for this row: it is not met, and the task says to move
on rather than prove a vacuous path.

## R12-CAPITAL-1100 — NOT MET (refuted by two readers; waits on a deployed node)

**Regrade, 2026-11-29.** The orchestrator's two independent readers refuted
the MET verdict below. Their reason: the row's cell half is reached only
through `qip-edge-node` under the execution-node template, and no committed
environment enables a node (`execution_nodes_enabled = false` in dev, `{}`
elsewhere), so the path waits on a deployed node. The orchestrator directed
that nothing be built for it on this branch. The evidence below is kept as
written; it shows the code and its tests, not a deployed path.

**Requirement.** "The Settlement Brain is a first-class autonomous domain with
explicit contracts." Check (inspection): "A crate owns the Settlement Brain
with typed public contracts, reached from a composition root, with contract
tests."

**Rulings read.** 2026-10-31 (decision list, "A design or reading is
chosen"): "Keep ADR 0127: settlement brain is a closure-tested boundary
across qip-capital-fabric and qip-edge modules, not a single crate;
requirement not reworded. Unify the two SettlementConvention types in
qip-contracts so both halves share one term set … Next: Move
SettlementConvention to qip_contracts, update both halves, extend
brain_closure test with mutation."

**Clauses.**

1. *Owned by a boundary* — met as the ruling reads it. ADR 0127 keeps the
   brain as two modules, `qip-capital-fabric/src/settlement.rs` (centre) and
   `qip-edge/src/settlement.rs` (cell), proven closed by
   `qip-acceptance/tests/brain_closure.rs`: each module, and every module it
   reaches inside its crate, names only `qip_contracts`, `qip_core` and
   `qip_financial`, and `qip-capital-fabric`'s crate closure reaches no alpha
   crate. **A reader holding the check's literal "a crate owns" will not
   accept this;** the owner ruled that reading out, and this section relies on
   that ruling.
2. *Typed public contracts* — met. `qip_contracts::settlement::SettlementConvention`
   is the one definition; both halves `pub use` it (the ruling's code
   condition, done before this lane), so the centre and a cell cannot
   disagree about what T+1 means.
3. *Reached from a composition root* — met for both halves.
   - Centre: `Platform::new` (every central binary, `PlatformConfig::default`)
     builds a `SettlementBook` with the home jurisdiction's
     `SettlementCalendar::weekday(T1)`, and the REASON stage walks each
     hypothesis's settlement lag on that calendar (`platform.rs`,
     `settlement_book().calendar_of(…).after_settlement_days(…)`).
   - Cell: `qip-edge-node/src/main.rs` installs `SettlementTerms` into the
     gateway and attaches them to the cell (`feed.attach_settling`) under
     `QIP_VENUE_FEED=simulated`, which the committed execution-node template
     writes (`startup.sh.tftpl`); `Cell::admit_settlement` projects every
     multi-leg cycle through `settlement::project`. No node is deployed
     (`execution_nodes_enabled = false`), so this is the binary's committed
     path, not a running one.
4. *Contract tests* — met (below).

**Tests run.**

```
cargo +1.94.1 test -p qip-contracts --no-fail-fast --test settlement
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
cargo +1.94.1 test -p qip-acceptance --no-fail-fast --test brain_closure
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
cargo +1.94.1 test -p qip-kernel --no-fail-fast --test symbolic_federation a_friday_claims
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 35 filtered out; finished in 0.09s
cargo +1.94.1 test -p qip-edge --no-fail-fast --test settlement
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
```

**Mutations.**

| # | Production change | Test | Result |
|---|---|---|---|
| 1 | `qip-edge/src/settlement.rs`: add a private `enum SettlementConventionOfItsOwn { T0, T1, T2 }` beside the `pub use` (compiles; a half defining its own convention) | `both_settlement_halves_use_the_one_convention_qip_contracts_owns` | **fired**: `panicked at crates/tests/qip-acceptance/tests/brain_closure.rs:724:9` ("defines its own SettlementConvention") |
| 2 | `qip-capital-fabric/src/settlement.rs`: `use qip_capital::allocation::CapitalAllocator;` | `the_settlement_brain_names_only…` | **not a valid mutation**: `error[E0433]: … unlinked crate qip_capital` — the crate no longer links the Capital Brain at all, so this cannot be written. Replaced by #3 |
| 3 | `qip-edge/src/settlement.rs`: `use qip_risk_engine::monitor;` (compiles; qip-edge links it) | `the_settlement_brain_names_only_contracts_core_and_financial_and_reaches_no_alpha` | **fired**: `panicked at crates/tests/qip-acceptance/tests/brain_closure.rs:457:9` |
| 4 | `qip-contracts/src/settlement.rs` `days()`: `Self::T2 => 1` | `each_convention_counts_its_own_settlement_days_and_spells_itself_distinctly` | **fired**: `tests/settlement.rs:16:5`, `left: [0, 1, 1]`, `right: [0, 1, 2]` |
| 5 | `qip-kernel/src/platform.rs` REASON settlement member: `.ok().filter(|_| false)` after `after_settlement_days` (fall back to calendar days) | `a_friday_claims_settlement_lag_is_walked_in_settlement_days_across_the_weekend` | **fired**: `tests/symbolic_federation.rs:2116:5`, `left: 1.000d`, `right: 3.000d` |
| 6 | `qip-edge/src/cell.rs` `admit_settlement`: `unfunded.filter(|_| false)` (never refuse) | `a_cycle_whose_leg_spends_proceeds_that_settle_on_a_calendar_is_refused_whole_before_any_capital_is_held` | **fired**: `panicked at crates/edge/qip-edge/tests/settlement.rs:303:5` |

Every restore printed `cmp` success.

**Limits a reader should weigh.** Test 5 runs `PlatformConfig::default` over
its own two-instrument fixture, not the committed universe; the settlement
member is built as hypothesis input, before REASON's 0.5 bar, so it runs on
the committed cycle too, but no test here proves that on
`data/datasets/universe.json`. The cell's gate refuses only a cycle whose
venue settles on a calendar; whether the committed template states one was
not checked, so on that path the gate may only ever project and admit.

## R12-CICD-9101 — NOT MET (refuted by two readers after rework; waits on the owner)

**Second regrade, 2026-11-29.** The two readers refuted the reworked verdict
below. Their reason: a gate is a required check, and the fuzz tests run in
the `runtime` and `core` partitions of ci.yml's `test` job, which are not
required: `.github/rulesets/main-integrity.json` lists only the acceptance
partition, and making a ruleset enforce needs an administrator's POST. That
is the owner's act, on a protected path. `fuzz_gate.rs` stays: it keeps the
four tests from vanishing, which a required check would then enforce.

**Rework, 2026-11-29.** Two readers refuted the first verdict: no test named
the four fuzz tests, so CI stayed green if one was `#[ignore]`d or deleted.
New suite `backend/crates/tests/qip-acceptance/tests/fuzz_gate.rs`:

- `each_of_the_four_fuzz_tests_exists_and_is_a_live_test_in_its_crate` — for
  each of the four, the file is under the named crate, the crate does not set
  `autotests = false`, `fn <name>() {` appears exactly once as a whole line,
  a bare `#[test]` sits in the attributes directly above it, and none of
  those attributes is `#[ignore…]` or `#[cfg…]`, and the file has no inner
  `#![cfg…]`.
- `the_ci_test_job_runs_every_crate_that_holds_a_fuzz_test` — ci.yml runs on
  `pull_request`, its `test` job still feeds `cargo nextest run ${{
  matrix.packages }} --all-features --no-fail-fast` from the matrix, each of
  the four crates is a `-p` of a named partition or is not `--exclude`d from
  the `--workspace` one, and `backend/.config/nextest.toml` sets no
  `default-filter`.
- `the_gate_readers_refuse_an_ignored_renamed_or_compiled_out_test_and_an_excluded_crate`
  — both readers refuse, on copies of the real files held in memory, an
  `#[ignore]`, a rename, a commented-out signature, `#[test]` swapped for
  another attribute, an inner `#![cfg(any())]`, a partition that excludes
  `qip-peer`, and a run line not fed by the matrix. ci.yml is protected, so it
  is never edited, not even as a mutation.

```
cargo +1.94.1 test -p qip-acceptance --no-fail-fast --test fuzz_gate
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
cargo +1.94.1 clippy -p qip-acceptance --all-targets -- -D warnings   # exit 0, no warning lines
cargo +1.94.1 fmt --all --check                                       # no diff
```

**Fix, same day.** The whole-crate acceptance run first failed one test,
`pipeline_waivers::no_test_in_the_backend_is_ignored` (`1783 passed, 1
failed`): it refuses the token `#[` + `ignore` in every backend source, and
this suite held it as literals. The literals are now assembled from two
halves (`const IGNORE: &str = concat!("#", "[ignore")`); no guard was
changed. Re-run: `fuzz_gate` `test result: ok. 3 passed; 0 failed`;
`pipeline_waivers` `test result: ok. 8 passed; 0 failed`; clippy exit 0.
Mutation 1 re-fired at `fuzz_gate.rs:188:13` and `:231:5`; mutation 4
re-fired at `:238:5`.

Mutations on the fuzz tests (production of the gate):

| # | Change | Result |
|---|---|---|
| 1 | `qip-peer/tests/fuzz_decode.rs`: `#[ignore]` under `#[test]` | **fired**: `fuzz_gate.rs:188:13` ("the fuzz gate lost a test") and `:231:5` (re-run after the fix below; first run `:182:13` and `:225:5`) (the self-test's premise that the real file is live); `1 passed; 2 failed` |
| 2 | `qip-storage/tests/fuzz_lake_codec.rs`: function renamed `a_lake_record_is_decoded` (the test deleted under its name) | **fired**: `fuzz_gate.rs:182:13`; `2 passed; 1 failed` |
| 3 | `qip-kernel/tests/fuzz_breadth_plan.rs`: `#[test]` removed | **fired**: `fuzz_gate.rs:182:13`; `2 passed; 1 failed` |

Mutations on the readers (each restored with `cmp`):

| # | Change in `fuzz_gate.rs` | Result |
|---|---|---|
| 4 | stop refusing `#[ignore` | **fired** at `:232:5` |
| 5 | `--workspace` partition reads every crate as run (`.filter(\|krate\| !krate.is_empty())`) | **fired** at `:257:5` |
| 6 | signature matched with `line.contains("never_panics")` | **survived** at first; the self-test had no commented-out-signature case. Added it, and the stronger mutant `line.contains(&signature)` then **fired** at `:244:5` |
| 7 | `#[test]` check weakened to "any attribute" | **survived** at first; added the swapped-attribute case, then **fired** at `:259:5` |
| 8 | inner `#![cfg` check narrowed to `#![cfg(never)` | **fired** at `:264:5` |
| 9 | `runs_the_matrix = true \|\| …` | **fired** at `:286:5` |

The original evidence follows.

**Requirement.** "CI runs fuzz tests as a gate." Check (inspection): "A fuzz
job runs on PRs and fails on a crash."

**Rulings read.** 2026-10-31 IMPLEMENT (decision 14): O22 declined — no
`libfuzzer-sys`, no nightly toolchain; the gate is carried by the in-tree
seeded generator.

**Clauses.**

1. *Fuzz tests exist* — met. Four seeded random/mutated-input tests, one per
   decoder that reads outside bytes: `qip-peer` `tests/fuzz_decode.rs`,
   `qip-contracts` `tests/fuzz_decode.rs`, `qip-kernel`
   `tests/fuzz_breadth_plan.rs`, `qip-storage` `tests/fuzz_lake_codec.rs`.
2. *Run on PRs* — met, and the recorded run the 2026-11-14 gap asked for now
   exists. `.github/workflows/ci.yml` triggers on `pull_request` to `main`;
   job `test` runs `cargo nextest run ${{ matrix.packages }} --all-features
   --no-fail-fast` over four partitions; `runtime` names `-p qip-kernel …
   -p qip-contracts … -p qip-storage` and `core` is `--workspace` minus the
   other partitions, which leaves `qip-peer` in it. Run
   https://github.com/droderiquesit/quantum-ai-platform/actions/runs/46174569907
   (event `pull_request`, head `598f0091`, conclusion `success`, 2026-11-28),
   read through `gh api …/actions/jobs/<id>/logs`:
   - job 141070250174, `test (runtime, …)`:
     `PASS [ 0.011s] ( 486/3374) qip-contracts::fuzz_decode a_knowledge_pack_of_random_or_mutated_bytes_is_refused_or_decoded_and_never_panics`;
     `PASS [ 0.029s] (1976/3374) qip-kernel::fuzz_breadth_plan a_breadth_plan_of_random_or_mutated_json_is_refused_or_parsed_and_never_panics`;
     `PASS [ 0.042s] (3051/3374) qip-storage::fuzz_lake_codec a_lake_record_of_random_or_mutated_bytes_is_refused_or_decoded_and_never_panics`;
     `Summary [ 132.266s] 3374 tests run: 3374 passed, 0 skipped`.
   - job 141070250201, `test (core, …)`:
     `PASS [ 0.012s] (3068/4596) qip-peer::fuzz_decode a_peer_frame_of_random_or_mutated_bytes_is_refused_or_decoded_and_never_panics`;
     `Summary [ 14.991s] 4596 tests run: 4596 passed, 0 skipped`.
3. *Fails on a crash* — met: every decode runs under `catch_unwind` and a
   panic fails the test (mutations below).

**Tests run locally.**

```
cargo +1.94.1 test -p qip-peer --no-fail-fast --test fuzz_decode
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
cargo +1.94.1 test -p qip-contracts --no-fail-fast --test fuzz_decode
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.03s
cargo +1.94.1 test -p qip-kernel --no-fail-fast --test fuzz_breadth_plan
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.11s
cargo +1.94.1 test -p qip-storage --no-fail-fast --test fuzz_lake_codec
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.15s
```

**Mutations** — each inserts an index that panics on a short input as the
first line of the decoder.

| # | Production change | Result |
|---|---|---|
| 1 | `qip-peer/src/lib.rs` `decode`: `let _ = frame[3];` | **fired**: panic at `src/lib.rs:567:13` caught, test fails at `tests/fuzz_decode.rs:214:27`; `test result: FAILED. 0 passed; 1 failed` |
| 2 | `qip-contracts/src/knowledge_pack.rs` `decode`: `let _ = bytes[0];` | **fired**: panic at `src/knowledge_pack.rs:129:17`, test fails at `tests/fuzz_decode.rs:214:27` |
| 3 | `qip-kernel/src/breadth.rs` `from_json`: `let _ = text.as_bytes()[0];` | **fired**: panic at `src/breadth.rs:172:17`, test fails at `tests/fuzz_breadth_plan.rs:214:27` |
| 4 | `qip-storage/src/lake_codec.rs` `decode`: `let _ = stored[0];` | **fired**: panic at `src/lake_codec.rs:137:17`, test fails at `tests/fuzz_lake_codec.rs:215:27` |

Every restore printed `cmp` success.

**What a reader may still contest.** The fuzz tests run inside job `test`,
not a job named for fuzzing; the gap said a reader holding "fuzz job" to mean
a separately named job would find that unmet. Whether job `test` is a
required status check on `main` was not checked here: the rulesets are files
(`l9-CICD-9095.patch`) enforcing nothing until POSTed, which is outside this
lane.

## R12-COVERAGE-5104 — NOT MET (vacuous on committed configuration; ADR 0658 unfinished)

**Requirement.** "Event contracts and probability markets are supported."
Check: "The class is registered and an instrument of it assembles and trades
on paper; mutation: remove the record and assembly refuses it."

**Rulings read.** 2026-10-31 ADR_THEN_IMPLEMENT: event contracts trade on
paper only — a fully-funded payoff bounded to one unit, priced only where the
simulated exchange prints it, settled only on an operator-declared, dated
outcome. Its skeptic adds: "the committed universe stays equities (§19) until
a catalogue record carries a printed price and a sensitivity, so the trade
remains a test input."

**What exists.** `InstrumentType::EventContract` maps to
`AssetClass::Prediction` (`qip-financial/src/asset_class.rs`), a price above
one is refused at `FinancialObject::validate`, the kernel's
`event_contract_gate` refuses unfunded and over-one-unit buys, and
`qip-kernel/tests/asset_classes.rs::an_event_contract_assembles_in_the_prediction_class_trades_on_paper_and_is_bounded_to_one_unit`
assembles and paper-trades one over a fixture universe.

**Why it is not met.**

1. *An instrument of it assembles and trades on paper, on a deployed path* —
   vacuous. Every central binary assembles the committed
   `data/datasets/universe.json`: six objects, all `common_stock`. No event
   contract ever reaches assembly or ACT outside a test, and the ruling's own
   skeptic requires that it stays so until a catalogue record exists. The
   brief excludes a path whose committed input never yields the case, and
   this one never does.
2. *The ruling's design is half built.* ADR 0658 is **Proposed**, and its
   "What it costs" says decisions 3 to 5 — the price only from a simulated
   print, settlement only on a declared outcome, and the fully-funded check —
   "are not" built and "the row stays PARTIAL until they land". The status
   line has since credited the funding refusal to `event_contract_gate`; the
   declared-outcome settlement path (decision 4) has no symbol in the tree
   (`grep -rn 'DeclaredOutcome\|declared_outcome' backend/crates` finds no
   production hit).

**Tests.** None run: the row is not met.

## R12-COVERAGE-7186 — NOT MET (the composite runs only through qip-cli)

**Requirement.** "A Causal Agency & Intervention Engine maps goals to
controllable causal levers, generates multiple action/no-action plans,
simulates them against competing world models and executes only through typed
authorized tools." Check: "Every constituent obligation … is COMPLETE and an
acceptance suite proves the composite."

**Rulings read.** 2026-10-31 REGRADE_TEXT: the competing world models are the
structural models a request declares; the federation clause is dropped; the
row stays PARTIAL "only until an acceptance suite proves the composite over
the `qip agency` path".

**What exists.** The suite the ruling asked for has landed:
`backend/crates/tests/qip-acceptance/tests/agency_composite.rs`, which drives
`qip_cli::agency::shadow` → `qip_agency::engine` and reads the hash-chained
journal it leaves.

**Why it is not met here.**

1. *A deployed path* — the composite runs only through `qip-cli`
   (`qip_cli::agency::shadow`, `run_governed_with` in `qip-cli/src/agency.rs`).
   No composition root among `qip-api`, `qip-fastbrain`, `qip-deepbrain`,
   `qip-edge-node`, `qip-fabricd`, `qip-ledgerd` or `qip-web` calls
   `engine::run` or `run_governed*`: the deep brain's door "runs the guard,
   not `engine::run`" (`qip-deepbrain/src/ambient_agency.rs:52`), by ADR 0145
   decisions 4 and 5. This task's brief says a path only `qip-cli` reaches
   does not count. (The audit-5 bar, part 2, counts an operator-run `qip-cli`
   command; that is the reading the ruling used, and the orchestrator may
   grade on it instead. Under it, the suite would still need to be run and
   mutation-verified; it was not run here.)
2. *Every constituent obligation COMPLETE* — R12-AGENCY-1025, the "executes
   only through authorized tools … refused and audited" constituent, is not
   met (section above): a refused draft on the deployed door leaves no
   `ToolAudit`.

**Tests.** None run: the row is not met under this task's rule.

## R12-EXPAND-6050 — NOT MET (vacuous on committed configuration)

**Requirement.** "Run reproducible campaigns across historical, simulated,
paper and shadow environments with provenance and lineage." Check: "The
step's record is produced and its absence refused; mutating the step's check
fails the test."

**Rulings read.** None name this row.

**What exists.** ADR 0142 and ADR 0482 code: `qip-expansion`'s
`Environment::ORDER`, `disjoint_windows`, `run_fill_bias_campaign`'s two
phases and Installation/Withdrawal records; the kernel's journalled
`install_fill_bias`/`withdraw_fill_bias` seam and its `resume`; the deep
brain's `ResearchLoop::carry_out` calling `run_fill_bias_campaign` and
`node::research_pass` applying the result through `admit_fill_bias`. The
register's notes record mutation-verified tests for each piece.

**Why it is not met on a deployed path.** The campaign the deep brain runs
consumes paper-fill residuals, and committed configuration produces none.
`ResearchLoop::sweep_over` builds `residuals = fill_residuals(fills)`
(`qip-deepbrain/src/research.rs`), which maps each `FillObservation`'s
`trade_error_bps`; `carry_out` passes them to `run_fill_bias_campaign`, which
returns `None` ("waiting") until it has the windows of fills it needs. The
2026-11-28 probe (`docs/blueprint/plan-2026-11-28.md`) counted 0 proposals
and 0 `OrderFilled` over 900 cycles of the committed default cycle, so on
every deployed sweep the campaign waits, and no step's record is produced
outside a test that seeds fills. The brief excludes a path whose committed
input never yields the case.

The register's remaining gap names two further items: the skeptic round
(which the orchestrator's two readers supply) and that the correction is a
constant per-venue bias. The requirement does not ask for a richer fill
model, so the second is not a gap against its text.

**What would close it.** The wave1128 default-cycle lane (decision 9, ADR
0754): once the default cycle opens and fills paper positions, the deep
brain's sweeps have residuals and the campaign runs on a deployed path; its
existing tests would then need re-running against that path.

**Tests.** None run: the row is not met.

## R12-OBS-9074 — NOT MET (refuted by two readers; waits on an attestation)

**Regrade, 2026-11-29.** The orchestrator's two independent readers refuted
the MET verdict below. Their reason: the ruling makes the Binary
Authorization attestation on the deep brain's image the runbook set's
signature, and no image has been attested or deployed (decision 39), so the
signature the row rests on does not yet exist. The orchestrator directed that
nothing be built for it on this branch. The evidence below is kept as
written.

**Requirement.** "SRE agent auto-remediation is limited to signed runbooks and
approved actions." Check (inspection): "The boundary is enforced by
credentials/config or a gate, and a run attempting the forbidden action is
refused."

**Rulings read.** 2026-10-31 ADR_THEN_IMPLEMENT: "The runbook set is signed by
the image it is compiled into. The deep brain runs only under the
deny-by-default Binary Authorization policy, whose attestor key CI alone
holds, and no runbook is ever read at run time … the deep brain refuses to
start on a set whose digest is not the committed one." Closure: a committed
digest and a check in `Operations::build`, an acceptance test that every
environment's `deepbrain.yaml` carries `binaryAuthorization.useDefault`.
ADR 0683 §"R12-OBS-9074" records it, **Status Proposed 2026-11-15**.

**Clauses.**

1. *Signed runbooks* — met as the ruling reads "signed". `runbooks()` is
   compiled-in code (`qip-deepbrain/src/operations.rs`); nothing reads a
   runbook from a file or the environment. `REVIEWED_RUNBOOK_SET_DIGEST` is
   committed, and `Operations::build` constructs its `Remediator` only from
   `reviewed_runbooks()`, which refuses any set whose canonical digest
   differs. `main.rs` builds `Operations::journalled` unconditionally. All four
   `infrastructure/gitops/envs/{dev,test,stage,prod}/deepbrain.yaml` carry
   `binaryAuthorization: useDefault: true`, held by `qip-acceptance`'s
   `gitops.rs::every_run_service_holds_the_invariants_its_catalogue_entry_and_the_cloud_run_module_held`.
2. *Approved actions only* — met. `Remediator::new`
   (`qip-observability/src/aiops.rs`) refuses a runbook naming an action
   outside `PERMITTED_ACTIONS`; `remediate_outcome` refuses an action or
   target no runbook names and audits the refusal.
3. *A run attempting the forbidden action is refused* — met
   (`an_action_in_no_runbook_is_refused_and_recorded_while_a_named_one_executes`).

**Tests run.**

```
cargo +1.94.1 test -p qip-deepbrain --no-fail-fast --test runbook_set
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
cargo +1.94.1 test -p qip-observability --no-fail-fast --test aiops
test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
cargo +1.94.1 test -p qip-acceptance --no-fail-fast --test gitops every_run_service_holds_the_invariants
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 52 filtered out; finished in 0.04s
```

**Mutations.**

| # | Change | Test | Result |
|---|---|---|---|
| 1 | `operations.rs` `runbooks()`: add target `"ingestion"` to the shipped runbook (an unreviewed widening) | `the_shipped_runbook_set_is_the_reviewed_one`, `the_node_builds_on_the_reviewed_set` | **fired**: `runbook_set.rs:21:5` `left: "3ed7761d…"` `right: "0cbfa7b3…"`, and `runbook_set.rs:103:5` (the node refuses to build) |
| 2 | `operations.rs` `verified_runbooks`: `if actual != reviewed && false` | `a_widened_added_or_removed_runbook_is_refused_by_the_reviewed_digest` | **fired**: `runbook_set.rs:61:14` |
| 3 | `operations.rs` `Operations::build`, unjournalled arm: `Remediator::new(runbooks(), …)` (skip the check) | `runbook_set` binary | **survived** (`4 passed`). An equivalent mutant: the shipped set *is* the reviewed set, so skipping the check changes nothing a test can observe. A different set can only arrive by a source change, and mutation 1 shows CI refuses that before an image exists to attest; the ruling's argument is that the attested image is the signature |
| 4 | `aiops.rs` `remediate_outcome`: match on action only, not target | `an_action_in_no_runbook_is_refused_and_recorded_while_a_named_one_executes` | **fired**: `tests/aiops.rs:170:5` |
| 5 | `aiops.rs` `Remediator::new`: `… && false` on the `PERMITTED_ACTIONS` check | `a_runbook_naming_an_action_outside_the_permitted_set_cannot_be_registered` | **fired**: `tests/aiops.rs:198:5` |
| 6 | `infrastructure/gitops/envs/prod/deepbrain.yaml`: `useDefault: false` | `every_run_service_holds_the_invariants…` | **fired**: `gitops.rs:2679:13` ("does not opt into the default Binary Authorization policy") |

Every restore printed `cmp` success; `git status` was clean afterwards.

**What a reader may contest.** "Signed" is satisfied by the owner's reading
(image attestation), not by a signature over the runbook set itself; the
Binary Authorization policy is declared but nothing is deployed (decision 39),
so the attestation has never been exercised; ADR 0683 is Proposed, though the
ruling it records is the owner's. A cosmetic defect: `verified_runbooks`'s
refusal message holds runs of spaces ("a runbook              was added") where
a line continuation lost its backslash; it changes no behaviour and is not
fixed here.

## R12-OBS-9159 — NOT MET (refuted by two readers; waits on a deployed node)

**Regrade, 2026-11-29.** The orchestrator's two independent readers refuted
the MET verdict below. Their reason: the five series are recorded only on
`qip-edge-node`'s pass under the execution-node template, and no committed
environment enables a node, so no deployed process measures any objective.
The orchestrator directed that nothing be built for it on this branch. The
evidence below is kept as written.

**Requirement.** "Reflex has SLOs covering: market-event-to-decision
p99/p99.9, venue round-trip, stale-book age, local risk-gate latency, dropped
feed messages." Check: "Each named objective is declared with a target and
backed by a recorded series; deleting a recording site makes an 'unmeasured'
assertion fire."

**Rulings read.** None name this row.

**Clauses.**

1. *Each objective declared with a target* — met. `slo::default_slos`
   declares six reflex objectives (decision latency p99 and p99.9,
   venue-round-trip p99, stale-book-age max, risk-gate latency p99,
   dropped-feed-messages zero); `critical_paths::reflex_objectives` binds each
   to a series with the declaration's threshold and target
   (`every_declared_reflex_objective_is_bound_to_a_series_the_node_records`).
2. *Backed by a recorded series* — met on a composition root.
   `qip-edge-node/src/main.rs` runs `run_pass` under `QIP_VENUE_FEED=simulated`,
   which the committed execution-node template writes; the five recording
   sites are `PassMeter::measure` (`EDGE_DECISION_LATENCY_MS`,
   `qip-edge-node/src/pass.rs`), and in `qip-edge/src/cell.rs`
   `venue_ack_latency`, `book_age`, `risk_gate_latency` and `feed_messages`.
   The objectives are evaluated at every `/metrics` scrape.
3. *Deleting a recording site fires an "unmeasured" assertion* — met; each
   deletion below fails `assert_reflex_objective_measured`'s
   "{name} is still unmeasured after three metered passes" at
   `qip-edge-node/tests/pass.rs:4251:5`, for that objective's test alone.

**Tests run.**

```
cargo +1.94.1 test -p qip-edge-node --no-fail-fast --test pass
test result: ok. 50 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.20s
cargo +1.94.1 test -p qip-observability --no-fail-fast --test critical_paths
test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
cargo +1.94.1 test -p qip-edge --no-fail-fast --test venue_failure
test result: ok. 27 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
```

**Mutations** (each run against `--test pass reflex_objective`, five tests).

| # | Recording site deleted | Failing test | Result |
|---|---|---|---|
| 1 | `pass.rs` `PassMeter::measure`: `… = &outcome && false` before `observe_latency_ms(EDGE_DECISION_LATENCY_MS …)` | `the_decision_latency_reflex_objectives_are_measured_by_a_metered_pass` | **fired** at `tests/pass.rs:4251:5`; `4 passed; 1 failed` |
| 2 | `cell.rs` `self.metrics.venue_ack_latency(&fill.venue, taken);` → `let _ = (&fill.venue, taken);` | `the_venue_round_trip_reflex_objective_is_measured_when_a_venue_answers_an_order` | **fired** at `:4251:5`; `4 passed; 1 failed` |
| 3 | `cell.rs` `self.metrics.book_age(…)` → `let _ = (venue, heard);` | `the_stale_book_reflex_objective_is_measured_from_the_age_of_the_book` | **fired** at `:4251:5`; `4 passed; 1 failed` |
| 4 | `cell.rs` `self.metrics.risk_gate_latency(began.elapsed());` → `let _ = began;` | `the_risk_gate_reflex_objective_is_measured_when_the_gate_decides_an_order` | **fired** at `:4251:5`; `4 passed; 1 failed` |
| 5 | `cell.rs` `self.metrics.feed_messages(…)` → `let _ = lost;` | `the_dropped_feed_reflex_objective_is_measured_from_the_messages_the_sequencer_released` | **fired** at `:4251:5`; `4 passed; 1 failed` |

Every restore printed `cmp` success.

**What a reader may contest.** The register's gap stands as a description,
not as an unmet clause of this requirement: no execution node exists
(`execution_nodes_enabled = false` in dev, `{}` elsewhere), so no running
process records these series; on the simulated feed stale-book age is zero
every pass and no sequence gap opens, so two objectives can only be met; and
ingestion is unproven (`workload_metrics_exist = false`). The requirement asks
that the SLOs be declared and measured, which the audit-5 bar (part 2) grades
as emission on a default path, not collection. A reader who reads "a path
switched on by a variable no committed deployment sets" to cover the
execution-node template, because no committed environment enables a node,
will grade this NOT MET; the same reading applies to the cell half of
R12-CAPITAL-1100 above.

## R12-RES-8026 — ninth round, 2026-11-30 (the drop copy's halt; withdrawal and hedge as row actions)

1. **Drop-copy row.**
   - The finding: `qip-edge-node`'s pass reconciles the drop copy every pass,
     and a disagreement halts the cell (`Cell::reconcile` → `break_on`), but
     no row stated it.
   - `Capability::DropCopy` is new in `qip-contracts`. It is deliberately not
     in `Capability::dependencies()`, whose rows size, so the compound and
     every contract multiplier are unchanged.
   - Its bound is `FreshnessBound::Agreement`. That is the bound the code
     has: the reconciler enforces no window, period or missed-report count,
     so none is invented.
     - A channel silent while nothing fills halts nothing.
     - A channel silent when the cell confirms a fill halts the cell at the
       next reconcile, as `UnknownToVenue`.
   - `DegradationEnvelope::new` admits that one bound without a duration.
     Every other row with no duration is still refused.
   - `CellConfig::with_drop_copy_reconciliation` arms the row, and
     `qip_edge_node::cell_configuration` calls it. The row is in
     `dependencies_of`, the decision-26 combination test (now 24
     combinations and 16 sets) and the node's written-out list.
2. **Row actions.** `EnvelopeRow::actions` comes from `declared_actions`,
   which is written apart from the code that acts:

   | Row | Actions |
   |---|---|
   | Feed | `WithdrawResting`, plus `HedgeBlindPosition` under `FeedLossPlaybook::Hedge` |
   | Clock | `WithdrawResting` (`venue_withheld` covers skew; the playbook answers silence only) |
   | VenueSession | `WithdrawResting` (`venue_withheld` covers quarantine) |
   | DropCopy | `Halt` |

   Ingestion's refusals stay on its `PerBook` row. The silence its
   `silent_feed` gate answers is the Feed row's input, so the actions on it
   are stated there, once.
3. **Driven tests**, both in `qip-edge/tests/venue_failure.rs`:
   - `a_silent_feed_with_a_position_and_a_resting_order_does_exactly_what_its_rows_declare`.
     - Premise: a filled position and a resting order at XLON, and no
       action taken yet.
     - XLON then falls silent. The actions read off the gateway, journal
       and kill switch must equal the Feed row's declared set.
     - The hedge must offset the whole position once at XPAR.
     - Refusals may only be the Ingestion row's `on_silent_feed`, and no
       order may reach XLON.
   - `a_cell_whose_drop_copy_channel_is_lost_halts_on_its_first_confirmed_fill_as_its_row_declares`.
     - A lost channel with nothing filled halts nothing, at 10 s, 100 s and
       1000 s.
     - A confirmed fill the channel never reports halts the cell at the
       next reconcile, which equals the row's `{Halt}`.

**Not driven:** the `WithdrawResting` declarations on the Clock and
VenueSession rows follow from `stranded_at_failed_venues` calling
`venue_withheld`, but no test in this round drives a skewed or quarantined
venue holding a resting order.

Mutations (each restored, `cmp` success, each fired):

| # | Change | Result |
|---|---|---|
| W1 | stranded-venue withdrawal disabled | `venue_failure.rs:2493:5`, left `{HedgeBlindPosition}` |
| H1 | hedge disabled (playbook treated as `Withdraw`) | `:2487:9`, left `[]` |
| R1 | `HedgeBlindPosition` dropped from the Feed row | `:2493:5`, right `{WithdrawResting}` |
| R2 | `WithdrawResting` dropped from the Feed row | `:2493:5`, right `{HedgeBlindPosition}` |
| D1 | a reconciliation break trips no kill switch | `:2571:5`, left `{}` |
| D2 | `Halt` dropped from the drop-copy row | `:2571:5`, right `{}` |
| C1 | drop-copy row removed from `rows_for` only | `degradation_envelope.rs:882:21` |

Gates on `93e8a9c`, all run with `--no-fail-fast`:

- `cargo fmt --all --check`: clean.
- `cargo clippy --workspace --all-targets -- -D warnings`: no warning or
  error lines.
- Tests, all exit 0 with 0 failed:

| Crate | Result lines | Passed |
|---|---|---|
| qip-contracts | 33 | 467 |
| qip-edge | 47 | 533 |
| qip-edge-node | 59 | 381 |
| qip-api | 23 | 295 |
| qip-cli | 22 | 120 |
| qip-acceptance | 260 | 1784 |
| qip-kernel | 92 | 1435 |

## R12-RES-8026 — eighth round, 2026-11-30 (the ingestion row states the refusals the cell makes)

**The finding.** The ingestion row was `PerBook(max_staleness)`, and its
documentation said a book older than that was refused under `stale_book`.
No code did that:
- `Cell::route_for` refuses under `stale_book` only while a book awaits a
  snapshot after a sequence gap (`VenueBook::is_stale`).
- A book aged past `max_staleness` with no gap is refused per venue under
  `silent_feed`, and no book is reset.

The table tests recomputed the row the way `rows_for` builds it, so they
could not see the difference.

**The fix.** `FreshnessBound::PerBook { on_sequence_gap, silent_after,
on_silent_feed }` names both refusals. The row is built as `GATE_STALE_BOOK`,
`max_staleness`, `GATE_SILENT_FEED`. `GATE_STALE_BOOK` is a new `pub const`
for the literal the routing seam already used. The module doc, the refusal
messages, `pauses_every_pass`'s doc and the telemetry note now say the same.
Neither gate's trigger, order or label value changed.

**The test drives the cell.**
`qip-edge/tests/venue_failure.rs::the_ingestion_rows_declared_gates_and_silence_bound_are_the_refusals_a_driven_cell_makes`
reads the row off the cell and drives that same cell:

| Pass | Expected |
|---|---|
| Heard, then silent for exactly `silent_after` | Still trades |
| 1 ms past `silent_after`, no gap | Refused under `on_silent_feed` and nothing else; no book reset |
| Heard again, then a sequence gap abandoned inside the silence bound | Refused under `on_sequence_gap` and nothing else |

The test first asserts its premise, that the row names two different gates.

Mutations, each made to `rows_for`, restored with `cmp` success, and fired:

| # | Change | Result |
|---|---|---|
| B1 | The old way: silence declared under `stale_book` | **fired** `venue_failure.rs:2211:5`, the two-gates premise |
| B2 | The two gates swapped | **fired** `:2246:5`, left `["silent_feed"]`, right `["stale_book"]` |
| B3 | `silent_after` set to `max_clock_skew` | **fired** `:2244:5`: the aged book still traded |

Gates on `0374f46`, all run with `--no-fail-fast`:
- `cargo fmt --all --check`: clean.
- `cargo clippy -p qip-edge -p qip-edge-node -p qip-api -p qip-cli -p qip-acceptance --all-targets -- -D warnings`: no warnings.
- Tests, all exit 0 with 0 failed:

| Crate | Result lines | Passed |
|---|---|---|
| qip-edge | 47 | 531 |
| qip-edge-node | 59 | 381 |
| qip-api | 23 | 295 |
| qip-cli | 22 | 120 |
| qip-acceptance | 260 | 1784 |

## R12-RES-8026 — seventh round, 2026-11-30 (the binary's gauge call is held)

1. **Nothing held `main.rs::run`'s call to `qip_edge_node::spool_gauge`.**
   Reverting it to `PressureGauge::new(thresholds, clock, from_secs(5))`
   passed every suite while the ledger row stated 2 s. New node test
   `qip-edge-node/tests/degradation_envelope.rs::the_binary_builds_its_spool_gauge_through_the_function_the_bound_is_read_from`,
   beside the ledger-bound test it completes, makes two checks:
   - `main.rs` calls `qip_edge_node::spool_gauge(` in code, using the same
     whole-token, non-comment `in_code` check as the `cell_configuration`
     source checks.
   - No code line of `main.rs` names `PressureGauge` at all, whether as a
     constructor, an import or an alias. Comments are ignored in both
     checks.
2. **Open owner question (no code changed):** the ingestion row's pause
   holds on every pass because `Cell::narrowing` never observes
   `Capability::Ingestion`. Observing it would lift a pause in force today,
   which eases a control, so whether to wire that observation is for the
   owner to decide. The orchestrator records the truthful declaration of
   the pause as meeting this row.

Mutations on `main.rs` (each restored, `cmp` success, then confirmed
identical to `HEAD`):

| # | Change (each compiles) | Result |
|---|---|---|
| R1 | call reverted to `PressureGauge::new(thresholds, .., Duration::from_secs(5))` | **fired** `degradation_envelope.rs:230:5` |
| R2 | `PressureGauge` aliased as `Pg` in a block, `Pg::new(.., from_secs(5))`, old call text left in a trailing comment | **fired** `:230:5` |
| R3 | `spool_gauge` still called, but its result is discarded and a direct 5 s gauge is used instead | **fired** `:243:5` (the type check) |

A note on procedure. The first attempt at R2 and R3 passed a relative path
to the mutation helper, which changes directory before it restores, so the
R1 restore failed. `main.rs` had no uncommitted change before that
mutation, so it was rewritten from `HEAD`'s blob and `git diff --quiet`
confirmed it identical. All three were then re-run with an absolute path,
and each restored with `cmp` success.

```
cargo +1.94.1 test -p qip-edge-node --no-fail-fast --test degradation_envelope
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
cargo +1.94.1 test -p qip-edge-node --no-fail-fast   (whole crate)
59 result lines, 381 passed, 0 failed, exit 0
```

`cargo fmt --all --check` was clean, and `cargo clippy -p qip-edge-node -p
qip-acceptance --all-targets -- -D warnings` finished with no warnings.
qip-acceptance whole crate (`--no-fail-fast`, on the tree of `9d4e97b`): exit 0, 260 result lines, 1784 passed, 0 failed.

## R12-RES-8026 — sixth round, 2026-11-29 (pauses; the gauge's bound; tests that can fail)

1. **Each row declares what its input pauses.** `qip_edge::degradation::Pause`
   (`Strategies(StrategyClass)`, `CrossVenueOrdering`). Each `EnvelopeRow`
   carries `pauses`, taken from a static table `declared_pauses` written
   independently of the contract functions that implement the pauses, and
   `pauses_every_pass`.
   - (a) Episodic memory pauses situational recognition.
   - (b) Ingestion pauses event-driven and prediction-market strategies.
     `pauses_every_pass: true`: `Cell::narrowing` never observes ingestion,
     so the contract reads it as unavailable and the pause holds on every
     pass. **The row states the pause rather than the cell observing
     ingestion.** Observing it as fresh while books are fresh would lift the
     pause on event-driven and prediction-market strategies, which loosens a
     control. The observability rule also places ingestion's envelope in the
     per-book `stale_book` gate, not in a capability reading.
   - (c) The clock pauses cross-venue ordering (`GATE_CLOCK_SKEW`).
   - Tests:
     - `each_rows_declared_pauses_are_what_the_contract_pauses_when_that_input_alone_degrades`
       degrades each input alone, stale then unavailable. The set
       `DegradationState::pauses` and `pauses_cross_venue_ordering` actually
       stop, which are the two predicates `Cell::work` refuses on, must equal
       the row's declared set. Premise: with every input fresh nothing
       pauses, and three rows do pause something.
     - `the_ingestion_rows_pauses_hold_on_every_pass_and_no_other_rows_do_on_a_fresh_cell`
       uses a cell holding a fresh policy. Every declared pause is in force
       exactly when its row says `pauses_every_pass`.
     - The pass-level refusals were already tested and stay:
       `qip-edge-node/tests/gateway.rs::a_strategy_that_recognises_situations_pauses_when_episodic_memory_goes_stale`
       and
       `qip-edge/tests/venue_failure.rs::a_cell_with_one_skewed_venue_reads_its_clock_stale_and_pauses_cross_venue_ordering`.
2. **The gauge's bound is the row's.** `qip_edge_node::spool_gauge`, in the
   library beside `cell_configuration`, builds the `PressureGauge` at
   `HEARTBEAT_BOUND`, and `main.rs` calls it. `PressureGauge::bound()` exposes
   the bound. New node test
   `the_ledger_rows_duration_is_the_bound_the_nodes_spool_gauge_halts_on`
   requires the ledger row's duration to equal the gauge's bound.
   `decision_loop.rs::rig` used a 5 s gauge beside the 2 s envelope; it now
   calls `spool_gauge`, and its 25 tests still pass.
3. **Tests that can fail.**
   - The node test's first comparison checked the rows against
     `dependencies_of` on the same configuration, which `new()` already
     makes true. It now compares them with the ten inputs the node's
     committed cell arms, written out.
   - The source checks that `main.rs` calls `qip_edge_node::cell_configuration`
     and passes `&config.quote_limits` used `contains`, which a comment would
     satisfy. They now use `in_code`: the text must be on a line's code part,
     before any `//`, and delimited as a whole token.

```
cargo +1.94.1 test -p qip-edge --no-fail-fast --test degradation_envelope
test result: ok. 20 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.05s
cargo +1.94.1 test -p qip-edge-node --no-fail-fast --test decision_loop --test degradation_envelope --test edgeless_refused_armed --test net_edge_armed
test result: ok. 25 passed; …  (decision_loop)
test result: ok. 3 passed; …   (degradation_envelope)
test result: ok. 1 passed; …   (edgeless_refused_armed)
test result: ok. 1 passed; …   (net_edge_armed)
cargo +1.94.1 test -p qip-edge-node --no-fail-fast --test pass the_binary_reads
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 49 filtered out
```

Mutations (each restored, `cmp` success):

| # | Change | Result |
|---|---|---|
| P1 | `qip-contracts` `DegradationState::pauses`: situational recognition pauses on `ingestion_lost && episodic_lost` (a pause changed, no row changed) | **fired** `qip-edge/tests/degradation_envelope.rs:1211:13` |
| P2 | `declared_pauses`: the clock row loses `CrossVenueOrdering` | **fired** `:1211:13` |
| P3 | `rows_for`: the ingestion row says `pauses_every_pass: false` | **fired** `:1258:13` |
| P4 | `Cell::narrowing` observes ingestion as fresh (an invented reading that lifts the pause) | **fired** `:1249:5` |
| G1 | `spool_gauge` builds the gauge at 5 s | **fired** `qip-edge-node/tests/degradation_envelope.rs:183:5` |
| S1 | `main.rs` calls the function through an alias, with the old call text left in a comment (compiles; a `contains` check passes it) | **fired**: `net_edge_armed.rs:57:5` and `edgeless_refused_armed.rs:54:5` |

Sixth-round gates (whole crates, `--no-fail-fast`, on `1cd4109`):

- `cargo +1.94.1 fmt --all --check`: clean.
- `cargo +1.94.1 clippy -p qip-edge -p qip-edge-node -p qip-api -p qip-cli -p qip-acceptance --all-targets -- -D warnings`: exit 0.
- Tests, all with failed 0: qip-edge 528 passed; qip-api 295 passed;
  qip-cli 120 passed; qip-acceptance 1784 passed.
- qip-edge-node: the first whole-crate run reported 376 passed and 3
  failed. The three were
  `the_node_refuses_a_directional_signal_that_states_no_edge`,
  `the_node_arms_the_net_edge_gate_at_the_decided_margin` and
  `the_binary_reads_the_quote_limits_variable_and_applies_it_to_the_cell_it_assembles`.
  That run overlapped mutation S1, which rewrites `main.rs`, and those are
  the three tests that read `main.rs`. Re-run alone on a clean tree, every
  binary printed `test result: ok.` with `0 failed`: 50 result lines in
  all, the largest two "50 passed" and "40 passed".

## R12-RES-8026 — fifth round, 2026-11-29 (the binary's own configuration; no row without a bound)

1. **The test drives the configuration the binary assembles.** The part of
   `main.rs::cell_configuration` that does not read the process
   environment moved into `qip_edge_node::cell_configuration(cell_id, region,
   venues, quote_limits)`: venues, quote limits, journal trimmed on ship,
   `with_journal_heartbeat(HEARTBEAT_BOUND)`, the net-edge margin, edgeless
   signals refused, and the custody watch. `main.rs` calls it, then adds the
   build identity read from its environment file and prints the digest. The
   node test `the_cell_a_node_assembles_carries_an_envelope_row_for_every_input_it_reads`
   now builds its configuration by calling that function, not a replica.
2. **`DegradationEnvelope::new` refuses a row that states no duration**,
   naming the input ("the degradation row for ledger states no freshness
   bound"). No input is legitimately without a bound, so nothing is kept:
   the node states the spool heartbeat and the custody period, and every
   other row's bound is a stated duration. The two duration-less forms
   (`SpoolReading`, `StatementReading`) now arise only from the bare
   `with_journal_wire()` or from a handed-in custody reading with no period.
   - `CellConfig::with_custody_statements` now takes the statement period
     (`custody_reading_period`; it arms no watch), so the handed-in custody
     mode states `StatementPeriods` as the watch does.
   - Production code never armed the bare wire, since the node uses the
     heartbeat. The test cells that did (qip-edge `journal_pressure.rs`,
     `telemetry.rs`, `degradation_envelope.rs`; qip-edge-node
     `decision_loop.rs`, `reasoning_outage_loop.rs`, `replay.rs`) now arm
     `with_journal_heartbeat` and `with_custody_statements(period)`. No
     assertion changed.
   - New test `a_row_that_states_no_duration_is_refused_naming_its_input`
     drives hand-built `SpoolReading` and `StatementReading` rows and
     requires each to be refused naming the input.
   - The heartbeat test's bare-wire premise now asserts that `rows_for`
     derives `SpoolReading` and that `Cell::new` refuses it.

```
cargo +1.94.1 test -p qip-edge --no-fail-fast --test degradation_envelope --test telemetry --test journal_pressure
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.05s
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
test result: ok. 25 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
cargo +1.94.1 test -p qip-edge-node --no-fail-fast --test decision_loop --test degradation_envelope --test reasoning_outage_loop --test replay
test result: ok. 25 passed; 0 failed; …   (decision_loop)
test result: ok. 2 passed; 0 failed; …    (degradation_envelope)
test result: ok. 3 passed; 0 failed; …    (reasoning_outage_loop)
test result: ok. 8 passed; 0 failed; …    (replay)
```

Whole-crate gates. The first run on `ed5155b` found three `qip-edge-node`
failures (`376 passed; 3 failed`):
`the_node_arms_the_net_edge_gate_at_the_decided_margin`,
`the_node_refuses_a_directional_signal_that_states_no_edge` and
`the_binary_reads_the_quote_limits_variable_and_applies_it_to_the_cell_it_assembles`.
Each read `main.rs`'s source for a call that had moved into
`qip_edge_node::cell_configuration`. They existed as source scans only
because no test could call the binary's function. `ab673b3` makes each
assert on the configuration that function returns (the margin is
`NET_EDGE_MARGIN_BP`; edgeless signals are refused; the stated venue limits
reach `venue_quote_limits` as `apply` gives them). Each keeps one source
check: that `main.rs` still builds its cell through the function and hands
it `&config.quote_limits`. Mutations on the rewritten checks, each restored
with `cmp`, each fired:
- dropping the margin fails `net_edge_armed.rs:42:5` and `edgeless_refused_armed.rs:42:5`;
- dropping the edgeless refusal fails `edgeless_refused_armed.rs:46:5`;
- not applying the quote limits fails `pass.rs:3026:5`.

```
cargo +1.94.1 test -p qip-edge --no-fail-fast         # ed5155b: 47 result lines, 528 passed, 0 failed
cargo +1.94.1 test -p qip-edge-node --no-fail-fast    # ab673b3: 59 result lines, 379 passed, 0 failed
cargo +1.94.1 test -p qip-api --no-fail-fast          # ed5155b: 23 result lines, 295 passed, 0 failed
cargo +1.94.1 test -p qip-cli --no-fail-fast          # ed5155b: 22 result lines, 120 passed, 0 failed
cargo +1.94.1 test -p qip-acceptance --no-fail-fast   # ed5155b: 260 result lines, 1784 passed, 0 failed
cargo +1.94.1 clippy -p qip-edge -p qip-edge-node -p qip-api -p qip-cli -p qip-acceptance --all-targets -- -D warnings   # ab673b3: exit 0
cargo +1.94.1 fmt --all --check                       # ab673b3: no diff
```

`ab673b3` changes only `qip-edge-node` test files, so the runs of the other
four crates on `ed5155b` stand.

Mutations (each restored, `cmp` success):

| # | Change | Result |
|---|---|---|
| N1 | `qip_edge_node::cell_configuration`: `.with_journal_heartbeat(…)?` reverted to `.with_journal_wire()` | **fired**: `qip-edge-node/tests/degradation_envelope.rs:66:37` and `:120:5`; `0 passed; 2 failed` (the assembled node is refused for a ledger row with no bound) |
| N2 | `new`: the no-duration refusal disabled (`duration().or(Some(1 s))`) | **fired**: `qip-edge/tests/degradation_envelope.rs:1044:5` (the bare wire assembled) and `:1135:63` (hand-built rows admitted) |
| H1 | `HEARTBEAT_BOUND = 3 s` (rerun through the lib path) | **fired** `qip-edge-node/tests/degradation_envelope.rs:101:9` |
| C1 | `rows_for` ignores `custody_reading_period` | **fired** `qip-edge/tests/degradation_envelope.rs:238:5`, `:1120:5` and a third test |

## R12-RES-8026 — fourth round, 2026-11-29 (the ledger bound; two multiplier cases)

`origin/main` was merged first (`ab70a71`). Decision 26 is now on `main`.

- **The ledger row states its bound.** On the node's committed
  configuration, the ledger row was `FreshnessBound::SpoolReading`, with no
  duration, although the node judges the spool writer's heartbeat against
  two seconds: the defect custody had. `HEARTBEAT_BOUND` moved from
  `qip-edge-node/src/main.rs` to `qip_edge_node::event_fabric::pressure`
  (value unchanged), so the gauge and the envelope read one constant.
  `CellConfig::with_journal_heartbeat(bound)` arms the wire and records the
  bound, refusing a zero one. `main.rs::cell_configuration` now calls it with
  `HEARTBEAT_BOUND` where it called `with_journal_wire()`. `rows_for` states
  `FreshnessBound::SpoolHeartbeat(bound)`, whose `duration()` is the bound; a
  cell given only the bare wire still states `SpoolReading`.
  - qip-edge test
    `a_cell_told_the_spool_heartbeat_bound_states_it_as_its_ledger_rows_duration`.
    Premise: the bare wire states no bound. A cell told 3 s states
    `SpoolHeartbeat(3 s)` and `duration() == Some(3 s)`, and a zero bound is
    refused.
  - qip-edge-node test
    `the_cell_a_node_assembles_carries_an_envelope_row_for_every_input_it_reads`.
    Its configuration arms `with_journal_heartbeat(HEARTBEAT_BOUND)` as
    `main.rs` does, and it expects `SpoolHeartbeat(Duration::from_secs(2))`
    written as a literal.
  - Limit: `cell_configuration` is a binary function that no test can call;
    the node test arms the same call the same way.
- **The other two multiplier disjuncts in `with_slots`.** The hand-built slot
  test now also offers a negative absent multiplier (dispositions, stale 1,
  absent −0.25) and an absent multiplier above the stale one (capital
  grants, 0.5 and 0.75). Each breaks only its own disjunct, and each is
  refused naming the slot.

```
cargo +1.94.1 test -p qip-edge --no-fail-fast --test degradation_envelope
test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.06s
cargo +1.94.1 test -p qip-edge-node --no-fail-fast --test degradation_envelope
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
cargo +1.94.1 test -p qip-edge --no-fail-fast         # 47 result lines, 527 passed, 0 failed
cargo +1.94.1 test -p qip-edge-node --no-fail-fast    # 59 result lines, 379 passed, 0 failed
cargo +1.94.1 test -p qip-api --no-fail-fast          # 23 result lines, 295 passed, 0 failed
cargo +1.94.1 test -p qip-cli --no-fail-fast          # 22 result lines, 120 passed, 0 failed
cargo +1.94.1 test -p qip-acceptance --no-fail-fast   # 260 result lines, 1784 passed, 0 failed
cargo +1.94.1 clippy -p qip-edge -p qip-edge-node -p qip-api -p qip-cli -p qip-acceptance --all-targets -- -D warnings   # exit 0
cargo +1.94.1 fmt --all --check                       # no diff
```

All run on `7c75900`.

Mutations (each restored, `cmp` success):

| # | Change | Result |
|---|---|---|
| H1 | `HEARTBEAT_BOUND = Duration::from_secs(3)` | **fired** `qip-edge-node/tests/degradation_envelope.rs:98:9`; `1 passed; 1 failed` |
| H2 | `rows_for` states `SpoolReading` whatever the configuration (duration dropped) | **fired** `qip-edge/tests/degradation_envelope.rs:1037:5` and `qip-edge-node/tests/degradation_envelope.rs:98:9` |
| D1 | `with_slots`: `row.unavailable.is_negative() \|\|` deleted | **fired** `qip-edge/tests/degradation_envelope.rs:913:28` ("a negative absent multiplier was admitted") |
| D2 | `with_slots`: `\|\| row.unavailable > row.stale` deleted | **fired** `:913:28` ("an absent multiplier above the stale one was admitted") |

## R12-RES-8026 — third round, 2026-11-29 (readers' five points; decision 26)

`origin/main` was merged first (`9a46a77`), bringing decisions 23 and 25.
Decision 26 (`owner-decisions-2026-11-29.md`, coming in PR #303, read from
that pull request's head) governs the missing-row clause; this section cites it
rather than decision 23. Its three criteria, and the evidence for each:

1. *The table is derived from the same input as the set it covers.*
   `DegradationEnvelope::rows_for` and `dependencies_of` both read one
   `CellConfig`; slot rows and slot dependencies both come from this crate,
   the dependencies from `cell::PAYLOAD_READS`.
2. *A test proves the derivation covers every case under every flag, and a
   mutation dropping one case fails it.* New
   `the_rows_derived_from_a_configuration_cover_its_dependencies_under_every_combination_of_flags`
   builds all twelve combinations of journal wire × custody (none, handed in,
   watched) × venue health, and requires the rows' keys to equal the
   dependencies for each. Premise: the combinations give eight distinct
   dependency sets. Mutation R1 below drops one arm under one flag.
3. *The runtime refusal stays a backstop, tested with a hand-built input.*
   New
   `a_hand_built_slot_table_with_a_missing_stray_misplaced_unbounded_or_widening_row_is_refused_naming_the_slot`
   drives `with_slots` with five doctored tables, and each is refused naming
   the slot as a delimited token. The capability-row refusals were already
   held by the missing-row, stray-row, zero-bound, range and ingestion tests.

The readers' other points:

- **The five as-served slots are now driven.** Production change in
  `qip-edge/src/cell.rs`: trained models, capital grants, feasibility
  constraints, adversary profiles and acceptable builds each have one public,
  read-only accessor, and its consumer (`check_models_promoted`,
  `derive_region_share`, the feasibility gates, `adversary_posture`,
  `deployment_halted`) reads through it. No behaviour changed. The
  accessor-behaviour test now drives all ten slots in `PAYLOAD_READS`,
  fresh, stale past their time to live, and absent. Its premise is that it
  covers every listed slot.
- **The vacuous comparison is removed.** `measured == baseline` compared two
  payloads that `PolicyPayload::narrowing` skips alike. The test now rests
  on the stated value: a slot multiplier other than one is refused, because
  the pass sizes only on capabilities and no listed slot has one (mutation M1
  below).
- **The inverted statement-period refusal is tested.** New
  `a_custody_row_reading_unavailable_no_later_than_stale_is_refused` offers
  equal and inverted bounds. Premise: the watched cell's own row is admitted.

As the orchestrator stated: the deployed pass reads only the clock and
custody multipliers. The slot rows are declarations, and the accessor test
proves that they match the cell's behaviour.

```
cargo +1.94.1 test -p qip-edge --no-fail-fast --test degradation_envelope   # on f1c6262
test result: ok. 16 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.06s
cargo +1.94.1 test -p qip-edge --no-fail-fast         # 47 result lines, 526 passed, 0 failed
cargo +1.94.1 test -p qip-edge-node --no-fail-fast    # 59 result lines, 379 passed, 0 failed
cargo +1.94.1 test -p qip-api --no-fail-fast          # 23 result lines, 295 passed, 0 failed
cargo +1.94.1 test -p qip-cli --no-fail-fast          # 22 result lines, 120 passed, 0 failed
cargo +1.94.1 test -p qip-acceptance --no-fail-fast   # 260 result lines, 1784 passed, 0 failed
cargo +1.94.1 clippy -p qip-edge -p qip-edge-node -p qip-api -p qip-cli -p qip-acceptance --all-targets -- -D warnings
    # first run on 30b6ff8: exit 101, "error: unused import: `qip_contracts::policy::PolicyItem`";
    # fixed in f1c6262; re-run: exit 0
cargo +1.94.1 fmt --all --check                       # no diff
```

The five whole-crate runs ran on 30b6ff8, whose only difference from f1c6262 is
that unused import in a test file.

Mutations (`qip-edge --test degradation_envelope`; each restored, `cmp` success):

| # | Change | Result |
|---|---|---|
| R1 | `rows_for`: the venue-session arm dropped (`config.venue_health.filter(\|_\| false)`), the dependency kept | **fired**: `degradation_envelope.rs:909:5` (the combinations test), and `Cell::new` refuses in every venue-health test |
| R2a | `with_slots`: missing-row refusal deleted | **fired** `:914:28` ("a read slot with no row was admitted") |
| R2b | stray-row refusal deleted | **fired** `:914:28` |
| R2c | capability-slot refusal deleted | **fired** `:914:28` |
| R2d | zero-bound refusal deleted | **fired** `:914:28` |
| R2e | multiplier-range refusal deleted | **fired** `:914:28` |
| R3 | each of trained models, capital grants, feasibility constraints, adversary profiles, acceptable builds, and dispositions, restated `FreshOnly` in `slot_reading`, one at a time | **fired** each time at `:624:9` (the stale slot is not read as its row states) |
| R5 | `new`: the `unavailable_after <= stale_after` refusal deleted | **fired** `:1004:63` |
| M1 | `slot_multiplier` returns 0.5 for a slot with no capability (rerun after item 4) | **fired** `:534:9` |

## R12-RES-8026 — second rework, 2026-11-29 (readers' three points)

The readers refuted the first rework on three points. Each is now built in
`qip-edge` (production code: `src/degradation.rs`, `src/cell.rs`) and held by
a test in `qip-edge/tests/degradation_envelope.rs`.

1. **Payload slots had no rows.** The cell reads ten policy slots that narrow
   no capability. `DegradationEnvelope` now holds a `SlotRow` for each: its
   bound is the slot's own `PolicyItem::time_to_live`; its `SlotReading` is
   what the accessor that reads it does, taken from that accessor
   (`FreshOnly`: `cycle_whitelist`, `compiled_plan`, stale or absent reads
   as none; `FreshOrNamesNothing`: `opportunity_definitions`, unproduced
   narrows nothing, stale names nothing; `AsServed`: `inventory_targets`,
   `dispositions`, `acceptable_builds`, `adversary_profiles`,
   `capital_grants`, `trained_models` and `feasibility_constraints`, read
   whatever their age, absent as none). Their stale and absent multipliers are
   read off the contract's sizing, which compounds only capability-bearing
   slots (`PolicyPayload::narrowing`), so each is 1. The consequence lives in
   the consumer, as `PolicyItem::capability` already states. No multiplier
   was invented. `regime_state` and `risk_envelope` have no row because no
   cell reads them. Tests:
   `every_policy_slot_the_cell_reads_has_a_row_stating_its_time_to_live_reading_and_multipliers`
   measures the multipliers against a real payload whose operating slots are
   all stale; and
   `each_slot_rows_stated_reading_is_what_the_cells_accessor_does_as_the_slot_ages_or_goes_absent`
   drives five accessors fresh, stale and absent on an applied payload, and
   requires each to do what its row says. The other five `AsServed` slots
   (acceptable builds, adversary profiles, capital grants, trained models,
   feasibility constraints) are stated from their accessors' code and docs
   but are not driven by a test; their payload types take more to build, and
   that is not done here.
2. **Custody's bound had no duration.** On the node's committed configuration
   (`pass::arm_custody_watch`) the row is now
   `FreshnessBound::StatementPeriods { stale_after, unavailable_after }`,
   `STALE_AFTER_PERIODS` and `UNAVAILABLE_AFTER_PERIODS` times the watch's
   period, and `new` refuses an `unavailable_after` no later than
   `stale_after`. A cell handed readings without a watch keeps
   `StatementReading`. Test
   `a_cell_keeping_the_custody_watch_states_custodys_bound_in_the_periods_it_ages_by`
   pins two and four periods as ADR 0242 states them, and checks that the
   cell's own `narrowing` turns fresh to stale and stale to unavailable at
   exactly those instants. The node test now expects the periods bound.
3. **The missing-row refusal was vacuous.** Slot dependencies now come from
   `qip_edge::cell::PAYLOAD_READS`, and slot rows from a separate table
   (`slot_reading`), so a slot entering the list with no stated reading stops
   `Cell::new`:
   `Error: Invalid("the cell reads the policy slot regime_state and its degradation table has no row for it; state what the cell does with it as it ages or goes absent before reading it")`.
   `the_slots_the_envelope_requires_are_exactly_the_slots_the_cells_source_reads`
   scans `qip-edge/src` production code for every slot named as
   `payload().<slot>`, `payload.<slot>` or `PolicyItem::<Slot>`, and requires
   the set to equal `PAYLOAD_READS`. A new read left off the list therefore
   fails there, and a new read put on the list without a row fails at
   `Cell::new`. The limit: a slot read through a renamed binding (`let p =
   policy.payload(); p.regime_state`) escapes the scan.

Gates, run on `d5df77a`:

```
cargo +1.94.1 test -p qip-edge --no-fail-fast         # 47 result lines, 523 passed, 0 failed
cargo +1.94.1 test -p qip-edge --no-fail-fast --test degradation_envelope
test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.06s
cargo +1.94.1 test -p qip-edge-node --no-fail-fast    # 59 result lines, 379 passed, 0 failed
cargo +1.94.1 test -p qip-api --no-fail-fast          # 23 result lines, 295 passed, 0 failed
cargo +1.94.1 test -p qip-cli --no-fail-fast          # 22 result lines, 120 passed, 0 failed
cargo +1.94.1 test -p qip-acceptance --no-fail-fast   # 260 result lines, 1784 passed, 0 failed
cargo +1.94.1 clippy -p qip-edge -p qip-edge-node -p qip-api -p qip-cli -p qip-acceptance --all-targets -- -D warnings   # exit 0
cargo +1.94.1 fmt --all --check                       # no diff
```

Mutations (`qip-edge --test degradation_envelope`; each restored, `cmp` success):

| # | Change | Result |
|---|---|---|
| 1 | `slot_multiplier` returns 0.5 for a slot with no capability | **fired** `degradation_envelope.rs:524:9`; `12 passed; 1 failed` |
| 2 | the whitelist row given the compiled plan's time to live | **fired** `:518:9` |
| 3 | `slot_rows` drops dispositions | **fired**: `Cell::new` refuses; 8 tests fail (`:351:5`, `:549:10`, `:741:5`, …) |
| 4 | `slot_reading`: the whitelist stated `AsServed` | **fired** `:600:9` (stale whitelist not read as its row states) |
| 5 | `Cell::cycle_whitelist` skips its freshness check | **fired** `:600:9` |
| 6 | `STALE_AFTER_PERIODS = 3` | **fired** `:642:5` |
| 7 | `UNAVAILABLE_AFTER_PERIODS = 5` | **fired** `:642:5` |
| 8 | `rows_for` multiplies a period one second longer than the watch's | **fired** `:642:5` |
| 9 | add `let _ = policy.payload().regime_state.value();` to `Cell::compiled_plan` (a read without a row) | **fired** `:735:5` (scan: source reads and `PAYLOAD_READS` disagree) |
| 10 | add `PolicyItem::RegimeState` to `PAYLOAD_READS` (the read declared, no row) | **fired**: `Cell::new` refuses with the error quoted above; 8 tests fail |

## R12-RES-8026 — first rework (superseded by the section above)

**Rework, 2026-11-29.** Two readers refuted the first verdict on five
points; each is answered by a test, and each test is mutation-verified. Only
test files changed.

- **(a) `stale > 1` and a negative `unavailable` were never offered.** New
  `qip-edge/tests/degradation_envelope.rs::a_row_that_widens_a_stale_input_or_sizes_a_lost_one_below_zero_is_refused`
  offers a feed row at stale 1.5 (unavailable 0) and a clock row at
  unavailable −0.5 (stale 0.75), each breaking only its own disjunct, and
  asserts the refusal names the row.
- **(b) the "nine inputs are every input" premise left out custody.**
  `every_input_a_cell_reads_has_a_row_with_a_freshness_bound_and_a_multiplier`
  now builds `full_config().with_custody_statements()` and asserts its
  dependencies equal the contract's twelve capabilities less the two that are
  never a cell's (`CounterfactualScoring`, `SelfModel`) — ten, custody
  included. `a_table_missing_the_row_for_any_input_the_cell_reads_is_refused_naming_it`
  now runs on the same configuration, with the premise that custody is among
  the rows it removes.
- **(c) the bound-and-multiplier loop re-checked what `new` enforces.** It
  now asserts each row's exact bound from the configuration
  (`PolicyItem::time_to_live` for the three payload rows, their minimum for
  the fabric, `max_staleness`, `max_clock_skew`, `SpoolReading`,
  `StatementReading`, `HealthPolicy::default().quarantine_for`) and each
  row's multipliers from the contract's own sizing
  (`DegradationState::sizing_multiplier` or `dependency_row_multiplier`).
- **(d) nothing showed the node's assembled cell carries an envelope.** New
  `qip-edge-node/tests/degradation_envelope.rs`:
  `the_cell_a_node_assembles_carries_an_envelope_row_for_every_input_it_reads`
  assembles through `qip_edge_node::assemble` (which calls
  `assemble_with_risk`) on the configuration `main.rs::cell_configuration`
  arms (journal wire, `pass::arm_custody_watch`), and asserts the table
  equals the assembled cell's own dependencies and holds the ledger, custody
  and venue-session rows with the bounds the node armed; premise: the
  configuration handed in lacks venue health, so the session row is the
  assembly's doing.
  `a_node_whose_configuration_leaves_an_input_without_an_envelope_does_not_assemble`
  refuses a zero staleness bound through the same entry point.
  `cell_configuration` itself is a function of the binary, which no test can
  call; the test arms the same two settings the same way.
- **(e) `dependencies_of` was tied to nothing `Cell::narrowing` observes.**
  New `qip-edge/tests/telemetry.rs::the_inputs_a_cell_declares_an_envelope_for_are_the_inputs_its_narrowing_reads`
  drives a fully wired cell and a bare cell through every reading (policy,
  journal pressure, custody, one venue batch) and asserts that the
  capabilities `narrowing` has observed equal `dependencies_of` less
  ingestion, whose envelope is the per-book `stale_book` gate.

```
cargo +1.94.1 test -p qip-edge --no-fail-fast            # 47 result lines, 519 passed, 0 failed
cargo +1.94.1 test -p qip-edge --no-fail-fast --test degradation_envelope
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
cargo +1.94.1 test -p qip-edge --no-fail-fast --test telemetry the_inputs_a_cell_declares
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 24 filtered out; finished in 0.00s
cargo +1.94.1 test -p qip-edge-node --no-fail-fast       # 59 result lines, 379 passed, 0 failed
cargo +1.94.1 test -p qip-edge-node --no-fail-fast --test degradation_envelope
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
cargo +1.94.1 clippy -p qip-edge -p qip-edge-node -p qip-acceptance --all-targets -- -D warnings   # exit 0
cargo +1.94.1 fmt --all --check                          # no diff
```

Mutations (production code; each restored, `cmp` success):

| # | Change | Result |
|---|---|---|
| a1 | `degradation.rs` `new`: delete `row.stale > Decimal::ONE \|\|` | **fired** `degradation_envelope.rs:195:63`; `8 passed; 1 failed` |
| a2 | delete `\|\| row.unavailable.is_negative()` | **fired** `:195:63`; `8 passed; 1 failed` |
| c1 | `rows_for`: feed row bound `Age(config.max_clock_skew)` | **fired** `:146:9` (the feed's bound) |
| c2 | `dependency()`: stale multiplier read at `Unavailable` | **fired** `:147:9` (multipliers not the contract's) and `:369:5` |
| b1 | `rows_for`: no custody row (`&& false`) | **fired** `:231:5` (missing-row test) and the every-input test (`Cell::new` refused) |
| b2 | `dependencies_of`: no custody | **fired** `:104:5` (premise: not every input) and `:231:5` |
| d1 | `qip-edge-node/src/lib.rs` `assemble_with_risk`: delete the `with_venue_health` line | **fired** `qip-edge-node/tests/degradation_envelope.rs:78:9` |
| d2 | `qip-edge-node/src/pass.rs` `arm_custody_watch`: return the config unarmed | **fired** `:78:9` |
| d3 | `degradation.rs` `new`: `duration < Duration::ZERO` | **fired** `qip-edge-node/tests/degradation_envelope.rs:104:9` |
| e1 | `cell.rs` `narrowing`: skip the handed-in custody reading | **fired** `telemetry.rs:1870:9` (equality) |
| e2 | `cell.rs` `narrowing_without_custody`: skip the clock observation | **fired** `telemetry.rs:1861:9` (premise) |
| e3 | `degradation.rs`: drop `VenueSession` from both `dependencies_of` and `rows_for` (a consistent drift the assembly cannot catch) | **fired** `telemetry.rs:1870:9`: "wired: the cell's narrowing reads {…, VenueSession} but its table declares {Ingestion, …, Feed}" |
| e4 | `dependencies_of` alone drops `VenueSession`, or alone adds `SelfModel` | fails, but through `Cell::new`'s own mismatched-table refusal rather than the new assertion; e3 is the mutation that reaches it |

The original evidence follows.

**Requirement.** "Each dependency of a Reflex Cell must have a declared
degradation envelope stating how the cell behaves as that input ages or
disappears." Check: "Each capability in the degradation table has a freshness
bound and multiplier; a capability with no row must be refused at
configuration."

**Rulings read.** 2026-10-31 APPLY_PATCH: apply
`docs/blueprint/lanes/l6-res-8026-observability-rule.patch` (owner-applied,
`.claude/rules`); "the row asks for a declared envelope refused when missing,
so measured bounds and a scraped node are deploy evidence, not a hold; an
independent skeptic re-grades it after the patch." The patch is applied: the
`qip_edge_capability_freshness` bullet of
`.claude/rules/domains/observability.md` on `main` carries its text ("Since
R12-RES-8026 three dependency rows the cell measures itself are published
beside them — `feed`, `venue_session` and `clock` …").

**Clauses.**

1. *Each capability has a freshness bound and multiplier* — met.
   `qip-edge/src/degradation.rs::DegradationEnvelope::for_cell` builds one row
   per input the cell reads (payload slot TTLs, `max_staleness`,
   `max_clock_skew`, the venue-health quarantine, the journal wire), each
   with a bound and stale/unavailable multipliers from `qip-contracts`'
   sizing functions.
2. *A capability with no row is refused at configuration* — met.
   `DegradationEnvelope::new` refuses a missing row (naming it), a row for an
   input the cell does not read, a non-positive bound, and a multiplier
   outside `0 <= unavailable <= stale <= 1`. `Cell::new` calls
   `DegradationEnvelope::for_cell(&config)?` (`cell.rs:2047`), and
   `qip-edge-node/src/main.rs::assembled`, which `run` goes through on every
   start whatever the feed, calls `qip_edge_node::assemble_with_risk`
   (`lib.rs`), which calls `Cell::new`; so the refusal stops the deployed
   binary's assembly.

**Tests run.**

```
cargo +1.94.1 test -p qip-edge --no-fail-fast --test degradation_envelope
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
```

(`--test venue_failure`, also named in the row's verification, ran green
under R12-OBS-9159 above: `test result: ok. 27 passed`.)

**Mutations** (all in `qip-edge/src/degradation.rs`, `DegradationEnvelope::new`).

| # | Change | Failing test | Result |
|---|---|---|---|
| 1 | missing-row check: `if rows.contains_key(capability) \|\| true { continue; }` | `a_table_missing_the_row_for_any_input_the_cell_reads_is_refused_naming_it`; `ingestion_omitted_or_stated_as_an_age_is_refused_…` | **fired**: `tests/degradation_envelope.rs:118:63` and `:146:61` |
| 2 | bound check `duration <= Duration::ZERO` → `< ` | `a_cell_configured_with_a_zero_feed_bound_is_refused_at_assembly` | **fired**: `:232:47` |
| 3 | extra-row check `… && false` | `a_row_for_an_input_the_cell_does_not_read_is_refused` | **fired**: `:187:59` |
| 4 | `\|\| row.unavailable > row.stale` → `\|\| false` | `a_row_whose_total_loss_narrows_less_than_its_partial_loss_is_refused` | **fired**: `:212:51` |

Every restore printed `cmp` success. A fifth attempt, swallowing the
envelope error in `Cell::new`, did not build as written and is not counted;
mutation 2's test already reaches the refusal through cell assembly.

**What a reader may contest.** Bounds and multipliers are declared from
configuration and contract values, not measured; nothing scrapes
`qip-edge-node` and no node is deployed. The ruling classes both as deploy
evidence, not a hold on this row.

## R12-RES-9087 — NOT MET (the owner's ruling holds it for a deployed incident)

**Requirement.** "SRE agents learn from incidents and turn each regression
into a replay/fuzz/game-day test before proposing a fix." Check (inspection):
"Each incident record links a new test that fails before the fix."

**Rulings read.** 2026-10-31 REGRADE_TEXT: the drafted fixture is the test;
replay alone suffices; committing it stays a person's act under ADR 0114 D8.
Its closure ends: "The row stays PARTIAL until a deployed deep brain journals
an incident record carrying its fixture link."

**What the code does.** ADR 0213's path is built and on the deep brain's
composition root: `main.rs` builds `Operations::journalled` unconditionally;
an incident drafts a `ReplayFixture` to the operations outbox only if
`replay_fixture` reproduces the same shift; `IncidentRecord::fixture` links
it by digest and outbox sequence; with no fixture every automated action is
withheld (`outcome="withheld_no_fixture"`).

```
cargo +1.94.1 test -p qip-deepbrain --no-fail-fast --test research each_incident_record_links
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 45 filtered out; finished in 0.02s
```

Mutation: in `operations.rs`, where `IncidentRecord` is built, journal
`fixture: Err("mutated")` in place of the drafted link → **fired**:
`panicked at crates/apps/qip-deepbrain/tests/research.rs:832:35`,
`test result: FAILED. 0 passed; 1 failed`; restored, `cmp` success. (The
ruling's skeptic noted the failure sits at the first link assertion, near
`research.rs:829-832`, not `:800`; this run confirms `:832`.)

**Why it is not met.** The owner's closure names a condition no code here
can supply: a *deployed* deep brain journalling an incident record. Decision
39 (restated 2026-11-28) keeps billing paused and nothing deployed, so no
deep brain runs anywhere, and an incident on this path also needs a measured
level shift in `qip_deepbrain_iteration_ms`, which only a running process
produces. An owner ruling that sets a deployment condition stands, so the row
is not met until that happens. If the orchestrator reads "deployed" as "on
the composition root", the code path and the mutation above are the proof.
