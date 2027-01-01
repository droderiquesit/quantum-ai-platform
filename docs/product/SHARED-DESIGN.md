# Shared design decisions

These choices apply to every feature plan, so they are written once. Each is a **proposal** made during planning on 2027-01-01 unless it cites a rule already in force. A plan that departs from one says so.

| ID | Decision | Why | Instead of |
|---|---|---|---|
| `SD-01` | Extend the existing Rust workspace. New code is new crates or modules; working crates keep their names (`qip-…`) | The audit found tested parts for most components. The blueprint is greenfield by its own rule (`DIR-02`), not because the code is unfit | A new repository; a rename across 1.4 million lines |
| `SD-02` | Follow the blueprint's eight deployables as the target. Until a boundary is needed, a feature is a library called by an existing program. Authority, effects, approvals and assurance become separate programs first, because their separation is a control | Separation matters where one part must not be able to influence another (§6.2) | Ninety-one services; or one program for everything |
| `SD-03` | Domain code writes through a store port with two implementations that pass one shared conformance test: local files for tests and workstations, and one deployed transactional store | The pattern exists and is tested in `qip-ledgerd/src/backend.rs`, `store.rs` and `spanner.rs` | Mocks of a database, which hide the concurrency faults this product cares about |
| `SD-04` | Which deployed store is **open** (`OD-STORE`). The blueprint picks Cloud SQL for PostgreSQL in Solo and a multi-region database later. The code has a tested Spanner adapter and no PostgreSQL client | PostgreSQL needs a new dependency and its own decision record. Spanner needs no new code but costs more at the smallest size | Deciding here, without the owner |
| `SD-05` | Records are appended, never edited. Each carries an identifier, a version, the time it was true, the time it became known, who wrote it, a trace identifier, a sensitivity label and a boundary (enterprise, deal or company). Anything derived takes the strictest label of its inputs. Money is exact decimal or integer minor units. Times are UTC | Constitution V | Updating rows in place |
| `SD-06` | Anything hashed or signed is first put in one canonical JSON form. Amounts and large integers are strings. Digest is SHA-256, signing keys are per class with expiry and revocation, as in `qip-contracts/src/trust.rs` | Two parts that agree on the content must agree on its digest | A digest of whatever the serializer produced |
| `SD-07` | Every state-changing command carries an idempotency key and the version it expects. Repeating it returns the first result; a stale version is refused | §6.4 rule 5 | Retrying and hoping |
| `SD-08` | Features ship in three steps: **off**, **shadow** (computes and records beside the present behavior, changes nothing), **enforce**. Turning back is a switch, not a migration | A new control that refuses too much is found before it blocks | Replacing a working control in one step |
| `SD-09` | The cheapest adequate test first: unit for a rule, property test for an invariant, shared conformance test for a store, contract test between programs, acceptance test for a journey. Concurrency is tested with real parallel callers | Constitution VII | End-to-end tests for everything |
| `SD-10` | Every feature exports counts of answers by outcome, time taken, age of its oldest input and its last successful run. An absent signal is reported as unknown, never as healthy | `qip-release-assurance/src/slo.rs` already treats it this way | A single up-or-down check |
| `SD-11` | Screens read from the API and hold no rules. Anything unknown, stale, partial, simulated or on paper says so | `.claude/rules/domains/frontend.md` | Rules in the browser |
| `SD-12` | No new outside provider, paid service or cloud resource is created by a feature's first delivery. Each is its own approved step | Spending and accounts are the owner's | Creating it along the way |

## Where things go

| Kind | Place |
|---|---|
| Pure types and arithmetic shared by two programs | `backend/crates/libs/` |
| One domain's rules | `backend/crates/services/` |
| A program | `backend/crates/apps/` |
| A test that crosses crates | `backend/crates/tests/qip-acceptance/tests/` |
| A screen | `frontend/portal/`; the approval console is its own application, `frontend/approvals/` |
| Cloud resources | `infrastructure/terraform/`, planned and shown before anything is applied |

## What a task may rely on

CI runs the affected tests, lint, dependency policy and secret scan on every pull request and reports one result, `algorik-verify`. Nothing is deployed. A design that says "in production" describes the target.

## Who owns what two features touch

An independent reader compared the first 17 packages on 2027-01-01. These answers settle what it found; the last eight rows were added with features 018 to 027.

| Shared thing | Owner | Others |
|---|---|---|
| Owner's silence and the successor | `ALG-AUTH` | `ALG-ASSURE` rehearses it each year |
| Standing authorization | `ALG-AUTH` | `ALG-EFFECT` notices and `ALG-EVOLVE` returns use it |
| Dataset version and `qip-mesh/src/catalog.rs` | `ALG-MEMORY`, after `ALG-EVIDENCE-USES-01` | `ALG-EVOLVE` adds training checks |
| `qip-kernel/src/evidence_removal.rs` | `ALG-EVIDENCE` | `ALG-BELIEF` follows it |
| `qip-expansion` desk and curriculum files | `ALG-LAB`, `ALG-INQUIRY` | `ALG-EVOLVE-ITEMS-01` comes after both |
| Retiring a capability | `ALG-EVOLVE`, decided by a person | `ALG-LAB` proposes |
| Comparing running settings with signed ones | `ALG-ASSURE` | `ALG-AUTH` holds the signed set; `ALG-PLATFORM` reports cloud differences |
| Daily probe for live execution | `ALG-ASSURE` runs and records it | `ALG-EFFECT` supplies it |
| Matching a bank line | `ALG-LEDGER` | `ALG-EFFECT` joins the match to a warrant |
| Reservations | Cash in `ALG-LEDGER`, limits and budgets in `ALG-AUTH` | `ALG-AUTH-BALANCES-01` links the two |
| Seven times of a record | `ALG-EVIDENCE` sets them | `ALG-MEMORY` stores them unchanged |
| The 40 workflows | The feature each serves; the map is in `traceability.yaml` | `ALG-PLATFORM` runs them. A daily or monthly job may start on today's scheduler and moves once `ALG-PLATFORM-WORKFLOW-01` exists |
| Rebuilding the platform | `ALG-ASSURE` rehearses | `ALG-PLATFORM` makes and checks the copies |
| `paper_boundary.rs` | `ALG-INVEST`, then `ALG-COMMAND` | |
| Order types, permits and the state *unknown* | `ALG-EXECUTE` | `ALG-PLANS`, `ALG-REFLEX` use them |
| Regional limits, their signature and age | `ALG-REGION` | `ALG-AUTH` decides their size; `ALG-EXECUTE` checks them |
| Instrument, venue and event-contract records | `ALG-REFLEX` holds terms by date, `ALG-MARKETS` the records for all markets | `ALG-PLANS` proves equality with them |
| Scores of models | `ALG-BELIEF` scores every forecast | `ALG-TOURNEY` ranks rivals, `ALG-LEARN` explains results, `ALG-EVOLVE` releases |
| Quantum code | `ALG-QUANTUM` owns problems, labels and methods | `ALG-LAB` owns the experiment record and its rules |
| Pages of the portal | `ALG-COMMAND` the home, brake and plain-word drafts; `ALG-SHELL` frame, objects and all other areas | `ALG-MOBILE` phone forms; `RECONCILIATION.md` says what becomes of each page |
| Notices | `ALG-COMMAND` decides what is urgent | `ALG-MOBILE` shows them, `ALG-EFFECT` delivers outside |
| Proof that no live path exists | `ALG-EFFECT` supplies it, `ALG-ASSURE` runs it | `ALG-EXECUTE` must pass it with every control built |

Two differences from the blueprint stay open under `OD-ADR`. The repository uses Terraform 1.9.8, where the blueprint names OpenTofu. Rules are evaluated by typed code, where the blueprint names a policy evaluator for trial.
