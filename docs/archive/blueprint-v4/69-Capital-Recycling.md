# 69. Capital recycling

> [Blueprint v4](README.md). Built today: nothing. Authority: proposals only.

## Order for every dollar that comes back

Money returned by a sale, a dividend or a refinancing follows v14.0 §49.2, with one addition for debt:

1. Tax on it, set aside the same day.
2. Claims the buyer could still make: escrow, indemnity, warranty. This money is not ours yet.
3. Debt that carries a personal guarantee.
4. Protected reserve back to its target.
5. Then the ranking in [document 72](72-Enterprise-Capital-Allocation.md), with Treasury bills as the default.

Paying down a 10.25% loan is a certain 10.25% before tax. Few opportunities beat that with certainty, so debt reduction usually wins while such debt exists.

## Waiting is allowed

Proceeds from a sale arrive in one lump, and a full account creates pressure to act. A 90-day rule applies: beyond taxes, debt and reserves, nothing above 10% of the proceeds is committed for 90 days. The idle money earns the bill rate meanwhile, and its cost is shown so that waiting stays a choice.

## Redeployment scenarios

| Scenario | Question it answers |
|---|---|
| Repay and rest | What does life look like with no debt? |
| Same again | Can we repeat what worked, at the current price of such companies? |
| Bolt-on | Does an existing company have a use at a higher return? |
| Spread out | Which mix lowers the chance that one event hurts everything? |
| Pay the owner | How much is enough? |

The last row is not a joke. A plan with no level at which risk stops growing always finds the next risk.

```mermaid
flowchart LR
  E[Exit proceeds] --> T[Tax]
  T --> C[Claims held back]
  C --> D[Guaranteed debt]
  D --> R[Reserve]
  R --> W[90-day wait in Treasury bills]
  W --> A[Allocation ranking]
  A --> O{Owner approves}
```

## Learning

After each exit the platform compares the original memo with what happened: price, cover each year, every improvement claimed and achieved, and time spent by the owner per month. The last is the figure most memos leave out, and the brief never mentions it. A company returning $80,000 a year for 30 hours a week is a job.
