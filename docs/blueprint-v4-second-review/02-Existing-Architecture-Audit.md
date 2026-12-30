# 02 — Existing Architecture Audit

What exists, measured on 2026-12-30, and a verdict for each component. The
gaps this audit exposes are argued in [03](03-Gap-Analysis.md); the
thirty-four architecture views the brief lists are assessed in
[04](04-Enterprise-Architecture.md); the verdict for each of the 79 crates is
in [106](106-Repository-Structure.md). The audit was made on the tree as it
stood in the morning. Pull request 370 merged the same evening and moved some
figures; every number here is of the tree after it, and section 2.2 shows what
changed.

## 1. Verdict

- **This is one of the most carefully governed codebases a single owner could
  have, and nobody uses it.** 1,413,248 lines of Rust in 79 crates, 13,291
  test functions, 337 decision records, a 1,584-row requirement register, and
  **nothing running today, no income, no real loss** [V]. It ran in a
  development environment, last recorded healthy on 2026-11-14. Every
  capability is at most TESTED. None is verified in production.
- **The rules on paper are stricter than the rules in force.** All 293 merged
  pull requests lack a recorded review, the default branch failed its own gate
  on 51 of 55 runs in December, and two daily checks have never once passed
  [V, section 2.1].
- **The mass is the main risk.** Each new change pays for the whole: 16 to 17
  minutes and about 104 job-minutes of CI per pull request, 117,072 input
  tokens to open a fresh agent session, 1,084 commits in 25 days [V]. Motion
  is very high. Evidence that any of it earns is zero.
- **The platform wrote its own machinery where it could have rented it**: an
  HTTP stack, a storage engine, a message broker, a numerics library, a
  quantum simulator, seven regional cells. These are well made. They are also
  why there is no relational database and why the first line of acquisition
  code arrived only on the day of this audit.
- **The brief's primary new capability has one small beginning.** On the
  morning of the audit no Rust file mentioned debt service, due diligence or
  the lending programme the financing design rests on. That evening one crate
  of 995 lines merged: a valuation screen that starts from the debt a business
  can carry, with a command to run it [V]. Nothing finds a business, reads a
  document or knows a lender. The portal has 75 pages and none for a deal, a
  valuation, a lender or an owned company.
- **The current blueprint is better than the code it sits on.** Blueprint
  v14.0 already says to start lean, to earn before trading, and to stop if
  the evidence says stop. The review's main disagreement with v14.0 is not its
  direction. It is that the repository has not followed it yet, and that its
  small start is still waiting for a signature (section 4.4, `OD-20`).
- **What to keep is clear**: the hash-chained record, the ledger, the risk
  limits, the paper boundary in three layers, the cost router, the licence
  gate on data, and the culture of quoting evidence. They are the assets a
  real enterprise would need and cannot improvise later.

## 2. What exists today, measured

The rows about the tree are printed by one script, which reads tracked files
at a named commit and writes nothing:
`python3 docs/blueprint-v4-second-review/tools/measure.py b7a4db5c`. The other
commands are recorded in [audit-progress.md](audit-progress.md).

| Measure | Value | Class |
|---|---|---|
| Rust source and test lines under `backend/` | 1,413,248 in 2,389 files | [V] |
| Crates | 79: 38 services, 19 libraries, 9 edge, 8 apps, 2 runtime, 1 each of agents, quant, tests | [V] |
| Largest crate | `qip-kernel`: 131,628 source and 87,947 test lines | [V] |
| Test functions | 13,291 | [V] |
| Cross-cutting acceptance suites | 332 files, 201,484 lines | [V] |
| Decision records | 337 files; a status scan finds 261 accepted, 76 proposed and 2 superseded markers (a file can carry more than one) | [V] |
| Markdown under `docs/` | 682 files and 126,631 lines, without this set; 123 of the files are the first review's | [V] |
| Requirement register | 1,584 rows: 680 COMPLETE, 85 DEPLOY-READY, 727 PARTIAL, 57 MISSING, 34 BLOCKED, 1 NEEDS-VALIDATION | [V] |
| Register flags | implemented 1,459; tested 1,404; deployable 210 | [V] |
| Terraform | 35 modules, 32,260 lines | [V] |
| Workflows | 13 files, 8,403 lines | [V] |
| Frontend | 45,705 lines of TypeScript; 75 portal pages; `frontend/mobile` is a README | [V] |
| Scripts | 146 tracked files under `scripts/` | [V] |
| Commit rate | 1,084 commits on `main` visible between 2026-12-06 and 2026-12-30 (a shallow clone) | [V] |
| Pull-request CI | 16 to 17 minutes, about 104 job-minutes | [V] `docs/claude/CLOUD_SESSIONS.md` |
| Fresh agent session | 117,072 input tokens before the first instruction | [V] same file |
| Third-party packages | 42 on the allow-list on 2026-10-17 (a dated figure; recount before quoting) | [V] rules file |
| Deployed services | None today. Deployment is paused by owner decision, and the cloud project behind it has no billing account | [V] `docs/blueprint/README.md`; section 2.1 |
| Income and realized loss | None | [V] blueprint v14.0 |
| Planned running cost | 940 to 1,290 dollars a month in the November plan | [V] `R-31` |

### 2.1 Delivery in practice, from the code host's own history

Read through the code host's interface on 2026-12-30. These are records of
what ran, which no document in the repository holds.

| Measure | Value | Class |
|---|---|---|
| Merged pull requests, 2026-08-31 to 2026-12-30 | 293. None carries a recorded review. Half were open for less than 27 minutes | [V] |
| Rules in force on the default branch | 24 required checks, applied to administrators too; no force push, no deletion; **no review required** | [V] |
| Rules the repository says are in force | `.github/rulesets` also asks for a code owner's approval. It has not been applied. The daily check that looks for it has failed on all 61 of its runs | [V] |
| The gate on the default branch after merging, December | 55 runs, 4 passed, 51 failed. Of the last eleven failures, the code-scanning job accounts for ten | [V] |
| Bringing the development environment up | 66 attempts between 2026-08-24 and 2026-11-14, 13 succeeded. The last log reads "Synced and Healthy" | [V] |
| Building and publishing images | 420 runs, 65 succeeded, the last on 2026-11-14. None of the 112 since then has. Most stop because the gate on the default branch failed | [V] |
| The latest of those, 2026-12-30 | Five images built in 132 job-minutes, then refused by the registry: the cloud project has no billing | [V] |
| The daily check that deployed infrastructure matches its code | 60 runs, none passed. The storage that holds the infrastructure's state answers that its billing account is absent; the oldest sampled refusal is 2026-11-09 | [V] |

Three conclusions follow. First, `OD-11` is mostly answered: with billing
absent, nothing that costs money should be running [E], but data and
identities may remain. Second, a check that always fails is worse than no
check, because it teaches everyone to ignore red. Third, the reviewer role the
rules describe exists in documents and agent prompts and has left no trace on
the changes themselves ([85](85-Independent-Challenge.md)).

### 2.2 What pull request 370 changed

Merged on 2026-12-30 at 20:54 UTC, after this audit was written. Measured by
the same script on the commit before it (`edadd58c`) and on the merge.

| Measure | Before | After |
|---|---|---|
| Rust lines | 1,407,586 | 1,413,248 |
| Crates | 78 | 79: `qip-private-markets`, the valuation screen |
| Test functions | 13,249 | 13,291 |
| Decision records | 335 | 337: ADR 0769 and ADR 0770, the second still proposed |
| Crates that no program contains | 7, with 30,203 lines | 5, with 20,551 lines |
| Files that mention debt service | 0 | 3 |
| An order-entry adapter that would dial any address it was given | Yes | No: it accepts only the egress proxy on its own machine ([39](39-Paper-Trading.md)) |

One figure in the first draft of this audit was wrong and not merely old. It
said 13,299 tests, because it also counted the test marker where a comment or
a string quotes it. The script counts only a line that is the marker.

### 2.3 Terms that appear in the Rust source

A count of files that mention a term, case-insensitive, however the code joins
the words. It is a crude probe, and it is enough to show where the code is and
is not.

| Present | Files | Absent or nearly so | Files |
|---|---|---|---|
| valuation (almost always of instruments) | 326 | due diligence | 0 |
| Spanner | 69 | vector store | 0 |
| acquisition (mostly data acquisition) | 48 | the small-business lending programme, by its initials | 0 |
| knowledge graph | 45 | debt service | 3 |
| capital call | 41 | OpenTelemetry | 3 |
| Redis | 40 | PostgreSQL | 5 |
| BigQuery | 38 | lender | 11 |
| private equity (a class of asset; the phrase itself is in 3) | 26 | double entry | 24 |

## 3. How the audit was done

```mermaid
flowchart LR
    B["Four blueprint editions, read in full"] --> C["Claims: what should exist"]
    R["Register: 1,584 assessed rows"] --> C
    S["Source: crate docs, sizes, term scan"] --> F["Facts: what does exist"]
    T["Tests and CI configuration"] --> F
    I["Terraform, workflows, deploy records"] --> F
    C --> G{"Compare"}
    F --> G
    G --> D["Documented only"]
    G --> M["Implemented"]
    G --> TS["Tested"]
    G --> P["Verified in production: none"]
    D --> V["Verdict per component"]
    M --> V
    TS --> V
    P --> V
    V --> X["Gap analysis in 03"]
```

Limits of the method, stated plainly: the source was sampled by crate
documentation, size and a term scan, not read line by line; no test was run
for this audit, so "tested" means a test exists, not that it passed today;
and the clone is shallow, so history before 2026-12-06 was not seen.

## 4. Component audit

Twenty-two components, each with the seventeen attributes the brief asks for,
in three tables. Classes are the brief's: KEEP, IMPROVE, REPLACE, REMOVE, ADD,
CONSOLIDATE, DEFER, RESEARCH. The eight are all used somewhere below or in
[106](106-Repository-Structure.md); `REPLACE` and `REMOVE` are rare on
purpose, because the rules forbid discarding work without a decision record.

### 4.1 Purpose, current status, strengths, weaknesses, missing capabilities

| # | Component | Purpose | Current status | Strengths | Weaknesses | Missing capabilities |
|---|---|---|---|---|---|---|
| C01 | Decision cycle (`qip-kernel`) | Compose eight stages into one reproducible cycle | Implemented, tested; 219,575 lines in one crate | Reproducible from the log; exact attribution | Size: one crate is 16% of the workspace | A second, lean composition root |
| C02 | Regional edge cells and mesh | Decide near a venue when the centre is unreachable | Implemented, tested; nine crates, 115,188 lines | The cell type cannot be constructed above paper | Built for a latency problem that does not exist while every order is simulated | A venue, by design |
| C03 | Data ingestion and catalogue | Bring the world in under a licence record | Implemented, tested | Licence checked before use (ADR 0157); bitemporal records | No connected live feed in a deployment | Documents, private-company data, mail |
| C04 | Knowledge and world model | Entities, relations, causes, features in two times | Implemented, tested | Bitemporal; point-in-time discipline | In-memory and file-backed; no query language | Companies, people, lenders; retrieval over text |
| C05 | Model gateway and agents | One door to models; a panel of specialists | Implemented, tested; one hosted provider | Budgets and failover; the generalist model cannot link into the fast path | The roster builds 31 agent manifests where the crate's own text says eighteen; contribution is scored only for investment theses and only on simulated outcomes | Evaluation sets; routing by measured quality |
| C06 | Learning, training, evolution | Improve from outcomes | Partly implemented; scoring exists and nothing calls it | Trial ledger; deflated statistics | The loop is open: no test-then-train | The loop itself |
| C07 | Simulation, twin, backtest | Try before acting | Implemented, tested | Walk-forward and purged splits | Simulates markets only | Business and financing scenarios |
| C08 | Quantum | Optimization research, honestly scoped | Implemented on a simulator | A classical baseline every time (ADR 0006) | No demonstrated benefit | Nothing that should be added now |
| C09 | Strategy, portfolio, paper execution | From thesis to a simulated order | Implemented, tested | Typed strategy form; simulated broker | No strategy has passed the proof ladder | A scored public record |
| C10 | Risk and limits | Refuse before an order exists | Implemented, tested | Limits proven able to fire; never routed to a model | The simulated market book only | The owner's real obligations: cash runway, debt service, covenants owed, guarantees, and concentration across every asset |
| C11 | Ledger, treasury, capital | Exact books | Implemented, tested | Double entry; hash chain; one writer | Simulated money only; tax and close types unused | Real entries; a private company's statements |
| C12 | Identity, secrets, authorization | Who may do what | Partly implemented | Federation only; secrets as files; a live ceiling stops the process | No registry of external accounts; approvals spread over three crates | The authority kernel as one small thing |
| C13 | In-tree infrastructure libraries | Transport, TLS glue, storage engine, numerics | Implemented, tested; about 60,000 lines | Small audited surface; proven against published vectors | Maintenance carried by one person; no relational store | A database client |
| C14 | Operator interfaces | See and steer | Implemented: an API, a 75-page portal, a second server-rendered interface, a command line | PAPER TRADING label enforced | Two web interfaces for one operator | Deals, valuations, lenders, companies, approvals inbox |
| C15 | Cloud infrastructure and deployment | Run it | Written and validated; applied only in development, last healthy on 2026-11-14 | Binary authorization; no keys; production refused by workflow | Designed for a cost the platform cannot carry | A lean footprint |
| C16 | Observability | See it run | Implemented; a drain to an external store | Service objectives are typed | Nothing runs, so nothing is observed | Cost by cause |
| C17 | Delivery system | Change it safely | Operating daily | Evidence rule; mutation verification; guard hooks | Cost per change; reliance on one vendor's agent sessions | A judge the author cannot edit |
| C18 | Blueprint, ADRs, register | Say what is intended and what is done | Operating daily | Hash-pinned sources; generated views | 1,584 rows and 337 records to keep true; v14.0 itself is not in the register | Pruning |
| C19 | Acquisition research | Find, value, finance and diligence a business | A first valuation screen, 995 lines, implemented and tested | Starts from the debt a business can carry; refuses lending rules past their last valid day; tries six bad cases; commits nothing | One deal at a time, from a file a person fills in | Finding, documents, diligence, lenders, structures, a pipeline |
| C20 | Portfolio operations and holding company | Run what is owned | **Absent** | — | — | All of it |
| C21 | Account registry and procurement | Know every outside account and what it costs | **Absent** (described in v14.0 section 70) | — | — | All of it |
| C22 | Mobile command center | Decide from a phone | A README | The portal is responsive web | No approval flow | Approvals inbox, stop switch, digests |

### 4.2 Dependencies, integration, limits and failure

| # | Technical dependencies | Business dependencies | Integration requirements | Performance limitations | Scalability constraints | Failure conditions |
|---|---|---|---|---|---|---|
| C01 | Every service crate | A strategy worth running | New domains must not be added to it | Compile and test time | One crate cannot be split cheaply | A change anywhere rebuilds it |
| C02 | Transport, sequencing, protocols | A live venue, which the rules forbid | None until Door 3 | Unknown in production | Seven regions designed, none running | Complexity with no user |
| C03 | Storage, transport, egress proxy | A licence for each source | A document lane; a mail lane | Plain HTTP client needs the proxy in front | One process per source family | A source changes its terms or format |
| C04 | Storage | Entities worth knowing | A relational store | Memory-bound | One node | Stale or poisoned facts |
| C05 | One hosted provider; cost router | A model budget | A second provider only on a measured need | Vendor latency | Vendor limits | Vendor outage; injected instructions |
| C06 | Prediction, lifecycle | Outcomes to learn from | Wire scoring into the cycle | — | — | Learning from false records |
| C07 | Numerics | A decision that simulation can change | Business scenario inputs | Single machine | — | A simulator that flatters |
| C08 | Numerics | None today | None | Simulator size | Qubits simulated | Spending on hardware without the entry test |
| C09 | Risk, ledger, brokers | An edge that survives costs | Advisory tickets, gated | — | — | Overfitting; costs ignored |
| C10 | Ledger, portfolio | A stated risk appetite | Enterprise exposures | — | — | A limit that cannot fire |
| C11 | Event fabric; one writer | Real receipts (Door 2) | Bank and accounting feeds, read-only | One writer by design | A distributed database is planned, not needed | Books that disagree with an account |
| C12 | Secret manager; identity provider | The owner's decisions on authority | Every acting service | — | — | Authority spread so thin nobody can read it |
| C13 | None by design | — | An ADR to admit a database client | Hand-rolled code paths | One maintainer | A flaw in in-tree protocol code |
| C14 | API | An operator | New pages for new planes | — | — | Two interfaces drift apart |
| C15 | A cloud project | A budget | A lean module set | Not measured | Designed far past need | An unowned running resource |
| C16 | Drain, external store | — | Cost attribution | — | — | Silence mistaken for health |
| C17 | CI minutes; agent sessions | The owner's attention | A private test set | 16 to 17 minutes per change | Session limits | An agent editing its own gate |
| C18 | The render tool | The owner's reading time | This review, if accepted | — | Row count | Documents that drift from code |
| C19 | C03, C04, C05, C11, C12 | `OD-01`, `OD-04`, `OD-05` | Mail alerts, registries, documents | — | — | Garbage listings; fraud in statements |
| C20 | C11, C19 | An owned company | Accounting systems, read-only | — | — | Bad data from the company |
| C21 | C12 | Accounts in the owner's name | Providers' own consoles | — | — | An account nobody remembers |
| C22 | C14, C12 | The owner's phone | Hardware-backed approval | — | — | An approval the system could forge |

### 4.3 Economics, security, alternatives, recommendation, priority

Operating expense is what the component costs to run if deployed as designed.
No figure is given where none was measured.

| # | Economic contribution | Operating expenses | Security considerations | Available alternatives | Recommended improvements | Class | Implementation priority |
|---|---|---|---|---|---|---|---|
| C01 | None yet | Compute; high change cost | Composition root reads configuration, services do not | A smaller root for Version A | Leave it whole; add `qip-hq` beside it | IMPROVE | P1 |
| C02 | None; negative as carried cost | Seven regions if deployed [U] | Holds one of the three paper layers: its tests must keep running | A single process | Leave the default build path; keep boundary suites | DEFER | P3 |
| C03 | Enables every decision | Vendor fees where paid [U] | Hostile input; licence breach | Vendor platforms (held, document 100) | Add document and mail lanes; run a market feed only where a decision needs it | IMPROVE | P1 |
| C04 | Enables | Storage | Poisoning | A graph database (held) | Back it with PostgreSQL; add business entities | IMPROVE | P1 |
| C05 | Enables | Tokens, by far the largest variable cost | Injection; data sent to a vendor | A package gateway (refused, `R-24`) | Route by measured quality per dollar; evaluation sets | IMPROVE | P1 |
| C06 | Would compound everything, if closed | Compute | Self-scoring | — | Close the loop before adding learners | IMPROVE | P1 |
| C07 | Avoided losses | Compute | — | A second engine (held) | Add business and financing scenarios | IMPROVE | P2 |
| C08 | None demonstrated (`R-28`) | Simulator only | — | Classical solvers | Hold at research | DEFER | P3 |
| C09 | None yet; evidence says odds are poor (`R-32`) | Compute | Paper boundary | Index exposure and bills | Run one strategy through the whole ladder before adding styles | KEEP | P2 |
| C10 | Capital preserved | — | A looser limit must never be self-granted | — | Extend to enterprise risk | IMPROVE | P1 |
| C11 | Truth, taxes, any sale | Storage | Append only | A commercial ledger for an owned company | Real and simulated types; statement model for private companies | IMPROVE | P1 |
| C12 | Prevents the irreversible mistake | — | The centre of the security design | A full identity platform (held) | Consolidate into a small authority kernel; add the account registry | CONSOLIDATE | P0 |
| C13 | None directly | Maintenance by one person | Hand-written protocol code is a standing risk the decision records already debate | Audited crates under ADR 0109 | No new in-tree protocols; prefer audited crates; admit a database client | RESEARCH | P2 |
| C14 | The owner's leverage | Hosting | Sign-in; no order control | One interface | Make the portal the one interface; add the new planes and the approvals inbox | CONSOLIDATE | P1 |
| C15 | None until something runs | 940 to 1,290 dollars a month as planned (`R-31`) | Strong as written | One machine | Version A footprint; resolve `OD-11` | REPLACE for Version A | P0 |
| C16 | Shortens every outage | Store [U] | Logs must hold no secret | — | Add cost by cause | KEEP | P2 |
| C17 | Makes change safe | CI minutes; subscription [U] `R-43` | Agents cannot reach secrets | Other coding agents (held) | A smaller default path; a judge with private tests | IMPROVE | P1 |
| C18 | Keeps intent and state honest | Reading time | Public repository: `OD-10` | — | Prune; register v14.0 or retire the claim that it governs | IMPROVE | P0 |
| C19 | The brief's primary source of value | Tokens; advisers | Confidential documents (`OD-12`) | Brokers and advisers do this by hand | Build Version A of the plane | ADD | P1 |
| C20 | Value after a purchase | — | Access to a company's systems | Off-the-shelf business software | Design now, build after a purchase is likely | ADD | P2 |
| C21 | Stops waste and lockout | — | The registry is a map for an attacker: classify it | A spreadsheet | Build small, early | ADD | P1 |
| C22 | The owner's minutes | — | Approval must be unforgeable | A native application (not needed) | Extend the portal | ADD | P1 |

Daily profit quota: `REMOVE` for the quota, not for its crate.
`qip-daily-mandate` implements v13.0's daily profit mandate. v14.0 turns the
daily number into a report (section 44.2), but that change waits for the owner,
so the quota is still the rule (section 4.4). Since pull request 370 the kernel
uses the crate for something worth keeping: the day's realised result, after
fees and compute, checked against the books or refused, and served as
`GET /pnl` [V]. The report stays, and the quota should retire
([41](41-Capital-Management.md), [106](106-Repository-Structure.md)).

### 4.4 The four editions of the blueprint

All four were read in full. The interactive diagram that goes with them was
read only as text, because a script draws its contents.

| Edition | Size | What it adds | In force today | Class |
|---|---|---|---|---|
| Master Blueprint v12.0 | 51 pages | The whole catalogue: agents, engines, asset classes, the regional mesh, causal agency | Wherever v13.0 and v14.0 say nothing | KEEP as the catalogue of scope |
| Cloud blueprint v3.0 | 30 pages | Where each part runs: three execution regions, a broker and a cluster in each, and a managed store for each kind of data | The starting placement, until the owner accepts ADR 0768. Two accepted records already narrow it: one node in one region (ADR 0035), and no cluster for services (ADR 0114) | DEFER: the design for scale, entered by the triggers of [87](87-Cloud-Infrastructure.md) |
| Master Blueprint v13.0 | 950 lines | The Money Engine and its eight profit centres, worldwide ingestion, twelve invariants, the daily profit mandate | All of it, the daily target and its quota included, until the owner accepts ADR 0768 | IMPROVE: keep the cost accounting, the invariants and the daily close; end the quota |
| Master Blueprint v14.0 | 2,041 lines | Real money through four doors, income before trading, five locks, a small start, stop rules | It governs scope and architecture (ADR 0769), except its list of replacements and its doors | KEEP as the governing text |

Side by side, they show eight things that the newest edition alone does not.

1. **The small start is not in force, and neither is the end of the daily
   quota.** v14.0 says both (sections 58.3 and 44.2). Its section 44.3 lists
   them among thirteen older statements it replaces, and ADR 0769 decision 5
   holds every row of that list until the owner accepts ADR 0768. That record
   also changes six powers of the system, and one of them lets it release its
   own tested changes. Two harmless rows are waiting behind those six. `OD-20`
   asks to accept the two alone.
2. **Earning from a customer is blocked.** v13.0 section 34.7 marks outside
   customers as blocked "until the owner records a decision that permits it", and
   the working agreement excludes them. v14.0 wants income first and puts it
   behind two doors that open together: selling, and real books. The answer of
   2026-12-30 kept every engine and opened no door. `OD-21` asks for the first
   route.
3. **A small business may be bought only from 250,000 dollars of capital.**
   That is v14.0's last stage (section 47.1, way P13). Its second lock also
   forbids the guarantee a lender asks for. The brief wants a purchase with
   little of the buyer's own money, and the example in
   [55](55-Acquisition-Financing.md) needs 42,099 dollars. Both texts cannot be
   followed at once. `OD-02` now asks about both rules.
4. **A language model may not supply a number.** v13.0 says so (invariant I3),
   it is in force, and the code holds it: a model's answer has no numeric kind
   of field, and a number in one is refused
   (`backend/crates/libs/qip-ai/src/language.rs`) [V]. The first draft of this
   set had a reader that returned amounts from documents, and it could not have
   been built. The reader now says where an amount stands, and code reads it
   there ([50](50-Financial-Due-Diligence.md) section 3.3).
5. **One phase number means several things.** Phase 16 is "Meta-Intelligence"
   in the cloud blueprint, "First dollar" in v14.0, "Global and multi-region
   expansion" in the owner's delivery plan and the readiness review in this
   set. v12.0 and the cloud blueprint both count from 0 to 10 for different
   work. The delivery plan is the plan of record, so new text should use its
   numbers only, with a `D` in front, as [107](107-Implementation-Roadmap.md)
   does.
6. **"COMPLETE TARGET" appears 93 times** in the three older editions and not
   once in v14.0 [V]. Ten of those targets are scored one by one against the
   register, and two of the ten are complete [V]. v12.0 gave the warning
   itself: building everything at once "would produce an impressive diagram and
   an untestable system" (section 30).
7. **Buying a company to run it is new.** The older editions know private
   equity, credit and funds as things to hold: commitments, calls, marks,
   lock-ups (v12.0 sections 9.1 and 12). None has a seller, a lender to the
   buyer, or a company to run.
8. **One line crosses the paper boundary.** The cloud blueprint gives `prod`
   the purpose "Live bounded execution" (section 24). The rules files outrank
   it, ADR 0099 records the conflict, and nothing in this set relies on it.

The cloud blueprint also asks for a PostgreSQL-compatible store for operational
records (section 9), which is what `OD-19` is about, and calls one database for
everything an anti-pattern (section 28), which
[105](105-Database-Design.md) section 7 answers.

## 5. The four truths, by component

| Component | Documented | Implemented | Tested | Verified in production |
|---|---|---|---|---|
| C01 to C11, C13, C14, C16, C17, C18 | Yes | Yes | Yes | **No** |
| C12 | Yes | Partly | Partly | **No** |
| C15 | Yes | Written, validated, applied in development | Contract suites; a healthy development environment on 2026-11-14 | **No**: never in production, and development is down (`OD-11`) |
| C19 | The brief; v14.0; the first review; this set | One valuation screen | Yes, for that screen | No |
| C20 | Only in the brief and, as one line, in v14.0 (way P13) | No | No | No |
| C21 | v14.0 section 70 | No | No | No |
| C22 | The brief; a README | No | No | No |

The register's own flags agree: 1,459 rows implemented, 1,404 tested and 210
deployable, with nothing deployed [V]. A reader who sees "680 COMPLETE" should
read it as "680 rows whose code and tests exist", not as 680 things that work
in the world.

There is a fifth truth the register does not track: **composed**. Five
crates, 20,551 lines together, are named in no other crate's manifest:
`qip-frontier-ai` (the model gateway), `qip-money-engine` (the simulated
books and close), `qip-ingest-fabric`, `qip-quantum-profit` and
`qip-web-trust` [V]. They build and their own tests pass, and no binary
contains them. In the morning there were seven; pull request 370 connected
`qip-release-assurance` and `qip-daily-mandate`. The other direction is as
telling: the kernel links 50 other crates and the command-line binary 64 of
the other 78, so almost nothing can be built without almost everything. Both facts are measured in
[106](106-Repository-Structure.md) by `bp4.py crates`.

## 6. Controls and authorization

This document is an inspection and changes nothing. Two findings concern
controls and are raised to the owner rather than acted on:

- **Public identifiers.** Two files at the repository root carry a phone
  number, a billing identifier, an organization name and project identifiers,
  and one of them asserts a waiver of per-action approval that the rules
  files outrank. The values are not repeated here. Decision `OD-10`.
- **A development environment nobody has formally closed.** Its cloud project
  has no billing account, so it should cost nothing now [E]. No run of the
  teardown followed the last bring-up, so what it still holds is unknown.
  Decision `OD-11`.

## 7. Cost and value

The audit's economic finding in one line: **the platform's carrying cost is
real today and its income is zero, so every month in which nothing is
switched on that could earn lengthens the distance to break-even.** The
arithmetic is in
[93](93-FinOps.md); the evidence about the odds of the income routes is in
[112](112-Research-References.md) (`R-16`, `R-17`, `R-32`).

## 8. Validation

- Every [V] figure in section 2 can be reproduced with the commands in
  [audit-progress.md](audit-progress.md).
- The term scan is reproducible: the script prints it. An earlier version
  counted one mention of the lending programme, which was a stock ticker that
  contains its initials. The script matches them only as a word.
- The component verdicts are judgement. They are open to challenge through
  [85](85-Independent-Challenge.md), and the register of what the owner must
  decide is [decision-register.md](decision-register.md).

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| The audit sampled, it did not read every line | A verdict may be wrong for a crate | Each verdict is revisited by the session that next works on the crate |
| "Tested" was not re-run | A test may be failing today | The nightly full run in [80](80-Architecture-Optimization.md) is the standing evidence |
| The shallow clone hides history | Trends before December are unknown | Stated wherever a rate is quoted |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-01 | Billing is absent on the project that held the development environment. Did the owner close it on purpose, and what data, keys and identities are still in it? | Owner, from the cloud console | Phase 0 |
| Q-02 | Should v14.0 enter the requirement register now that ADR 0769 makes it the governing blueprint? | Owner | Phase 0 |
| Q-03 | Which of the 76 proposed decision records are still wanted? An unaccepted record is a design nobody has agreed to | Owner, in a pruning session | Phase 1 |
