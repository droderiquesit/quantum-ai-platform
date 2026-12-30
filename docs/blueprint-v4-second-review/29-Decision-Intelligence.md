# 29 — Decision Intelligence

The path from evidence to a sized, authorized and recorded decision, and the
later scoring of what happened. Every other intelligence document feeds one
step of it. The challenge step is designed in
[85](85-Independent-Challenge.md), authorization in
[86](86-Autonomy-Authorization.md), the forecast ledger in
[11](11-World-Models.md).

## 1. Verdict

- **The platform already runs this path for one kind of decision, a
  simulated order, and for no other.** Limits are checked before an order
  exists, the pre-trade routing names no model, and five versions are
  journaled with every DECIDE. Screening a listing, valuing a business,
  buying data or building a feature leaves no record, no forecast and no
  score.
- **Reproducing a decision from the log is asserted, not shown.** The
  acceptance test named `platform_decision_is_reproducible_from_log` asserts
  that one source file contains the word "decision" [V]. The replay command
  rebuilds three registries and re-derives no decision.
- **Class `IMPROVE`. `P0` for the record and its forecast; `P1` for the
  rest.** One lifecycle of eight steps for every material decision. A step
  that is skipped is recorded as skipped, with the rule that allowed it.
- **Deterministic first (`BP4-D07`), argued in section 3.2.** A model reads,
  extracts, drafts and criticizes. It never computes a coverage ratio, sets
  a price, sizes a position or decides a check.
- **Do not build**: an agent that makes the decision, a general workflow
  product for it ([100](100-Technology-Selection.md) lists Temporal as
  `ASSESS`), a model that grades decision quality, or an explanation written
  afterwards and filed as the record.

## 2. What exists today

`TESTED` means a test exists; none was run for this document.

| Thing | Path | State | Note |
|---|---|---|---|
| Limits and vetoes before an order exists | `backend/crates/services/qip-risk-engine` | TESTED | Simulated orders |
| A pre-trade routing that names no model | `backend/crates/services/qip-cost-router`, `backend/crates/runtime/qip-kernel/tests/pretrade_determinism.rs` | TESTED | `an_accepted_order_was_guarded_by_a_deterministic_routing_that_names_no_model` |
| A model's text reaches no size | `backend/crates/runtime/qip-kernel/tests/model_text_reaches_no_size.rs` | TESTED | `a_model_that_answers_every_request_with_buy_everything_changes_no_size_order_or_claim` |
| Five versions with every DECIDE | `backend/crates/runtime/qip-kernel/src/decision_record.rs` | TESTED | Code, policy, model, data, controls: `every_decide_journals_the_five_versions_it_ran_under` |
| Chain check and registry rebuild | `backend/crates/apps/qip-cli/src/replay.rs` | TESTED | Three registries from the log alone; no decision is re-derived |
| The reproducibility acceptance test | `backend/crates/tests/qip-acceptance/tests/arch_026_reproducibility.rs` | TESTED, vacuously | A substring check on `platform.rs` [V] |
| Options that include doing nothing | `backend/crates/services/qip-agency/src/plan.rs` | TESTED | A candidate set needs exactly one no-action baseline [V]. Nothing acts |
| Sizing on a lower confidence bound | `backend/crates/services/qip-capital/src/allocation.rs` | TESTED | The estimate less a multiple of its standard error [V] |
| A number a model wrote must trace to a source | `backend/crates/libs/qip-ai/src/language.rs`, `backend/crates/libs/qip-agents/src/finding.rs` | TESTED | Observed or computed provenance only |
| Outcome capture | `backend/crates/services/qip-twin/src/capture.rs` | TESTED | A missed opportunity is an outcome |
| Opportunity detectors | `backend/crates/services/qip-opportunity-engine` | TESTED | A z-score, a base rate and novelty. Markets only |
| A fraction of the theoretical optimum as the size | v14.0 section 48.6 | DOCUMENTED | A search found no such sizing in the tree |
| Challenge record; authority kernel; a record for any decision but an order | — | Absent | [85](85-Independent-Challenge.md), [86](86-Autonomy-Authorization.md), this document |

## 3. Design

### 3.1 The lifecycle

```mermaid
stateDiagram-v2
    [*] --> Framed: question, class, deadline, cost of being wrong
    Framed --> Evidenced: evidence with source and knowable time
    Framed --> Abstained: required evidence is missing
    Evidenced --> Optioned: two or more options, one of them to do nothing
    Optioned --> Forecast: an interval and a baseline for each option
    Forecast --> Abstained: no record, or an interval too wide to choose
    Forecast --> Challenged: every L4 and L5 request
    Forecast --> Sized: L1 to L3 inside a grant
    Challenged --> Withdrawn: the author accepts a finding
    Challenged --> Sized: every blocker answered in writing
    Sized --> Refused: a limit or a reserve would be breached
    Sized --> Requested: a request to the authority kernel
    Requested --> Refused: refused, rejected or expired
    Requested --> Authorized: a grant, the judge or the owner, by level
    Authorized --> Recorded: inputs, versions, options, forecast ids
    Abstained --> Recorded
    Withdrawn --> Recorded
    Refused --> Recorded
    Recorded --> Observed: outcome from a source the author does not control
    Observed --> Scored: forecast error, counterfactual, challenge findings
    Scored --> [*]
```

`Requested` to `Authorized` is the whole request life of
[86](86-Autonomy-Authorization.md). For a protected act it ends in the
owner's signature and an act the owner performs outside the platform.

| Step | Produces | Form | Service | Refused when |
|---|---|---|---|---|
| Evidence | Records with a source and a knowable time, against the required list for the class | (a), with (b) extraction behind a typed check | `svc.data.documents`, `svc.know.graph`, `svc.sec.guard` | A required item is missing or its source has no licence record |
| Options | Two or more, each with its cost and whether it can be undone | (b) drafts, (a) checks | `svc.ai.agents` | Doing nothing was not among them |
| Forecast with interval | A ledger row for the outcome each option turns on | (a); a model may choose a word, and code turns it into a number (section 3.2) | `svc.ai.evals` | No baseline, no interval or no resolution rule |
| Independent challenge | The four-part record of [85](85-Independent-Challenge.md) | (a) checks first, then (b) reading | `svc.risk.challenge` | Author and challenger are one principal; a blocker is unanswered |
| Sizing | An amount inside every limit | (a) only | `svc.fin.portfolio`, `svc.acct.capital`, `svc.risk.enterprise` | Any limit or reserve fails; the size came from a model |
| Authorization by level | A grant or the owner's signature | (a) | `svc.sec.authority` | Class unknown, grant missing or door closed |
| Record | One row and one event on the chain | (a) | `svc.ai.evals`, `svc.obs.audit` | Any part is absent |
| Later scoring | Forecast error, the option not taken priced by the twin, findings marked right or wrong | (a) | `svc.ai.evals`, `svc.sim.twin` | — |

### 3.2 Deterministic first

| Content of a decision | Code computes | A model may | A model never |
|---|---|---|---|
| Debt service coverage | Cash flow over debt service, at historical cash flow (`R-02`, `R-03`) | Say where a statement line stands. Code reads it there, and the lines must reconcile to their totals | Computes or judges the ratio |
| Valuation | Normalized earnings times a range of multiples, with sensitivities | Propose add-backs, each needing a document | Sets the price |
| Eligibility | A rule table whose rows carry a source and a read date | Draft the difference when a rule changes | Decides eligibility |
| Limits, reserves, balances | Comparisons and double-entry sums | — | Is asked |
| Forecast | The number, its interval and its score | Choose a word from a fixed list, such as "likely". Code gives each word the rate at which it has come true | Gives a probability as a number (v13.0 invariant I3, in force) |
| Size | The rule of section 3.3 | — | Sets a size |

v14.0 would let a model's own number be one scored input to a forecast. That
waits for ADR 0768 ([02](02-Existing-Architecture-Audit.md) section 4.4). Until
then a number in a model's answer is refused by the code
(`backend/crates/libs/qip-ai/src/language.rs`) [V], and words are all it gives.

Four reasons, each checkable:

1. **Replay.** A check returns the same answer from the same log. A model
   call does not, so a decision that rests on one cannot be reproduced.
2. **Inspection.** A wrong formula is found by reading it and by a property
   test. A wrong model answer is found only in aggregate, after outcomes.
3. **Instruction in the input.** A seller's document can contain text
   written to persuade a reader. Arithmetic cannot be persuaded.
4. **Cost.** Coverage is arithmetic. The same question put to the balanced
   tier with 20,000 tokens of statements costs 0.06 dollars by `R-25` [E],
   and may answer differently the second time.

The tree already holds this structurally for one case: a pre-trade check
that requires determinism gets a routing type with no field a model fits in.
The design extends that shape. The functions for coverage, valuation and
sizing live in crates that do not depend on the gateway, and a dependency
test refuses the edge, as `survival_independence.rs` does today for the
survival crate.

### 3.3 Sizing, and the three capabilities that end in a size

| Capability | The decision | The rule |
|---|---|---|
| Opportunity intelligence | Which candidates deserve attention | Rank by unusualness against a base rate, times novelty; for deals, screening rules first ([47](47-Deal-Origination.md)). A sample of the rejected is reviewed |
| Financial intelligence | The maximum supportable purchase price of a business | The highest price at which coverage holds on verified historical cash flow, and the financing survives the stress conditions ([49](49-Business-Valuation.md), [55](55-Acquisition-Financing.md)) |
| Capital allocation intelligence | Where the next dollar goes | Reserves first; then the use with the highest lower-bound return above the hurdle (`R-33`); never above a pool limit ([72](72-Enterprise-Capital-Allocation.md)) |

A size is a function of the lower bound of the calibrated interval, never of
the point. It is zero when the lower bound does not clear the hurdle, and
zero when the forecast abstained.

| Version | Decision classes that take the lifecycle |
|---|---|
| A | Screen a listing; state a value range; spend on data or models; build or drop a feature. Simulated orders keep their path and gain the same record |
| B | Decisions inside an owned company; challenge findings scored; the option not taken priced |
| C | Decision rights per company; an outside review of the record |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.ai.decision-recorded.v1` | `svc.ai.evals` | decision id, class, terminal state, evidence refs, options, chosen option, forecast ids, challenge id, request id, size, money kind, versions | `svc.obs.audit`, `svc.sim.twin`, `svc.acct.finops` |
| `evt.ai.decision-scored.v1` | `svc.ai.evals` | decision id, forecast scores, counterfactual ids, findings confirmed and refuted | `svc.risk.challenge`, `svc.ai.agents`, `svc.res.lab` |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `POST /v1/ai/decisions` | Record a decision with all its parts | L2 | the payload of the first event; returns the id, or the part that is missing |
| `GET /v1/ai/decisions/{id}` | One decision with its forecasts, challenge, authorization and score | L1 | the record and its links |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `ai.decision` | id, class, state, question, evidence_refs, options, chosen, forecast_ids, challenge_id, request_id, size, money_kind, versions, recorded_at | `svc.ai.evals` | internal; confidential when the subject is a deal |

The chain kept by `svc.obs.audit` is the record. This table is a projection
that joins a decision to its forecasts, its challenge and its request, and
copies none of them (`Q-107`).

## 5. Brief coverage

| Capability | What this document adds to the master table |
|---|---|
| Opportunity intelligence | Section 3.3: ranking with restraint, and review of what was rejected |
| Financial intelligence | Sections 3.2 and 3.3: arithmetic in code, extraction behind reconciliation |
| Capital allocation intelligence | Section 3.3: reserves, hurdle, lower bound |

The ten attributes of each are rows of the master table in
[07](07-Intelligence-Architecture.md). Of the brief's thirteen
understandings, "What information is missing" is the first transition into
`Abstained`, "When independent validation is necessary" is the rule on the
edge into `Challenged`, and "When it should abstain" is the second
transition; all thirteen are set out in [08](08-Metacognition.md).

## 6. Controls and authorization

| Action | Level | Note |
|---|---|---|
| Frame, gather evidence, list options | L1 | |
| Forecast, simulate, record a decision | L2 | Inside a budget |
| A decision inside a pre-approved class: reject a listing, place a simulated order | L3 | Reversible; validated independently |
| A decision whose act is a material change | L4 | Challenge, then the judge |
| A decision whose act is protected: an offer, a transfer, an application | L5 | The owner signs and acts outside; the platform records the attestation |
| Loosen a limit, or change a required-evidence list or a sizing rule | L5 | Protected. Tightening a limit needs no authority (`BP4-D15`) |

Financial controls: limits and reserves are checked before a request exists;
simulated and real money are different types (`BP4-D14`); an L4 or L5 request
without a decision record is refused. Deal documents stay confidential
through every step. If the authority kernel is unreachable, everything above
L1 stops. If the ledger is unavailable, no forecast is issued and the
decision waits; it is never taken without one.

## 7. Cost and value

- **Cost drivers**: tokens for extraction, drafting and one challenge per L4
  or L5 request; the owner's reading time; rows. A valuation that reads
  200,000 tokens of documents on the balanced tier and writes 10,000 costs
  0.2 × 2 + 0.01 × 10 = 0.50 dollars by `R-25` [E]. The owner's hour is the
  larger cost.
- **Value hypothesis**: the two errors that could end the enterprise, a bad
  purchase and a false edge, are both decisions nobody challenged, resting
  on a forecast nobody scored (`R-32`).
- **Stop condition**: if over a quarter no finding and no forecast changed
  any decision in a class, that class drops to a checklist at L3. If the
  owner approves without opening the record, the number of classes that
  reach the owner is cut, as [86](86-Autonomy-Authorization.md) states.

## 8. Validation

- Existing, by name: the three tests in section 2.
- To write: `a_decision_record_missing_its_evidence_options_or_forecast_is_refused`,
  `a_decision_with_no_option_to_do_nothing_is_refused`,
  `a_size_is_computed_from_the_lower_bound_and_never_from_the_point`,
  `a_protected_request_without_a_decision_record_is_refused`,
  `a_recorded_decision_replays_from_the_log_to_the_same_choice_and_size`,
  `the_coverage_valuation_and_sizing_crates_do_not_depend_on_the_gateway`.
  The fifth replaces the substring check named in section 2.
- Measures: the share of material decisions with a complete record, target
  all; the share scored by their due date; how often a challenge changed the
  choice; the time from framing to record.
- A mutation that removes the no-action check must fail the second test; one
  that sizes from the point must fail the third.

## 9. Risks and open questions

Scenarios are developed in [97](97-Failure-Scenarios.md).

| Risk | Effect | Control |
|---|---|---|
| The lifecycle becomes ceremony | The owner stops reading; steps are bypassed | Only material classes take the full path (`Q-106`); the stop condition above |
| A decision is explained after the fact | A record that persuades and did not decide | The record is fixed before authorization; nothing written later is part of it |
| Code is trusted because it is code | An exact and wrong coverage figure | Property tests; the challenger recomputes from raw evidence |
| An extraction error enters an exact calculation | The same | Reconciliation to totals; quarantine; the source span shown beside each figure |
| Decisions are judged by their results | Good process punished for bad luck | The forecast, the option not taken and the process are scored separately |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-106 | Which classes of decision are material in Version A? The proposal: every L4 and L5 request, any spend above a threshold the owner sets, and any deal that passes screening | Owner | The class table of the authority kernel |
| Q-107 | Is the projection of the decision record owned by the evaluation service, as proposed, or by the audit service that owns the chain? | Owner, on the recommendation in [105](105-Database-Design.md) | The schema of the record |
