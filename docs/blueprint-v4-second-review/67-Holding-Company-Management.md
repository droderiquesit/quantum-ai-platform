# 67 — Holding Company Management

How several businesses could be held without one of them sinking the others:
when a structure is worth its cost, what it does not protect, and how its
books are joined. Running one company is in
[62](62-Portfolio-Company-Operations.md); each entity's own books are in
[44](44-Financial-Accounting.md).

## 1. Verdict

- **Form no holding company now.** With nothing owned, a structure is a
  yearly bill with nothing to hold. The trigger is a second asset, or a first
  company with a reason a lawyer can name. Class `DEFER`, priority `PX`,
  Phase 21.
- **One thing is needed today and it costs nothing**: every financial record
  carries its entity, and entities are never netted. Adding that later means
  re-reading every entry.
- **A structure stops where a signature begins.** The largest liability in
  the example purchase is a 378,888 dollar loan the owner guarantees
  personally ([55](55-Acquisition-Financing.md)). No chain of companies
  stands between that promise and the owner's house (`OD-02`).
- **Separation is a habit, not a certificate.** Mixed bank accounts, unpaid
  loans between companies and unsigned agreements undo it.
- **The platform models and never forms.** It draws the structure, prices its
  upkeep and shows what falls with what. Counsel and an accountant decide
  (`OD-13`).

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| "A is a subsidiary of B", as a relationship between listed companies | `backend/crates/services/qip-world-model/src/relationship.rs` | TESTED | The right shape for ownership over time; it describes other people's companies |
| A graph of typed promises between parties, dated, that can be walked without looping; its own test has one party guaranteeing another | `reachable` in `backend/crates/services/qip-mesh/src/state.rs` | TESTED | `KEEP`: section 3.3 walks this shape. It returns who is reached and not yet how many dollars |
| How far one market cause reaches across regions of the simulated book | `backend/crates/libs/qip-risk/src/systemic.rs` | TESTED | Not this problem: it says itself that funding contagion between firms is not modelled |
| Entity on every entry; postings that balance per entity | [44](44-Financial-Accounting.md) | DOCUMENTED | The precondition for everything here |
| A legal entity of the owner's, an agreement between two, a consolidation | — | Absent: no Rust file models one [V] | Section 3 |

## 3. Design

### 3.1 The structure, if it is ever justified

```mermaid
flowchart TB
    OWN["The owner, a person"] --> H["Parent holding company"]
    OWN -.->|"personal guarantee reaches past every entity"| LEN["Lender to company A"]
    H --> A["Operating subsidiary A"]
    H --> B["Operating subsidiary B"]
    H --> T["Technology entity: the platform's income and costs"]
    H -.->|"only while a purchase is open"| ACQ["Acquisition entity"]
    ACQ -.->|"becomes, or merges into"| B
    LEN --> A
    T -->|"written service agreement, priced"| A
    T -->|"written service agreement, priced"| B
    A -->|"distribution, after lender, tax and reserve"| H
    B -->|"distribution"| H
    H --> POOL["The allocation rule of 72"]
```

### 3.2 The eight kinds, and when each earns its keep

| Kind | What it would do | Justified when | What defeats it |
|---|---|---|---|
| Parent holding company | Owns the others; receives distributions; makes the allocation decision | A second operating business is owned | Guaranteeing its subsidiaries' debts |
| Operating subsidiaries | One business each: its staff, contracts, customers and loan | The first purchase already is one | Sharing a bank account or signing for each other |
| Acquisition entities | Signs one purchase so that a failed one leaves nothing behind | An offer is near, and counsel wants one | A personal guarantee on its loan |
| Special purpose vehicles | Holds one asset with one set of investors | Outside investors join one deal (`OD-14`) | Reuse for a second purpose |
| Investment entities | Holds listed securities or fund interests | The holdings are large and an adviser gives a reason | Nothing gained in tax or liability |
| Technology entities | Owns the platform's contracts, income and costs | A customer pays, or a company is charged for it | Free use by the others |
| Shared service organizations | One team for bookkeeping, payroll and systems across companies | Three or more companies need the same work | Charging by feel and not by a written rate |
| Intellectual property entities | Holds code, brands and data and licenses them | The property has income of its own | Code that is public under a permissive licence (`OD-10`) |

An entity is proposed only if the loss it would contain, times the chance of
that loss, exceeds its yearly upkeep over the years it will exist. The upkeep
is a filing, a tax return, a bank account, insurance and a monthly close. Its
price was not researched and is unknown [U]. The accountant supplies it.

**A company bought with a programme loan has to run itself.** It approves its
own yearly budget and its own large spending, controls its own bank accounts,
and oversees staff who are its own employees. A service agreement that gives a
parent sole discretion over the business makes it ineligible (`R-64`). The
lender reads the agreement, so it is written before the loan and not after.

### 3.3 What falls with what

The question a structure must answer: if this entity fails, who else pays?
The platform answers it from a graph and not from an opinion.

1. Nodes are entities and people. Edges are promises: ownership, guarantees,
   loans, shared security, shared insurance, shared key people, contracts
   that end when another ends.
2. Fail one node. Follow every promise that then falls due.
3. Report, per node: dollars that become payable, by whom, and which other
   nodes then fail in turn.
4. Run it for each entity, and again for the owner being unavailable
   (`F84`).

On the example purchase the result is one line: if the company fails in its
first year, 355,646 dollars are owed ([68](68-Exit-Strategies.md), section
3.2), the business's assets are sold first, and the owner owes the rest
whatever the entity on the letterhead is.

### 3.4 Dealings between entities

- **In writing, before the first payment**: who does what, for how much, and
  how either side ends it.
- **At a price an outsider would accept.** The basis is stored with the
  agreement. Tax law in most places asks for this [A], and the accountant
  confirms it.
- **On both sets of books on the same day**, each naming the other's entry.
- **Settled in cash monthly.** A balance that only grows is a loan, and a
  loan between entities goes through the allocation rule and `L5`.
- **Permitted by the lender.** A loan agreement usually restricts payments to
  owners and related companies [A]. Its terms are typed facts in the covenant
  record and are checked first.

### 3.5 Joining the books

1. Every entity closes on its own first ([44](44-Financial-Accounting.md)).
   An open entity stops the consolidation.
2. Map each entity's accounts to one chart. An unmapped account stops it.
3. Add.
4. Remove dealings between entities, pair by pair. The two sides must agree
   to the cent. A pair that does not is a break in both books.
5. Show separately the share that belongs to anyone other than the owner.
6. Publish entity by entity first, and the total last.

The total answers one question: how is the whole doing? It never answers
"can we pay this?", because cash in one company does not pay another's bill.

### 3.6 Money moving up

A distribution is proposed in this order, and stops at the first "no":

lender's covenants still met after it, tax set aside, wages and suppliers
current, the company's own reserve at its floor, three months of forecast
cash above that floor, then the owner's signature. A company that cannot pay
its debts as they fall due pays its owner nothing. That is law in most
places [A] and policy here in all of them.

### 3.7 Versions

| Version | Structure |
|---|---|
| A | None. Entity on every record; the graph of 3.3 run on proposed purchases |
| B | One operating company; an acquisition entity if counsel asks; the first consolidated close if a second entity exists |
| C | A holding company, shared services with written rates, audited consolidation by an outside firm |

## 4. Contracts

Entities themselves are `acct.entity`, owned by
[44](44-Financial-Accounting.md).

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.ops.structure-changed.v1` | `svc.ops.holdco` | link or promise id, kind, from, to, amount, effective_on, document_hash | `svc.risk.enterprise`, `svc.obs.audit` |
| `evt.ops.consolidation-completed.v1` | `svc.ops.holdco` | period, entities, eliminated_pairs, breaks, digest | `svc.ctl.command` |

| Path | Purpose | Level | Fields |
|---|---|---|---|
| `GET /v1/ops/structure` | Entities, ownership and promises, as of a date | L1 | as_of |
| `GET /v1/ops/structure/failures` | What falls if a node fails | L1 | node; dollars payable, by whom, next failures |
| `POST /v1/ops/structure/models` | Model a proposed structure with its yearly upkeep | L2 | entities, promises, upkeep; marked as a model |
| `POST /v1/ops/consolidations` | Join a closed period | L2 | period; refused while an entity is open |
| `POST /v1/ops/distributions` | Propose a distribution through the order of 3.6 | L2; paying it is L5 | entity, amount |

| Table | Key columns | Owner | Class |
|---|---|---|---|
| `ops.ownership_link` | parent, child, share, valid_from, valid_to, document_hash | `svc.ops.holdco` | confidential |
| `ops.promise` | id, kind, promisor, beneficiary, amount, triggers, valid_from, released_at, document_hash | `svc.ops.holdco` | confidential |
| `ops.intercompany_agreement` | id, provider, receiver, service, rate, basis, ends_on | `svc.ops.holdco` | confidential |
| `ops.consolidation` | period, entity_count, eliminated, breaks, digest, signed_at | `svc.ops.holdco` | confidential |
| `ops.distribution_proposal` | id, entity, amount, first_refusal, decided_at | `svc.ops.holdco` | confidential |

## 5. Brief coverage

"Evaluate a future enterprise structure capable of managing multiple
independently operated businesses." Section 3.1 is the target and section 1
says why it is not built.

| Asked for | What the platform works out | What a professional decides |
|---|---|---|
| Ownership structure | Who owns what share, on any date | Who should |
| Capital allocation | Distributions enter [72](72-Enterprise-Capital-Allocation.md) like any other dollar | — |
| Liability separation | The failure graph of section 3.3 | Whether the separation would hold |
| Governance | Which acts need the owner, per entity ([86](86-Autonomy-Authorization.md)) | Officers, resolutions, voting |
| Intercompany transactions | Pairing, settlement, limits (section 3.4) | Price basis and wording |
| Consolidated financial reporting | Section 3.5 | Standards and audit |
| Distribution policies | Section 3.6 | Legality of a given payment |
| Tax implications | The entries a return needs | Everything else |
| Administrative expenses | Upkeep per entity, against the loss contained | The quote |
| Regulatory obligations | A dated register per entity ([90](90-Compliance-Governance.md)); as an example, federal ownership reporting ended for companies formed in the United States in August 2026 (`R-37`) | Which rules apply |

| The brief's sentences | How they are held |
|---|---|
| Provide architecture and financial modeling only. | No path here files, forms or signs |
| Obtain qualified legal and tax review before implementing entity structures or intercompany arrangements. | `EL-14` refuses an activity without a dated finding; `OD-13` |
| Never use entity structures to conceal beneficial ownership, evade obligations or misrepresent financial exposure. | The structure page always shows the person at the top, and every promise that reaches them. A model that hides either cannot be saved |

## 6. Controls and authorization

| Act | Level |
|---|---|
| Read, model, consolidate | `L1`, `L2` |
| Form or close an entity, sign an agreement between entities, give a guarantee, pay a distribution | `L5`, with counsel |
| Remove a promise from the graph | `L5`, with the release document |

## 7. Cost and value

- **Cost now**: one column. Later: two to four weeks of work [E, from the
  Phase 21 estimate], and professional fees that are unknown [U].
- **Value**: a failure in one business is known in advance to stop there, or
  known not to.
- **Stop condition**: one asset only. Phase 21 is not started.

## 8. Validation

- `an_entry_without_an_entity_is_refused`
- `a_pair_that_differs_by_a_cent_stops_the_consolidation`
- `a_guarantee_by_the_owner_appears_in_every_failure_result_it_reaches`
- `a_distribution_that_would_break_a_covenant_is_refused_before_it_is_proposed`
- `a_structure_model_without_a_person_at_the_top_cannot_be_saved`
- Mutation: drop guarantee edges from the graph; the third test must fail.
- Measures: days to a consolidated close; dollars that cross entities when
  the worst node fails.

Nothing here has been built.

## 9. Risks and open questions

| Risk | Consequence | Mitigation |
|---|---|---|
| Structure is built for its own sake | Fees with no benefit | The upkeep test of section 3.2 |
| The owner believes the entity protects them | A guarantee called without a plan (`F20`) | The graph always shows the promise |
| One company's trouble drains the others | Contagion | Monthly settlement; loans between entities at `L5` |
| Records too thin to defend the separation | A court ignores it | Agreements first, separate accounts, a close per entity |

| Q | Question | Who answers | Blocks |
|---|---|---|---|
| Q-294 | What would one additional entity cost a year in filings, returns, insurance and bookkeeping where the owner lives? | Accountant (`OD-13`) | Phase 21 |
