# 93 — FinOps and Economic Management

What the platform costs, by cause, and what it must earn to deserve that
cost. Capital pools and their transfer rules are in
[72](72-Enterprise-Capital-Allocation.md); the hurdle a use of money must
clear is in [73](73-Opportunity-Cost.md); the cost of building software is in
[94](94-Development-Efficiency.md).

## 1. Verdict

- **No unit cost has ever been measured, because nothing runs.** The types to
  measure with exist and are tested. Class `IMPROVE`, priority `P0`: the cost
  ledger is the first thing Version A switches on, before any capability that
  spends.
- **Three kinds of money never mix**: what the platform costs to run, capital
  that is invested, and money that buys a business. They sit in different
  accounts and different ledger types, and a transfer between them is the
  owner's act at `L5`.
- **The recommended budget is the 250 dollar scenario until the first
  income** (`OD-06`). It costs 3,000 dollars a year. At an assumed 70% gross
  margin it needs 357 dollars of monthly revenue to carry itself [E].
- **The November plan cannot be justified yet.** At 940 to 1,290 dollars a
  month (`R-31`) it needs 1,343 to 1,843 dollars of monthly revenue at the
  same margin, from a platform that has none [E].
- **The largest cost is building, not running.** A fresh agent session reads
  117,072 tokens before its first instruction and a pull request spends about
  104 job-minutes [V]. Infrastructure for Version A is the smallest line.
- **Do not build a FinOps product.** One table of costs with a cause on every
  row, one table of budgets, and a weekly digest are the whole design until
  spend passes 1,000 dollars a month.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| Cost of a decision and the cheapest rung that could make it | `backend/crates/services/qip-cost-router/src/engine.rs`, `ledger.rs`, `router.rs`, `tier.rs` | IMPLEMENTED, TESTED | Records the rationale for the rung chosen. No real invoice has ever fed it |
| Capped, metered model gateway | `backend/crates/services/qip-frontier-ai/src/gateway.rs`, `usage.rs` | IMPLEMENTED, TESTED | A cap that refuses, per role |
| Cost-to-edge accounting for strategies | `backend/crates/services/qip-money-engine/src/cost.rs` | IMPLEMENTED, TESTED | Simulated money only |
| Measured session and CI cost | `docs/claude/CLOUD_SESSIONS.md` | DOCUMENTED, measured | 117,072 input tokens per fresh session; 16 to 17 minutes per pull request |
| A daily ceiling for the agent fleet | ADR 0102 | DOCUMENTED | 25 dollars a day, which alone is about 750 dollars a month if used in full [E] |
| The lean-start rule | Blueprint v14.0 section 58.3 | DOCUMENTED, not yet in force (`OD-20`) | At most 50 dollars a month until the first 1,000 dollars is earned (`R-31`) |
| Cost by cause across the whole platform | — | Absent | No table joins model, infrastructure, data and build cost |
| A registry of subscriptions with renewal dates | — | Absent | Designed in [17](17-Account-Management.md) |

## 3. Design

### 3.1 The cost ledger

`svc.acct.finops` owns one append-only table of cost entries. Every entry has
an amount, a period, the document it came from, and a **cause**: the agent,
model, run, dataset, subscription, experiment, strategy, transaction, deal,
company or change request that incurred it. A cost with no cause is booked to
`unattributed`, and the size of that bucket is itself a measure the weekly
digest reports.

```mermaid
flowchart LR
    G["svc.ai.gateway: tokens per call"] --> L["svc.acct.finops: cost ledger"]
    C["CI minutes and agent sessions"] --> L
    I["Infrastructure invoices, owner-supplied or billing export"] --> L
    S["svc.id.accounts: subscriptions and renewals"] --> L
    D["Deal costs: advisers, reports"] --> L
    L --> U["Unit costs: sixteen measures"]
    L --> B{"Budget envelope per category"}
    B -->|"under"| OK["Work continues"]
    B -->|"80 percent"| W["Warning in the digest"]
    B -->|"at the cap"| STOP["The gateway and the scheduler refuse new work"]
    U --> R["Weekly digest and the monthly review"]
    R --> K["Keep, cut or cancel: an L3 proposal, an L5 purchase"]
```

Rules:

1. **A budget stops work.** At the cap the gateway refuses the next call and
   the scheduler does not start the next run. It does not degrade silently
   and it does not borrow from another envelope (`BP4-D11`).
2. **Bill what ran, not what was planned.** The entry is written from the
   provider's usage record or invoice, never from an estimate made before the
   call. Where both exist they are reconciled and the difference is a row.
3. **Raising a budget is the owner's act.** Lowering one, or stopping a
   spender, is `L3`. An agent cannot raise the envelope it spends from.
4. **Deal costs are not platform costs.** An adviser's fee for one deal is
   booked to that deal and funded from acquisition funding, so that the
   platform's running cost is not flattered or inflated by a transaction.

### 3.2 Three kinds of money

```mermaid
flowchart TB
    O["Owner"] -->|"L5 funding decision"| P1["Platform operating account"]
    O -->|"L5 funding decision"| P2["Investment capital"]
    O -->|"L5 funding decision"| P3["Acquisition funding"]
    P1 --> X1["Build, models, infrastructure, data"]
    P2 --> X2["Simulated today. Real only by the owner's door"]
    P3 --> X3["Equity injection, deal costs, reserves"]
    X1 -.->|"never pays for"| X3
    X2 -.->|"never pays for"| X1
```

The separation is by account at the bank and by type in the ledger
([44](44-Financial-Accounting.md)). It exists because the commonest way a
small enterprise loses track is paying running costs out of money that was
meant to be capital, one month at a time.

### 3.3 Scenarios

The three tables below are arithmetic over `tools/finops-inputs.json`,
written by `bp4.py finops` and checked by `bp4.py check`. Token prices are
`R-25` [V]. The split per category is this review's recommended ceiling, not a
vendor quote. Eight input tokens per output token is an assumption [A]; the
risk-free rate is `R-33`; the 70% gross margin is an assumption [A] chosen for
illustration, and a services income would be lower.

<!-- finops:begin -->
| Budget / month | Build (agent sessions, CI) | Runtime models | Infrastructure | Data and services | Reserve | Sum |
|---|---|---|---|---|---|---|
| $100 | $20 (20%) | $40 (40%) | $25 (25%) | $0 (0%) | $15 (15%) | $100 |
| $250 | $100 (40%) | $75 (30%) | $35 (14%) | $0 (0%) | $40 (16%) | $250 |
| $500 | $200 (40%) | $150 (30%) | $60 (12%) | $40 (8%) | $50 (10%) | $500 |
| $1,000 | $300 (30%) | $350 (35%) | $120 (12%) | $130 (13%) | $100 (10%) | $1,000 |
| $2,500 | $500 (20%) | $900 (36%) | $350 (14%) | $500 (20%) | $250 (10%) | $2,500 |
| $5,000 | $800 (16%) | $1,800 (36%) | $800 (16%) | $1,100 (22%) | $500 (10%) | $5,000 |
| $10,000 | $1,200 (12%) | $3,500 (35%) | $2,000 (20%) | $2,300 (23%) | $1,000 (10%) | $10,000 |

| Budget / month | Model spend | Small tier tokens bought (M in + M out) | Balanced tier tokens bought (M in + M out) | Large tier tokens bought (M in + M out) |
|---|---|---|---|---|
| $100 | $40 | 246.2 + 30.77 | 12.3 + 1.54 | 6.2 + 0.77 |
| $250 | $75 | 461.5 + 57.69 | 23.1 + 2.88 | 11.5 + 1.44 |
| $500 | $150 | 923.1 + 115.38 | 46.2 + 5.77 | 23.1 + 2.88 |
| $1,000 | $350 | 2153.8 + 269.23 | 107.7 + 13.46 | 53.8 + 6.73 |
| $2,500 | $900 | 5538.5 + 692.31 | 276.9 + 34.62 | 138.5 + 17.31 |
| $5,000 | $1,800 | 11076.9 + 1384.62 | 553.8 + 69.23 | 276.9 + 34.62 |
| $10,000 | $3,500 | 21538.5 + 2692.31 | 1076.9 + 134.62 | 538.5 + 67.31 |

| Budget / month | Annual cost | Capital that a 4.46% risk-free yield needs to cover it | Revenue needed at 70% gross margin |
|---|---|---|---|
| $100 | $1,200 | $26,905.83 | $142.86 / month |
| $250 | $3,000 | $67,264.57 | $357.14 / month |
| $500 | $6,000 | $134,529.15 | $714.29 / month |
| $1,000 | $12,000 | $269,058.30 | $1,428.57 / month |
| $2,500 | $30,000 | $672,645.74 | $3,571.43 / month |
| $5,000 | $60,000 | $1,345,291.48 | $7,142.86 / month |
| $10,000 | $120,000 | $2,690,582.96 | $14,285.71 / month |

| Input tokens per output token | Output tokens for $75 at list price (M) | With 90% of input read from cache (M) | Cached and batched (M) |
|---|---|---|---|
| 4 | 4.17 | 6.51 | 13.02 |
| 8 | 2.88 | 5.75 | 11.50 |
| 20 | 1.50 | 4.26 | 8.52 |
| 50 | 0.68 | 2.59 | 5.17 |
<!-- finops:end -->

Reading the tables:

- **Build** is a ceiling for agent sessions and CI. The price of the
  subscription those sessions run on is not known to this review (`R-43`,
  `Q-22`). If the owner's plan costs more than the ceiling in a row, that row
  is not affordable as a whole and the owner should say so in `OD-06`.
- **Reserve** is not slack to spend. It absorbs a price change or a runaway
  loop, and what is left at month end stays in the account.
- **The fourth table is the one to act on.** The same 75 dollars buys between
  0.68 and 13 million output tokens depending on how the work is shaped.
  Caching a stable prefix and letting work wait for a batch are worth more
  than any choice between tiers. The cached columns leave out the cost of
  writing the cache, so they flatter (`R-26`).

| Scenario | Version | What it runs | What it must not buy | Move up when |
|---|---|---|---|---|
| $100 | A, minimal | One small host with the database on it, object storage for backups, the small tier with caching and batches, public data, mail alerts | Any paid data; a managed database; a second environment | — |
| $250 | A, **recommended** | The same, plus the balanced tier for document extraction and the challenge step, and room for build sessions | Paid data; anything always-on beyond one host | The first income, or a deal under a signed letter of intent whose costs are deal costs |
| $500 | A, with one trial | One paid source on trial under the rule in [22](22-Value-of-Information.md); managed backups | A second paid source before the first has paid its way | A source passes its review, and income covers half the budget |
| $1,000 | B, entry | A managed database, a staging environment, two or three sources, the large tier for diligence on a live deal | A broker, a stream processor, a second region | Income covers the budget for three months running |
| $2,500 | B | Read-only feeds from an owned company; a telemetry store; more model spend for monitoring | Regional cells; a warehouse without a measured need | An owned company whose reporting the platform runs |
| $5,000 | C, entry | Several environments; a warehouse if a measurement asks for one; several companies | Anything bought for scale that has not been measured | Platform income or a holding-company fee covers it |
| $10,000 | C | Every plane at enterprise scale | — | It needs 171,429 dollars a year of revenue at the assumed margin, more than the median cash flow of a small business for sale (`R-13`) [E] |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.acct.cost-recorded.v1` | `svc.acct.finops` | entry id, amount, currency, period, category, cause kind, cause id, source document hash | `svc.obs.slo`, the digest |
| `evt.acct.budget-threshold.v1` | `svc.acct.finops` | category, period, spent, ceiling, threshold reached (80 or 100) | `svc.ai.gateway`, `svc.ctl.scheduler`, the approvals inbox |
| `evt.acct.renewal-due.v1` | `svc.acct.finops` | account id, amount, renewal date, decisions the source changed in the period | `svc.data.voi`, the approvals inbox |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/acct/costs` | Cost entries, filtered by period, category and cause | L1 | filters in; entries and totals out |
| `GET /v1/acct/unit-costs` | The sixteen measures for a period | L1 | period in; measure, numerator, denominator, value out |
| `GET /v1/acct/budgets` | Envelopes and what is spent | L1 | period in; category, ceiling, spent out |
| `PUT /v1/acct/budgets/{category}` | Set a ceiling | L5 to raise, L3 to lower | ceiling, period, reason; an approval token when raising |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `acct.cost_entry` | id, period, category, cause_kind, cause_id, amount, currency, source_hash | `svc.acct.finops` | internal |
| `acct.budget` | category, period, ceiling, set_by, approval_id | `svc.acct.finops` | internal |
| `acct.unit_cost` | measure, period, numerator, denominator, value | `svc.acct.finops` | internal |

## 5. Brief coverage

"Do not fabricate pricing, revenue or guaranteed returns." No price here is
fabricated: each unit price has a source and a class in
`tools/finops-inputs.json`, and one that was not read stays [U]. Revenue
appears only as what a budget would need, never as a forecast. No return is
guaranteed or promised anywhere in this set.

### 5.1 The sixteen measures

Each is a ratio of two things the platform can count. "First real value" is
the Version in which the denominator first exists outside a test.

| Measure | Numerator | Denominator | First real value |
|---|---|---|---|
| Cost per agent | Model and tool cost tagged to the agent role | One role-month | A |
| Cost per model | Token cost by model tier | One tier-month | A |
| Cost per inference | Token cost of the call | One call | A |
| Cost per training run | Compute and data cost tagged to the run | One run | B; nothing is trained in A |
| Cost per dataset | Fees, storage and extraction cost | One dataset-month | A |
| Cost per subscription | The invoice | One subscription-month, beside the decisions it changed | A |
| Cost per experiment | Compute and model cost tagged to the experiment | One experiment with a recorded result | A |
| Cost per strategy | Research, data and simulation cost | One strategy through the proof ladder | A, simulated |
| Cost per transaction | Fees and platform cost | One booked transaction | B; no real transaction exists in A |
| Cost per acquisition evaluated | Model, data and adviser cost tagged to the deal | One deal that reached a recorded verdict | A |
| Cost per completed acquisition | All evaluation cost in the period, including the deals that died | One closed purchase | Only after a closing |
| Cost per business improvement | Platform and adviser cost of the initiative | One initiative with a measured result | B |
| Cost per software improvement | Session tokens and CI minutes | One merged change | A, today |
| Return on engineering investment | Value attributed to a change, less its cost | Its cost | A; expect it to be unmeasurable for most changes, and say so |
| Return on invested capital | Operating profit after tax | Capital invested | Only with real capital |
| Net economic contribution | All income, less all cost, less the risk-free yield on the capital tied up | — (a dollar figure) | A; negative today by the whole budget |

Two cautions. Cost per completed acquisition must carry the dead deals, or the
platform will appear cheap exactly when it is being unselective. And return on
engineering investment is honest only where a change can be tied to a
measured result; for the rest, report the cost and leave the return blank.

### 5.2 The seven calculations

Worked for the recommended 250 dollar scenario. All figures [E], from the
tables above.

| Calculation | Definition | At the 250 dollar scenario |
|---|---|---|
| Fixed expenses | Cost that does not move with use in the month | Build 100 and infrastructure 35: 135 dollars |
| Variable expenses | Cost that moves with use | Runtime models up to 75, data 0: at most 75 dollars |
| Cash runway | Cash set aside for the platform, divided by monthly cost | Twelve months without revenue needs 3,000 dollars set aside; the owner states the amount in `OD-04` |
| Break-even revenue | Monthly cost divided by gross margin | 357 dollars a month at a 70% margin |
| Required economic contribution | Cost plus the risk-free yield forgone on the capital the platform ties up | 3,000 dollars a year, plus 4.46% of any capital committed (`R-33`) |
| Funding requirements | Twelve months of the scenario plus one-off costs | 3,000 dollars; one-off costs of setting up are unknown (`Q-20`) |
| Cost sensitivity | Change in what a dollar buys when an input changes | The fourth table: a factor of nineteen between the worst and best row |

### 5.3 Separation the brief asks for

"Separate infrastructure operating expenses from investment capital and
business acquisition funding" is section 3.2. Nothing in the scenario tables
is capital, and no acquisition cost appears in them.

## 6. Controls and authorization

| Action | Level | Control |
|---|---|---|
| Read costs, budgets, unit costs | L1 | — |
| Tag an entry with a cause; reconcile an invoice | L2 | Reconciliation differences are rows, not corrections |
| Stop a spender; lower a ceiling; propose a cancellation | L3 | Reversible; recorded with the reason |
| Raise a ceiling; start a paid subscription; pay an invoice | L5 | The owner, with an approval token from `svc.sec.authority` |
| Move money between the three accounts | L5 | The owner; two records, one per ledger type |

Failure handling: if the cost ledger cannot be written, model calls stop
after a bounded number of unrecorded calls. Spending that cannot be recorded
is spending nobody approved.

## 7. Cost and value

The cost of this capability is small: three tables and one weekly job. Its
value is that every other proposal in this set can be asked the same
question, in dollars, and that the answer for a capability nobody uses is
visible within a month. Stop condition for FinOps itself: if the
`unattributed` bucket stays above a fifth of spend for two months, the tagging
design is wrong and is redone before anything else is added.

## 8. Validation

- `bp4.py check` proves the scenario tables equal the arithmetic of the inputs
  file, and that each allocation sums to its budget.
- Tests to write with the service, named for the property:
  `a_model_call_at_the_cap_is_refused_and_recorded`,
  `an_agent_cannot_raise_the_ceiling_it_spends_from`,
  `a_cost_entry_without_a_cause_is_booked_to_unattributed_and_counted`,
  `a_deal_cost_never_appears_in_the_platform_operating_total`.
- The first measured month replaces every [E] in section 5.2. Until then no
  unit cost in this set is a fact.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| A loop spends the month's model budget in a night | Work stops for the month | The cap refuses; a per-run ceiling sits under the monthly one |
| Prices change | Scenarios go stale | Prices live in one inputs file with their read date; the check fails if the document is not regenerated |
| Costs outside the ledger (a card charge nobody tagged) | The platform looks cheaper than it is | The account registry lists every paid account; the monthly close compares the card statement to the ledger |
| Optimizing cost before value exists | Effort spent saving cents | The only target in Version A is staying inside the envelope |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-25 | What did the platform actually cost in each of the last three months, across every account? No total exists in the repository | Owner, from statements | Phase 0 |
| Q-26 | Is the 25 dollar daily ceiling of ADR 0102 still wanted? Used in full it is three times the recommended budget | Owner | Phase 0 |
| Q-27 | What gross margin should break-even use for each income route? 70% is an illustration | Owner, per route in [71](71-Revenue-Generation.md) | Phase 3 |
