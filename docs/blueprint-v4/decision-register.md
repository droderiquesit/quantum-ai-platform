# Decision register

> [Blueprint v4](README.md). Reasons and counter-arguments are in [document 101](101-Architecture-Decisions.md).

All are open. The owner writes the decision and date. An accepted one becomes a numbered record in `docs/adr`, with the
number claimed in that index first.

| Id | Proposal | Documents | Recommendation | Decision | Date |
|---|---|---|---|---|---|
| P1 | Under a paper ceiling, let the REST venue adapter reach only a compiled list of sandbox hosts | 02, 108 | Yes, not urgent | open | |
| P2 | Accept or reject this set as the direction, and mark one blueprint as current | 116 | Yes, this week | open | |
| P3 | Add the acquisition mission to the product direction | 01 | Only if the owner truly wants to own a company. Decide first | open | |
| P4 | New bounded context `qip-dealdesk`, outside the kernel | 45, 102 | Yes | open | |
| P5 | Door 5, buying or selling companies, never opens to the system | 86 | Yes | open | |
| P6 | One host first; the cloud design is parked | 87, 93 | Yes | open | |
| P7 | Remove or archive the seven crates without dependents | 80, 106 | Yes, one by one | open | |
| P8 | One ledger type with a mandatory entity | 44 | Yes | open | |
| P9 | One trial registry | 33 | Yes | open | |
| P10 | Rename lead-lag results; one causal library | 09 | Yes | open | |
| P11 | Freeze quantum, mesh and regional cells | 36, 88 | Yes | open | |
| P12 | Extend the existing model gate with a second vendor, file input, money caps and a call log; eight roles, depth one | 27, 31 | Yes | open | |
| P13 | Confidential content outside the event log, hash inside | 24 | Yes | open | |
| P14 | PostgreSQL as a readable copy in Version B | 23, 105 | Yes | open | |
| P15 | Durable log or refuse to start | 104, 108 | Yes | open | |
| P16 | Expire owner questions after 60 days as "no" | 90 | Yes | open | |
| P17 | Tiered checks for small changes | 94, 109 | Yes | open | |

## Choices made while writing this set

| Choice | Reason |
|---|---|
| v14.0 kept as the base | Its locks, doors and evidence rules are sound |
| No code, rule or earlier document changed | The brief asks for architecture, and any change near the paper boundary deserves its own review |
| No decision record numbers claimed | Numbers are shared with parallel work, and proposals may be refused |
| 79 agent responsibilities placed in one table, 16 attributes given for the 8 real roles | The rest are programs, for which most attributes are the same |
| Roadmap phases keep the brief's numbers in a new order | Traceability |
| Probabilities and scores given as judgement | No data exists; the label says so |
