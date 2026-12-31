# 31. Model routing

> [Blueprint v4](README.md). Built today: cost router with rungs, one hosted adapter behind one gate, off by default; a separate development gateway. Authority: spends inside caps.

## One gateway

Every model call goes through one process that holds the keys, the caps and the log. The product gets no other path. The existing cost router chooses the rung, and the gateway enforces it.

```mermaid
flowchart TB
  J[Task] --> D{Deterministic<br/>method exists?}
  D -->|yes| R0[Code. No model]
  D -->|no| P{Data class allows<br/>a vendor?}
  P -->|no| LOC[Local model or person]
  P -->|yes| T{Task on the tested list?}
  T -->|no| BIG[Large model, logged as untested]
  T -->|yes| CH[Cheapest that passes its test]
  CH --> CK{Checks pass?}
  CK -->|no, once| UP[One tier up]
  UP --> CK2{Pass?}
  CK2 -->|no| HUM[Person]
```

## Tiers

List prices per million tokens on 2026-12-30 (S18). Batch work costs half, repeated text far less.

| Tier | In / out, USD | Tasks |
|---|---|---|
| 0 Code | 0 | Money, limits, matching, scoring |
| 1 Small | 0.10 / 0.50 | Sorting mail, first extraction, screening text |
| 2 Middle | 2 / 10 | Reading tax returns and contracts, summaries |
| 3 Large | 4 / 20 | Challenge, difficult reasoning, code |

Prices differ by a factor of 40 between tiers 1 and 3. Screening 1,000 listings at tier 1 costs about $1.10 ([93](93-FinOps.md)). So the choice of tier decides the bill, and it is made by tests.

## Factors

| Factor | Rule |
|---|---|
| Accuracy | Must pass the task's own test set, at least 50 real cases |
| Complexity | Measured by past failures on such tasks. Not guessed by another model |
| Privacy | Class of data decides first, before price |
| Cost | Cheapest that passes; batch when nobody waits |
| Latency | Matters only for chat on the phone |
| Economic value | Spend at most 1% of what the decision can save |

## Budgets

Per call, per run, per role per day, and per month. The cap is taken **before** the call, using the maximum output, and corrected afterwards. At 80% of the month low-value work stops. At 100% only safety work continues. A hard limit is also set at each provider, because ours could be wrong.

## Changing models

A new model runs the test sets, then shadows for a week, then takes over. Model names appear in one file. A yearly test turns the main vendor off for 72 hours (v14.0 §52), and at least 80% of the work must go on.

## Failure

| Failure | Response |
|---|---|
| Vendor outage | Second vendor for tested tasks, queue for others |
| Silent model change | Daily run of 20 fixed cases per task; a drop stops routing to it |
| Price rise | Caps hold; the monthly page shows cost per accepted answer |
| Prompt injection | The gateway gives no tools to reading tasks |
