# The handoff

For whoever goes on from here, a person or a session. It says what stands, what
waits for the owner, what can be done without asking, and how to change this set
without breaking it. What was read and checked is in
[audit-progress](audit-progress.md).

## 1. Where things stand on 2026-12-30

| Thing | State |
|---|---|
| This review | All 117 documents are written and every gate passes ([audit-progress](audit-progress.md)). It is on the branch `claude/friendly-einstein-cuz49c`, not on `main`. No pull request was opened, because nobody asked for one |
| What it is worth | Advice. Blueprint v14.0 governs, under ADR 0769 and [the owner's decisions of 2026-12-30](../blueprint/owner-decisions-2026-12-30.md) |
| The first review of the same brief | On `main`, in [`../blueprint-v4/`](../blueprint-v4/README.md). Untouched. [Compared here](reconciliation.md) |
| Pull request 370 | Merged on 2026-12-30. The gate passed again on `main` afterwards |
| The platform | Nothing runs. Development last came up on 2026-11-14. There is no production and no income |
| The first piece of the product | `qip deal screen`, on `main`. It works on figures typed in |

## 2. What waits for the owner

The defaults and reasons are in the [decision register](decision-register.md).

| Order | Decision | What it holds up |
|---|---|---|
| 1 | `OD-10`: make the repository private | Every day it is public, anyone can copy identifiers and purchased files |
| 2 | `OD-06`: the monthly budget. `OD-09`: smaller checks for small changes. `OD-11`: look at the old cloud projects and close them | Phase 0 |
| 3 | `OD-20`: put the small start in force by a short record of its own | Phase 1. Until then three regions and a daily profit quota are the written rule |
| 4 | `OD-21`: open one route to income | The first dollar from outside, whatever is built |
| 5 | ADR 0768 and ADR 0770: accept, change or decline | The locks of v14.0, and the removal of evidence |
| 6 | Whether this set goes to `main` | Its safety, not its authority: a branch can be cleaned away. It adds documents and changes no code |
| 7 | Three branches already merged: delete them | Nothing. The code host refuses this to agents on purpose, so only the owner can |
| 8 | A draft of a v15.0 blueprint, held by another session | ADR 0769 asks for one blueprint updated in place, so landing an edition is a decision and not a chore |

## 3. The next prompt

It is point 26 of [the summary](00-Executive-Summary.md), ready to paste, with
the default answers filled in. There is one copy on purpose. Whoever changes the
plan changes it there.

## 4. Work that needs no decision

Each is small, and each stands alone. The usual rules hold: one branch, evidence
quoted, a pull request only when the owner asks.

| Work | Where | What is known |
|---|---|---|
| Give the deal screen the agency's own fee rules (`BL-019`) | `backend/crates/services/qip-private-markets/src/valuation.rs`, `FeeBand`; the example in `tests/fixtures/example-deal.json` | `BL-019` waited for the agency's own text, and it is read: `R-55`, `R-56` and `R-58` to `R-65` in [112](112-Research-References.md). The bands in the example already agree with it. Missing: the fee is waived for some borrowers up to 700,000 dollars, the guaranteed share is 85% up to 150,000 (`R-08`), and a later purchase in the same trade is tested at 1.15. The example still calls its source secondary |
| Hold the two deal models together | [`tools/deal-inputs.json`](tools/deal-inputs.json) and the crate's tests | 27 deals agreed to the cent, by a throwaway program. A committed test would keep it so |
| Measure the starting point (`FE-0.3.2`) | [98](98-Performance-Metrics.md) | Every row that can be measured today, with its date and its command |
| Make the simulation gate able to fail | [109](109-Testing-Strategy.md) | Seven of the eight tests behind that deployment gate cannot fail |
| Remove a leftover note from `main` | `docs/claude/handoff/claude-determined-dijkstra-1r9opo.md` | `scripts/handoff.sh` says that `main` carries none. All its open items are in the backlog |
| Correct two sentences that say nothing was ever applied | `.claude/rules/domains/data-and-streaming.md`, `docs/ops/RUNBOOK.md` | Development ran until 2026-11-14 ([02](02-Existing-Architecture-Audit.md) section 2.1) |

One more is urgent and is **not** in this list, because it changes a control: a
stop that a person sets is lifted by any restart, and nobody is recorded as
having lifted it. It is `FE-2.3.1` in [108](108-Prioritized-Backlog.md). Bring
the owner the change before making it.

The owner can also start without any session at all: four weeks by hand, in
[107](107-Implementation-Roadmap.md) section 3.6.

## 5. How to change this set

1. Read [`tools/AUTHORING.md`](tools/AUTHORING.md) first.
2. Text between two `begin` and `end` marks is written by a script. Change its
   source, then run the command. Never edit the block.
3. Run `python3 -B docs/blueprint-v4-second-review/tools/bp4.py check`. It must
   say 23 passed. Keep the `-B`: the folder Python would leave behind is not
   ignored by git.
4. Run `./scripts/check-secrets.sh` and
   `cargo test -p qip-acceptance --test documentation`.
5. A new check counts once it has been seen to fail.

| What changed | Command | What it rewrites |
|---|---|---|
| `tools/finops-inputs.json` | `finops` | 00 and 93 |
| `tools/deal-inputs.json` | `deal` | 49, 55, 68, 70 and 73 |
| `tools/roadmap.json` | `roadmap` | 107 |
| `tools/backlog.txt` | `backlog` | 108 |
| `tools/crate-classes.json`, or a new crate | `crates` | 106 |
| A row in the table of 97 | `failures` | The totals in 97 |
| An event, a path, a table or a question, in any document | `contracts` | 103, 104, 105 and 113 |
| A diagram, in any document | `diagrams` | 114 |
| `tools/coverage-map.json` | `trace` | 111 |
| Anything at all | `matrix`, last | [requirements-matrix](requirements-matrix.md) |

## 6. Traps

- **Two folders have "blueprint-v4" in their name.** Never edit the first.
  ADR 0769 and the code cite it.
- **Claim a decision record's number in the index before writing the record.**
  Several sessions work at once, and two of them will read the same highest
  number.
- **The repository is public.** Never print an identifier: not in a chat, a
  commit, a log or a test.
- **Some figures go stale by themselves.** The lending fees end on 2027-09-30.
  The lending rules are version 8.1 of the agency's rulebook, and a new version
  replaces `R-58` to `R-65`.
  The prime rate, the bill yield, model prices and the prices of businesses
  move. Each has a row with its date in [112](112-Research-References.md).
- **A figure in 00 must stand in a document it links to**, or the gate fails.
- **A model may not return a number.** The code refuses it. Models point at a
  figure, or choose a word that code turns into a rate.
- **The owner refused a freeze.** Work is held or put later. It is not frozen,
  and nothing is retired for being unused.
- **Sessions stop without warning.** Commit and push after each step.

## 7. What stays forbidden

The brief's own limits, until the owner changes them in writing: no account is
created; no owner, broker, investor or lender is contacted; no loan is applied
for; no trade is made; nothing is bought; no paid infrastructure is started. No
order is ever live. No price, income or return is invented. No check is weakened
to pass.
