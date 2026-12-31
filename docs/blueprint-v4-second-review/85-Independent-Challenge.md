# 85 — Independent Challenge and Governance

A function whose only job is to find what is wrong with a proposal before it
is authorized, and which the proposers cannot change. Authorization itself is
in [86](86-Autonomy-Authorization.md); governance of the enterprise is in
[90](90-Compliance-Governance.md).

## 1. Verdict

- **Challenge exists today for investment theses and nowhere else.** The
  investment agents have an adversarial reviewer that cannot publish theses
  of its own. Nothing challenges a valuation, a financing assumption, an
  expense, or a piece of architecture. Class `IMPROVE`, priority `P1`.
- **Most of what the brief wants found is arithmetic, not opinion.** A
  coverage ratio that used projected cash flow, a backtest with a leak, a
  synergy counted twice: these are caught by deterministic checks. A model is
  used only for what a check cannot express, and its findings must cite
  evidence the proposer did not supply.
- **Independence is structural or it is nothing.** The challenger has a
  different principal, different instructions, its own read access to raw
  evidence, no write access to anything it reviews, and a score of its own.
- **The challenge function reviews this review.** Its first standing task is
  the scorecard in [99](99-Architecture-Scorecard.md), each quarter.
- **Do not build a committee.** One challenger with a checklist per class of
  proposal is the whole design in Version A.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| An adversarial reviewer that reports to a different owner and cannot publish theses | `backend/crates/agents/qip-investment-agents/src/adversary.rs` (1,170 lines) | IMPLEMENTED, TESTED | Investment theses only |
| "Whoever proposes cannot approve", checked on the roster | `backend/crates/agents/qip-investment-agents/src/manifests.rs`, `backend/crates/libs/qip-agents` | IMPLEMENTED, TESTED | |
| Evidence records with weights | `backend/crates/libs/qip-evidence` | IMPLEMENTED, TESTED | |
| A trial ledger and a deflated Sharpe ratio for strategies | `backend/crates/runtime/qip-kernel/src/falsification.rs`, `backend/crates/libs/qip-numerics/src/validation.rs` | IMPLEMENTED, TESTED | Guards against a result found by trying many |
| Mutation verification of tests; a reviewer role that must not review its own code | `.claude/rules/02-change-management.md`, `.claude/agents/` | Operating | Engineering only |
| Review of merged changes | The code host's history | **Not recorded.** 293 merged pull requests, none with a review [V, [02](02-Existing-Architecture-Audit.md) section 2.1] | The reviewer role exists in rules and prompts. The evidence that it was used does not |
| Challenge of valuations, financing, synergies, expenses or complexity | — | Absent | |

## 3. Design

```mermaid
%%{init: {"sequence": {"wrap": true, "width": 130, "actorMargin": 30}}}%%
sequenceDiagram
    participant A as Author
    participant K as Authority kernel
    participant C as Challenger
    participant E as Raw evidence
    participant O as Owner or judge
    A->>K: request with claim, evidence links, numbers
    K->>C: challenge task with the request only, not the author's reasoning
    C->>E: reads sources directly
    C->>C: runs the deterministic checks for this class
    C->>C: states at least one alternative explanation
    C-->>K: findings, each with independent evidence and a severity
    K-->>A: findings
    A->>K: withdraw, revise, or respond to each finding
    K->>O: request, findings and responses, side by side
    O-->>K: decision
    K->>C: later, the outcome, to score the challenger
```

The challenger, `svc.risk.challenge`:

| Property | How it is held |
|---|---|
| A different principal | The kernel refuses a decision where author, challenger and authorizer are not three principals |
| Its own evidence | It reads the raw layer and the ledger itself. A finding supported only by the author's summary is not a finding |
| Cannot be changed by those it evaluates | Its instructions, checklists and thresholds are owner-only files. A change to them is the protected class "changes to independent evaluation controls" |
| Cannot approve or block alone | It writes findings. The judge or the owner decides. A blocker-severity finding must be answered in writing before a decision is possible |
| Is itself scored | Each finding is later marked right, wrong or unresolved against the outcome. A challenger that never objects, or objects to everything, shows in its record |
| Does not share context | It receives the request, never the author's working notes, so that it does not inherit the author's framing |

Every challenge record has four parts, and a record missing one is refused:
the claim restated in the challenger's words; the checks run and their
results; at least one alternative explanation for the evidence; and what
would change the challenger's mind.

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.risk.challenge-recorded.v1` | `svc.risk.challenge` | request id, findings with severity and evidence links, alternatives considered | `svc.sec.authority`, the approvals inbox |
| `evt.risk.challenge-scored.v1` | `svc.risk.challenge` | finding id, verdict against the outcome | `svc.ai.evals` |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/risk/challenges/{request_id}` | The challenge record for a request | L1 | findings, responses |
| `POST /v1/risk/challenges/{request_id}/responses` | The author answers a finding | L2 | finding id, response, new evidence |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `risk.challenge` | id, request_id, challenger, claim_restated, alternatives, change_of_mind | `svc.risk.challenge` | internal |
| `risk.finding` | id, challenge_id, kind, severity, evidence_ref, response, later_verdict | `svc.risk.challenge` | internal |

## 5. Brief coverage

The brief's thirteen things to discover. `Check` is deterministic unless
marked as a reading. `Independent evidence` is what the challenger must
produce that the author did not.

| To discover | Check | Independent evidence |
|---|---|---|
| Incorrect assumptions | Every assumption in a model is a named input with a source class; an input marked [A] that drives the result by more than a stated share is flagged | The sensitivity of the result to that input |
| Hidden financial risks | The proposal is run through the enterprise risk view: liquidity after the act, leverage, covenant headroom, concentration | The stressed figures from [42](42-Financial-Risk.md) |
| Statistical errors | Sample size, multiple testing, look-ahead, survivorship, a leak between training and test | A re-run on the challenger's own split |
| AI hallucinations | Every figure and quotation in a model-written text is traced to a stored source; an untraceable one fails the document | The source passage, or its absence |
| Unreliable data | Source reliability score, age, licence, and whether a second source agrees | The second source |
| False profitability | Income net of every cost, tax and the bill-rate hurdle; a strategy's result net of fees and impact; one-off items removed | The recomputed net figure |
| Unsupported acquisition valuations | Each add-back needs a document; the multiple is compared with the market range (`R-13`, `R-14`); the price is tested against coverage at historical cash flow | The documents, or a list of add-backs without one |
| Unrealistic financing assumptions | Rate, term, fees and equity are compared with the programme's published rules (`R-08`, `R-55`, `R-56` and `R-58` to `R-65`) and with a quoted term sheet when one exists | The rule or the quote |
| Inflated business synergies | A synergy counts only with a named owner, a date, a cost to achieve, and no double counting across initiatives | The initiative ledger |
| Engineering regressions | The judge's tests, which the author cannot edit; mutation checks on new tests | The test output |
| Inappropriate investments | Mandate, pool limits, licence and legal fences; anything outside the stated thesis | The limit that would be breached |
| Unnecessary expenses | The value-of-information record for the spend; whether a decision changed because of it | The ledger of decisions touched |
| Excessive complexity | A proposal that adds a service, a crate, a dependency or a technology must name the simpler baseline it beat, with the measurement | The baseline's result |

The brief's three further requirements are structural: require independent
evidence (section 3, "its own evidence"); evaluate alternative explanations
(the third part of every record); and protect the challenge function from
modification by agents it evaluates (section 3, "cannot be changed").

## 6. Controls and authorization

| Action | Level | Note |
|---|---|---|
| Run a challenge | L1 | It reads and computes |
| Answer a finding | L2 | The author's response is recorded beside the finding |
| Change a checklist, a threshold or the challenger's instructions | L5 | Protected: changes to independent evaluation controls |
| Skip a challenge for an L4 or L5 request | Not possible | The kernel has no such transition |

The challenger holds no credential that acts, no write access to the things
it reviews, and no grant to spend beyond its own model budget.

## 7. Cost and value

Cost: one model call per L4 or L5 request on a different tier or with
different instructions from the author, plus the deterministic checks, which
are nearly free. Requests at those levels are few in Version A. Value: the
most expensive errors in this enterprise are a bad purchase and a false
edge, and both are assumptions nobody attacked. Stop condition: if after two
quarters the challenger's findings are right less often than a coin, its
checklist is rewritten before its findings are shown again.

## 8. Validation

- `a_decision_is_refused_when_challenger_and_author_are_the_same_principal`
- `a_finding_without_independent_evidence_is_rejected`
- `a_challenge_record_without_an_alternative_explanation_is_rejected`
- `an_agent_cannot_edit_the_checklist_it_is_reviewed_against`
- `a_blocker_finding_without_a_written_response_prevents_a_decision`
- Planted errors: each quarter a proposal with a known defect of each of the
  thirteen kinds is submitted, and the share caught is reported in
  [98](98-Performance-Metrics.md).

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| The challenger and the author are the same model with the same blind spots | Agreement that means nothing | Deterministic checks first; different instructions and no shared context; planted errors measure it |
| Challenge becomes ritual | Findings nobody reads | Findings are scored against outcomes; the owner sees the challenger's record |
| The challenger is used to delay decisions | Paralysis | It cannot block alone, and each request has a deadline |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-18 | Should the challenger run on a different model vendor from the author where one is admitted, so that their errors are less correlated? | Owner, with `Q-09` | Phase 2 |
| Q-19 | Who challenges a decision the owner makes against the challenger's findings? The proposal is: nobody; it is recorded and reviewed at the quarter | Owner | Phase 2 |
