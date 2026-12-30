# 10 — Counterfactual Intelligence

Two questions about a decision that is already on the record: can the
platform reproduce it exactly, and what would the option not taken have
produced. The decision record is in [29](29-Decision-Intelligence.md); twins
as models are in [34](34-Digital-Twins.md); causal claims are in
[09](09-Causal-Intelligence.md).

## 1. Verdict

- **`qip-twin` is a careful counterfactual engine for one kind of decision,
  a simulated order, and its discipline is the part worth keeping.**
  Alternatives are fixed against the view at decision time and settled
  later. A simulated figure is a type that cannot be totalled with a
  realized one. Regret on a small sample is shrunk toward zero.
- **Three things limit it today.** Every fill it prices comes from a
  simulator whose counterparties record themselves as not calibrated,
  because no real fill exists [V]. The committed alternatives file declares
  neither a hedge arm nor an alternate-venue arm, so two of the nine
  alternatives have nothing to evaluate [V]. And nothing takes a decision
  identifier and re-derives that decision.
- **A counterfactual is a model output, not an observation.** It has the
  standing of the model that produced it, and it never enters a realized
  total, a track record or a performance figure.
- **Class `IMPROVE`, priority `P1`.** Add decision replay by identifier.
  Add the two counterfactuals that are exact: scoring a forecast the
  platform declined to use, and re-running a deterministic deal model with
  one input changed. Keep the order twin as it is.
- **Do not build**: a general "what if" assistant over the enterprise,
  counterfactual explanations written by a model, a twin of a company
  before one is owned, or training on counterfactual outcomes without trial
  accounting.

## 2. What exists today

`TESTED` means a test exists; none was run for this document. Paths without
a directory are in `backend/crates/services/qip-twin/src/`.

| Thing | Path | State | Note |
|---|---|---|---|
| Counterfactual engine | `counterfactual.rs` | TESTED | Nine alternatives [V]. `planning_an_alternative_against_a_later_market_is_refused_and_names_the_leak` |
| Decision-time view | `asof.rs` | TESTED | The plan sees only what was knowable at the decision |
| Simulated value as a type | `value.rs` | TESTED | One exit, for statistics. `a_simulated_figure_and_a_realised_one_are_totalled_separately` |
| Outcome capture on a hash chain | `capture.rs` | TESTED | `a_missed_opportunity_is_captured_with_its_value_and_is_not_a_trade` |
| Regret with shrinkage | `regret.rs` | TESTED | A prior of thirty observations [V]. `regret_from_a_tiny_sample_does_not_read_as_significant` |
| Fill calibration from simulated fills | `calibration.rs` | TESTED | ADR 0450 |
| Synthetic futures | `futures.rs`, `worlds.rs` | TESTED | Provenance is marked synthetic |
| Committed alternatives | `backend/crates/runtime/qip-kernel/src/counterfactual_alternatives.rs` | TESTED | "The committed file declares neither" arm, with the reason for each [V] |
| Trial accounting for counterfactual findings | `backend/crates/runtime/qip-kernel/src/counterfactual_trial.rs` | TESTED | A finding passes the same statistical gate as any hypothesis |
| Reviews that read the findings | `rule_review.rs`, `sizing_review.rs`, `precedent_declines.rs`, `path_counterfactual.rs` in the kernel | TESTED | Rules, sizes and declined precedents |
| The twin checked against fills | `backend/crates/runtime/qip-kernel/src/replay_divergence.rs` | TESTED | A venue where the twin diverges gets less capital |
| Synthetic counterparties | `backend/crates/services/qip-simulation-engine/src/agents.rs` | TESTED | `FlowCalibration` has one variant, `NotCalibrated` [V] |
| Seeded reproducibility | `backend/crates/runtime/qip-kernel/tests/platform_services.rs` | TESTED | `a_seeded_simulation_run_reproduces_the_same_event_log_hash` |
| Chain check and registry rebuild | `backend/crates/apps/qip-cli/src/replay.rs` | TESTED | No decision is re-derived |
| Replay of one decision by identifier | — | Absent | A search for a replay entry point found none |
| A counterfactual for anything but an order | — | Absent | |

## 3. Design

### 3.1 Two questions, two standings

| | Decision replay | Counterfactual evaluation |
|---|---|---|
| Question | From the same inputs and versions, does the platform reach the same decision? | What would a different option have produced? |
| Standing | A fact about the platform | An estimate, with the error of the model behind it |
| Reads | The decision record; the log up to its data version; the recorded versions | The view at decision time; the alternative fixed then; the realized path; the cost model |
| Returns | A match, or the first stage and field that differ | A simulated outcome per alternative; regret with shrinkage |
| Used for | Audit, regression, proof that nothing looked ahead | Reviewing rules, sizes and gates; scoring abstentions |

```mermaid
%%{init: {"sequence": {"wrap": true, "width": 130, "actorMargin": 30}}}%%
sequenceDiagram
    participant D as Decision record
    participant T as Twin
    participant L as Event log
    participant E as Evaluation
    participant R as Reviews
    D->>T: decision id, the view at decision time, the options not taken
    T->>T: fix each alternative now, before any outcome exists
    T->>L: the plan, with its digest
    Note over L: time passes and the outcome resolves
    L->>T: the realized path, read only after the plan was fixed
    T->>T: settle each alternative with the cost model
    T->>E: outcomes, typed as simulated
    E->>E: regret, shrunk on a small sample
    E->>R: a finding, charged to the trial ledger
    R-->>D: tighten a rule at L3, or propose loosening one at L5
```

### 3.2 Decision replay

Replay takes a decision identifier, rebuilds state from the log up to the
recorded data version, and re-derives the decision under the recorded code,
policy, model and control versions. It reports a match or the first
divergence. A decision made by another build is refused on this one, with
the commit it needs named; it is not approximated.

| Part of a decision | On replay | Why |
|---|---|---|
| Deterministic checks, limits, sizing | Re-derived exactly | Pure functions of the log |
| A statistical forecast with a seed | Re-derived exactly | The seed is recorded |
| A model's output | Re-read and hash-checked, never called again | A rented model does not repeat itself; its output was recorded as evidence |
| The owner's signature and attestation | Re-read | They are inputs |
| The world outside | Not replayed | |

Replay therefore proves the platform's part of a decision and names the
parts it only re-read. That is the honest scope of "reproducible from the
log".

### 3.3 Counterfactuals, by how exact they can be

| Decision | Alternative | How it is priced | Kind | Limit |
|---|---|---|---|---|
| The platform abstained | It had used its own forecast | The forecast is in the ledger and is scored when the outcome resolves | Exact | None beyond the outcome's own resolution |
| A price or structure for a deal | A different price, or a different share of seller financing | The deal model re-run with one input changed | Exact about the model | It says what the model implies, not what the seller would have accepted |
| Data or a model call was bought | It had not been | The decisions that used it, replayed with that input masked | Exact for deterministic consumers | Says nothing about decisions a person made |
| A simulated order | The nine alternatives | The twin's cost model on the realized tape | Simulated | The cost model has met no real fill |
| A listing rejected at screening | It had been pursued | Only what later became public: sold, relisted, repriced | Observed, and partial | Mostly unobservable; the record says so |
| A feature was built | It had not been | Not estimated | None | No model of it exists |

Rejected companies are looked up again after 12 and after 24 months: still for
sale, sold, and at what price. The sample is drawn at random from all of them. A
search that remembers only the winners it missed teaches greed.

### 3.4 Limits that are stated on every result

1. The alternative was never tried, so the world's response to it is
   missing: a larger order moves the price, a lower offer changes the
   seller. The twin marks an alternative beyond its calibrated participation
   as unfillable, not as profitable.
2. An alternative is fixed before the outcome. One proposed afterwards is a
   new hypothesis and is charged as a trial.
3. Decisions times alternatives is a large number of tests. The trial
   ledger counts them, and the bar rises with the count.
4. A small sample shrinks toward no finding.
5. A simulated figure is never totalled with a realized one.

| Version | What runs |
|---|---|
| A | Replay by identifier for the decision classes of [29](29-Decision-Intelligence.md); the three exact kinds; the order twin unchanged |
| B | A twin of an owned company fitted to its books; counterfactuals for operating decisions beside the experiments of [09](09-Causal-Intelligence.md) |
| C | The same across companies |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.ai.decision-replayed.v1` | `svc.ai.evals` | decision id, build, result, first divergence, parts re-read | `svc.obs.audit`, `svc.eng.quality` |
| `evt.ai.counterfactual-scored.v1` | `svc.ai.evals` | decision id, alternative, kind, fixed at, settled at, outcome typed as simulated, regret, sample size, trial id | `svc.risk.challenge`, `svc.res.lab` |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `POST /v1/ai/decisions/{id}/replay` | Replay one decision | L2 | returns match, divergence or the refusal and its reason |
| `GET /v1/ai/decisions/{id}/counterfactuals` | The alternatives and what each is estimated to have produced | L1 | one row per alternative, with its kind and its limit |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `ai.decision_replay` | id, decision_id, build, result, diverged_stage, diverged_field, reread_parts, replayed_at | `svc.ai.evals` | internal |
| `ai.counterfactual_score` | id, decision_id, alternative, kind, fixed_at, settled_at, simulated_outcome, regret, sample_size, trial_id | `svc.ai.evals` | internal; confidential for a deal |

The simulated path itself stays with `svc.sim.twin`, whose contracts are in
[34](34-Digital-Twins.md).

## 5. Brief coverage

| Capability | What this document adds to the master table |
|---|---|
| Counterfactual intelligence | Replay and evaluation as two things with two standings; the kinds of section 3.3; the limits of section 3.4 |

The ten attributes are a row of the master table in
[07](07-Intelligence-Architecture.md). Two of the brief's thirteen
understandings are measured here: "What opportunities it is missing", by
pricing missed and declined opportunities, and "Which resources are being
wasted", by replaying decisions with a purchased input masked. The rest are
in [08](08-Metacognition.md).

## 6. Controls and authorization

| Action | Level | Note |
|---|---|---|
| Read a replay or a counterfactual | L1 | |
| Replay a decision; price an alternative | L2 | Inside a compute budget |
| Tighten a rule or shrink a size on a finding | L3 | Reversible |
| Loosen a rule, raise a size or relax a gate on a finding | L5 | Increased exposure and evaluation controls are protected; the finding must have passed the statistical gate first |
| Report a simulated figure as performance | none | The type has no conversion to a realized amount |

Counterfactuals for a deal carry the deal's classification. A replay that
diverges opens an incident, and the component it names stays at its current
level until the divergence is explained. If replay is unavailable, decisions
continue, and any promotion that requires a replay waits.

## 7. Cost and value

- **Cost drivers**: compute per replay, which grows with the length of the
  log unless state is checkpointed; storage of plans; decisions times
  alternatives. No model call.
- **Value hypothesis**: the cost of refusing never appears in realized
  results. Without the option not taken, a gate that is calibrated and a
  gate that is simply shut look the same. Replay turns "reproducible from
  the log" from a sentence into a test.
- **Stop condition**: if over a quarter no finding changed a rule, a size or
  a gate, only the exact kinds are kept and simulation of alternatives
  stops. Where the twin has diverged from a venue's fills the tree already
  cuts the capital granted there; findings from that venue are set aside on
  the same signal.

## 8. Validation

- Existing, by name: the tests in section 2, and
  `the_same_seed_produces_identical_counterfactual_sets`,
  `an_alternative_beyond_the_calibrated_participation_is_unfillable_not_profitable`.
- To write: `a_recorded_decision_replays_from_the_log_to_the_same_choice_and_size`,
  `a_replay_on_another_build_is_refused_and_names_the_commit_it_needs`,
  `a_model_output_is_reread_and_hash_checked_on_replay_and_never_called_again`,
  `an_alternative_proposed_after_the_outcome_is_charged_as_a_new_trial`,
  `a_deal_counterfactual_is_labelled_as_what_the_model_implies`.
- Measures: the share of recorded decisions whose deterministic part
  replays to a match, target all; the twin's fill error per venue, which
  cannot be measured until a real fill exists; the share of findings that
  pass the statistical gate.
- A mutation that changes a sizing constant must make the replay of an
  earlier decision diverge: that is the test of replay itself. One that lets
  the plan read the later market must fail the first test in section 2.

## 9. Risks and open questions

Scenarios are developed in [97](97-Failure-Scenarios.md).

| Risk | Effect | Control |
|---|---|---|
| A simulated profit is quoted as performance | A record of something that never happened | The simulated type; the label travels with the figure |
| Hindsight chooses the alternative | Regret that justifies any change | Alternatives fixed at decision time; later ones are trials |
| The twin models a market it has never traded in | Findings about some other market | Calibration is stated as absent; a finding alone loosens nothing |
| Rules are tuned to past counterfactuals | Overfitting to paths that did not happen | Trial accounting and a holdout |
| A partial replay is read as a full one | False assurance | The result lists what was re-derived and what was only re-read |
| Replay cost grows until it is skipped | The guarantee lapses | Checkpoints; every L4 and L5 decision is replayed, others by sample |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-108 | For how long must an old build stay runnable so that its decisions can be replayed: a quarter, a year, or the life of any loan or holding it led to? | Owner, with [92](92-Disaster-Recovery.md) | Replay across builds |
| Q-109 | Is a deal counterfactual shown to the owner during a negotiation, or only afterwards? Shown live, a model's implication becomes an anchor | Owner | The preparation brief in [12](12-Strategic-Intelligence.md) |
