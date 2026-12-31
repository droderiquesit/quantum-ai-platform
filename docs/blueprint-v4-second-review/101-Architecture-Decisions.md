# 101 — Architecture Decisions

The twenty-five decisions this review makes, each in the form of a
decision record: context, decision, alternatives rejected, consequences
and what would make it wrong. The one-line register is the
[decision register](decision-register.md); open questions are in
[113](113-Open-Questions.md).

## 1. Verdict

- **None of these is a decision record yet, and this document allocates
  no number.** The owner answered that this set is advice (`OD-07`). A
  decision here becomes an ADR in `docs/adr/` only after the owner accepts
  that decision, with its number claimed in the shared index first, as the
  repository's own rule requires.
- **Four of the twenty-five restate rules that already bind**
  (`BP4-D01`, `D02`, `D13`, `D14`). Twenty-one are proposals.
- **Three proposals depart from accepted records** (`D08` from three of
  them, `D09`, `D19`), and three more from blueprints of record and a
  proposed record (`D03`, `D04`, `D25`). They are listed in section 3.2 and none
  takes effect without a superseding record.
- **The decisions that matter most are subtractions**: one process
  (`D04`), tiered checks (`D05`), research before action (`D06`),
  deterministic first (`D07`), and a budget that stops work (`D11`).
- **What should not be done:** treat this document as authority. The
  precedence in `D01` puts it last.

## 2. What exists today

| Thing | Path | State |
|---|---|---|
| 337 decision records, most with a "what would make this wrong" section | `docs/adr/` | DOCUMENTED |
| The rule that a number is claimed in the shared index before the body is written | `.claude/rules/architecture/00-boundaries.md` | DOCUMENTED; it exists because six parallel sessions once took the same number |
| Owner decision records by date | `docs/blueprint/owner-decisions-*.md` | DOCUMENTED |
| Standing product decisions reopened only by ADR | `.claude/rules/10-product-direction.md` | DOCUMENTED |

## 3. Design

### 3.1 How a review decision becomes binding

```mermaid
flowchart TB
    R["Review decision, PROPOSED here"] --> O{"Owner accepts this decision?"}
    O -->|"no"| F["Stays a filed review; binds nothing"]
    O -->|"yes"| C{"Departs from an accepted record?"}
    C -->|"no"| N["Claim a number in the index; write the ADR"]
    C -->|"yes"| S["Write a superseding ADR that names the clause it amends"]
    S --> OD["Owner decision recorded by date"]
    OD --> N
    N --> REG["Register rows only for what was accepted (BP4-D21)"]
```

### 3.2 Departures from accepted records

Verified by reading each record's status line on 2026-12-30.

| Decision | Record | Status | What the record says | What superseding it needs |
|---|---|---|---|---|
| `BP4-D08` | ADR 0113 | Accepted 2026-10-11 | The ledger of record moves to Spanner; PostgreSQL rejected for the ledger | `OD-19`; a scope limited to the new domains |
| `BP4-D08` | ADR 0707 | Accepted 2026-11-16 | "no Postgres wire client is admitted"; reopens only by an ADR naming the amendment, a measured need and a monthly ceiling, plus a client ADR | Exactly that route |
| `BP4-D08` | ADR 0638 | Accepted 2026-11-15 | Agents read evidence only from the warehouse, through one gated read-only port | An amendment: the same kind of port on the new store |
| `BP4-D09` | ADR 0001; ADR 0011 (the half that stands) | Accepted | Rust everywhere except the browser | `OD-17`; the sandbox contract in [33](33-Scientific-Discovery.md) |
| `BP4-D19` | ADR 0100 | Accepted 2026-09-25 | The event fabric's first build is an in-tree broker and a single-writer ledger | An ADR stating that new domains use an outbox and the fabric keeps serving the cycle (`Q-57`) |
| `BP4-D03` | Blueprint v14.0 section 45.1; ADR 0768 | Proposed 2026-12-29 | Per-action approval is removed inside the five locks | `OD-16` |
| `BP4-D04` | ADR 0759 | Proposed 2026-12-18 | "No further service is split"; a fourth central service fails until that record is amended | The ADR that admits `qip-hq` amends or declines it |
| `BP4-D04` | Cloud blueprint v3.0 section 3, held in force by ADR 0769 decision 5 | Accepted 2026-12-30 | v14.0's small start waits for ADR 0768. Until then the start is three execution regions, which ADR 0035 and ADR 0114 narrow to one node and no service cluster | `OD-20` |
| `BP4-D04`, `BP4-D08` | Cloud blueprint v3.0 section 28 | In force | One database for every kind of record is an anti-pattern | Nothing for Version A: the reasons are met inside one database ([105](105-Database-Design.md) section 7) |
| `BP4-D25` | Blueprint v13.0 section 34.7, held in force by ADR 0769 decision 5 | Accepted 2026-12-30 | Outside customers are blocked "until the owner records a decision that permits it" | `OD-21`, before the first income test |

Compliant, not departing: [23](23-Data-Architecture.md) keeps world
documents as references because ADR 0180 and ADR 0416 forbid copies;
[15](15-Data-Discovery.md) proposes candidates for a person because
ADR 0157 decides there is no discovery path; and the document reader returns
places and not amounts, because v13.0's invariant I3 and the code refuse a
number from a model ([50](50-Financial-Due-Diligence.md) section 3.3).

### 3.3 The decisions

Each block gives the context, the decision, what was rejected, the
consequence and the evidence that would make it wrong.

**`BP4-D01` Precedence is unchanged** (standing). Rules files, then
accepted ADRs, then the blueprint of record, then this review. Rejected:
letting the newest document win. Wrong if: never; it is what makes the
rest safe to propose.

**`BP4-D02` The paper-trading boundary is kept exactly** (standing,
ADR 0003). No design here adds a venue credential, adapter or path.
Rejected: a "limited live" lane for research. Wrong if: the owner opens a
door in writing by the route ADR 0108 proposes; nothing else.

**`BP4-D03` Five levels are the one authorization vocabulary.**
*Context*: three vocabularies answer "may it do this": six postures in
code, a six-rung ladder in v14.0, five levels in the brief.
*Decision*: L1 to L5 govern every action; a closed protected list sits
in the authority kernel; the postures are kept and mapped to levels by a
test. *Rejected*: keeping three; replacing the postures.
*Consequence*: one answer per action; a mapping test to maintain.
*Wrong if*: an action class appears that needs a sixth level, or the
mapping test cannot be made total.

**`BP4-D04` Version A is one process, one database, one object store,
four new crates at most.** *Context*: 79 crates, one developer, nothing
deployed, no revenue. *Decision*: a new root, `qip-hq`, links three other
new crates, `qip-private-markets` and an allow-list of existing ones, never
the kernel; the paper cycle runs as a nightly job. *Rejected*: extending the
kernel (219,575 lines and 50 crates behind it); microservices; a rewrite; a
second acquisition crate beside the one that arrived on 2026-12-30.
*Consequence*: new work is cheap to change; the kernel is not improved.
*Wrong if*: the new root needs more than twenty existing crates, which
would mean the boundary is not real.

**`BP4-D05` Tier the checks, not the work.** *Context*: the pull-request
gate costs about 104 job-minutes and a session opens at 117,072 tokens.
*Decision*: `CORE`, `SUPPORT`, `DORMANT` say when a crate's tests run;
boundary suites always run. *Rejected*: deleting code; leaving crates out
of the build, which the dependency graph makes impossible; and the freeze
this row first proposed, which the owner declined on 2026-12-30 because
the breadth is intentional.
*Consequence*: a defect in a dormant crate is found within a day, not a
minute. *Wrong if*: the nightly run catches something that then reached
a decision.

**`BP4-D06` Acquisition research before acquisition action.**
*Context*: the brief makes acquisition a primary capability; the tree
has none. *Decision*: the plane reads, computes and drafts; contact,
offers, applications and signatures are the owner's, at L5, recorded by
attestation. *Rejected*: outreach by agents; automated applications.
*Consequence*: the owner's time is the bottleneck, on purpose.
*Wrong if*: never for binding acts; for drafts, if the owner's edit rate
on drafts stays near total, the drafting is not earning its cost.

**`BP4-D07` Deterministic first.** *Context*: coverage, valuation,
eligibility, limits and books have exact answers. *Decision*: those are
code; a model reads, extracts, drafts and criticizes, behind a typed
check. *Rejected*: a model computing a ratio or sizing a position.
*Consequence*: slower to add a rule; every figure reproducible.
*Wrong if*: a deterministic rule set proves unmaintainable against
changing lender rules, measured by re-read failures.

**`BP4-D08` PostgreSQL is the system of record for the new domains.**
*Context*: deals, approvals and pools are relational facts with
constraints; the tree has no relational store, by decision.
*Decision*: recommend superseding ADR 0113's clause and ADR 0707 for the
new domains only, with a ceiling. *Rejected*: the embedded engine for
new domains (one maintainer for a storage engine holding deal records);
Spanner (its smallest size is priced for a workload this is not; the
price was not verified here); a graph or vector store beside it.
*Consequence if declined*: the same contracts as journal projections;
constraints move into code. *Wrong if*: the journal with projections is
shown to carry the acquisition plane with less code than the client and
migrations would cost.

**`BP4-D09` A Python research sandbox.** *Context*: the scientific
libraries the brief lists do not exist in Rust at comparable maturity.
*Decision*: one container, no credentials, no network, evidence files
out only; nothing in it reaches a decision except as a cited artefact.
*Rejected*: porting numerics in-tree; Python inside the money path.
*Consequence*: a second toolchain to keep patched.
*Wrong if*: a sandbox result is ever needed inside a request path.

**`BP4-D10` Lawful channels only.** Inbound mail, official interfaces,
public registries, owner-supplied documents; nothing where terms forbid
it or are unread. *Rejected*: scraping listing sites; a browser signed
in as a person. *Consequence*: thinner sourcing. *Wrong if*: never; a
term that permits more is read and recorded first.

**`BP4-D11` One gateway; a budget stops work.** *Context*: a gateway
exists that no program links. *Decision*: every model call passes it;
routing by task class and measured quality per dollar; one capable
model at lower effort before any cascade; at the cap, work stops.
*Rejected*: a proxy library (one was compromised, `R-24`); per-agent
keys. *Wrong if*: measured quality per dollar favours a cascade on a
real task set.

**`BP4-D12` Value of information governs data spend.** No paid source
without a named decision it should change and a review date.
*Rejected*: exploratory subscriptions. *Wrong if*: a decision class
needs breadth before any single decision can be named; then it is
bought as research, from the research pool, with a stop date.

**`BP4-D13` Quantum is research-only** (standing, ADR 0006). A
classical baseline every time; ADR 0706 keeps the substrate declined
until a note and a ceiling exist. *Wrong if*: a benefit over the
baseline survives replication on a problem the enterprise actually has.

**`BP4-D14` Real and simulated money are different types** (standing,
v14.0 section 58.5). A constraint forbids adding them. *Wrong if*:
never.

**`BP4-D15` Enterprise risk is one plane across every pool, and alone
it can only tighten.** *Rejected*: per-pool risk only; a risk plane
that can loosen a limit. *Consequence*: loosening needs the owner.
*Wrong if*: it blocks an action the owner then approves more than a set
share of the time, which means its limits are miscalibrated.

**`BP4-D16` Eight capital pools; a transfer is L5.** The brief's eight
names; Version A funds three. *Rejected*: one balance; allocation by
percentage. *Wrong if*: the pools never differ in rule, in which case
they are labels and should collapse.

**`BP4-D17` Independent challenge for every L4 and L5 request.**
Author, challenger and authorizer are three principals; with one human,
two are agents with different instructions and the third is the owner
(ADR 0076, proposed, records why a two-person rule cannot be issued).
*Rejected*: self-review. *Wrong if*: challenge findings are never
upheld over a measured period; then it is ceremony and is cut back.

**`BP4-D18` The command center is the existing portal, extended.**
*Rejected*: a native mobile application. *Wrong if*: a measured need
that a responsive page cannot meet, such as an approval that must work
offline.

**`BP4-D19` Events reuse the envelope and hash chain; Version A uses an
outbox.** *Rejected*: the in-tree broker for one process; a managed
broker. *Consequence*: a departure from ADR 0100 for new domains.
*Wrong if*: a second process must read events at a rate the outbox
cannot carry.

**`BP4-D20` Failure first.** A capability names its failure scenarios
and its stop condition before it is built. *Wrong if*: never; the cost
is a page.

**`BP4-D21` No register rows for this set.** The generated matrix here
tracks the brief only, and the set is advice (`OD-07`). *Rejected*: adding
393 rows to a register of 1,584. *Wrong if*: the owner accepts a finding;
then a row is written for that finding.

**`BP4-D22` A confidential document is classified at intake** and read
only by a model tier whose retention terms the owner accepted.
*Rejected*: classifying later; trusting a vendor default.
*Wrong if*: never while a confidentiality agreement binds the owner.

**`BP4-D23` An agent only where judgement over unstructured input is
needed; roster capped; delegation depth one.** *Context*: 31 manifests,
no cap. *Rejected*: an agent per capability. *Wrong if*: a measured task
needs depth two and its cost is bounded.

**`BP4-D24` Design completeness and build readiness are scored
separately.** *Rejected*: one score. *Wrong if*: never; the two diverge
widely today ([99](99-Architecture-Scorecard.md)).

**`BP4-D25` The roadmap is reordered.** Owner decisions and a lean
runtime first; the acquisition research plane before more intelligence
breadth; real financial operations last, by the owner's door only.
*Rejected*: the brief's order, which builds intelligence breadth before
anything earns. *Wrong if*: the owner's mission answer (`OD-01`) puts
acquisitions out of scope; then phases 3 to 7 are removed, not moved.

## 4. Contracts

This document declares no events, paths or tables.

## 5. Brief coverage

| The brief asks for | Where |
|---|---|
| "Treat every existing architectural decision as an unverified proposal" | Section 3.2: where this review disagrees with an accepted record it says so and names the route |
| A decision register | [decision-register](decision-register.md); this document is its reasoning |
| "Do not defend previous architectural decisions simply because you created them" | Section 3.3 gives each decision a "wrong if"; `D08` and the roster count were corrected inside this review |

## 6. Controls and authorization

| Act | Level |
|---|---|
| Propose a decision | L3 |
| Accept a decision; supersede an accepted record | The owner |
| Allocate an ADR number | Claimed in the shared index, in its own commit, before the body |
| Write register rows | Only after acceptance (`BP4-D21`) |

## 7. Cost and value

Twenty-one records to write if all are accepted, about a session each.
The larger cost is the owner's reading time, which is why
[00](00-Executive-Summary.md) orders the owner decisions by what they
unblock.

## 8. Validation

- `bp4.py check --only refs`: every decision cited anywhere is defined
  in the register.
- Each accepted decision's ADR cites its "wrong if" as a measurable
  condition, and [98](98-Performance-Metrics.md) carries the measure.
- A quarterly read of every "wrong if" against the measures.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| A proposal is implemented before it is accepted | An accepted record is overruled by code | `BP4-D01`; the phase gates name the owner decision each waits on |
| Section 3.2 is incomplete | A departure nobody noticed | `Q-63` |
| Twenty-one new records add to 337 nobody rereads | More unread decisions | Each is short, and each retires or amends what it replaces |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-64 | v14.0 is updated in place. Is each accepted finding written there with its own decision record, or are several carried by one? | Owner | Phase 0 |
