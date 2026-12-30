# 08 — Metacognition

What the platform can measure about its own reliability: calibration, the
record per component, the gaps it knows of, and the rule for abstaining. The
ledger it reads is in [11](11-World-Models.md); the panel that uses its
weights is in [13](13-Collective-Intelligence.md); learning from the scores
is in [32](32-Continuous-Learning.md).

## 1. Verdict

- **A system "aware of itself" cannot be specified or tested, so it is not
  designed here.** Metacognition in measurable form is four numbers for each
  category of forecast: how many have resolved, how often the stated interval
  held, how the score compares with a baseline, and whether recent results
  are worse than earlier ones.
- **Most of the machinery exists and the last step does not.** LEARN grades
  resolved theses, updates a record per component and hands weights back to
  REASON. But the scorer that compares with the market's price has no caller,
  the calibration adjustment is computed, journaled and published and applied
  to nothing [V], no category outside the investment thesis has a record, and
  no outcome has been a real one.
- **Class `IMPROVE`, priority `P0`: wire, do not build.** Give the existing
  scorer a caller, apply calibration through one deterministic function, and
  add the categories an acquisition needs. No model call is involved.
- **Abstaining is a result, with a record.** Where there is no record the
  platform uses the baseline and bets nothing on its own view (v14.0
  section 52). A stated confidence that a model reports about itself is
  never an input (ADR 0005).
- **Do not build**: a learned model of the platform's own mind, an
  introspection agent, prompt loops that ask a model to reflect in place of
  a score, or a confidence page before the ledger has rows.

## 2. What exists today

`TESTED` means a test exists; none was run for this document.

| Thing | Path | State | Note |
|---|---|---|---|
| Thesis grading at LEARN, feeding weights to REASON | `backend/crates/runtime/qip-kernel/src/platform.rs` (`Platform::learn_from`) | TESTED | The kernel's `tests/self_model.rs` holds `grading_a_resolved_thesis_moves_the_self_model_for_the_components_that_produced_it`. Simulated outcomes only |
| Record per component | `backend/crates/services/qip-learning-engine/src/self_model.rs` | TESTED | Window of 128; no estimate below ten outcomes [V]: `an_estimate_is_refused_below_the_minimum_sample_rather_than_reported_as_one_half` |
| Calibration report | `backend/crates/services/qip-learning-engine/src/feedback.rs`, `backend/crates/libs/qip-ai/src/evaluation.rs` | TESTED | Material only when the adjustment exceeds 10% over at least 50 evaluations [V]. Nothing multiplies a confidence by it [V] |
| Scoring against the market's price | `backend/crates/services/qip-prediction/src/scoring.rs` | TESTED alone | Refuses a quote known after the forecast. `event_prediction_scoring_is_ready_for_kernel_integration` only names the functions [V] |
| Score per forecaster and regime | `backend/crates/services/qip-learning-engine/src/tournament.rs` | TESTED | Brier, log loss, calibration error, pinball loss; bounded |
| Interval coverage by horizon | `backend/crates/services/qip-world-model/src/lattice.rs` | TESTED | `every_issued_forecast_is_a_calibrated_distribution_with_its_uncertainty_split` |
| Distribution-free intervals | `backend/crates/services/qip-training/src/conformal.rs` | TESTED | 122 lines [V]; `a_conformal_interval_covers_the_requested_share_of_fresh_outcomes` |
| Confidence governor | `backend/crates/services/qip-survival/src/confidence.rs` | TESTED in-module | Every schedule is at most one: `every_schedule_is_contraction_only` |
| Drift in errors and in inputs | `self_model.rs`, `backend/crates/runtime/qip-kernel/src/feature_statistics.rs` | TESTED | Tolerance 0.05; population stability index 0.25 [V]. A change in the link between inputs and outcomes is not measured (v14.0 section 51.6) |
| Gap register | `backend/crates/services/qip-expansion` | TESTED | Nine classes; a ranked, budgeted queue; nothing acts |
| Null results kept | `backend/crates/libs/qip-agents/src/research.rs` | TESTED | What was tried and found nothing |
| Test, then train; the frozen copy | v14.0 sections 51.5, 51.9 and 58.2 | DOCUMENTED | Listed there as missing |

## 3. Design

```mermaid
flowchart TB
    F["Forecast with interval and baseline"] --> L["Ledger row, written before the outcome"]
    L --> O["Outcome from a source the forecaster does not control"]
    O --> S["Score: error, interval hit, baseline error"]
    S --> C["Calibration by category, horizon, component"]
    C --> G{"Enough resolved, and better than the baseline?"}
    G -->|"no"| A["Abstain: baseline only, weight zero, reason recorded"]
    G -->|"yes"| U["Use: baseline plus weight times the difference"]
    C --> D["Drift in errors and inputs"]
    D -->|"worse"| A
    A --> R["Gap: the evidence that would end the abstention"]
    R --> V["Value of information: buy, wait or drop"]
    U --> Z["Sizing may shrink, never grow"]
```

### 3.1 The four measures

| Measure | Definition | Threshold | Basis |
|---|---|---|---|
| Resolved count | Forecasts in the category with a final outcome | Below 10: no estimate. Below 50: no adjustment | The constants already in the tree [V] |
| Interval coverage | Share of outcomes inside the stated 90% interval | 87% to 93% (v14.0 layer C2) | With 100 outcomes one standard error is √(0.9 × 0.1 / 100) = 3 points, the band's half-width; with 400 it is 1.5 points [E] |
| Skill against the baseline | Mean score difference, paired, with its standard error | At least two standard errors before the weight leaves zero | `BrierComparison` in the uncalled scorer [V] |
| Drift | Recent window against the full window; inputs against their history | Worse by more than 0.05, or index above 0.25 | The constants already in the tree [V] |

The band arithmetic has a consequence: an acquisition search resolves a
handful of decisions a year [A], so no band can be established for that
category. There the base rate is used, the count is printed beside every
figure, and frequent intermediate questions carry the calibration: whether a
seller replies in fourteen days, how far normalized earnings fall below
stated earnings, what a task will cost.

### 3.2 The rule that uses them

`used = baseline + w × (own − baseline)`, as in v14.0 section 48.3. The
weight `w` starts at zero in every category, rises only with resolved
evidence, falls on drift, never exceeds one, and has no setter: it is
computed from the ledger each time. The baseline is the market's price where
one exists, and otherwise a naive forecast or a published base rate.

Calibration is applied by one deterministic function,
`calibrated(stated, category, horizon)`. It returns nothing below the minimum
sample, which the caller must treat as an abstention. Otherwise it maps a
stated probability through the reliability table and widens an interval by
the conformal quantile of past residuals. Its result reaches a size only
through the contraction-only governor, and reaches the owner as a figure
with its interval and its resolved count beside it.

### 3.3 When to abstain

| Condition | Result |
|---|---|
| The question is a deterministic check | It is not a forecast: compute it (`BP4-D07`) |
| No record in the category | Baseline only; the document says "no record" |
| The interval is wider than the decision can tolerate | "Cannot say", with the cheapest evidence that would narrow it |
| The input lies outside the range seen before | Abstain, or shrink through the governor |
| Required evidence is missing, stale or from an untrusted source | The step is refused and the evidence named |
| Members of a panel disagree past the bar | Slow down: [13](13-Collective-Intelligence.md) |

| Version | What runs |
|---|---|
| A | The measures, the weight rule and the abstention record for the first categories (`Q-101`). The owner resolves what no feed resolves |
| B | The quarterly frozen copy as opponent; categories per owned company; the third drift signal |
| C | Calibration per company and per adviser; an outside review of the scoring rules |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.ai.calibration-updated.v1` | `svc.ai.evals` | category, horizon, component, resolved count, coverage, score, baseline score, standard error, weight, drift flag | `svc.ai.agents`, `svc.fin.portfolio`, `svc.risk.enterprise` |
| `evt.ai.abstention-recorded.v1` | `svc.ai.evals` | forecast or decision id, reason, evidence that would end it | `svc.data.voi`, `svc.res.lab` |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/ai/calibration` | The four measures | L1 | category, horizon and component filters; one row per combination |
| `GET /v1/ai/self-model` | What has a record, what has none, what is drifting | L1 | categories in each state, each with its resolved count |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `ai.calibration` | category, horizon, component, window_end, resolved_count, coverage, score, baseline_score, skill_se, weight, drifting | `svc.ai.evals` | internal |

The gap register stays with `svc.res.lab`; its contract belongs to
[74](74-Capability-Expansion.md).

## 5. Brief coverage

The brief's thirteen things the platform should continuously understand,
each as something that can be counted.

| The platform should continuously understand | Measurable form | Mechanism | Today | Priority |
|---|---|---|---|---|
| What it knows | Categories whose resolved count, coverage and skill all pass | Rows of `ai.calibration` with a weight above zero | Per thesis component, simulated | P0 |
| What it does not know | Categories with too few resolved forecasts; questions with no evidence | The estimate is refused, and the self-model path lists them | The refusal is TESTED | P0 |
| What it incorrectly believes | Forecasts scored wrong; theses right for the wrong reason; beliefs whose falsifier fired; sources that contradict each other | Thesis verdicts, retired causal edges, contradiction records, challenge findings later marked right | For theses | P1 |
| What it needs to learn | A ranked list of gaps, each tied to the decision it would change | The queue in `qip-expansion` | Nine classes; none for acquisitions | P1 |
| Where confidence is unjustified | Stated confidence above realized frequency; any confidence with too few outcomes; any confidence a model reported about itself | The reliability table and the overconfidence flag | Computed, not applied | P0 |
| What information is missing | A required-evidence list per class of decision, with the items absent | The decision record in [29](29-Decision-Intelligence.md); `svc.data.voi` | For data licences only | P1 |
| What capabilities it lacks | Tasks refused for want of a tool, a model, a specialist or data | Gap classes in `qip-expansion` | TESTED | P2 |
| What opportunities it is missing | Missed and stale opportunities priced afterwards; a reviewed sample of rejected deals | Outcome capture in `qip-twin`; sampling in `svc.acq.screening` | For simulated orders | P1 |
| Which assumptions are becoming obsolete | Each assumption is a row with a source, a read date and a review date; drift signals | Rows of [112](112-Research-References.md); the evidence-freshness trigger | Freshness only | P1 |
| Which resources are being wasted | Spend that changed no decision; model output no decision used; code with no caller | Cost per decision in `svc.acct.finops`; the value-of-information ledger | Cost per correct call exists. The uncalled scorer is the example | P1 |
| What additional intelligence would create value | Decisions it would change × value of each, less its cost, with a stop condition written first | The marginal-value market in `qip-expansion`; `BP4-D12`, `BP4-D20` | Unproven | P2 |
| When independent validation is necessary | A rule, not a judgement: the full challenge for every L4 or L5 request (`BP4-D17`); below that, an independent evaluator for any promotion, a recomputation of any extracted figure that drives a result, and a second look at any result too good to be likely | `svc.risk.challenge`; the independent evaluator in `qip-lifecycle` | For strategy promotion | P1 |
| When it should abstain | The six conditions of section 3.3 | The abstention record | The refusal and the governor are TESTED | P0 |

The ten attributes of metacognition, epistemic intelligence and adaptive
intelligence are rows of the master table in
[07](07-Intelligence-Architecture.md).

## 6. Controls and authorization

| Action | Level | Note |
|---|---|---|
| Score, calibrate, list what is unknown | L1 | Reads and computes |
| Shrink a size, set a weight to zero, abstain | L3 | By rule; reversible; tightening only |
| Raise a weight | none | Computed from the ledger; no principal can set it |
| Change a scoring rule, a band, the minimum sample or the abstention rule | L5 | "Changes to independent evaluation controls" ([86](86-Autonomy-Authorization.md)) |

What scores is a different principal from what forecasts, and an outcome is
accepted only from a source the forecaster does not control (v14.0 section
51.10). If scoring stops, weights decay toward zero and are never held at
their last value. Simulated and real outcomes are kept in separate
categories and never pooled.

## 7. Cost and value

- **Cost drivers**: rows and one scheduled job; no model call. The scarce
  input is the owner's time for outcomes no feed resolves: twenty a week at
  half a minute each is ten minutes [E], on a count that is an
  assumption [A].
- **Value hypothesis**: the expensive errors here are confident ones, in a
  purchase price or a claimed edge. Calibration costs nothing per decision
  and is the only capability that makes every other one checkable.
- **Stop condition**: a category whose weight is still zero after 200
  resolved forecasts (the count v14.0 section 67 asks of its shadow rung)
  loses its forecaster, and the baseline is used alone. A category whose
  outcomes go unresolved for 30 days stops issuing forecasts.

## 8. Validation

- To write: `a_category_below_the_minimum_sample_has_weight_zero_and_says_so`,
  `a_calibration_adjustment_never_raises_a_size_above_the_unadjusted_one`,
  `an_abstention_names_the_evidence_that_would_end_it`,
  `a_confidence_reported_by_a_model_is_refused_as_an_input`,
  `every_resolved_event_forecast_is_scored_against_the_market_quote_known_first`.
  The last replaces the placeholder acceptance test named in section 2.
- Planted error: forecasts stated at 0.9 that resolve true six times in ten
  are flagged overconfident within 50 resolutions.
- A mutation that deletes the minimum-sample guard must fail the first test;
  one that replaces the shrink with the identity must fail the second.
- Measures, reported in [98](98-Performance-Metrics.md): resolved count per
  category; coverage; skill with its standard error; the share of decisions
  that abstained, and what abstaining cost by the twin's estimate
  ([10](10-Counterfactual-Intelligence.md)).

## 9. Risks and open questions

Scenarios are developed in [97](97-Failure-Scenarios.md).

| Risk | Effect | Control |
|---|---|---|
| Calibration on simulated outcomes is read as real | Confidence nothing supports | Separate categories; the label travels with the figure |
| Forecasters drift toward one half to look calibrated | Calibrated and useless | A proper scoring rule and the baseline comparison, never coverage alone |
| Outcomes are resolved late or with hindsight | A biased record | Resolution criteria fixed at issue; the resolver and source recorded; a backlog alarm |
| Abstaining becomes the safe answer to everything | Nothing is decided | Abstentions are counted and their forgone value estimated |
| Too few outcomes in the categories that matter most | Bands that mean nothing | Print the count; use the base rate; calibrate on frequent intermediate questions |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-102 | For categories that will never reach a few hundred outcomes, which interval and band does the owner accept, and is the base rate alone enough? | Owner | Phase 1 thresholds |
| Q-103 | Who resolves an outcome no feed resolves, and within how many days: the owner alone, or an adviser for valuation outcomes (`OD-13`)? | Owner | Acquisition categories in the ledger |
