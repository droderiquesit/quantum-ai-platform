# 80 — Architecture Optimization

How the architecture is made smaller, cheaper to change and harder to
break, and how it is kept that way by checks instead of intentions. The
crate classes are in [106](106-Repository-Structure.md); technology
choices are in [100](100-Technology-Selection.md); the watch on outside
technology is in [79](79-Technology-Intelligence.md).

## 1. Verdict

- **The architecture is not missing a component. It has too many.**
  Optimization here is subtraction and decoupling, not a new layer. Class
  `IMPROVE`, priority `P0`.
- **Three measured facts set the agenda** [V]. One binary links 61 of the
  other 77 crates. Seven crates, 30,203 lines, are in no program. About
  57,000 lines are in-tree infrastructure (HTTP, TLS, storage, numerics)
  that one person maintains.
- **Six moves, cheapest first, and the first three cost almost nothing**:
  classify and freeze; shrink what an agent session reads at start; split
  the gate by class. Then a new root that does not link the kernel;
  consolidation of duplicates; and a decision on in-tree protocols.
- **No rewrite.** Not into services, not into another language, not into a
  framework. Working, tested code is left alone; new code is kept from
  depending on it.
- **An architecture rule that is not executable is a preference.** The
  repository already holds its best rules as tests. This document adds
  nine fitness functions with a measured value and a budget each.

## 2. What exists today

| Thing | Path | State |
|---|---|---|
| A test that only two named libraries open sockets | `event_fabric_architecture.rs` in `backend/crates/tests/qip-acceptance/tests/` | IMPLEMENTED, TESTED |
| Tests on the paper-trading boundary, the model gateway boundary, the infrastructure contract and the documentation | `paper_boundary.rs`, `model_gateway_boundary.rs`, `terraform_contract.rs`, `documentation.rs`, same folder | IMPLEMENTED, TESTED |
| A dependency allow-list with a reason per package | `scripts/dependency-allowlist.txt`, ADR 0109 | IMPLEMENTED, enforced |
| A local gate that runs only what a diff touches | `scripts/validate.sh` | IMPLEMENTED |
| The pull-request gate | `.github/workflows/ci.yml` | 16 to 17 minutes, about 104 job-minutes [V] |
| A measured session start | `docs/claude/CLOUD_SESSIONS.md` | 117,072 input tokens [V] |
| A cap on crates, a budget on the gate, a root that excludes the kernel | — | Absent |

## 3. Design

### 3.1 The loop

```mermaid
flowchart LR
    M["Measure: nine fitness functions, weekly"] --> W{"One over budget, or a trend worsening?"}
    W -->|"no"| M
    W -->|"yes"| P["Propose one move, with the number it should change"]
    P --> B["Prove it on a branch: before and after, same measure"]
    B --> D{"Moved the number, broke nothing?"}
    D -->|"yes"| A["Adopt through the gates; record the decision"]
    D -->|"no"| R["Reject; record why"]
    A --> M
    R --> M
```

A proposal that cannot name the measure it will move is not an
optimization and is declined.

### 3.2 The six moves

| # | Move | Changes | Measure it should move | Cost | Phase |
|---|---|---|---|---|---|
| 1 | Classify every crate and freeze by class | Process and pipeline only | Crates open to change: 78 to 17 | Hours | 0 |
| 2 | Shrink the session start | Standing instructions load by path; long history moves out of always-read files | Input tokens at start: 117,072 | Hours | 0 |
| 3 | Split the gate by class | Path filters; a nightly and a weekly run; the acceptance crate's 331 suites tagged boundary or domain | Job-minutes per change: about 104 | Days | 0 |
| 4 | A new root that does not link the kernel | `qip-hq` with an allow-list held by a test | Crates the new root links: target under 20, against 52 to 61 for the existing roots | Weeks | 1 |
| 5 | Consolidate duplicates | Three capital crates into one allocator; gates, ceilings and the survival floor behind the authority kernel; one command surface | Crates that answer the same question | Weeks, only when each is next touched | 2 and later |
| 6 | Decide in-tree protocols | An ADR: keep `qip-transport` and `qip-tls` for the existing binaries; an audited crate for anything new | Lines of protocol code one person must keep safe: 25,741 | An ADR | 1 |

Move 5 is done opportunistically. Merging 40,000 lines of tested capital
code for tidiness would spend weeks and change no outcome; it happens when
the enterprise allocator ([72](72-Enterprise-Capital-Allocation.md)) needs
it.

### 3.3 Fitness functions

Each is a command with a number. `Budget` is the value beyond which a
change is refused or work is opened. Where no baseline exists the budget
is set after the first measurement.

| # | Function | Value today | Budget | Enforced by |
|---|---|---|---|---|
| 1 | Workspace crates | 78 [V] | 83: the five proposed and no more | An acceptance test |
| 2 | Crates the new root links | Root not built | Under 20 [A] | An acceptance test on its manifest |
| 3 | Crates the largest binary links | 61 [V] | Not rising | `bp4.py crates`, compared weekly |
| 4 | Library crates no program contains | 7 [V] | Falling to zero: wired or declared dormant | `bp4.py crates` |
| 5 | Job-minutes per pull request | About 104 [V] | Set after move 3 | The pipeline's own record |
| 6 | Input tokens to open a session | 117,072 [V] | Set after move 2 | The session's first result event |
| 7 | Libraries that open a socket | 2, both named [V] | 2 | The existing socket guard |
| 8 | Third-party packages | 42 on 2026-10-17 | Each new one by ADR | `scripts/check-dependencies.sh` |
| 9 | Lines of in-tree protocol code | 25,741 [V] | Not rising | `bp4.py crates` |

### 3.4 What is held, and why holding is the optimization

| Held | Size or count | What would lift the hold |
|---|---|---|
| Regional cells and the peer mesh | Nine edge crates and the cell binary | Real orders with a measured latency need: not before `OD-08`, and not in Version A or B |
| An in-tree event broker and ledger daemon | `qip-fabricd`, `qip-ledgerd` | More than one process that must share events at a rate the outbox cannot carry |
| Thirty-five infrastructure modules | Applied only in development; nothing uses them today | A deployment that needs each one, named |
| The quantum path as a product | `qip-quantum`, `qip-quantum-profit` | A benefit over the classical baseline that survives replication (`BP4-D13`) |
| Seven regional environments | In configuration | A second region's worth of users or data |

Each hold is reversible in a day. That is the point: the work is kept,
and its cost stops being paid on every change.

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.eng.fitness-measured.v1` | `svc.eng.factory` | function id, value, budget, commit | `svc.obs.telemetry` |
| `evt.eng.fitness-breached.v1` | `svc.eng.factory` | function id, value, budget, the change that crossed it | The approvals inbox |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/eng/fitness` | Every function's value, budget and trend | L1 | — |
| `PUT /v1/eng/fitness/{id}/budget` | Set a budget | L3 to tighten; the owner to loosen | budget, reason |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `eng.fitness_function` | id, name, command, budget, enforced_by | `svc.eng.factory` | internal |
| `eng.fitness_value` | function_id, commit, at, value | `svc.eng.factory` | internal |

## 5. Brief coverage

| The brief asks the review to find what is | Finding | Move |
|---|---|---|
| Unnecessary | Seven crates no program contains | 1, and `Q-54` |
| Redundant | Three allocators of simulated capital; ceilings and gates in three places | 5 |
| Overengineered | Cells, a mesh, a broker and 35 modules for simulated orders on no deployment | 1, and section 3.4 |
| Underengineered | No relational store; no cost ledger; no authority kernel as one readable thing | [05](05-Target-Architecture.md) |
| Inefficient | 117,072 tokens to start; about 104 job-minutes a change | 2, 3 |
| Unreliable | In-tree protocol code with one maintainer | 6 |
| Unscalable | Not the system: the person. One developer cannot keep 78 crates current | 1 |
| Technically unrealistic | Operating seven cells and a mesh alone | Section 3.4 |

The brief's technology radar classes apply to architecture as well as to
outside technology. In those terms section 3.4 is the `HOLD` ring, moves
1 to 4 are `ADOPT`, move 6 is `ASSESS`, and nothing is `RETIRE`: this
review removes no code.

## 6. Controls and authorization

| Act | Level |
|---|---|
| Measure; propose a move; prove it on a branch | L3 |
| Adopt a move that changes only pipeline or process | L4, with the before-and-after numbers |
| Loosen a budget; add a crate; lift a hold | The owner, with a decision record |
| Change a boundary suite or the classification file | L5 |

An engineering agent may not raise a budget it is failing. Budgets for
fitness functions are control code ([86](86-Autonomy-Authorization.md)).

## 7. Cost and value

Moves 1 to 3 cost hours to days and are the best-priced work in this set:
they reduce the cost of every later change. Their value is measured, not
asserted: each has a number in section 3.3 that Phase 0 reads before and
after. If the gate's job-minutes do not fall after move 3, the move is
reverted and the reason recorded.

## 8. Validation

- `bp4.py crates` measures functions 1, 3, 4 and 9; `bp4.py check` fails
  on an unclassified crate.
- `the_workspace_has_no_more_than_the_approved_crates`,
  `the_new_root_links_only_its_allow_list`,
  `a_budget_cannot_be_raised_by_the_agent_that_exceeds_it`.
- Each move's exit: the same command, run before and after, both outputs
  quoted in the change.
- Mutation check: add a sixth crate on a branch and confirm the cap test
  fails for that reason.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| Optimization becomes the project | Months of tidying, no income | Moves 1 to 3 only in Phase 0; the rest only when a phase needs them |
| The freeze starves a crate the cycle needs | A silent break | Nightly tests; dependents run when a dependency changes |
| A new root quietly grows into the kernel | The coupling returns | Function 2 is a test, not a guideline |
| Holding the cells is read as abandoning ADR 0008 | A standing decision reopened by a document | It is not reopened: cells stay decided, built and tested; they are not run or extended in Version A, and saying more needs an ADR |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-55 | Does the new root use `qip-transport` or an audited HTTP crate? The answer sets fitness function 9's direction | An ADR under ADR 0109 | Phase 1 |
| Q-56 | Which of the 331 acceptance suites are boundary suites that must run on every change? | Engineering, Phase 0; the owner approves the list | Phase 0 |
