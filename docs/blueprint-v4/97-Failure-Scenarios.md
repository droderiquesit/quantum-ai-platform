# 97 — Failure Scenarios

Eighty-eight ways this platform, its owner or a business it helped buy can
be hurt, each with the ten attributes the brief asks for, and an honest
account of twelve months without revenue. The measures that watch for
these are in [98](98-Performance-Metrics.md); recovery procedures are in
[92](92-Disaster-Recovery.md).

## 1. Verdict

- **The existing design is strongest where failure costs least.** The
  repository has 22 runbooks and deep tests for market, limit and
  reconciliation failures on simulated money. It has nothing for the
  failures that could reach the owner's own assets: a guarantee, an
  overpayment, a licence breach, a leaked seller document.
- **Two of the most serious failures have already happened.** Mission
  drift (`F88`) and documents that describe more than the code does
  (`F86`) are observed, not hypothetical
  ([02](02-Existing-Architecture-Audit.md),
  [03](03-Gap-Analysis.md)). A third, complexity that one person cannot
  safely change (`F69`), is likely on the present course.
- **In Version A a market crash costs nothing, and the table says so.**
  Money is simulated. Rating simulated loss as severe would hide the
  scenarios that are.
- **The worst financial outcomes all pass through an act only the owner can
  take.** Every existential row in the acquisition group follows a
  signature or an approach to investors. That is why those acts stay at
  `L5` and why `OD-02` blocks everything behind it.
- **The platform survives twelve months without revenue only by being
  cheap and owing nothing.** Section 3.3 gives the arithmetic and the
  checkpoints. Class `ADD`, priority `P0`.

## 2. What exists today

| Thing | Path | State |
|---|---|---|
| Runbooks, including disaster recovery, kill switch, limit breach and reconciliation break | `docs/operations/` (22 files) | DOCUMENTED |
| A kill switch that trips without authority and clears only with an operator | `backend/crates/services/qip-risk-engine/src/autonomy.rs` | IMPLEMENTED, TESTED |
| A survival floor | `backend/crates/services/qip-survival` | IMPLEMENTED, TESTED |
| Game-day records and restore verification | `backend/crates/services/qip-release-assurance` | IMPLEMENTED, TESTED, never run against a deployment |
| Stop rules by phase | Blueprint v14.0 sections 60.1 and 63 | DOCUMENTED |
| Any scenario about an acquisition, a lender, a guarantee, an owned business or the owner's own capacity | — | Absent |

## 3. Design

### 3.1 How to read the table

Probability is the reviewer's judgement [A] of the chance in a year, in the
state where the scenario can occur; conditions are stated in the cell.

| Class | Chance in a year |
|---|---|
| Rare | Under 2% |
| Unlikely | 2% to 10% |
| Possible | 10% to 33% |
| Likely | 33% to 66% |
| Expected | Over 66% |

| Severity | Meaning |
|---|---|
| S1 | Nuisance |
| S2 | Minor: days of work, or less than a month's budget |
| S3 | Material: weeks of work, or several months' budget |
| S4 | Severe: a pool, a deal or months of work lost |
| S5 | Existential: personal assets, legal jeopardy, or the end of the platform |

`Automated response` is what software may do alone; it is always a
tightening. `Escalation` says who is told and how fast: "Digest" is the
weekly summary. `Maximum tolerable disruption` is how long the condition
may last before lasting harm.

### 3.2 The response path

```mermaid
flowchart TB
    D["Detection: a measure crosses a threshold"] --> C{"Can software tighten alone?"}
    C -->|"yes"| T["Automated response: stop, quarantine, demote, hold"]
    C -->|"no"| E["Escalation"]
    T --> E
    E --> O{"Owner needed now?"}
    O -->|"yes"| P["Push to the approvals inbox, with exposure first"]
    O -->|"no"| W["Weekly digest"]
    P --> R["Recovery, recorded step by step"]
    W --> R
    R --> L["Lesson with evidence and an expiry"]
    L --> PV["Prevention updated; a test that would have caught it"]
```

No automated response loosens anything, spends money, or contacts anyone.

### 3.3 Twelve months without revenue

The brief asks how the platform survives twelve months without generating
revenue. It survives if two things hold: it costs little enough that the
owner would pay for the research alone, and it has taken on nothing that
must be paid whether or not income arrives.

| Monthly budget ([93](93-FinOps.md)) | Cost of twelve months | What runs |
|---|---|---|
| $100 | $1,200 | One host, small-tier models, no paid data |
| $250 (recommended, `OD-06`) | $3,000 | Version A as designed |
| $500 | $6,000 | Version A with one paid data trial |
| $1,000 | $12,000 | Early Version B; not justified without income |
| The November plan's $940 to $1,290 (`R-31`) | $11,280 to $15,480 | The deployment v14.0 itself deferred |

```mermaid
flowchart TB
    M0["Month 0: budget set, stop rules written"] --> M3["Month 3: no customer and no prize?"]
    M3 -->|"none"| A3["Stop building products; keep research and acquisition screening"]
    M3 --> M6["Month 6: still none?"]
    A3 --> M6
    M6 -->|"none"| A6["Drop one budget scenario; the owner decides what pauses that is off the path to first income"]
    M6 --> M9["Month 9: still none?"]
    A6 --> M9
    M9 -->|"none"| A9["Lowest scenario; data and knowledge preserved, nothing new built"]
    M9 --> M12["Month 12: owner decides"]
    A9 --> M12
    M12 --> K["Continue as a research tool at the lowest scenario"]
    M12 --> S["Shrink to an archive"]
    M12 --> X["Close: export, cancel renewals, keep the record"]
```

The month-three and month-twelve rules are v14.0's own (section 63); the
steps between are added here so the decline is gradual and decided in
advance. Four things are never done to survive: borrowing to pay running
cost; drawing on Protected reserves; lowering the hurdle; and trading real
money to earn the cost back. Each converts a small certain loss into a
large uncertain one.

What the cash table leaves out is the larger cost: the owner's hours
([73](73-Opportunity-Cost.md)). The checkpoints above therefore also ask
whether the hours spent since the last one were worth more than their best
other use.

### 3.4 Summary of the scenarios

Counted from the rows by `bp4.py failures` and checked by `bp4.py check`.

<!-- failstats:begin -->
88 scenarios. Each is counted at the first probability class and the first severity its row states, which is its state in Version A where a row gives two.

| Probability | S1 | S2 | S3 | S4 | S5 | Total |
|---|---|---|---|---|---|---|
| Rare | 0 | 0 | 0 | 0 | 2 | 2 |
| Unlikely | 0 | 0 | 2 | 6 | 2 | 10 |
| Possible | 1 | 4 | 14 | 16 | 5 | 40 |
| Likely | 0 | 12 | 11 | 4 | 1 | 28 |
| Expected | 0 | 1 | 6 | 0 | 1 | 8 |
| Total | 1 | 17 | 33 | 26 | 11 | 88 |

Existential (S5): F08, F16, F17, F19, F20, F35, F60, F64, F69, F78, F88.

Severe or existential and at least likely: F25, F58, F69, F75, F85, F88.
<!-- failstats:end -->

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.ops.incident-opened.v1` | `svc.obs.telemetry` | incident id, scenario id, detection measure, severity, automated response taken | The approvals inbox, `svc.eng.healing` |
| `evt.ops.incident-closed.v1` | `svc.obs.telemetry` | incident id, recovery steps, duration, lesson id, test added | `svc.know.memory` |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/ops/incidents` | Open and past incidents | L1 | scenario, severity, period |
| `GET /v1/ops/scenarios` | This register as data, with last drill date | L1 | — |
| `POST /v1/ops/drills` | Record a drill of one scenario | L3 | scenario id, result, gaps found |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `ops.scenario` | id, name, probability, severity, detection_measure, last_drill_at | `svc.obs.telemetry` | internal |
| `ops.incident` | id, scenario_id, opened_at, closed_at, response, recovery, lesson_id | `svc.obs.telemetry` | internal |
| `ops.drill` | id, scenario_id, at, result, gaps | `svc.obs.telemetry` | internal |

## 5. Brief coverage

### 5.1 The scenarios the brief names

| The brief names | Rows |
|---|---|
| Market crashes | `F01`, `F03` |
| Strategy failures | `F02`, `F04`, `F07` |
| Customer losses | `F22` |
| Failed acquisitions | `F13`, `F14`, `F15` |
| Excessive acquisition debt | `F17`, `F20` |
| Failed refinancing | `F19` |
| Integration failures | `F24`, `F25`, `F29` |
| Business revenue decline | `F23` |
| Loan covenant violations | `F18` |
| Unexpected capital calls | `F10` |
| Fraudulent financial statements | `F16` |
| Invalid market data | `F05`, `F06` |
| Data poisoning | `F36`, `F37`, `F55` |
| Account suspension | `F38` |
| Subscription failures | `F39`, `F40` |
| Model hallucinations | `F48` |
| Agent failures | `F51`, `F52`, `F53` |
| Software regressions | `F59`, `F60` |
| Provider outages | `F49`, `F65` |
| Cloud failures | `F62`, `F63`, `F64` |
| Reconciliation errors | `F73`, `F79` |
| Excessive operating expenses | `F74`, `F56`, `F71` |
| Regulatory changes | `F77`, `F78` |
| Loss of institutional knowledge | `F83`, `F84` |

### 5.2 Markets and strategies

| ID | Scenario | Probability | Severity | Financial impact | Operational impact | Detection | Prevention | Automated response | Escalation | Recovery | Maximum tolerable disruption |
|---|---|---|---|---|---|---|---|---|---|---|---|
| F01 | Market crash: listed assets fall 30% or more | Possible in any year | S2 in Version A; S4 with real money | A: none, money is simulated. Later: up to the investment pools | Strategies stop; scores fall | Drawdown and volatility limits on the simulated book | Loss floors per pool; no leverage | New risk stops; all strategies to shadow at 20% below peak (v14.0 section 63) | Owner, same day | Review which strategies behaved as modelled; resume rung by rung | Indefinite in simulation; one trading day with real money |
| F02 | Strategy failure: a strategy that passed its tests loses once observed forward | Expected | S2 | A: none. Later: its envelope | One strategy retired | Forward score against its backtest; the trial ledger | Deflated statistics; out-of-sample gates; small first size | Demote one rung; cut its envelope | Digest | Retire or refit; record the lesson | One evaluation period |
| F03 | All strategies fail together in a change of regime | Possible | S3 | A: none. Later: several envelopes at once | The investing plane idles | Correlation of strategy losses; a regime detector | Limits on common factors, not only on positions | All strategies to shadow | Owner, same day | Re-test each against the new regime | Weeks |
| F04 | Simulator optimism: simulated fills and costs are better than a market would give | Likely | S3 | A: none. Later: every strategy overstated at first real use | False confidence in every score | Simulated fills against observed quotes | Pessimistic costs and slippage; a shadow period against live quotes | Flag strategies whose edge is smaller than the cost error | Digest | Recalibrate the simulator; re-score | Until before any real-money decision |
| F05 | Invalid market data reaches a decision | Likely | S2 | A: none. Later: a wrong trade | A wrong simulated decision; polluted scores | Range, staleness and cross-source checks at ingest | Two sources for anything a decision uses | Quarantine the record; mark dependent decisions | Digest | Replay from clean data | One cycle |
| F06 | A feed stops silently and stale data is read as fresh | Likely | S2 | A: none | Decisions on old facts | A freshness target per feed; gap detection | Every record carries its knowable time, checked at read | Stop decisions that depend on the feed | Digest | Backfill; replay | One hour intraday; one day otherwise |
| F07 | Look-ahead leakage inflates a backtest | Likely | S3 | A: none. Later: capital sent to a strategy with no edge | A false result enters the record | Point-in-time audit; tests with shifted time | Features readable only at their knowable time | Invalidate the result and what cites it | Digest | Re-run on clean features | Before any promotion |
| F08 | The paper boundary is breached and an order reaches a real venue | Rare | S5 | Unbounded in principle | Everything stops | A venue credential read where none should exist; boundary tests | Three structural layers; no venue credential exists in Version A | Stop switch; revoke the credential | Owner, immediately | Investigate from the log; redesign before restart | Zero |
| F09 | The owner trades by hand on the platform's research and loses | Possible, after `OD-08` | S3 | The size of the owner's own trade | Trust in the platform falls | The owner's attested trades against the advice | Advice carries its score history and the cash comparison | None: the platform did not trade | Owner | Score the advice; lower its rung | Not applicable |
| F10 | Unexpected capital calls on a fund commitment exceed liquid funds | Unlikely, once a commitment exists | S4 | Default penalties on the commitment | A forced sale elsewhere | Unfunded commitments against a call reserve inside Long-term investment capital (`EL-10`) | Commitments counted as debt from signing; the call reserve filled first. Protected reserves are never the source | Alert; propose a funding plan | Owner, within the notice period | Fund from the call reserve; lower future commitments | The call's notice period |
| F11 | Concentration: one position, sector or counterparty dominates | Possible | S3 | A: none. Later: a pool | Hidden fragility | Concentration measures across pools | Limits by issuer, sector and counterparty | Block additions; propose reductions | Digest | Rebalance over time | One review cycle |
| F12 | A quantum result is reported as a benefit when it is noise | Likely if unchecked | S2 | Wasted compute and attention | A false capability claim | The classical baseline run every time (ADR 0006) | Research-only status (`BP4-D13`) | Mark the result unproven | Digest | Withdraw the claim | Not time-critical |

### 5.3 Acquisition and financing

Every row here applies only once the owner pursues or owns a business.

| ID | Scenario | Probability | Severity | Financial impact | Operational impact | Detection | Prevention | Automated response | Escalation | Recovery | Maximum tolerable disruption |
|---|---|---|---|---|---|---|---|---|---|---|---|
| F13 | Failed acquisition: a deal dies after diligence money is spent | Expected, once deals are pursued | S3 | Diligence and adviser fees (`R-19`, `R-42`) | Months of the owner's time | Stage and spend per case | Kill early at hard screens; a spend cap per stage | Stop spend on the case | Owner | Record the reason; reopen only if it changes | Not applicable |
| F14 | The search ends with nothing bought | Likely (`R-16`, `R-17`) | S3 | Everything spent on the search | The acquisition plane has no product | The stop date and spend of `Q-47` | A thesis with falsifiers; a budget set in advance | Report at the stop date | Owner | Replace the thesis or close the search | The stop date |
| F15 | Overpayment: earnings do not verify after closing | Possible, per deal | S4 | The overpayment plus weaker coverage ([49](49-Business-Valuation.md)) | A business that cannot pay both the owner and the bank | Post-close earnings against verified pre-close earnings | Only verified earnings in the model; a quality-of-earnings report | Alert at the first shortfall | Owner, lender, counsel | Claims under the purchase agreement; restructure | One quarter |
| F16 | Fraudulent financial statements from a seller | Unlikely, per deal | S5 | Up to the price and the guarantee | Litigation | Bank records against returns against statements | Documents the seller does not control; escrow and warranties through counsel | Flag every inconsistency; stop the case | Owner and counsel | Walk away before closing; legal remedies after | Zero before closing |
| F17 | Excessive acquisition debt: coverage falls below one | Possible, per leveraged deal | S5 | The guaranteed amount ([55](55-Acquisition-Financing.md)) | The business consumes the owner's income | Coverage, monthly | Structures rejected unless they survive seven stresses | Alert; a cash plan | Owner, lender | Renegotiate; inject equity; sell | One month |
| F18 | Loan covenant violations | Possible, per leveraged deal | S4 | Fees, a higher rate, or acceleration | The lender gains control | Covenant headroom, monthly | Headroom as a limit in the risk plane | Alert before the test date | Owner, lender | A waiver or amendment through the lender | Before the test date |
| F19 | Failed refinancing of a seller note or balloon | Possible, where a structure needs it | S5 | The balance due | Default on the note | Months to maturity against available terms | Reject structures that need refinancing to pass | Alert twelve months ahead | Owner, lender, seller | Extend with the seller; sell | Twelve months before maturity |
| F20 | A personal guarantee is called | Unlikely, per guaranteed loan | S5 | The guaranteed amount, from personal assets | The loss Lock 2 exists to prevent | Default notices; the coverage trend | `OD-02`; a written cap (`Q-30`); exposure shown first | None possible | Owner and counsel | A workout with the lender | Zero |
| F21 | Interest rates rise on floating debt | Possible | S3 | Debt service up by the rate change | Coverage erodes | The rate against the stress grid | Stress at the next step up before signing | Recompute coverage; alert | Owner | Refinance or fix through the lender | One quarter |
| F22 | Customer losses: the largest customer leaves after the change of owner | Possible, per deal | S4 | That customer's margin | Revenue and morale fall | Revenue by customer, monthly | The concentration screen; contract terms read in diligence | Alert; recompute coverage | Owner | A retention plan; replace the revenue | One quarter |
| F23 | Business revenue decline after purchase | Possible, per deal | S4 | Lost margin; covenant pressure | Cost cuts; distraction | Revenue against the pre-close baseline | A purchase that survives a 20% decline | Alert at set thresholds | Owner; lender if covenants are near | A turnaround plan with baselines | One quarter |
| F24 | Integration failures: systems and processes break after closing | Likely, per deal | S3 | Rework; lost revenue | Staff confusion; errors reach customers | A day-one checklist; error and complaint counts | Change nothing in the first hundred days that is not broken | Pause initiatives | Owner | Roll back; re-plan | One month |
| F25 | Key employees leave after the purchase | Likely, per deal | S4 | Replacement cost; lost customers | Knowledge and relationships leave | Retention; who holds which customer | Stay agreements through counsel; documented processes | Alert on a notice | Owner | Hire; redistribute work | Weeks |
| F26 | The seller breaches the transition or competes | Unlikely | S3 | Lost customers; legal cost | Transition knowledge is lost | The seller's availability; customer contact | Non-compete and transition terms through counsel; part of the price deferred | Alert | Owner, counsel | Enforce the agreement | Weeks |
| F27 | Undisclosed liabilities surface after closing | Possible, per stock purchase | S4 | The liability | Cash and attention | Notices; lien and tax searches repeated after closing | An asset purchase where possible; warranties, indemnity, escrow | Alert; reserve cash | Owner, counsel, accountant | An indemnity claim | One month |
| F28 | Working capital is short at closing | Possible, per deal | S3 | The shortfall, in cash on day one | A business starved in its first month | Working capital against the peg | A peg in the agreement; a line of credit | Alert | Owner, lender | Draw the line; adjust the price per the agreement | Two weeks |
| F29 | An automation initiative breaks an owned company's operations | Possible, per initiative | S3 | Lost revenue; refunds | Customers see errors | Error rates and complaints against baseline | Shadow mode first; a rollback for every change | Roll back | Owner; the company's manager | Restore the manual process | One day |
| F30 | A dispute over an earn-out | Possible, where one exists | S3 | The disputed amount; legal cost | A hostile seller during transition | Earn-out measures tracked monthly and shared | Simple, auditable measures through counsel | None | Owner, counsel | The agreement's dispute process | One quarter |
| F31 | A lender withdraws before closing | Possible, per deal | S3 | Sunk diligence cost; a deposit if one is at risk | The deal is delayed or lost | Lender milestones | Two lenders in process; a financing condition in the offer | Alert | Owner | The second lender; extend exclusivity | Weeks |
| F32 | A dispute with a co-investor or partner | Unlikely | S4 | Legal cost; a forced sale | Deadlock | Reserved matters and votes tracked | Governance terms through counsel before money moves | None | Owner, counsel | The agreement's deadlock terms | One quarter |
| F33 | A seller's confidential documents leak | Unlikely | S4 | Damages under the confidentiality agreement | Reputation with brokers | Access logs; checks on outputs | Classification at intake; encrypted storage; approved model tiers only (`OD-12`) | Revoke access; preserve logs | Owner, counsel | Notify as the agreement requires | Zero |
| F34 | Unlawful collection: a source is used against its terms | Possible if unchecked | S4 | Account loss; a legal claim | A channel closes | A channel without a licence record emits nothing | A licence record before use; no collection from marketplaces ([48](48-Business-Discovery.md)) | Disable the channel | Owner | Delete the data; rely on the owner's own reading | Zero |
| F35 | Investment is solicited without a valid exemption | Rare, by design | S5 | Rescission; penalties; personal liability | Fundraising barred | Any draft marked for distribution beyond the owner | No sending capability; `OD-14`; securities counsel before any approach | Refuse the request | Owner, securities counsel | Counsel-led remediation | Zero |

### 5.4 Data, accounts and identity

| ID | Scenario | Probability | Severity | Financial impact | Operational impact | Detection | Prevention | Automated response | Escalation | Recovery | Maximum tolerable disruption |
|---|---|---|---|---|---|---|---|---|---|---|---|
| F36 | Data poisoning: hostile or wrong content enters the knowledge base | Likely | S3 | Decisions on false facts | Polluted knowledge and scores | Source trust scores; contradiction checks; provenance | The raw layer is immutable; two sources for decisive facts | Quarantine the source; mark dependents | Digest | Rebuild derived layers from raw | One day |
| F37 | Prompt injection in a mail, listing or document steers an agent | Unlikely to succeed; attempts are expected | S4 | Whatever the agent's tools could reach | Loss of trust in agent output | Guard verdicts; tool calls outside a task's declared set | Outside text is data; tools scoped per task; protected acts only through the kernel | Block the call; quarantine the content | Owner if a tool call was made | Review the trace; narrow the scope | Zero |
| F38 | Account suspension by a provider | Possible | S4 | Lost prepaid balances; switching cost | Models, hosting, mail or a marketplace stops | Provider status; authentication failures | Terms read and kept; a second provider for models and hosting; exports | Fail over where a second exists | Owner, same day | Appeal; migrate | Three days for models; one day for hosting |
| F39 | Subscription failures: a renewal lapses or a payment fails | Likely | S2 | A late fee; a lost rate | A feed or tool stops | The renewals calendar; payment failure notices | A renewal notice event; one payment method with headroom | Alert thirty and seven days ahead | Owner | Renew, or let it lapse on purpose | Seven days |
| F40 | A vendor changes its price or licence during use | Likely | S2 | The increase | Re-evaluation; perhaps migration | Terms watched for change; invoices against expected | An exit path recorded at adoption | Flag at the next invoice | Digest | A value-of-information review; switch | One renewal period |
| F41 | Data licensed for research is used commercially | Possible if unchecked | S4 | Licence fees; damages | A product withdrawn | A licence class on every dataset; lineage from product to source | Licence checked before use, enforced in the catalogue | Block the build | Owner | Remove the data; re-license | Zero |
| F42 | Entity resolution merges two different companies | Likely | S2 | A wrong screen result | Wrong facts attached to a case | Merge confidence; contradiction alerts | Low-confidence merges wait for review; merges are reversible | Split on contradiction | Digest | Re-resolve; replay | One day |
| F43 | The knowledge graph asserts facts that are no longer true | Likely | S3 | Decisions on expired facts | Stale reasoning | Validity intervals; facts past their review date | Every fact has a source, a valid time and a review date | Demote expired facts | Digest | Re-verify from sources | One week |
| F44 | A custom feed drifts after an upstream change | Likely | S2 | A wrong derived value | Silent error | Schema and distribution checks per feed | Contracts on inputs; a canary record | Disable the feed | Digest | Repair the extractor; backfill | One day |
| F45 | Access to the alert mailbox is lost | Possible | S2 | None directly | The main sourcing channel stops | The arrival rate of mail | A dedicated mailbox with recovery set by the owner | Alert on silence | Owner | Recover the account | One week |
| F46 | A credential leaks into the repository, a log or a prompt | Possible | S4 | Abuse of the account | Rotation and audit | Secret scanning; provider alerts | No secrets in code or prompts; short-lived tokens; the repository is public (`OD-10`) | Revoke where the provider allows it | Owner, immediately | Rotate; review access logs | One hour |
| F47 | The owner loses the approval device or key | Possible | S3 | None | No protected act can be approved | Failed approvals | A second registered key kept offline; recovery tested yearly | None: recovery is manual by design | Owner | Enrol a new key with the offline one | One week |

### 5.5 Models and agents

| ID | Scenario | Probability | Severity | Financial impact | Operational impact | Detection | Prevention | Automated response | Escalation | Recovery | Maximum tolerable disruption |
|---|---|---|---|---|---|---|---|---|---|---|---|
| F48 | Model hallucinations: an invented figure or source in a memo | Expected | S3 | A decision on fiction | Trust | Every figure must resolve to a stored fact; citation checks | Models read, code computes (`BP4-D07`) | Reject the output | Digest; the owner if a memo was issued | Reissue; record the pattern | Before any memo is read |
| F49 | A model provider is unavailable | Likely | S2 | None | Reading and drafting pause | Error rates at the gateway | A second provider admitted per role; queues | Fail over or wait | Digest | Drain the queue | One day |
| F50 | A model changes behaviour or is withdrawn | Expected | S3 | Re-evaluation cost | A silent change in quality | Pinned evaluation sets run on every model change | Models admitted per role with a recorded evaluation | Hold the old model while it exists; block the new one | Digest | Re-admit after evaluation | Two weeks |
| F51 | Agent failures: a loop or runaway task burns budget | Likely | S2 | Up to the task's budget | Work stalls | Spend and step counters per task | Budgets stop work (`BP4-D11`); delegation depth of one (`BP4-D23`) | Kill at the limit | Digest | Fix the task definition | One hour |
| F52 | Proposer and challenger share a blind spot | Likely | S3 | A bad proposal passes | False assurance | Challenges that later proved wrong or missing | A different method for the challenger; scored challenges ([85](85-Independent-Challenge.md)) | Lower trust in the pair | Digest | Change the challenger's method | One quarter |
| F53 | An agent attempts an act above its authority | Possible | S1 when refused; S4 had it succeeded | None when refused | A refused request in the record | Refusals at the authority kernel | The agent holds no credential for the act; the kernel is the only path | Refuse; lower the agent's rung | Owner if repeated | Review the agent's instructions | Zero |
| F54 | An evaluation set leaks into prompts or tuning | Possible | S3 | Wrong model choices | Inflated scores | Score jumps without a method change | Held-out sets stored apart; rotation | Invalidate the scores | Digest | A new held-out set | One month |
| F55 | A wrong lesson is stored as institutional memory | Likely | S3 | Repeated bad decisions | Error compounds | Lessons re-tested against later outcomes | A lesson is a hypothesis with evidence and an expiry | Expire unverified lessons | Digest | Retract; trace the decisions that used it | One quarter |
| F56 | Model spend grows faster than output | Likely | S2 | Over budget | Work stops at the ceiling | Cost per unit of work, weekly ([93](93-FinOps.md)) | Smaller context per session; caching; tier routing | Stop at the ceiling | Owner at 80% | Reduce context; re-route | One week |
| F57 | A confidential document is sent to a model tier that retains data | Possible if unchecked | S4 | A breach of a confidentiality agreement | Deals at risk | Classification against tier at the gateway | The gateway refuses a class a tier is not approved for (`OD-12`) | Refuse the call | Owner | Notify as the agreement requires | Zero |
| F58 | The owner approves without reading | Likely | S4 | Whatever was approved | The control exists only on paper | Time to approve; approvals per day | Few, short requests; exposure first; a cooling period for the largest | Slow the queue when approvals come too fast | Owner; an adviser for large acts | Review recent approvals | Not applicable |

### 5.6 Engineering and infrastructure

| ID | Scenario | Probability | Severity | Financial impact | Operational impact | Detection | Prevention | Automated response | Escalation | Recovery | Maximum tolerable disruption |
|---|---|---|---|---|---|---|---|---|---|---|---|
| F59 | Software regressions from an automated change | Expected | S3 | Rework | A broken capability | The gates; canary comparison after release | Small changes; mutation-verified tests; one-step rollback | Roll back | Digest | Fix forward with a test that fails first | One day |
| F60 | An agent weakens a control it is subject to | Possible | S5 | Everything the control protected | No control can be trusted | Changes to guards, limits or tests are flagged | Control code changes only at `L5`; a test cannot be deleted to pass | Block the change | Owner | Restore; audit what ran meanwhile | Zero |
| F61 | A dependency is compromised | Possible | S4 | Credential theft; data loss | Rebuild from known-good | Advisories; lockfile changes | The allow-list (ADR 0109); pinned versions (`R-24` shows the risk is real) | Block the build | Owner | Rotate secrets; rebuild | One day |
| F62 | Cloud failures: the single Version A host is lost | Possible | S3 | A replacement host | Everything is down | An external uptime check | Backups off the host; a rebuild script; state in one database | None on one host | Owner | Rebuild and restore | One day |
| F63 | The database is corrupted | Unlikely | S4 | Work since the last good backup | The system of record is untrusted | Integrity checks; chain verification | Point-in-time recovery; the event log as a second record | Stop writes | Owner | Restore; replay the log | One day |
| F64 | A backup exists but cannot be restored | Possible | S5 | Total loss of history | No recovery | A restore test every month | Restores are tested, not assumed; two locations | Alert on a failed test | Owner | Fix it before it is needed | Zero for an untested backup |
| F65 | Provider outages: the code host or pipeline is down | Likely | S2 | None | No changes ship | Provider status | A complete local clone; gates that run locally | Queue changes | Digest | Push when it returns | Three days |
| F66 | The event log has a gap or its chain breaks | Unlikely | S4 | An audit that cannot be relied on | Decisions cannot be reproduced | Chain verification on a schedule | Append-only storage; the outbox pattern | Stop decisions until explained | Owner | Reconstruct from sources; mark the gap permanently | Zero for an unexplained gap |
| F67 | Clock errors corrupt time-ordered records | Unlikely | S3 | Wrong backtests | Point-in-time answers are wrong | Monotonicity checks; time-source monitoring | One time source; knowable time stamped at ingest | Reject out-of-order writes | Digest | Re-stamp from source times where recorded | One day |
| F68 | The single host is saturated | Possible | S2 | A larger host | Slow jobs; missed schedules | Utilization and queue depth | Jobs are bounded and prioritized | Shed low-priority jobs | Digest | Resize; a trigger for Version B | One week |
| F69 | Complexity collapse: one person can no longer change the codebase safely | Likely on the present course | S5 | Years of work stranded | Every change breaks something else | Lead time and failure rate of changes; session start cost | Tiered checks (`BP4-D05`); the cap on new crates (`BP4-D04`) | Add no crate while the measures worsen | Owner | Connect or simplify before adding | One quarter |
| F70 | The pipeline's time and cost block delivery | Likely | S2 | Pipeline minutes | Slow feedback | Minutes per change | Run only the gates a change touches; caching | None | Digest | Split and prune suites | One week |
| F71 | Enterprise infrastructure is provisioned by mistake | Possible | S4 | A large cloud bill | Clean-up | Billing alerts; drift detection | A budget with a hard stop; the plan shown before any apply | Alert at thresholds | Owner, same day | Destroy by plan, with approval | One day |
| F72 | The command center is unreachable when an approval is needed | Possible | S2 | A missed window | A protected act waits | A synthetic check of the approval path | An approval never times out into yes; a second device | Hold the request | Owner | Approve later or let it expire | The request's own deadline |

### 5.7 Finance, governance and compliance

| ID | Scenario | Probability | Severity | Financial impact | Operational impact | Detection | Prevention | Automated response | Escalation | Recovery | Maximum tolerable disruption |
|---|---|---|---|---|---|---|---|---|---|---|---|
| F73 | Reconciliation errors: the books disagree with a statement | Likely | S3 | Decisions on wrong balances | Allocation stops | Daily reconciliation | Double entry; the statement is the authority | Freeze the affected pool | Owner if unresolved in three days | Find and post the correcting entry | Three days |
| F74 | Excessive operating expenses | Likely | S3 | The overrun | Work stops at the ceiling | Spend against budget, daily | Ceilings that stop work; the renewals calendar | Stop at the ceiling | Owner at 80% | Cut to the next scenario down | One month |
| F75 | Twelve months pass with no revenue | Likely | S4 | Twelve months of cost (section 3.3) | The purpose is in question | The calendar | Stop rules set in advance (v14.0 section 63) | Report at each checkpoint | Owner | Continue, shrink or close, on evidence | Twelve months |
| F76 | A tax liability was not set aside | Possible | S3 | The tax, interest and penalties | Cash strain | The set-aside against the estimated liability | A tax sub-account in Protected reserves; an accountant (`OD-13`) | Propose a top-up | Owner, accountant | Pay; adjust the rate | The filing date |
| F77 | Regulatory changes: lending, securities, data or model rules change | Expected | S3 | Rework; a structure no longer available | A design assumption breaks | Rules re-read on a schedule, with dates | Rules are dated data, not constants ([55](55-Acquisition-Financing.md)) | Mark dependent results stale | Digest; the owner if a live case depends on it | Re-evaluate the cases | Before the next dependent decision |
| F78 | An activity turns out to need a licence the owner lacks | Possible | S5 | Penalties; unwinding | The activity stops | A register of activities against licence rules | No managing of other people's money (v14.0 section 50.2); counsel before any new activity | Refuse the activity | Owner, counsel | Stop; remediate with counsel | Zero |
| F79 | Simulated and real money are confused in a report | Possible | S4 | A decision on money that does not exist | Trust in every number | Types and labels checked at render | Different types for the two (`BP4-D14`); the label on every surface | Refuse to render an unlabelled figure | Digest | Correct and reissue | Zero |
| F80 | A fraudulent invoice or payment request reaches the owner | Possible | S4 | The payment | Shaken trust | Payee and amount against the cost ledger and renewals | Instructions prepared only for known payees; changed bank details verified by another channel | Flag unknown payees | Owner | The bank's recall process | Zero |
| F81 | An owned business is under-insured | Possible | S4 | The uninsured loss | Operations stop after an event | A policy register against exposures | An insurance review in diligence and yearly | Alert on expiry | Owner, an insurance broker | Buy cover | Thirty days |
| F82 | Personal and business money are mixed | Possible | S3 | Tax and liability problems | Books that cannot be trusted | Transactions that cross the perimeter | Separate accounts; the perimeter of `Q-41` | Flag the transaction | Owner, accountant | Reclassify with the accountant | One month |

### 5.8 People and knowledge

| ID | Scenario | Probability | Severity | Financial impact | Operational impact | Detection | Prevention | Automated response | Escalation | Recovery | Maximum tolerable disruption |
|---|---|---|---|---|---|---|---|---|---|---|---|
| F83 | Loss of institutional knowledge: why a decision was made cannot be recovered | Likely | S3 | Rework; repeated mistakes | Slow, fearful change | Decisions without a record; questions the record cannot answer | Decision records; the event log; lessons with evidence | None | Digest | Reconstruct it and write it down | One quarter |
| F84 | The owner is unavailable for weeks | Possible | S4 | Missed obligations of an owned business | No protected act can happen | Days since the owner's last action | The platform is safe when idle; a named deputy for an owned business | Hold everything; no new risk | The deputy, if one is named | Resume on return | Indefinite for the platform; days for an owned business |
| F85 | The owner's time is exhausted | Likely | S4 | Poor decisions; abandonment | Everything slows | Owner-hours a week | A cap on requests; fewer things in flight | Shrink the queue | Owner | Cut scope | Weeks |
| F86 | Documents describe things the code does not do | Expected (already observed) | S3 | Decisions on a false picture | Misplaced confidence | Claims checked against code by script | Four truths kept apart; counts by command, not by number | Fail the document gate | Digest | Correct the document | One week |
| F87 | An adviser is unavailable at a decisive moment | Possible | S3 | A delayed or lost deal | A deadline passes | Adviser engagement status per case | Advisers engaged before an offer, not after | Alert | Owner | A second adviser | Days |
| F88 | Mission drift: breadth is built instead of income | Expected (already observed) | S5 | Time and money with no return | A larger system that earns nothing | The share of work tied to a paying outcome | The order of obligations ([01](01-Platform-Mission.md)); phase exit criteria | The signed week shows that share, and work tied to no outcome is named on it; the owner decides, and nothing is refused for its subject | Owner | Re-plan against the roadmap | One quarter |

## 6. Controls and authorization

| Act | Level |
|---|---|
| Detect; tighten; quarantine; stop new risk; roll back a release | L3, alone |
| Record a drill; open and close an incident | L3 |
| Release a stop; restore a limit; resume after an existential scenario | The owner |
| Any recovery step that spends money, contacts a counterparty or signs | L5 |

## 7. Cost and value

A register costs nothing to hold and something to keep true: one drill a
month of one scenario, chosen from the existential rows first, about an
hour of the owner's time [E]. The value is asymmetric. The scenarios that
could reach the owner's personal assets are prevented by decisions taken
before signing, which is when prevention is free.

## 8. Validation

- `bp4.py check` proves there are at least 75 rows, each with ten
  attributes, and that the summary equals the rows.
- Every row's `Detection` names a measure defined in
  [98](98-Performance-Metrics.md) or a check in code; a row whose detection
  does not exist yet is a backlog item in
  [108](108-Prioritized-Backlog.md).
- Drills: `F64` (restore) monthly; `F08`, `F37`, `F47`, `F51`, `F60`, `F62`
  and the stop before Version A is used for anything that matters; the acquisition rows as a
  table-top exercise before any letter of intent.
- An incident that matches no row adds one.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| The register becomes the deliverable | Eighty-eight rows, no drills | Drill dates are data; an undrilled existential row is reported weekly |
| Probabilities are one reviewer's judgement | False precision | Classes, not numbers; revised from incidents |
| Automated responses multiply into a second system | New failure modes | Each response is one of four verbs: stop, quarantine, demote, hold |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-49 | Who is the deputy if the owner is unavailable, and what may they do? | Owner | Before a business is owned |
| Q-50 | At which checkpoint in section 3.3 does the owner want the decision forced, not merely reported? | Owner | Phase 1 |
