# 106 — Repository Structure

Every crate in the workspace, measured and classified, and where the new
work goes. The services these crates implement are in
[102](102-Service-Catalog.md); why the checks are tiered is argued in
[80](80-Architecture-Optimization.md).

**The classes decide when tests run, not who may work where.** This
document first proposed freezing the `DORMANT` crates. The owner declined
that on 2026-12-30: the breadth is intentional, and unlinked crates are to
be connected, not retired. Every crate below is open to work.

## 1. Verdict

- **Seventy-nine crates, 1,413,248 lines, and the breadth is structurally
  coupled.** The kernel links 50 other crates. The command-line binary
  links 64 of the 78 others [V]. The cost of a change cannot be cut by
  leaving crates out of the build; it can be cut by choosing which tests
  run on which change.
- **Five crates are named in no other crate's manifest** [V]:
  `qip-frontier-ai`, `qip-money-engine`, `qip-ingest-fabric`,
  `qip-quantum-profit` and `qip-web-trust`. They build, their own tests
  pass, and no program contains them. That includes the model gateway and
  the simulated books. "Implemented and tested" has been true of them
  without "used". There were seven until pull request 370 connected
  `qip-daily-mandate` and `qip-release-assurance` on 2026-12-30 [V].
- **Three classes, by test schedule.** `CORE`: 18 crates that the new work
  touches. `SUPPORT`: 45 that the nightly paper cycle needs. `DORMANT`: 16
  that Version A does not run. Class `IMPROVE` for the structure, priority
  `P0`: this is the cheapest change in the set.
- **Nothing is deleted and nothing is closed.** Dormant means its tests run
  when it is touched and on a schedule, not on every pull request.
- **Four new crates, and a test that holds the number.** Acquisition work
  goes into `qip-private-markets`, which merged on 2026-12-30. The whole new
  mission is planned at under 5% of the lines already present.

## 2. What exists today

| Area | Path | Measured |
|---|---|---|
| Rust workspace | `backend/crates/{libs,services,runtime,apps,edge,agents,quant,tests}` | 79 crates; 1,413,248 lines; 13,291 tests |
| Acceptance suites | `backend/crates/tests/qip-acceptance/tests/` | 332 suites |
| Interface | `frontend/portal`, `frontend/landing`, `frontend/packages`; `frontend/mobile` is a README | 75 portal pages |
| Infrastructure | `infrastructure/terraform/modules/` | 35 modules; applied only in development, last healthy on 2026-11-14 |
| Pipelines | `.github/workflows/` | 13 workflows |
| Scripts | `scripts/` | 146 tracked |
| Decisions | `docs/adr/` | 337 records |
| Earlier blueprint and plans | `docs/blueprint/`, `docs/plan/`, `docs/implementation/` | Preserved unchanged |
| This review | `docs/blueprint-v4-second-review/` | 117 documents, four tracking files, `tools/`, `source/` |
| Ownership file | `.github/CODEOWNERS` | Present |

Counts are printed by `tools/measure.py` for the tree after pull request 370,
read on 2026-12-30.

## 3. Design

### 3.1 The rule

```mermaid
flowchart TB
    C["A crate"] --> Q1{"On the allow-list of the new root, or a shared library the new crates use?"}
    Q1 -->|"yes"| CORE["CORE: tests on every pull request; changes welcome"]
    Q1 -->|"no"| Q2{"Linked by the kernel, or one of the four binaries that can run the paper cycle?"}
    Q2 -->|"yes"| SUP["SUPPORT: built always; tests nightly and when touched"]
    Q2 -->|"no"| DOR["DORMANT: tests nightly and when touched"]
    CORE --> B["Boundary suites run on every pull request, whatever changed"]
    SUP --> B
    DOR --> B
```

| Class | May change | Tests run | Leaves the class when |
|---|---|---|---|
| `CORE` | Yes | Every pull request | — |
| `SUPPORT` | Yes | Nightly; and on any change to the crate or to a crate it depends on | A phase in [107](107-Implementation-Roadmap.md) names it |
| `DORMANT` | Yes | Nightly; and on any change to it | A program links it |

Boundary suites always run: the paper-trading boundary, the library
input-output guard, the documentation checks and the infrastructure
contract. They are few, fast and guard properties that any change can
break.

### 3.2 Where new work goes

```mermaid
flowchart LR
    subgraph NEW["Proposed, each behind its own decision record"]
        AUTH["libs/qip-authority"]
        REG["services/qip-registry"]
        ENT["services/qip-enterprise"]
        HQ["apps/qip-hq"]
    end
    subgraph COREX["Existing CORE crates"]
        ACQ["services/qip-private-markets"]
        CORELIB["qip-core, qip-events, qip-financial, qip-storage, qip-evidence, qip-contracts, qip-observability"]
        AI["qip-ai, qip-agents, qip-frontier-ai, qip-cost-router, qip-language-providers"]
    end
    HQ --> AUTH
    HQ --> REG
    HQ --> ACQ
    HQ --> ENT
    REG --> CORELIB
    ACQ --> CORELIB
    ENT --> CORELIB
    AUTH --> CORELIB
    HQ --> AI
    HQ -.->|"never"| KERNEL["runtime/qip-kernel and its 50 crates"]
    JOB["Nightly job: an existing binary runs the paper cycle"] --> KERNEL
```

Other additions to the tree, all proposed:

| Path | Holds | Rule |
|---|---|---|
| `backend/migrations/` | PostgreSQL schema migrations, one per change, forward-only | A table exists only if a document in this set declares it |
| `research/` | The Python sandbox: its own lockfile, no credentials, no network | Its outputs enter the platform only as evidence files (`BP4-D09`) |
| `backend/crate-classes.toml` | The classification, as data the pipeline reads | The mirror of `tools/crate-classes.json` in this folder |

### 3.3 How the tiers are held

| Mechanism | What it does | Where |
|---|---|---|
| Path filters on the gate | A pull request runs `CORE` tests and boundary suites; the rest by class | `.github/workflows/ci.yml` |
| A nightly run | `SUPPORT` and `DORMANT` tests, with failures opened as work | A scheduled workflow |
| An acceptance test on the new root's dependencies | Fails if `qip-hq` links a crate off its allow-list | `qip-acceptance` |
| A cap on crate count | Fails if the workspace passes 83 crates, today's 79 and the four proposed, without a decision record | `qip-acceptance` |
| Ownership | Only the owner approves changes to `qip-authority` | `.github/CODEOWNERS` |
| The local gate | Already runs only what a diff touches | `scripts/validate.sh` |

## 4. Contracts

This document declares no events, paths or tables. Its contracts are
files:

| File | Contract |
|---|---|
| `tools/crate-classes.json` | Every crate on disk has a class; `bp4.py check` fails if one is missing or if this document shows a different class |
| `scripts/dependency-allowlist.txt` | Every third-party package, with the record that admitted it (ADR 0109) |
| `.github/CODEOWNERS` | Who must approve what |
| `backend/Cargo.toml` | The workspace members; the source of the crate count |

## 5. Brief coverage

The brief asks for service boundaries and dependencies, and for the audit
to say what is unnecessary, redundant or overengineered. The table is
measured by `bp4.py crates`; the class of each crate is checked by
`bp4.py check`. Line counts are a snapshot of 2026-12-30.

`Kernel links it` says whether the crate is in the kernel's dependency
closure. `Crates that depend on it` counts direct dependents; zero for a
library means no program contains it.

<!-- crates:begin -->
| Class | Crates | Lines | Share of lines | Tests |
|---|---|---|---|---|
| CORE | 18 | 398,052 | 28.2% | 4,533 |
| SUPPORT | 45 | 769,711 | 54.5% | 6,859 |
| DORMANT | 16 | 245,485 | 17.4% | 1,899 |
| All | 79 | 1,413,248 | 100.0% | 13,291 |

| Binary | Workspace crates it links |
|---|---|
| `qip-api` | 54 |
| `qip-cli` | 64 |
| `qip-deepbrain` | 56 |
| `qip-edge-node` | 26 |
| `qip-fabricd` | 13 |
| `qip-fastbrain` | 53 |
| `qip-ledgerd` | 10 |
| `qip-web` | 0 |

**CORE**

| Crate | Group | Lines | Tests | Kernel links it | Crates that depend on it | Disposition | Service | Note |
|---|---|---|---|---|---|---|---|---|
| `qip-agents` | libs | 9,342 | 112 | yes | 9 | ADD | svc.know.memory, svc.ai.agents | — |
| `qip-ai` | libs | 11,845 | 126 | yes | 11 | KEEP | svc.ai.gateway | — |
| `qip-compliance` | libs | 7,452 | 96 | yes | 4 | IMPROVE | svc.id.principals, svc.sec.authority, svc.sec.policy, svc.sec.guard | Ceilings move behind the authority kernel |
| `qip-contracts` | libs | 43,081 | 477 | yes | 48 | KEEP | — | Shared vocabulary; 48 crates depend on it, so it changes rarely and carefully |
| `qip-core` | libs | 5,573 | 118 | yes | 76 | KEEP | — | Errors, secrets, hashing; 76 crates depend on it |
| `qip-events` | libs | 14,267 | 141 | yes | 26 | KEEP | svc.obs.audit | — |
| `qip-evidence` | libs | 2,945 | 28 | yes | 3 | KEEP | svc.res.lab | — |
| `qip-financial` | libs | 26,722 | 321 | yes | 26 | KEEP | svc.acct.ledger | Gains distinct types for real and simulated money (`BP4-D14`) |
| `qip-observability` | libs | 8,414 | 82 | yes | 13 | KEEP | svc.obs.telemetry, svc.obs.slo | — |
| `qip-storage` | libs | 20,807 | 220 | yes | 12 | IMPROVE | svc.data.store | Gains a PostgreSQL client only if `OD-19` supersedes ADR 0113 and ADR 0707 (`BP4-D08`); the embedded engine stays for the cycle |
| `qip-cost-router` | services | 4,510 | 32 | yes | 1 | KEEP | svc.ai.gateway, svc.acct.finops | — |
| `qip-data-finder` | services | 25,746 | 253 | yes | 5 | KEEP | svc.data.catalog | — |
| `qip-entity-resolution` | services | 1,582 | 22 | yes | 1 | IMPROVE | svc.know.graph | — |
| `qip-frontier-ai` | services | 4,635 | 32 | no | 0 | KEEP | svc.ai.gateway | The model gateway; named in no other manifest today, so wiring it into the new root is the first use it gets |
| `qip-language-providers` | services | 1,113 | 9 | no | 1 | KEEP | svc.ai.gateway | Provider adapters behind the gateway |
| `qip-private-markets` | services | 995 | 11 | no | 1 | IMPROVE | svc.acq.valuation, svc.acq.financing | Arrived on 2026-12-30: a valuation screen that starts from the debt a business can carry. It takes the other five acquisition services as they are built |
| `qip-release-assurance` | services | 3,816 | 42 | no | 1 | IMPROVE | svc.eng.factory | Evidence bundles and restore verification; the command line links it since 2026-12-30 (`qip release check`) |
| `qip-acceptance` | tests | 205,207 | 2,411 | no | 0 | IMPROVE | — | Split into boundary suites, which always run, and domain suites, which run nightly and when their crate is touched |

**SUPPORT**

| Crate | Group | Lines | Tests | Kernel links it | Crates that depend on it | Disposition | Service | Note |
|---|---|---|---|---|---|---|---|---|
| `qip-investment-agents` | agents | 16,654 | 122 | yes | 3 | IMPROVE | svc.ai.agents | — |
| `qip-api` | apps | 44,166 | 331 | no | 1 | CONSOLIDATE | svc.ctl.command, svc.id.principals | — |
| `qip-cli` | apps | 22,602 | 145 | no | 0 | KEEP | — | The operator command line; a candidate runner for the nightly paper cycle |
| `qip-deepbrain` | apps | 73,999 | 593 | no | 0 | DEFER | — | The central node; its parts stay available to the nightly cycle |
| `qip-fastbrain` | apps | 11,995 | 125 | no | 0 | DEFER | — | The low-latency node; no latency need exists on simulated orders |
| `qip-web` | apps | 4,244 | 37 | no | 1 | CONSOLIDATE | svc.ctl.command | — |
| `qip-orderbook` | edge | 4,354 | 54 | yes | 4 | KEEP | svc.fin.paper | — |
| `qip-sequencing` | edge | 4,310 | 55 | yes | 6 | KEEP | — | Sequence and gap discipline, used by the cycle |
| `qip-strategy` | edge | 4,966 | 52 | yes | 8 | KEEP | svc.sim.backtest, svc.fin.strategies | — |
| `qip-confidential` | libs | 3,272 | 53 | yes | 1 | DEFER | — | Sharing between cells; there is one host |
| `qip-market` | libs | 4,899 | 80 | yes | 17 | KEEP | — | Market structure types |
| `qip-numerics` | libs | 10,274 | 140 | yes | 23 | KEEP | — | Statistics and validation; no new in-tree numerics where the sandbox has a library |
| `qip-peer` | libs | 2,872 | 7 | yes | 2 | DEFER | — | Peer protocol for the cell mesh |
| `qip-portfolio` | libs | 5,442 | 77 | yes | 9 | KEEP | svc.fin.portfolio, svc.acct.ledger | — |
| `qip-quantum` | libs | 7,657 | 81 | yes | 3 | DEFER | svc.qnt.lab | — |
| `qip-risk` | libs | 13,834 | 221 | yes | 12 | KEEP | svc.risk.market | — |
| `qip-tls` | libs | 1,802 | 15 | yes | 4 | RESEARCH | — | In-tree TLS; an audited crate is preferred for anything new (ADR 0109) |
| `qip-transport` | libs | 23,939 | 182 | yes | 20 | RESEARCH | — | In-tree HTTP; decide by ADR whether the new root uses it or an audited crate |
| `qip-quant` | quant | 1,971 | 26 | yes | 4 | KEEP | svc.sim.backtest, svc.fin.strategies | — |
| `qip-desk-ship` | runtime | 2,196 | 16 | no | 3 | KEEP | svc.acct.ledger | — |
| `qip-kernel` | runtime | 219,575 | 1,606 | no | 5 | ADD | svc.ctl.scheduler | The eight-stage cycle; runs as a nightly job; 219,575 lines that Version A does not change |
| `qip-capital` | services | 19,346 | 183 | yes | 3 | IMPROVE | svc.acct.capital | — |
| `qip-capital-fabric` | services | 20,772 | 175 | yes | 3 | IMPROVE | svc.acct.capital | — |
| `qip-chain` | services | 7,769 | 70 | yes | 1 | KEEP | svc.data.ingest | — |
| `qip-daily-mandate` | services | 5,926 | 32 | yes | 1 | CONSOLIDATE | svc.acct.capital | The kernel links it since 2026-12-30 for the daily result (`GET /pnl`). That report is kept; the quota it was first built for ends with `OD-20` (documents 41 and 44) |
| `qip-evolution` | services | 5,320 | 55 | yes | 2 | KEEP | svc.fin.strategies | — |
| `qip-execution-engine` | services | 16,704 | 179 | yes | 6 | KEEP | svc.fin.paper | — |
| `qip-learning-engine` | services | 9,326 | 101 | yes | 3 | KEEP | — | The LEARN stage of the cycle |
| `qip-lifecycle` | services | 10,425 | 82 | yes | 3 | CONSOLIDATE | svc.sec.authority, svc.res.lab, svc.ai.evals, svc.risk.challenge | — |
| `qip-market-ingestion` | services | 41,403 | 441 | yes | 6 | KEEP | svc.data.ingest | — |
| `qip-mesh` | services | 11,200 | 136 | yes | 5 | IMPROVE | svc.data.store | — |
| `qip-opportunity-engine` | services | 4,384 | 51 | yes | 2 | KEEP | svc.fin.strategies | — |
| `qip-optimization-engine` | services | 12,936 | 136 | yes | 2 | KEEP | svc.fin.portfolio | — |
| `qip-portfolio-engine` | services | 2,562 | 36 | yes | 1 | KEEP | svc.fin.portfolio | — |
| `qip-prediction` | services | 6,698 | 73 | yes | 1 | IMPROVE | svc.ai.evals, svc.fin.strategies | — |
| `qip-reasoning-engine` | services | 9,860 | 106 | yes | 2 | KEEP | svc.fin.strategies | — |
| `qip-risk-engine` | services | 3,177 | 54 | yes | 7 | KEEP | svc.risk.market | — |
| `qip-simulation-engine` | services | 17,503 | 158 | yes | 5 | KEEP | svc.sim.twin, svc.sim.backtest | — |
| `qip-streaming` | services | 16,619 | 150 | yes | 3 | KEEP | svc.obs.audit | — |
| `qip-survival` | services | 4,632 | 47 | yes | 1 | CONSOLIDATE | svc.sec.authority, svc.risk.market | — |
| `qip-telemetry-drain` | services | 3,252 | 32 | no | 5 | KEEP | svc.obs.telemetry | — |
| `qip-training` | services | 13,820 | 140 | yes | 3 | DEFER | svc.ai.training | — |
| `qip-treasury` | services | 1,177 | 11 | yes | 1 | KEEP | svc.acct.ledger | — |
| `qip-twin` | services | 7,549 | 59 | yes | 3 | KEEP | svc.sim.twin | — |
| `qip-world-model` | services | 32,328 | 334 | yes | 4 | IMPROVE | svc.know.graph | — |

**DORMANT**

| Crate | Group | Lines | Tests | Kernel links it | Crates that depend on it | Disposition | Service | Note |
|---|---|---|---|---|---|---|---|---|
| `qip-edge-node` | apps | 60,523 | 425 | no | 0 | DEFER | — | The cell binary |
| `qip-fabricd` | apps | 12,577 | 78 | no | 0 | KEEP | svc.obs.audit | — |
| `qip-ledgerd` | apps | 13,276 | 96 | no | 0 | KEEP | svc.acct.ledger | — |
| `qip-arbitrage` | edge | 6,824 | 49 | no | 3 | DEFER | — | Cross-venue payoff paths for the regional cell |
| `qip-edge` | edge | 68,744 | 564 | no | 2 | DEFER | — | The regional cell; Version A has no cell |
| `qip-feature-dag` | edge | 4,047 | 28 | no | 3 | DEFER | — | Incremental features for the cell |
| `qip-peer-link` | edge | 5,062 | 24 | no | 1 | DEFER | — | Peer wire and session for the cell mesh |
| `qip-protocols` | edge | 5,134 | 54 | no | 2 | DEFER | — | Venue protocol decoders |
| `qip-routing` | edge | 11,747 | 131 | no | 3 | KEEP | svc.fin.paper | Order routing for the cell |
| `qip-agency` | services | 19,486 | 180 | no | 2 | DEFER | — | Contracts for a causal action engine; nothing in Version A acts |
| `qip-brokers` | services | 12,739 | 103 | no | 2 | KEEP | svc.fin.paper | The simulated broker, and an order-entry adapter that opens a socket (document 39); linked only by the cell binary and the command line |
| `qip-expansion` | services | 9,410 | 86 | no | 1 | KEEP | svc.res.lab | — |
| `qip-ingest-fabric` | services | 5,670 | 31 | no | 0 | KEEP | svc.data.ingest | Named in no other manifest today |
| `qip-money-engine` | services | 4,718 | 18 | no | 0 | CONSOLIDATE | svc.acct.ledger | Named in no other manifest today. To be connected, not retired: its close, tax and cost rules post through the one model, and its own ledger is not connected (document 44, `BL-023`) |
| `qip-quantum-profit` | services | 2,821 | 19 | no | 0 | DEFER | svc.qnt.lab | Named in no other manifest today; research-only (`BP4-D13`) |
| `qip-web-trust` | services | 2,707 | 13 | no | 0 | IMPROVE | svc.sec.guard | Named in no other manifest today; its checks belong in the guard |
<!-- crates:end -->

Which of the four kernel-linking binaries runs the nightly paper cycle is
not decided here (`Q-53`). Once it is, the other three move from
`SUPPORT` to `DORMANT` with whatever only they link.

## 6. Controls and authorization

| Act | Level |
|---|---|
| Change a `CORE` crate | L3, through the gates |
| Change a `SUPPORT` or `DORMANT` crate | L3, through the gates; its own tests then run on that change |
| Move a crate to a slower class; add a crate | The owner, with a decision record |
| Change `qip-authority`, the classification file, or a boundary suite | L5 |
| Delete a crate | Not proposed anywhere in this set |

## 7. Cost and value

The pull-request gate takes 16 to 17 minutes and about 104 job-minutes
today [V]. `CORE` is 28.2% of the lines; without the acceptance crate it is
under 14%. The saving on the gate is not that whole ratio, because
boundary suites still run and the kernel still builds, and it is not
estimated here: it is the first thing Phase 0 measures. The larger value is
attention: an agent session that is told 61 crates are out of bounds reads
less and breaks less.

## 8. Validation

- `bp4.py check` proves every crate on disk is classified and that this
  document shows each in its class.
- Phase 0 exit: the gate's time and job-minutes before and after the path
  filters, quoted from the pipeline, and a week of nightly runs with no
  failure that the pull-request path would have caught.
- Mutation check for the tiers themselves: break a `SUPPORT` crate on a
  branch and confirm the nightly run fails and opens work.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| A `SUPPORT` crate rots unseen | The paper cycle breaks weeks later | Nightly tests; a change to any dependency runs dependents |
| The classification file drifts from the tree | A new crate escapes the rule | The check fails on an unclassified crate |
| Path filters hide a cross-crate break | A defect merges | Boundary suites always run; nightly catches the rest within a day |
| "Dormant" is read as "closed" or "deleted" | Loss of working code, or a freeze the owner declined | Nothing is removed and nothing is closed; the class names a test schedule |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-53 | Which existing binary runs the nightly paper cycle in Version A, and what does it link once trimmed? | Engineering, Phase 0 | Phase 1 |
| Q-54 | In what order are the five crates that are still unlinked connected to a program? The owner has decided that they are. The gateway has a use on the first day; the rest need a consumer named first | Engineering | Phase 1 |
