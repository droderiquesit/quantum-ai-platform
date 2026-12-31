# 09 — Causal Intelligence

When the platform may say that one thing caused another, and what it must
do before it says so. The hypothesis lifecycle and the trial ledger are in
[33](33-Scientific-Discovery.md); the option not taken is in
[10](10-Counterfactual-Intelligence.md); running a change inside a company
is in [60](60-Business-Transformation.md).

## 1. Verdict

- **Observational market data rarely identifies a causal effect, and no
  tool changes that.** Prices answer to common drivers, to each other and to
  the act of trading. Nothing is assigned, nothing is held fixed, and the
  regime moves [A]. The tree shows the problem in its own test: an
  uncontrolled scan of a book with one common driver writes edges that a
  control removes.
- **The tree holds more causal machinery than it has had occasion to use.**
  Eleven estimator kinds, among them experiments, difference in differences,
  synthetic control and an instrument [V]; a structural model with
  interventions; a causal graph whose edges can be retired. None has run on
  a real unit, because no business is owned in which to intervene. And no
  refutation routine exists: a search for placebo, negative-control and
  random-common-cause tests found one test comment [V].
- **Three real uses.** Refuting a strategy's claimed mechanism (`P1`, now).
  Explaining a result with its standing stated (`P1`). Experiments inside an
  owned business on pricing, staffing and marketing (`P2`, once a company is
  owned).
- **Every causal claim carries a refutation test, or it is recorded as an
  association.** Class `IMPROVE`.
- **Do not build**: automatic causal discovery over market data as a source
  of signals, a causal engine crate, models of heterogeneous effects before
  there are thousands of units, or a prompt that asks a model whether one
  thing causes another.

## 2. What exists today

`TESTED` means a test exists; none was run for this document.

| Thing | Path | State | Note |
|---|---|---|---|
| Estimators that label their own identification | `backend/crates/services/qip-agency/src/estimate.rs` | TESTED | Eleven kinds [V]. Plain correlation is labelled not identified |
| Identification as a type | `backend/crates/libs/qip-contracts/src/expansion.rs` | TESTED | Experiment, observational with a named strategy, or not identified [V] |
| Structural model with interventions | `backend/crates/services/qip-agency/src/causal.rs` | TESTED | Not used outside its crate [V] |
| Causal graph with retirement | `backend/crates/services/qip-world-model/src/causal.rs` | TESTED | Edges carry mechanism, lag, strength and at most 64 items of evidence [V] |
| Temporal precedence with controls | `backend/crates/services/qip-world-model/src/granger.rs` | TESTED | Precedence, which is not cause |
| Confounder control | `backend/crates/services/qip-world-model/src/confounder.rs` | TESTED | `an_uncontrolled_pairwise_scan_of_a_book_with_one_common_driver_writes_edges_a_control_removes`, in `backend/crates/tests/qip-acceptance/tests/cognition.rs` |
| Falsifier on held-out data | `backend/crates/services/qip-world-model/src/falsification.rs` | TESTED | `a_record_knowable_before_the_hypothesis_was_formed_is_refused_as_in_sample` |
| Intervene, identify, abduce on the graph | `backend/crates/services/qip-world-model/src/inference.rs` | TESTED | |
| Controls applied to edges already written | `backend/crates/runtime/qip-kernel/src/causal_review.rs` | TESTED | The first writer ran the precedence test uncontrolled |
| How a thesis gets its mechanism today | `backend/crates/runtime/qip-kernel/src/platform.rs` (`mechanism_for`) | IMPLEMENTED | A lookup on the kind of anomaly. The one-step chain takes the detector's confidence, clamped [V]. The mechanism is a label, not a tested claim |
| A hypothesis needs a mechanism and a falsifier | `backend/crates/services/qip-reasoning-engine/src/hypothesis.rs` | TESTED | It cannot be constructed with a confidence |
| Lifetime trial count per family | `backend/crates/services/qip-lifecycle/src/trials.rs` | TESTED | |
| A refutation routine | — | Absent | |
| A unit that can be assigned a treatment | — | Absent | No business is owned |
| The Python sandbox | — | Absent | `svc.res.sandbox` is `ADD by ADR`; `OD-17` |

## 3. Design

```mermaid
flowchart TB
    C["Claim: cause, effect, mechanism, unit, horizon"] --> Q{"Can the cause be assigned?"}
    Q -->|"yes: an owned business"| X["Design: seeded assignment, sample, stop date"]
    Q -->|"no: observed data only"| S["Name the identification strategy and its assumptions"]
    S --> N{"Is there one?"}
    N -->|"no"| A["Recorded as an association"]
    N -->|"yes"| E["Estimate with its standard error"]
    X --> E
    E --> R["Refutation tests"]
    R -->|"any fails"| A
    R -->|"all pass"| I["Identified, experimental or observational"]
    I --> U["Used with its standing printed beside it"]
    A --> V["Used as an association only, and its edge retired"]
```

### 3.1 What a claim may be called

| Standing | Requires | May be used for |
|---|---|---|
| Association | A measured relation | Screening. Never "because" |
| Precedence | Association, temporal order and controls | A candidate for testing |
| Identified, observational | A named strategy, its assumptions written out, and every refutation test passed | An explanation with the standing stated; a decision only after challenge |
| Identified, experimental | Assignment by the platform's seeded design, analysed as designed, and the refutation tests | A decision inside the business where it ran |

### 3.2 The refutation routine

The routine is deterministic arithmetic with a recorded seed. DoWhy in the
sandbox is a second implementation to compare against, not the authority. A
claim that fails any test drops to an association and its edge is retired.

| Test | What it does | The claim fails when |
|---|---|---|
| Placebo treatment | Replaces the treatment with a random permutation of itself | The effect persists |
| Negative-control outcome | Estimates the effect on an outcome the cause cannot reach | An effect appears |
| Added random common cause | Adds a random covariate to the adjustment | The estimate moves by more than one standard error [A] |
| Subset stability | Re-estimates on random subsets and on halves of the period | The sign or the size is unstable |
| Pre-period trend | Compares treated and control before the treatment | The trends already diverge |
| Dose and response | Compares larger and smaller treatments where the mechanism implies an order | The order is absent |
| Implications of the mechanism | Tests other facts that must hold if the mechanism is true | One of them does not hold |

### 3.3 The three uses

**Refuting a strategy's mechanism.** A strategy registers why it should
work. Today that reason is a label assigned by a lookup, which is why this
use comes first. The routine derives at least two implications that would
be false if the mechanism were wrong and tests them on data knowable only
after the hypothesis was formed. A strategy whose mechanism is refuted
while its returns persist is right for the wrong reason, a verdict the
thesis grader already refuses to count, and it is demoted (`Q-110`).

**Explaining a result.** Attribution is exact arithmetic (ADR 0007): it says
which positions produced a result, never why. An explanation is a causal
claim and takes four lines: what happened, what is claimed to have caused it
and with what standing, what else would explain it, and what would refute
it.

**Experiments in an owned business.** Here assignment is possible. The
platform designs and analyses; people in the company run the change;
nothing in this document acts.

| Question | Unit | Design | Limit outside statistics |
|---|---|---|---|
| A price change | Quote or customer | Randomized where prices are quoted one by one; staged by site or week otherwise | Fair-dealing and pricing law; the owner approves |
| A staffing level or schedule | Shift or site | Staged roll-out with a comparison site | Material employment decisions are protected: analysis only |
| Marketing spend or message | Recipient, channel or region | A held-out group | Consent and contact rules; sending is the company's act |

The sample decides what can be learned. To tell a conversion rate of 10%
from one of 12%, at the usual 5% test and 80% power, needs
(1.96 + 0.84)² × (0.10 × 0.90 + 0.12 × 0.88) / 0.02² ≈ 3,800 units in each
arm [E]. A company with 300 customers a month would need about 26 months
(7,700 / 300) [E]. So a small company can test large effects and high-volume
units. For the rest it uses a staged roll-out, reports a wide interval, or
decides without a causal estimate and says so.

| Version | What runs |
|---|---|
| A | The claim record, the standing rule and the in-tree refutation tests, applied to strategy mechanisms and to explanations |
| B | Experiment design and analysis for an owned company; the sandbox library as a cross-check |
| C | The same per company; pooled estimates only where units are comparable |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.know.causal-claim-recorded.v1` | `svc.know.graph` | claim id, cause, effect, mechanism, unit, standing and the reason for it, strategy, estimate, standard error, sample size. Emitted again on every change of standing | `svc.res.lab`, `svc.risk.challenge`, `svc.fin.strategies` |
| `evt.res.refutation-run-recorded.v1` | `svc.res.lab` | claim id, test, seed, estimate before and after, passed or failed, trial id | `svc.know.graph`, which lowers the standing on a failure |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/know/causal-claims` | Claims with their standing and their refutation runs | L1 | subject, standing and date filters |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `know.causal_claim` | id, cause, effect, mechanism, unit, horizon, standing, strategy, assumptions, estimate, standard_error, sample_size, valid_from, known_at, retired_at | `svc.know.graph` | internal; confidential for an owned company |
| `res.refutation_run` | id, claim_id, test, seed, result, estimate_before, estimate_after, trial_id, run_at | `svc.res.lab` | internal |

The experiment record belongs to `svc.res.lab` and is declared in
[33](33-Scientific-Discovery.md).

## 5. Brief coverage

| Capability | What this document adds to the master table |
|---|---|
| Causal intelligence | The standing of a claim, the refutation routine and the three uses |
| Business transformation intelligence | Section 3.3: measuring an initiative where a control exists |

The ten attributes of each are rows of the master table in
[07](07-Intelligence-Architecture.md). Verdicts quoted from
[100](100-Technology-Selection.md):

| Technology | Verdict | Where | Use | Instead of |
|---|---|---|---|---|
| Causal AI | TRIAL | — | Operational questions in an owned business; explanations of strategy results | A before-and-after comparison with a stated control |
| DoWhy | TRIAL | sandbox | Identification and refutation as a routine | Hand-written comparisons |
| EconML | ASSESS | sandbox | Heterogeneous effects, when the data volume supports them | Stratified comparisons |
| PyMC | TRIAL | sandbox | Hierarchical Bayesian models for small samples | Conjugate updates in-tree |
| Bayesian inference | ADOPT | — | Small-data questions: deal outcomes, valuation ranges, calibration | A frequency table with an interval |

## 6. Controls and authorization

| Action | Level | Note |
|---|---|---|
| Read claims | L1 | |
| Record a claim; estimate; run a refutation; design an experiment | L2 | The sandbox has no credentials and no network (`BP4-D09`) |
| Lower a standing or retire an edge | L3 | By the routine |
| Raise a standing | none | Computed by the routine; it has no setter |
| Start an experiment in an owned company | L4 for a reversible operating change; L5 where it changes prices to customers, touches employment or contacts people | The company's act, not the platform's |
| Change a refutation threshold | L5 | "Changes to independent evaluation controls" |

Customer and staff records of an owned company are confidential, and
analysis runs on the least identifying form that answers the question
([24](24-Data-Governance.md)). If the sandbox is unavailable a claim keeps
its present standing; it is never raised without the tests.

## 7. Cost and value

- **Cost drivers**: compute per refutation run; for an experiment, the
  income forgone on the worse arm and the months needed to reach the sample;
  the operator's time. One small model call may draft the causal diagram.
- **Value hypothesis**: fewer strategies promoted on a story, and in a
  company, no payment for an initiative that changed nothing. The second is
  the larger: it is real money.
- **Stop condition**: if over two quarters the routine refutes and confirms
  nothing that the holdout and the trial ledger had not already decided, it
  is folded into the holdout step and the sandbox library is dropped. An
  experiment that has not reached its sample by its stop date is closed as
  inconclusive and is not extended.

## 8. Validation

- Existing, by name: the two tests in section 2.
- To write: `a_claim_without_a_refutation_run_is_recorded_as_an_association`,
  `a_planted_effect_is_recovered_within_two_standard_errors`,
  `a_planted_relation_from_a_common_driver_is_refuted_by_the_negative_control`,
  `a_permuted_treatment_shows_no_effect_or_the_claim_fails`,
  `an_experiment_analysed_differently_from_its_design_is_refused`,
  `an_experiment_past_its_stop_date_is_closed_as_inconclusive`.
- Measures: the share of causal statements shown to the owner that print
  their standing, target all; the share of tested claims refuted; the share
  of experiments that reach their designed sample.
- A mutation that removes the negative-control step must fail the third
  test; one that lets a claim with a failing test keep its standing must
  fail the first.

## 9. Risks and open questions

Scenarios are developed in [97](97-Failure-Scenarios.md).

| Risk | Effect | Control |
|---|---|---|
| A correlation is told as a cause | Money sized on a story | The standing is printed; "because" requires an identified claim |
| Refutation tests pass because they are weak | False assurance | Planted effects and planted spurious relations each quarter; power is reported |
| An experiment harms customers or staff, or breaks a rule | Legal and reputational loss | The owner's approval; counsel for pricing and employment (`OD-13`) |
| Results are read before the stop date | False positives | Sample and stop date are fixed in the design; early analysis is refused |
| A wide interval is read as "no effect" | A useful change abandoned | The interval and the smallest detectable effect are reported together |
| The sandbox becomes a second runtime | Supply-chain exposure (`R-24`) | `BP4-D09`: results enter as evidence only |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-110 | Is a strategy whose claimed mechanism is refuted demoted even while its simulated returns persist? The proposal is yes | Owner | The promotion rule in [37](37-Strategy-Factory.md) |
| Q-111 | In an owned company, may any class of change be tested on customers without approving each test? The proposal is none at first | Owner, with counsel (`OD-13`) | Experiments in Version B |
