# 111 — Requirements Traceability

How each sentence of the brief can be followed to a document, a phase, a test
and a result, and where that trail ends today. The full list, one row for each
requirement, is the generated [requirements matrix](requirements-matrix.md). This
page explains it, shows it by section, and records how the brief's working rules
were followed.

## 1. Verdict

- **The trail is whole as far as the backlog, and stops there.** Every sentence of
  the brief leads to a document, every section to a phase. Almost nothing leads
  on to a test, because almost nothing here is built. That is the honest state,
  not a gap in the bookkeeping. Class `ADD`, priority `P1`.
- **A trace proves attention, never quality.** The checker shows that a subject was
  answered. It cannot show that the answer is right. The two must not be
  confused, and the matrix says so above its first row.
- **The repository's own register is stronger where it counts.** Its 1,584 rows
  carry evidence from code. This set does not add to it, copy it or replace it.
- **What should not be built:** a third register, or a tool that sets a
  requirement to done because a file exists.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| The requirement register of the governing blueprint | `docs/blueprint/requirements/`, `docs/blueprint/traceability-matrix.md` | IMPLEMENTED, TESTED | 1,584 rows with evidence, kept true by acceptance tests [V]. No row cites v14.0 yet, which its own README says |
| A component register with delivery phases | `docs/blueprint/components/` | IMPLEMENTED, on `main` since pull request 370 | Made from manifests and code by a command, and refused when stale |
| The matrix of this set | [requirements-matrix.md](requirements-matrix.md) | IMPLEMENTED | Made from the preserved brief by `bp4.py matrix` |

## 3. Design

### 3.1 The trail, link by link

```mermaid
flowchart TB
    B["A sentence of the brief, kept word for word"] -->|"split by script"| R["Requirement: B, section, number"]
    R -->|"mapped by section"| D["Document that owns the subject"]
    D -->|"names every item asked for"| C["Contract: service, event, path, table"]
    D --> P["Phase, epic, feature, story"]
    P --> T["Acceptance test, named in the story"]
    T --> E["Evidence: a commit and a result line"]
    E --> S["Readiness gate and score"]
    S -.->|"the score is wrong"| D
    OWN["The owner accepts a point"] --> V["v14.0, by ADR"]
    D --> OWN
    V --> REG["A row in the repository's register"]
    REG --> T
```

| Link | Checked by | Today |
|---|---|---|
| Brief to requirement | The brief's hash, printed in the matrix | Whole |
| Requirement to document | `coverage` | Whole: every item of every list is named, or the row says it is not |
| Document to contract | `contracts`, `refs` | Whole: nothing is cited that is not declared |
| Document to phase | `trace`, `roadmap`, `backlog` | Whole: every section has a phase that exists |
| Story to test | A person, until the test exists | Named only |
| Test to evidence | The pipeline | Empty for new work |
| Evidence to score | An outside scorer (`Q-91`) | Empty |

### 3.2 Three lists, and which one wins

| List | Question it answers | Wins when |
|---|---|---|
| The repository's register, 1,584 rows | Does the code do what the governing blueprint requires? | Always, on the state of the software |
| The component register and delivery phases | What exists, and what is next? | On the order of work (ADR 0769) |
| The matrix of this set | Did the review answer the brief? | Only on that |

A point of this review enters the software by one route: the owner accepts it,
v14.0 is changed by ADR, a row is written in the repository's register, and a
test proves the row. A document here can never be cited as the reason a
requirement is met.

### 3.3 The brief, section by section

"Phase" is a phase of [107](107-Implementation-Roadmap.md); "plan of record" is
the owner's delivery phase. The state column says what exists in code, not what
is written here.

<!-- traces:begin -->
| § | Subject | Requirements, items | Documents | Today | Phase | Plan of record |
|---|---|---|---|---|---|---|
| 0 | Preamble | 13, 45 | [00](00-Executive-Summary.md), [02](02-Existing-Architecture-Audit.md), [03](03-Gap-Analysis.md), [README](README.md) | The review itself; nothing was built | 0 | D0 |
| 1 | Fundamental platform mission | 8, 65 | [01](01-Platform-Mission.md), [06](06-Business-Capabilities.md) | The trading loop is built and tested; finding, buying and running a business is not | 0, 8 | D0 |
| 2 | Complete architecture audit | 5, 59 | [02](02-Existing-Architecture-Audit.md), [03](03-Gap-Analysis.md), [04](04-Enterprise-Architecture.md), [111](111-Requirements-Traceability.md) | Done in this review | 0 | D0 |
| 3 | Advanced intelligence architecture | 3, 53 | [07](07-Intelligence-Architecture.md), [08](08-Metacognition.md), [09](09-Causal-Intelligence.md), [10](10-Counterfactual-Intelligence.md), [11](11-World-Models.md), [12](12-Strategic-Intelligence.md), [13](13-Collective-Intelligence.md), [29](29-Decision-Intelligence.md) | Calibration, cost routing and a veto path are tested on simulated prices; no forecast has been scored against a real outcome | 1, 9, 12, 14 | D7, D17 |
| 4 | Global data intelligence | 10, 93 | [14](14-Global-Data-Intelligence.md) | Seven source connectors exist, and none can be reached in this build | 3, 4, 12 | D3 |
| 5 | Autonomous data discovery and procurement | 8, 31 | [15](15-Data-Discovery.md), [16](16-Data-Procurement.md) | One sourcing path with licence records is tested; procurement does not exist | 3 | D3 |
| 6 | Autonomous account and identity management | 13, 61 | [17](17-Account-Management.md), [18](18-Email-Management.md), [19](19-Identity-Architecture.md), [20](20-Secrets-Management.md) | A seed account record and a secret reader exist; no registry, no mail, no brokered use | 2 | D1, D2 |
| 7 | Custom data feed engine | 6, 40 | [21](21-Custom-Data-Feeds.md) | A connector kit for one shape of feed is tested | 3, 4 | D3 |
| 8 | Value of information | 3, 16 | [22](22-Value-of-Information.md) | None: no source carries a price | 1, 3 | D3 |
| 9 | Data and knowledge architecture | 5, 48 | [23](23-Data-Architecture.md), [24](24-Data-Governance.md) | The embedded engine, the event log and object storage code are tested; there is no relational store | 1 | D2, D3 |
| 10 | Global knowledge graph and memory | 7, 40 | [25](25-Knowledge-Graph.md), [26](26-Institutional-Memory.md) | A graph in memory, with validity in time, is tested | 11 | D7 |
| 11 | Autonomous agent organization | 13, 94 | [27](27-Agent-Organization.md), [28](28-Agent-Orchestration.md) | 31 manifests serve the paper cycle, and most are computations | 2, 4, 6 | D7 |
| 12 | Advanced AI technologies | 5, 45 | [30](30-Advanced-AI.md), [31](31-Model-Routing.md) | A gateway with budgets and failover is tested and switched off | 1, 14 | D7 |
| 13 | Continuous learning and scientific discovery | 4, 38 | [32](32-Continuous-Learning.md), [33](33-Scientific-Discovery.md), [82](82-Model-Evolution.md) | Scores and weights move on simulated results | 9, 14 | D10 |
| 14 | Digital twins and simulation | 4, 31 | [34](34-Digital-Twins.md) | A twin of the trading loop is tested | 5, 23 | D8, D15 |
| 15 | Mathematical and quantum intelligence | 7, 48 | [35](35-Mathematical-Intelligence.md), [36](36-Quantum-Architecture.md) | A simulated quantum path with a classical baseline is tested; no quantum computer ever ran a job | 9, 24 | D11 |
| 16 | Financial strategy factory | 5, 55 | [37](37-Strategy-Factory.md), [38](38-Backtesting.md), [39](39-Paper-Trading.md), [40](40-Portfolio-Management.md), [43](43-Financial-Execution.md) | A seven-step ladder, a backtester and paper execution are tested; no strategy has passed | 12 | D8, D9 |
| 17 | Private equity and business acquisition engine | 6, 39 | [45](45-Private-Equity-Architecture.md), [46](46-Business-Acquisition-Engine.md) | None, except the deal screen in `qip-private-markets` | 3, 4, 6 | D13 |
| 18 | Autonomous business discovery | 10, 56 | [47](47-Deal-Origination.md), [48](48-Business-Discovery.md) | None | 3 | D13 |
| 19 | Business valuation engine | 7, 48 | [49](49-Business-Valuation.md) | A valuation with stated lending rules and stress cases, in `qip-private-markets`; its figures are typed in | 4 | D13 |
| 20 | Acquisition due diligence | 10, 59 | [50](50-Financial-Due-Diligence.md), [51](51-Commercial-Due-Diligence.md), [52](52-Operational-Due-Diligence.md), [53](53-Technology-Due-Diligence.md), [54](54-Legal-Due-Diligence.md) | None | 4, 6 | D13 |
| 21 | Acquisition financing engine | 11, 61 | [55](55-Acquisition-Financing.md) | Debt cover, a dated fee schedule and stress cases, in `qip-private-markets` | 5 | D14 |
| 22 | Investor and lender discovery engine | 6, 36 | [56](56-Lender-Discovery.md), [57](57-Investor-Discovery.md) | None | 7 | D14 |
| 23 | Transaction structuring and negotiation | 5, 29 | [58](58-Transaction-Structuring.md), [59](59-Negotiation-Intelligence.md) | None | 5, 7 | D14 |
| 24 | Business transformation engine | 6, 46 | [60](60-Business-Transformation.md) | None | 19 | D15 |
| 25 | Post-acquisition operating plan | 9, 46 | [61](61-Post-Acquisition-Planning.md) | None | 18 | D15 |
| 26 | Autonomous portfolio company operating system | 7, 38 | [62](62-Portfolio-Company-Operations.md) | None | 18 | D15 |
| 27 | Business scaling and roll-up engine | 7, 27 | [63](63-Business-Scaling.md), [64](64-Mergers-and-Acquisitions.md), [65](65-Roll-Up-Strategies.md) | None | 20 | D15 |
| 28 | Private equity fund investment engine | 7, 42 | [66](66-Private-Equity-Fund-Investing.md) | None | 22 | D14 |
| 29 | Holding company management | 6, 18 | [67](67-Holding-Company-Management.md) | None | 21 | D15 |
| 30 | Exit and capital recycling engine | 4, 22 | [68](68-Exit-Strategies.md), [69](69-Capital-Recycling.md) | None | 21 | D15 |
| 31 | Additional business creation engine | 4, 33 | [70](70-Business-Creation.md), [71](71-Revenue-Generation.md) | None: no customer and no payment | 8 | None (`Q-92`) |
| 32 | Enterprise capital allocation engine | 7, 31 | [72](72-Enterprise-Capital-Allocation.md), [73](73-Opportunity-Cost.md), [41](41-Capital-Management.md) | Pools for simulated capital are tested | 6, 10 | D6 |
| 33 | Independent financial risk engine | 6, 32 | [42](42-Financial-Risk.md), [44](44-Financial-Accounting.md) | 24 kinds of market limit are tested; none reads an obligation | 10 | D5, D6 |
| 34 | Autonomous software evolution | 7, 24 | [74](74-Capability-Expansion.md), [75](75-Autonomous-Evolution.md), [76](76-Autonomous-Engineering.md), [77](77-Autonomous-Bug-Repair.md), [78](78-Autonomous-Feature-Development.md) | Sessions open and merge pull requests today; a gap engine is tested | 13 | D12 |
| 35 | Continuous technology discovery | 3, 32 | [79](79-Technology-Intelligence.md), [80](80-Architecture-Optimization.md) | The 163 verdicts of this review | 13 | D12 |
| 36 | Autonomous testing and quality engine | 3, 19 | [81](81-Autonomous-Testing.md), [109](109-Testing-Strategy.md) | 13,291 tests; 155 of 2,407 acceptance tests cannot fail | 0, 13 | D1, D12 |
| 37 | Autonomous SDLC and self-healing | 5, 38 | [83](83-Self-Healing.md), [84](84-Autonomous-SDLC.md), [91](91-Observability-SRE.md) | 24 required checks; fixed repairs drilled on one machine | 13 | D12 |
| 38 | Independent challenge and governance | 4, 13 | [85](85-Independent-Challenge.md) | A veto path inside the trading loop | 2, 6 | D6 |
| 39 | Autonomy and authorization | 6, 26 | [86](86-Autonomy-Authorization.md) | An autonomy ladder, and a stop that a restart lifts | 2 | D1 |
| 40 | Infrastructure and security | 5, 51 | [87](87-Cloud-Infrastructure.md), [88](88-Network-Architecture.md), [89](89-Security-Architecture.md), [90](90-Compliance-Governance.md), [92](92-Disaster-Recovery.md) | 35 Terraform modules; the development environment last healthy on 2026-11-14 | 0, 1 | D1, D2 |
| 41 | FinOps and economic management | 5, 30 | [93](93-FinOps.md) | Cost records in code; no bill has been read | 1 | D5 |
| 42 | Mobile cloud development | 7, 43 | [94](94-Development-Efficiency.md) | In use: cloud sessions, hooks, handoff notes | 0 | D0, D12 |
| 43 | Mobile executive command center | 5, 62 | [95](95-Mobile-Command-Center.md) | A portal that installs on a phone and signs nothing | 2, 15 | D1, D18 |
| 44 | Continuous improvement scheduler | 6, 31 | [96](96-Improvement-Scheduler.md) | Three daily checks, two of which have never passed | 1 | D2 |
| 45 | Failure scenarios and performance | 5, 34 | [97](97-Failure-Scenarios.md), [98](98-Performance-Metrics.md) | Runbooks, and six drills on one machine | 0, 16 | D18 |
| 46 | Architecture scorecard | 3, 33 | [99](99-Architecture-Scorecard.md) | Done in this review | 16 | D18 |
| 47 | Required architecture documentation | 9, 117 | [README](README.md), [111](111-Requirements-Traceability.md), [114](114-Architecture-Diagrams.md) | 117 documents, written by this review | 0 | D0 |
| 48 | Implementation roadmap | 6, 40 | [107](107-Implementation-Roadmap.md), [108](108-Prioritized-Backlog.md) | Done. The owner's delivery phases are the plan of record | 0 | D0 |
| 49 | Three implementation architectures | 6, 30 | [05](05-Target-Architecture.md), [107](107-Implementation-Roadmap.md) | None of the three versions runs | 1, 25, 26 | D2, D16 |
| 50 | Execution and context management | 15, 8 | [README](README.md), [111](111-Requirements-Traceability.md), [audit-progress](audit-progress.md), [decision-register](decision-register.md), [next-session](next-session.md) | The tracking files and the checker of this folder | 0 | D0 |
| 51 | Final independent review | 42, 0 | [115](115-Executive-Recommendations.md) | Forty answers in [115](115-Executive-Recommendations.md); two are shown by a test | 0 to 26 | D0 to D18 |
| 52 | Final directive | 14, 77 | [00](00-Executive-Summary.md), [115](115-Executive-Recommendations.md), [116](116-Master-Blueprint.md) | Followed; see [116](116-Master-Blueprint.md) section 5.4 | 0 | D0 |

393 requirements and 2233 list items in 53 sections, the preamble counted as section 0.
<!-- traces:end -->

## 4. Contracts

| Field of a matrix row | Meaning |
|---|---|
| Requirement identifier | `B` and the section, then its place in the section: `B21.04` |
| Requirement description | The brief's words, cut at 150 characters |
| Status | `ADDRESSED`, `BOUNDED` (done up to a limit that the row states), `PARTIAL`, `REVIEW`, `OPEN`, `DECLINED`, `OWNER-DECISION` or `DEFERRED` |
| Evidence | What the script counted |
| Associated document | The document its section maps to |
| Outstanding work | What still has to be built or decided |
| Dependencies | Given once for each section, above its table |
| Validation status | Checked by script, by word overlap, or read by hand with the basis |

The map from section to document, and the state, dependencies and phases of each
section, are data in `tools/coverage-map.json`. No row is written by hand.

## 5. Brief coverage

Section 2 asks to "create a complete requirements traceability matrix". That is
[requirements-matrix.md](requirements-matrix.md).

### 5.1 The working rules of sections 47 and 50

| The brief's words | How it was done | Where to check |
|---|---|---|
| "I operate primarily through Claude Code cloud agents from mobile devices" | The whole review ran in cloud sessions; tables are short and drawings run downwards | [94](94-Development-Efficiency.md), [114](114-Architecture-Diagrams.md) |
| "Execute this architecture review efficiently" | One fact has one home; numbers come from scripts; no document was written twice | [README](README.md) |
| "Track every requirement from this prompt" | 393 requirements, each with a row | [requirements-matrix.md](requirements-matrix.md) |
| "Record:" the eight fields | Section 4 | The matrix |
| "Avoid unnecessary repeated analysis" | What was measured once is written down with its command and date | [audit-progress.md](audit-progress.md) |
| "Use bounded parallel agents where beneficial" | Two helpers at most, each with a fixed list of documents, none starting others | [audit-progress.md](audit-progress.md) |
| "Maintain consistent terminology and service names" | Every service, event, path and table is declared once; a name declared nowhere is refused | [102](102-Service-Catalog.md); gates `names`, `contracts`, `refs` |
| "Use deterministic scripts for document validation, calculations and consistency checks" | One script with no dependencies and a gate for each rule | `tools/bp4.py` |
| "Research current official documentation, financial requirements and technology capabilities where available" | 65 entries: 56 facts with a source, and nine that say what could not be found. The lending agency's rulebook was read in its own text | [112](112-Research-References.md) |
| "Clearly distinguish verified information, assumptions, estimates and unresolved questions" | Four marks: [V], [A], [E], [U] | [README](README.md), [113](113-Open-Questions.md) |
| "Save progress regularly" | A commit after each block of documents, pushed the same hour | The branch's history |
| "If context becomes limited, prepare a complete handoff before losing relevant context" | Kept ready the whole time | [next-session.md](next-session.md) |
| "Do not claim completion while material requirements remain unaddressed" | A row that is not addressed says so, and no check is reported that did not run | The matrix; [audit-progress.md](audit-progress.md) |
| "Preserve all previous blueprint versions" | No earlier edition was changed, moved or removed | `git diff --stat main -- docs/blueprint` |
| "Create an indexed README" | Every document, with one line on what it holds | [README](README.md) |
| "Do not create empty documentation or generic placeholders" | A document that is thin or holds a placeholder is refused | Gate `substance` |
| "Avoid duplicate content through cross-references" | A subject another document owns is linked, never repeated | Gate `links` |

## 6. Controls and authorization

- The brief is data. A sentence in it that asks for an outside act is traced to a
  design that stops at a draft, and to the owner's signature
  ([86](86-Autonomy-Authorization.md)).
- A status set by hand carries a reason and a basis, and is `L3` with a second
  reader. Today there are none.
- Nobody may close a requirement they wrote the test for. That is the judge's
  ([81](81-Autonomous-Testing.md)).

## 7. Cost and value

The matrix is rebuilt in under a second and costs nothing to keep. **Value
hypothesis:** at each phase exit it answers "what did we not do?" without a
meeting. **Stop condition:** once the accepted points are in v14.0, this matrix is
frozen with its date and the repository's register carries on alone.

## 8. Validation

- `bp4.py check --only trace coverage matrix`: every section has a state, a
  dependency, a phase that exists and a delivery phase; the table above equals the
  data; the matrix equals what the brief and the documents generate.
- Word overlap is a weak test. A directive that shares fewer than seven words in
  ten with its document is marked `REVIEW` and read by a person.
- Not tested: whether a reader agrees that a requirement was met. That is what
  the owner's reading is for.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| Named is taken for done | The owner believes a capability exists | The "Today" column; the four truths of [README](README.md) |
| Two registers drift apart | Work is planned twice | Section 3.2; this one is frozen once its points are accepted |
| A section is mapped to the wrong document | A subject goes unread | `bp4.py items <section>` lists each item and where it was found |

Who scores the finished platform against these requirements is open as `Q-91`
([99](99-Architecture-Scorecard.md)).
