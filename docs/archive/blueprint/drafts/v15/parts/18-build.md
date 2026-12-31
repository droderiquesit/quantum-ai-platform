## Part 18. Building it

This part turns the layers into work. It says where the tree stands, which
questions only evidence can answer, the order to build in, what to build first,
how many sessions can work at once without colliding, and what waits.

### 18.1 Where the tree stands

Measured on 2026-12-30 on `main`, after pull request 370. Every figure here will drift. Run the command
before quoting one.

| Fact | Figure | Command |
|---|---|---|
| Crates in the workspace | 79 | `ls -d backend/crates/*/* \| wc -l` |
| Lines of Rust | about 1.4 million | `git ls-files 'backend/crates/*.rs' \| xargs cat \| wc -l` |
| Cross-cutting acceptance suites | 332 | `ls backend/crates/tests/qip-acceptance/tests/*.rs \| wc -l` |
| Decision records | 337 | `ls docs/adr/ \| grep -c '^0[0-9][0-9][0-9]-'` |
| Third-party packages, all on the allow-list | 42 | `./scripts/check-dependencies.sh` |
| Deployed for trading | Nothing | `grep -n 'execution_nodes' infrastructure/environments/*/terraform.tfvars` |
| Real dollars earned or lost | None | The ledger holds simulated money only |

**The layers here, by what exists.**

@@TREE_BY_PLANE@@

**The requirement register.** The register under `docs/blueprint/assessment/`
tracks the requirements drawn from v12.0, GCP v3.0 and v13.0. It holds 1,584
rows. 765 are complete or ready to deploy, 727 partial, 57 missing, 34 blocked by
a decision and 1 awaiting validation: 819 open. Of all rows, 1,459 have code,
1,404 have tests, 969 are wired into a running path, 210 are deployable, and 22
are proven end to end. By plane:

@@REGISTER_BY_PLANE@@

Read the two tables together. Most of the system exists as code with tests. Far
less is wired into a binary, and very little is proven end to end. The work that
remains is mostly wiring, proof and the new kernel, not first drafts. v14.0 and
this text have no rows in the register yet: 18.7 says how to write them. The same
question by component, rendered from the tree, is in
`docs/blueprint/components/inventory.md`.

### 18.2 Questions only evidence can answer

No amount of design settles these. Each has a layer that answers it, a sample
that makes the answer mean something, and a consequence if the answer is no. They
are the real schedule of this build: a later phase is not started on the hope
that an earlier question will come out well.

| # | Question | Answered by | Sample | If the answer is no |
|---|---|---|---|---|
| Q1 | Does the system know anything the market does not? | Scored forecasts against the market's own price, by category (CO4) | 500 scored forecasts to know the distance. 1,000 before giving up on a category | **Stop. Do not build execution infrastructure.** Fix the learning loop or choose other categories |
| Q2 | Is its confidence calibrated? | Whether 70% happens 70% of the time (CO3) | 200 resolved forecasts in each confidence band | Stop sizing on confidence. An uncalibrated confidence is worse than none |
| Q3 | Will anyone pay for what it makes? | Receipts in the books after Door 1 (BZ5, MN1) | 90 days | Stop building products and choose new routes |
| Q4 | Does an edge survive honest testing? | Holdout results after every trial is counted (VS4, KN3) | The minimum track record VS4 computes for that strategy | The strategy is dropped. Nothing is sized |
| Q5 | Does it survive contact with a live venue? | Live results inside the predicted range (VS4, EX8) | 30 days and 400 bets at the smallest size | Back to shadow. The gap between shadow and live is the finding |
| Q6 | Are the vetoes protective or only expensive? | Counterfactual scoring of every refusal (CO6) | 200 refusals for each gate | Recalibrate the gate with the evidence. A finding either way |
| Q7 | Does the simulator predict real fills? | The twin's fill error against the venue (CO9) | 200 fills at a venue | Do not learn execution from it |
| Q8 | Does causal reasoning beat correlation out of sample? | Regime-conditional against unconditional forecasts (CO5) | Two regimes observed | Keep the graph for explanation. Stop sizing on it |
| Q9 | Does directed exploration beat undirected? | Uncertainty resolved for each dollar spent (GR4) | One quarter | Go back to a flat allocation |
| Q10 | Does netting pay? | The netting ratio and the effective number of independent strategies (EX3) | 1,000 passes with more than one strategy | The strategy set lacks diversity. More variants make it worse |
| Q11 | Is market making profitable after adverse selection? | Spread earned less the loss to informed flow (EX5) | 1,000 fills | Disable the family |
| Q12 | Does it learn? | Its score against its own frozen copy (GR5) | Each quarter | Two quarters without a win: stop adding features and fix learning |
| Q13 | Can it change itself safely? | Planted bad changes caught, planted faults repaired (KN3, GR9) | 50 of its own changes live | The judge misses more than one bad change in twenty: no self-release |
| Q14 | Does the quantum bench beat the ordinary method on a real problem? | The baseline in every run (DE4) | Every run | The ordinary method stays. Cut the bench's allowance |
| Q15 | Does it make economic sense at this capital? | Fixed cost against attributed net income (PL12, MN3) | Every month | Say so plainly on the owner's page, and shrink the runtime |

Q1 is first for a reason. Appendix A lists the public evidence: most automated
traders tested in public lost money or matched the market. Everything that
executes, routes, nets and settles is worth building only after Q1 has an answer
in at least one category. Shadow forecasting costs almost nothing and needs no
door.

### 18.3 Build order

Phases 0 to 13 stay as v12.0 and v13.0 wrote them. These come next, and they come
before any earlier work that does not help them. The numbers continue v14.0's.

| Phase | Builds | Layers | Door | Done when | Stop and rethink when |
|---|---|---|---|---|---|
| 14 Core and lean start | The kernel with five locks and a first judge, separate books, a small runtime, the owner's page | KN1 to KN7, MN1, MN2, PL1, PL2, PL5, PL7, PL11 | None | The lock tests pass. 30 days unattended at or under the cost cap | It cannot stay under its cost cap |
| 15 Learning loop | Lawful live sources, scored forecasts, calibration, the frozen copy, the self-model | PE1 to PE7, CO3, CO4, CO6, GR1 to GR5 | None, or 1 for a source that needs an account | Q1 and Q2 have answers: 500 scored forecasts, and the distance to the market's price is known for each category | After 1,000 forecasts no category comes close to the market |
| 16 First dollar | A contest entry, one paid tool, receipts, legal pages | BZ1 to BZ7, BZ11, CO11, MN7, MN9 | 1 and 2 | Outside money is received and booked | 90 days live with no prize and no customer (Q3) |
| 17 Factory and healing | The runner, a stronger judge, the canary, the archive, the repair loop, drills | GR8 to GR10, KN3, KN5, PL9, PL10 | None | 50 changes of its own are live. 95% of planted bad changes are caught. 80% of planted faults are repaired without a person | The judge misses more than one bad change in twenty (Q13) |
| 18 Its own language | The strategy language, word learning, packs, compiled skills | VS3, VS5, GR6, GR7, CO2 | None | 20 learned words, each of which improved search | Three rounds bring no improvement |
| 19 Small real trading | One venue, a separate record for real fills, the pilot. Everything before the door runs in shadow and can start at any time | VS1, VS4, VS8, DE1 to DE7, RK0 to RK8, EX1 to EX4, EX7 to EX10, PE8 to PE10 | 3 | One strategy is above zero after costs, at the lower end of its range (Q4, Q5) | Down 20% from the peak, or 400 bets without an edge |
| 20 Treasury and taxes | The money order, payments, estimates, returns | MN5, MN6, MN8 | 4 | One tax year is closed and filed | Any difference in the books it cannot explain |
| 21 Compounding | More strategies and venues, market making, multi-leg trades, its own weights, a quantum run, regional cells when income pays for them | EX5, EX6, VS2, DE4, PL6, CO9 to CO11 at scale, BZ8 | All | G4, then G5 | Twelve months below Treasury bills |

Phases 14, 15, 17 and 18 need no door, only the direction accepted (Part 2.4), and
they can run at the same time. Phase 16 should start as early as its door allows,
because the first customer teaches more than any plan. The shadow half of Phase
19 needs no door either, and it is where Q4, Q6, Q7 and Q10 are answered.

**The owner's delivery phases.** On 2026-12-30 the owner set delivery phases 0 to 18,
which order the work now (`docs/blueprint/components/delivery-plan.md`). The build
phases above keep v14.0's numbers and say what each must prove. The two count
different things: delivery phase 14 is not build phase 14.

| Delivery phase | Layers here |
|---|---|
| 0 Reconciliation and one blueprint | Parts 1 to 4 and 18 |
| 1 Critical defects, security and safety | KN1, KN4, KN7, RK8, EX7, PL7 |
| 2 Core infrastructure and Rust Fabric | PL1 to PL5, KN2 |
| 3 Data ingestion and quality | PE1 to PE7 |
| 4 Regional state and deterministic processing | PE8 to PE10, EX1 |
| 5 Ledger, treasury and accounting | MN1 to MN3, MN5, MN8 |
| 6 Risk and capital controls | RK0 to RK8, DE5 |
| 7 AI, research and training | CO1 to CO12, GR5, GR7, VS6 |
| 8 Strategy generation and validation | VS1 to VS5, VS7, VS8, DE1 to DE3, KN3 |
| 9 Paper execution and reconciliation | EX2 to EX10, DE6, DE7, MN4 |
| 10 Continuous learning | CO6, GR1 to GR4, GR10 |
| 11 Quantum and hybrid computing | DE4 |
| 12 Autonomous software evolution | GR6, GR8, GR9, KN3, KN5, PL9 |
| 13 Business acquisition | BZ12 |
| 14 Financing and private equity | BZ12, MN5 |
| 15 Portfolio business operations | BZ1 to BZ11, MN7, MN9 |
| 16 Global and multi-region expansion | PL3, PL6, EX6 |
| 17 Advanced economic intelligence | CO1, CO5, CO7, PE11 |
| 18 Operational readiness | PL8 to PL12, KN6 |

### 18.4 The first slice

Build this first. It is the thinnest thing that is the whole system in small: it
perceives, forecasts, scores itself, keeps true books, can be stopped, and costs
almost nothing. It needs no door.

| Step | What | Layers | In the tree today |
|---|---|---|---|
| 1 | A kernel crate with the lock policy, signed and versioned, and a test for each lock that tries to break it | KN1 | Missing as a separate program. The fences it must respect exist |
| 2 | The books gateway in front of the existing hash-chained event log | KN2, MN1 | The log and a ledger exist |
| 3 | Two money types that cannot be added, with every figure labelled | MN2 | Missing |
| 4 | A first judge: the trial ledger plus a runner for private tests | KN3 | The trial ledger and gate stages exist. Private tests do not |
| 5 | One lawful live source of questions and market prices, read only | PE1 to PE4, PE7 | The catalogue, licence decisions and two-time records exist |
| 6 | Forecast, write the predicted range, score against the market's price | CO3, CO4 | Scoring against the market's price exists in `qip-prediction` and nothing calls it |
| 7 | A self-model from those scores, and a frozen copy to beat | GR1, GR5 | A self-model exists. The frozen copy does not |
| 8 | The lean runtime: one always-on process, scheduled jobs, one database, one file store | PL1, PL2 | The binaries exist. No image has reached the cloud project since 2026-11-14, and its billing is off |
| 9 | The owner's page with five parts and a stop button, and the weekly letter | PL11, KN6 | A console exists. The page and the letter do not |

It is done when the lock tests pass on every release, the runtime has run 30 days
unattended at or under the cost cap, and scored forecasts are accumulating
towards Q1. Each "In the tree today" cell is a summary: the layer's own entry is
the authority.

### 18.5 Tracks for parallel sessions

A hundred sessions only help if they do not edit the same files. Each track owns
its crates. A session edits only what its track owns.

| # | Track | Layers | Owns | Waits on |
|---|---|---|---|---|
| 1 | Kernel and locks | KN1 to KN7 | A new kernel crate. A change to the risk engine's autonomy module goes through track 9 | The owner's key for anything signed |
| 2 | Books, costs and close | MN1 to MN4, MN8 | `qip-ledgerd`, `qip-desk-ship`, `qip-money-engine`, `qip-daily-mandate`, `qip-financial` | Door 2 for real money |
| 3 | Readers and sources | PE1 to PE7 | `qip-data-finder`, `qip-ingest-fabric`, `qip-entity-resolution`, `qip-web-trust`, `qip-evidence`, `qip-mesh` | Door 1 for a source that needs an account |
| 4 | Market data and replay | PE8 to PE11 | `qip-orderbook`, `qip-sequencing`, `qip-feature-dag`, `qip-protocols`, `qip-market`, `qip-market-ingestion`, `qip-chain` | Nothing |
| 5 | Forecasting and learning | CO3, CO4, CO6, GR1 to GR5 | `qip-prediction`, `qip-learning-engine`, `qip-training`, `qip-expansion` | Nothing |
| 6 | World, memory and reasoning | CO1, CO2, CO5, CO7 to CO12 | `qip-world-model`, `qip-reasoning-engine`, `qip-simulation-engine`, `qip-twin`, `qip-agency`, `qip-agents`, `qip-investment-agents` | Door 1 for outside action |
| 7 | Strategy, models and language | VS1 to VS8, GR6, GR7 | `qip-quant`, `qip-strategy`, `qip-lifecycle`, `qip-opportunity-engine`, `qip-cost-router`, `qip-evolution`, `qip-ai`, `qip-frontier-ai`, `qip-language-providers` | Nothing |
| 8 | Decision and capital | DE1 to DE3, DE5 to DE7 | `qip-capital`, `qip-capital-fabric`, `qip-portfolio`, `qip-portfolio-engine`, `qip-optimization-engine`, `qip-routing` | Nothing in shadow |
| 9 | Risk | RK0 to RK8 | `qip-risk-engine`, `qip-risk`, `qip-survival`, `qip-compliance` | Nothing |
| 10 | Execution, in shadow | EX1 to EX10 | `qip-edge`, `qip-edge-node`, `qip-arbitrage`, `qip-brokers`, `qip-execution-engine`, `qip-peer`, `qip-peer-link`, `qip-confidential` | Door 3 for anything real |
| 11 | Factory, runner and healing | GR8 to GR10 | `qip-release-assurance`, and new crates for the runner | The owner amending the release rule |
| 12 | Business, as drafts | BZ1 to BZ12, MN7, MN9 | `qip-private-markets`; new adapter crates; `frontend/landing` | Door 1 |
| 13 | Treasury and payments, as plans | MN5, MN6 | `qip-treasury` | Door 4 |
| 14 | Platform | PL1 to PL10, PL12 | `qip-api`, `qip-cli`, `qip-deepbrain`, `qip-fastbrain`, `qip-fabricd`, `qip-core`, `qip-contracts`, `qip-events`, `qip-streaming`, `qip-transport`, `qip-storage`, `qip-tls`, `qip-numerics`, `qip-observability`, `qip-telemetry-drain`; `infrastructure/` | A person, for protected paths |
| 15 | Owner's page and letter | PL11 | `qip-web`; `frontend/portal` | Nothing |
| 16 | Quantum bench | DE4 | `qip-quantum`, `qip-quantum-profit` | Nothing. It is last in line for budget |
| | Shared by all | | `qip-kernel` has one integrator for each round. In `qip-acceptance` each track adds its own suite file and edits no other | |

Every one of the 79 crates appears in exactly one row. A new crate joins the track
of the layer it serves.

Rules that keep parallel work from colliding. Each one comes from a collision
that already happened in this repository.

1. **One track, one crate.** If two tracks need the same crate, the one that owns
   it takes a patch from the other.
2. **One integrator for a shared file.** `backend/crates/runtime/qip-kernel/src/platform.rs`
   is edited by many tracks. One session merges for each round. The others hand it
   patches.
3. **Claim a number before you use it.** A decision record's number is claimed in
   the index, in its own commit, before the body is written. Counting is not
   allocating: six sessions once read the same highest number and wrote the same
   next one.
4. **Claim a register row the same way.** Add the row's ID to the plane's file
   first. Blocks of numbers for each plane are in 18.7.
5. **Never quote a count. Run the command.** A number written down is a number
   measured on somebody else's half-finished edit.
6. **A session that reaches a closed door stops there** and picks other work.
7. **Protected paths need a person.** Workflows, rules files, the check scripts,
   the allow-list, the Terraform variables, environment files and decision records
   are changed by an agent only with a person's approval.

### 18.6 How one session picks up work

1. Read the layer's entry. Read the rules files its plane names.
2. Read `docs/blueprint/components/backlog.md` for what comes next, then the
   layer's first open row in the register (18.7). If the layer has no rows yet,
   writing them is the task.
3. Run the commands in the entry's "In the tree" row. The tree may have moved
   since 2026-12-29. Trust the tree.
4. Create a branch. Build the step. It ends in a test.
5. Prove the test: break the implementation, see the test fail for the right
   reason, restore it byte for byte, see it pass. Report the mutation.
6. Run every gate that applies: format, lint at zero warnings, the tests with
   `--no-fail-fast`, the dependency policy, the secret scan. Quote the output. A
   gate that did not run is reported as not run.
7. Open a pull request whose body names any rule file it changes. Merge to `main`
   when the required checks are green. Delete the branch.
8. Update the register row with the evidence. Do not edit the checkboxes in this
   file: they are a dated snapshot.

### 18.7 Turning layers into register rows

The register is two sets of files with one row for each requirement:
`docs/blueprint/requirements/` says what is required, and
`docs/blueprint/assessment/` says where it stands. `qip blueprint render` builds
the readable views from them, and `qip blueprint check` fails when a view is
stale.

**The first task** is a small change to the register tool. Its `cite` function in
`backend/crates/apps/qip-cli/src/blueprint.rs` knows the codes `M`, `G`, `M12`,
`G3` and `M13`. It needs a code `M15` for this edition that prints the layer and
no page number, with a test beside the one for v13.0.

**Files.** One pair for each plane, so that tracks do not edit the same file:
`R15-KN.json`, `R15-PE.json` and so on, in both directories.

**IDs.** `R15-<DOMAIN>-<number>`. The domain is one of the 31 the tool already
knows. The number comes from the plane's block.

| Plane | Numbers | Usual domains |
|---|---|---|
| KN | 15000 to 15199 | GOV, ARCH, SEC |
| PE | 15200 to 15399 | DATA, EVID, TICK |
| CO | 15400 to 15599 | WORLD, REASON, AMBIENT, AGENCY |
| VS | 15600 to 15799 | MODEL, COVERAGE, ASSET |
| DE | 15800 to 15999 | CAPITAL, QUANT, ASSET |
| EX | 16000 to 16199 | REFLEX, MESH, EXEC, EVENT |
| RK | 16200 to 16399 | RISK, RES |
| MN | 16400 to 16599 | LEDGER, FINOPS, CAPITAL |
| BZ | 16600 to 16799 | COMMERCE, AGENCY |
| GR | 16800 to 16999 | EXPAND, MODEL, CICD |
| PL | 17000 to 17399 | ARCH, FABRIC, CONTRACT, GCP, SEC, OBS, CICD, RES, FINOPS, API |

**From a layer entry to rows.**

| In the layer entry | Becomes | Fields |
|---|---|---|
| Each open build step | One row of kind `capability` or `process` | `statement` is the step. `verification.check` is the test it ends in |
| Each bullet under "Contract" | One row of kind `invariant` or `contract` | `verification.method` is `unit` or `property` |
| Each row of "Proof" | One row of kind `metric` | `verification.method` is `acceptance`, or `plan` when "Measurable from" is not "Now" |
| "Waits on" | `blocked_by` in the assessment | A door, a decision record or another row |
| "In the tree" | `current` and `evidence` in the assessment | Paths and test names, never line numbers |
| "Sources" | `sources` in the requirement | `doc` is `M15`, `section` is the layer's ID and name |

A row is written once and is never reworded to make it pass. A requirement that
turns out to be wrong is withdrawn with a reason, and the reason stays.

On 2026-12-29 the layer entries hold @@OPEN_STEPS@@ open build steps,
@@DONE_STEPS@@ ticked ones and @@PROOF_ROWS@@ proof rows. That is the size of the
register this edition needs, before the open rows of the earlier editions that
still apply.

### 18.8 The cut line

**Waits until income pays for it (Phase 21).** These stay in the design and out of
the early build.

| What waits | Why | Layer |
|---|---|---|
| More than one region, and a cell in each | A second region doubles fixed cost and adds nothing until one cell is profitable | PL6, EX6 |
| A service plane in each region and a global database | The lean runtime does the same work for one region | PL1, PL5 |
| Multi-leg arbitrage across venues | It needs capital resting at several venues and pays only at size | EX6 |
| Market creation | It needs a licence, and a market people want to trade | EX5 |
| Physical goods | People still do the physical work. Start with what is digital | BZ8 |
| A run on quantum hardware | The bench earns its allowance on a simulator first | DE4 |
| Its own model weights beyond distillation | Renting is cheaper until volume is proven | GR7 |
| Tens of thousands of strategies | A handful that pass honest testing come first | EX2, VS4 |

**Changed, not removed.** ADR 0769 keeps every capability of the earlier editions in
scope: cost or difficulty can move one later and cannot remove it. Appendix E lists
what takes another form here, what has no layer yet, and the one place where this
text proposes a change to v14.0.

### 18.9 Decisions this plan needs

This plan is a target. Each row is a decision only the owner can make, the
record or rule it touches, and the phase that cannot start without it. Nothing in
this table is decided by publishing this file.

| # | Decision | Touches | Needed before |
|---|---|---|---|
| D1 | Accept the direction: real money as the target, through four doors, with five locks | ADR 0768, proposed | Phase 14 |
| D2 | Say what this text becomes: the detailed design under v14.0, a new governing edition, or a draft that stays off `main` | ADR 0769, decision 1, refuses a new edition. Replacing v14.0 needs a record that supersedes it | Phase 14 |
| D3 | The kernel becomes a separate small program with its own identity and keys | A new record. `.claude/rules/architecture/00-boundaries.md` | Phase 14 |
| D4 | A language model's forecast may be one scored input to a blend | ADR 0768 inside change 5. Invariant I3 of v13.0 | Phase 15 |
| D5 | Raw content may be kept where the licence allows, in a bounded store | ADR 0768 inside change 4. The pass-through rule of GCP v3.0 | Phase 15 |
| D6 | Door 1 and Door 2: act outside and book real income | ADR 0114 D8, ADR 0157, ADR 0153 decision 7, ADR 0766 decision 3. `CLAUDE.md` and `.claude/rules/10-product-direction.md` on who the users are | Phase 16 |
| D7 | The judge may release changes outside the kernel | `.claude/rules/02-change-management.md`. ADR 0114 D8. The deploy workflow | Phase 17, for self-release |
| D8 | The autonomy ladder moves at a release that passed the judge, inside a ceiling the owner signed | A new record. `.claude/rules/domains/risk-and-execution.md` on who may change autonomy | Phase 17 |
| D9 | Other languages and automatic package admission, outside the money core | ADR 0001, ADR 0011, ADR 0109. `CLAUDE.md` | Phase 17, where a module needs it |
| D10 | Door 3: real orders at one named venue | ADR 0003, ADR 0023, ADR 0106, ADR 0108, ADR 0766 decision 3. `.claude/rules/01-security-and-safety.md`. The three fences | Phase 19 |
| D11 | The first-order review count, and whether trading continues after 30 days | ADR 0108 P9 and its 30-day end | Phase 19 |
| D12 | Door 4: pay and transfer by itself | ADR 0021 | Phase 20 |
| D13 | The numbers of Part 17.3 | The lock policy | The phase each row names |
| D14 | The second person. `Pilot`, `Scaled`, a model pack and the return of a withdrawn venue each need two different enrolled people, which one owner cannot be. Name one, or record a change to the rule | VS5, VS6, EX7, KN7. A new record if the rule changes | Phase 19 |
| D15 | Where credentials live. v14.0 section 70 puts a vault in the kernel. This text uses the cloud secret store and keeps the kernel empty | v14.0 section 70 | Phase 14 |

### 18.10 Done when

- The first slice of 18.4 has run 30 days unattended.
- Q1 has an answer in at least one category, and the answer is on the owner's
  page whichever way it came out.
- Every layer of Part 3.4 has rows in the register, and no layer's status in the
  register is better than its entry's evidence supports.
- Two sessions on different tracks have merged on the same day without touching
  the same file.

---
