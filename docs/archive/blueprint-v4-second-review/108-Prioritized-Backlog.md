# 108 — Prioritized Backlog

The work behind every phase of [107](107-Implementation-Roadmap.md), written
down to the engineering task: epics, features, user stories and tasks, each
story with an acceptance criterion that can fail. The tables below are
generated from `tools/backlog.txt`; change the source, then run
`bp4.py backlog`.

## 1. Verdict

- **The backlog is 44 epics, 107 features, 110 user stories and 211
  engineering tasks across the twenty-seven phases**, counted by the script
  on 2026-12-30. Every story names who wants it, why, how anyone would know
  it is done, and the autonomy level of the act it delivers.
- **Twenty-nine features are `P0`, and twenty of them sit in Phases 0 to
  2.** The first quarter builds decisions, meters, locks and drills. It
  builds no intelligence at all, and that is the point of the order.
- **Detail falls with distance, on purpose.** Stories for Phases 0 to 4 are
  cut to the size of one agent session. Later phases carry fewer and coarser
  stories, re-cut when the phase's entry criteria are met. Tasks written
  today for work a year away would be fiction with identifiers.
- **Nineteen features are `PX`: designs with no open story** until a
  purchase closes or income covers cost. An idle agent is not a reason to
  start one.
- **This is not the implementation register and does not replace it.** The
  register's 1,584 rows track requirements of earlier blueprints. No row is
  added to it for this set, which is advice (`OD-07`, `BP4-D21`). A finding the
  owner accepts gets its row when it moves into v14.0.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| The implementation register | `docs/blueprint/assessment/`, `docs/blueprint/traceability-matrix.md` | DOCUMENTED | 1,584 rows by requirement: 680 complete, 727 partial, 57 missing [V]. Ordered by source document, not by value or dependency |
| Lane notes and patches from parallel sessions | `docs/blueprint/lanes/` | DOCUMENTED | A record of what was attempted, not a queue of what is next |
| The handoff note | `scripts/handoff.sh` | IMPLEMENTED | Carries one branch's unfinished state between sessions |
| A backlog ordered by phase and priority, with acceptance per story | — | Absent | This document |

## 3. Design

### 3.1 The four levels and the rules

| Level | What it is | Size | Identifier |
|---|---|---|---|
| Epic | An outcome a phase must reach | A few weeks | `EP-phase.n` |
| Feature | One capability, with a priority | A week or two | `FE-phase.n.n` |
| User story | Who wants what and why, with acceptance and a level | One to three sessions | `US-phase.n.n.n` |
| Engineering task | One piece of work an agent session can finish and prove | A session or less | The story's letter: a, b, c |

| Priority | Meaning | Rule |
|---|---|---|
| `P0` | A control or a precondition | Nothing else in the phase starts while one is open |
| `P1` | The phase cannot exit without it | Built in order of position |
| `P2` | Improves the phase's product | May slip to a later phase; the slip is recorded |
| `P3` | Research | Time-boxed, never on the path to an exit |
| `PX` | Not started until an event | No story is opened before the phase's entry criterion |

```mermaid
stateDiagram-v2
    [*] --> Drafted
    Drafted --> Ready: acceptance can fail, files in scope named, level stated
    Ready --> InSession: the owner picks it for the week
    InSession --> Judged: evidence quoted, gates named
    Judged --> InSession: the judge refuses it
    Judged --> Merged: merged at the level its change class allows
    Merged --> Accepted: the owner has used the result
    Drafted --> Dropped: the phase's stop condition is met
    Accepted --> [*]
    Dropped --> [*]
```

- **Ready** means the acceptance criterion is a test that can fail, the
  files in scope are named, the level is stated, and every phase the story
  depends on has exited.
- **Done** is the repository's Definition of Done plus two things: the
  acceptance evidence quoted, and each new test made to fail once on purpose.
- **The level column is the level of the act the story's capability
  performs** ([86](86-Autonomy-Authorization.md)). A story at `L5` changes
  control code or delivers a protected act, so its merge needs the owner.
- **Identifiers come from position in the source file.** New work is added
  at the end of a list, so an identifier cited elsewhere never moves.

### 3.2 The backlog

<!-- backlog:begin -->
| Phase | Epics | Features | Stories | Tasks | `P0` | `P1` | `P2` | `P3` | `PX` |
|---|---|---|---|---|---|---|---|---|---|
| 0 Decide, connect, measure | 3 | 8 | 11 | 28 | 7 | 1 | 0 | 0 | 0 |
| 1 Lean runtime and cost ledger | 3 | 11 | 11 | 28 | 7 | 4 | 0 | 0 | 0 |
| 2 Authority, identity and accounts | 3 | 9 | 9 | 21 | 6 | 2 | 1 | 0 | 0 |
| 3 Sourcing | 3 | 7 | 7 | 14 | 0 | 5 | 2 | 0 | 0 |
| 4 Valuation and document intake | 3 | 7 | 7 | 15 | 1 | 5 | 1 | 0 | 0 |
| 5 Financing model | 2 | 4 | 4 | 8 | 0 | 4 | 0 | 0 | 0 |
| 6 Due diligence and capital allocation | 2 | 4 | 4 | 8 | 0 | 3 | 1 | 0 | 0 |
| 7 Counterparties | 2 | 4 | 4 | 6 | 0 | 0 | 4 | 0 | 0 |
| 8 First revenue experiments | 1 | 3 | 3 | 4 | 0 | 3 | 0 | 0 | 0 |
| 9 Research discipline and sandbox | 2 | 3 | 3 | 6 | 0 | 2 | 1 | 0 | 0 |
| 10 Books and enterprise risk | 2 | 4 | 4 | 8 | 3 | 1 | 0 | 0 | 0 |
| 11 Knowledge and memory | 1 | 3 | 3 | 6 | 0 | 1 | 2 | 0 | 0 |
| 12 Investment research and paper-trading validation | 1 | 4 | 4 | 7 | 1 | 2 | 1 | 0 | 0 |
| 13 Engineering factory and self-healing | 2 | 4 | 4 | 7 | 0 | 3 | 1 | 0 | 0 |
| 14 Continuous learning and model routing | 2 | 4 | 4 | 7 | 0 | 2 | 2 | 0 | 0 |
| 15 Command center | 1 | 3 | 3 | 6 | 0 | 1 | 2 | 0 | 0 |
| 16 Independent readiness review | 1 | 3 | 3 | 5 | 3 | 0 | 0 | 0 | 0 |
| 17 Limited authorized financial operations | 1 | 3 | 3 | 5 | 1 | 0 | 0 | 0 | 2 |
| 18 Portfolio company management | 1 | 3 | 3 | 4 | 0 | 0 | 0 | 0 | 3 |
| 19 Business transformation | 1 | 2 | 2 | 2 | 0 | 0 | 0 | 0 | 2 |
| 20 Mergers and scaling | 1 | 2 | 2 | 2 | 0 | 0 | 0 | 0 | 2 |
| 21 Holding company, exits and recycling | 1 | 3 | 3 | 3 | 0 | 0 | 0 | 0 | 3 |
| 22 Private equity fund evaluation | 1 | 2 | 2 | 2 | 0 | 0 | 0 | 0 | 2 |
| 23 Digital twins | 1 | 1 | 1 | 2 | 0 | 0 | 0 | 0 | 1 |
| 24 Advanced intelligence and quantum research | 1 | 2 | 2 | 2 | 0 | 0 | 0 | 2 | 0 |
| 25 Version B migration | 1 | 2 | 2 | 3 | 0 | 0 | 0 | 0 | 2 |
| 26 Version C migration | 1 | 2 | 2 | 2 | 0 | 0 | 0 | 0 | 2 |
| **All** | **44** | **107** | **110** | **211** | **29** | **39** | **18** | **2** | **19** |

The priority columns count features. A story inherits its feature's priority.

**The `P0` features, in the order they are built.** Nothing else starts while one of these is open in the phase being built.

| Order | Feature | Phase | Stories | What it proves |
|---|---|---|---|---|
| 1 | `FE-0.1.1` Owner decision packet | 0 | 2 | Four records exist, each marked accepted, amended or declined, with a date; the two already answered on 2026-12-30 are linked, not asked again |
| 2 | `FE-0.1.2` Public repository hygiene | 0 | 2 | Either the repository is private, or the identifier scan passes and no purchased file is left in any of the three places, and a note records what history retains and which licence the code carries (`OD-10`, `R-39`) |
| 3 | `FE-0.2.1` Crate classes enforced | 0 | 1 | A fault planted in a core crate stops the pull request; the same fault in a crate on the slow schedule is caught the same night, or at once if the change touches it |
| 4 | `FE-0.2.2` Default path narrowed | 0 | 1 | Job-minutes a pull request fall under the budget set after measurement, with the full suite nightly |
| 5 | `FE-0.3.1` Fitness functions | 0 | 1 | Nine values with dates exist, and a breach opens work |
| 6 | `FE-0.3.2` Measure baseline | 0 | 2 | A baseline table holds a value, a date and the command for each measurable row |
| 7 | `FE-0.3.3` Stop rules dated | 0 | 1 | The checkpoints of [97](97-Failure-Scenarios.md) carry dates and say which one forces a decision (`Q-50`) |
| 8 | `FE-1.1.1` Composition root | 1 | 1 | The root links fewer than twenty crates and not the decision kernel, held by a test |
| 9 | `FE-1.1.2` System of record | 1 | 1 | Migrations apply to an empty store and to a restored backup, and every table carries a tenant column and a class |
| 10 | `FE-1.1.3` Object store | 1 | 1 | A stored object cannot be overwritten, and its hash is its name |
| 11 | `FE-1.2.1` Cost ledger | 1 | 1 | Every model call in a week has an entry, and the total matches the vendor's usage figure within a stated tolerance |
| 12 | `FE-1.2.2` Budgets that stop work | 1 | 1 | A test job over budget is refused, the refusal is a record, and raising a budget needs the owner |
| 13 | `FE-1.2.3` Model gateway wired | 1 | 1 | A search finds no model call outside the gateway, and the root links the gateway crate |
| 14 | `FE-1.3.3` Backup and restore | 1 | 1 | The restore drill passes and its duration is recorded (`F64`) |
| 15 | `FE-2.1.1` Protected list | 2 | 1 | A request of a protected kind without a token is refused, and adding a kind is a code change the owner approves |
| 16 | `FE-2.1.2` Approval tokens | 2 | 1 | Forged, replayed, expired and altered approvals are each refused by their own test |
| 17 | `FE-2.1.3` Three principals | 2 | 1 | A request from an agent principal cannot carry or raise a level above its ceiling, by test |
| 18 | `FE-2.1.4` Key recovery | 2 | 1 | The recovery drill passes (`F47`) |
| 19 | `FE-2.2.1` Passkey sign-in | 2 | 1 | No password path exists (ADR 0038) |
| 20 | `FE-2.3.1` Approvals inbox and stop switch | 2 | 1 | A request is approved on a phone by a signature, and the stop switch halts every job within a minute, by drill, and no restart lifts it |
| 21 | `FE-4.1.2` Tier control for confidential documents | 4 | 1 | A request to send it to another tier is refused, by test (`OD-12`, `R-27`) |
| 22 | `FE-10.1.1` Real and simulated money | 10 | 1 | Code that adds them does not compile |
| 23 | `FE-10.2.1` Limits that fire | 10 | 1 | Each limit has a test that fires it and a mutation that proves the test |
| 24 | `FE-10.2.2` Only tightens alone | 10 | 1 | A loosening without the owner's token is refused, by test |
| 25 | `FE-12.1.1` Replay | 12 | 1 | The replay test passes, and fails when one log record is altered |
| 26 | `FE-16.1.1` Gates with evidence | 16 | 1 | No gate is passed without a quoted line |
| 27 | `FE-16.1.2` Drills | 16 | 1 | Each drill has a result and a time |
| 28 | `FE-16.1.3` Independent security review | 16 | 1 | Findings are recorded and closed, or accepted by the owner |
| 29 | `FE-17.1.3` No outbound path | 17 | 1 | The capability test passes in every release, and the three paper layers are unchanged |

### Phase 0: Decide, connect, measure

| Story | Epic and feature | User story | Acceptance | Engineering tasks | Priority | Level |
|---|---|---|---|---|---|---|
| `US-0.1.1.1` | `EP-0.1` Direction decided / `FE-0.1.1` Owner decision packet | As the owner, I want each of the four open decisions that gate Phase 0 put to me with a default, the cost of waiting and what it unblocks, so that I can decide them in one sitting | Four records exist, each marked accepted, amended or declined, with a date; the two already answered on 2026-12-30 are linked, not asked again | a. Draft the packet from the decision register, one page a decision; b. Claim a decision-record number in the index for each, in its own commit; c. Write each record with its section on what would make it wrong | `P0` | `L5` |
| `US-0.1.1.2` | `EP-0.1` Direction decided / `FE-0.1.1` Owner decision packet | As the owner, I want the non-goals in the working agreement and the vision document amended to match my answer of 2026-12-30, so that no agent reads two missions | The working agreement, the vision document and the product-direction rule agree with ADR 0769, checked by the documentation suite | a. Propose the amended text as a diff for the owner; b. Extend the documentation acceptance suite to compare the stated users and non-goals of the three texts | `P0` | `L5` |
| `US-0.1.2.1` | `EP-0.1` Direction decided / `FE-0.1.2` Public repository hygiene | As the owner, I want nothing public that should not be: the identifiers in at least five tracked files, and purchased template material whose licence forbids redistribution, in `vendor/templates`, the landing site and the portal, so that I can choose between a private repository and a cleaned one | Either the repository is private, or the identifier scan passes and no purchased file is left in any of the three places, and a note records what history retains and which licence the code carries (`OD-10`, `R-39`) | a. Write the one-page choice, with the cost of a private repository (`R-20`); b. Replace the identifiers with placeholders in the files the scan names; c. Add the identifier patterns to the secret scan and prove the scan fails on a planted example; d. List every purchased file in the three places, then move or replace each one | `P0` | `L5` |
| `US-0.1.2.2` | `EP-0.1` Direction decided / `FE-0.1.2` Public repository hygiene | As the owner, I want the abandoned development project closed, or funded on purpose, so that nothing I own holds data, exposes keys or fails every day without anyone having decided it | The owner's check of the console is recorded with a date, and no scheduled workflow fails every day (`OD-11`, `R-45`) | a. Write the three console checks the owner runs, and what each answer means; b. Switch off the publish and drift triggers until Phase 1 needs them; c. Apply the committed review rule, or delete the daily check that looks for it | `P0` | `L5` |
| `US-0.2.1.1` | `EP-0.2` Breadth connected and cheap to keep / `FE-0.2.1` Crate classes enforced | As the developer, I want the crate classification read by the pipeline, so that each crate's tests run when they can catch something, and every crate stays open to work | A fault planted in a core crate stops the pull request; the same fault in a crate on the slow schedule is caught the same night, or at once if the change touches it | a. Commit the classification where the pipeline reads it; b. Add the acceptance test that every crate on disk is classified; c. Add the path filter by class, and mutation-verify both directions | `P0` | `L4` |
| `US-0.2.2.1` | `EP-0.2` Breadth connected and cheap to keep / `FE-0.2.2` Default path narrowed | As the developer, I want the default pull-request path to run the core crates and the boundary suites only, so that a change costs minutes, not a quarter of an hour | Job-minutes a pull request fall under the budget set after measurement, with the full suite nightly | a. Classify the 332 acceptance suites as boundary, text scan or other (`Q-56`); b. Split the workflow into the default path and a nightly full run; c. Record job-minutes before and after | `P0` | `L4` |
| `US-0.2.3.1` | `EP-0.2` Breadth connected and cheap to keep / `FE-0.2.3` Session start reduced | As the developer, I want a session to open with less context, so that more of its budget is work | Input tokens to open a session are measured before and after, against 117,072 | a. Measure what each loaded file contributes; b. Move reference material behind path-scoped rules | `P1` | `L3` |
| `US-0.3.1.1` | `EP-0.3` Baselines recorded / `FE-0.3.1` Fitness functions | As the owner, I want the nine fitness functions of [80](80-Architecture-Optimization.md) measured weekly, each with a budget, so that drift is seen in the week it happens | Nine values with dates exist, and a breach opens work | a. Implement each function as a command that prints a number; b. Schedule the weekly run and write the values to a record | `P0` | `L2` |
| `US-0.3.2.1` | `EP-0.3` Baselines recorded / `FE-0.3.2` Measure baseline | As the owner, I want every measure in [98](98-Performance-Metrics.md) that can be measured today given a dated value, so that a later claim of improvement has something to be compared with | A baseline table holds a value, a date and the command for each measurable row | a. List which measures are measurable now; b. Record each value with its command | `P0` | `L2` |
| `US-0.3.2.2` | `EP-0.3` Baselines recorded / `FE-0.3.2` Measure baseline | As the owner, I want the last three months of real cost across every account in one total, so that the budget starts from a fact | A total exists with its sources (`Q-25`) | a. Give the owner the list of accounts and statements to read; b. Enter the totals as real cost entries once the ledger exists | `P0` | `L5` |
| `US-0.3.3.1` | `EP-0.3` Baselines recorded / `FE-0.3.3` Stop rules dated | As the owner, I want the stop rules written with dates before work starts, so that stopping is a decision already made | The checkpoints of [97](97-Failure-Scenarios.md) carry dates and say which one forces a decision (`Q-50`) | a. Draft the dated checkpoints, counted from the first day of Phase 1; b. Add them to the footer of the weekly digest | `P0` | `L5` |

### Phase 1: Lean runtime and cost ledger

| Story | Epic and feature | User story | Acceptance | Engineering tasks | Priority | Level |
|---|---|---|---|---|---|---|
| `US-1.1.1.1` | `EP-1.1` The lean process / `FE-1.1.1` Composition root | As the developer, I want one always-on process built from an allow-list of crates, so that it builds fast and a person can read it | The root links fewer than twenty crates and not the decision kernel, held by a test | a. Decide the allow-list (`Q-07`) and the HTTP stack (`Q-55`) in a decision record; b. Create the root: configuration read once and refused if invalid, ports bound and storage proven writable before it reports healthy; c. Add the manifest test and mutation-verify it by linking the kernel | `P0` | `L4` |
| `US-1.1.2.1` | `EP-1.1` The lean process / `FE-1.1.2` System of record | As the developer, I want the store that `OD-19` chose, with migrations, so that every new record has one home | Migrations apply to an empty store and to a restored backup, and every table carries a tenant column and a class | a. Write the client decision record if a new client crate is needed (ADR 0109); b. Create the migration runner and the first schemas of [105](105-Database-Design.md); c. Add the outbox and the envelope reuse (`Q-57`) | `P0` | `L4` |
| `US-1.1.3.1` | `EP-1.1` The lean process / `FE-1.1.3` Object store | As the developer, I want raw documents stored immutably under their content hash, so that the raw layer outlives every schema | A stored object cannot be overwritten, and its hash is its name | a. Implement put-once storage with hash naming; b. Test that an overwrite is refused | `P0` | `L3` |
| `US-1.2.1.1` | `EP-1.2` Money metered / `FE-1.2.1` Cost ledger | As the owner, I want every model call, job and bill recorded as a cost entry, so that I know what a thing costs before I ask for more of it | Every model call in a week has an entry, and the total matches the vendor's usage figure within a stated tolerance | a. Meter at the gateway: tokens by tier, cache reads and writes, batches; b. Enter infrastructure and subscription costs monthly from statements; c. Reconcile the week's total against the vendor's figure | `P0` | `L2` |
| `US-1.2.2.1` | `EP-1.2` Money metered / `FE-1.2.2` Budgets that stop work | As the owner, I want a job refused when it would cross its budget, so that a month cannot cost three | A test job over budget is refused, the refusal is a record, and raising a budget needs the owner | a. Implement the budget check before dispatch; b. Record refusals as events; c. Mutation-verify by removing the check | `P0` | `L5` |
| `US-1.2.3.1` | `EP-1.2` Money metered / `FE-1.2.3` Model gateway wired | As the developer, I want every model call to go through the one gateway, by price tier, so that no key or price is scattered through the code | A search finds no model call outside the gateway, and the root links the gateway crate | a. Link the existing gateway crate into the root; b. Make caching and batches the default for work that can wait; c. Add the acceptance test that no other crate opens a model connection | `P0` | `L4` |
| `US-1.3.1.1` | `EP-1.3` Operable / `FE-1.3.1` Nightly paper cycle | As the owner, I want the existing decision cycle run once a night on paper and recorded, so that the built platform produces evidence instead of waiting | Seven consecutive nights are recorded, each labelled paper trading | a. Choose the binary and where it runs (`Q-53`, `Q-08`); b. Record each run's outcome and duration | `P1` | `L2` |
| `US-1.3.2.1` | `EP-1.3` Operable / `FE-1.3.2` Forecast ledger | As the owner, I want every forecast recorded with its horizon, and later with its score, so that confidence is earned | No forecast past its horizon lacks a score, by nightly check | a. Implement the ledger of [11](11-World-Models.md); b. Call the scorer that exists and is not called; c. Add the nightly check | `P1` | `L2` |
| `US-1.3.3.1` | `EP-1.3` Operable / `FE-1.3.3` Backup and restore | As the owner, I want a backup every night that is restored in test, so that a backup never restored is only a hope | The restore drill passes and its duration is recorded (`F64`) | a. Implement encrypted backup to the object store; b. Implement the restore test into a scratch store, comparing row counts and hashes | `P0` | `L2` |
| `US-1.3.4.1` | `EP-1.3` Operable / `FE-1.3.4` Weekly digest | As the owner, I want one message a week with cost, what ran, what failed and what needs me, so that I can run this in the time I have | The digest arrives weekly and every number in it has a record behind it | a. Compose the digest from records only; b. Add the dated stop rules to its footer | `P1` | `L2` |
| `US-1.3.5.1` | `EP-1.3` Operable / `FE-1.3.5` Failure detection inventory | As the owner, I want each failure scenario's detection to exist as a measure or a check, or to be listed as missing, so that no Version A scenario can happen unseen | Every row of [97](97-Failure-Scenarios.md) that applies to Version A names a detection that runs, or has an open story | a. Compare the detection column of the failure register with what the code measures; b. Open a story for each detection that Version A needs and lacks | `P1` | `L2` |

### Phase 2: Authority, identity and accounts

| Story | Epic and feature | User story | Acceptance | Engineering tasks | Priority | Level |
|---|---|---|---|---|---|---|
| `US-2.1.1.1` | `EP-2.1` Authority kernel / `FE-2.1.1` Protected list | As the owner, I want the nineteen protected acts as a closed list in code, so that nothing reaches them by configuration | A request of a protected kind without a token is refused, and adding a kind is a code change the owner approves | a. Write the list as a closed type with no default arm; b. Map every existing gate to it, or record why not (`Q-05`) | `P0` | `L5` |
| `US-2.1.2.1` | `EP-2.1` Authority kernel / `FE-2.1.2` Approval tokens | As the owner, I want my approval to be a signature from my device over the exact request, so that the platform cannot approve for me | Forged, replayed, expired and altered approvals are each refused by their own test | a. Implement signing and verification over the canonical request bytes; b. Add a nonce and an expiry; c. Write the four negative tests and mutation-verify each | `P0` | `L5` |
| `US-2.1.3.1` | `EP-2.1` Authority kernel / `FE-2.1.3` Three principals | As the owner, I want owner, agent and service to be different principals with different ceilings, so that an agent cannot act as me | A request from an agent principal cannot carry or raise a level above its ceiling, by test | a. Implement principals and ceilings; b. Test that a level cannot be raised by its holder | `P0` | `L5` |
| `US-2.1.4.1` | `EP-2.1` Authority kernel / `FE-2.1.4` Key recovery | As the owner, I want a second key kept offline and a tested way to enrol a new one, so that losing a phone does not lock the enterprise | The recovery drill passes (`F47`) | a. Implement enrolment with the offline key; b. Write and run the drill | `P0` | `L5` |
| `US-2.2.1.1` | `EP-2.2` Identity and accounts / `FE-2.2.1` Passkey sign-in | As the owner, I want to sign in with a passkey and nothing else, so that there is no password to steal | No password path exists (ADR 0038) | a. Wire the existing sign-in to the new root; b. Test that a password request is refused | `P0` | `L5` |
| `US-2.2.2.1` | `EP-2.2` Identity and accounts / `FE-2.2.2` Account registry | As the owner, I want every account the enterprise holds listed with its purpose, cost and where its credential lives, so that nothing is paid for or exposed without my knowing | The registry holds references only, and a write containing a credential pattern is refused | a. Create the registry tables and the reference type of [17](17-Account-Management.md) and [20](20-Secrets-Management.md); b. Add the credential-pattern refusal at write, and test it; c. Give the owner the inventory form | `P1` | `L3` |
| `US-2.2.3.1` | `EP-2.2` Identity and accounts / `FE-2.2.3` Read-only mail intake | As the owner, I want alert mail to reach the platform read-only, so that sourcing can use alerts while the platform cannot send | The process holds no send scope, by test | a. Implement intake with a read-only scope ([18](18-Email-Management.md)); b. Classify each message and treat its content as untrusted | `P2` | `L5` |
| `US-2.3.1.1` | `EP-2.3` Oversight / `FE-2.3.1` Approvals inbox and stop switch | As the owner, I want to approve, refuse and stop from my phone, so that control does not depend on being at a desk | A request is approved on a phone by a signature, and the stop switch halts every job within a minute, by drill, and no restart lifts it | a. Add the inbox view over request records; b. Implement stop as a stored state every job checks before it works, read back at start-up; c. Run the stop drill | `P0` | `L5` |
| `US-2.3.2.1` | `EP-2.3` Oversight / `FE-2.3.2` Independent challenge | As the owner, I want every `L4` and `L5` request to carry a challenge written by a role that did not write the request, so that I read the case against before I decide | A request with no challenge, or with one by its own author, cannot be presented | a. Implement the challenge record and the author check of [85](85-Independent-Challenge.md); b. Test both refusals | `P1` | `L4` |

### Phase 3: Sourcing

| Story | Epic and feature | User story | Acceptance | Engineering tasks | Priority | Level |
|---|---|---|---|---|---|---|
| `US-3.1.1.1` | `EP-3.1` Thesis and pipeline / `FE-3.1.1` Thesis | As the owner, I want my acquisition criteria written as a thesis the platform screens against, so that candidates are judged the same way every week | A thesis record states size, sector, geography, price and what disqualifies | a. Build the thesis form and record; b. Version it, so that a change re-screens open candidates | `P1` | `L5` |
| `US-3.1.2.1` | `EP-3.1` Thesis and pipeline / `FE-3.1.2` Company and deal records | As the developer, I want one record per company however many sources mention it, so that the same business is not valued twice | Duplicates across two sources merge, by test | a. Create the company and deal tables of [45](45-Private-Equity-Architecture.md); b. Wire entity resolution with the existing crate | `P1` | `L3` |
| `US-3.2.1.1` | `EP-3.2` Lawful intake / `FE-3.2.1` Source register | As the owner, I want each source to carry its licensing posture and the date its terms were read, before use, so that nothing is collected that the terms forbid | A source without a posture cannot be scheduled (`R-21`, `R-46`) | a. Record posture, terms date and permitted use for each source; b. Refuse scheduling without them, and test the refusal | `P1` | `L5` |
| `US-3.2.2.1` | `EP-3.2` Lawful intake / `FE-3.2.2` Alert intake | As the owner, I want listings from the alerts I set up to become candidate records, so that I do not copy them by hand | A sample of alerts becomes records with source and date, and nothing is fetched from a site whose terms forbid it | a. Parse the alert formats the owner's saved searches produce; b. Mark every field that was inferred | `P1` | `L3` |
| `US-3.2.3.1` | `EP-3.2` Lawful intake / `FE-3.2.3` Public registries | As the owner, I want public registry and statistical facts attached to a candidate, so that a listing's claims meet an outside fact | Each attached fact names its source and date | a. Add the first two registry connectors, inside their published rate limits (`R-23`) | `P2` | `L2` |
| `US-3.3.1.1` | `EP-3.3` Screening / `FE-3.3.1` Scoring and digest | As the owner, I want a weekly ranked digest with reasons, and the declined list with reasons, so that I spend my hour on the best five | Four digests are rated by the owner, and the ranking beats a random order on those ratings | a. Implement the screens as deterministic rules from the thesis; b. Implement the score and its explanation; c. Collect the owner's rating for each candidate | `P1` | `L2` |
| `US-3.3.2.1` | `EP-3.3` Screening / `FE-3.3.2` Value of information | As the owner, I want each source's cost and yield in one ledger, so that I pay only for sources that produce candidates | The ledger shows cost per qualified candidate by source | a. Attribute each candidate to its sources; b. Compute cost and yield weekly | `P2` | `L2` |

### Phase 4: Valuation and document intake

| Story | Epic and feature | User story | Acceptance | Engineering tasks | Priority | Level |
|---|---|---|---|---|---|---|
| `US-4.1.1.1` | `EP-4.1` Documents in / `FE-4.1.1` Intake and classification | As the owner, I want to hand over a document and have it stored unchanged, classified and traceable, so that every figure can be traced to a page | The stored hash matches the upload, and the class is set before any model reads the document | a. Implement upload to the immutable store; b. Classify on intake and record who may read it | `P1` | `L3` |
| `US-4.1.2.1` | `EP-4.1` Documents in / `FE-4.1.2` Tier control for confidential documents | As the owner, I want a confidential document read only by the model tiers I allowed, so that a contract is not broken by a routing default | A request to send it to another tier is refused, by test (`OD-12`, `R-27`) | a. Enforce the allowed-tier list at the gateway; b. Test the refusal and mutation-verify it | `P0` | `L5` |
| `US-4.2.1.1` | `EP-4.2` Figures out / `FE-4.2.1` Extraction with reconciliation | As the owner, I want extracted statements whose totals are checked against their lines, so that a transposed digit is caught by arithmetic | Seeded errors in test documents are caught, and each fact carries its page and line | a. Have the reader return where an amount stands, and let code read it from the document there; b. Reconcile subtotals, totals and the ties between periods; c. Build the seeded-error test set | `P1` | `L2` |
| `US-4.2.2.1` | `EP-4.2` Figures out / `FE-4.2.2` Adjustments | As the owner, I want every add-back as a separate, sourced, challengeable adjustment, so that optimism is visible line by line | An adjustment without a source is refused | a. Implement the adjustment schedule of [49](49-Business-Valuation.md); b. Flag adjustments above a stated share of earnings | `P1` | `L3` |
| `US-4.3.1.1` | `EP-4.3` Valuation / `FE-4.3.1` Deterministic methods | As the owner, I want a value range from the methods of [49](49-Business-Valuation.md), with sensitivities, so that the range moves only when an input does | The same inputs give the same bytes, and three cases reproduce from records alone | a. Implement the methods as pure functions over decimals; b. Write golden-file tests from the worked example; c. Record the engine version on every memo | `P1` | `L2` |
| `US-4.3.2.1` | `EP-4.3` Valuation / `FE-4.3.2` Build or buy | As the owner, I want each case compared with building a competing company, so that I do not pay for what I could build for less | The memo contains the comparison and its assumptions | a. Implement the comparison from the case's own figures | `P2` | `L2` |
| `US-4.3.3.1` | `EP-4.3` Valuation / `FE-4.3.3` Valuation memo | As the owner, I want a memo that states the range, what drives it, what would change it and what is unknown, so that I can decide whether to look further in ten minutes | A memo figure without a source is refused | a. Compose the memo from records; b. Refuse unsourced figures, and test it | `P1` | `L2` |

### Phase 5: Financing model

| Story | Epic and feature | User story | Acceptance | Engineering tasks | Priority | Level |
|---|---|---|---|---|---|---|
| `US-5.1.1.1` | `EP-5.1` Rules as data / `FE-5.1.1` Rule table | As the owner, I want lending programme rules as rows with effective dates and sources, so that a rule change is a data change I can see | A case replays under the rules of any date | a. Load the rules with their sources and effective dates; b. Add a staleness measure for each rule | `P1` | `L3` |
| `US-5.2.1.1` | `EP-5.2` Structures / `FE-5.2.1` Structure and coverage | As the owner, I want each feasible structure with its debt schedule and coverage, so that I see what the debt does before I ask a lender | The worked example of [55](55-Acquisition-Financing.md) reproduces to the cent, and a breach of the coverage or injection rule is flagged | a. Implement schedules and coverage as pure functions; b. Write the golden-file test against the worked example | `P1` | `L2` |
| `US-5.2.2.1` | `EP-5.2` Structures / `FE-5.2.2` Stress | As the owner, I want each structure under falling revenue, rising rates and a lost customer, so that I know the margin before it is tested for real | Each stress shows months of cover and the first covenant to break | a. Implement the stress set; b. Report the weakest case first | `P1` | `L2` |
| `US-5.2.3.1` | `EP-5.2` Structures / `FE-5.2.3` Eligibility as derived values | As the owner, I want my eligibility held as yes or no and a ceiling, and nothing else, so that personal facts never enter the repository or the store | No personal-fact field exists in the schema (`OD-03`) | a. Implement the derived-value form; b. Test that free text is refused in it | `P1` | `L5` |

### Phase 6: Due diligence and capital allocation

| Story | Epic and feature | User story | Acceptance | Engineering tasks | Priority | Level |
|---|---|---|---|---|---|---|
| `US-6.1.1.1` | `EP-6.1` Diligence / `FE-6.1.1` Workplan and findings | As the owner, I want a diligence plan for each case, with findings ranked by severity, so that nothing material is forgotten | A case with an open critical finding cannot be recommended | a. Implement workplans from [50](50-Financial-Due-Diligence.md) to [54](54-Legal-Due-Diligence.md); b. Implement the finding register and the block | `P1` | `L3` |
| `US-6.1.2.1` | `EP-6.1` Diligence / `FE-6.1.2` Adviser hand-off | As the owner, I want a packet an accountant or a lawyer can start from, so that I pay them for judgement, not for assembly | The packet lists documents, facts, open questions and what the platform could not verify | a. Compose the packet; b. Record what the owner sent, to whom and when | `P2` | `L5` |
| `US-6.2.1.1` | `EP-6.2` Capital / `FE-6.2.1` Pools and hurdle | As the owner, I want the eight pools with balances, and a hurdle that includes doing nothing, so that every use of money meets the same test | A proposal shows its return against the hurdle and against the best declined alternative | a. Implement pools and balances as recorded facts ([72](72-Enterprise-Capital-Allocation.md)); b. Implement the hurdle and the comparison ([73](73-Opportunity-Cost.md)) | `P1` | `L5` |
| `US-6.2.2.1` | `EP-6.2` Capital / `FE-6.2.2` Recommendation | As the owner, I want a memo that can say no, and says what would change the answer, so that a refusal is as well argued as an approval | The memo carries the challenge and the allocation test | a. Compose the memo; b. Require the challenge record before presentation | `P1` | `L4` |

### Phase 7: Counterparties

| Story | Epic and feature | User story | Acceptance | Engineering tasks | Priority | Level |
|---|---|---|---|---|---|---|
| `US-7.1.1.1` | `EP-7.1` Research / `FE-7.1.1` Counterparty briefs | As the owner, I want a brief on a seller, broker, lender or investor before I speak to them, so that I arrive prepared | Each claim in a brief has a source | a. Implement counterparty records and briefs ([47](47-Deal-Origination.md)) | `P2` | `L2` |
| `US-7.1.2.1` | `EP-7.1` Research / `FE-7.1.2` Lender and investor fit | As the owner, I want lenders and investors ranked by fit to the case, so that I approach the few that could say yes | The ranking states its criteria and sources | a. Implement the fit criteria of [56](56-Lender-Discovery.md) and [57](57-Investor-Discovery.md) | `P2` | `L2` |
| `US-7.2.1.1` | `EP-7.2` Drafts and log / `FE-7.2.1` Drafts for the owner | As the owner, I want drafts of enquiries and packets, marked as drafts, so that I send my own words, improved | The process cannot send, and investor material is blocked until the counsel flag is set | a. Implement drafts and their review flags; b. Test that no send capability exists | `P2` | `L5` |
| `US-7.2.2.1` | `EP-7.2` Drafts and log / `FE-7.2.2` Contact log | As the owner, I want a log of whom I contacted, when and what was said, so that the record is true although the act was mine | Each entry is made by the owner and carries a time | a. Implement the log; b. Add it to the case timeline | `P2` | `L5` |

### Phase 8: First revenue experiments

| Story | Epic and feature | User story | Acceptance | Engineering tasks | Priority | Level |
|---|---|---|---|---|---|---|
| `US-8.1.1.1` | `EP-8.1` Experiments / `FE-8.1.1` Experiment record | As the owner, I want each income experiment to carry a hypothesis, a cap, a measure and an end date written first, so that I cannot move the goalposts | An experiment without the four cannot start | a. Implement the record and the refusal ([71](71-Revenue-Generation.md)) | `P1` | `L5` |
| `US-8.1.2.1` | `EP-8.1` Experiments / `FE-8.1.2` Route ranking | As the owner, I want income routes ranked by cost to test and by evidence so far, so that I try the cheapest test first | A ranked list gives the evidence class of each claim | a. Rank the routes of [71](71-Revenue-Generation.md) | `P1` | `L2` |
| `US-8.1.3.1` | `EP-8.1` Experiments / `FE-8.1.3` Receipts | As the owner, I want every receipt recorded as real money and reconciled, so that income is a fact in the books | Each receipt ties to a statement line | a. Implement receipt entry; b. Reconcile monthly | `P1` | `L5` |

### Phase 9: Research discipline and sandbox

| Story | Epic and feature | User story | Acceptance | Engineering tasks | Priority | Level |
|---|---|---|---|---|---|---|
| `US-9.1.1.1` | `EP-9.1` Calibrated forecasts / `FE-9.1.1` Calibration | As the owner, I want stated confidence corrected by past accuracy, so that a claimed 80% means 80% | The calibration applied to a forecast is recorded with it | a. Compute calibration for each forecast family; b. Apply it and record the adjustment | `P1` | `L3` |
| `US-9.2.1.1` | `EP-9.2` Sandbox / `FE-9.2.1` Isolated research | As the developer, I want a sandbox with no network and no secrets, so that research code cannot leak or act | A job that tries either fails, by test (`OD-17`) | a. Build the sandbox runner of [33](33-Scientific-Discovery.md); b. Write the two escape tests | `P1` | `L4` |
| `US-9.2.2.1` | `EP-9.2` Sandbox / `FE-9.2.2` Pre-registration | As the owner, I want a hypothesis recorded before its test, so that a result found by searching is labelled as one | A result with no earlier record is labelled exploratory | a. Implement the registry; b. Label results by the order of the records | `P2` | `L2` |

### Phase 10: Books and enterprise risk

| Story | Epic and feature | User story | Acceptance | Engineering tasks | Priority | Level |
|---|---|---|---|---|---|---|
| `US-10.1.1.1` | `EP-10.1` Books / `FE-10.1.1` Real and simulated money | As the developer, I want real and simulated amounts as different types, so that they cannot be added by accident | Code that adds them does not compile | a. Introduce the two types over the existing decimal money type; b. Add the compile-fail test | `P0` | `L4` |
| `US-10.1.2.1` | `EP-10.1` Books / `FE-10.1.2` Double entry and close | As the owner, I want books that close monthly and reconcile to the cost ledger, so that the numbers I decide on are true | Two closes reconcile | a. Implement accounts, entries and the close ([44](44-Financial-Accounting.md)); b. Reconcile to the cost ledger and to statements | `P1` | `L3` |
| `US-10.2.1.1` | `EP-10.2` Enterprise risk / `FE-10.2.1` Limits that fire | As the owner, I want liquidity, leverage, covenant and concentration limits checked before a proposal exists, so that a limit is protection and not decoration | Each limit has a test that fires it and a mutation that proves the test | a. Implement each limit of [42](42-Financial-Risk.md); b. Write the firing test and the mutation for each | `P0` | `L5` |
| `US-10.2.2.1` | `EP-10.2` Enterprise risk / `FE-10.2.2` Only tightens alone | As the owner, I want software able to tighten a limit and never to loosen one, so that a model cannot argue its way to more risk | A loosening without the owner's token is refused, by test | a. Implement the one-way rule; b. Test both directions | `P0` | `L5` |

### Phase 11: Knowledge and memory

| Story | Epic and feature | User story | Acceptance | Engineering tasks | Priority | Level |
|---|---|---|---|---|---|---|
| `US-11.1.1.1` | `EP-11.1` Memory / `FE-11.1.1` Provenance on every item | As the owner, I want each remembered item to carry its source and class, so that memory can be checked | An item without provenance is refused | a. Implement the item record of [26](26-Institutional-Memory.md); b. Refuse, and test the refusal | `P2` | `L3` |
| `US-11.1.2.1` | `EP-11.1` Memory / `FE-11.1.2` Poisoning defence | As the owner, I want fetched text unable to write instructions into memory, so that a web page cannot steer the platform | The injection test set is refused | a. Mark untrusted content by type; b. Build and run the injection test set | `P1` | `L4` |
| `US-11.1.3.1` | `EP-11.1` Memory / `FE-11.1.3` Retrieval evaluated | As the owner, I want retrieval measured on my real questions, so that the index is built only if it helps | Precision on the set is reported beside full-text search | a. Collect the question set; b. Run both and report | `P2` | `L2` |

### Phase 12: Investment research and paper-trading validation

| Story | Epic and feature | User story | Acceptance | Engineering tasks | Priority | Level |
|---|---|---|---|---|---|---|
| `US-12.1.1.1` | `EP-12.1` Proof / `FE-12.1.1` Replay | As the owner, I want a recorded decision rebuilt from the log alone to the same bytes, so that reproducible is a test and not a word | The replay test passes, and fails when one log record is altered | a. Replace the substring assertion with a real replay; b. Mutation-verify by altering one record | `P0` | `L4` |
| `US-12.1.2.1` | `EP-12.1` Proof / `FE-12.1.2` World model persistence | As the developer, I want the world model to survive a restart, so that a restart does not erase what was known | State after a restart equals state before, by test | a. Persist and restore the snapshot | `P1` | `L4` |
| `US-12.1.3.1` | `EP-12.1` Proof / `FE-12.1.3` Pre-registered test | As the owner, I want the cycle's paper results against baselines I chose in advance, so that the verdict is not chosen after the fact | A report exists at the end of the window, whichever way it falls (`Q-67`) | a. Record the plan before the window opens; b. Score after costs against buy-and-hold and the best declined alternative | `P1` | `L5` |
| `US-12.1.4.1` | `EP-12.1` Proof / `FE-12.1.4` Roster by contribution | As the owner, I want agents ranked by scored contribution, and the roster capped, so that I pay for agents that add information | The ranking is recomputed from scores, and an agent under the floor is retired | a. Attribute outcomes to agents ([27](27-Agent-Organization.md)); b. Apply the cap | `P2` | `L4` |

### Phase 13: Engineering factory and self-healing

| Story | Epic and feature | User story | Acceptance | Engineering tasks | Priority | Level |
|---|---|---|---|---|---|---|
| `US-13.1.1.1` | `EP-13.1` Judged change / `FE-13.1.1` Change classes | As the owner, I want each kind of change mapped to a level, so that merge authority is a rule and not a habit | A change to control code cannot merge without the owner's approval, by test | a. Encode the class table of [84](84-Autonomous-SDLC.md); b. Enforce it in the pipeline | `P1` | `L5` |
| `US-13.1.2.1` | `EP-13.1` Judged change / `FE-13.1.2` Protected tests | As the owner, I want tests the author of a change cannot edit, so that passing means something | A change that edits its own protected test is refused | a. Define the protected paths; b. Enforce and test | `P1` | `L5` |
| `US-13.2.1.1` | `EP-13.2` Repair / `FE-13.2.1` Bounded repair loop | As the owner, I want a failing check repaired within a budget, or handed to me, so that repair does not become a spending loop | A repair stops at its budget and reports | a. Implement the loop with a budget and a retry cap ([77](77-Autonomous-Bug-Repair.md)) | `P2` | `L3` |
| `US-13.2.2.1` | `EP-13.2` Repair / `FE-13.2.2` Rollback drill | As the owner, I want a release undone in one step, and practised, so that a bad release costs minutes | The drill passes and its time is recorded | a. Implement rollback for the single process ([83](83-Self-Healing.md)); b. Run the drill monthly | `P1` | `L4` |

### Phase 14: Continuous learning and model routing

| Story | Epic and feature | User story | Acceptance | Engineering tasks | Priority | Level |
|---|---|---|---|---|---|---|
| `US-14.1.1.1` | `EP-14.1` Routing / `FE-14.1.1` Evaluation sets | As the owner, I want a small evaluation set for each of the costliest tasks, so that a tier is chosen by measurement | Three sets exist with scoring rules | a. Build the sets from real work, with the owner's ratings | `P1` | `L3` |
| `US-14.1.2.1` | `EP-14.1` Routing / `FE-14.1.2` Routing by evidence | As the owner, I want each task routed to the cheapest tier that passes its set, so that each dollar buys the most quality | A routing change with no result is refused | a. Implement the routing table as versioned data ([31](31-Model-Routing.md)); b. Refuse unevidenced changes, and test it | `P1` | `L4` |
| `US-14.2.1.1` | `EP-14.2` Learning / `FE-14.2.1` Champion and challenger | As the owner, I want a learning change accepted only if it beats the current one on held-out data, so that the system does not learn its own noise | One change is accepted or rejected with its evidence | a. Implement the held-out comparison of [32](32-Continuous-Learning.md); b. Keep the author away from the evaluation run | `P2` | `L4` |
| `US-14.2.2.1` | `EP-14.2` Learning / `FE-14.2.2` Drift | As the owner, I want to be told when inputs or accuracy drift, so that a quiet decay is seen | A drift alert fires on a seeded shift | a. Implement two drift measures; b. Seed a shift and test | `P2` | `L2` |

### Phase 15: Command center

| Story | Epic and feature | User story | Acceptance | Engineering tasks | Priority | Level |
|---|---|---|---|---|---|---|
| `US-15.1.1.1` | `EP-15.1` Phone first / `FE-15.1.1` First screen | As the owner, I want nine measures on one screen, so that I see the state of the enterprise in a minute | The nine are the owner's choice (`Q-51`) and each reads a record | a. Build the screen from records; b. Run browser tests at a phone's width | `P1` | `L2` |
| `US-15.1.2.1` | `EP-15.1` Phone first / `FE-15.1.2` Views by record | As the owner, I want a view for each record that exists, and none for records that do not, so that no dashboard shows an invented number | Every view names its record | a. Map the dashboards of [95](95-Mobile-Command-Center.md) to records; b. Build those whose records exist | `P2` | `L2` |
| `US-15.1.3.1` | `EP-15.1` Phone first / `FE-15.1.3` Development commands | As the owner, I want to start a story, see its evidence and stop it from a phone, so that development does not need a desk | The commands of [94](94-Development-Efficiency.md) that have a safe meaning work from the mobile app | a. Implement the commands that have a safe meaning; b. Refuse the rest with the reason | `P2` | `L4` |

### Phase 16: Independent readiness review

| Story | Epic and feature | User story | Acceptance | Engineering tasks | Priority | Level |
|---|---|---|---|---|---|---|
| `US-16.1.1.1` | `EP-16.1` Review / `FE-16.1.1` Gates with evidence | As the owner, I want each readiness gate passed or failed with its evidence line, so that ready is a table and not a feeling | No gate is passed without a quoted line | a. Run every gate of [110](110-Production-Readiness.md); b. Compile the report | `P0` | `L5` |
| `US-16.1.2.1` | `EP-16.1` Review / `FE-16.1.2` Drills | As the owner, I want the eight drills run before anything that matters, so that the first failure is a rehearsal | Each drill has a result and a time | a. Run the drills of [97](97-Failure-Scenarios.md): restore, order boundary, injection, key loss, runaway budget, weakened control, lost host, and the stop | `P0` | `L4` |
| `US-16.1.3.1` | `EP-16.1` Review / `FE-16.1.3` Independent security review | As the owner, I want the authority kernel reviewed by a role that did not write it, so that the lock is tested by someone who wants it to fail | Findings are recorded and closed, or accepted by the owner | a. Commission the review; b. Track findings to closure | `P0` | `L5` |

### Phase 17: Limited authorized financial operations

| Story | Epic and feature | User story | Acceptance | Engineering tasks | Priority | Level |
|---|---|---|---|---|---|---|
| `US-17.1.1.1` | `EP-17.1` Real acts recorded / `FE-17.1.1` Decision packet | As the owner, I want each real act put to me as a packet: the act, the reasons, the alternatives, the challenge and what cannot be undone, so that I sign knowing the worst case | No real act is recorded without its packet | a. Compose the packet from the case; b. Require the unwind plan before presentation | `PX` | `L5` |
| `US-17.1.2.1` | `EP-17.1` Real acts recorded / `FE-17.1.2` Recording the owner's act | As the owner, I want to record what I did, with its evidence, as a real entry, so that the books stay true | Each act ties to a statement line | a. Implement the recording form; b. Reconcile within the month | `PX` | `L5` |
| `US-17.1.3.1` | `EP-17.1` Real acts recorded / `FE-17.1.3` No outbound path | As the owner, I want proof that the platform cannot send, pay or place an order, so that a recording tool stays a recording tool | The capability test passes in every release, and the three paper layers are unchanged | a. Keep the capability test in the default path | `P0` | `L5` |

### Phase 18: Portfolio company management

| Story | Epic and feature | User story | Acceptance | Engineering tasks | Priority | Level |
|---|---|---|---|---|---|---|
| `US-18.1.1.1` | `EP-18.1` One company / `FE-18.1.1` Read-only connections | As the owner, I want the company's accounting and bank data read and never written, so that the platform cannot break the business | No write scope exists, by test | a. Implement a read-only connector for each system | `PX` | `L5` |
| `US-18.1.2.1` | `EP-18.1` One company / `FE-18.1.2` Weekly company report | As the owner, I want cash, covenants and plan against actual each week, so that I see trouble a quarter early | Each figure traces to the company's records | a. Implement the report of [62](62-Portfolio-Company-Operations.md); b. Implement covenant headroom forecasts | `PX` | `L2` |
| `US-18.1.3.1` | `EP-18.1` One company / `FE-18.1.3` Hundred-day plan | As the owner, I want the first hundred days as tracked commitments, so that the plan is not forgotten in the first month | Each item has an owner, a date and a state | a. Implement the plan tracker of [61](61-Post-Acquisition-Planning.md) | `PX` | `L3` |

### Phase 19: Business transformation

| Story | Epic and feature | User story | Acceptance | Engineering tasks | Priority | Level |
|---|---|---|---|---|---|---|
| `US-19.1.1.1` | `EP-19.1` Initiatives / `FE-19.1.1` Initiative as experiment | As the owner, I want each improvement run as an experiment with a baseline, so that I keep what pays | No initiative starts without a baseline | a. Implement the initiative record of [60](60-Business-Transformation.md) | `PX` | `L4` |
| `US-19.1.2.1` | `EP-19.1` Initiatives / `FE-19.1.2` Measured value | As the owner, I want the value of each initiative measured by someone other than its proposer, so that savings are real | The measurer is not the proposer, by rule | a. Implement independent measurement | `PX` | `L4` |

### Phase 20: Mergers and scaling

| Story | Epic and feature | User story | Acceptance | Engineering tasks | Priority | Level |
|---|---|---|---|---|---|---|
| `US-20.1.1.1` | `EP-20.1` Add-ons / `FE-20.1.1` Add-on pipeline | As the owner, I want add-on candidates screened as strictly as the first purchase, so that scale does not lower the bar | The same screens apply, by test | a. Reuse sourcing with an add-on thesis ([65](65-Roll-Up-Strategies.md)) | `PX` | `L3` |
| `US-20.1.2.1` | `EP-20.1` Add-ons / `FE-20.1.2` Integration cost | As the owner, I want integration cost inside every case, so that a roll-up is not only arithmetic | A case without it cannot be recommended | a. Implement the integration model of [64](64-Mergers-and-Acquisitions.md) | `PX` | `L4` |

### Phase 21: Holding company, exits and recycling

| Story | Epic and feature | User story | Acceptance | Engineering tasks | Priority | Level |
|---|---|---|---|---|---|---|
| `US-21.1.1.1` | `EP-21.1` Structure and exit / `FE-21.1.1` Consolidation | As the owner, I want consolidated books across entities, so that I see the whole | Consolidation reconciles to each entity | a. Implement entities and consolidation ([67](67-Holding-Company-Management.md)) | `PX` | `L3` |
| `US-21.1.2.1` | `EP-21.1` Structure and exit / `FE-21.1.2` Hold or sell | As the owner, I want a yearly hold-or-sell review for each asset, so that selling is a decision and not a surprise | Each asset has a review with its numbers | a. Implement the review of [68](68-Exit-Strategies.md) | `PX` | `L5` |
| `US-21.1.3.1` | `EP-21.1` Structure and exit / `FE-21.1.3` Recycling | As the owner, I want proceeds returned to the pools by the allocation rule, so that a sale funds the best next use | Proceeds pass through the same allocation test | a. Route proceeds through allocation ([69](69-Capital-Recycling.md)) | `PX` | `L5` |

### Phase 22: Private equity fund evaluation

| Story | Epic and feature | User story | Acceptance | Engineering tasks | Priority | Level |
|---|---|---|---|---|---|---|
| `US-22.1.1.1` | `EP-22.1` Fund research / `FE-22.1.1` Fund memo | As the owner, I want an outside fund judged net of fees against a public-market equivalent, so that I see what illiquidity is paid | The memo shows net figures only | a. Implement the fund cash-flow model of [66](66-Private-Equity-Fund-Investing.md) | `PX` | `L2` |
| `US-22.1.2.1` | `EP-22.1` Fund research / `FE-22.1.2` Commitment pacing | As the owner, I want unfunded commitments counted in my liquidity limit, so that a capital call cannot surprise me | The limit includes them, by test | a. Add commitments to the liquidity limit | `PX` | `L5` |

### Phase 23: Digital twins

| Story | Epic and feature | User story | Acceptance | Engineering tasks | Priority | Level |
|---|---|---|---|---|---|---|
| `US-23.1.1.1` | `EP-23.1` Twins / `FE-23.1.1` Scored twin | As the owner, I want a model of the company's cash that is scored like a forecast, so that I trust it as far as its record | A twin without a score cannot inform a recommendation | a. Implement the cash twin of [34](34-Digital-Twins.md); b. Score it weekly | `PX` | `L3` |

### Phase 24: Advanced intelligence and quantum research

| Story | Epic and feature | User story | Acceptance | Engineering tasks | Priority | Level |
|---|---|---|---|---|---|---|
| `US-24.1.1.1` | `EP-24.1` Research track / `FE-24.1.1` Baseline first | As the owner, I want every advanced or quantum method run beside a classical baseline, so that having used it is never the result | No result is recorded without its baseline | a. Run each method and its baseline on the same instances ([36](36-Quantum-Architecture.md)) | `P3` | `L2` |
| `US-24.1.2.1` | `EP-24.1` Research track / `FE-24.1.2` Yearly verdict | As the owner, I want a yearly note for each method: adopt, keep watching or stop, so that research has an end | Each method has a verdict and a cap | a. Write the note from the records | `P3` | `L5` |

### Phase 25: Version B migration

| Story | Epic and feature | User story | Acceptance | Engineering tasks | Priority | Level |
|---|---|---|---|---|---|---|
| `US-25.1.1.1` | `EP-25.1` Migration / `FE-25.1.1` Parallel run | As the owner, I want the new deployment run beside the old for a week, so that cut-over is uneventful | No difference in records across the week | a. Restore into the managed store; b. Compare records daily | `PX` | `L5` |
| `US-25.1.2.1` | `EP-25.1` Migration / `FE-25.1.2` Staging | As the developer, I want a staging environment, so that a release is tried before it is used | A release passes staging before production | a. Create staging from the existing modules ([87](87-Cloud-Infrastructure.md)) | `PX` | `L4` |

### Phase 26: Version C migration

| Story | Epic and feature | User story | Acceptance | Engineering tasks | Priority | Level |
|---|---|---|---|---|---|---|
| `US-26.1.1.1` | `EP-26.1` Distribution / `FE-26.1.1` Second region | As the owner, I want a second region only when a measured limit needs it, so that cost follows need | The trigger is recorded before any build | a. Record the measured limit | `PX` | `L5` |
| `US-26.1.2.1` | `EP-26.1` Distribution / `FE-26.1.2` Broker behind the outbox | As the developer, I want the outbox moved behind a broker with the same event names, so that consumers do not change | Event names and schemas are unchanged, by test | a. Implement the bridge | `PX` | `L5` |
<!-- backlog:end -->

## 4. Contracts

This document owns no event, path or table. Until Phase 1 the backlog is the
source file under `tools/`. After that the same four levels are held as
records by the improvement scheduler
([96](96-Improvement-Scheduler.md)), which owns their contracts (`Q-68`).

## 5. Brief coverage

| The brief's requirement | Where it is met |
|---|---|
| Generate epics, features, user stories and engineering tasks. | Section 3.2, for every phase of the roadmap; the first table counts each level |
| Develop a phased roadmap. | [107](107-Implementation-Roadmap.md); each section here carries a phase's number and name |
| For each phase include: Acceptance criteria | Stated per story here, and per phase in [107](107-Implementation-Roadmap.md) |

Backlog items that other documents hand to this one:

| From | Item | Where it is |
|---|---|---|
| [97](97-Failure-Scenarios.md) section 8 | A failure whose detection does not exist yet is a backlog item | `FE-1.3.5`, which inventories detection and opens a story for each gap |
| [80](80-Architecture-Optimization.md) | The six optimization moves | `EP-0.2`, `EP-0.3` and `EP-1.1` |
| [02](02-Existing-Architecture-Audit.md) | A reproducibility test that checks for a word | `FE-12.1.1` |
| [08](08-Metacognition.md) | A scorer that exists and is never called | `FE-9.1.1` |

## 6. Controls and authorization

| Act | Level | Note |
|---|---|---|
| Propose a story or a task | `L2` | Any agent, from evidence |
| Accept a story into the phase being built | `L4` | The owner, at the weekly planning |
| Mark a story judged | `L3` | A role that did not write the change |
| Lower a `P0` to anything else, or open a `PX` story | `L5` | The owner. Both are how a control is quietly skipped |
| Change an acceptance criterion after work has started | `L5` | The owner, with the reason recorded |

Financial control: a session spends from the build line of
[93](93-FinOps.md). A story has no budget of its own; the monthly line stops
all of them together.

## 7. Cost and value

- **Unit of cost**: the agent session. Its price is not on record (`R-43`),
  so the backlog is sized in sessions, not dollars.
- **Load of the first three phases** [E]: 70 tasks. If half need a second
  session [A], that is about 105 sessions over the 9 to 14 weeks the roadmap
  gives those phases, or 7 to 12 a week. The owner reads the evidence of
  each, which is where the five to ten hours a week of `Q-65` go.
- **Value**: a story is worth what its phase's product is worth, and only
  when the owner has used the result. Merged and unused counts as nothing,
  which is the lesson of 1,459 implemented rows and none running.
- **Stop condition**: a phase's stop condition drops its open stories. They
  are marked dropped with the reason, never deleted.

## 8. Validation

- `python3 docs/blueprint-v4-second-review/tools/bp4.py check --only backlog` proves that
  every phase of the roadmap has at least one epic, every epic a feature,
  every feature a story with a valid priority, every story an acceptance
  criterion, a valid level and at least one task, and that the tables above
  are what the source file says.
- Each acceptance criterion is written as something a test can refuse. A
  story whose acceptance cannot fail is sent back to Drafted.
- Monthly: stories accepted by the owner against stories merged. A widening
  gap means work is being finished for the pipeline and not for the owner.

## 9. Risks and open questions

| Risk | Consequence | Mitigation |
|---|---|---|
| The backlog grows faster than it is delivered | A second register of 1,500 rows | Stories are added only for the phase being built and the next one |
| `P0` inflation | Everything is a precondition, so nothing is | A `P0` must be a control or a precondition by the table in section 3.1; the count is reported |
| Late-phase stories go stale | Work starts from a wrong description | They are re-cut at phase entry; nothing later than Phase 4 is session-sized today |
| A story is judged done on evidence nobody read | The failure this repository's first rule is written against | The owner's acceptance is a separate state from merged |

| Q | Question | Who answers | Blocks |
|---|---|---|---|
| Q-68 | Once Phase 1 exists, does the backlog stay a file in the repository or move into records behind the portal? | Owner, on a recommendation in [96](96-Improvement-Scheduler.md) | Phase 1 |
| Q-69 | Which acceptance criteria does the owner want to verify personally, and which may the judging role accept alone? | Owner | Phase 2 |
