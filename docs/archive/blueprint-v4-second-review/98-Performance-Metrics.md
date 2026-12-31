# 98 — Performance Metrics

The measures that say whether the enterprise is working, in nine areas, each
tied to a decision and to the failure it would detect. Cost measures are
defined in [93](93-FinOps.md); the failures are in
[97](97-Failure-Scenarios.md); telemetry plumbing is in
[91](91-Observability-SRE.md).

## 1. Verdict

- **The repository measures the machine thoroughly and the enterprise not
  at all.** It has in-tree traces, metrics, logs and service-level
  objectives. It has no measure of income, of the owner's hours, of a
  forecast's calibration against reality over time, or of whether a memo
  was useful. Class `IMPROVE` for what exists, `ADD` for the rest,
  priority `P1`.
- **A measure earns its place by changing a decision.** Every row below
  names the decision it informs. A measure with no decision is deleted,
  and that rule is enforced at review, because dashboards grow.
- **Nine headline measures fit on one phone screen**, one per area. The
  rest are behind them.
- **Most targets are deliberately not numbers yet.** A target invented
  before a baseline exists is a guess with a deadline. Where no baseline
  exists the target reads "baseline first"; the two measured baselines
  that do exist are quoted.
- **Simulated performance is labelled on every surface.** No measure mixes
  real and simulated money (`BP4-D14`).

## 2. What exists today

| Thing | Path | State |
|---|---|---|
| Traces, metrics, logs and objectives with open semantic conventions, in-tree | `backend/crates/libs/qip-observability` | IMPLEMENTED, TESTED |
| A drain to a telemetry store | `backend/crates/services/qip-telemetry-drain` (ADR 0028, ADR 0156) | IMPLEMENTED, TESTED, not deployed |
| A deflated performance statistic and a trial ledger | `backend/crates/libs/qip-numerics/src/validation.rs`, `backend/crates/runtime/qip-kernel/src/falsification.rs` | IMPLEMENTED, TESTED |
| Service-level objectives and release evidence | `backend/crates/services/qip-release-assurance` | IMPLEMENTED, TESTED, no deployment to measure |
| Pipeline time: 16 to 17 minutes, about 104 job-minutes per change | `docs/claude/CLOUD_SESSIONS.md` | VERIFIED by measurement there |
| Session start cost: 117,072 input tokens | `docs/claude/CLOUD_SESSIONS.md` | VERIFIED by measurement there |
| Income, owner-hours, memo usefulness, valuation error, lead time for a change | — | Absent |

## 3. Design

```mermaid
flowchart TB
    SRC["Sources: the books, the event log, the pipeline, the owner's marks"] --> DEF["Definitions: one query per measure, versioned"]
    DEF --> VAL["Values, stored with the definition version"]
    VAL --> TH{"Threshold crossed?"}
    TH -->|"yes"| INC["A failure scenario's detection fires"]
    TH -->|"no"| PAGE["The owner's page: nine headline measures"]
    INC --> PAGE
    VAL --> REV["Quarterly review: which measures changed a decision?"]
    REV -->|"none in two quarters"| DEL["Deleted"]
    REV -->|"gamed or misleading"| FIX["Redefined, old series kept"]
```

Rules:

1. **One definition, one query, versioned.** A measure is a stored query
   over the system of record. Changing the query creates a new version;
   the old series is kept and never silently rewritten.
2. **Every value carries its evidence class.** Real, simulated or
   estimated is part of the value, not a footnote.
3. **Measures that can be gamed by the thing measured are paired** with a
   counter-measure: lead time with change failure rate, memos issued with
   memos found useful, forecasts made with abstentions.
4. **The owner's marks are data.** One tap on a memo, "useful" or "not",
   is the cheapest ground truth the platform has.

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.obs.kpi-breached.v1` | `svc.obs.telemetry` | measure id, value, threshold, definition version, scenario ids it detects | The approvals inbox, `svc.eng.healing` |
| `evt.obs.kpi-retired.v1` | `svc.obs.telemetry` | measure id, reason, last value | The command center |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/obs/kpis` | Current values of every measure, by area | L1 | area |
| `GET /v1/obs/kpis/{id}/history` | One measure over time, with definition versions | L1 | period |
| `PUT /v1/obs/kpis/{id}` | Define or redefine a measure | L3; a threshold that would loosen a control needs the owner | query, threshold, decision it informs |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `obs.kpi_definition` | id, area, version, query, threshold, decision, detects | `svc.obs.telemetry` | internal |
| `obs.kpi_value` | kpi_id, version, at, value, class | `svc.obs.telemetry` | internal; confidential for financial measures |

## 5. Brief coverage

The brief asks for KPIs for financial performance, intelligence,
engineering, acquisitions, business operations, data quality, evolution,
investment performance and infrastructure reliability. One table per area
follows. The first row of each is the headline.

### 5.1 Financial performance

| Measure | Definition | Cadence | Target or threshold | Decision it informs | Detects |
|---|---|---|---|---|---|
| Growth of the logarithm of net worth | Real money only, over the perimeter of `Q-41`, annualized | Monthly | Above the hurdle ([73](73-Opportunity-Cost.md)) | Whether the enterprise is worth continuing | `F75`, `F88` |
| Income by source | Real receipts, from the books | Monthly | The first dollar; then growth | Which way of earning to double or kill | `F75` |
| Platform cost against budget | [93](93-FinOps.md) | Daily | At or under the ceiling | Which scenario to run | `F74` |
| Months of runway | Protected reserves and Operating capital over monthly fixed outgoings | Monthly | At or above the floor of `Q-42` | Whether anything new may be funded | `F75` |
| Owner-hours a week | From `acct.owner_time` | Weekly | At or under the owner's cap | What to cut | `F85` |
| Weeks in which the owner used the product | Weeks with at least one act by the owner | Weekly | 45 of 52, once a product exists [A] | What to cut: a product nobody opens is finished | `F88` |
| Share of proposals declined at the hurdle | Declined over proposed | Monthly | High; near zero is an alert | Whether the hurdle is being applied | `F88` |
| Reconciliation breaks older than three days | Count | Daily | Zero | Whether allocation may proceed | `F73` |

### 5.2 Intelligence

| Measure | Definition | Cadence | Target or threshold | Decision it informs | Detects |
|---|---|---|---|---|---|
| Forecast calibration | Stated probability against observed frequency, by bucket | Weekly | Better than always forecasting the base rate | Which forecasters keep their rung | `F48`, `F52` |
| Grounding rate | Share of figures in issued memos that resolve to a stored fact | Per memo | 100%; anything less blocks the memo | Whether a memo may be issued | `F48` |
| Challenge yield | Challenger findings later confirmed, and failures it missed | Quarterly | Baseline first | Whether the challenger's method changes | `F52` |
| Abstention rate | Questions declined for lack of evidence | Weekly | Above zero | Whether the system is overreaching | `F48` |
| Lesson survival | Stored lessons that survive re-test | Quarterly | Baseline first | Which lessons expire | `F55` |
| Causal claims with a tested alternative | Share of causal statements that name and test a rival explanation | Monthly | Baseline first | Whether causal output is trusted | `F55` |
| Cost per useful intelligence output | [93](93-FinOps.md) | Monthly | Falling | Model routing | `F56` |

### 5.3 Engineering

| Measure | Definition | Cadence | Target or threshold | Decision it informs | Detects |
|---|---|---|---|---|---|
| Lead time for a change | Median time from first commit to merged | Weekly | Baseline first; then falling | Whether tiered checks are working | `F69` |
| Change failure rate | Changes rolled back or fixed within seven days | Weekly | Baseline first; paired with lead time | How much autonomy engineering agents get | `F59` |
| Time to restore | From detection to recovery | Per incident | Within the row's tolerance in [97](97-Failure-Scenarios.md) | Drill priorities | `F62`, `F63` |
| Pipeline minutes per change | Job-minutes for the gate | Weekly | Under the measured 104 [V] | Which suites to split or prune | `F70` |
| Session start cost | Input tokens to open a fresh agent session | Monthly | Under the measured 117,072 [V] | What leaves the standing instructions | `F56`, `F69` |
| Share of new tests that are mutation-verified | From the change record | Per change | 100% | Whether a change is done | `F59` |
| Crates no program contains | `bp4.py crates` | Monthly | Falling from 5 | What to connect next | `F69` |
| Cost per successful software change | [93](93-FinOps.md) | Monthly | Falling | Build budget | `F74` |

### 5.4 Acquisitions

| Measure | Definition | Cadence | Target or threshold | Decision it informs | Detects |
|---|---|---|---|---|---|
| Memos the owner marked useful | Useful over issued | Monthly | Baseline first; two quarters near zero stops the build | Whether the plane continues | `F14` |
| Yield by channel | Listings received; share passing hard screens | Monthly | A channel at zero for a quarter is switched off | Which channels to keep | `F34` |
| Memos issued against the cap | Count against `Q-34` | Monthly | At or under the cap | Screen thresholds | `F85` |
| Cost per acquisition evaluated | [93](93-FinOps.md) | Monthly | Baseline first | Model spend per case | `F74` |
| Valuation error | Platform range against the price a watched listing sold for, where known | Quarterly | Baseline first | Method weights | `F15` |
| Financing model error | Predicted against actual terms, once a term sheet exists | Per term sheet | Baseline first | Rate grid; rules | `F17` |
| Search spend against the stop budget | Money and owner-hours against `Q-47` | Monthly | Under the budget | Whether the search ends | `F14` |

### 5.5 Business operations

These apply once a business is owned.

| Measure | Definition | Cadence | Target or threshold | Decision it informs | Detects |
|---|---|---|---|---|---|
| Debt service coverage | Cash flow after the owner's pay over debt service | Monthly | Above the covenant with headroom | Whether any initiative may spend | `F17`, `F18` |
| Revenue against the pre-close baseline | Same months, year on year | Monthly | At or above baseline | Turnaround or growth mode | `F23` |
| Largest customer's share of revenue | From billing | Monthly | Falling | Sales priorities | `F22` |
| Cash conversion | Operating cash over earnings | Monthly | Near one | Collections; pricing | `F28` |
| Staff retention | Leavers over headcount, twelve months | Monthly | Baseline first | Stay agreements; pay | `F25` |
| Initiatives with a verified result | Verified over started | Quarterly | Baseline first | Which improvements to repeat | `F29` |
| Owner-hours per company | From the time record | Weekly | At or under the plan | Whether a manager is needed | `F85` |

### 5.6 Data quality

| Measure | Definition | Cadence | Target or threshold | Decision it informs | Detects |
|---|---|---|---|---|---|
| Freshness against target | Share of feeds inside their freshness target | Hourly | 100% for feeds a decision uses | Which decisions pause | `F06` |
| Licence coverage | Sources with a licence record over sources in use | Daily | 100%; anything less disables the source | Whether a source may emit | `F34`, `F41` |
| Gaps and rejects | Records quarantined at ingest, by feed | Daily | Baseline first | Feed repair | `F05`, `F44` |
| Cross-source disagreement | Share of decisive facts where two sources differ | Daily | Baseline first | Source trust scores | `F36` |
| Facts with provenance and a valid time | Share of graph facts carrying both | Weekly | 100% | Whether a fact may be cited | `F43` |
| Merge reversals | Entity merges later split | Monthly | Falling | Merge threshold | `F42` |
| Value realized per data dollar | [22](22-Value-of-Information.md) | Quarterly | Above one, or the source is dropped | Renewals | `F40` |

### 5.7 Evolution

| Measure | Definition | Cadence | Target or threshold | Decision it informs | Detects |
|---|---|---|---|---|---|
| Promised against realized benefit | For each adopted improvement, the measured result over the claim | Quarterly | Near one | Which proposers are believed | `F88` |
| Regressions from automated changes | Count, and share of automated changes | Weekly | Baseline first | Engineering agents' rung | `F59` |
| Changes to control code | Count; all must carry an owner approval | Weekly | Every one approved | Whether self-change is contained | `F60` |
| Evaluation delta per model change | Score change on pinned sets | Per change | No unexplained fall | Admit or block a model | `F50` |
| Radar decisions | Items moved to adopt or to reject after a proof of concept | Quarterly | Both count as results | Technology spend | `F40` |
| Rung movements | Abilities promoted and demoted on the autonomy ladder | Monthly | Demotions follow incidents | Authority per ability | `F53` |

### 5.8 Investment performance

Simulated in Version A, and labelled so.

| Measure | Definition | Cadence | Target or threshold | Decision it informs | Detects |
|---|---|---|---|---|---|
| Return after costs against the hurdle and against the strategy's own old copy | Simulated | Monthly | Above both | Promote, hold or retire | `F02` |
| Deflated performance statistic | The existing implementation, discounted for trials | Per evaluation | Above the promotion gate | Promotion | `F07` |
| Trials per promoted strategy | From the trial ledger | Per promotion | Reported, never hidden | How much to discount | `F07` |
| Backtest-to-forward decay | Forward result over backtest result | Monthly | Baseline first | Trust in the research method | `F02`, `F04` |
| Maximum drawdown against limit | Simulated book | Daily | Inside the limit | Shadow or active | `F01`, `F03` |
| Limit vetoes fired | Count by limit | Monthly | Above zero for every limit over time | Whether a limit can fire at all | `F11` |
| Simulated fills against observed quotes | Cost error | Monthly | Baseline first | Simulator calibration | `F04` |

### 5.9 Infrastructure reliability

| Measure | Definition | Cadence | Target or threshold | Decision it informs | Detects |
|---|---|---|---|---|---|
| Restore test age and result | Days since the last successful restore | Daily | Under 31 days, successful | Whether anything else matters | `F64` |
| Approval path availability | A synthetic check of the owner's approval flow | Every five minutes | Baseline first | Second device; alerting | `F72` |
| Chain verification | The event log's hash chain verifies end to end | Daily | Pass | Whether decisions continue | `F66` |
| Backup age | Hours since the last off-host backup | Hourly | Under 24 | Alert | `F62`, `F63` |
| Recovery time in the last drill | Measured, not estimated | Per drill | Inside one day in Version A | Version B trigger | `F62` |
| Secret scan findings | Count | Per change | Zero | Whether a change may merge | `F46` |
| Unplanned spend alerts | Billing alerts fired | Daily | Zero | Investigate; stop | `F71` |

## 6. Controls and authorization

| Act | Level |
|---|---|
| Read any measure | L1 |
| Define, version or retire a measure | L3 |
| Change a threshold that a control depends on, in the loosening direction | The owner |
| Mark a memo useful or not | The owner |

A measure's history cannot be edited. An agent whose rung depends on a
measure cannot redefine it: definitions of measures used for promotion are
control code ([86](86-Autonomy-Authorization.md)).

## 7. Cost and value

Stored queries over one database cost almost nothing in Version A. The
cost that matters is attention: nine headline measures is the budget, and
adding a tenth removes one. Value: each row names the decision it informs,
so the value of a measure is the value of deciding that one thing better.

## 8. Validation

- `a_measure_without_a_decision_cannot_be_defined`,
  `redefining_a_measure_keeps_the_old_series`,
  `a_value_always_carries_real_simulated_or_estimated`,
  `an_agent_cannot_redefine_a_measure_its_rung_depends_on`,
  `a_financial_measure_never_sums_real_and_simulated_money`.
- Every `Detection` cell in [97](97-Failure-Scenarios.md) resolves to a
  measure here or to a check in code; the difference is a backlog list.
- Quarterly: the list of measures that changed no decision in two
  quarters, for deletion.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| Measures become targets and are gamed | Numbers improve, outcomes do not | Paired measures; promotion measures are control code |
| Baselines never get set | "Baseline first" forever | Each has a date in [107](107-Implementation-Roadmap.md); an unset baseline after its phase is a failed exit criterion |
| The one number is noisy for years | False signals in either direction | It is read with the hurdle and with income, never alone |
| Owner's marks are sparse | Weak ground truth | One tap; the digest asks for at most three a week |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-51 | Which nine measures does the owner want on the first screen, if not the headline of each area? | Owner | Phase 2 |
| Q-52 | Is the owner willing to record time, even roughly, so owner-hours can be measured at all? | Owner | Phase 1 |
