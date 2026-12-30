# 110 — Production Readiness

What must be true, and shown, before the platform is relied on. This
document owns the readiness gates. The phases that must pass them are in
[107](107-Implementation-Roadmap.md), the failures they guard against are in
[97](97-Failure-Scenarios.md), and the score that separates design from
readiness is in [99](99-Architecture-Scorecard.md).

## 1. Verdict

- **Nothing is in production, so "ready" has to be defined before it can be
  judged.** For Version A, production means the lean process running where
  `OD-18` puts it, with real cost passing through it and the owner's real
  decisions resting on what it reports. It does not mean real-money trading,
  which no version designed here includes.
- **Readiness is thirty-five gates, each with evidence that is the output of
  a command or a drill**, a judge who did not build the thing judged, and the
  phase that cannot exit without it. Class `ADD`, priority `P0`.
- **Counted on 2026-12-30: three gates have their evidence today, five have
  part of it, two fail, sixteen judge things that are not built, five need
  a running system and four wait on the owner.** The three that pass are
  about the repository. Every gate about operation is open.
  <!-- readiness:counts EVIDENCE=3 PARTIAL=5 FAILS=2 NOTBUILT=16 OPERATION=5 OWNER=4 -->
- **The register's 85 deploy-ready rows and 210 deployable flags describe
  artefacts that could be deployed, not a system that has been operated.**
  The two are different truths and this document keeps them apart.
- **The readiness review of Phase 16 is a gate and not a ceremony**: one
  failing `P0` gate and Phase 17 does not start.
- **Do not exercise the runbooks for enabling live trading or integrating a
  production venue.** They are on file, ADR 0003 is in force, and ADR 0108
  is proposed and opens nothing.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| The repository's gate | `make check`, `scripts/validate.sh`, `.github/workflows/ci.yml` | IMPLEMENTED | Runs on every pull request. This review ran only the gates its own diff touches |
| Suites that hold the paper boundary, security and the Terraform contract | `backend/crates/tests/qip-acceptance/tests/paper_boundary.rs`, `security.rs`, `terraform_contract.rs`, `compliance_proof.rs` | TESTED | Run in this review; results in section 8 |
| Refusal of a production deployment | `.github/workflows/deploy.yml`, step `refuse a production deployment on every trigger`; `.github/workflows/infra.yml` | IMPLEMENTED | Both located by name on 2026-12-30 |
| Dependency and secret scans | `scripts/check-dependencies.sh`, `scripts/check-secrets.sh` | TESTED | Printed "42 third-party package(s), all permitted" and "nothing found" in this review |
| Audit and bill-of-materials targets | `Makefile` targets `audit`, `deny`, `sbom` | IMPLEMENTED | Not run in this review |
| One limit proven to fire | `the_expected_shortfall_limit_can_actually_fire` in `qip-kernel` | TESTED | The template every other limit must follow |
| Twenty-two runbooks | `docs/operations/` | DOCUMENTED | Disaster recovery, the kill switch, a limit breach, a reconciliation break. None has been exercised against a running system |
| A release-readiness procedure for agents | `.claude/skills/release-readiness/` | IMPLEMENTED | A procedure for one change, not for the platform |
| Infrastructure applied to a development project | ADR 0024; the workflow history in [02](02-Existing-Architecture-Audit.md) section 2.1 | Was healthy on 2026-11-14; now without billing | What it still holds is the owner's to confirm (`OD-11`) |
| Drills with recorded results; objectives measured in operation; a readiness review by anyone who did not build it | — | Absent | |

## 3. Design

### 3.1 What production means in each version

| Version | What is relied on | What is not present |
|---|---|---|
| A | One process, its records, its cost ledger and the owner's decisions made on its reports | Any outbound path to a bank, lender, counterparty or venue |
| B | The same across three processes and a managed store, with staging, for an owned company's reporting | Write access to a company's systems except as a protected act |
| C | Several companies or customers across regions | Anything that has not passed a quarterly value review |

### 3.2 How a gate is passed

```mermaid
flowchart TB
    BUILD["Built, and checked by its author"] --> CLAIM["Claim: the gate's evidence, quoted"]
    CLAIM --> JUDGE{"Judge who did not build it"}
    JUDGE -->|"evidence missing or stale"| BUILD
    JUDGE -->|"accepts"| TABLE["Gate recorded as passed, with date and commit"]
    TABLE --> EXIT{"Every gate the phase needs?"}
    EXIT -->|"no"| BUILD
    EXIT -->|"yes"| OWNER["The owner accepts the phase exit"]
    OWNER --> AGAIN["Re-run at Phase 16, and every quarter after"]
    AGAIN -->|"a P0 gate fails"| BLOCK["Phase 17 does not start"]
```

Four rules:

1. **Evidence is output, quoted.** A gate is never passed on a statement
   that it would pass.
2. **A pass has a date and a commit.** It expires when the thing judged
   changes, or after a quarter, whichever comes first.
3. **The judge is not the author.** For the authority kernel and the paper
   boundary the judge is a security role; for the books it is the owner's
   accountant.
4. **A gate is tightened by anyone and relaxed only by the owner**, with
   the reason recorded ([86](86-Autonomy-Authorization.md)).

### 3.3 The gates

`Exit of` is the phase that cannot exit without the gate; `all` means every
phase and every release. `Today` is one of: `EVIDENCE TODAY`, `PARTIAL`,
`FAILS`, `NOT BUILT`, `NEEDS OPERATION`, `OWNER`.

<!-- readiness:gates -->
| Gate | Group | What must be true | Evidence | Judge | Priority | Exit of | Today |
|---|---|---|---|---|---|---|---|
| RG-01 | Governance | The owner decisions that gate the phase are recorded | The decision records named in the phase's entry criteria | Owner | `P0` | 0 | OWNER: nineteen of twenty-one decisions are open, and four of them gate Phase 0 |
| RG-02 | Governance | The protected acts are a closed list in code, and a protected request without a token is refused | Output of the refusal tests | Security role | `P0` | 2 | NOT BUILT |
| RG-03 | Governance | An approval cannot be forged, replayed, used after expiry or moved to another request, and a lost key is recoverable | The four negative tests and the recovery drill `F47` | Security role | `P0` | 2 | NOT BUILT |
| RG-04 | Governance | Every `L4` and `L5` request carries a challenge by a role that did not write it | Challenge records and the author check's test | Owner | `P1` | 2 | NOT BUILT |
| RG-05 | Paper boundary | The three layers hold: Terraform refuses a live ceiling, the composition roots refuse it, and the cell's type cannot express it | The `paper_boundary`, `security` and `terraform_contract` suites, and a plan that fails on a live value and passes on a paper one | Security role | `P0` | all | EVIDENCE TODAY: the three suites pass (section 8); no plan was run |
| RG-06 | Paper boundary | The lean process has no capability to send mail, submit a form, pay or place an order | The capability test | Security role | `P0` | 7 | NOT BUILT |
| RG-07 | Paper boundary | The workflows refuse a production deployment and a production infrastructure change | Both refusal steps, located by name | Release role | `P0` | all | EVIDENCE TODAY: both located on 2026-12-30 |
| RG-08 | Security | No secret is in code, logs, fixtures or the environment | `./scripts/check-secrets.sh`, and secrets mounted as files in the running process | Security role | `P0` | 1 | PARTIAL: the scan passes on the repository; the running half needs a process |
| RG-09 | Security | Every third-party package is on the allow-list with its admitting record | `./scripts/check-dependencies.sh` | Any role | `P0` | all | EVIDENCE TODAY: 42 packages, all permitted |
| RG-10 | Security | Nothing public that should not be: no personal or billing identifier, no licensed source the owner may not redistribute | An identifier scan added to the secret scan; the visibility setting, or a tree without the template packages | Owner | `P0` | 0 | FAILS: at least five tracked files, `vendor/templates`, and template material in the landing site and the portal (`OD-10`) |
| RG-11 | Security | An independent review of the authority kernel is closed | Findings, each closed or accepted by the owner | A role that did not write it | `P0` | 16 | NOT BUILT |
| RG-12 | Security | Fetched or supplied content cannot instruct an agent or enter memory as an instruction | The injection test set, refused | Security role | `P1` | 11 | NOT BUILT |
| RG-13 | Security | Each release has a bill of materials and an audit result | `make audit` and `make sbom` | Release role | `P1` | 16 | PARTIAL: the targets exist; not run in this review |
| RG-14 | Records | A recorded decision is rebuilt from the log alone to the same bytes | The replay test, and its failure when one record is altered | Test role | `P0` | 12 | FAILS: the existing test checks that a file contains a word |
| RG-15 | Records | A backup restores | The restore drill `F64`, monthly, with its duration | Release role | `P0` | 1 | NEEDS OPERATION |
| RG-16 | Records | Every table carries a tenant and a data class | A schema check | Any role | `P1` | 1 | NOT BUILT |
| RG-17 | Records | No source is used before its licensing posture is recorded | The scheduling refusal's test | Any role | `P1` | 3 | PARTIAL: the existing data finder evaluates posture; the source register is not built |
| RG-18 | Money | Real and simulated amounts cannot be added together | A test that such code does not compile | Test role | `P0` | 10 | NOT BUILT |
| RG-19 | Money | The books close and reconcile to statements | Two monthly closes | The owner's accountant | `P0` | 10 | NEEDS OPERATION |
| RG-20 | Money | Every limit can fire | For each limit, a test that fires it and a mutation that proves the test | Test role | `P0` | 10 | PARTIAL: all 24 market limit kinds have a case each admits and a case each refuses, run on 2026-12-30 ([42](42-Financial-Risk.md)); the enterprise limits are not built |
| RG-21 | Money | A budget stops work | The refusal record of a job over budget | Owner | `P0` | 1 | NOT BUILT |
| RG-22 | Operation | The stop switch halts every job within a minute | The stop drill | Owner | `P0` | 2 | NEEDS OPERATION: a runbook exists, a drill does not |
| RG-23 | Operation | The process reports healthy only after it has bound its ports and proven storage writable | A start-up test with storage made read-only | Test role | `P1` | 1 | NOT BUILT: the new root does not exist |
| RG-24 | Operation | A release is undone in one step | The rollback drill and its time | Release role | `P1` | 13 | NOT BUILT |
| RG-25 | Operation | Service objectives are measured for a month | The measures of [98](98-Performance-Metrics.md) | Release role | `P1` | 16 | NEEDS OPERATION |
| RG-26 | Operation | Each failure scenario that applies to Version A has a detection that runs and a runbook | The inventory of feature `FE-1.3.5` in [108](108-Prioritized-Backlog.md) | Release role | `P1` | 16 | NOT BUILT: twenty-two runbooks are on file and none is tied to a detection that runs |
| RG-27 | Operation | A deputy is named, with what they may do | The owner's answer to `Q-49` | Owner | `P1` | 17 | OWNER |
| RG-28 | Cost | Every model call and every bill is a cost entry | A week's ledger total against the vendor's figure | Owner | `P0` | 1 | NOT BUILT |
| RG-29 | Cost | Cost is inside the budget two months running | The ledger | Owner | `P1` | 16 | NEEDS OPERATION |
| RG-30 | Engineering | The repository's gate ran, and its output was read | `make check`, with the evidence lines quoted | A role that did not write the change | `P0` | all | PARTIAL: the pipeline runs it on every pull request. After merging, the default branch failed its own gate on 51 of 55 runs in December ([02](02-Existing-Architecture-Audit.md) section 2.1). This review ran only the gates its diff touches |
| RG-31 | Engineering | An agent cannot edit the tests that judge its change | The refusal test | Test role | `P1` | 13 | NOT BUILT |
| RG-32 | Engineering | The nine fitness functions are inside their budgets | The weekly values of [80](80-Architecture-Optimization.md) | Any role | `P1` | 0 | NOT BUILT: eight have a first value, none is measured by the pipeline |
| RG-33 | Legal | A professional has reviewed before any real act | The review recorded in the packet (`OD-13`) | The owner's adviser | `P0` | 17 | OWNER |
| RG-34 | Legal | Personal and eligibility facts are held only as derived values | A schema check that refuses free text in those fields | Security role | `P0` | 5 | NOT BUILT |
| RG-35 | Legal | The terms of every source and marketplace in use were read by a person, with a date | The source register (`OD-15`) | Owner | `P0` | 3 | OWNER: two sets of terms could not be read (`R-22`) |

### 3.4 Reading the table

- **By phase.** Phase 0 needs `RG-01`, `RG-10` and `RG-32`. Phase 1 needs
  six gates, all about records, cost, secrets and honest health. Phase 2
  needs the four that make approval real. Nothing about intelligence is a
  gate, because a wrong answer from a model is survivable and a forged
  approval is not.
- **By what is missing.** Sixteen gates wait for something to be built and
  five for it to run. That ratio is the distance between a design and an
  operated system.
- **The two that fail today cost little to fix** and are both in the
  backlog: `FE-0.1.2` for the identifiers and `FE-12.1.1` for the replay
  test.

## 4. Contracts

This document owns no event, path or table. A gate's result is a fitness
value or an incident record: the tables are `eng.fitness_value` in
[80](80-Architecture-Optimization.md) and `ops.drill` in
[97](97-Failure-Scenarios.md).

## 5. Brief coverage

The brief names no list for this document. It is the home of two of the
brief's standing instructions and of one phase:

| The brief's words | Where it is met |
|---|---|
| Separate architecture completeness from actual implementation readiness. | The `Today` column, counted in the verdict; the scores are in [99](99-Architecture-Scorecard.md) |
| Distinguish between documented capabilities, implemented capabilities, tested capabilities and independently verified production capabilities. | Section 2 uses the first three. The fourth is empty: no gate has been judged by anyone who did not build the thing |
| Phase 19 — Independent production readiness | Phase 16 of [107](107-Implementation-Roadmap.md), which runs every gate in section 3.3 |
| Do not claim completion while material requirements remain unaddressed. | Rule 1 of section 3.2 |

## 6. Controls and authorization

| Act | Level | Note |
|---|---|---|
| Run a gate and record its output | `L2` | Any role |
| Judge a gate | `L3` | A role that did not build the thing judged |
| Add a gate, or tighten one | `L3` | Tightening never needs the owner |
| Relax or remove a gate, or accept a failing `P0` gate | `L5` | The owner, with the reason recorded. This is the act the table exists to make visible |
| Accept a phase exit | `L5` | The owner |

On failure: a failing gate opens a story in the phase being built and is
shown on the first screen of the command center
([95](95-Mobile-Command-Center.md)). A `P0` gate that fails after it had
passed is an incident.

## 7. Cost and value

- **Cost**: most gates are tests that run in the pipeline and cost minutes.
  The drills cost an hour each a month. The independent reviews cost
  sessions from the build line, and for the books and the legal gates they
  cost a professional's fee, which the owner pays (`R-42`).
- **Value**: the table turns "is it ready?" from an opinion into
  thirty-five lines that can each be wrong in a checkable way.
- **Stop condition**: a gate that has never failed in a year and guards
  something that no longer exists is removed by the owner. A gate is not
  kept for comfort.

## 8. Validation

- `python3 docs/blueprint-v4-second-review/tools/bp4.py check --only readiness` proves
  that the table has its eight columns, that the gates are numbered without
  a gap, that each `Today` cell is one of the six states, and that the
  counts in the verdict equal the table.
- Evidence gathered for this document on 2026-12-30, from
  `cargo test -p qip-acceptance --test paper_boundary --test security
  --test terraform_contract --test compliance_proof --no-fail-fast`:

  <!-- readiness:evidence -->
  | Suite | Result line |
  |---|---|
  | `paper_boundary` | `test result: ok. 5 passed; 0 failed; 0 ignored` |
  | `security` | `test result: ok. 29 passed; 0 failed; 0 ignored` |
  | `terraform_contract` | `test result: ok. 23 passed; 0 failed; 0 ignored` |
  | `compliance_proof` | `test result: ok. 8 passed; 0 failed; 0 ignored` |

- Not run for this document: `make check` as a whole, `make audit`,
  `make sbom`, any Terraform plan, any drill.
- The table is wrong if a real failure occurs that no gate would have
  caught. That failure adds a gate, as an unmatched incident adds a
  scenario in [97](97-Failure-Scenarios.md).

## 9. Risks and open questions

| Risk | Consequence | Mitigation |
|---|---|---|
| A gate is passed on a claim | The first rule of this repository is broken where it matters most | A pass needs a quoted line, a date and a commit |
| The judge is the author under another name | The review confirms what it was told | Roles are separate, and for money and law the judge is outside the platform |
| Gates multiply until nobody reads them | A long table and no attention | The owner removes a gate that guards nothing |
| "Deployable" is read as "ready" | The first real act rests on artefacts nobody has operated | The `Today` column, and the rule that Phase 17 needs Phase 16 |

| Q | Question | Who answers | Blocks |
|---|---|---|---|
| Q-70 | Who judges the gates that need a person outside the platform: which accountant for the books, which reviewer for the authority kernel? | Owner (`OD-13`) | Phase 16 |
| Q-71 | Does a passed gate expire after a quarter, as proposed, or on another interval the owner prefers? | Owner | Phase 2 |
