# 101. Architecture decisions

> [Blueprint v4](README.md). Built today: 335 accepted or proposed records in `docs/adr`. Authority: all below are **proposals**.

## Status

Nothing here is in force. Numbers in `docs/adr` are claimed only when the owner wants a proposal turned into a record. The same list with status is in [decision-register.md](decision-register.md).

| Id | Proposal | Reason | What would make it wrong |
|---|---|---|---|
| P1 | Under a paper ceiling, let the REST venue adapter reach only a compiled list of sandbox hosts | A paper process can sign in to a real venue today, and one type is the only barrier between that session and orders | The adapter is removed altogether, which is simpler still |
| P2 | Accept or reject this set as the direction, and mark one blueprint as current | Five blueprints cannot govern | None |
| P3 | Add the acquisition mission to the product direction | Today's non-goals exclude it | The owner does not want to buy a company |
| P4 | New bounded context `qip-dealdesk`, outside the kernel | Kernel is too large | The desk needs trading types |
| P5 | Door 5, buying or selling companies, never opens to the system | Naming it keeps it shut | None |
| P6 | One host first; the cloud design is parked | $55 against $940 to $1,290 a month | A customer needs more |
| P7 | Remove or archive the seven crates without dependents | 18,628 lines nobody calls | An owner plan for one of them |
| P8 | One ledger type with a mandatory entity | Four rivals, no entity | None |
| P9 | One trial registry | Two counters undercount | None |
| P10 | Rename lead-lag results; one causal library | Word promises too much | None |
| P11 | Freeze quantum, mesh and regional cells | No measured benefit | Entry test passed |
| P12 | Extend the existing model gate (`qip-language-providers`, `AgentRuntime::complete`) with a second vendor, file input, hard money caps and a call log; eight roles, depth one | The gate exists, but nothing can read documents through it | Tests show rules suffice |
| P13 | Confidential content outside the event log, hash inside | Deletion duty against an unchangeable log | None |
| P14 | PostgreSQL as a readable copy in Version B | Files stop answering | Volume stays small |
| P15 | Durable log or refuse to start | One process defaults to memory | None |
| P16 | Expire owner questions after 60 days as "no" | 102 patches wait | Something vital expires |
| P17 | Tiered checks for small changes | 17 minutes for a word | A tier misses a real fault |

## Two examples in full

**P4.** *Context.* The deal work shares three things with trading: log, books, approvals. It shares no domain types. *Decision.* A service crate with pure functions and a state machine; the API calls it; it depends on core, events and nothing else. *Alternatives.* Extend the kernel (rejected: 52,165 lines); a separate repository (rejected: loses gates and log); a spreadsheet (**used first**, for three deals). *Consequence.* One more crate, seven fewer if P7 is accepted.

**P13.** *Context.* The log must never change, and agreements demand destruction. *Decision.* Content in a separate encrypted store with an expiry; the log keeps hash, class and time of destruction. *Consequence.* A replay after destruction shows that a file existed, and cannot show what it said. Accepted knowingly.

```mermaid
stateDiagram-v2
  Proposal --> Record: owner asks, number claimed
  Record --> Accepted
  Record --> Rejected
  Proposal --> Expired: 60 days
  Accepted --> Superseded
```
