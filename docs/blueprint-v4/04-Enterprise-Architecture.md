# 04 — Enterprise Architecture

An independent assessment of the thirty-four architecture views the brief
names, each in one row: what exists, what the review concludes, and which
document carries the design. The components behind the views are audited in
[02](02-Existing-Architecture-Audit.md); the target is in
[05](05-Target-Architecture.md).

## 1. Verdict

- **Of thirty-four views, nine are strong, thirteen are present but aimed at
  the wrong scale, and twelve are absent or barely begun.** The strong ones
  are the ones a trading research system needs. The absent ones are the ones
  an acquiring and operating enterprise needs.
- **The strong views are over-served.** Infrastructure, network, event-driven
  and quantum architecture each have more design than a platform with no
  income can use. The recommendation for them is restraint, not improvement.
- **The absent views share one cause.** The platform was built as a market
  research system. Business, private equity, acquisition, portfolio company,
  financing, external account and mobile management were never in its scope
  until v14.0 added a line and the brief added seventeen sections.
- **One enterprise view, not thirty-four designs.** The planes in
  [102](102-Service-Catalog.md) are the single structure; every view below is
  a way of reading that structure, and none introduces a service of its own.

## 2. What exists today

The evidence for each row of section 5 is a path under `backend/`,
`frontend/`, `infrastructure/` or `docs/`, named in the row. Three sources
carry most of it:

| Source | Path | State |
|---|---|---|
| The crates and their head comments | `backend/crates/` | IMPLEMENTED, TESTED |
| Infrastructure as code | `infrastructure/terraform/modules/` (35 modules) | Written and validated; applied only in development |
| Operations runbooks | `docs/operations/` (22 files, among them disaster recovery, the stop switch, a limit breach, a reconciliation break) | DOCUMENTED; never exercised against a running system |

## 3. Design

How the views relate. The enterprise view owns the planes; the others are
grouped by the question they answer.

```mermaid
flowchart TB
    ENT["Enterprise architecture: sixteen planes, one authority"]
    ENT --> WHY["Why: business, product, economic sustainability"]
    ENT --> WHAT["What: application, solution, integration, event-driven, data"]
    ENT --> MIND["Mind: AI, machine learning, agent, quantum, learning, discovery, self-evolution"]
    ENT --> MONEY["Money: financial, investment, private equity, acquisition, portfolio company, capital and financing"]
    ENT --> TRUST["Trust: identity, external account, security, governance"]
    ENT --> RUN["Run: infrastructure, cloud, network, operational, observability, disaster recovery, software development, mobile management"]
    WHY --> D1["01, 06, 71, 93"]
    WHAT --> D2["05, 23, 102 to 105"]
    MIND --> D3["07 to 13, 27 to 36, 74 to 82"]
    MONEY --> D4["37 to 73"]
    TRUST --> D5["17 to 20, 85, 86, 89, 90"]
    RUN --> D6["83, 84, 87 to 96"]
```

Three structural rules hold across every view:

1. **One authority.** Whatever the view, an act with effect outside the
   platform passes `svc.sec.authority`. No view has its own approval path.
2. **One record.** Every view writes to the same hash-chained log and the
   same ledger. No view keeps a second source of truth.
3. **One vocabulary.** Services, events, paths and tables are named once, in
   documents 102 to 105.

## 4. Contracts

This document owns no events, paths or tables.

## 5. Brief coverage: the thirty-four views

`Assessment` uses the brief's classes. `Standing` is the review's judgement
of the view today: strong, mis-scaled or absent.

| View | What exists today | Standing | Assessment | Design is in |
|---|---|---|---|---|
| Enterprise architecture | A layered workspace with enforced dependency direction; no map that includes the new mission | Mis-scaled | IMPROVE | This document, [102](102-Service-Catalog.md) |
| Business architecture | Users stated as a research and risk desk; no model of a business that earns | Absent | ADD | [01](01-Platform-Mission.md), [06](06-Business-Capabilities.md) |
| Product architecture | An operator console; no product anyone outside could buy | Absent | ADD | [71](71-Revenue-Generation.md) |
| Application architecture | 78 crates, eight composition roots, a 75-page portal | Mis-scaled | IMPROVE | [106](106-Repository-Structure.md) |
| Solution architecture | One eight-stage cycle composed in one crate | Mis-scaled | IMPROVE | [05](05-Target-Architecture.md) |
| Infrastructure architecture | 35 Terraform modules, validated, applied only in development | Mis-scaled | REPLACE for Version A | [87](87-Cloud-Infrastructure.md) |
| Cloud architecture | One cloud, keyless identity, binary authorization | Strong, unused | KEEP | [87](87-Cloud-Infrastructure.md) |
| Network architecture | An egress proxy module, trust zones, connectivity tests | Strong, unused | DEFER most | [88](88-Network-Architecture.md) |
| Data architecture | Bitemporal records, bounded retention, an embedded engine; no relational store | Mis-scaled | IMPROVE | [23](23-Data-Architecture.md) |
| Event-driven architecture | A universal envelope, a hash chain, an in-tree broker | Strong | KEEP the envelope, DEFER the broker | [104](104-Event-Schemas.md) |
| Integration architecture | Venue and data-vendor adapters; nothing for mail, documents, banks or accounting | Absent for the new mission | ADD | [21](21-Custom-Data-Feeds.md), [103](103-API-Contracts.md) |
| Artificial intelligence architecture | A capped gateway, one provider, a cost router, grounding and evaluation modules | Strong | IMPROVE | [07](07-Intelligence-Architecture.md), [30](30-Advanced-AI.md) |
| Machine learning architecture | A training crate, a model registry, a trial ledger; the scoring loop is open | Mis-scaled | IMPROVE | [32](32-Continuous-Learning.md), [82](82-Model-Evolution.md) |
| Quantum architecture | QAOA on a simulator with a classical baseline every time | Strong for what it claims | DEFER | [36](36-Quantum-Architecture.md) |
| Agent architecture | Thirty-one governed agent manifests (the crate's own text says eighteen); a forty-task fleet design | Mis-scaled | IMPROVE | [27](27-Agent-Organization.md), [28](28-Agent-Orchestration.md) |
| Financial architecture | A double-entry, hash-chained ledger of simulated money | Strong | IMPROVE | [44](44-Financial-Accounting.md) |
| Investment architecture | Typed strategies, portfolio construction, a simulated broker | Strong | KEEP | [37](37-Strategy-Factory.md), [40](40-Portfolio-Management.md) |
| Private equity architecture | None | Absent | ADD | [45](45-Private-Equity-Architecture.md) |
| Business acquisition architecture | None | Absent | ADD | [46](46-Business-Acquisition-Engine.md) |
| Portfolio company management architecture | None | Absent | ADD | [62](62-Portfolio-Company-Operations.md) |
| Capital and financing architecture | Capital envelopes for strategies; nothing on debt, equity partners or lenders | Absent | ADD | [55](55-Acquisition-Financing.md), [72](72-Enterprise-Capital-Allocation.md) |
| Identity architecture | Workload identity federation; operator identity for autonomy changes | Mis-scaled | CONSOLIDATE | [19](19-Identity-Architecture.md) |
| External account architecture | Described in v14.0 section 70; no code | Absent | ADD | [17](17-Account-Management.md) |
| Security architecture | Three layers on the paper boundary; secrets as files; guard hooks | Strong | KEEP | [89](89-Security-Architecture.md) |
| Governance architecture | Rules files, 335 decision records, a 1,584-row register | Strong but overweight | IMPROVE | [90](90-Compliance-Governance.md) |
| Operational architecture | Twenty-two runbooks for a system that has run only in development | Mis-scaled | IMPROVE | [91](91-Observability-SRE.md), [96](96-Improvement-Scheduler.md) |
| Software development architecture | Agent sessions, role agents, hooks, a 16-minute gate | Strong but costly | IMPROVE | [84](84-Autonomous-SDLC.md), [94](94-Development-Efficiency.md) |
| Continuous learning architecture | Lifecycle and learning crates; nothing learns from a scored outcome | Mis-scaled | IMPROVE | [32](32-Continuous-Learning.md) |
| Self-evolution architecture | An evolution crate and v14.0's factory; no judge the author cannot edit | Absent in the form that matters | RESEARCH | [75](75-Autonomous-Evolution.md) |
| Scientific discovery architecture | Evidence types and a trial ledger; no hypothesis register | Absent | ADD | [33](33-Scientific-Discovery.md) |
| Observability architecture | Typed traces, metrics, logs and service objectives; a drain to an external store | Strong, unused | KEEP | [91](91-Observability-SRE.md) |
| Disaster recovery architecture | A runbook and a backup module; no restore has been tested because nothing runs | Mis-scaled | IMPROVE | [92](92-Disaster-Recovery.md) |
| Economic sustainability | A lean-start rule in v14.0; no cost by cause; no income | Absent | ADD | [93](93-FinOps.md), [71](71-Revenue-Generation.md) |
| Mobile management architecture | A responsive portal; a README for a mobile application | Absent | ADD | [95](95-Mobile-Command-Center.md) |

Counts: 9 strong (cloud, network, event-driven, artificial intelligence,
quantum, financial, investment, security, observability), 13 present but
mis-scaled or overweight, 12 absent.

## 6. Controls and authorization

The enterprise view adds one control that no single view can: **separation of
planes by what they may hold**. The table in section 2 of
[102](102-Service-Catalog.md) says, for each plane, what it never holds. The
three that matter most:

| Rule | Why |
|---|---|
| The reader zone holds no secret and no right to act | Everything it reads is hostile until proven otherwise ([89](89-Security-Architecture.md)) |
| The mind and builder zones hold no credential for money, mail or signature | A model that is talked into something can only produce a proposal |
| Only the kernel zone can turn a proposal into an act, and only with the owner's approval for a protected class | The irreversible step has one door ([86](86-Autonomy-Authorization.md)) |

## 7. Cost and value

The cost of enterprise architecture is the cost of keeping thirty-four views
consistent. This set pays it once, by deriving every view from one catalogue
and checking names by script. The value is negative if it becomes a reason to
build all thirty-four. The priority order is in
[107](107-Implementation-Roadmap.md): trust and money views first, run views
at the smallest size, mind views only as far as scoring.

## 8. Validation

- Each view's standing is a judgement with its evidence in the row. It is
  open to challenge and is rescored in [99](99-Architecture-Scorecard.md).
- The three structural rules of section 3 become acceptance tests when the
  authority kernel is built: no path to an external act that does not pass
  it; no second ledger; no service name outside the catalogue.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| The table is read as a build list | Thirty-four parallel efforts | The roadmap orders them, and most are `P2` or `P3` |
| A strong view decays while frozen | A boundary test stops running | Boundary suites always run, whatever is frozen ([80](80-Architecture-Optimization.md)) |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-10 | Do the twenty-two operations runbooks describe the Version A deployment, or the larger one that was planned? Most assume services Version A will not run | The session that builds Version A | Phase 1 |
