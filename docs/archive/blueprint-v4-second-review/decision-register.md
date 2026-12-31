# Decision register

Two lists. **Owner decisions** (`OD`) are questions only the owner can answer;
the design is blocked or branches on each. **Review decisions** (`BP4-D`) are
what this review concluded. Every review decision is a proposal until an ADR
or a dated owner decision accepts it; the full argument for each is in
[101](101-Architecture-Decisions.md).

Nothing here changes a standing decision. Where a row conflicts with an
accepted ADR, the ADR governs until it is superseded in `docs/adr/`.

## What the owner decided on 2026-12-30

The same brief was given to two sessions. The other one finished first, and
the owner answered it in writing that morning (`docs/blueprint/owner-decisions-2026-12-30.md`,
decisions 34 to 39, carried by ADR 0769). The answers are general, so they
settle rows here too.

| The owner's decision | What it settles here |
|---|---|
| The breadth is intentional. The platform is not reduced, and is not turned into an acquisition application. Acquisition is one capability in it | `OD-01` is answered: yes, as one engine of eight. `BP4-D25` changes order only, never scope |
| When a capability is built is separate from when it is switched on. Each one with an outside effect has its own switch, off by default | Adopted here as the rule for every plane. It agrees with `BP4-D02`, `BP4-D06` and the levels of [86](86-Autonomy-Authorization.md) |
| Proposed reductions are not accepted: no freeze of quantum, mesh or regional cells, no parked cloud design, no removal of unlinked crates | `OD-09` and `BP4-D05` are declined as a freeze. What is left is a smaller question: which checks run on a small change |
| One governing blueprint, v14.0, updated in place. No competing collection | `OD-07` is answered: this set is advice. It is not a v15.0. Accepted findings go into v14.0 one by one |

Where this review still thinks otherwise, it says so once, in
[115](115-Executive-Recommendations.md), as a recorded dissent. The plan
follows the owner.

## Owner decisions

Order is the order in which they block work. `Blocks` names the roadmap phase
in [107](107-Implementation-Roadmap.md).

| ID | Decision needed | Why only the owner can make it | Review's recommendation | Blocks |
|---|---|---|---|---|
| OD-01 | **Answered 2026-12-30: yes, as one engine of eight, never as the purpose.** The question was: does the platform's purpose now include researching, and later owning and operating, businesses? | `CLAUDE.md` and `docs/product/VISION.md` list the users as the research and risk desk and exclude outside customers; the brief calls acquisitions "a primary business capability" | The answer allows building all of it. Still to do: amend the non-goals in `CLAUDE.md`, which exclude it. Switching on a real act stays a separate owner decision each time | Phase 0, for the amendment |
| OD-02 | Two rules of v14.0 stand before a purchase with borrowed money. Lock 2 forbids "debt the owner is personally liable for", and programme lending requires an unlimited personal guarantee, with the buyer's home behind it wherever the business's own assets do not cover the loan (`R-62`). Section 47.1 lets a small business be bought only from 250,000 dollars of capital, and the example in [55](55-Acquisition-Financing.md) needs 42,099 dollars of the buyer's cash. Which give way? | It is the owner's house, savings and risk tolerance | Keep both as defaults. Allow one **written, per-deal exception** that covers both, with a stated cap on the guaranteed amount and a stated worst case; or restrict the search to structures without a guarantee, or wait for the stage, and accept fewer or later deals. [55](55-Acquisition-Financing.md) models both | Phase 5 |
| OD-03 | Eligibility facts: citizenship and main home of every owner (`R-63`), what the household could pay itself (`R-64`), the legal entity, credit standing | Personal facts. They stay **off the repository**, which is public | The platform stores only derived values (eligible or not; a ceiling), never documents or identifiers | Phase 5 |
| OD-04 | How much capital is set aside: the equity ceiling for a purchase, the search budget, and months of reserve | It sets the largest deal that can be considered and therefore every screen | State three numbers. [72](72-Enterprise-Capital-Allocation.md) derives the deal-size band from them | Phase 3 |
| OD-05 | Operator model: the owner runs an acquired company, hires an operator, or invests passively | It decides which businesses are candidates at all, and whether programme lending is available | Decide before screening criteria are fixed ([48](48-Business-Discovery.md)) | Phase 3 |
| OD-06 | The monthly platform budget, chosen from the seven scenarios, and the commitment to twelve months without revenue | It is the owner's cash | The 250 dollar scenario until the first income, per the arithmetic in [93](93-FinOps.md); v14.0 says 50 | Phase 0 |
| OD-07 | **Answered 2026-12-30: advice; v14.0 governs.** The question was: is this set a review to be filed, or the basis of a v15.0 edition with register rows? | The register and the blueprint of record are the owner's | File it as a review. Move accepted findings into v14.0 one by one. Still open: whether this second set lands on `main` at all | Nothing |
| OD-08 | Real-money trading posture: paper only; owner-placed trades from platform research with bookkeeping; or the Door 3 route v14.0 plans | ADR 0003 holds until the owner accepts otherwise in writing (ADR 0108) | Paper only now. Owner-placed advisory tickets after Door 2 gives real books. Door 3 not before one strategy has passed the whole proof ladder | Phase 12 |
| OD-09 | **The freeze was declined on 2026-12-30.** What remains: may a small change run only the checks it can break, with the full set every night? | It changes what CI runs, which the change-management rules govern | Yes, by ADR ([80](80-Architecture-Optimization.md)). No test is deleted, skipped or weakened, and no crate is closed to work | Phase 0 |
| OD-10 | Should this repository stay public? Two files at its root carry a phone number, a billing identifier, an organization name and project identifiers, and at least three more tracked files carry identifiers too; their names go to the owner and not into this page. It also holds 971 files of three purchased template packages, source included, which their marketplace's licence does not allow to be redistributed (`R-39`). Removing that folder would not end it: the landing site and the portal were built from the same kind of package and carry its files or its markup ([90](90-Compliance-Governance.md)). And its manifest declares a permissive licence that no licence file states | History cannot be rewritten under the rules, and visibility is the owner's setting. Private has a price (`R-20`): about 62 cents of runner time per full pull-request run beyond the monthly allowance, no hosted code scanning on an individual plan, and a paid plan to keep the branch rules | Make it private. That answers all of it at once, and every identifier is still treated as disclosed. If it stays public: clean every file the scan names, remove or replace the template material in all three places, and state one licence. This review does not repeat the values | Phase 0 |
| OD-11 | The development environment was last healthy on 2026-11-14. Its cloud project has no billing account today, and nothing was torn down. The tree names three more projects, two predecessors and a seed, and no record says one was closed ([87](87-Cloud-Infrastructure.md) section 3.5). Close them, or fund one on purpose? | Only the owner can see the console, and deletion needs approval that names the resource. Until it is decided, the publish and drift workflows fail every day and teach everyone to ignore red | Confirm what it holds, export what matters, close it. Switch off the two workflows that cannot pass until Phase 1 needs them | Phase 0 |
| OD-12 | Which model tiers may read a document received under a confidentiality agreement, given retention terms (`R-27`)? | It is a contractual risk the owner carries | Until counsel answers: only a tier whose retention terms the owner has read and accepted, or a local model ([24](24-Data-Governance.md)) | Phase 4 |
| OD-13 | Professional advisers and their budget: transaction counsel, an accountant for quality of earnings, a lender | No software replaces them, and they cost money | Name them before any letter of intent. Budget from `R-19`; legal cost is unknown (`R-42`) | Phase 6 |
| OD-14 | Raising money from other people: never; friends and family; or accredited investors under an exemption | Securities law attaches personal liability | No outreach of any kind before counsel. The platform drafts and researches only ([57](57-Investor-Discovery.md)) | Phase 7 |
| OD-15 | Which listing marketplaces the owner has accounts with, and whether their terms allow software to read alert mail | Accounts are the owner's; terms were not readable in this review (`R-22`, `R-46`) | Read the terms; record each as a licence record in the manner of ADR 0157 | Phase 3 |
| OD-16 | Adopt the brief's five levels and its protected list as the single authorization vocabulary, and settle that it governs where v14.0 section 45.1 removes per-action approval | It is the owner's authority that is being delegated | Adopt. For irreversible acts the protected list wins, which is v14.0's own test in section 45.2 | Phase 2 |
| OD-17 | Allow Python in a research sandbox outside the money core | The rules files say Rust everywhere; v14.0 section 59.1 already proposes other languages outside the money core | Allow by ADR, with the sandbox contract in [33](33-Scientific-Discovery.md) | Phase 9 |
| OD-18 | Where Version A runs: the smallest footprint in the cloud already used, a low-cost host, or the owner's hardware | Cost, a possible new account, and who patches the machine | The same cloud, for keyless identity, but a new and empty project: the existing one has state nobody can read and contents nobody listed. The low-cost host is the fallback if the monthly cost exceeds the budget ([87](87-Cloud-Infrastructure.md)) | Phase 1 |
| OD-19 | Supersede the storage refusals for the new domains, or keep every new record on the journal | ADR 0113 was accepted by the owner and ADR 0707 under the owner's delegation; ADR 0707 says the refusal reopens only by an ADR that names the amendment, a measured need and a monthly ceiling. ADR 0638 also has agents read evidence only from the warehouse. The cloud blueprint asks for a PostgreSQL-compatible store for operational records (section 9), so the refusal stands in the decision records and not in the blueprint | Supersede for the new domains only, with a ceiling; leave the simulated ledger's Spanner decision alone because nothing in Version A needs it. If declined, deals and approvals are modelled on the existing journal with projections: no new dependency, more code, no database constraints (`Q-134`, [23](23-Data-Architecture.md), [101](101-Architecture-Decisions.md)) | Phase 1 |
| OD-20 | Put two statements of v14.0 in force now, ahead of the rest of ADR 0768: the small start (section 58), and the daily number as a report and not a quota (section 44.2) | ADR 0769 decision 5 holds every row of v14.0's section 44.3 until the owner accepts ADR 0768. Until then the cloud blueprint's three regions are the starting placement, and v13.0's daily profit target with its daily quota stands ([02](02-Existing-Architecture-Audit.md) section 4.4) | Accept these two by a short record of their own that amends ADR 0769 decision 5. Neither opens a door or gives the system a new power. ADR 0768 stays open for the rest, which does both | Phase 1 |
| OD-21 | Open the first two of v14.0's doors, narrowly: one named route to income at a time, and real books for what it receives | v13.0 section 34.7 is in force and marks outside customers as blocked "until the owner records a decision that permits it". `CLAUDE.md` and the vision exclude them. ADR 0114 leaves publishing and selling to a person, and ADR 0153 books no tax until a person states the facts. The answer of 2026-12-30 was not the acceptance of any door | Yes, for the route [71](71-Revenue-Generation.md) tests first. The owner speaks, sells and is paid. The platform drafts, records and sets the tax aside. Each further route is asked for again, and a missed stop condition closes the one that is open | Phase 8 |

```mermaid
flowchart LR
    OD01["OD-01 mission: answered"] --> P0["Phase 0"]
    OD06["OD-06 budget"] --> P0
    OD07["OD-07 status of this set: answered"] --> P0
    OD10["OD-10 public repository"] --> P0
    OD11["OD-11 abandoned development project"] --> P0
    OD09["OD-09 which checks run when"] --> P0
    P0 --> P1["Phases 1 and 2: lean runtime, authority"]
    OD16["OD-16 levels"] --> P1
    OD18["OD-18 hosting"] --> P1
    OD19["OD-19 storage refusals"] --> P1
    OD20["OD-20 small start in force"] --> P1
    P1 --> P3["Phases 3 and 4: sourcing, valuation"]
    OD04["OD-04 capital"] --> P3
    OD05["OD-05 operator"] --> P3
    OD15["OD-15 channels"] --> P3
    OD12["OD-12 confidential documents"] --> P3
    P3 --> P5["Phases 5 to 7: financing, diligence, counterparties"]
    OD02["OD-02 guarantee"] --> P5
    OD03["OD-03 eligibility"] --> P5
    OD13["OD-13 advisers"] --> P5
    OD14["OD-14 outside money"] --> P5
    P5 --> L5["Any real act is a separate L5 approval"]
    P1 --> P8["Phase 8: first income"]
    OD21["OD-21 one route to income"] --> P8
```

## Review decisions

`Status` is `STANDING` where the row only restates a rule that already binds,
and `PROPOSED` otherwise. `Reversible` says how hard it is to undo.

| ID | Decision | Status | Reversible | Argued in |
|---|---|---|---|---|
| BP4-D01 | Precedence is unchanged: rules files, then accepted ADRs, then the blueprint of record, then this review | STANDING | — | [README](README.md) |
| BP4-D02 | The paper-trading boundary is kept exactly as it is. No design here adds a venue credential, adapter or path | STANDING | — | [39](39-Paper-Trading.md) |
| BP4-D03 | The five autonomy levels are the only authorization vocabulary. Protected actions are a closed list held by the authority kernel, and no agent can raise its own level | PROPOSED, needs `OD-16` | Easy | [86](86-Autonomy-Authorization.md) |
| BP4-D04 | Version A is one process, one database and one object store, with at most four new crates and `qip-private-markets`, which exists since 2026-12-30 | PROPOSED | Easy | [05](05-Target-Architecture.md) |
| BP4-D05 | Tier the checks. Each crate is CORE, SUPPORT or DORMANT, and the class decides only when its tests run: on every change, on a change it can feel, or nightly and when touched. Boundary suites always run. **The freeze this row first proposed was declined on 2026-12-30**: no class closes a crate to work | DECLINED as a freeze; the tiers are PROPOSED, need `OD-09` | Easy | [80](80-Architecture-Optimization.md) |
| BP4-D06 | Acquisition research before acquisition action. The plane reads, computes and drafts. Contact, offers, applications and signatures are the owner's acts at L5 | PROPOSED. It agrees with v14.0 section 73.4 | Easy | [45](45-Private-Equity-Architecture.md) |
| BP4-D07 | Deterministic first. Coverage, valuation arithmetic, eligibility, limits and books are code. Models read, extract, draft and criticize | PROPOSED | Moderate | [29](29-Decision-Intelligence.md) |
| BP4-D08 | PostgreSQL is the system of record for the new domains. **Two accepted records refuse this today**: ADR 0113 names Spanner as the ledger of record and rejects PostgreSQL for it, and ADR 0707 admits no Postgres wire client and names what reopens that. The decision takes effect only by that route: a superseding ADR with a measured need and a monthly ceiling, and a client ADR under ADR 0109 | PROPOSED, needs `OD-19` | Hard once data exists | [23](23-Data-Architecture.md) |
| BP4-D09 | A governed research sandbox in Python: no credentials, no network, evidence out only | PROPOSED, needs `OD-17` | Easy | [33](33-Scientific-Discovery.md) |
| BP4-D10 | Lawful channels only: inbound mail, official interfaces, public registries, documents the owner supplies. No collection where terms forbid it or have not been read | PROPOSED | Easy | [21](21-Custom-Data-Feeds.md) |
| BP4-D11 | One gateway for every model. Route by task class and measured quality per dollar. Try one capable model at lower effort before building a cascade. A budget stops work | PROPOSED | Easy | [31](31-Model-Routing.md) |
| BP4-D12 | Value of information governs data spend. No paid source without a named decision it should change and a review date | PROPOSED | Easy | [22](22-Value-of-Information.md) |
| BP4-D13 | Quantum stays research-only behind v14.0's entry test, with a classical baseline every time | STANDING (ADR 0006) | — | [36](36-Quantum-Architecture.md) |
| BP4-D14 | Real and simulated money are different types. Real entries wait for Door 2 | STANDING (v14.0 section 58.5) | — | [44](44-Financial-Accounting.md) |
| BP4-D15 | Enterprise risk is one plane across every pool. Alone it can only tighten | PROPOSED | Moderate | [42](42-Financial-Risk.md) |
| BP4-D16 | Eight capital pools with explicit transfer rules. A transfer between pools is L5 | PROPOSED, needs `OD-04` | Moderate | [72](72-Enterprise-Capital-Allocation.md) |
| BP4-D17 | Independent challenge is a recorded step for every L4 and L5 request. Author, challenger and authorizer are three different principals | PROPOSED | Easy | [85](85-Independent-Challenge.md) |
| BP4-D18 | The command center is the existing portal, extended. No separate mobile application until a measured need | PROPOSED | Easy | [95](95-Mobile-Command-Center.md) |
| BP4-D19 | Events reuse the existing envelope and hash chain. Version A uses a transactional outbox, not a broker | PROPOSED | Moderate | [104](104-Event-Schemas.md) |
| BP4-D20 | Failure first. A capability names its failure scenarios and its stop condition before it is built | PROPOSED | Easy | [97](97-Failure-Scenarios.md) |
| BP4-D21 | No register rows from this review. The generated matrix here tracks the brief only; the platform's own progress lives in `docs/blueprint/components` | STANDING (ADR 0769) | Easy | [111](111-Requirements-Traceability.md) |
| BP4-D22 | A confidential document is classified at intake and read only by a model tier whose retention terms the owner accepted | PROPOSED, needs `OD-12` | Easy | [24](24-Data-Governance.md) |
| BP4-D23 | An agent is used only where judgement over unstructured input is needed. The roster is capped and delegation depth is one | PROPOSED | Easy | [27](27-Agent-Organization.md) |
| BP4-D24 | Design completeness and build readiness are scored separately. With nothing deployed, production readiness is near zero whatever the test count | PROPOSED | — | [99](99-Architecture-Scorecard.md) |
| BP4-D25 | The roadmap is an order, not a scope: owner decisions and a lean runtime first, the acquisition research engine early, real financial operations last, by the owner's door only. The delivery plan of record is phases 0 to 18 under ADR 0769 | PROPOSED as advice on order | Easy | [107](107-Implementation-Roadmap.md) |

## How a row changes

- An `OD` row is closed by a dated record under `../blueprint/` in the manner
  of the existing owner-decision records, and this table then links to it.
- A `BP4-D` row becomes `ACCEPTED` only when an ADR in `../adr/` carries it.
  The ADR number is claimed in the shared index first
  (`.claude/rules/architecture/00-boundaries.md`).
- A row is never deleted. A superseded row keeps its identifier and names its
  successor.
