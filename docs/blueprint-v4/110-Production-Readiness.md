# 110. Readiness to operate

> [Blueprint v4](README.md). Built today: not ready; nothing deployed. Authority: the owner declares it, with an outside check.

## Verdict today

**Not ready, in any part, for real money or for customers.** Ready for single-user trial on one host after phases 0 to 2.

## Gate for daily use by the owner

| Item | Evidence | State |
|---|---|---|
| Paper boundary intact, venue login hardened | Tests run and read | Boundary holds by reading; hardening open |
| Runs on one host for two weeks | Uptime record | Open |
| Restore from cold | Drill record | Open |
| Only the owner gets in | Attempt from another account | Open |
| Stop switch | Monthly test | Built, untried in operation |
| Five alerts fire | Records | Open |
| Spend caps | Cap reached on purpose | Open |
| Durable log | Restart keeps it | Open for one process |

## Gate for the first paying customer

All above, and: terms and privacy text reviewed by a lawyer; outside security test without serious findings; customer data under its own entity; refunds work; a person answers mail within a day; insurance considered; Door 1 accepted.

## Gate for a company purchase

| Item | Who confirms |
|---|---|
| Loss number and household plan written | Owner, and whoever shares the household |
| Earnings verified by a qualified accountant | Accountant |
| Documents and structure | Lawyer |
| Tax structure | Tax adviser |
| Insurance bound at closing | Broker |
| Cover rules met on verified earnings | Platform, checked by the accountant |
| Manager and transition in writing | Owner, seller |
| Platform's figures agree with the professionals' | All |

The platform is one voice in this list and never the last.

## Gate for real trading

Doors and evidence of v14.0 §48 and §59, unchanged. Not proposed here.

```mermaid
flowchart LR
  N[Today: not ready] --> O[Owner's daily use]
  O --> C[Paying customer]
  O --> B[Company purchase]
  O -. separate evidence, years .-> T[Real trading]
```

## Independent validation

Whoever builds does not sign. For the first gate a second agent run and the owner check. For the others, paid outsiders. A checklist filled in by its author has the value of the first column of [document 99](99-Architecture-Scorecard.md): an opinion.
