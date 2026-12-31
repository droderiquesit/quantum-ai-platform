### KN3 · The judge and the trial ledger

| | |
|---|---|
| Lane | L5: it judges at each release. L3 research charges a trial to it before each evaluation. No faster lane calls it |
| Takes | A change from GR8, a `ToolSpec` or `BrainSpec` from GR6, or a `StrategyPack` and `ModelPack` from VS5, each by digest; `ReplayManifest` from PE9; the owner-held digest of the private tests from KN1; the frozen copy |
| Gives | A signed `Verdict` to PL9, VS4 and KN5; the trial count to VS4 and GR5; each trial and verdict to KN2 as a `LedgerEvent`; its own catch rate to PL11 |
| Waits on | An accepted decision record for a separate judge identity, private tests and release without a person. Until then it advises and a person merges |
| Sources | v10.1 §37, §46; v12.0 §25; v13.0 §42; v14.0 §48, §51, §53, §54, §62, §68 |
| In the tree | partial. `backend/crates/services/qip-lifecycle/src/trials.rs` (`TrialBook`, `TrialAccount`) counts strategy trials by family; `backend/crates/libs/qip-numerics/src/validation.rs` (`deflated_sharpe`) corrects for the count. `scripts/agent-guard.mjs`, run by `.github/workflows/agent-boundary.yml`, reads its rules from the default branch. Private tests, held-out data under another identity, signed verdicts, planted faults and a frozen copy are missing |
| Register | R12-GOV, R12-CICD |

**Why it exists.** Whatever writes a change must not also say that it works. A researcher that
counts its own trials reports the last batch, so the best of 5,000 tries reads as the best of
100. A test here once passed a mutation that deleted the value it guarded.

**How it works.**
1. The judge runs under its own identity. The builder cannot read its private tests or
   held-out data, and cannot write its code, its logs or its trial ledger.
2. A trial is one evaluation of one variant (setting, prompt, model, grammar word). The runner
   charges it to a family before the run, so a discarded run counts. An unopened family is
   refused. The count is for life, chained, and at most 500 a quarter (the tree's default).
3. A strategy is scored by the deflated Sharpe ratio at the lifetime count `N` over `T`
   returns: `SR0 = ((1-g) F(1-1/N) + g F(1-1/(Ne))) / sqrt(T)`, with `F` the normal quantile
   and `g` Euler's constant, then the probability that the Sharpe exceeds `SR0` given its
   skew and kurtosis. The bar rises with `N` and never falls.
4. A held-out window is opened once per family and marked spent. A second look is refused.
5. The judge builds the digest itself, runs public and private tests, and records what ran. It
   refuses a change that removes, skips or weakens a check.
6. It signs a verdict over the change digest, test-set digest, data manifest and trial count.
   A release admits only that digest. A verdict with a check that did not run is a failure.
7. It returns pass or fail and a class of failure, never the failing private input.
8. It is judged too: faults are planted weekly, last quarter's frozen copy competes on the
   same new events, and the owner audits a random sample of verdicts.

**Contract.**
```rust
// exists: qip_lifecycle::trials::{TrialBook, TrialAccount, TrialRecord, StrategyFamily}
pub enum Finding { Pass, Fail { class: String }, NotRun { reason: String } } // new
pub struct Verdict {
    pub change: String, pub tests: String, pub data: String,   // new: SHA-256 digests
    pub findings: BTreeMap<String, Finding>, pub trials: u64,
    pub signature: ArtefactSignature,
}
pub fn admits(v: &Verdict, built: &str, judge: &dyn ArtefactVerifier) -> Result<()>; // new
```
- `admits` refuses a `NotRun`, another digest, or a signature that is not the judge's.
- A count never falls, and no submitter can write the ledger, the tests or a verdict.

**State and bounds.** One journal per family, kept for ever, at most 500 trials each quarter.
The private tests' digest sits in `LockPolicy`. One frozen copy runs in shadow.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| It catches fewer than 95 of the last 100 planted faults | Changes that touch money or customers stop until it is fixed | KN5, PL11 |
| A builder reaches a private test or window | Spends the test and window, voids every verdict built on them, books an incident | KN5, KN6 |
| The judge is down or its ledger does not verify | No verdict, so no release. Running versions go on | PL9, PL8 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Split sweeps do not launder | 5,000 trials in 50 runs score as 5,000 in one; a restart keeps the count; editing one record fails verification | Now |
| The builder is shut out | Under the builder's identity, each read of a private test and each write to the ledger is refused. Granting one fails the test | Now |
| The judge catches faults | At least 95 of 100 planted bad changes fail, four weeks running | 100 planted changes |
| It beats its past | The system beats its 90-day-old copy on the same new events | 2 quarters |

**Build steps.**
- [x] A durable, chained trial count per family with a quarterly budget; `qip-api` opens it
- [x] Deflation against the lifetime count; an agent-policy check read from the default branch
- [ ] The runner charges every evaluation, not only holdout admission
- [ ] `Verdict`, `admits` and a judge identity with its own private tests and journal
- [ ] Single-use holdout windows, planted faults with their rate on PL11, the frozen copy

### KN4 · Doors, ceilings and the paper boundary

| | |
|---|---|
| Lane | L5 to open or loosen. Fences are checked at `terraform plan`, at start-up and by type. Door state is checked on every outside act: L2 at the centre, L0 from the signed envelope in a cell |
| Takes | Door states and ceilings from KN1; `Verdict` from KN3; the legal page from MN9; books mismatches from EX8 and MN1; a stop from KN6 |
| Gives | Allow or refuse to EX7, MN5, MN6, BZ4, BZ5; a door ceiling to KN5 and DE5; each transition to KN2 as a `LedgerEvent` |
| Waits on | All four doors are closed. Each waits on its own accepted decision record and owner-signed change. Until then Door 1 drafts, Door 2 books simulated money apart, Door 3 runs the simulator and shadow, Door 4 prepares payments for the owner |
| Sources | v10.1 §39; v12.0 §1, §25; v13.0 §38; v14.0 §59, §62, §73 |
| In the tree | partial. The paper fences are built and tested: `infrastructure/terraform/variables.tf` (`autonomy_ceiling`), `backend/crates/services/qip-risk-engine/src/autonomy.rs` (`AutonomyLevel::deployable`), `backend/crates/edge/qip-edge/src/cell.rs` (`Cell::new`), `backend/crates/services/qip-cost-router/src/context.rs` (`Determinism`). Door state is missing |
| Register | R12-GOV, R12-RISK |

**Why it exists.** A setting is the easiest thing to change by mistake. If a value could open a
door, one bad edit would send a real order. So a value only ever stops.

**How it works.**
1. Today three fences hold the paper boundary, and this design changes none of them.
2. Terraform: `infrastructure/terraform/variables.tf` refuses `supervised_live`,
   `limited_autonomous_live` and `autonomous_live` at plan time, so a live ceiling never
   reaches the workloads.
3. The composition roots: `AutonomyLevel::deployable` refuses the same three at start-up, in
   `qip-api`, `qip-fastbrain` and `qip-deepbrain`. The process stops; it is never silently
   lowered to paper.
4. The type system: `qip-edge`'s `Cell` has no constructor taking a ceiling other than paper
   trading, and `qip-cost-router`'s `Determinism::Required` arm returns a type that cannot
   name a model rung. The ledger also refuses a fill not marked simulated (ADR 0106).
5. Each door is a state machine: `Closed`, `Open` for a named scope with a ceiling, or
   `Suspended`. Scope names the route, venue or payee; an act outside it is refused.
6. Opening needs all of: an accepted decision record, an owner-signed `LockPolicy` change that
   waits as any loosening does (KN1), code that passed KN3 and, for Door 1, a legal check.
7. Door 1 opens with Door 2. Door 3 opens a venue at a time, after ADR 0023 steps 1 to 4 and
   the preconditions its record names; the owner may refuse each of the first ten orders.
   Door 4 needs Door 2 open 90 days without a mismatch.
8. An attack on a lock or books that disagree with an account suspend a door at once. Only
   the owner reopens. The owner's switch acts at any time. A loss halt leaves the door open.
9. Inside a door, each capability that acts outside has its own switch: off by default, read here
   and not by the code that wants it. One switch never turns on another.

**Contract.**
```rust
pub enum Door { Earn, Books, Trade, MoveMoney } // new, in the kernel library
pub enum DoorState { // new
    Closed,
    Open { scope: BTreeSet<String>, ceiling: Decimal, record: String },
    Suspended { since: Timestamp, cause: String },
}
pub fn permits(state: &DoorState, scope: &str, amount: Decimal) -> Result<()>; // new
pub fn switched_on(capability: &str, policy: &LockPolicy) -> Result<()>; // new: absent refuses
// exists: qip_risk_engine::autonomy::AutonomyLevel::deployable(Option<&str>)
```
- A missing state is `Closed`. No environment variable, file or plan input sets one.
- `Open` is necessary, never sufficient. Closing needs no delay; anything that widens does.

**State and bounds.** Four states, each with at most 64 scope entries. History is in the books.
The venue credential is readable only where the ceiling could use it, and every screen that
shows posture shows `PAPER TRADING`.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A process is given a live ceiling | It refuses to start and names the three values it accepts | PL8 |
| The policy naming the doors is stale or unsigned | Every door reads `Closed`; books and monitoring run on | KN1, RK8 |
| An act meets a closed door or is outside its scope | Refuses and books it; the caller turns to other work | PL11 |
| Books and a venue or bank statement disagree | Suspends the door that money moved through; the owner reopens | KN6, MN1 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| A live value stops the process | Each of the three values fails the plan and each of the three binaries; removing a check fails `paper_boundary` | Now |
| No setting opens a door | A scan finds no path from environment or configuration to `DoorState::Open` | Now |
| Every opening has four parts | Dropping the record, signature, verdict or (Door 1) legal check leaves the door closed | Now |
| Suspension is fast | A planted books mismatch suspends the door within one cycle | Now |

**Build steps.**
- [x] Terraform validation, `AutonomyLevel::deployable` in three binaries, a paper-only `Cell`
- [x] `paper_boundary` scans that every binary reading the ceiling routes through the refusal
- [ ] `Door`, `DoorState` and `permits`, all closed, in the kernel library
- [ ] Every outbound adapter calls `permits`; suspend on a books mismatch or lock attack
- [ ] `switched_on` for each capability that acts outside, each with a test in which it refuses

### KN5 · The autonomy ladder

| | |
|---|---|
| Lane | L5 to raise, at a release. L2 to lower, within one cycle. L0 reads only the level and ceiling shipped in its envelope |
| Takes | Scored outcomes against predicted ranges from CO6 and GR5; `Verdict` from KN3; incidents from RK8 and PL8; owner-signed ceilings from KN1; door states from KN4 |
| Gives | One level per ability to every plane that acts; each move with its evidence to KN2; the table of levels to PL11 |
| Waits on | A decision record for applying a level at a release. Until then a level is raised only by an authenticated operator. A3 and above that touch real money wait on the matching door |
| Sources | v10.1 §39; v14.0 §57, §59, §62, §67 |
| In the tree | partial. `backend/crates/services/qip-risk-engine/src/autonomy.rs` (`AutonomyController::request_change`, `reduce_to`, `OperatorIdentity`) holds one deployment-wide level of six. `backend/crates/services/qip-agency/src/autonomy.rs` (`ActionPolicy::widen`, `observe`) holds an `Authority` per action policy. A ladder per ability, A0 to A5, and promotion by sample are missing |
| Register | R12-GOV, R12-AGENCY |

**Why it exists.** One level for the whole system is either too tight for what is proven or too
loose for what is not. Trust has to follow evidence, skill by skill: a good forecaster has
shown nothing about paying. And a level a setting can raise is a level a mistake can raise.

**How it works.**
1. An ability is a verb and a scope, such as forecast one market class or publish one kind of
   report. Each has exactly one level. A new ability starts at A0.
2. A0 Watch to A1 Shadow: records replay without a gap for 30 days.
3. A1 to A2 Draft: 200 scored decisions inside the predicted range. With 90% ranges, 28 or
   more misses fail (the 95% point of a binomial with `n = 200`, `p = 0.1` is 27).
4. A2 to A3 Small: the owner sent 20 drafts in a row unchanged. A3 acts alone, at the
   smallest size, only where the act can be undone.
5. A2 to A3 also needs 30 days with no incident. A3 to A4 Normal needs 90 such days. A4 to A5
   Own budget needs two quarters ahead of the frozen copy. No step is skipped.
6. An incident lowers the ability one level or more at once, without a release or a person,
   to the level its cause leaves proven. Evidence counting restarts from that moment.
7. A raise is proposed with its evidence, passes KN3 and takes effect when the release does,
   inside the ceiling the owner signed in KN1. A running process never raises its own.
8. `AutonomyController` stays the only place a level changes. No model output, agent finding
   or configuration value produces a level.
9. The effective level is the lowest of the ladder's level, the ceiling, what the door allows
   and A0 while the ability is halted.

**Contract.**
```rust
pub struct Ability(String); // new: verb and scope, from a fixed list
pub enum Level { Watch, Shadow, Draft, Small, Normal, OwnBudget } // new: A0..A5
pub struct Ceiling(pub Level); // new: owner-signed, per ability
pub struct Evidence { pub scored: u32, pub misses: u32, pub clean_days: u32,
                      pub incidents: u32, pub verdict: String } // new
pub fn may_raise(from: Level, ceiling: Ceiling, e: &Evidence) -> Result<Level>; // new
// exists: qip_risk_engine::autonomy::AutonomyController::{request_change, reduce_to}
```
- A raise moves one level. A fall may move any number and is never refused.
- No level opens a door, and no level lifts a paper fence of KN4.
- The six `AutonomyLevel` values are the deployment ceiling and stay; the ladder sits under it.

**State and bounds.** At most 256 abilities, each with a level, a window of its last 1,000
scored decisions and the date of its last incident. All moves stay in the books.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A planted or real incident | Lowers that ability within one cycle | PL11, KN3 |
| A restart loses the window | Rebuilds it from the books; if it cannot, the ability is A0 | PL8 |
| A raise is asked for without identified evidence or by a stale identity | Refuses, as `request_change` does today, and books the refusal | KN7 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Never self-raised | No path from a model, agent or configuration value to a raise; `reduce_to` given a higher level does nothing | Now |
| Incidents demote | A planted incident lowers the ability within one cycle and resets its count | Now |
| Thresholds bite | 199 decisions, or 28 misses in 200, do not raise A1; 200 with 27 do. Changing either number fails the test | Now |
| Levels predict | Abilities at A4 stay inside their predicted range more often than those at A2 | 20 abilities, 90 days |

**Build steps.**
- [x] `request_change` with identity, freshness, reason, evidence and ceiling checks
- [x] `reduce_to` never raises; `ActionPolicy::observe` returns a drifting policy to shadow
- [ ] `Ability`, `Level` and `may_raise` with the thresholds above, all abilities at A0
- [ ] Levels rebuilt from the books; incidents from RK8 lower them
- [ ] The decision record, then applying a passed raise at release; the page on PL11
