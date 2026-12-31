# 93. FinOps and economic management

> [Blueprint v4](README.md). Built today: cost router and budgets for a paper runtime; no real bill recorded. Authority: caps are set by the owner.

## Three moneys, never mixed

| Money | Pays for | This document covers it? |
|---|---|---|
| Platform operating expenses | Servers, models, data, retainers | Yes |
| Investment capital | Assets | No, [document 41](41-Capital-Management.md) |
| Business acquisition funding | Equity, deal costs | No, [document 55](55-Acquisition-Financing.md) |

The owner's coding subscription is a personal cost and is **not** in the tables. It belongs in the owner's own view of what the hobby or business costs.

## Seven scenarios

Computed by `tools/opex.py`, which refuses a plan above its budget. Prices are list prices of 2026-12-30 where a source exists (S18, S19) and planning assumptions elsewhere, above all for data, records and retainers.

| Budget | Planned spend | Fixed expenses | Variable expenses | Held back | 12 months at the plan | Cash runway of a $6,000 reserve, months |
|---:|---:|---:|---:|---:|---:|---:|
| $100 | $55 | $20 | $35 | $45 | $660 | 109.1 |
| $250 | $202 | $22 | $180 | $48 | $2,424 | 29.7 |
| $500 | $460 | $130 | $330 | $40 | $5,520 | 13.0 |
| $1,000 | $960 | $450 | $510 | $40 | $11,520 | 6.2 |
| $2,500 | $2,405 | $1,550 | $855 | $95 | $28,860 | 2.5 |
| $5,000 | $4,910 | $3,200 | $1,710 | $90 | $58,920 | 1.2 |
| $10,000 | $9,700 | $6,300 | $3,400 | $300 | $116,400 | 0.6 |

## Lines

| Budget | Line | Kind | USD a month |
|---:|---|---|---:|
| $100 | One small server, address, backups | fixed | 12 |
| $100 | Off-site encrypted backup | fixed | 3 |
| $100 | Domain and mail | fixed | 5 |
| $100 | Small model: triage, 100M in, 10M out | variable | 15 |
| $100 | Mid model: research, 10M in, 2M out, batch | variable | 20 |
| $250 | Server, backups, domain | fixed | 22 |
| $250 | Small model: 200M in, 20M out | variable | 30 |
| $250 | Mid model: 40M in, 6M out, batch | variable | 70 |
| $250 | Large model: 5M in, 1M out | variable | 40 |
| $250 | Court and registry records | variable | 40 |
| $500 | Server, managed copy of the database, backups | fixed | 60 |
| $500 | Models, all sizes | variable | 250 |
| $500 | Documents: 20,000 pages read twice | variable | 80 |
| $500 | Court, registry and one small paid feed | fixed | 70 |
| $1,000 | Two servers and database | fixed | 120 |
| $1,000 | Models | variable | 350 |
| $1,000 | Documents: 40,000 pages | variable | 160 |
| $1,000 | Data subscriptions | fixed | 180 |
| $1,000 | Accountant retainer, bookkeeping | fixed | 150 |
| $2,500 | Cloud runtime, database, monitoring | fixed | 450 |
| $2,500 | Models | variable | 855 |
| $2,500 | Data subscriptions | fixed | 600 |
| $2,500 | Professional retainers | fixed | 500 |
| $5,000 | Cloud runtime with standby | fixed | 1,200 |
| $5,000 | Models | variable | 1,710 |
| $5,000 | Data subscriptions | fixed | 1,000 |
| $5,000 | Professional retainers | fixed | 1,000 |
| $10,000 | Cloud runtime, two regions | fixed | 2,600 |
| $10,000 | Models | variable | 3,400 |
| $10,000 | Data subscriptions | fixed | 2,200 |
| $10,000 | Professional retainers | fixed | 1,500 |

**Advice: start on the $100 plan, move to $250 during a live deal, and go no higher before someone pays.** Above $1,000 the extra money buys availability and data that no customer has asked for.

## Break-even

Required economic contribution uses one rule: fixed expenses may take at most a quarter of monthly net income after variable costs.

| Plan | Break-even revenue, net income needed a month |
|---:|---:|
| $100 | $80 |
| $250 | $88 |
| $500 | $520 |
| $1,000 | $1,800 |
| $2,500 | $6,200 |
| $5,000 | $12,800 |
| $10,000 | $25,200 |

The rule is a cautious target for a solvent operation. Covering cost alone needs the planned spend itself. Funding requirements for a year without any income equal the 12-month column.

## Unit costs

| Measure | Now | How measured |
|---|---|---|
| Cost per inference | Screening one listing: $0.0011 | Gateway |
| Cost per agent, cost per model | Unknown; first number after a month | Gateway tags |
| Cost per acquisition evaluated | Desk memo $0.45 plus challenge $1.20 | Deal id on each call |
| Reading a 2,000-page data room twice | $8.00 | Same |
| Cost per completed acquisition | Dominated by professionals: tens of thousands | Books |
| Cost per training run, cost per experiment, cost per strategy | Cents of processor time today | Job table |
| Cost per dataset, cost per subscription | Registry | Monthly |
| Cost per transaction | Paper: zero | n/a |
| Cost per business improvement | Initiative record | [60](60-Business-Transformation.md) |
| Cost per software improvement, return on engineering investment | Tokens and owner hours against the predicted gain | 60 days after |
| Return on invested capital, net economic contribution | Yearly, by line of work | Books |

## Cost sensitivity

| Change | Effect on the $250 plan |
|---|---|
| Model prices double | +$140, plan breaks its budget; triage moves to fixed rules |
| Twice as many listings | +$1 for screening; negligible |
| All reading on the large model | About twice the middle model's cost |
| Existing cloud design applied | $940 to $1,290 a month, four times the budget |

```mermaid
flowchart LR
  C[Every call and invoice] --> T[Tag: job, deal, role]
  T --> B[(Books)]
  B --> M[Monthly page:<br/>cost, decisions served]
  M --> Q{Decision served?}
  Q -->|no, 60 days| CX[Cancel proposal]
  CAP[Caps] -->|before the call| C
```

## Controls

Hard cap per provider account, daily cap in the gateway, two warnings, prepaid credit where offered. New renewing cost: level 5. No pricing, revenue or return in this set is invented as fact: each is a source, an assumption or a calculation, marked as such.
