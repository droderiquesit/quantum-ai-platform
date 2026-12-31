# 109 — Testing Strategy

What proves each kind of claim, which of the tests here do that, and when each
one runs. Who judges a change is in [81](81-Autonomous-Testing.md), the
pipeline is in [84](84-Autonomous-SDLC.md), evaluation sets for models are in
[82](82-Model-Evolution.md), and recovery of the whole platform is in
[92](92-Disaster-Recovery.md).

## 1. Verdict

- **There are many tests, and their number says little.** Of 332 acceptance
  suites, 161 call the product's code. 117 only read files, 30 run a script,
  and 24 do none of these [V, by script, this review]. Class `IMPROVE`.
- **155 of 2,407 acceptance tests (6.4%) cannot fail because the product is
  wrong** [V]. 54 are empty and say so. 70 pass on any file that has text in
  it. 31 test types that the test file defines itself.
- **A deployment gate rests on them.** The simulation step of `deploy.yml`
  runs eight tests, and seven of those cannot fail. The pipeline's job of the
  same name also runs real replay tests [V]. Class `REPLACE`, priority `P0`:
  harmless today only because nothing is deployed.
- **Sort the suites by what they guard, and run them by that.** Eighteen
  always run. The rest run when the thing they guard changes, and every night.
  This is this document's answer to `Q-56`. Priority `P0`, Phase 0; the
  replacement of hollow tests is `P1`, Phase 13.
- **What should not be built:** a coverage percentage as a target, load tests
  for load that does not exist, or a rewrite of 332 suites. No test is
  deleted, skipped or weakened to save time (`OD-09`).

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| Tests beside the code and in each crate | `backend/crates/**` | TESTED | 10,884 of the 13,291 [V]. The strongest part |
| Acceptance suites | `backend/crates/tests/qip-acceptance/tests/` | TESTED, uneven | 332 suites, 201,484 lines, 2,407 tests. No test is marked ignored anywhere in the backend [V] |
| Numbered architecture suites | `arch_001` to `arch_075`, same folder | Uneven | 298 tests: 54 empty, 70 always true. Of the other 174, 48 pass silently if their file is missing [V]. `arch_026_reproducibility.rs` checks that words occur |
| Two suites used as a gate | `arch_042_twin_simulation.rs`, `arch_056_simulation_engine.rs` | Hollow | The first reads a path that does not exist, so its checks never run [V] |
| Property and fault tests with fixed seeds | `property_fuzz.rs`, `desk_ledger_property.rs`, `fuzz_gate.rs`, `chaos.rs`, `resilience.rs`, `stress.rs` | TESTED | In-tree. The owner declined an outside fuzzing library on 2026-10-31 [V] |
| Browser cases | `frontend/portal`, `frontend/landing` | IMPLEMENTED | 196 cases in 44 files [V] |
| Infrastructure plans tried with good and bad values | `infrastructure/**`, `*.tftest.hcl` | TESTED on mocked plans | 100 files [V] |
| A selector that runs only what a change touches | `scripts/validate.sh` | IMPLEMENTED | Picks suites whose source names a changed file, and prints what it skipped. The base for 3.1 |
| Time | `.github/workflows/ci.yml` | Measured there | 13 minutes to compile 767 test programs, 300 seconds to run 9,248 tests on one machine. One suite, `manifest_wiring`, took 957 seconds in a debug build, because one test walks the deployments again for every allow-list row [V, [39](39-Paper-Trading.md)] |

## 3. Design

### 3.1 Four classes of suite

```mermaid
flowchart TD
    S["A suite"] --> H{"Can each test fail when the product is wrong?"}
    H -->|"no"| E["HOLLOW: runs nightly, never quoted as evidence, replaced one by one"]
    H -->|"yes"| P{"Does it hold a rule that must never break?"}
    P -->|"yes"| B["BOUNDARY: runs on every change"]
    P -->|"no"| C{"Does it run product code?"}
    C -->|"yes"| V["BEHAVIOUR: runs when its crates change, and nightly"]
    C -->|"no"| T["TEXT: runs when the file it reads changes, and nightly"]
```

| Class | Suites today | Tests | Who may change it |
|---|---|---|---|
| BOUNDARY | 18 | 274 | The owner (`L5`) |
| BEHAVIOUR | 146 | 1,368 | Add: `L3`. Change or remove an assertion: `L4`, or `L5` if it guards control code |
| TEXT | 135 | 648 | The same |
| HOLLOW | 32 | 139 | Replacing one with a real test: `L4`. Adding one: refused |

The counts are a first cut by script. A reviewer reads them once, and the owner
reads the eighteen. A TEXT suite is right where the text is the product: a
workflow, a plan, a script, a page. It is wrong where it stands in for
behaviour, because a comment satisfies it.

### 3.2 The eighteen that always run

They are 5% of the suites and 14% of the lines. A suite joins only after each
of its tests has been seen to fail once.

| What must never break | Suites |
|---|---|
| Paper trading only, and no money moved | `paper_boundary`, `order_placement_paths`, `order_route_risk_gate`, `money_movement_gate`, `treasury_boundary`, `authority_paths` |
| What may depend on what | `architecture`, `lane_placement`, `arch_001_independent_reflex`, `event_fabric_architecture`, `model_gateway_boundary`, `dependency_scope` |
| What infrastructure may do | `terraform_contract`, `prod_guard`, `egress` |
| Security, governance, and documents that match the code | `security`, `compliance_proof`, `documentation` |

Version A adds its own as they are built: the approval cannot be replayed, the
stop halts every job, the books balance, the backup restores.

### 3.3 What proves a claim

| Claim | Proof | What is not proof |
|---|---|---|
| The arithmetic is right | Cases worked by hand; properties; a second implementation that agrees | The code's own output pasted in as the expected value |
| The books are true | They match a bank statement the platform did not write | They match themselves |
| A limit protects | One case it admits, one it refuses, and a mutation that removes it | The limit exists |
| Only paper is traded | Each of the three layers refuses alone, with the other two absent | One test through all three |
| A decision can be rebuilt | The log alone gives the same bytes; one altered record breaks it (`RG-14`, which fails today) | A file contains the word "replay" |
| A backup works | A restore, with its date and minutes | The backup job is green |
| A model is good enough | A pinned set, with its size and noise ([82](82-Model-Evolution.md)) | A demonstration |
| A change is good | The judge ([81](81-Autonomous-Testing.md)) | The author's tests |

### 3.4 Money: the fixtures

The deal tables in [49](49-Business-Valuation.md),
[55](55-Acquisition-Financing.md), [70](70-Business-Creation.md) and
[73](73-Opportunity-Cost.md) are computed from `tools/deal-inputs.json` by
`bp4.py deal`. Every row becomes a case for the Rust version, which must match
it to the cent. That makes two implementations. It does not make either one
right, since both come from the same review. So:

- At least ten deals are worked in a spreadsheet by a person or an accountant
  (`Q-328`). Three stay private with the judge.
- Properties hold on random deals: payments sum to principal plus interest; a
  higher rate never raises coverage; a larger down payment never raises debt.
- When a deal closes, its real figures become a case. That is the only test
  against the world.

### 3.5 What runs when

| When | Version A | Version B adds | Version C adds |
|---|---|---|---|
| Every change | Boundary suites; tests of the crates touched and of those depending on them; the judge | The same for a company's own code | The same, per company |
| Every night | The full set; data checks; the day's books reconciled; the deal cases; a restore into a scratch database | End-to-end run on staging, with made-up people | One company's failure injected into another's night |
| Every month | Restore and rollback drills; 100 mutants on money and boundary crates | A failure of the managed database | A move to the second region, each quarter |
| At a release | The dry run of [84](84-Autonomous-SDLC.md) | Staging first | Per company |

| Budget | Cap | Basis |
|---|---|---|
| One suite on the default path | 60 seconds [A] | `manifest_wiring` runs nightly until its one test walks the tree once |
| The default path | Set after the first measured week, below today's 104 job-minutes | [80](80-Architecture-Optimization.md), function 5 |
| The night | One hour on one machine [A] | Today's 13 minutes to compile and 5 to run cover 9,248 tests; the acceptance suites come on top |

## 4. Contracts

No event, route or table is declared. The contract is one file,
`backend/suite-classes.toml` (proposed), beside the crate classes of
[106](106-Repository-Structure.md). The pipeline reads it.

| Field | Rule |
|---|---|
| Suite | Every acceptance suite has one row. A suite without a row fails the build |
| Class | One of the four |
| Guards | The crate, the file or the rule. This decides when it runs |
| Seen to fail | The date and the mutation. Required for BOUNDARY and for any suite a gate names |
| Changed by | An approval, for every BOUNDARY row |

## 5. Brief coverage

"Develop continuous testing for". "Money" marks a kind that guards money.

| Kind | Today | Money | Next, and when |
|---|---|---|---|
| Unit testing | Strong: 10,884 tests with the crates' own | Yes | KEEP |
| Integration testing | 160 suites call product code | Yes | IMPROVE: classed, Phase 0 |
| API testing | `api_boundary.rs` and the API crate's own | Partly | KEEP; ADD for `qip-hq`, Phase 1 |
| Contract testing | Typed contracts and `connector_contract.rs`. Five event suites test their own types | No | REPLACE the five, Phase 13 |
| Browser testing | 196 cases | No | KEEP; the approval page first, Phase 2 |
| End-to-end testing | `e2e.rs`, `e2e_live.rs`, in one process | Simulated | ADD: one night of `qip-hq`, Phase 1 |
| Regression testing | `tick_replay.rs`; tests from past faults | Partly | ADD: one test per defect ([77](77-Autonomous-Bug-Repair.md)) |
| Performance testing | `performance.rs`, `m5_performance.rs` | No | IMPROVE: nightly, on a quiet machine |
| Load testing | One throughput test in `stress.rs`. No user load exists | No | DEFER until a second user |
| Property-based testing | In-tree, seeded | Yes | IMPROVE: the deal model, Phase 5 |
| Mutation testing | By hand | Yes | IMPROVE: sampled ([81](81-Autonomous-Testing.md)), Phase 13 |
| Data validation | In the ingestion crates | Yes | ADD: rules per source ([24](24-Data-Governance.md)), Phase 3 |
| Financial calculation validation | `qip-financial`, `qip-numerics`, `qip-money-engine` | Yes | ADD: section 3.4, Phase 5 |
| Acquisition model validation | `tests/screen.rs` in `qip-private-markets`, with golden cases; the tables in this set, which agree with it ([55](55-Acquisition-Financing.md) section 8) | Yes | IMPROVE: valuation in Phase 4, financing in 5 |
| Accounting reconciliation | Simulated books and custody | Yes | ADD: against real statements, Phase 10 |
| AI model evaluation | No pinned set | Partly | ADD: Phase 14 |
| Infrastructure testing | 100 plan files; three boundary suites | No | KEEP |
| Recovery testing | Scripts and runbooks, never run on a live system | Yes | ADD: nightly restore, Phase 1 |
| Resilience testing | `chaos.rs`, `resilience.rs` | Partly | KEEP; faults planted monthly ([83](83-Self-Healing.md)) |

"Protect independent validation datasets and test suites." and the rule
against weakening them are met by [81](81-Autonomous-Testing.md).

## 6. Controls and authorization

- Moving a suite out of BOUNDARY is `L5`, as is changing the class file for one.
- A gate may name only suites with a "seen to fail" date.
- A new test with no assertion, or one that is true of any non-empty file, is
  refused by a check on the change.
- A replaced test keeps its name in the record, with what it failed to catch.
- Two register rows lean on hollow suites: `R12-LEDGER-1164` cites one as
  evidence, and `R12-CICD-7116` is the simulation gate itself [V:
  `docs/blueprint/assessment/`]. Only the owner regrades a row (`Q-329`).

## 7. Cost and value

The unit is a job-minute for each change, about 104 today [V, 02]. Sorting the
suites costs hours; the first week after it says what was saved, and none is
claimed before. Replacing 32 hollow suites costs about one session each [A],
so they are done two a week, money first, and only where the rule still
matters. **Value hypothesis:** a green run means something again. **Stop
condition:** if the night catches more than two breaks a month that the
default path let through [A], the path is widened.

## 8. Validation

Nothing in section 3 is built. It works when:

- `every_acceptance_suite_has_exactly_one_class`
- `a_boundary_suite_runs_whatever_the_change_touched`
- `a_gate_cannot_name_a_suite_that_was_never_seen_to_fail`
- `a_test_that_is_true_of_any_non_empty_file_is_refused`
- `the_deal_model_reproduces_every_reference_row_to_the_cent`
- `a_fault_in_a_crate_on_the_slow_schedule_is_caught_the_same_night`

Mutations that must make a test fail: add `|| true` to one assertion of a
boundary suite; take `paper_boundary` out of the class file; round one
payment down by a cent.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| A tier hides a break until morning | A bad merge lives for hours | Boundary suites always run; a red night stops releases |
| The script's sorting is wrong for some suites | A real guard runs too rarely | One reading by a person; an unsure suite is BOUNDARY |
| Both deal models share one mistake | Two agreeing wrong answers | Hand-worked cases, and closed deals |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-328 | Who works ten deals by hand: the owner, or an accountant at a fee? The proposal is the accountant, once, with the engagement of `OD-13` | Owner | Phase 5 |
| Q-329 | Are the two register rows that lean on hollow suites regraded now, or when the suite is replaced? | Owner | Nothing here |
