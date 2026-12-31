# 42 — Financial Risk

What may stop a use of money before it happens, and how it is known that the
stop works. The pools a limit protects are in
[72](72-Enterprise-Capital-Allocation.md); the projection of cash is in
[41](41-Capital-Management.md); the argument against a proposal is in
[85](85-Independent-Challenge.md); authority is in
[86](86-Autonomy-Authorization.md).

## 1. Verdict

- **The market risk engine is the best-built part of this repository.** It has
  24 kinds of limit, each with a case it admits and a case it refuses, held
  by a test that fails when a kind lacks either [V]. It is deterministic by
  signature: a limit cannot be evaluated without a witness that no model was
  involved (ADR 0430). Class `KEEP`, priority `P0`.
- **It protects a book with no money in it.** The risks that could hurt the
  owner are a personal guarantee, a missed debt payment, an empty account
  and one large customer leaving. No limit reads any of them. Class `ADD`:
  one enterprise plane, `svc.risk.enterprise`, built the same way.
- **The two planes share a rule and no data.** The market plane answers for
  the simulated book and the enterprise plane for real obligations. A
  request that touches both must pass both, and neither can waive the other.
- **Alone, risk only tightens** (`BP4-D15`). A limit moves toward safety
  without permission and away from it only with the owner's signature.
- **A limit that has never been seen to fire is not counted.** The readiness
  gate asks for limits proven out of limits defined
  ([110](110-Production-Readiness.md)).
- **Do not build**: a single risk score, a model that sets a limit, a
  correlation engine for assets the owner does not hold, or enterprise
  limits for pools with a zero balance.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| 24 limit kinds, checked before an order object exists | `backend/crates/libs/qip-risk`, `limits.rs` | TESTED | 13 of the 24 are in the default set [V] |
| A passing and a refusing case for every kind | `qip-risk/tests/limit_fixtures.rs`, `every_limit_kind_has_both_fixtures` | TESTED | 61 tests, run for this review (section 8) |
| Escalation: continue, warn, reduce only, halt a scope, halt everything | `qip-risk-engine`, `monitor.rs` | TESTED | Reductions still pass in every state but the last |
| Stop switch: anyone trips it, only an operator clears it | `qip-risk-engine`, `autonomy.rs` | TESTED | |
| A limits file may move a bound and may not remove a control | `qip-risk/tests/risk.rs` | TESTED | The same rule is wanted for the enterprise set |
| Eight stress scenarios, plus a counterparty failure, a model failure and generated worlds | `qip-contracts/src/scenario.rs`, `qip-survival/src/tail.rs` | TESTED | Losses withhold capital, not only colour a chart |
| One causal driver across names, and across regions, counted once | `qip-risk`, `shared_cause.rs`, `systemic.rs` | TESTED | |
| A venue whose process is failing raises operational exposure | `qip-risk`, `operational.rs` | TESTED | Operational risk is defined only that far, and the module says so |
| A covenant type with headroom and state | `qip-financial/src/credit.rs` | TESTED | For credit held; reused for debt owed |
| Runway, debt service, guarantee, refinancing, customer concentration as limits | — | Absent | Section 3 |

One defect to fix cheaply: the scenario `energy-crisis-2024` is named and
dated like an event and is flagged as not historical [V]. A reader of a
stress report cannot tell which is meant. Rename it.

## 3. Design

### 3.1 One gate, two planes

```mermaid
flowchart TB
    REQ["A proposed use of money"] --> SC{"Simulated or real?"}
    SC -->|"simulated"| MK["svc.risk.market: 24 kinds"]
    SC -->|"real"| EN["svc.risk.enterprise: table 3.2"]
    EN --> IN{"Every input present and fresh?"}
    MK --> IN2{"Every input present and fresh?"}
    IN -->|"no"| REF["Refused: the input is named"]
    IN2 -->|"no"| REF
    IN -->|"yes"| LIM{"Every limit holds, now and after the worst joint stress?"}
    IN2 -->|"yes"| LIM
    LIM -->|"no"| REF
    LIM -->|"yes"| PROP["A proposal exists"]
    PROP --> CH["svc.risk.challenge"]
    CH --> OWN["Owner, when the act is L5"]
    REF --> LOG["Recorded with the limit, the value and the threshold"]
```

The proposal object is created only after the gate. That is the existing
order rule carried over: a refused idea has nothing that could be approved by
mistake.

### 3.2 The enterprise limits

Thresholds marked "owner" have no default. Until the owner sets one, the
limit refuses every use it covers, so silence is not permission.

| ID | Limit | Reads | Threshold | On breach | From phase |
|---|---|---|---|---|---|
| `EL-01` | Lowest projected balance stays above the floor | `acct.projection` | Owner (`Q-42`) | Pool goes `Tight` | 10 |
| `EL-02` | Months of runway | Reserves and Operating capital over fixed outgoings | Owner (`Q-42`) | No new use of any pool | 10 |
| `EL-03` | Monthly platform spend | The cost ledger | The scenario ceiling (`OD-06`) | Spenders stop | 1 |
| `EL-04` | Coverage at verified historical cash flow | The structure in 55 | The lender's 1.25x (`R-58`), and the owner's own margin, 1.50x to start [A] | Under the first, structure refused. Under the second, no memo may say pursue | 5 |
| `EL-05` | Coverage after the worst single stress | The stress table in 55 | 1.0x, with reserves and undrawn credit for twelve months of that stress [A] | Structure refused | 5 |
| `EL-06` | Personally guaranteed amount | The structure in 55 | Owner (`OD-02`); zero until set | Structure refused | 5 |
| `EL-07` | Debt that falls due before it is repaid | The debt schedule | A committed source for the whole balance | Structure refused | 5 |
| `EL-08` | Share of net worth in one asset or one business | The books | Owner (`OD-04`) | Use refused; no forced sale | 10 |
| `EL-09` | Largest customer's share of an acquisition target's revenue | Diligence facts | Owner; a memo states the value | Deal returns to pricing | 6 |
| `EL-10` | Unfunded commitments against liquid assets, under stress | `CommitmentBook`, the ladder | All calls met with no sale at a loss | Commitment refused | 22 |
| `EL-11` | Covenant headroom | Covenant state, monthly | Warn at 15% [A], comparing headroom itself: the covenant type in the code only begins to watch at 10%; refuse all other uses when negative | Owner told the same day | 18 |
| `EL-12` | Money at one institution or counterparty | The books; provider registry | Owner | Placement refused | 10 |
| `EL-13` | Age and validation of a model whose output feeds a decision | `ai.promotion`, `ai.forecast` | A scored record inside its review date | The output is ignored | 14 |
| `EL-14` | A licence or legal finding exists for the activity | Register of [90](90-Compliance-Governance.md) | Present and dated | Activity refused | 2 |
| `EL-15` | Loss of one pool | The books | Owner, per pool | Pool goes `Frozen` | 10 |
| `EL-16` | Loss across all pools in the worst joint stress | Section 3.3 | Owner (`OD-04`) | No new use of any pool | 10 |

### 3.3 Joint stresses

A single pool rarely fails alone. Each scenario below hits several inputs at
once. The sizes are starting values [A]; the owner sets them and the
challenger argues with them.

| Scenario | What moves together | What it tests |
|---|---|---|
| Recession | Owned revenue down 20%, listed assets down 30%, the owner's other income down by half | `EL-01`, `EL-04`, `EL-08`, `EL-16` |
| Rates | Floating debt up 3 points, refinancing refused for a year | `EL-05`, `EL-07` |
| Largest customer leaves | That margin gone, receivables late by 60 days | `EL-01`, `EL-05`, `EL-11` |
| Key person leaves | Replacement cost, a quarter of new sales lost | `EL-01`, `EL-05` |
| Guarantee called | The full guaranteed amount falls due, and the lender calls on the home behind it (`R-62`) | `EL-02`, `EL-06`, `EL-16` |
| Calls in a crash | Every unfunded commitment called while listed assets are down | `EL-10`, `EL-16` |
| Provider loss | The main model or hosting account closed for a month | `EL-03`, `EL-13` |
| Markets move as one | Every correlation at one, with exits an order of magnitude dearer | The market plane's existing `correlation-breakdown` and `liquidity-freeze` |

### 3.4 Shutdown

Shutdown is the smallest action that stops the loss from growing:

1. **Tighten**: a limit moves or a pool goes `Tight`. New uses stop there.
2. **Freeze**: one pool or one plane accepts nothing but obligations.
3. **Stop**: `evt.gov.stop-engaged.v1` for everything. Any principal can
   engage it; only the owner releases it.

An obligation is always paid by the owner through a frozen pool. A shutdown
that defaults on a loan is not a safety action.

### 3.5 Versions

| Version | Enterprise risk |
|---|---|
| A | `EL-01` to `EL-09` and `EL-12` to `EL-16` as rows with tests; inputs typed by hand or read from statements |
| B | `EL-11` monthly per owned company; one risk policy per company, never netted |
| C | An independent reviewer outside the engineering line; limits per legal entity |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.risk.limit-refused.v1` | `svc.risk.enterprise`, `svc.risk.market` | request_ref, limit_id, value, threshold, missing_input | `svc.acct.capital`, `svc.ctl.command`, `svc.know.memory` |
| `evt.risk.limit-changed.v1` | `svc.risk.enterprise` | limit_id, old, new, direction, approval_id | `svc.obs.audit`, `svc.ctl.command` |
| `evt.risk.stress-completed.v1` | `svc.risk.enterprise` | run_id, scenarios, worst_scenario, limits_breached | `svc.risk.challenge`, `svc.ctl.command` |
| `evt.risk.covenant-headroom.v1` | `svc.risk.enterprise` | entity, covenant_ref, headroom, trend, next_test_date | `svc.acct.capital`, `svc.ctl.command` |

| Path | Purpose | Level | Fields |
|---|---|---|---|
| `GET /v1/risk/limits` | Every limit, its threshold and when it was last proven | L1 | plane, entity |
| `PUT /v1/risk/limits/{id}` | Tighten, or with a signature loosen | L3 to tighten; L5 to loosen | threshold, reason, approval_id |
| `POST /v1/risk/checks` | Check a proposed use before a proposal exists | L2 | use, amount, pool, entity; returns pass or the refusing limits |
| `POST /v1/risk/stress-runs` | Run the joint stresses on the present books or on a what-if | L2 | scenario ids, what_if |
| `GET /v1/risk/stress-runs/{id}` | Results | L1 | returns the value of every limit in every scenario |

| Table | Key columns | Owner | Class |
|---|---|---|---|
| `risk.limit` | id, plane, entity, measure, threshold, direction, set_by, approval_id, effective_at | `svc.risk.enterprise` | confidential |
| `risk.limit_check` | id, request_ref, limit_id, value, threshold, input_digest, outcome, at | `svc.risk.enterprise` | confidential |
| `risk.limit_proof` | limit_id, firing_test, mutation, last_run_at, run_ref | `svc.risk.enterprise` | internal |
| `risk.stress_scenario` | id, name, shocks, historical, source_ref, set_by | `svc.risk.enterprise` | internal |
| `risk.stress_run` | id, books_digest, scenario_id, limit_id, value, breached | `svc.risk.enterprise` | confidential |

## 5. Brief coverage

"Create an independent deterministic risk management engine." It exists for
the simulated book, and this document extends it. Its independence is
structural: no risk crate can name a model, and `qip-survival` has no
dependency path to anything that generates a strategy.

| Included in the engine | How | State |
|---|---|---|
| Position limits | `MaxOrderNotional`, `MaxPositionNotional`, `MaxPositionWeight` | Tested |
| Portfolio exposure | `MaxNetExposure`, `MaxBucketExposure`, `MaxAxisWeight` | Tested |
| Concentration | `MaxConcentration`; `EL-08`, `EL-12` | Market tested; enterprise to add |
| Correlation | Shared causes counted once; the joint stresses | Market tested; enterprise to add |
| Liquidity | `MinLiquidity`, `MaxDaysToLiquidate`, `MinCashBuffer`; `EL-01` | Market tested; enterprise to add |
| Leverage | `MaxLeverage`; `EL-04`, `EL-06` | Market tested; enterprise to add |
| Drawdown | `MaxDrawdown`, `MaxDailyLoss`; `EL-15` | Market tested; enterprise to add |
| Counterparty exposure | `MaxCounterpartyExposure`, `MaxVenueExposure`; `EL-12` | Market tested; enterprise to add |
| Credit risk | `CreditProfile` for credit held; `EL-04`, `EL-05` for credit owed | Held tested; owed to add |
| Market risk | Volatility, value at risk, gamma, vega, gap and basis figures | Tested |
| Operational risk | The failing-venue axis; owner-hours and incidents in [98](98-Performance-Metrics.md) | Partly |
| Acquisition risk | `EL-04` to `EL-09`, before a memo can recommend | To add |
| Debt service risk | `EL-04`, `EL-05` | To add |
| Refinancing risk | `EL-07` and the rate stress | To add |
| Business integration risk | The plan's gates in [61](61-Post-Acquisition-Planning.md); a stop on new initiatives while a gate is red | To add |
| Customer concentration | `EL-09` | To add |
| Model risk | The confidence governor in `qip-survival`; `EL-13` | Market tested; enterprise to add |
| Technology risk | `EL-13`, the provider stress, [92](92-Disaster-Recovery.md) | To add |
| Regulatory risk | `EL-14` | To add |
| Tail risk | Tail worlds in `qip-survival`; `EL-16` | Market tested; enterprise to add |
| Expected shortfall | `MaxExpectedShortfall`; a test proves it can fire | Tested |
| Stress testing | Eight library scenarios; section 3.3 | Market tested; enterprise to add |
| Emergency shutdown | Section 3.4 | Market tested; enterprise to add |

| Required of it | How |
|---|---|
| Balance verification | Statement against books, [44](44-Financial-Accounting.md); an unreconciled account counts as zero |
| Order reconciliation | Simulated orders against fills, [39](39-Paper-Trading.md) |
| Broker reconciliation | Tickets against the owner's statement, [43](43-Financial-Execution.md) |
| Financial ledger reconciliation | The monthly close, [44](44-Financial-Accounting.md) |
| Debt covenant monitoring | `EL-11`, from Phase 18 |
| Capital call monitoring | `EL-10`, from Phase 22 |
| Cash runway monitoring | `EL-02`, from Phase 10 |
| Duplicate transaction prevention | One attestation per approval; a unique external reference per entry, [44](44-Financial-Accounting.md) |
| Restricted financial credentials | None is held in Version A; the rule for later is in [20](20-Secrets-Management.md) |

| The brief says | How it is held |
|---|---|
| Risk control failures must prevent new exposure. | A missing, stale or non-numeric input refuses. The service being down refuses |
| No AI agent may increase its own financial limits. | A loosened limit needs the owner's signature; the table has one writer |
| Live financial actions require independent authorization and appropriate controls. | None is performed by the platform. The owner acts after a challenge, with a packet and an attestation |

## 6. Controls and authorization

| Act | Level |
|---|---|
| Read limits, run a check, run a stress | `L1`, `L2` |
| Tighten a limit; freeze a pool; engage the stop | `L3`, by any principal |
| Loosen a limit; set an owner threshold; release a freeze or the stop | `L5` |
| Remove a limit | Not available: a limit is retired by an ADR and stays in the table |

The author of a proposal cannot be the principal that records its risk check
(`BP4-D17`).

## 7. Cost and value

- **Cost**: arithmetic; no model calls and no running cost [E]. Building the
  enterprise plane is part of Phase 10 ([107](107-Implementation-Roadmap.md)),
  except the acquisition limits, which Phases 5 and 6 need first.
- **Value**: one avoided guarantee on a deal that breaks at a 20% fall in
  earnings ([55](55-Acquisition-Financing.md), table 4) is worth more than
  every other saving in this set.
- **Stop condition**: a limit that refuses nothing and is never close for two
  years is reviewed. It may be mis-set or protecting nothing.

## 8. Validation

Run for this review on 2026-12-30 with `cargo test -p qip-risk -p
qip-risk-engine -p qip-survival --no-fail-fast`:

| Suite | Result line |
|---|---|
| `limit_fixtures` | `test result: ok. 61 passed; 0 failed; 0 ignored` |
| `risk` | `test result: ok. 65 passed; 0 failed; 0 ignored` |
| `risk_engine` | `test result: ok. 49 passed; 0 failed; 0 ignored` |
| `qip-survival`, unit tests | `test result: ok. 47 passed; 0 failed; 0 ignored` |

Every other result line in that run also read `ok` with 0 failed.

New, for the enterprise plane:

- `every_enterprise_limit_has_a_case_it_admits_and_a_case_it_refuses`
- `an_owner_threshold_that_was_never_set_refuses`
- `a_stale_input_refuses_and_names_the_input`
- `loosening_a_limit_without_a_signature_is_refused`
- `a_frozen_pool_still_pays_an_obligation`
- `the_guarantee_stress_uses_the_full_amount`
- Mutations: invert each comparison; drop the freshness check; return a pass
  when an input is missing. Each must break its own test.
- Measure: limits proven over limits defined; refusals by limit; days from
  covenant trend to warning.

## 9. Risks and open questions

| Risk | Consequence | Mitigation |
|---|---|---|
| A limit that cannot fire reads as protection | Confidence without a control | `risk.limit_proof`; the readiness gate |
| Inputs typed by hand are wrong | A limit passes on fiction | Reconciliation in 44; each input carries its statement |
| The owner loosens limits under deal pressure (`F58`) | The control exists on paper | A written reason, a challenge, and a day's delay between request and effect [A] |
| Correlation in a crisis is underestimated (`F03`) | Several pools fall together | The joint stresses, run on every proposal |
| Too many limits for one person | Alerts are ignored | Sixteen rows, and only those whose pool holds money are active |

| Q | Question | Who answers | Blocks |
|---|---|---|---|
| Q-84 | What total loss across every pool, in one year, would end the owner's willingness to continue? It is the threshold of `EL-16` | Owner (`OD-04`) | Phase 10 |
| Q-85 | What share of net worth may one business represent after a purchase? | Owner (`OD-04`) | Phase 6 |
| Q-86 | Does the owner accept a one-day delay before a loosened limit takes effect? | Owner | Phase 10 |
