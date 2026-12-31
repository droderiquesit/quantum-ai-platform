# 107 — Implementation Roadmap

The order in which the design is built, what each phase must prove before the
next begins, and how one person with cloud agents delivers it. The backlog
behind each phase is in [108](108-Prioritized-Backlog.md), the gates a phase
is judged by are in [110](110-Production-Readiness.md), and the money is in
[93](93-FinOps.md). The phase tables below are generated from
`tools/roadmap.json`; change the data, then run `bp4.py roadmap`.

**The delivery plan of record is not this one.** On 2026-12-30 the owner
adopted phases 0 to 18 (`docs/blueprint/components/delivery-plan.md`,
ADR 0769) and kept the whole scope. This document answers the brief's own
twenty-seven phases and is advice on order, entry and stop conditions.
Section 3.5 maps one onto the other.

## 1. Verdict

- **All twenty-seven phases of the brief are kept, and the order is
  changed** (`BP4-D25`). Earning moves from twenty-third to the first thing
  after the foundation. Acquisition research moves ahead of knowledge,
  learning and research breadth. Memory, digital twins and outside-fund
  evaluation move back until there is something for them to work on.
- **The honest length of the bootstrap is 58 to 93 elapsed weeks to the
  readiness review, and 21 to 34 weeks to the first product** [E]. Those are
  serial sums for one developer. A plan that shows less has assumed a team
  that does not exist.
- **Producing code has never been this repository's constraint.** 1,084
  commits landed between 2026-12-06 and 2026-12-30 in the history this
  session can see, and nothing runs [V]. The constraints are the owner's
  open decisions, verification, and the owner's hours. The delivery approach
  limits work in progress; it does not add lanes.
- **Nine phases are entered on an event, not a date**: a purchase closing,
  income covering cost, a measured limit. Until then they are designs and
  cost nothing.
- **No phase opens a path to a venue or lets the platform move money.** The
  phase the brief calls limited authorized financial operations consists of
  acts the owner makes outside the platform and the platform records. The
  paper boundary's three layers are untouched in every phase (`BP4-D02`).
- **Building early is allowed; switching on early is not.** The owner's rule
  is that a capability may be built before it is used, and has its own
  switch, off by default. The entry criteria here say when building a phase
  is worth the hours, and when its switch may be asked for.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| A delivery order in the blueprint of record | `docs/blueprint/source/algorik-master-blueprint-v14.0.md` | DOCUMENTED | Earn first, trade last, four doors. This roadmap keeps that order and adds the acquisition phases it lacks |
| The implementation register | `docs/blueprint/assessment/`, `docs/blueprint/traceability-matrix.md` | DOCUMENTED | 1,584 rows; 1,459 flagged implemented, 210 deployable [V]. It tracks requirements, not phases |
| A delivery workflow for agents | `docs/claude/AUTONOMOUS_DELIVERY_WORKFLOW.md` | DOCUMENTED | The loop this document's section 3.3 narrows |
| Thirteen agent roles | `.claude/agents/` | IMPLEMENTED | Author, judge and reviewer already exist as separate roles |
| The gate for a change | `scripts/validate.sh`, `.github/workflows/ci.yml` | IMPLEMENTED | 16 to 17 minutes and about 104 job-minutes a pull request [V] |
| A handoff note between sessions | `scripts/handoff.sh` | IMPLEMENTED | State only; what makes one story per session workable |
| A fleet of forty tasks at 25 dollars a day | ADR 0102 | DOCUMENTED | Proposed, not accepted (`Q-26`). This roadmap does not use it |
| Phase exit criteria, stop conditions, estimates | — | Absent | No existing document states when a phase is finished or when to stop |

## 3. Design

### 3.1 How the order was chosen

Five rules, applied in this order. Where two conflict, the earlier wins.

1. **Decisions before construction.** Four owner decisions gate Phase 0;
   two more were answered on 2026-12-30.
   Building ahead of them produced the breadth [02](02-Existing-Architecture-Audit.md)
   measures.
2. **Controls before the capability they control.** The cost ledger precedes
   every feature that spends. The protected list precedes every capability
   that prepares an act for another person.
3. **The mission's order of obligations** ([01](01-Platform-Mission.md)
   section 3.2): stay lawful and solvent, keep true records, earn, research
   acquisitions, own one business, allocate, scale.
4. **Each phase ends in something the owner can use or a recorded "no".** A
   phase whose only output is a layer was merged into the phase that uses it.
5. **A phase with no subject is deferred, not built.** Memory waits for
   things to remember, twins for something to be a twin of, fund evaluation
   for capital to commit.

A phase number is an identifier and not a rank. Other documents cite phases
by number, so the numbers are stable; the dependency graph and the order
table below say what may run when. Phase 8 is the clearest case: it depends
only on Phase 2, and runs beside Phases 3 to 7 at about one day a week
(`Q-66`).

### 3.2 The phases

<!-- roadmap:begin -->
**Where each of the brief's phases went.** The left column is the brief's wording.

| The brief's phase | Phase here | Why |
|---|---|---|
| Phase 0 — Architecture validation | 0 Decide, connect, measure | Kept first. Validation without decisions changes nothing, so the open owner decisions and the first connections of finished code are added to it |
| Phase 1 — Core platform foundation | 1 Lean runtime and cost ledger | Kept, and made smaller: one process that does not link the decision kernel, one system of record, one object store, and the cost ledger before any feature |
| Phase 2 — Identity, security and governance | 2 Authority, identity and accounts | Kept. The protected list and unforgeable approval come before any capability that could reach another person |
| Phase 3 — Account and credential management | 2 Authority, identity and accounts | Merged into Phase 2. With one owner the account registry is a few tables behind the same guard, not a phase |
| Phase 4 — Data acquisition and connectors | 3 Sourcing | Narrowed. Connectors are built for the sources a decision needs, starting with candidate companies, each with its licensing posture recorded first |
| Phase 5 — Knowledge and memory | 11 Knowledge and memory | Moved later. Memory is worth building once there are cases, memos and declined decisions to remember |
| Phase 6 — AI gateway and agents | 1 Lean runtime and cost ledger, 14 Continuous learning and model routing | Split. The gateway is wired behind the cost ledger in Phase 1; routing by measured quality and the roster cap wait for evaluation sets in Phase 14 |
| Phase 7 — Scientific research | 9 Research discipline and sandbox | Kept as discipline, not breadth: pre-registration, scored forecasts and a sandbox with no credentials |
| Phase 8 — Financial accounting and risk | 10 Books and enterprise risk | Kept. Real and simulated money are separated in types and every limit is proven to fire before any real act is recorded |
| Phase 9 — Investment research | 12 Investment research and paper-trading validation | Merged with paper trading into one test of the existing cycle against baselines |
| Phase 10 — Paper trading | 12 Investment research and paper-trading validation | Already built. What is missing is the proof that it earns its keep and replays from its log |
| Phase 11 — Business acquisition discovery | 3 Sourcing | Moved earlier. Finding companies is the first step of that engine, and nothing of it exists |
| Phase 12 — Valuation and due diligence | 4 Valuation and document intake, 6 Due diligence and capital allocation | Split, because valuation needs only documents and arithmetic while diligence needs advisers and capital decisions |
| Phase 13 — Financing and investor intelligence | 5 Financing model, 7 Counterparties | Split. The financing model is deterministic and comes first; counterparty research waits for the securities and guarantee decisions |
| Phase 14 — Private equity fund evaluation | 22 Private equity fund evaluation | Moved late and deferred. It needs capital that could be committed and facts about the owner that are not on record |
| Phase 15 — Autonomous software engineering | 13 Engineering factory and self-healing | Kept, after the authority kernel, because merge authority is a level like any other |
| Phase 16 — Continuous learning | 14 Continuous learning and model routing | Kept, after scored records exist to learn from |
| Phase 17 — Digital twins | 23 Digital twins | Moved late and deferred. A twin needs a company or a validated portfolio to be a twin of |
| Phase 18 — Mobile executive management | 2 Authority, identity and accounts, 15 Command center | Split. The approvals inbox and the stop switch arrive with the authority kernel; the dashboards arrive when the records behind them exist |
| Phase 19 — Independent production readiness | 16 Independent readiness review | Kept, and made a gate: Phase 17 cannot start while a P0 gate fails |
| Phase 20 — Limited authorized financial operations | 17 Limited authorized financial operations | Kept last among the bootstrap phases. Every act is the owner's, made outside the platform and recorded in it |
| Phase 21 — Portfolio company management | 18 Portfolio company management | Kept, and entered only when a purchase has closed |
| Phase 22 — Business transformation | 19 Business transformation | Kept, after a year of results from one company |
| Phase 23 — Additional revenue generation | 8 First revenue experiments | Moved much earlier. The mission's order is earn, then acquire, and income is what pays for every later phase |
| Phase 24 — Mergers and business scaling | 20 Mergers and scaling | Kept, after one company has succeeded once |
| Phase 25 — Advanced intelligence and quantum research | 24 Advanced intelligence and quantum research | Kept as a time-boxed research track against a classical baseline, never on the critical path |
| Phase 26 — Economically justified expansion | 21 Holding company, exits and recycling, 25 Version B migration, 26 Version C migration | Split into the holding structure and the two migrations, each with a measured trigger |

**The phases at a glance.** Weeks are elapsed weeks for one developer, an estimate [E].

| # | Phase | Version | Priority | Depends on | Owner decisions | Weeks | Scenario a month |
|---|---|---|---|---|---|---|---|
| 0 | Decide, connect, measure | A | `P0` | — | `OD-06`, `OD-09`, `OD-10`, `OD-11` | 1 to 2 | $250 |
| 1 | Lean runtime and cost ledger | A | `P0` | 0 | `OD-18`, `OD-19`, `OD-20` | 4 to 6 | $250 |
| 2 | Authority, identity and accounts | A | `P0` | 1 | `OD-16` | 4 to 6 | $250 |
| 3 | Sourcing | A | `P1` | 2 | `OD-04`, `OD-05`, `OD-15` | 4 to 6 | $250 |
| 4 | Valuation and document intake | A | `P1` | 3 | `OD-12` | 4 to 6 | $250 |
| 5 | Financing model | A | `P1` | 4 | `OD-02`, `OD-03` | 3 to 4 | $250 |
| 6 | Due diligence and capital allocation | A | `P1` | 4, 5 | `OD-13` | 4 to 6 | $250 |
| 7 | Counterparties | A | `P2` | 5, 6 | `OD-14` | 3 to 5 | $250 |
| 8 | First revenue experiments | A | `P1` | 2 | `OD-21` | 4 to 8 | $250 |
| 9 | Research discipline and sandbox | A | `P1` | 1 | `OD-17` | 3 to 5 | $250 |
| 10 | Books and enterprise risk | A | `P1` | 2 | `OD-04` | 4 to 6 | $250 |
| 11 | Knowledge and memory | A | `P2` | 1, 4 | — | 3 to 5 | $250 |
| 12 | Investment research and paper-trading validation | A | `P1` | 9, 10 | `OD-08` | 4 to 8 | $250 |
| 13 | Engineering factory and self-healing | A | `P2` | 2 | — | 4 to 6 | $250 |
| 14 | Continuous learning and model routing | A | `P2` | 9, 11 | — | 4 to 6 | $250 |
| 15 | Command center | A | `P2` | 2, 10 | — | 3 to 5 | $250 |
| 16 | Independent readiness review | A | `P1` | 1, 2, 10, 13, 15 | — | 2 to 3 | $250 |
| 17 | Limited authorized financial operations | A | `PX` | 6, 7, 16 | `OD-02`, `OD-04`, `OD-08`, `OD-13` | 2 to 4 | $250 |
| 18 | Portfolio company management | B | `PX` | 17 | `OD-05` | 6 to 10 | $1,000 |
| 19 | Business transformation | B | `PX` | 18 | — | 6 to 12 | $1,000 |
| 20 | Mergers and scaling | B | `PX` | 19 | `OD-14` | 6 to 12 | $2,500 |
| 21 | Holding company, exits and recycling | B | `PX` | 18 | `OD-13` | 4 to 8 | $1,000 |
| 22 | Private equity fund evaluation | A | `PX` | 10, 12 | `OD-03`, `OD-04` | 3 to 5 | $250 |
| 23 | Digital twins | B | `PX` | 11, 18 | — | 4 to 8 | $1,000 |
| 24 | Advanced intelligence and quantum research | A | `P3` | 9, 14 | — | 4 to 8 | $250 |
| 25 | Version B migration | B | `PX` | 16 | `OD-06`, `OD-18` | 3 to 5 | $1,000 |
| 26 | Version C migration | C | `PX` | 20, 25 | `OD-06` | 12 to 24 | $5,000 |

```mermaid
flowchart TB
    subgraph VA["Version A"]
        P0["0 Decide, connect, measure"]
        P1["1 Lean runtime and cost ledger"]
        P2["2 Authority, identity and accounts"]
        P3["3 Sourcing"]
        P4["4 Valuation and document intake"]
        P5["5 Financing model"]
        P6["6 Due diligence and capital allocation"]
        P7["7 Counterparties"]
        P8["8 First revenue experiments"]
        P9["9 Research discipline and sandbox"]
        P10["10 Books and enterprise risk"]
        P11["11 Knowledge and memory"]
        P12["12 Investment research and paper-trading validation"]
        P13["13 Engineering factory and self-healing"]
        P14["14 Continuous learning and model routing"]
        P15["15 Command center"]
        P16["16 Independent readiness review"]
        P17["17 Limited authorized financial operations"]
        P22["22 Private equity fund evaluation"]
        P24["24 Advanced intelligence and quantum research"]
    end
    subgraph VB["Version B"]
        P18["18 Portfolio company management"]
        P19["19 Business transformation"]
        P20["20 Mergers and scaling"]
        P21["21 Holding company, exits and recycling"]
        P23["23 Digital twins"]
        P25["25 Version B migration"]
    end
    subgraph VC["Version C"]
        P26["26 Version C migration"]
    end
    P0 --> P1
    P1 --> P2
    P2 --> P3
    P3 --> P4
    P4 --> P5
    P4 --> P6
    P5 --> P6
    P5 --> P7
    P6 --> P7
    P2 --> P8
    P1 --> P9
    P2 --> P10
    P1 --> P11
    P4 --> P11
    P9 --> P12
    P10 --> P12
    P2 --> P13
    P9 --> P14
    P11 --> P14
    P2 --> P15
    P10 --> P15
    P1 --> P16
    P2 --> P16
    P10 --> P16
    P13 --> P16
    P15 --> P16
    P6 --> P17
    P7 --> P17
    P16 --> P17
    P17 --> P18
    P18 --> P19
    P19 --> P20
    P18 --> P21
    P10 --> P22
    P12 --> P22
    P11 --> P23
    P18 --> P23
    P9 --> P24
    P14 --> P24
    P16 --> P25
    P20 --> P26
    P25 --> P26
```

**One developer works in series.** The order below covers the phases that are entered by finishing the one before; it respects every dependency, and the running totals are the sums of the estimates, not a promise.

| Order | Phase | Weeks | Running weeks | Running cost at the scenario | Milestone |
|---|---|---|---|---|---|
| 1 | 0 Decide, connect, measure | 1 to 2 | 1 to 2 | $58 to $115 | Direction decided, baselines dated |
| 2 | 1 Lean runtime and cost ledger | 4 to 6 | 5 to 8 | $289 to $461 |  |
| 3 | 2 Authority, identity and accounts | 4 to 6 | 9 to 14 | $520 to $807 | Foundation: metered runtime, unforgeable approval |
| 4 | 3 Sourcing | 4 to 6 | 13 to 20 | $751 to $1,153 |  |
| 5 | 8 First revenue experiments | 4 to 8 | 17 to 28 | $982 to $1,615 |  |
| 6 | 4 Valuation and document intake | 4 to 6 | 21 to 34 | $1,213 to $1,961 | The recommended first product: a weekly digest and a reproducible valuation memo |
| 7 | 9 Research discipline and sandbox | 3 to 5 | 24 to 39 | $1,386 to $2,249 |  |
| 8 | 5 Financing model | 3 to 4 | 27 to 43 | $1,559 to $2,480 |  |
| 9 | 10 Books and enterprise risk | 4 to 6 | 31 to 49 | $1,790 to $2,826 |  |
| 10 | 6 Due diligence and capital allocation | 4 to 6 | 35 to 55 | $2,021 to $3,172 |  |
| 11 | 7 Counterparties | 3 to 5 | 38 to 60 | $2,194 to $3,460 | A case can be carried to the owner's decision |
| 12 | 13 Engineering factory and self-healing | 4 to 6 | 42 to 66 | $2,425 to $3,806 |  |
| 13 | 11 Knowledge and memory | 3 to 5 | 45 to 71 | $2,598 to $4,094 |  |
| 14 | 12 Investment research and paper-trading validation | 4 to 8 | 49 to 79 | $2,829 to $4,556 |  |
| 15 | 14 Continuous learning and model routing | 4 to 6 | 53 to 85 | $3,060 to $4,902 |  |
| 16 | 15 Command center | 3 to 5 | 56 to 90 | $3,233 to $5,190 |  |
| 17 | 16 Independent readiness review | 2 to 3 | 58 to 93 | $3,348 to $5,363 | Judged ready, or told why not |
| 18 | 17 Limited authorized financial operations | 2 to 4 | 60 to 97 | $3,463 to $5,594 | First real act, by the owner |

**Entered on an event, not on a date.** These phases are designs until their entry criterion is met, so they have no place in the running total.

| Phase | Entered when | Weeks | Platform cost of the phase |
|---|---|---|---|
| 22 Private equity fund evaluation | Capital exists that could be committed, and the owner asks (`Q-13`) | 3 to 5 | $173 to $288 at $250 a month |
| 24 Advanced intelligence and quantum research | Phases 9 and 14 have exited, and the owner has set a yearly cap on hours and dollars for the track | 4 to 8 | $231 to $462 at $250 a month |
| 25 Version B migration | Income has covered the budget for three months or a purchase has closed, and one bottleneck is measured | 3 to 5 | $692 to $1,154 at $1,000 a month |
| 18 Portfolio company management | A purchase has closed by the owner's acts. Until then this phase is a design | 6 to 10 | $1,385 to $2,308 at $1,000 a month |
| 21 Holding company, exits and recycling | A company is owned and a second asset or entity is in prospect | 4 to 8 | $923 to $1,846 at $1,000 a month |
| 19 Business transformation | Phase 18 has six months of clean reporting | 6 to 12 | $1,385 to $2,769 at $1,000 a month |
| 23 Digital twins | A company is owned and has six months of data, or the paper cycle has passed Phase 12 | 4 to 8 | $923 to $1,846 at $1,000 a month |
| 20 Mergers and scaling | Phase 18's exit: one company at or above plan for twelve months | 6 to 12 | $3,462 to $6,923 at $2,500 a month |
| 26 Version C migration | Several companies or paying customers, and a limit measured in Version B | 12 to 24 | $13,846 to $27,692 at $5,000 a month |

**What an owner decision changes.** Weeks are the serial total of the phases that remain in the bootstrap order.

| Decision | If the answer is | Bootstrap weeks | What the roadmap becomes |
|---|---|---|---|
| `OD-01` | Acquisitions stay out of scope. **Not the owner's answer**: on 2026-12-30 they were kept as one engine of eight | 42 to 70 | Shown only to price the choice. Phases 3 to 7 and 18 to 21 are struck. Phase 17 shrinks to the owner's own purchases and payments. The platform is a research and earning tool |
| `OD-02` | v14.0's two rules stay: no debt the owner is personally liable for, and no purchase before 250,000 dollars of capital | 60 to 97 | Phase 5 models only structures without a personal guarantee. A purchase is by cash and seller note, and waits for the capital |
| `OD-06` | The budget is 100 dollars a month, not 250 | 60 to 97 | The build line falls to 20 dollars a month. The estimates in weeks no longer hold and must be measured, not scaled |
| `OD-14` | Outside money is never raised | 60 to 97 | Phase 7 keeps sellers, brokers and lenders and drops investor research. Phase 20 is bounded by the owner's own capital |
| `OD-17` | No language but Rust, anywhere | 60 to 97 | Phase 9 builds the sandbox in Rust or not at all. Statistical work that needs a mature library waits for an audited crate |
| `OD-19` | The storage refusals stand | 60 to 97 | Phase 1 keeps every new record on the journal. Queries across cases cost more to write, and Phase 11 has no vector index |
| `OD-20` | The small start waits with the rest of ADR 0768 | 60 to 97 | The written start stays three execution regions, which the budget cannot pay for. Phase 1 is built and tested, and nothing is deployed until the record changes |
| `OD-21` | No income from outside yet | 56 to 89 | Phase 8 is struck. Every month is then paid from savings, and the checkpoints of [97](97-Failure-Scenarios.md) that count customers cannot be met |

### Phase 0: Decide, connect, measure

Version A, priority `P0`. In the brief's numbering: "Phase 0 — Architecture validation".

| Attribute | Content |
|---|---|
| Objectives | Close the four owner decisions that are still open, connect finished code that no program contains, and record the baselines every later phase is measured against |
| Technical requirements | The crate classification committed as a file the pipeline reads, deciding only when each crate's tests run; the default pull-request path cut to the core crates, the crates a change can feel and the boundary suites (`Q-56`); the nine fitness functions of [80](80-Architecture-Optimization.md) measured in the pipeline; the first of the seven unlinked crates connected; the repository made private, or cleaned of two files' identifiers and of three licensed template packages (`OD-10`); the abandoned development project closed or funded on purpose, and the two workflows that cannot pass switched off (`OD-11`) |
| Dependencies | owner decisions `OD-06`, `OD-09`, `OD-10`, `OD-11` |
| Deliverables | The amended non-goals that let the working agreement match the owner's answer to `OD-01`; one decision record for the tiered checks, its number claimed in the index first; a dated baseline of every measure in [98](98-Performance-Metrics.md) that can be measured today; the stop rules of [97](97-Failure-Scenarios.md) section 3.3 with dates |
| Entry criteria | The owner has read [00](00-Executive-Summary.md) and the decision register |
| Exit criteria | Each of the four open decisions is recorded as accepted, amended or declined; the fitness functions have a first value; the baseline is dated |
| Acceptance criteria | A fault planted in a crate on the slow schedule is caught by the nightly run, and the same fault in a core crate stops the pull request; `bp4.py check` passes; the session-start token count is measured before and after |
| Estimated effort | 1 to 2 elapsed weeks [E], confidence high |
| Operating expenses | $58 to $115 of platform cost at the $250 a month scenario of [93](93-FinOps.md). Outside the platform: none |
| Risks | A test tier hides a break until the night (`Q-56`); the decisions wait and the phase stretches with them; three months of real cost cannot be reconstructed (`Q-25`) |
| Success metrics | Input tokens to open a session against 117,072; job-minutes per pull request against about 104; owner decisions still open |
| Stop conditions | The four decisions are still open a month after they were put. Work then continues on the owner's delivery plan alone, and this order is withdrawn |
| Rollback strategy | Revert the classification and path-filter commits. Nothing is deleted or closed in this phase |

### Phase 1: Lean runtime and cost ledger

Version A, priority `P0`. In the brief's numbering: "Phase 1 — Core platform foundation"; "Phase 6 — AI gateway and agents".

| Attribute | Content |
|---|---|
| Objectives | Run one always-on process that a single person can understand and pay for, with every dollar it spends metered and capped |
| Technical requirements | The composition root `qip-hq`, linking an allow-list of existing crates and not the decision kernel (`Q-07`); the system of record that `OD-19` chooses, with migrations and an outbox; the object store for raw documents and backups; the cost ledger and budgets of [93](93-FinOps.md); the existing model gateway linked behind that ledger; the existing paper cycle run as a nightly job (`Q-53`), with every forecast it makes written to the ledger of [11](11-World-Models.md) and scored at its horizon, because a record can only be earned with time; a nightly backup with a restore test |
| Dependencies | Phases 0; owner decisions `OD-18`, `OD-19`, `OD-20` |
| Deliverables | The process running where `OD-18` puts it; a weekly cost digest; a green restore test; the nightly paper cycle recorded, and its forecasts with it; a record for the envelope reuse of [104](104-Event-Schemas.md) (`Q-57`) |
| Entry criteria | Phase 0 has exited; `OD-18`, `OD-19` and `OD-20` are answered |
| Exit criteria | Seven consecutive days in which the paper cycle ran, the backup restored in test, every model call was metered, and a budget stop was demonstrated |
| Acceptance criteria | A job that would cross its budget is refused and the refusal is a record; the restore drill `F64` passes; the allow-list test fails when the root is made to link the kernel; no secret is read from the environment |
| Estimated effort | 4 to 6 elapsed weeks [E], confidence medium |
| Operating expenses | $231 to $346 of platform cost at the $250 a month scenario of [93](93-FinOps.md). Outside the platform: hosting inside the infrastructure line of the scenario; the free limits of the managed runtime are unread (`R-44`) |
| Risks | `OD-19` is declined and the new records live on the journal, which costs more to query ([05](05-Target-Architecture.md) section 8); the root drifts toward the kernel one convenient import at a time; the host's price or limits surprise |
| Success metrics | Monthly cost against budget; share of model calls metered, target all; restore time; nights the cycle ran |
| Stop conditions | Two months over budget without the owner raising it, or two failed restores in a row: feature work stops until fixed |
| Rollback strategy | Stop the process. The existing binaries and workflows are untouched, and the store exports to files |

### Phase 2: Authority, identity and accounts

Version A, priority `P0`. In the brief's numbering: "Phase 2 — Identity, security and governance"; "Phase 3 — Account and credential management"; "Phase 18 — Mobile executive management".

| Attribute | Content |
|---|---|
| Objectives | Make it structurally impossible for anything but the owner to authorize a protected act, and know every account the enterprise holds |
| Technical requirements | The library `qip-authority`: the nineteen protected acts as a closed list in code, three principals, and approval as a signature made on the owner's device over the exact request ([86](86-Autonomy-Authorization.md)); identity on passkeys ([19](19-Identity-Architecture.md)); the account registry holding references and never a credential ([17](17-Account-Management.md), [20](20-Secrets-Management.md)); read-only mail intake ([18](18-Email-Management.md)); the approvals inbox and the stop switch in the portal; a recorded challenge for every `L4` and `L5` request ([85](85-Independent-Challenge.md)) |
| Dependencies | Phases 1; owner decisions `OD-16` |
| Deliverables | The authority kernel; the inbox and stop switch; an account inventory the owner has filled in; the challenge record |
| Entry criteria | Phase 1 has exited; `OD-16` is answered |
| Exit criteria | Every request carries a level, an `L5` request cannot proceed without a valid token, and no agent principal can raise its own level |
| Acceptance criteria | A forged, replayed, expired or altered approval is refused, each by its own test; the refusal of self-raised authority is proven by test and mutation; the review is by an agent that did not write the code |
| Estimated effort | 4 to 6 elapsed weeks [E], confidence medium |
| Operating expenses | $231 to $346 of platform cost at the $250 a month scenario of [93](93-FinOps.md). Outside the platform: none |
| Risks | The approving device is lost and there is no recovery path; the kernel grows past what one person can read; a second vocabulary for authority returns |
| Success metrics | Acts performed without a level, target none; time from request to the owner's decision; lines in the kernel against 5,000 |
| Stop conditions | An independent review finds a way for a principal other than the owner to mint or reuse an approval. No later phase starts until it is closed |
| Rollback strategy | Switch the inbox off. The platform returns to preparing documents, which is all Version A does with a protected act anyway |

### Phase 3: Sourcing

Version A, priority `P1`. In the brief's numbering: "Phase 4 — Data acquisition and connectors"; "Phase 11 — Business acquisition discovery".

| Attribute | Content |
|---|---|
| Objectives | Give the owner a weekly ranked list of candidate companies that fit a written thesis, each traceable to a lawful source |
| Technical requirements | The thesis and the company and deal records of [45](45-Private-Equity-Architecture.md) and [47](47-Deal-Origination.md); intake from saved-search alerts the owner sets up, where the marketplace's terms allow software to read them (`R-46`), and from public registries ([14](14-Global-Data-Intelligence.md), [15](15-Data-Discovery.md)); licensing posture recorded before a source is used ([16](16-Data-Procurement.md)); entity resolution with the existing crate; screening and scoring ([48](48-Business-Discovery.md)); the value-of-information ledger ([22](22-Value-of-Information.md)) |
| Dependencies | Phases 2; owner decisions `OD-04`, `OD-05`, `OD-15` |
| Deliverables | A weekly digest with reasons; the declined list with reasons; a source ledger with cost and yield |
| Entry criteria | Phase 2 has exited; `OD-04`, `OD-05` and `OD-15` answered |
| Exit criteria | Four consecutive digests rated by the owner, with the ranking beating a random order on those ratings |
| Acceptance criteria | No candidate without a source record; no source without a licensing posture; no automated extraction where terms forbid it (`R-21`); duplicates across sources are merged by test |
| Estimated effort | 4 to 6 elapsed weeks [E], confidence medium |
| Operating expenses | $231 to $346 of platform cost at the $250 a month scenario of [93](93-FinOps.md). Outside the platform: none at this scenario: the data line is zero, so only free and lawful sources |
| Risks | Marketplace terms forbid software from reading alerts, so the channel becomes manual; few listings fit the thesis; listings that reach the public are the ones insiders passed on |
| Success metrics | Qualified candidates a week; the owner's rating of each digest; cost per qualified candidate; share of candidates with complete provenance |
| Stop conditions | The search budget and date of `Q-47` are reached with nothing worth valuing. The thesis changes or the search ends (`F14`) |
| Rollback strategy | Disable the intake jobs. Nobody outside was contacted, so there is nothing to unwind |

### Phase 4: Valuation and document intake

Version A, priority `P1`. In the brief's numbering: "Phase 12 — Valuation and due diligence".

| Attribute | Content |
|---|---|
| Objectives | Value a candidate from the documents the owner supplies, with every figure traceable to a page and every sum checked |
| Technical requirements | Immutable raw documents in the object store; extraction with arithmetic reconciliation ([50](50-Financial-Due-Diligence.md)); normalized facts and adjustments, and the valuation methods of [49](49-Business-Valuation.md) as deterministic code; the build-or-buy comparison of [45](45-Private-Equity-Architecture.md); the tiers that may read a confidential document enforced by the gateway (`OD-12`, `R-27`, `Q-24`) |
| Dependencies | Phases 3; owner decisions `OD-12` |
| Deliverables | A valuation memo with a range and its sensitivities; the adjustment schedule; the comparison with building a competing company |
| Entry criteria | Phase 3 has exited with at least one candidate, or a public example to work on; `OD-12` is answered |
| Exit criteria | Three cases whose valuation is reproduced from the records alone |
| Acceptance criteria | Errors seeded into test documents are caught by reconciliation; a memo figure with no source is refused; a confidential document sent to a tier outside the list is refused by test |
| Estimated effort | 4 to 6 elapsed weeks [E], confidence medium |
| Operating expenses | $231 to $346 of platform cost at the $250 a month scenario of [93](93-FinOps.md). Outside the platform: none |
| Risks | Scanned statements extract badly; small-company accounts are unreliable and add-backs are optimistic; retention terms rule out the models for some documents |
| Success metrics | Reconciliation error rate; hours from documents to memo; cost per memo; valuation error once a later fact exists |
| Stop conditions | Extraction stays above the error rate the owner accepts after two rounds. Entry becomes manual and the tool only checks arithmetic |
| Rollback strategy | A memo is withdrawn, never deleted. Each records the engine version, so the output of a wrong version can be found and recomputed |

### Phase 5: Financing model

Version A, priority `P1`. In the brief's numbering: "Phase 13 — Financing and investor intelligence".

| Attribute | Content |
|---|---|
| Objectives | Show, for any candidate, which financing structures the current rules allow and what each does to coverage under stress |
| Technical requirements | Programme rules as data with effective dates and sources (`R-08`, `R-55`, `R-56`, `R-58` to `R-65`); structures, debt schedules, coverage and stress tests as deterministic code ([55](55-Acquisition-Financing.md), [58](58-Transaction-Structuring.md)); eligibility held as derived values only (`OD-03`) |
| Dependencies | Phases 4; owner decisions `OD-02`, `OD-03` |
| Deliverables | A structure comparison per candidate; the rule table with its sources and dates; a stress report |
| Entry criteria | Phase 4 has exited; `OD-02` and `OD-03` are answered |
| Exit criteria | The model reproduces the worked example of [55](55-Acquisition-Financing.md) to the cent, and a rule change replays by date |
| Acceptance criteria | Golden-file tests against the worked example; a structure with coverage under 1.25 or an injection under 10% is flagged, and a later purchase in the same trade is tested at its own floor (`R-58`, `R-59`); no personal fact is stored beyond the derived values |
| Estimated effort | 3 to 4 elapsed weeks [E], confidence medium |
| Operating expenses | $173 to $231 of platform cost at the $250 a month scenario of [93](93-FinOps.md). Outside the platform: none. No application is made in this phase |
| Risks | The rules change again (`R-01`); the rate is unknown until a lender quotes it (`R-40`); practice differs from the published rule; an owner is not eligible (`R-63`, `R-64`) |
| Success metrics | Share of candidates with a feasible structure; coverage margin under stress; days since each rule was last verified |
| Stop conditions | Lock 2 stays (`OD-02`) and no structure works without a personal guarantee. Financing is then cash and seller notes only, or the track ends |
| Rollback strategy | Rules are versioned data: return to the earlier effective date |

### Phase 6: Due diligence and capital allocation

Version A, priority `P1`. In the brief's numbering: "Phase 12 — Valuation and due diligence".

| Attribute | Content |
|---|---|
| Objectives | Carry one case from candidate to a recommendation that can be no, with the capital test applied and an independent challenge on file |
| Technical requirements | Diligence workplans, findings and red flags as case state ([50](50-Financial-Due-Diligence.md) to [54](54-Legal-Due-Diligence.md)); the eight pools, the allocation proposal and the hurdle that includes doing nothing ([72](72-Enterprise-Capital-Allocation.md), [73](73-Opportunity-Cost.md)); the challenge record of [85](85-Independent-Challenge.md); the adviser roles of `OD-13` |
| Dependencies | Phases 4, 5; owner decisions `OD-13` |
| Deliverables | The diligence packet; an allocation proposal that names the declined alternatives; a memo format with a recommendation and what would change it |
| Entry criteria | Phases 4 and 5 have exited; `OD-13` is answered |
| Exit criteria | One complete dry run from sourcing to a recommendation, challenged by an agent that did not write it |
| Acceptance criteria | A case with an open critical finding cannot reach a recommendation to proceed; the hurdle is computed and shown; the challenger is not the author, by test |
| Estimated effort | 4 to 6 elapsed weeks [E], confidence medium |
| Operating expenses | $231 to $346 of platform cost at the $250 a month scenario of [93](93-FinOps.md). Outside the platform: for a real deal, and paid by the owner: a quality-of-earnings report quoted between 5,000 and 50,000 dollars (`R-19`); legal cost unknown (`R-42`) |
| Risks | Software diligence gives false comfort; adviser cost exceeds what a small deal can bear |
| Success metrics | Critical findings found before an adviser against after; share of cases declined with reasons; proposals that clear the hurdle |
| Stop conditions | The dry run shows the fixed costs make deals within the owner's capital uneconomic. The track ends and the reason is recorded |
| Rollback strategy | Case state is append-only: withdraw the recommendation |

### Phase 7: Counterparties

Version A, priority `P2`. In the brief's numbering: "Phase 13 — Financing and investor intelligence".

| Attribute | Content |
|---|---|
| Objectives | Prepare the owner for conversations with sellers, brokers, lenders and investors, and keep a true log of what the owner did |
| Technical requirements | Counterparty records, drafts and the contact log ([47](47-Deal-Origination.md)); lender and investor research ([56](56-Lender-Discovery.md), [57](57-Investor-Discovery.md)); negotiation preparation ([59](59-Negotiation-Intelligence.md)); every contact at `L5`; a counsel flag before investor material can be marked ready (`OD-14`) |
| Dependencies | Phases 5, 6; owner decisions `OD-14` |
| Deliverables | Counterparty briefs; draft packets marked as drafts; the contact log; a comparison of terms |
| Entry criteria | Phases 5 and 6 have exited; `OD-14` is answered |
| Exit criteria | The owner has used the briefs in at least one real conversation and rated them, or has decided not to proceed |
| Acceptance criteria | The process has no capability to send mail or submit a form, proven by test; every draft carries the review it needs; investor material is blocked until the counsel flag is recorded |
| Estimated effort | 3 to 5 elapsed weeks [E], confidence medium |
| Operating expenses | $173 to $288 of platform cost at the $250 a month scenario of [93](93-FinOps.md). Outside the platform: counsel before any investor material exists; cost unknown (`R-42`) |
| Risks | A draft is sent without professional review; a communication counts as solicitation; clumsy outreach costs reputation |
| Success metrics | Briefs rated useful; replies to enquiries the owner sent; days from candidate to first conversation |
| Stop conditions | The owner answers `OD-14` with never. Investor research is dropped and its design is kept |
| Rollback strategy | Drafts are withdrawn. The log stays |

### Phase 8: First revenue experiments

Version A, priority `P1`. In the brief's numbering: "Phase 23 — Additional revenue generation".

| Attribute | Content |
|---|---|
| Objectives | Find someone who pays, by the cheapest test, without real-money trading |
| Technical requirements | An experiment record with a hypothesis, a cost cap, a success measure written beforehand and an end date ([71](71-Revenue-Generation.md)); the income routes of blueprint v14.0 and [06](06-Business-Capabilities.md) ranked by cost to test; real receipts recorded as real money ([44](44-Financial-Accounting.md)) |
| Dependencies | Phases 2; owner decisions `OD-21` |
| Deliverables | Three experiments at most, each closed with a result; a ranking of routes by evidence |
| Entry criteria | Phase 2 has exited and the runtime has run for thirty days ([01](01-Platform-Mission.md) section 3.2); `OD-21` opens one route, and real books for what it receives |
| Exit criteria | One experiment with a paying customer or a won prize, or three closed with written reasons |
| Acceptance criteria | No experiment without a pre-registered measure and cap; every receipt reconciles to the books; nothing promises a return |
| Estimated effort | 4 to 8 elapsed weeks [E], confidence low |
| Operating expenses | $231 to $462 of platform cost at the $250 a month scenario of [93](93-FinOps.md). Outside the platform: each experiment has its own cap inside the reserve line |
| Risks | A product nobody wants; time taken from Phases 3 to 7; selling research invites duties the owner has not accepted |
| Success metrics | Income; cost and owner-hours per experiment; days to first payment |
| Stop conditions | The checkpoints of [97](97-Failure-Scenarios.md) section 3.3: ninety days with no customer and no prize ends product building on these routes (`F75`) |
| Rollback strategy | Close the experiment and refund where money was taken |

### Phase 9: Research discipline and sandbox

Version A, priority `P1`. In the brief's numbering: "Phase 7 — Scientific research".

| Attribute | Content |
|---|---|
| Objectives | Correct every forecast by its own record and make every research claim reproducible, in a sandbox that holds no credential |
| Technical requirements | Calibration by [08](08-Metacognition.md) over the forecast ledger that Phase 1 started ([11](11-World-Models.md)); pre-registration and the experiment registry ([33](33-Scientific-Discovery.md)); a sandbox with no network and no secrets that returns evidence files only (`OD-17`); a baseline with every method ([35](35-Mathematical-Intelligence.md)) |
| Dependencies | Phases 1; owner decisions `OD-17` |
| Deliverables | Calibration applied and recorded with each forecast; the sandbox contract and its tests; a calibration report |
| Entry criteria | Phase 1 has exited; `OD-17` is answered |
| Exit criteria | Every forecast past its horizon has a score, and calibration is applied to the next one |
| Acceptance criteria | A sandbox job that tries the network or a secret fails by test; a result without a pre-registered hypothesis is labelled exploratory; a forecast past its horizon without a score fails the nightly check |
| Estimated effort | 3 to 5 elapsed weeks [E], confidence medium |
| Operating expenses | $173 to $288 of platform cost at the $250 a month scenario of [93](93-FinOps.md). Outside the platform: none |
| Risks | `OD-17` is declined and the sandbox is Rust only; scoring shows the forecasts carry no information |
| Success metrics | Share of forecasts scored; calibration error; experiments with a pre-registered hypothesis |
| Stop conditions | Two quarters with no forecast family better than its baseline. That family is retired |
| Rollback strategy | Remove the sandbox job. The ledger is append-only and stays |

### Phase 10: Books and enterprise risk

Version A, priority `P1`. In the brief's numbering: "Phase 8 — Financial accounting and risk".

| Attribute | Content |
|---|---|
| Objectives | Keep books in which real and simulated money cannot be confused, and hold enterprise limits that only tighten by themselves |
| Technical requirements | Real and simulated amounts as different types ([44](44-Financial-Accounting.md)); double entry over the existing financial types; the eight pools of [72](72-Enterprise-Capital-Allocation.md) as accounts; liquidity, leverage, covenant and concentration limits checked before a proposal exists ([42](42-Financial-Risk.md)); the books reconciled to the cost ledger |
| Dependencies | Phases 2; owner decisions `OD-04` |
| Deliverables | The books; the limit set with a test that fires each one; a monthly close |
| Entry criteria | Phase 2 has exited; `OD-04` is answered |
| Exit criteria | Two monthly closes that reconcile, with every limit proven to fire |
| Acceptance criteria | Adding a simulated amount to a real one does not compile; each limit has a test that makes it fire and a mutation that proves the test; a limit is loosened only by the owner |
| Estimated effort | 4 to 6 elapsed weeks [E], confidence medium |
| Operating expenses | $231 to $346 of platform cost at the $250 a month scenario of [93](93-FinOps.md). Outside the platform: an accountant's review of the chart of accounts, paid by the owner (`OD-13`) |
| Risks | A limit that cannot fire reads as protection; the books drift from the owner's real statements |
| Success metrics | Reconciliation breaks per close; limits proven to fire out of limits defined; days to close |
| Stop conditions | The books cannot be reconciled for two closes. Phase 17 may not start |
| Rollback strategy | Entries are reversed by entries. Nothing is edited |

### Phase 11: Knowledge and memory

Version A, priority `P2`. In the brief's numbering: "Phase 5 — Knowledge and memory".

| Attribute | Content |
|---|---|
| Objectives | Let the platform find what it already decided, declined and learned, with the source of each item |
| Technical requirements | Entities and relations in the system of record, not a graph database ([25](25-Knowledge-Graph.md)); institutional memory with provenance and a class on every item ([26](26-Institutional-Memory.md)); retrieval measured on a set of the owner's real questions; writes that refuse secrets and instructions from untrusted content |
| Dependencies | Phases 1, 4 |
| Deliverables | The memory store; a retrieval evaluation set; a lessons digest |
| Entry criteria | Phases 1 and 4 have exited, so there are memos and declined cases to remember |
| Exit criteria | Retrieval answers the evaluation set better than full-text search, or the simpler search is kept |
| Acceptance criteria | An item without provenance is refused; fetched text cannot write an instruction into memory, by test; a credential pattern is refused at write |
| Estimated effort | 3 to 5 elapsed weeks [E], confidence medium |
| Operating expenses | $173 to $288 of platform cost at the $250 a month scenario of [93](93-FinOps.md). Outside the platform: none |
| Risks | Memory fills with confident errors; retrieval adds cost and no accuracy |
| Success metrics | Retrieval precision on the evaluation set; share of items with provenance; cost per query |
| Stop conditions | No measured gain over full-text search. Vector retrieval is not built |
| Rollback strategy | Drop the derived index. The source records are untouched |

### Phase 12: Investment research and paper-trading validation

Version A, priority `P1`. In the brief's numbering: "Phase 9 — Investment research"; "Phase 10 — Paper trading".

| Attribute | Content |
|---|---|
| Objectives | Decide on evidence whether the existing decision cycle earns its keep on paper, and prove that it replays from its log |
| Technical requirements | A replay test that rebuilds a recorded decision from the log and compares it byte for byte, replacing a test that checks for a word; persistence of the world model across restarts; paper results scored against pre-registered baselines after costs ([38](38-Backtesting.md), [39](39-Paper-Trading.md)); the roster ranked by scored contribution ([27](27-Agent-Organization.md)) |
| Dependencies | Phases 9, 10; owner decisions `OD-08` |
| Deliverables | The replay test; a pre-registered test plan (`Q-67`); a result report at the end of the window |
| Entry criteria | Phases 9 and 10 have exited; the baseline and horizon are written down before the window opens |
| Exit criteria | The window closes and the result is recorded, whichever way it falls |
| Acceptance criteria | A decision replays from the log alone to the same bytes; results are compared with buy-and-hold and with the best declined alternative; the paper boundary's three layers are unchanged, named in the review |
| Estimated effort | 4 to 8 elapsed weeks [E], confidence low |
| Operating expenses | $231 to $462 of platform cost at the $250 a month scenario of [93](93-FinOps.md). Outside the platform: none. The observation window that follows the build is calendar time, thirteen weeks at least |
| Risks | The cycle does not beat its baseline, as public experiments with language-model traders suggest (`R-32`); a good window is luck |
| Success metrics | Return against baseline after costs; replay success rate; calibration of the cycle's own confidence |
| Stop conditions | The cycle fails its pre-registered test. It stays a research artefact, the crates only it needs stay on the slow test schedule, and `OD-08` stays at paper only |
| Rollback strategy | Nothing real is at stake. The nightly job is switched off |

### Phase 13: Engineering factory and self-healing

Version A, priority `P2`. In the brief's numbering: "Phase 15 — Autonomous software engineering".

| Attribute | Content |
|---|---|
| Objectives | Let agents change the software with a judge they cannot edit, and repair only what is repairable |
| Technical requirements | Change classes mapped to the five levels ([84](84-Autonomous-SDLC.md)); protected test paths and a judge separate from the author ([81](81-Autonomous-Testing.md)); bug repair and feature slices as bounded loops with a budget ([77](77-Autonomous-Bug-Repair.md), [78](78-Autonomous-Feature-Development.md)); rollback for the single process ([83](83-Self-Healing.md)); the boundary suites separated from suites that only read source as text |
| Dependencies | Phases 2 |
| Deliverables | The change-class table in code; a rollback drill; a monthly escaped-defect report |
| Entry criteria | Phase 2 has exited |
| Exit criteria | A month in which every agent change passed the judge and one rollback drill succeeded |
| Acceptance criteria | A change that edits its own tests is refused; a change to control code needs the owner; time to restore is measured by drill |
| Estimated effort | 4 to 6 elapsed weeks [E], confidence medium |
| Operating expenses | $231 to $346 of platform cost at the $250 a month scenario of [93](93-FinOps.md). Outside the platform: none beyond the build line |
| Risks | Agents optimise for the judge; a self-repair loop spends without converging |
| Success metrics | Escaped defects; time to restore; lead time for a change; cost per merged change |
| Stop conditions | Escaped defects rise after a level is raised. The level is lowered automatically; only the owner raises it again |
| Rollback strategy | Return to owner-merged changes |

### Phase 14: Continuous learning and model routing

Version A, priority `P2`. In the brief's numbering: "Phase 6 — AI gateway and agents"; "Phase 16 — Continuous learning".

| Attribute | Content |
|---|---|
| Objectives | Spend each model dollar where it measurably buys quality, and let the system learn only through changes that carry evidence |
| Technical requirements | An evaluation set per task and routing by measured quality per dollar ([31](31-Model-Routing.md)); learning changes as proposals with held-out evidence and a champion to beat ([32](32-Continuous-Learning.md), [82](82-Model-Evolution.md)); the roster cap and delegation depth of one ([27](27-Agent-Organization.md), [28](28-Agent-Orchestration.md)); drift monitors ([30](30-Advanced-AI.md)) |
| Dependencies | Phases 9, 11 |
| Deliverables | Evaluation sets; the routing table with its evidence; a monthly learning report |
| Entry criteria | Phases 9 and 11 have exited, so scored records exist |
| Exit criteria | Routing for the three costliest tasks is set by evaluation, and one learning change has been accepted or rejected on held-out evidence |
| Acceptance criteria | A routing change with no evaluation result is refused; a learning change cannot alter a limit or a level; the author of a change does not run its evaluation |
| Estimated effort | 4 to 6 elapsed weeks [E], confidence medium |
| Operating expenses | $231 to $346 of platform cost at the $250 a month scenario of [93](93-FinOps.md). Outside the platform: evaluation runs inside the model line |
| Risks | Evaluation sets too small to tell tiers apart; the system learns the evaluation |
| Success metrics | Quality per dollar by task; share of spend routed by evidence; accepted against rejected learning changes |
| Stop conditions | The sets cannot separate the tiers. The static tier table is kept |
| Rollback strategy | Restore the earlier routing table, which is versioned data |

### Phase 15: Command center

Version A, priority `P2`. In the brief's numbering: "Phase 18 — Mobile executive management".

| Attribute | Content |
|---|---|
| Objectives | Run the enterprise from a phone: decide, stop, and see cost, cases and incidents |
| Technical requirements | The existing portal as the one interface (`Q-06`), with views over records that already exist ([95](95-Mobile-Command-Center.md)); the development commands of [94](94-Development-Efficiency.md); no business logic in the browser; the paper-trading label wherever posture is shown |
| Dependencies | Phases 2, 10 |
| Deliverables | The first screen with nine measures (`Q-51`); the views whose records exist; a usage report |
| Entry criteria | Phases 2 and 10 have exited |
| Exit criteria | The owner has run a full week from a phone |
| Acceptance criteria | Browser tests at a phone's width; every view reads a record; an approval signs the exact request; no control that could submit an order exists |
| Estimated effort | 3 to 5 elapsed weeks [E], confidence medium |
| Operating expenses | $173 to $288 of platform cost at the $250 a month scenario of [93](93-FinOps.md). Outside the platform: none |
| Risks | Dashboards nobody opens; a view that implies an ability the platform does not have |
| Success metrics | Views opened a week; minutes to decide a request; owner-hours a week |
| Stop conditions | A view unopened for a quarter is removed |
| Rollback strategy | Views are removed without touching the records behind them |

### Phase 16: Independent readiness review

Version A, priority `P1`. In the brief's numbering: "Phase 19 — Independent production readiness".

| Attribute | Content |
|---|---|
| Objectives | Have the platform judged by reviewers who did not build it, against the gates of [110](110-Production-Readiness.md) |
| Technical requirements | The gates of [110](110-Production-Readiness.md) run with evidence; the drills `F64`, `F08`, `F37`, `F47`, `F51`, `F60` and `F62`, and the stop drill; a security review of the authority kernel by a reviewer that did not write it |
| Dependencies | Phases 1, 2, 10, 13, 15 |
| Deliverables | A readiness report: each gate passed or failed, with its evidence and the list of what is not ready |
| Entry criteria | Phases 1, 2, 10, 13 and 15 have exited |
| Exit criteria | Every P0 gate passes, or the failures are recorded as blockers |
| Acceptance criteria | No gate is marked passed without a quoted evidence line; the reviewers are not the authors |
| Estimated effort | 2 to 3 elapsed weeks [E], confidence medium |
| Operating expenses | $115 to $173 of platform cost at the $250 a month scenario of [93](93-FinOps.md). Outside the platform: a professional's review where money is involved, paid by the owner (`OD-13`) |
| Risks | A review that confirms what it was told; gates relaxed to pass |
| Success metrics | Gates passed out of gates defined; findings by severity; days to close a finding |
| Stop conditions | A P0 gate fails. Phase 17 does not start |
| Rollback strategy | Not applicable: the phase changes nothing |

### Phase 17: Limited authorized financial operations

Version A, priority `PX`. In the brief's numbering: "Phase 20 — Limited authorized financial operations".

| Attribute | Content |
|---|---|
| Objectives | Support the first real acts, each made by the owner outside the platform and recorded in it. No order is sent and no money is moved by the platform |
| Technical requirements | No outbound path is added. The `L5` packet states the act, the reasons, the alternatives, the challenge, and what cannot be undone ([86](86-Autonomy-Authorization.md)); the owner's act is recorded as a real entry with its evidence ([43](43-Financial-Execution.md), [44](44-Financial-Accounting.md)); pool limits apply ([41](41-Capital-Management.md), [72](72-Enterprise-Capital-Allocation.md)) |
| Dependencies | Phases 6, 7, 16; owner decisions `OD-02`, `OD-04`, `OD-08`, `OD-13` |
| Deliverables | A packet, a challenge, a signed approval and a book entry for each real act |
| Entry criteria | Phase 16 has no failing P0 gate; `OD-02`, `OD-04`, `OD-08` and `OD-13` are answered; for a purchase, Phases 6 and 7 have exited |
| Exit criteria | The first real act is recorded and reconciled to a statement |
| Acceptance criteria | The test that the process has no send, pay or order capability still passes; every real act has its four records; the paper boundary's three layers are unchanged |
| Estimated effort | 2 to 4 elapsed weeks [E], confidence low |
| Operating expenses | $115 to $231 of platform cost at the $250 a month scenario of [93](93-FinOps.md). Outside the platform: whatever the owner commits. A purchase in the 2 to 5 million dollar segment took 11.5 months to close on average (`R-14`) |
| Risks | An act that cannot be undone; a personal guarantee (`OD-02`); the platform's record differing from the bank's |
| Success metrics | Real acts with all four records, target all; reconciliation breaks; loss against each pool's limit |
| Stop conditions | A real act is found without a packet, or a pool reaches its loss limit. Activity freezes until the owner reviews |
| Rollback strategy | A real act is not rolled back, which is why it is `L5`. The unwind plan is written in the packet before approval |

### Phase 18: Portfolio company management

Version B, priority `PX`. In the brief's numbering: "Phase 21 — Portfolio company management".

| Attribute | Content |
|---|---|
| Objectives | See one owned company truthfully every week: cash, covenants, the plan and what is off it |
| Technical requirements | A tenant per company; read-only connections to the company's accounting and banking that the owner authorizes ([62](62-Portfolio-Company-Operations.md)); the first-hundred-days plan as tracked state ([61](61-Post-Acquisition-Planning.md)); covenant and cash forecasts feeding enterprise risk ([42](42-Financial-Risk.md)) |
| Dependencies | Phases 17; owner decisions `OD-05` |
| Deliverables | A weekly company report; the hundred-day plan with status; covenant headroom |
| Entry criteria | A purchase has closed by the owner's acts. Until then this phase is a design |
| Exit criteria | Twelve months of results at or above the plan ([01](01-Platform-Mission.md) section 3.2) |
| Acceptance criteria | The platform cannot write to a company system; each figure traces to the company's records; a covenant breach forecast raises an alert by test |
| Estimated effort | 6 to 10 elapsed weeks [E], confidence low |
| Operating expenses | $1,385 to $2,308 of platform cost at the $1,000 a month scenario of [93](93-FinOps.md). Outside the platform: the company's own systems and advisers |
| Risks | The business underperforms; the owner becomes the manager; data from a small company's systems is poor |
| Success metrics | Cash against forecast; covenant headroom; owner-hours per company (`F85`) |
| Stop conditions | The company misses plan two quarters running. No second purchase until it is repaired |
| Rollback strategy | Disconnect the read-only connections |

### Phase 19: Business transformation

Version B, priority `PX`. In the brief's numbering: "Phase 22 — Business transformation".

| Attribute | Content |
|---|---|
| Objectives | Improve the owned company by changes that are tried as experiments and kept only if they pay |
| Technical requirements | Initiatives as experiments with a baseline, a cost and a measure ([60](60-Business-Transformation.md)); automation of the company's own processes priced by value; write access to a company system only as a protected act |
| Dependencies | Phases 18 |
| Deliverables | An initiative register with results; a quarterly value report |
| Entry criteria | Phase 18 has six months of clean reporting |
| Exit criteria | Three initiatives closed with measured results |
| Acceptance criteria | No initiative without a baseline; a change to a company system carries an approval; results are measured by someone other than the proposer |
| Estimated effort | 6 to 12 elapsed weeks [E], confidence low |
| Operating expenses | $1,385 to $2,769 of platform cost at the $1,000 a month scenario of [93](93-FinOps.md). Outside the platform: paid from the company's budget, as that company's decision |
| Risks | Change breaks a working business; savings on paper that never reach cash |
| Success metrics | Measured value against cost per initiative; share of initiatives stopped early |
| Stop conditions | Two initiatives in a row harm a company measure. Transformation pauses |
| Rollback strategy | Each initiative states its own reversal before it starts |

### Phase 20: Mergers and scaling

Version B, priority `PX`. In the brief's numbering: "Phase 24 — Mergers and business scaling".

| Attribute | Content |
|---|---|
| Objectives | Repeat what worked: add-on purchases and growth, each compared with every other use of capital |
| Technical requirements | Add-on screening and integration plans ([63](63-Business-Scaling.md), [64](64-Mergers-and-Acquisitions.md)); roll-up economics tested for what integration really costs ([65](65-Roll-Up-Strategies.md)); starting a company compared with buying one ([70](70-Business-Creation.md)) |
| Dependencies | Phases 19; owner decisions `OD-14` |
| Deliverables | An integration playbook from the first company; an add-on pipeline |
| Entry criteria | Phase 18's exit: one company at or above plan for twelve months |
| Exit criteria | A second company owned and integrated, or a recorded decision not to |
| Acceptance criteria | Every add-on passes the same screens as the first purchase; integration cost is in the case |
| Estimated effort | 6 to 12 elapsed weeks [E], confidence low |
| Operating expenses | $3,462 to $6,923 of platform cost at the $2,500 a month scenario of [93](93-FinOps.md). Outside the platform: advisers for each transaction |
| Risks | Leverage on leverage; integration consumes the owner; a roll-up that is only arithmetic |
| Success metrics | Return on each add-on against the hurdle; integration cost against plan |
| Stop conditions | The first company falls below plan. Scaling stops |
| Rollback strategy | Not applicable to a closed purchase. The decision not to proceed is always available before signing |

### Phase 21: Holding company, exits and recycling

Version B, priority `PX`. In the brief's numbering: "Phase 26 — Economically justified expansion".

| Attribute | Content |
|---|---|
| Objectives | Hold more than one asset in a structure that limits contagion, and treat selling as a decision made on evidence |
| Technical requirements | Entities, intercompany balances and consolidation ([67](67-Holding-Company-Management.md)); exit options valued against holding ([68](68-Exit-Strategies.md)); proceeds returned to the pools by the allocation rule ([69](69-Capital-Recycling.md)) |
| Dependencies | Phases 18; owner decisions `OD-13` |
| Deliverables | The entity map; consolidated books; an annual hold-or-sell review per asset |
| Entry criteria | A company is owned and a second asset or entity is in prospect |
| Exit criteria | The first consolidated close |
| Acceptance criteria | Consolidation reconciles to each entity's books; a guarantee across entities is a protected act |
| Estimated effort | 4 to 8 elapsed weeks [E], confidence low |
| Operating expenses | $923 to $1,846 of platform cost at the $1,000 a month scenario of [93](93-FinOps.md). Outside the platform: legal and tax advice on structure |
| Risks | Structure for its own sake; cross-guarantees that defeat the separation |
| Success metrics | Days to consolidated close; contagion exposure between entities |
| Stop conditions | One asset only. The structure is not built |
| Rollback strategy | Structure changes follow counsel, not software |

### Phase 22: Private equity fund evaluation

Version A, priority `PX`. In the brief's numbering: "Phase 14 — Private equity fund evaluation".

| Attribute | Content |
|---|---|
| Objectives | Judge an outside fund as an investor would: fees, terms, record and the liquidity the owner gives up |
| Technical requirements | Fund terms and cash-flow models, with public-market equivalents as the comparison ([66](66-Private-Equity-Fund-Investing.md)); liquidity limits from enterprise risk ([42](42-Financial-Risk.md)); eligibility as a derived value only (`OD-03`) |
| Dependencies | Phases 10, 12; owner decisions `OD-03`, `OD-04` |
| Deliverables | A fund memo format; a commitment-pacing model |
| Entry criteria | Capital exists that could be committed, and the owner asks (`Q-13`) |
| Exit criteria | One fund evaluated end to end, or the capability left as a design |
| Acceptance criteria | Net-of-fee returns only; an unfunded commitment appears in the liquidity limit by test |
| Estimated effort | 3 to 5 elapsed weeks [E], confidence low |
| Operating expenses | $173 to $288 of platform cost at the $250 a month scenario of [93](93-FinOps.md). Outside the platform: none for research |
| Risks | Illiquidity; selection from the funds that accept small investors |
| Success metrics | Net return against the public-market equivalent; unfunded commitments against liquidity |
| Stop conditions | No capital to commit. The capability stays a design |
| Rollback strategy | Research only: nothing to unwind |

### Phase 23: Digital twins

Version B, priority `PX`. In the brief's numbering: "Phase 17 — Digital twins".

| Attribute | Content |
|---|---|
| Objectives | Simulate a decision on a model of a real thing before making it, and score the model against what happened |
| Technical requirements | A twin of the owned company's cash and operations, and of the enterprise's pools ([34](34-Digital-Twins.md)); each twin scored against outcomes like any forecast ([11](11-World-Models.md)) |
| Dependencies | Phases 11, 18 |
| Deliverables | One twin with a calibration record |
| Entry criteria | A company is owned and has six months of data, or the paper cycle has passed Phase 12 |
| Exit criteria | The twin's forecasts beat a naive baseline over a quarter |
| Acceptance criteria | A twin without a calibration score cannot inform a recommendation |
| Estimated effort | 4 to 8 elapsed weeks [E], confidence low |
| Operating expenses | $923 to $1,846 of platform cost at the $1,000 a month scenario of [93](93-FinOps.md). Outside the platform: none |
| Risks | A persuasive simulation of the wrong thing |
| Success metrics | Twin forecast error against a naive baseline |
| Stop conditions | The twin does not beat the baseline. It is retired |
| Rollback strategy | Remove the twin. Its inputs are unchanged |

### Phase 24: Advanced intelligence and quantum research

Version A, priority `P3`. In the brief's numbering: "Phase 25 — Advanced intelligence and quantum research".

| Attribute | Content |
|---|---|
| Objectives | Keep a small, honest research track on methods that might matter later, each measured against a classical baseline |
| Technical requirements | Research in the sandbox only ([36](36-Quantum-Architecture.md)); the classical baseline computed every time; benchmarks sized like the published one (`R-28`); advanced methods adopted only by the evaluation of Phase 14 ([30](30-Advanced-AI.md), [35](35-Mathematical-Intelligence.md)); cryptanalysis excluded |
| Dependencies | Phases 9, 14 |
| Deliverables | A yearly research note per method: the baseline, the result and the decision |
| Entry criteria | Phases 9 and 14 have exited, and the owner has set a yearly cap on hours and dollars for the track |
| Exit criteria | Each method has a recorded verdict |
| Acceptance criteria | No result without its baseline; nothing from this track is on a decision path without passing Phase 14's evaluation |
| Estimated effort | 4 to 8 elapsed weeks [E], confidence low |
| Operating expenses | $231 to $462 of platform cost at the $250 a month scenario of [93](93-FinOps.md). Outside the platform: none: simulators only, and no job goes to a vendor |
| Risks | Research that is interesting and worthless; cost with no measured benefit |
| Success metrics | Methods with a baseline comparison; hours and dollars spent against the cap |
| Stop conditions | The yearly cap is spent, or no method beats its baseline. The track pauses for a year |
| Rollback strategy | Research only: nothing to unwind |

### Phase 25: Version B migration

Version B, priority `PX`. In the brief's numbering: "Phase 26 — Economically justified expansion".

| Attribute | Content |
|---|---|
| Objectives | Move to three processes, a managed database and a staging environment when a measurement says one process is the limit |
| Technical requirements | The path of [05](05-Target-Architecture.md) section 3.4: restore into a managed instance, run both for a week, split the worker, add staging, cut over by configuration ([87](87-Cloud-Infrastructure.md), [92](92-Disaster-Recovery.md)) |
| Dependencies | Phases 16; owner decisions `OD-06`, `OD-18` |
| Deliverables | The migrated system; a parallel-run report; an updated cost baseline |
| Entry criteria | Income has covered the budget for three months or a purchase has closed, and one bottleneck is measured |
| Exit criteria | A week of parallel running with no difference in records, then cut-over |
| Acceptance criteria | Event names, schemas and paths are unchanged; a restore drill passes on the new system; cost stays inside the scenario |
| Estimated effort | 3 to 5 elapsed weeks [E], confidence medium |
| Operating expenses | $692 to $1,154 of platform cost at the $1,000 a month scenario of [93](93-FinOps.md). Outside the platform: the managed database and a staging environment, inside the scenario |
| Risks | Cost rises ahead of income; two systems disagree during the parallel run |
| Success metrics | Monthly cost against income; the bottleneck measure before and after |
| Stop conditions | Income falls below cost for three months. The path back to Version A is taken |
| Rollback strategy | Point configuration back at the single host |

### Phase 26: Version C migration

Version C, priority `PX`. In the brief's numbering: "Phase 26 — Economically justified expansion".

| Attribute | Content |
|---|---|
| Objectives | Distribute the system only when several companies or customers exist and a limit is measured that nothing else removes |
| Technical requirements | The path of [05](05-Target-Architecture.md) section 3.4: a second region read-only, the outbox behind a broker with the same event names, tenancy per company ([88](88-Network-Architecture.md), [89](89-Security-Architecture.md)) |
| Dependencies | Phases 20, 25; owner decisions `OD-06` |
| Deliverables | None until the trigger is met. This review recommends against building it now |
| Entry criteria | Several companies or paying customers, and a limit measured in Version B |
| Exit criteria | A quarterly value review that the added region or plane passes |
| Acceptance criteria | The broker carries the same event names and schemas; a region can be removed without loss |
| Estimated effort | 12 to 24 elapsed weeks [E], confidence low |
| Operating expenses | $13,846 to $27,692 of platform cost at the $5,000 a month scenario of [93](93-FinOps.md). Outside the platform: a second region, a broker and per-company tenancy |
| Risks | Enterprise cost with no enterprise income; complexity nobody can operate |
| Success metrics | Cost against income by plane; the measured limit before and after |
| Stop conditions | A plane or region fails its value review. It is collapsed |
| Rollback strategy | Remove the region. The outbox table is still the source |
<!-- roadmap:end -->

### 3.3 One developer using Claude Code cloud agents

The brief asks for a realistic delivery approach for one developer using
Claude Code cloud agents. The measurements say what "realistic" has to mean:

| Measured [V] | Value | What it implies |
|---|---|---|
| Commits in the visible history of `main`, 2026-12-06 to 2026-12-30 | 1,084 | Throughput is not scarce. A shallow clone; earlier history was not counted |
| Register rows implemented against deployable against running | 1,459 against 210 against 0 | The gap is finishing, not starting |
| Input tokens to open a session | 117,072 | A session cannot afford to rediscover its task |
| A pull request | 16 to 17 minutes, about 104 job-minutes | Every extra lane multiplies this |
| Lanes that collided on one decision-record number on 2026-09-14 | 6 | Parallel work has already cost a day |

```mermaid
flowchart TB
    PLAN["Monday: the owner picks stories and writes acceptance"] --> RUN["Sessions: one story each, a brief in, evidence out"]
    RUN --> JUDGE["Judge: a role that did not write it"]
    JUDGE -->|"fails"| RUN
    JUDGE -->|"passes"| MERGE["Merge by level"]
    MERGE --> REVIEW["Friday: demonstration, fitness functions, cost"]
    REVIEW -->|"exit criteria met"| NEXT["Next phase"]
    REVIEW -->|"not yet"| PLAN
    REVIEW -->|"a stop condition is met"| STOP["The owner decides"]
```

| Rule | Practice | The failure it prevents |
|---|---|---|
| One phase building, one observing | At most one phase has open stories; a second may be waiting on the calendar, such as a rated digest or the paper window | Six lanes, one number, a day lost |
| One story per session | A session starts from a written brief: the story, its acceptance, the files in scope, the gates to run. It ends with the five status lines and a handoff note | Opening at 117,072 tokens and spending them on orientation |
| The owner writes acceptance, an agent writes code, another role judges | The author never reviews its own change; control code has tests the author cannot edit ([84](84-Autonomous-SDLC.md)) | A review that finds only what the author already knew |
| Two subagents at most, none delegating | As the working agreement already says | Cost that grows faster than output |
| Vertical slices | Every story ends in something the owner can open: a digest, a memo, a refusal | Layers that are complete and unused |
| Evidence closes a session | `./scripts/validate.sh`, with the evidence line quoted. A gate that did not run is named | "Tests pass" as an opinion |
| The budget is a hard stop | Sessions and pipeline minutes are the build line of the scenario. When the month's line is spent, sessions stop (`BP4-D11`) | A month that costs three |
| Re-estimate at every phase exit | Actual weeks are recorded beside the estimate. A phase past one and a half times its high estimate stops for a re-plan | An estimate nobody ever checks |
| Mutation-verify every new test | Break the code, watch the test fail for the right reason, restore | A test that passes forever and guards nothing |

What only the owner does, and no agent session replaces: the twenty-one owner
decisions; every approval at `L5`; reading a contract or a marketplace's
terms where the reading is a commitment; talking to sellers, brokers, lenders
and advisers; and supplying bank, tax and eligibility facts, which stay off a
public repository.

The estimates assume five to ten owner-hours a week during the build [A]
(`Q-65`). Blueprint v14.0's thirty minutes a week is a target for operating
a finished system, not for building one. What the build line buys in sessions
is not computed here, because the price of the subscription the sessions run
on is not on record (`R-43`). The plan is therefore stated in elapsed weeks
and corrected by measurement.

### 3.4 Version A, B and C

Phases 0 to 17, 22 and 24 are Version A. Phases 18 to 21, 23 and 25 are
Version B and are entered only on their events. Phase 26 is Version C. The
versions and the triggers between them are defined once, in
[05](05-Target-Architecture.md) section 3.4.

### 3.5 Against the owner's delivery phases

The owner's delivery phases, 0 to 18, are the plan of record. They order
components of the whole platform. The phases here order what one person
needs to earn, research a purchase and stay safe. Both are kept, and this
table is the bridge. `D` marks a delivery phase, so that a bare number
still means a phase of this document. The older blueprints use the same numbers
for other work ([02](02-Existing-Architecture-Audit.md) section 4.4). If any
part of this order is accepted, it should move into the delivery plan under a
`D` number, and these numbers should end.

| Delivery phase of record | Where it meets this roadmap | What this review adds to it |
|---|---|---|
| D0 Reconciliation | 0 | Baselines with dates; stop rules |
| D1 Critical defects and safety | 0, 2 | The protected list and unforgeable approval, before anything can reach a person |
| D2 Core infrastructure and fabric | 1 | A lean root and a cost ledger first ([05](05-Target-Architecture.md), [93](93-FinOps.md)) |
| D3 Data ingestion and quality | 3, 11 | Mail and document lanes, and a price on every source ([22](22-Value-of-Information.md)) |
| D4 Regional state | 12 | The nightly paper cycle as its proof |
| D5 Ledger, treasury, accounting | 10 | Real and simulated money as different types ([44](44-Financial-Accounting.md)) |
| D6 Risk and capital controls | 10 | One risk view across eight pools ([42](42-Financial-Risk.md), [72](72-Enterprise-Capital-Allocation.md)) |
| D7 Intelligence and training | 1, 14 | Evaluation sets before routing ([31](31-Model-Routing.md)) |
| D8 Strategies | 12 | Pre-registration and a count of trials ([33](33-Scientific-Discovery.md)) |
| D9 Paper execution, reconciled | 12 | A baseline the result has to beat ([39](39-Paper-Trading.md)) |
| D10 Continuous learning | 14 | The learner against a frozen copy of itself ([75](75-Autonomous-Evolution.md)) |
| D11 Quantum and hybrid | 24 | An entry test, a yearly cap on hours ([36](36-Quantum-Architecture.md)) |
| D12 Software evolution | 13 | The judge apart from the factory ([76](76-Autonomous-Engineering.md)) |
| D13 Acquisition intelligence | 3, 4, 6 | Documents [46](46-Business-Acquisition-Engine.md) to [54](54-Legal-Due-Diligence.md) |
| D14 Financing and private equity | 5, 7, 22 | Documents [55](55-Acquisition-Financing.md) to [59](59-Negotiation-Intelligence.md) and [66](66-Private-Equity-Fund-Investing.md) |
| D15 Portfolio operations | 18 to 21, 23 | Documents [60](60-Business-Transformation.md) to [65](65-Roll-Up-Strategies.md) and [67](67-Holding-Company-Management.md) to [69](69-Capital-Recycling.md) |
| D16 Multi-region expansion | 26 | A measured reason for each region ([87](87-Cloud-Infrastructure.md)) |
| D17 Economic intelligence | 24 | Forecasts scored against a naive baseline ([11](11-World-Models.md)) |
| D18 Operational readiness | 15, 16, 17 | Gates that include the owner's own readiness ([110](110-Production-Readiness.md)) |

**What the plan of record does not yet contain**, and this review would add
to it: first revenue experiments (Phase 8 here), counterparties and the
securities question behind them (7), the approvals inbox as its own
deliverable (2, 15), a budget that stops work (1), and stop conditions for
every phase. The first is the one that matters most. No delivery phase from
D0 to D18 has income as its deliverable.

**Where the order differs.** The plan of record puts acquisition
intelligence after the ledger and the data plane. This review would start
sourcing and valuation beside them, because they need only mail, documents
and arithmetic, and the first screen is already built. That is a difference
of order, and the owner's order stands unless the owner changes it.

### 3.6 Four weeks by hand, before any of it is built

The first review asked what one person could have in four weeks. The answer
needs no machine, no budget and no new software, because the owner does the
reading. `qip deal screen` is on `main` and works: on the repository's example
it refused the deal, gave the price at which it would not, and said why [V].

| Week | What the owner does | What it shows |
|---|---|---|
| 1 | Sets saved searches on two marketplaces and writes the profile in one line: trade, place, price | Whether enough companies are for sale at all |
| 2 | Picks ten listings. A session types each into a deal file and runs the screen | How many carry their loan at 1.25, and how many at 1.50 |
| 3 | Reads the best three again and writes one reason beside each | Whether the reasons could be known from a listing |
| 4 | Shows one reasoned no to a person who has bought a company | Whether it is worth anything to a stranger |

If none of the ten passes, that is the finding, and it cost some evenings. The
ten files become the first test cases of Phases 3 and 4. They stay out of the
repository while it is public. Nobody contacts a seller or a broker for this.

## 4. Contracts

This document owns no event, path or table. A phase's state is the evidence
of its exit criteria, kept in [audit-progress](audit-progress.md) until
Phase 1 and after that in the records of the improvement scheduler
([96](96-Improvement-Scheduler.md)).

## 5. Brief coverage

| The brief's requirement | Where it is met |
|---|---|
| Develop a phased roadmap. | Section 3.2: twenty-seven phases with dependencies, an order and running totals |
| Phase 0 to Phase 26, by the brief's names | The first table of section 3.2 places each one, in the brief's words |
| Challenge and reorder phases where appropriate. | Section 3.1 gives the rules; the same table gives the reason for every move |
| Generate epics, features, user stories and engineering tasks. | [108](108-Prioritized-Backlog.md) |
| Identify a realistic delivery approach for one developer using Claude Code cloud agents. | Section 3.3 |

For each phase include:

| The brief's attribute | Where, in each phase table |
|---|---|
| Objectives | First row |
| Technical requirements | Second row, with the documents that hold the design |
| Dependencies | Phases and owner decisions |
| Deliverables | What exists at the end that did not exist before |
| Entry criteria | What must be true to start |
| Exit criteria | What must be true to finish |
| Acceptance criteria | The tests, each of which can fail |
| Estimated effort | Elapsed weeks, low to high, with a confidence |
| Operating expenses | Computed from the weeks and the scenario, plus what the owner pays outside |
| Risks | The two or three that matter |
| Success metrics | Measures defined in [98](98-Performance-Metrics.md) where they exist |
| Stop conditions | When to stop, and what stopping means |
| Rollback strategy | How the phase is undone, or why it cannot be |

## 6. Controls and authorization

| Act | Level | Note |
|---|---|---|
| Record progress against a phase | `L2` | From evidence the pipeline produced |
| Propose that a phase has met its exit criteria | `L4` | With each criterion's evidence line quoted |
| Accept a phase exit, change the order, or change a stop condition | `L5` | The owner. A stop condition loosened after it was met is the failure this row exists for |
| Enter Phase 17, or any event-driven phase | `L5` | Each is a commitment of money or of the owner's name |
| Tighten a stop condition or lower a budget | `L3` | Tightening never needs the owner ([86](86-Autonomy-Authorization.md)) |

Financial control: a phase's platform cost is bounded by the monthly budget
of [93](93-FinOps.md), which stops work when it is reached. Money outside the
platform is spent only by the owner.

## 7. Cost and value

- **Cost of the bootstrap, platform only** [E]: 3,348 to 5,363 dollars to
  the readiness review at the 250 dollar scenario, from the running total in
  section 3.2. The figure is the scenario prorated over the weeks, and it
  holds only if the build line covers the subscription the sessions run on
  (`R-43`).
- **Cost outside the platform** is the owner's and is larger than everything
  above once a real deal exists: a quality-of-earnings report alone is quoted
  at 5,000 to 50,000 dollars (`R-19`), and legal cost is unknown (`R-42`).
- **The largest cost is on no invoice**: 58 to 93 weeks at five to ten
  owner-hours a week is roughly 290 to 930 hours [A], to be priced by the
  owner's answer to `Q-44` and tested against doing nothing
  ([73](73-Opportunity-Cost.md)).
- **Value arrives at milestones, not at the end.** The foundation gives cost
  visibility and a stoppable system. The first product gives a ranked list
  and a valuation the owner can check. Each is worth having if every later
  phase is cancelled.
- **Stop condition for the roadmap itself**: the checkpoints of
  [97](97-Failure-Scenarios.md) section 3.3, and any phase that overruns one
  and a half times its high estimate twice in a row.

## 8. Validation

- `python3 docs/blueprint-v4-second-review/tools/bp4.py check --only roadmap` proves that
  the twenty-seven phases of the brief are each placed once in the brief's
  words, that every phase has its thirteen attributes, that the dependencies
  contain no cycle, that the stated order respects them, and that the tables
  above are what the data file says.
- A phase exits when each exit criterion has an evidence line, quoted, and
  each acceptance criterion's test has been made to fail once on purpose.
- At every exit the actual weeks and cost are written beside the estimate.
  After three phases the estimates for the rest are replaced by the measured
  ratio.
- The reorder is wrong if Phase 8 has no paying customer at its stop
  condition and Phases 3 to 7 have produced no candidate worth valuing: then
  neither "earn first" nor "research acquisitions early" has paid, and the
  order is argued again from the evidence.

## 9. Risks and open questions

| Risk | Consequence | Mitigation |
|---|---|---|
| The four open Phase 0 decisions are not made | The work that needs them waits, and the cost of building keeps rising unmeasured | [00](00-Executive-Summary.md) puts the four first, each with a default and a cost of waiting |
| The estimates are wrong by a large factor | The bootstrap takes years | Re-estimate at every exit; stop for a re-plan on a large overrun |
| Phase 8 starves Phases 3 to 7, or the reverse | Neither finishes | One day a week for Phase 8, enforced by the work-in-progress limit (`Q-66`) |
| A later phase is started early because it is interesting | Breadth returns | Entry criteria are checked by a role that is not the author; `PX` phases have no open stories |
| The readiness review is treated as a formality | The first real act rests on a self-assessment | Reviewers that did not build it; a failed P0 gate blocks Phase 17 by rule |
| The owner's hours are fewer than assumed | Every estimate stretches in proportion | `Q-65`; the measure of owner-hours in [98](98-Performance-Metrics.md) |

| Q | Question | Who answers | Blocks |
|---|---|---|---|
| Q-65 | How many hours a week will the owner give to the build, as distinct from operating the result? Every estimate here scales with the answer | Owner | Phase 0 |
| Q-66 | Does Phase 8 run beside Phases 3 to 7 at about one day a week, or wait until Phase 7 exits? | Owner | Phase 2 |
| Q-67 | What baseline, horizon and cost assumptions does the owner pre-register for the paper cycle's test, before the window of Phase 12 opens? | Owner, on a proposal from research | Phase 9 |
