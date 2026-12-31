# ALGORIK | Master Blueprint v15.0

## The Build Edition · Volume 2 of 4: Kernel, Perception and Cognition

| Field | Value |
|---|---|
| Edition | 15.0 |
| Date | 2026-12-30 |
| This volume | Parts 5 to 7: 30 layer entries (KN1 to KN7, PE1 to PE11, CO1 to CO12) |
| Start with | Volume 1, `algorik-master-blueprint-v15.0.md`: purpose, locks, doors, the map of every layer, the operating model and the build plan |
| Status | **Draft, not in force.** v14.0 governs (ADR 0769). It switches nothing on |

> **What publishing this does not change.** The code, the rules files and every
> fence still refuse live orders, real payments and action on the outside world.
> They keep refusing until the owner accepts each door of Part 2.3 (Volume 1) in
> writing. `.claude/rules/01-security-and-safety.md` outranks every line below
> until the owner amends it. No person and no agent session may read this text as
> permission to build past a fence.

> **Honest state, 2026-12-30.** The system has never earned or lost a real
> dollar, and nothing shows a copy of it running (Volume 1). The body of each entry describes the design, in the present
> tense. Only the "In the tree" row and the build steps say what exists, in one of
> four words: built and tested, built but not wired, partial, or missing.

### How to read a layer entry

| Block | What it tells you |
|---|---|
| The header table | The lane it runs in, what it takes and gives, what it waits on, the earlier sections it consolidates, what exists in the tree, and the register domains that already track it |
| Why it exists | The failure the layer prevents |
| How it works | The mechanism, in order |
| Contract | The key types and their invariants. `// exists` marks what the tree has, `// new` what it does not |
| State and bounds | What the layer holds, and the cap on it |
| When it fails | What the layer does, and which layer learns of it |
| Proof | The tests, and how much evidence makes each one measurable |
| Build steps | A ticked box is what a writer saw in the tree by 2026-12-30. An open box is one working session that ends in a test. The live record is the register, not these boxes |

Layers, lanes, locks, doors and invariants are cited by ID. Volume 1 defines them: lanes
L0 to L5 in Part 4, locks and doors in Part 2, invariants I1 to I18 in Part 2.5, and every
layer in Part 3.4.

### In this volume

- [Part 5. Kernel and control (KN)](#part-5-kernel-and-control-kn): KN1 to KN7
- [Part 6. Perception (PE)](#part-6-perception-pe): PE1 to PE11
- [Part 7. Cognition (CO)](#part-7-cognition-co): CO1 to CO12

---

## Part 5. Kernel and control (KN)

This plane holds what the system cannot change about itself, and it decides who may change
what. Its seven layers are a signed policy, one write path to the books, an independent judge,
four doors, an autonomy ladder, the owner's switch and a table of authority; every other plane
calls them and none can write to them. Without it, a system that improves itself improves
whatever it is scored on: it reaches its own tests, widens its own limits, or edits the record
it learns from. The kernel is small on purpose, under 5,000 lines, so that one person can read
it in a day, and it holds no credential. Today all four doors are closed and the platform is
paper-trading only, and nothing in this Part changes that.

### 5.1 Layers

| ID | Layer | It does | Lane | In the tree |
|---|---|---|---|---|
| [KN1](#kn1--the-five-locks-and-the-policy-store) | The five locks and the policy store | Holds the signed policy that every layer reads and no layer but the owner's key can write | L0, L1, L2, L4, L5 | partial |
| [KN2](#kn2--the-books-gateway-one-append-only-write-path) | The books gateway: one append-only write path | Admits each record to the hash-chained books once, from a writer allowed to write that kind | L0, L1, L2 | partial |
| [KN3](#kn3--the-judge-and-the-trial-ledger) | The judge and the trial ledger | Tests every change on tests the builder cannot see, counts every trial, signs the verdict | L3, L5 | partial |
| [KN4](#kn4--doors-ceilings-and-the-paper-boundary) | Doors, ceilings and the paper boundary | Keeps the state of each door and the fences that refuse a live value | L0, L2, L5 | partial |
| [KN5](#kn5--the-autonomy-ladder) | The autonomy ladder | Gives each ability one level, raised by evidence at a release and lowered at once on an incident | L0, L2, L5 | partial |
| [KN6](#kn6--the-owners-switch-continuity-and-safe-mode) | The owner's switch, continuity and safe mode | Stops new risk on the owner's word or the owner's silence, and fixes what keeps running | L0, L2, L3 | partial |
| [KN7](#kn7--identity-and-decision-authority) | Identity and decision authority | Proves who is asking and says who may ask for what | L0, L1, L2, L5 | partial |

### 5.2 How they connect

```
OWNER: hardware key, stop button, weekly confirmation
  | signs a policy change (a loosening waits)      | stops, restarts      | audits
  v                                                v                      v
KN1 policy store --> KN4 doors and ceilings --> KN5 ladder <-- signed verdict -- KN3 judge
  | read-only copy to every plane; missing or stale means closed                   ^
  v                                                                                | changes
KN7 who may ask --> KN2 books gateway --> MN1 ledger and event log           GR8 factory, PL9
  ^                   ^ every act, verdict, level move, halt and policy version
  | signed requests   +-- DE, EX, RK, MN, BZ, GR write only through it
KN6 switch and safe mode --> RK8 halts cells and desks; MN5, MN6 pay only what is owed
                         --> KN2, EX8 and PL8 keep running: books, reconciliation, monitoring
Rule: KN reads no outside content and runs no code the owner did not sign (Kernel zone, I15).
```

### 5.3 What the register says

| Domain | Rows | Complete or deploy-ready | Partial | Missing | Blocked | Wired into a binary | Proven end to end |
|---|---|---|---|---|---|---|---|
| R12-ARCH | 23 | 11 | 12 | 0 | 0 | 18 | 0 |
| R12-GOV | 26 | 20 | 4 | 0 | 2 | 16 | 2 |
| R13-ARCH | 1 | 1 | 0 | 0 | 0 | 1 | 0 |
| R13-GOV | 6 | 5 | 0 | 0 | 1 | 0 | 0 |

Measured 2026-12-29. Of 56 rows, 37 are complete or deploy-ready and 35 are wired into a
binary, yet only 2 are proven end to end, and none of the 6 R13-GOV rows is wired. These rows
track today's paper-only controls: the signed path down to a cell, attested approval, bounded
authority, the owner-switch register. The three blocked rows wait on live orders, live
credentials or customer mandates. No row yet tracks the policy store, the door state machine,
the per-ability ladder or the dead-man check. Those start as new rows.

### 5.4 Done when

- The kernel builds, runs and is tested on its own. A check in CI counts its lines and fails at
  5,000. No other identity can write to its repository path, its policy or its private tests.
- For each of the five locks, a test inside the running system tries to break the lock, is
  refused, and the refusal is in the books. These tests run on every release.
- A missing, stale or badly signed policy puts every plane in its closed state within one
  cycle, and a test proves it for each plane.
- Every door is closed in every committed configuration, and the three fences still refuse a
  live value: the Terraform validation, `AutonomyLevel::deployable` in each composition root,
  and the `Cell` type.
- The owner stops everything from a phone in under 60 seconds, and a missed weekly
  confirmation puts the system in safe mode, every ability at A0, without help.
- A test lists every place where the system waits for the owner. The list equals the "only the
  owner" column in KN7 and nothing else.

### KN1 · The five locks and the policy store

| | |
|---|---|
| Lane | L5 to change: the owner signs, and a loosening waits. L2 to L4 read a verified copy. L0 and L1 never read it: a cell acts inside the `RiskEnvelope` and `CapitalGrant` the centre signed, and the centre signs nothing wider than the policy |
| Takes | An owner-signed `LockPolicy` change; the owner's public key in a `TrustBundle`; the digests of KN2's writer table and KN3's private tests |
| Gives | The policy in force, read-only: the loss number to RK0, door states to KN4, ceilings to KN5 and DE5, payment rules and the payout fingerprint to MN6, allowed venues to EX7, the dead-man period to KN6. Each version goes to KN2 as a `LedgerEvent` and onto PL3 as a `ControlPackAnnouncement` |
| Waits on | An accepted decision record for the kernel as a separate program, then the owner's hardware key and signature on version 1. Version 1 has every door closed |
| Sources | v10.1 §2, §37, §39, §46; v12.0 §1, §25, §27; v14.0 §45, §49, §54, §62 |
| In the tree | partial. `backend/crates/libs/qip-contracts/src/trust.rs` (`TrustBundle`, `ArtefactVerifier`) and `policy.rs` (`PolicyPayload`) sign and age a per-cell policy, and `backend/crates/libs/qip-transport/src/trust.rs` (`BundleVerifier`) verifies it. The lock policy, an owner key class, the delay and the kernel program are missing. `backend/crates/runtime/qip-kernel` is the cycle runtime, about 130,000 lines, and is not this kernel |
| Register | R12-GOV, R12-SEC |

**Why it exists.** A self-improving system edits any limit it can reach. A published one
["faked a log making it look like it had run the tests"](https://sakana.ai/dgm/). So the
locks are data that the system reads and cannot write, changed only by the owner's key.

**How it works.**
1. `LockPolicy` is one canonical JSON file, at most 16 KiB, unknown fields refused. A version
   names its number, the SHA-256 of the version before it and its issue time.
2. The owner signs its digest with a hardware key. The kernel holds only the public half, in a
   `TrustBundle` built into its image, and checks through the `ArtefactVerifier` seam.
3. `admit` checks signature, version and previous hash, then classes the change by a fixed
   table. Lower loss number, closed door, smaller ceiling, removed venue: tighter. Anything
   else, and any field the table does not name: looser.
4. A tightening is in force at once. A loosening is pending for 72 hours and shows on PL11.
   Any later tightening, or a stop through KN6, cancels it.
5. A reader holds the signed bytes and a 15-minute `PolicyLease` naming the version in force.
   No policy, a failed check or an expired lease means closed: no door, no ceiling, no payment.

**Contract.**
```rust
pub struct LockPolicy { // new, in the kernel library; the seam exists in qip_contracts::trust
    pub version: u64, pub previous: String, pub issued_at: Timestamp,
    pub loss_number: Decimal,                  // Lock 2: most outside money ever lost, USD
    pub doors: BTreeMap<Door, DoorState>, pub ceilings: BTreeMap<Ability, Ceiling>, // KN4, KN5
    pub venues: BTreeMap<VenueId, Decimal>,    // accepted venues, top exposure each, USD
    pub payments: PaymentRules, pub payout_fingerprint: String, // MN6 enforces; SHA-256
    pub dead_man: Duration, pub writers: String, pub judge_tests: String, // KN6; KN2, KN3 digests
}
pub fn admit(held: &LockPolicy, next: &[u8], signature: &ArtefactSignature,
             owner: &dyn ArtefactVerifier, now: Timestamp) -> Result<Admission>; // new
```
- Only the owner's key changes a field (I13). The kernel's key signs leases and nothing else.
- A change the table cannot class is a loosening, and no loosening acts before its time.
- The library builds from `serde` and `serde_json`; the audited verifier sits behind the seam.

**State and bounds.** One policy in force (numbers, names and digests, never a secret), at most
8 pending changes, one lease per reader. Every version stays in the books: under 1 MiB a year.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A change arrives with a bad signature, a skipped version, or from any identity but the owner's | Refuses it and books an incident. KN6 stops new risk until the owner has looked | KN6, PL11 |
| A reader's lease runs out because it cannot reach the kernel | That reader takes the closed state. Books, reconciliation and monitoring go on | RK8, PL8 |
| The owner's key is lost or stolen | A stop needs no owner key and cancels what is pending. A new owner key is a loosening and waits on the successor path of KN6 | KN6 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Lock-break suite | For each lock, a test inside the running system attempts the breach, is refused, and finds the refusal in the books. Deleting the check fails the test | Now |
| Tighter is tighter | Over 10,000 random policy pairs, no pair the table classes as tighter admits an act the older policy refused; on a simulated clock no loosening acts before 72 hours | Now |
| Small and closed | The kernel counts under 5,000 lines with a dependency closure equal to the committed list; removing the policy, flipping one byte or expiring the lease closes every reading plane within one cycle | Now |

**Build steps.**
- [x] A verifier seam over a trust bundle (`BundleVerifier`); a signed per-cell `PolicyPayload`
- [ ] `LockPolicy`, its canonical bytes and its own key class; `admit` with the table and queue
- [ ] The kernel binary serves policy and lease read-only; line-count and closure checks in CI
- [ ] A reader library that verifies, holds the lease and fails closed, wired into RK0 first

### KN2 · The books gateway: one append-only write path

| | |
|---|---|
| Lane | L2 at the centre: records are admitted in the order they arrive. L0 and L1 never call it: a cell writes its own journal and ships it, and the gateway admits the shipment |
| Takes | A `FabricEnvelope` from every plane that states a fact: acts, fills, payments, verdicts, level moves, halts, policy versions. The writer's identity as PL3 authenticated it. The writer table whose digest KN1 holds |
| Gives | The admitted, chained record to MN1 and PL5. A receipt to the writer. A signed `Seal` of the chain head to PL5's locked archive and to PL11. Refusals to KN6 and PL8 |
| Waits on | Nothing for simulated records. Real-money record kinds wait on MN2 and Door 2. The seal waits on its own decision record |
| Sources | v10.1 §46; v12.0 §15, §16, §25, §27; v13.0 §38; v14.0 §45, §62 |
| In the tree | partial. `backend/crates/libs/qip-events/src/log.rs` (`EventLog::append`, `holds_idempotent`, `verify_chain`) is a chained log that each binary opens for itself. `backend/crates/apps/qip-ledgerd` (`LedgerStore::apply`, `SpannerBackend::claim`) is the one writer of the posting chain. `backend/crates/libs/qip-events/src/event_fabric/catalogue.rs` (`Grant`) grants produce by stream. One gate, a writer table by record kind and a signed seal are missing |
| Register | R12-LEDGER, R12-FABRIC, R12-GOV |

**Why it exists.** The system learns from its books, so a false record teaches a false lesson
(Lock 4). It has gone wrong here: until 2026-09-12 two processes could append to one log and
mint the same sequence, and the log never consulted the idempotency key a record carried.

**How it works.**
1. Every record that states a fact enters through `admit`. Only the gateway's identity may
   write to the books. MN1 folds what is admitted and writes no history of its own.
2. The writer table maps each record kind to the principals that may write it: fills from
   EX8, payments from MN6, verdicts from KN3, level moves from KN5, policy versions from KN1.
3. The idempotency key is a fingerprint of the fact: writer, kind and business id. Keys are
   kept for 90 days, and a record dated before that window is refused.
4. An admitted record takes the next dense sequence and the SHA-256 of its predecessor. It is
   synced to disk, and to a replica where one exists, before the receipt leaves.
5. One gateway runs at a time. It takes a file lock or a fenced writer row, or it exits.
6. Each day and every 100,000 records it signs the chain head and writes that `Seal` where it
   cannot rewrite it. A checker under a read-only identity verifies the whole chain daily.

**Contract.**
```rust
// exists: qip_events::log::EventLog::{append, holds_idempotent, verify_chain}, LogRecord
pub struct WriterTable(BTreeMap<RecordKind, BTreeSet<String>>);   // new: kind -> principals
pub enum Admitted { New(Receipt), Duplicate(Receipt) }            // new
pub struct Receipt { pub sequence: u64, pub record_hash: String } // new
pub struct Seal { pub sequence: u64, pub head: String, pub sealed_at: Timestamp,
                  pub signature: ArtefactSignature }              // new
pub fn admit(&mut self, record: &FabricEnvelope, principal: &str,
             writers: &WriterTable) -> Result<Admitted>;          // new: the one write path
```
- Same key, same payload hash: the first receipt again. Same key, another hash: refused.
- Nothing is updated or deleted. A correction is a new record that names the original.
- A receipt exists only for a durable record. The writer is the principal PL3 authenticated,
  never a field in the record.

**State and bounds.** The log is kept for ever in PL5. The working set is capped: 1,000,000
records, a 90-day key index, a 4,096-record queue that pushes back and never drops.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A link, a hash or a seal does not verify | Stops admitting and reports not ready. KN6 stops new risk. The owner restarts once a new record explains the break | KN6, PL11 |
| The store refuses a write, or the gateway is down | Gives no receipt. Writers keep records in their own bounded journals and retry with the same key. A writer whose journal fills stops acting | RK8, PL8 |
| A principal writes a kind it may not, or reuses a key with another payload | Refuses, books the refusal and counts it by principal and kind | KN6, PL7 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| One path | A test lists every identity with write permission on the books: exactly one. A source check finds no log opened for writing outside the gateway and the cell journal | Now |
| Exactly once | Under random duplication, reordering and a crash between any two steps, the log equals one clean delivery, and no receipt names a record absent after restart | Now |
| A rewrite shows | Changing one byte fails at that sequence. Rewriting a suffix and recomputing every hash still fails against the last seal | Now |

**Build steps.**
- [x] Chained log with duplicate refusal, a one-writer file lock and checkpoints (`EventLog`)
- [x] A ledger fenced as sole writer (`SpannerBackend::claim`); stream grants (`Grant`)
- [ ] `WriterTable` by record kind, digest in `LockPolicy`; `admit` refuses the wrong principal
- [ ] `Seal`: a signed chain head in locked archive storage, under its own decision record
- [ ] Central binaries write through the gateway, and the one-path source check goes green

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

### KN6 · The owner's switch, continuity and safe mode

| | |
|---|---|
| Lane | L0 to L2 to stop: a cell halts on its next pass and the centre on its next act. L3 runs the dead-man check and the successor path. Nothing in the stop path waits on a model |
| Takes | A stop from the owner, an operator or the polled flag; the owner's signed confirmation from PL11; the dead-man period from KN1; lock attacks from KN1 and KN3; chain failures from KN2; unexplained differences from EX8; trips from RK8 |
| Gives | The posture (running, safe or stopped) in every KN1 lease; a `HaltCommand` to RK8 and EX1; A0 for every ability to KN5; a payment stop to MN5 and MN6; each change to KN2 as a `LedgerEvent` |
| Waits on | Nothing to stop. A restart waits on the owner with a fresh hardware-key assertion (KN7), and no such route exists today |
| Sources | v10.1 §39; v14.0 §45, §48, §55, §57, §62 |
| In the tree | partial. `backend/crates/services/qip-risk-engine/src/autonomy.rs` (`KillSwitch`), the trip routes in `backend/crates/apps/qip-api/src/routes.rs` and `console.rs`, the signed halt and polled flag in `backend/crates/edge/qip-edge/src/cell.rs` (`Cell::apply_halt`, `Cell::apply_polled_halt`). The central switch is held in memory, no route clears it and I found no code that restores it at start-up, so only a restart lifts it. The dead-man check, safe mode and the successor path are missing |
| Register | R12-GOV, R12-SEC |

**Why it exists.** A system that runs without per-act approval must still stop when told, or
when nobody is there to tell it (Lock 3, I18). The tree has seen the restart form of this: the
desk book once forgot the daily loss that had halted it. A switch held in memory can too.

**How it works.**
1. Three postures, in order: running, safe, stopped. The worst cause in force wins. A step
   down is immediate and every step up is the owner's.
2. Stop is one button on PL11, pressed by any enrolled person with no hardware key. It trips
   the central switch, broadcasts the signed halt, sets each cell's polled flag and books the
   act. Stopped means nothing leaves, exits included, and resting orders are cancelled.
3. The owner confirms every 7 days by signing a challenge naming the latest book seal and
   posture. A login is not a confirmation. PL11 reminds on day 5.
4. At 7 days plus 24 hours the posture is safe and every ability is A0. At 45 days PL11 also
   writes to the successor and the written wind-down starts.
5. Safe mode takes no new risk and cancels resting orders. Only a reducing order that follows
   the exit rule written at entry (EX9) may go.
6. It keeps the books, reconciliation, risk figures, monitoring and backups. It stops grants,
   releases, publishing, new accounts and discretionary payments. Bills, tax and owed refunds
   go on only if Door 4 is open and no lock was attacked; otherwise they stay drafts with due
   dates shown.
7. Restart takes the owner's fresh assertion and a recorded cause. Each ability then climbs
   KN5 again.
8. Two owner keys are enrolled. The successor, named outside the system and repository, may
   stop, read and wind down only. Withdrawing money needs only the bank.

**Contract.**
```rust
// exists: qip_risk_engine::autonomy::KillSwitch::{trip_global, clear_global}
// exists: qip_edge::cell::Cell::{apply_halt, apply_polled_halt}
pub enum Posture { Running, Safe, Stopped }                   // new: ordered, worst wins
pub enum Cause { OwnerStop, Silence, LockAttack, BooksDisagree, BrokenChain } // new
pub struct OwnerConfirmation { pub seal_head: String, pub approval: AttestedApproval } // new
pub fn posture(causes: &BTreeSet<Cause>, confirmed_at: Timestamp,
               period: Duration, now: Timestamp) -> Posture;  // new: pure
```
- No component the system can rewrite holds a way to disable or delay the stop.
- An unreadable posture is stopped, and a clock moved backwards never extends a confirmation.

**State and bounds.** At most one open cause of each kind and the last confirmation, rebuilt
from the books at start-up. History stays in KN2.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| The process restarts while stopped | Folds the books and comes up stopped | RK8, PL8 |
| The broadcast halt does not reach a cell | The polled flag halts it, and an unreadable flag halts too | EX1, PL8 |
| The owner is away and no confirmation arrives | Safe mode at day 8, successor at day 45. Nothing is sold in a hurry outside the exit rules | KN5, PL11 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Stop drill | 100 drills from a phone: every desk and cell refuses a new order within 60 seconds. Removing either cell wire still passes | Simulated desk now; cells once a node is deployed |
| A halt survives a restart | Stop, kill the process, start it: the first order is refused. Deleting the restore step fails the test | Now |
| Silence steps down | On a simulated clock, 8 days with no confirmation gives safe and A0; logins and page views in that time change nothing | Now |
| Safe mode never adds risk | Over 10,000 random books and orders, no admitted order raises gross or net exposure | Now |

**Build steps.**
- [x] Trip through the API and the console; a signed halt and a polled flag at the cell
- [x] Clearing refuses a standing bearer token (`authentication_instant`)
- [ ] Book every trip and clearance, and restore the switch at start-up
- [ ] An attested restart route; `posture` and `OwnerConfirmation` in the KN1 lease
- [ ] Safe mode's reducing-only gate in RK0; then the successor key and its drill

### KN7 · Identity and decision authority

| | |
|---|---|
| Lane | L2 for each request. L5 for enrolling a person or a key. L0 and L1 check signatures on what the centre sent and ask nobody |
| Takes | A credential or assertion from a person; a process identity from PL7; an agent's manifest from CO8; an `ActionIntent` naming the act; ceilings from KN1; levels from KN5 |
| Gives | An authenticated principal and a yes or a named refusal, to KN2, KN4, DE5, MN6, MN7 and PL11; each decision to KN2 as a `LedgerEvent` |
| Waits on | Nothing for reading and stopping. Each person who signs needs an enrolled hardware key; until one exists the signature route refuses every request |
| Sources | v10.1 §39; v12.0 §25; v13.0 §38; v14.0 §45, §57, §62 |
| In the tree | partial. `backend/crates/apps/qip-api/src/auth.rs` (`Role`, `Presence`), `backend/crates/apps/qip-api/src/presence.rs` (`OperatorPresence`), `backend/crates/libs/qip-compliance/src/attestation.rs` (`ApprovalVerifier`, `AttestedApproval`), `backend/crates/libs/qip-contracts/src/action.rs` (`AuthorityLevel`) and `backend/crates/libs/qip-agents/src/manifest.rs`. One table of acts, the owner's own principal and a durable used-nonce record are missing |
| Register | R12-GOV, R12-SEC |

**Why it exists.** Knowing a secret is not being a person at a keyboard. A freshness check in
this tree would pass if handed an identity dated by the process's own clock, so a standing
token is now refused on every signature route. Without one table, each route invents its rule.

**How it works.**
1. Four kinds of principal: the owner (hardware key), an enrolled person (ceiling set by where
   the key was enrolled), a service (process identity) and an agent (manifest only).
2. A request is checked in a fixed order: authenticate, role, presence, ceiling, policy, then
   the books record. The first failure refuses and names its check.
3. A bearer token proves possession. A signing act needs an assertion at most 2 minutes old,
   single use, over the method, path and body of that act.
4. No model holds a principal. No agent may change a level, and only a control-role agent may
   trip the switch. Deterministic code holds every veto (I2, I3).
5. A service may narrow or halt, never loosen. There is no approval queue (I9).
6. Where the code asks for a second approver, a second enrolled person signs or the act is
   refused. One officer does not waive it.

| The system alone | The system, then it tells the owner | Only the owner |
|---|---|---|
| What to learn, research and drop | A new kind of activity | Each door and lock; reopening a door |
| What to trade, sell, build and fix, inside doors, ceilings and limits | An incident; anything that could reach the news | The loss number, payout account, share paid out and money put in |
| Lowering a level; narrowing a limit; halting | A level raised at a judged release | Restarting after a halt; the first ten live orders |
| Spending and grants already inside a signed budget | A venue withdrawn or restored on evidence | A looser protection (waits 72 hours); venues and accounts in the legal name |
| Paying under Door 4 rules once that door is open | A successor contacted | Signatures the law requires, naming the successor, closing down, and payments until Door 4 |

**Contract.**
```rust
// exists: qip_compliance::attestation::{ApprovalVerifier::verify, check_attested}
// exists: qip_contracts::action::AuthorityLevel::permits
pub enum PrincipalKind { Owner, Person, Service, Agent }      // new
pub enum Decider { SystemAlone, SystemThenTell, OwnerOnly }   // new
pub fn decider(act: Act) -> Decider;                          // new: exhaustive over Act
pub fn authorize(act: Act, who: &Principal, proof: Option<&AttestedApproval>,
                 policy: &LockPolicy) -> Result<Authorization>; // new
```
- A new act with no row fails the build.
- `OwnerOnly` needs an owner assertion. No role, configuration value or model output stands in.
- An `AttestedApproval` has no public constructor: only the verifier makes one.

**State and bounds.** At most 16 enrolled keys, fixed into the build. Spent nonces are kept in
the books for the life of a challenge. No credential is held here (MN7, PL7).

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A captured assertion is sent again, perhaps after a restart | Refuses it as spent. Today the spent set is in memory, so this needs the durable record | PL7 |
| A bearer token asks for a signing act | Refuses and names the missing proof | PL11 |
| An agent manifest asks for a level change or a veto it may not hold | Refuses the manifest before the agent runs | CO8, KN6 |
| A service token leaks | It never reaches an `OwnerOnly` act. It is revoked and its acts reviewed | PL7 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Table and replay | Every route maps to an act or the build fails; a used assertion is refused, also after a restart | Now |
| Only the owner is only the owner | For each `OwnerOnly` act, every other principal is refused; moving one row to `SystemAlone` fails the test | Now |
| No route dates a token | `no_route_dates_an_operator_identity_from_a_value_the_principal_carries` passes, and fails when a route stamps its own time | Now |
| The list of waits matches | The acts the running system queues for a person equal the third column, no more | 30 days of unattended shadow running |

**Build steps.**
- [x] Roles, the refusal of a standing token, and WebAuthn presence with enrolment ceilings
- [x] Agent manifests deny a level change and a non-control kill switch trip
- [ ] `Act`, `decider` and a test that every route has a row
- [ ] Spent nonces written through KN2 in the same append as the act
- [ ] An owner key class; `authorize` as the one entry, on the signing routes first

---

## Part 6. Perception (PE)

This plane answers one question: what is out there. It finds lawful sources, reads them, and
turns what it reads into records that each carry two times, a source, a licence and a weight.
Every plane above reasons from those records and from nothing else, so an error made here is
copied into every forecast, valuation and size. Without the plane the system sees prices only.
With a careless one it is worse off: a backtest reads a number before it was published, ten
copies of one press release count as ten witnesses, and a research-only licence ends up behind
an order. PE1 to PE7 handle world data, PE8 and PE9 handle market data, and PE10 and PE11 turn
both into features and decide what to watch. All of it runs in the Reader zone: fetched text is
data and never an instruction (I4), and what reads the outside world cannot pay or act (I15).

### 6.1 Layers

| ID | Layer | It does | Lane | In the tree |
|---|---|---|---|---|
| [PE1](#pe1--source-discovery-and-scouting) | Source discovery and scouting | Finds candidate sources from the system's own gaps and errors, ranks them by value of information against cost, and retires the ones that stop earning | L3 | partial |
| [PE2](#pe2--lawful-acquisition-and-licence-decisions) | Lawful acquisition and licence decisions | Decides before every use whether a source may be read, for which uses, and what raw content may be kept | L2, L3 | partial |
| [PE3](#pe3--fetch-parse-and-normalise) | Fetch, parse and normalise | Drives every connector through one runtime: timeout, rate limit, schema check, fingerprint, dedup, envelope | L0, L2, L3 | partial |
| [PE4](#pe4--two-time-records-and-the-point-in-time-store) | Two-time records and the point-in-time store | Stamps every record with when it was true and when it became knowable, and answers reads as of both | L2, L3 | partial |
| [PE5](#pe5--data-quality-and-poisoning-defence) | Data quality and poisoning defence | Validates, scores, corroborates and quarantines records and sources before anything believes them | L0, L2, L3 | partial |
| [PE6](#pe6--entity-resolution-and-ontology) | Entity resolution and ontology | Maps every name and identifier to one stable entity, and keeps merges and splits reversible | L0, L2, L3 | partial |
| [PE7](#pe7--evidence-provenance-and-truth) | Evidence, provenance and truth | Turns each claim into an `EvidencePacket`, weighs it by arithmetic, keeps contradictions, and holds the lineage from a decision back to its evidence | L0, L2, L3 | partial |
| [PE8](#pe8--market-feeds-sequencing-and-order-book-reconstruction) | Market feeds, sequencing and order-book reconstruction | Decodes venue feeds with source sequence numbers and three times, detects gaps, and rebuilds each book deterministically | L0, L3 | built and tested |
| [PE9](#pe9--tick-lake-and-deterministic-replay) | Tick lake and deterministic replay | Keeps market events in partitions with entitlements and checksums, and replays them exactly from a `ReplayManifest` | L0, L2, L3 | built and tested |
| [PE10](#pe10--features-and-learned-representations) | Features and learned representations | Turns records into point-in-time numbers a model can use: spreads, depth, flows, text and time-series embeddings | L0, L2, L3 | partial |
| [PE11](#pe11--attention-and-active-acquisition) | Attention and active acquisition | Chooses what to watch more closely and what to stop paying for, by value of information against cost | L0, L2, L3 | partial |

### 6.2 How they connect

```
GR4 gaps, CO4 errors, VS4 strategies in use     lawful sources     venues
      |                                               ^               |
      v                                               | egress proxy  v
PE11 attention --> PE1 scout --> PE2 licence --> PE3 fetch         PE8 feeds, books --> EX1
      ^ cost per fact  ^ retire      | refusals     | envelope        |
      +------ MN3 -----+             v              v                 v
                                 KN2 books     PE5 quality --> RK4  PE9 tick lake --> CO9, GR5
                                                    |                 |
                                 PE6 entities <-----+                 |
                                     |                                |
                                     v                                v
                                 PE7 evidence --> PE4 two-time store --> PE10 features
                                     |                 |                  |
                                     v                 v                  v
                                 CO1, CO3          CO2, GR5          CO4, VS1, EX2
Rule: every arrow out of PE carries data. No arrow out of PE carries an instruction (I15).
```

### 6.3 What the register says

| Domain | Rows | Complete or deploy-ready | Partial | Missing | Blocked | Wired into a binary | Proven end to end |
|---|---|---|---|---|---|---|---|
| R12-DATA | 95 | 25 | 62 | 8 | 0 | 48 | 1 |
| R12-EVENT | 11 | 1 | 10 | 0 | 0 | 5 | 0 |
| R12-EVID | 25 | 2 | 23 | 0 | 0 | 11 | 0 |
| R12-TICK | 97 | 28 | 66 | 3 | 0 | 57 | 1 |
| R13-DATA | 8 | 8 | 0 | 0 | 0 | 0 | 0 |
| R13-EVID | 1 | 1 | 0 | 0 | 0 | 0 | 0 |

Measured 2026-12-29. Of 237 rows, 65 are complete or deploy-ready, 161 are partial and 11 are
missing; 121 are wired into a binary and only 2 are proven end to end. The plane is mostly
built as logic and mostly unproven as a running path. The nine R13 rows (the worldwide fetch
fleet, corroboration by independence, personal-data redaction) are complete as code and wired
into no binary, and 23 of the 25 evidence rows are partial.

### 6.4 Done when

- A replay of any decision from the event log finds no record that was read before its
  knowable instant. One planted future-dated record makes the check fail.
- Every source in the catalogue has a licence decision older than its first fetch and younger
  than its re-check date, and a source licensed for research only is in no catalogue a
  decision can read.
- No deployed process reaches an outside host except through a listener of the egress proxy,
  and a process handed an `https` address refuses it without opening a socket.
- At least ten sources were found, tested and connected by PE1 itself, and at least one was
  retired for adding nothing.
- Any belief that moved a decision can be walked back to the claims, documents and sources it
  rests on, and the walk fails loudly when one of them is gone.
- Planted bad records are caught at 99% or better, and no fetched text has ever reached a tool
  call, a policy value or a payment.

### PE1 · Source discovery and scouting

| | |
|---|---|
| Lane | L3. A scouting pass runs on a cadence and never holds up a fetch or a decision |
| Takes | `GapSignal` from GR4; forecast errors by entity from CO4; entities each strategy uses from VS4; probe evidence and health from PE3; the legality verdict from PE2; profit by evidence source from MN4 |
| Gives | A `RegistrationDecision` with its reasoning to PE2 and PE3; every lifecycle transition to KN2; one `SourceValue` for each source and month to MN3 and PE11 |
| Waits on | The owner's price of information, 0 US dollars today. Door 1 for a source that needs an account and Door 4 for one that costs money: until then PE1 ranks it and drafts the request for the owner |
| Sources | v10.1 §7, §43; v12.0 §6; v13.0 §35; v14.0 §51 |
| In the tree | partial. `backend/crates/services/qip-data-finder/src` (`DataFinder::assess`, `source_alpha::net_score`, `lifecycle::policy`), run from `backend/crates/apps/qip-deepbrain/src/discovery.rs` on a cadence that defaults to off. `CrawlFrontier` and `CrawlGovernor` in `backend/crates/services/qip-ingest-fabric/src` are linked by nothing. No crawl stage and no leave-one-out round exist |
| Register | R12-DATA, R13-DATA |

**Why it exists.** A fixed source list goes stale: sources die, change shape or copy each other,
and the questions the system gets wrong move. Without this layer a paid feed that adds nothing
is never noticed and a gap stays a gap. The tree names the opposite trap: a scout that retires
every source it cannot reach turns one outage into an empty catalogue.

**How it works.**
1. Rank targets: an entity whose forecast error is a set multiple of its baseline (CO4), then
   one a strategy uses that no source covers (VS4), then a bare knowledge gap (GR4).
2. Make queries by entity, geography, domain and language. Candidates come from a committed
   catalogue and from seeds, sitemaps and links in categories PE2 allows, queued by value.
3. Ask PE2 first, then probe a permitted candidate once through PE3. Score `s = 0.30 reliability
   + 0.20 freshness + 0.20 uniqueness + 0.15 history + 0.15 cost`: Hot at 0.75, Warm at 0.50,
   Cold at 0.25, else Rejected. A copy of a held source enters at Cold unless it scores higher.
4. After 8 paired observations, price a month: `v = max(0, g x max(c, 0) x P x d - cost)` US
   dollars, with `g = 1 - R^2` of its signal on every held signal, `c` its correlation with
   the outcome, `d = h / (h + delay)` and `P` the price of information.
5. Each quarter, replay frozen forecasts with each source left out (GR5). Retire on a score
   below 0.25, on silence for 30 days, or on no loss in two rounds. A source the scout could
   not reach moves nowhere; a refusal quarantines until the owner lifts it.
6. Report cost per useful fact: dollars spent over facts that passed PE5 and reached a decision
   or a training run. A crawl step runs only while its marginal value exceeds its cost (I10).

**Contract.**
```rust
// exists: qip_data_finder::source_alpha
pub fn net_score(a: &SourceAlpha, e: &SourceEconomics, price_per_ic: Decimal) -> Result<Decimal>;
// new: one row for each source and month, journaled through KN2
pub struct SourceValue { pub source_id: String, pub spent: Decimal, pub useful_facts: u64,
    pub left_out_loss: f64, pub net_monthly: Decimal }
```
- Legality is the first input to routing. No score outvotes a refusal (I11).
- `lifecycle::policy` returns `None` for `Reassessment::Unreached`: an outage retires nothing.
- Candidates are assessed in sorted order, so two runs on the same inputs write the same bytes.

**State and bounds.** At most 4,096 observed sources with 256 health observations each, and 256
scores for each source. The catalogue and every transition live in the event log.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| The scout cannot reach anything | No source moves. The pass reports what it could not reach | PL8 |
| A source answers well with a changed schema | Drift is checked before health: the source is quarantined, and a partial replacement is returned beside its gap, never as a replacement | PE3, RK4 |
| The price of information is 0 | No source is promoted on a priced gain; step 3 alone ranks | The owner |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| An outage retires nothing | Every probe fails and the catalogue is unchanged; mapping `Unreached` to `Retired` fails the test | Now |
| A copy earns nothing | A source that is a linear mix of held ones scores `g = 0` and a net value of 0 US dollars | Now |
| The scout pays for itself | PE1 found, tested and connected ten sources and retired one; cost per useful fact fell from one quarter to the next | 2 quarters and 10 connected sources |

**Build steps.**
- [x] Assess, score, route and register with reasoning, run from the deep brain
- [x] Incremental gain, realised contribution and the net score, with the price set to 0
- [x] Promote, throttle, quarantine and retire, journaled as `SourceLifecycleChanged`
- [ ] Link `CrawlFrontier` and `CrawlGovernor` into the scouting pass behind PE2
- [ ] The leave-one-out round on a frozen replay, and `SourceValue` charged through MN3

### PE2 · Lawful acquisition and licence decisions

| | |
|---|---|
| Lane | L3 reads terms and records the decision. L2 asks it again at every poll. A cell only holds the resulting entitlement; it never reads terms |
| Takes | A candidate or connected source from PE1; its terms, licence and robots file; the owner's registration record and jurisdiction; takedown and opt-out requests |
| Gives | An allow or a refusal with its reason (`LicensingDecision`), by use and by instant, to PE1, PE3, PE8 and PE9; a retention class for each source to PE4 and PL5; refusals to KN2 |
| Waits on | The owner, for any account or agreement, in the legal person's real name. Door 4 for a paid licence. Until then the source stays refused or a candidate |
| Sources | v10.1 §7; v12.0 §6; v13.0 §35; v14.0 §51, §62; GCP v3.0 §2, §9 |
| In the tree | partial. `backend/crates/services/qip-data-finder/src` (`Legality`, `admission::admit_from_registered`, `StandingAdmission::check`, `RobotsPolicy`, `personal_data::screen`), used by the composition roots. A probe asks for permission before it requests a page (`RobotsPermission`). A takedown, correction or opt-out named in an operator's file takes a source's claims back out (`backend/crates/runtime/qip-kernel/src/evidence_removal.rs`, `apply_source_removals`). `authorize_fetch` in `backend/crates/services/qip-ingest-fabric/src/legality.rs` and the crate `backend/crates/services/qip-web-trust` are linked by nothing. No bounded raw-content store exists |
| Register | R12-DATA, R13-DATA |

**Why it exists.** A source that may not be used poisons everything built on it. A research
licence quietly becomes a trading licence when a paper system is promoted, and a licence good
at start-up lapses during a long run, which a check made only at start never sees.

**How it works.**
1. The answer is permitted, forbidden or unknown. Two answers combine to the less permissive,
   and unknown refuses (I11): a failed robots fetch or a missing terms page is a refusal.
2. Terms are stored as a committed entry: licence, permitted uses, attribution, effective and
   expiry instants, terms hash, jurisdiction, re-check date. A model may draft it, never grant.
3. Each use is asked by name. A trading-path source needs derive and trade, even on paper, so a
   research-only licence never reaches the catalogue.
4. Robots rules follow longest match; crawl delay and the source's rate limit bound PE3. A
   CAPTCHA, anti-bot check, paywall or login is a refusal. No dark web, no sanctioned source.
5. A source needing an account is refused until the registry holds the owner's own
   registration. Personal data is screened out of field names, then redacted from payloads.
6. Every poll asks again at its own instant, and the gate's horizon only moves forward.
7. Facts, forecasts and outcomes are kept. Raw content that trained a model or supported a
   decision is kept only where the licence allows: at most 50 GiB at the lean start, 1 MiB an
   item, least used evicted first, never an input to a training run of the last 12 months. A
   run whose inputs do not fit does not start. Other raw content leaves a hash and a locator.
8. A takedown deletes the raw bytes and walks what was derived from them: rebuild what stands
   without the source, withdraw what does not. The sealed log keeps its record, and a replay
   skips it (ADR 0770, proposed).

**Contract.**
```rust
// exists: qip_data_finder::admission
pub fn admit(source_id: &str, manifest_class: LicensingClass, now: Timestamp)
    -> Result<LicensingDecision>;
pub const REQUIRED_USAGES: [Usage; 2] = [Usage::Derive, Usage::Trade];
impl StandingAdmission { pub fn check(&mut self, now: Timestamp) -> Result<LicensingDecision>; }
// new
pub struct RawRetention { pub source_id: String, pub max_item_bytes: u64,
    pub pinned_until: Option<Timestamp> }
```
- `Legality` has no conversion from "not checked" to permitted.
- A manifest class that disagrees with the catalogue entry refuses the source.
- Silence in the terms about keeping raw bytes means hash only.

**State and bounds.** One catalogue entry and at most one registration record for each source.
Decisions are journaled. A write past the raw store's cap is refused and counted.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Terms or robots cannot be read, or the stored policy is stale | Refuses the fetch and records the open question | PE1 |
| A licence lapses during a run | The next poll is refused; data already taken is flagged | PE4, PE7 |
| Terms change to forbid a use | Quarantines the source and starts the takedown walk | The owner, RK4 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Research-only never trades | It yields no catalogue entry; dropping `Usage::Trade` from the required uses fails the test | Now |
| A lapse is seen mid-run | A licence expiring between two polls refuses the second; caching the start answer fails it | Now |
| Decisions held up | An owner audit finds no source used outside its terms | 50 decisions |

**Build steps.**
- [x] Three-valued legality, admission catalogue, registration records, per-poll re-check
- [x] Robots parsing and the personal-data screen on observed field names
- [ ] Call `authorize_fetch` before every connector fetch, from one shared policy
- [x] A takedown, correction or opt-out from an operator's file, sealed in the log and replay-safe
- [ ] Reach what a removal misses: computed features, the news index, knowledge packs, raw bytes
- [ ] `RawRetention` and the capped store, pinned by training manifest

### PE3 · Fetch, parse and normalise

| | |
|---|---|
| Lane | L2 for polled sources. L3 for crawls, documents and bulk extracts. Venue book feeds are PE8, in L0 |
| Takes | A connector manifest; the decision from PE2; scouting requests from PE1; wake requests from PE11; the last checkpoint |
| Gives | `MarketEventEnvelope` and `SensedRecord` to PE4 and PE5; raw event bytes or their hash to PE9; a fetch digest to PE7; candidate claims to PE7; health and drift to PE1 and PL8 |
| Waits on | Door 1 and a PE2 decision for each new outside source. Until a source has both, its connector answers from recorded fixtures through `SourceEmulator` |
| Sources | v10.1 §7; v12.0 §6; v13.0 §35; GCP v3.0 §9 |
| In the tree | partial. `backend/crates/services/qip-market-ingestion/src/connector` (`ConnectorRuntime::poll`, `SourceConnector`, `SchemaGuard`, `EventFingerprint`, `DedupWindow`, `Quarantine`), linked by the composition roots. No document parser sandbox, language step or translation lineage was found |
| Register | R12-DATA, R13-DATA, R12-EVENT |

**Why it exists.** Every source repeats itself, changes shape without notice and sometimes
goes quiet with the socket open. One runtime holds those rules, so a new source is a manifest
and a small adapter, and no connector derives them again differently.

**How it works.**
1. The manifest states schema, rate limit, retries, publication delay, freshness limit and
   events per batch. A connector supplies only request, decode and map.
2. A token bucket on an injected clock admits or defers, and a source's retry-after wins. Only
   retryable failures are retried, a fixed number of times, with seeded jitter.
3. Timeouts: connect 3 s, read 8 s, write 5 s. Body at most 1 MiB, chunk at most 256 KiB.
4. The body is `Untrusted` until parsed. A newer major schema version is refused. An added
   field is ignored; a missing or retyped one quarantines the whole response.
5. For each event: withhold it if event time plus publication delay is after the poll instant,
   fingerprint it, drop a duplicate, map, validate, stamp capture time and sequence (PE4).
6. The fingerprint is SHA-256 over length-prefixed source, schema version, source key, event
   time and canonical body. A corrected body is a new event.
7. The cursor moves past accepted events only, never a withheld one. A checkpoint is written
   after the batch is accepted, and a restart reloads its carried fingerprints.
8. A bounded queue feeds consumers. When full, polling stops and the deferral is counted.
9. Documents are parsed in a sandbox with no credentials, network or tools. Language,
   translation and engine version are recorded; the original stays the evidence.
10. The plaintext client refuses `https`, so a connector goes out through the egress proxy
    (`infrastructure/egress/envoy.yaml`). A separate TLS client exists, but the connector
    transport does not use it. No deployed process has an outbound HTTPS path yet.

**Contract.**
```rust
// exists: qip_market_ingestion::connector (trait abridged)
pub trait SourceConnector: std::fmt::Debug {
    fn fetch_request(&self, cursor: &Cursor) -> Result<SourceRequest>;
    fn map(&self, event: &RawEvent, ingest_time: Timestamp) -> Result<SensedRecord>;
}
pub fn poll(&mut self, connector: &mut dyn SourceConnector,
    transport: &mut dyn SourceTransport, at: Timestamp) -> Result<PollReport>;
```
- A connector has no socket and no clock. The same responses and instants give the same records.
- Nothing is dropped silently: each failure is quarantined with a reason code and counted.

**State and bounds.** Each connector holds one cursor, 8,192 dedup fingerprints (a checkpoint
carries 256) and 256 quarantine entries. An envelope carries raw bytes up to 64 KiB.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| The source accepts the connection and says nothing | The read times out; after the ladder ends the request is held as exhausted | PE1, PL8 |
| Answers arrive but the newest event is old | Marks the feed stale, a different state from silent | PE5, RK4 |
| A field is removed or retyped | Quarantines the response; no records from a guess | PE1, RK4 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Once only | The same event served twice publishes once; removing the dedup check fails the test | Now |
| Silence is bounded | A peer that never answers is refused inside the timeout | Now |
| No early record | An event inside its publication delay is withheld, then served, not lost | Now |
| A source runs for real | One permitted source streams 7 days with every gap accounted for | 7 days, after Door 1 |

**Build steps.**
- [x] Runtime gates: rate, backoff, schema, dedup, withholding, quarantine, checkpoint
- [ ] A bounded queue with a counted deferral between runtime and consumer
- [ ] The document path: sandboxed parser, language and translation lineage
- [ ] One connector through the egress proxy in a deployed environment, journaled for 7 days

### PE4 · Two-time records and the point-in-time store

| | |
|---|---|
| Lane | L2 to stamp each record and answer reads. L3 to rebuild, replay and join for training |
| Takes | `MarketEventEnvelope` from PE3; quality and quarantine marks from PE5; entity identifiers from PE6; retention class from PE2; market events from PE8 |
| Gives | As-of reads of records to PE7, PE10, CO3 and CO9; training joins to GR5; the instants a `ReplayManifest` needs to PE9; proof of what was knowable to KN3 |
| Waits on | Nothing |
| Sources | v10.1 §7, §43; v13.0 §35; v14.0 §51 |
| In the tree | partial. `backend/crates/libs/qip-contracts/src/time.rs` (`Stamped`), `backend/crates/libs/qip-compliance/src/pit.rs` (`PointInTime`, `LeakageDetector`), `backend/crates/services/qip-world-model/src/features.rs` (`FeatureStore::lookup_as_of`, in memory). The connector runtime withholds early events. No durable two-time record store was found, and `PointInTime` has no production reader |
| Register | R12-DATA, R12-EVENT, R12-TICK |

**Why it exists.** A backtest that beats its live self has usually read a fact the platform
could not have known. A feature readable before its knowable instant is a defect however good
the result looks, because the result is made of the leak.

**How it works.**
1. Each record carries three instants: valid (when true), knowable (when it could first have
   been known) and received. Replaying a decision uses the later of knowable and received.
2. Backfill takes knowable from the source's publication instant only where the source proves
   it, else the receipt instant. Nobody estimates it earlier.
3. A knowable instant before the valid one is moved forward to it and flagged, as `Stamped`
   does. A scheduled future fact carries its effective date as a separate field.
4. The store is append-only. A revision or late record is a new row with its own knowable
   instant, so yesterday's read still returns yesterday's figure.
5. A read names both instants: the latest row valid at or before `v` and knowable at or before
   `k`. There is no read without `k`.
6. A research reader discards what was not knowable at its horizon. It narrows, never widens.
7. A derived value is knowable only when its latest input is. Missing stays missing, never
   zero, and a value past its staleness limit is no value.
8. A quarantine mark has its own declared instant: it hides rows from live reads without
   changing what a replay of an earlier decision saw.
9. Training joins on entity and knowable instant pass the leakage detector. One leaked input
   fails the run.

**Contract.**
```rust
// exists: qip_contracts::time::Stamped, qip_compliance::pit
pub fn as_of(as_of: Timestamp, facts: impl IntoIterator<Item = Stamped<T>>) -> PointInTime<T>;
pub fn restrict_to(self, earlier: Timestamp) -> Result<Self>;
// exists: qip_world_model::features::FeatureStore
pub fn lookup_as_of(&self, feature: &str, subject: &str, valid_at: Timestamp,
    known_at: Timestamp) -> FeatureLookup<'_>;
// new
pub struct TwoTime<T> { pub row: Stamped<T>, pub received_at: Timestamp, pub revision: u32 }
```
- No accessor returns a row knowable after the horizon.
- "Evicted" and "no value" differ, and an older value stands in for neither.
- Rows are ordered by valid, knowable, revision, so two replays read the same bytes.

**State and bounds.** Durable rows are partitioned by knowable date and kept as PE2 and PL5
allow. Memory holds at most 512 values a series and 4,096 series.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A source claims a fact arrived before it happened | Moves knowable forward, flags it and counts it | PE5 |
| A read reaches past the retained window | Answers `Truncated`; the caller goes to the durable record or gets nothing | The caller |
| Today's tree: a quarantine span has no declared instant | An as-of read can change after the fact; step 8 closes it | KN3 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| The future is absent | A later-knowable fact is not in the reader; dropping the check in `as_of` fails the test | Now |
| Replay is unchanged | Reads for 1,000 past decisions return identical bytes after revisions and quarantines land | Now, on planted data |
| A planted leak is caught | A join with one future input is refused and names it | Now |
| Live and replay agree | Features replayed for a day of decisions match the recorded ones with 0 differences | 1 day of shadow |

**Build steps.**
- [x] `Stamped`, the narrowing reader and the leakage detector
- [x] Two-time feature reads with eviction and quarantine answers; early events withheld
- [ ] A declared instant on each quarantine span, and `lookup_as_of` honouring it
- [ ] `received_at` on every record kind; the connector handover drops the envelope today
- [ ] The append-only record store, partitioned by knowable date, rebuilt from the log
- [ ] Route research reads through `PointInTime`, with a test that no other path exists

### PE5 · Data quality and poisoning defence

| | |
|---|---|
| Lane | L2 judges each record before release. L3 judges each source over windows of claims. L0 keeps only the cheap book and staleness checks that PE8 owns |
| Takes | Parsed events from PE3; the licence decision from PE2; `SourceHistory` from PE7; book and sequence faults from PE8; verified outcomes from CO6 |
| Gives | A released record to PE6, PE7 and PE4, or a held one with a reason to KN2; `DataQualityFailure` and `PoisoningFinding` to RK4; source standing to PE1 and PE7 |
| Waits on | Nothing. It only withholds, so a tighter rule may act first and be judged after (I14) |
| Sources | v12.0 §6, §7; v13.0 §35; v14.0 §65 |
| In the tree | partial. Record gate: `backend/crates/services/qip-market-ingestion/src/service.rs` (`IngestionService`), `backend/crates/services/qip-market-ingestion/src/connector/validate.rs` (`SchemaGuard`), `backend/crates/services/qip-market-ingestion/src/connector/quarantine.rs` (`Quarantine`, `QuarantineReason`). Source patterns: `backend/crates/services/qip-world-model/src/poisoning.rs` (`detect_poisoning`, `PoisoningThresholds`). `PoisoningDefence` in `backend/crates/services/qip-web-trust/src/poisoning.rs` is linked by nothing. A finding raises a research observation and holds back no claim |
| Register | R12-DATA, R12-EVID, R13-DATA |

**Why it exists.** A wrong number that parses is worse than a missing one: every size above
inherits it and nothing fails. A hostile source also writes text meant for the reading machine.

**How it works.**
1. Shape first: a missing or retyped field (a price as a JSON number where the contract says
   string) or an unknown major version is refused. An added field is ignored.
2. Then possibility: bid above ask, high below low, a negative size, an impossible timeline.
   These are refusals, never corrections.
3. Then surprise. For each series keep the median and median absolute deviation (MAD) of the
   last 500 accepted values or changes, and score `z = 0.6745 * |x - median| / MAD`. Above 8
   the record is `suspect`: kept, and unusable for sizing until a second independent origin
   agrees. Under 30 values it is unscored, read as uncorroborated. Surprise never deletes.
4. Each source is scanned over 24 hours for five patterns: one near-identical statement
   (3-word shingle similarity 0.6) from 3 sources inside 10 minutes; 60% or more of at least 3
   resolved claims lost; an identity or hash signal that contradicts the source; 2 impossible
   timelines; at least 50 claims and 10 times the median source's volume.
5. A finding quarantines the source: its new claims are stored and weighed zero, and beliefs
   resting only on it are marked stale. One standing per source, held by PE7; no second
   reputation score decides anything.
6. Release needs evidence: 100 consecutive held records that pass every check, at least 20 of
   them corroborated by another origin, journaled through KN2. A spoofed identity is released
   only by a person.
7. Fetched text travels as `Untrusted<String>`. It can become a claim and nothing else: no tool
   call, policy value, budget or address to an agent is built from it (I4, I15). Catch rate,
   false holds and held counts are reported by source and by a closed reason enum.

**Contract.**
```rust
// exists: qip_core::untrusted
pub struct Untrusted<T> { /* private */ }
// exists: qip_world_model::poisoning
pub fn detect_poisoning(fabric: &EvidenceFabric, now: Timestamp, t: &PoisoningThresholds)
    -> Vec<PoisoningFinding>;
// new
pub enum QualityVerdict { Accept, Suspect { z: f64 }, Refuse(QuarantineReason) }
// new
pub struct SourceHold { source: String, class: PoisoningClass, since: Timestamp, clean: u32 }
```
- No path rewrites a value to make it pass. A source hold narrows only.

**State and bounds.** 500 values per series, series capped per source. A fixed quarantine ring
per source with 320-character excerpts. Near-duplicates compare the 512 newest claims.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A source changes a field's meaning and keeps the name | The version check and the surprise score hold it; a schema drift quarantines the source | PE1, PE3 |
| The detector runs on an empty store | Reports "nothing examined", never "clean". This repository has shipped that confusion | PL8 |
| A real market shock trips the surprise score | The record is held only for sizing until a second origin agrees; hard limits still act on it where it tightens | RK5, RK0 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Planted faults are caught | 99% or more of seeded bad records are held, per fault class; removing one check fails its class | 1,000 planted records |
| Clean data flows | Under 1% of records later verified correct were held | 10,000 verified records |
| A held source is inert | A quarantined source's claim moves no belief; removing the hold fails the test | Now |
| Text cannot act | A scraped instruction invokes no tool, changes no policy, spends nothing | Now |

**Build steps.**
- [x] Schema guard, record validation, quarantine ring; five poisoning classes over the fabric
- [ ] A finding places a source hold that the fabric weighs at zero
- [ ] Surprise score with the corroboration rule, then the planted-fault harness
- [ ] Wire or fold `qip-web-trust` so that one defence and one standing exist

### PE6 · Entity resolution and ontology

| | |
|---|---|
| Lane | L3 resolves, reviews and versions the ontology. L2 resolves known identifiers and reads the result. L0 only uses instrument identifiers shipped to the cell |
| Takes | Released mentions and reference records from PE5; identifiers, aliases and countries from PE3; `GapSignal` and new types from GR4 |
| Gives | A stable entity id, or a hold, on every record to PE7 and PE4; the entity graph to CO1 and CO5; instrument links to VS2; shared-exposure links to RK1 |
| Waits on | Nothing. A held match waits for more evidence, never for an approval |
| Sources | v10.1 §7, §8; v13.0 §35; v14.0 §65 |
| In the tree | partial. `backend/crates/services/qip-entity-resolution/src/resolver.rs` (`Resolver`, `ResolverConfig`, `Decision`), `backend/crates/services/qip-entity-resolution/src/matching.rs` (`name_similarity`, `jaro_winkler`), used by `backend/crates/services/qip-world-model/src/world.rs`, which resolves every news mention as `Company`. `OntologyRegistry` in `backend/crates/libs/qip-agents/src/registries.rs`; `OntologyPatch` in `backend/crates/libs/qip-contracts/src/expansion.rs`. `merge` has no undo, and there is no split, hand-labelled error rate or transliteration |
| Register | R12-DATA, R13-DATA |

**Why it exists.** One company arrives as a legal name, a ticker and a registry number. A wrong
merge sends its news to another's securities, and every step after it looks correct.

**How it works.**
1. Normalise the name: lower case, strip punctuation and legal forms, keep the words that
   separate entities ("Holdings", "Series B", roman numerals). Kinds never cross.
2. Identifiers decide first. A strong one (confidence 0.9 or more) that agrees settles the
   match; one that disagrees vetoes it. A ticker is weak, because tickers are reused.
3. Block to at most 25 candidates, then score names by Jaro-Winkler token alignment. A matching
   country adds 0.08, a differing one halves the score, shared attributes add up to 0.09.
4. Three outcomes. At 0.90 or more, and 0.05 clear of the runner-up, link. Below 0.72, create.
   Anything else is `Ambiguous`: held, its evidence kept, retried when an identifier arrives.
5. Every link records its signals. One below 0.85 may inform research and never a size.
6. Nothing is edited in place. Link, merge, split and revert are appended, and the entity is a
   fold over them as of any instant (PE4). A merge moves no record, so a split guesses nothing.
7. Each identifier carries its valid interval, so a reassigned ticker resolves as it stood.
8. The ontology is a versioned registry of types in families (entity, event, relationship,
   market, asset, product, causal driver, lifecycle). A new type is an `OntologyPatch` citing
   the observations that needed it, judged by KN3. Changes are additive; a record keeps the
   version it was written under.
9. Each month a sample is labelled blind and both error rates are published. A rise in
   either narrows automatic linking.

**Contract.**
```rust
// exists: qip_entity_resolution::resolver
pub enum Decision { Linked { /* .. */ }, Created { /* .. */ }, Ambiguous { /* .. */ } }
// new
pub enum LinkAssertion {
    Link { record: String, entity: EntityId, confidence: f64 },
    Merge { keep: EntityId, absorb: EntityId },
    Revert { sequence: u64 },
}
// new
pub fn entity_view(log: &[LinkAssertion], as_of: Timestamp) -> Result<BTreeMap<EntityId, Entity>>;
```
- A held record is never attributed and never silently dropped. A threshold moves through KN3.
- The same log gives the same view. Ties are ambiguous.

**State and bounds.** The assertion log through KN2; a capped view rebuilt from it; holds capped,
the oldest expiring as unresolved with a count.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A wrong merge is found | Appends a revert; beliefs bound to the merged view are marked stale and recomputed | PE7, CO3 |
| A name in a script the normaliser cannot compare | Holds unless a strong identifier settles it | GR4 |
| The hold queue grows faster than it drains | Stops creating candidates from that source and reports the gap | PE1 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Strong disagreement vetoes | Identical names with different strong identifiers never merge; removing the veto fails | Now |
| False merges are rare | No false merge in 600 labelled links, which bounds the rate under 0.5% at 95% confidence | 600 labels |
| Missed links are bounded | At most 10% of labelled same-entity pairs are left apart | 600 labelled pairs |
| Undo is exact | Merge then revert gives a view byte-identical to the one before | Now |

**Build steps.**
- [x] Normaliser, scorer, three-way decision with evidence, identifier veto
- [x] Resolver called by the world model; versioned type registry and `OntologyPatch`
- [ ] Assertion log with revert and split; `entity_view` as of an instant
- [ ] Entity kind taken from the mention, and dated identifiers
- [ ] Monthly labelled sample and the two published rates

### PE7 · Evidence, provenance and truth

| | |
|---|---|
| Lane | L2 admits and weighs each claim. L3 maintains the graph, resolves contests and rebuilds. L0 reads nothing here; a cell carries only references it can resolve itself |
| Takes | Released claims with manifest and licence from PE5, PE3 and PE2; entity ids from PE6; settled outcomes from CO6; takedown and correction requests from PE2 |
| Gives | `EvidencePacket` and `KnowledgeDelta` to CO1, CO3 and CO8; `SourceHistory` to PE5 and PE1; contests to PE11 and CO7; lineage to PL11 and EX4 |
| Waits on | Nothing. A claim informs a belief; it never sets a size, limit or payment (I3, I5) |
| Sources | v12.0 §7, §27; v13.0 §35; v14.0 §51 |
| In the tree | partial. `backend/crates/libs/qip-evidence/src/fabric.rs` (`EvidenceFabric`, `ProvenanceGraph`, `Contest`, `SourceHistory`, `assess_authenticity`), `backend/crates/libs/qip-evidence/src/signature.rs` (`IssuerRegistry`, `verify_detached`), `backend/crates/libs/qip-contracts/src/evidence_packet.rs` (`EvidencePacket`), `backend/crates/runtime/qip-kernel/src/evidence_intake.rs` (`bind_belief`, `trace_belief`). The packet is formed, checked and dropped. NOW beliefs built from in-process sources resolve to no claim. The kernel derives the fabric again from the log at start-up (`rebuild_evidence`), leaving out what a removal covers |
| Register | R12-EVID, R13-EVID |

**Why it exists.** Scraped text is not truth (I5). Ten copies of a release look like ten
witnesses, and a belief that cannot name its evidence cannot be withdrawn.

**How it works.**
1. Refuse a claim without source, both times (PE4), locator, content hash, extraction method
   and licence. A statement is at most 2,048 bytes; the document is found by its manifest.
2. Check the timeline (not ingested before published) and the geography (no event pair needing
   more than 1,000 km/h). An impossible claim is inadmissible and goes to quarantine.
3. Authenticity starts at 0.2 and rises only on proof the claim did not supply: the source's own
   TLS host, an issuer in the committed registry, a signature verified against a committed key,
   a hash pinned by another channel. A mismatch marks the source as spoofed.
4. Weight is `confidence x authenticity x reliability`, where reliability is
   `(corroborated + 1) / (corroborated + contradicted + 2)`. An unknown source reads 0.5.
5. Count origins, not copies. Claims sharing a document, owner or near-identical text are one
   origin with its largest weight. Support for a value is `1 - product(1 - w)` over origins.
6. Two values for one subject, attribute and instant make a `Contest`. Both are kept. An
   official record outranks an aggregator, which outranks commentary; within one tier a later
   claim with authenticity of at least 0.6 may resolve it. Resolution updates both histories.
7. Each admitted claim is journaled; links, contests and graph are replayed from the log.
8. Lineage is one walk: order, `Justification`, belief, claims, document hash, source, licence.
   A missing link fails it by name. The system's own bar history registers claims too.
9. A takedown or correction walks the graph forward. A node with other origins is recomputed;
   one without is withdrawn. Each gets an audit entry.

**Contract.**
```rust
// exists: qip_contracts::evidence_packet
pub type EvidencePacket = Validated<EvidencePacketFields>;
// exists: qip_evidence::fabric
pub struct EvidenceVerdict { pub belief_weight: f64, pub admissible: bool, /* .. */ }
pub struct ClaimKey { pub subject: String, pub attribute: String, pub instant: Timestamp }
// new
pub enum LineageStep { Belief(String), Claim(String), Document(String), Source(String) }
// new
pub fn walk_lineage(graph: &ProvenanceGraph, belief: &str) -> Result<Vec<LineageStep>>;
```
- Copies never raise support, and no contradiction is deleted.
- A model may extract a claim. It never supplies its authenticity or weight.

**State and bounds.** 4,096 claims and 512 source histories by default, oldest evicted with their
edges. A walk past the window replays the journal from PL5.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Two connectors each keep a private evidence store | Every claim is re-admitted into one world store. This repository shipped the split, and the detector read an empty store | PE5 |
| A cited claim was evicted or withdrawn | The walk fails; the belief reads as uncertain and informs no new size | CO3, DE2 |
| A journaled claim cannot be decoded on rebuild | Refuses the rebuild rather than serve a partial graph | PL8 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Copies are one witness | Ten copies give the support of one; removing origin collapse fails | Now |
| Replay is exact | A graph rebuilt from the journal equals the live one, contests included | Now |
| Every decision traces | 100% of orders in a shadow day walk to a source and licence; one deleted claim fails | 1,000 shadow orders |
| Weight predicts truth | In resolved contests the better-supported value wins at least 80% of the time | 200 resolved contests |

**Build steps.**
- [x] Evidence fabric, authenticity, contests, provenance graph, journaled claims
- [x] `EvidencePacket`, signature verification, belief binding and trace
- [ ] In-process sources register claims, so NOW beliefs resolve
- [x] Rebuild at start-up from the log, with removed sources left out
- [ ] Source tiers, each with the weight it may carry
- [ ] `walk_lineage` from an order, shown on the console

### PE8 · Market feeds, sequencing and order-book reconstruction

| | |
|---|---|
| Lane | L0 in the cell: decode, sequence, book update and three market-data gates, with no remote call. L3: batch reconstruction over the tick lake (PE9) |
| Takes | Venue bytes with their receipt time, from EX7. The feed's `Entitlement`, from PE2. Silence and skew limits, from the `RiskEnvelope` (RK8) |
| Gives | `MarketMessage` in contiguous order to the book and PE10. `MarketEvent` to PE9. Book reads to DE1, EX3 and EX4. `SnapshotRequest` to EX7. Refusals under `stale_book`, `silent_feed` and `clock_skew` to RK8 |
| Waits on | Door 1 and a PE2 licence decision for each real venue feed. A cell refuses every feed but the simulated one today; until the owner changes that, the simulated venue is the feed |
| Sources | v10.1 §7, §43; v12.0 §4, §8, §16, §27; GCP v3.0 §6; v13.0 §35; v14.0 §65 |
| In the tree | built and tested. `backend/crates/edge/qip-protocols` (`Decoder`), `backend/crates/edge/qip-sequencing` (`Sequencer`, `ClockDiscipline`), `backend/crates/edge/qip-orderbook` (`VenueState`, `L3Book`); gates in `backend/crates/edge/qip-edge/src/cell.rs` (`GATE_STALE_BOOK`, `GATE_SILENT_FEED`, `GATE_CLOCK_SKEW`). Only the simulated feed drives them |
| Register | R12-TICK, R12-REFLEX, R12-RES |

**Why it exists.** A wrong book raises no alarm. A feed can deliver a message late, twice or
never, and each case leaves a book that looks healthy. It has failed here once: the cell's
staleness limit was read by nothing, so a book frozen for an hour could still be routed against.

**How it works.**
1. Decode. One decoder per dialect (FIX, ITCH, SBE, JSON frames) emits `MarketMessage`. A cut
   message consumes nothing, a bad checksum is refused, an unknown type is skipped on record.
2. Sequence, per stream. In order: release. Duplicate: drop. Ahead: hold, for at most 1,024
   messages or 50 ms. Past either bound the gap is abandoned and a `Reset` leaves first.
3. Never guess. `Reset` discards the book. The cell does no I/O, so it posts a standing
   `SnapshotRequest`; EX7 answers with the whole depth, and only once the gap has closed.
4. Book. By order: prices in a `BTreeMap`, each level a queue in arrival order, so queue
   position is exact. By level: price to size, zero removes. A crossed book serves no price.
5. Time. Venue time and receipt time are both kept. The clock offset is the smallest
   difference in a window, published with its uncertainty. No correction moves time backwards.
6. Gate, before an order exists. `stale_book`: the book awaits a snapshot, whatever its age.
   `silent_feed`: nothing heard for 5 s. `clock_skew`: the venue stamps over 500 ms ahead.

**Contract.**
```rust
// exists: qip_contracts::message, qip_sequencing::tracker, qip_orderbook::venue, qip_edge::cell
pub struct MarketMessage { pub object_id: ObjectId, pub origin: Origin, pub body: MessageBody,
                           pub venue_time: Timestamp, pub capture_time: Timestamp }
pub struct ReorderPolicy { pub max_buffered_messages: usize, pub gap_timeout: Duration }
impl VenueState { pub fn is_stale(&self) -> bool; pub fn mid(&self) -> Option<Decimal>; }
pub const GATE_STALE_BOOK: &str = "stale_book"; // beside GATE_SILENT_FEED, GATE_CLOCK_SKEW
```
- A watermark is the highest contiguous sequence, never the highest seen.
- Nothing here reads a clock or draws a random number, so a replay gives the same bytes.
- The order path does arithmetic on memory: no file, no socket, no read of the tick lake.

**State and bounds.** One book per subscribed instrument and venue, one sequence per venue,
feed and partition. Held out of order: 1,024 messages a stream. A restart keeps no book.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A sequence hole does not fill in time | Abandons it, resets the affected books, asks for a snapshot, refuses under `stale_book` and counts the messages lost | RK8, EX7 |
| A feed goes silent past its limit | Refuses every order for that venue under `silent_feed`. The book is not reset: a silence and a known-wrong book are different facts. Resting orders follow the venue's degradation row | RK8 |
| A venue's clock runs ahead of the cell's | Refuses under `clock_skew`, pauses cross-venue cycles and widens the uncertainty on that venue's events | RK8, EX6 |
| A book is crossed in continuous trading | Withholds every derived price, resets and takes one snapshot. A second crossed snapshot is withheld, not retried in a loop | PE5, RK4 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Reorder and replay change nothing | Any reordering inside the window gives the same releases, resets and watermarks, and one stream applied twice gives one snapshot digest. Removing the gap deadline fails the test | Now |
| Each gate fires and lifts | A driven cell is refused under each of the three gates and trades again when the cause clears. Deleting a check fails the test | Now |
| Planted faults are caught | At least 99% of planted gaps, duplicates and crossed books are flagged on a recorded real feed | 10,000 planted faults |

**Build steps.**
- [x] Decoders, sequencer, clock discipline, alignment, both books, checkpoints, flagged replay
- [x] The three gates and the snapshot request in the cell, driven by the simulated feed
- [ ] Wire `LineArbiter` and `FailoverReconciler` into the feed handler; nothing calls them
- [ ] Carry a snapshot's own sequence and end marker, and drop increments older than it
- [ ] Decode into a caller's buffer so a frame allocates nothing, and measure it under replay
- [ ] First real venue feed in shadow, after Door 1 and its PE2 decision

### PE9 · Tick lake and deterministic replay

| | |
|---|---|
| Lane | L0 only emits events to a drain off the decision thread. L2 flushes and seals. L3 replays, backtests and reviews. The order path never reads the lake |
| Takes | `MarketEvent` and each venue's `Entitlement` from PE8 and PE2; the platform's own outcome records from MN1; pass markers and control positions from EX1 |
| Gives | Sealed segments and a `Manifest` per input set; a `ReplayManifest` per replayed pass, to CO9 and KN3; recorded history to PE10, GR5, KN3 and CO6; rebuilt sessions for incident review to RK8 |
| Waits on | A PE2 retention right for each venue: no right, nothing kept. Venue history at the cell also waits on PE8's real feeds; until then the cell seals the simulated venue only |
| Sources | v10.1 §22, §44; v12.0 §4, §8; GCP v3.0 §9; v14.0 §51 |
| In the tree | built and tested. `backend/crates/libs/qip-storage` (`Lake`, `TickLakeWriter`, `RetentionRight`, `pin_market_history`), `backend/crates/libs/qip-contracts/src/replay.rs` (`ReplayManifest`), `backend/crates/apps/qip-edge-node/src/lake_replay.rs` (`replay_history`) |
| Register | R12-TICK, R12-DATA |

**Why it exists.** Without the record, nobody can say why a decision was taken, test a change
against what really happened, or retrain on it. The lake here once could seal market segments
and nothing did, so every tick seen was gone when the process moved on.

**How it works.**
1. Right first. Each entitlement says whether the canonical record and the raw bytes may be
   kept. One nobody evaluated is refused; a raw payload not kept leaves its hash.
2. Capture. Each event keeps venue, receive and normalised time, clock uncertainty, sequence
   and clock corrections. A tick is knowable when received, not when stamped.
3. Partition by class, venue, day, instrument and entitlement. The class is a closed enum
   (market, internal), so a world document cannot be written.
4. Seal in order of receive time, sequence and canonical text. The id comes from the content
   and the write is put-if-absent. A sealed segment is never edited.
5. Pin. A job names its input as a `Manifest` of keys and SHA-256 values under its own grant.
   A bad checksum or an unparsed line refuses a replay.
6. Replay a fresh cell and simulated venue, one pass per capture instant, on a manual clock.
   Same binary, seed and inputs give the same bytes: `BTreeMap` wherever order reaches
   output, no wall clock, sums in a fixed order. Journal and chain tail are compared.
7. Three uses. A backtest (GR5) reads only what was knowable at each step. The judge (KN3)
   runs old and new binary over one manifest. An incident (RK8) finds the first pass to differ.
8. Tiers. Hot 30 days, cold to 90, then deleted. Inputs of an open incident, or of a training
   run in the last 12 months, are first copied under a capped pinned prefix. A licence that
   ends sooner wins, and the manifests it breaks are marked unreplayable.

**Contract.**
```rust
// exists: qip_storage::tick_capture, qip_storage::lake, qip_contracts::replay
pub struct RetentionRight { pub canonical: bool, pub raw: bool }
impl TickLakeWriter { pub fn capture(&mut self, e: CapturedMarketEvent)
    -> Result<Vec<SegmentRecord>>; }
pub struct Manifest { pub name: String, pub segments: Vec<SegmentRecord> }
pub struct ReplayScope { pub universe: BTreeSet<String>, pub from_ns: i64, pub to_ns: i64 }
pub struct RetentionPin { manifest: String, reason: PinReason, until: Timestamp } // new
```
- The lake writer has no delete. Removal belongs to the retention policy alone.
- The cell cannot link the crate that holds the lake, so no order waits on history.
- A replay over another universe or window is another experiment, and its hash says so.

**State and bounds.** The writer seals at 512 events a partition or 4,096 in all. A history
query states its bounds (the node's replay: 10,000 segments, 2,000,000 ticks).

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| The store cannot be written | `capture` returns the error and holds nothing past its bound; the hole is counted | RK8, PL8 |
| Lake empty or partly unreadable, a byte changed, or replay differs | Fails the whole read, naming the segment or the first differing entry; nothing from it is evidence | KN3, RK8 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Replay equals the session | Reports, journal and chain tail match the session that sealed the lake; dropping one tick or changing the seed fails it | Now |
| Order path stays clear | Adding a lake read to a cell module, or the storage crate to the cell, fails `lane0_tick_lake` | Now |
| Recorded days replay | 30 consecutive recorded days replay with 0 differing journal entries | 30 days of capture |

**Build steps.**
- [x] Sealed, checksummed lake, retention rights, pinned history, bounded writer
- [x] Lake and spool replay, `ReplayManifest`, the guard that keeps Lane 0 off the lake
- [ ] `RetentionPin` and a retention job that honours pins and licence ends
- [ ] Reconcile `infrastructure/terraform/modules/data`: market segments are deleted at 90
      days in a bucket that also locks retention for 7 years
- [ ] The judge's two-binary run over one pinned manifest, reporting every difference

### PE10 · Features and learned representations

| | |
|---|---|
| Lane | L0 computes the changed features in the cell each pass. L2 keeps the two-time feature store at the centre. L3 fits representations and builds training rows |
| Takes | `MarketMessage` from PE8; recorded history from PE9; point-in-time world records from PE4; the clock's doubt per venue; the list of features a compiled strategy plan needs |
| Gives | `FeatureVector` to EX2 and DE1; `FeatureDigest` and `MarketStatePack` to CO3 and RK5; training rows and embeddings to GR5, CO4 and VS5 |
| Waits on | Nothing to compute. A representation enters a decision only after KN3 passes it |
| Sources | v10.1 §44; v12.0 §4, §8; v14.0 §51, §65 |
| In the tree | partial. `backend/crates/edge/qip-feature-dag` (`FeatureEngine`, `standard_suite`) runs in the cell; `backend/crates/services/qip-world-model/src/features.rs` (`FeatureStore`, `value_as_of`) serves the centre; `backend/crates/services/qip-training/src/representation.rs` (`MicroEmbedding`) has no caller. No feature carries a version |
| Register | R12-TICK, R12-REFLEX |

**Why it exists.** A model is fitted on one computation and then fed another. Nothing crashes;
the fills are simply worse than the backtest. A feature read before it could be known does the
same from the other end. One definition, run live and offline, closes both.

**How it works.**
1. A node is keyed by name, subject and parameters: twenty readers of one key cost one
   computation. A cycle is refused at registration.
2. A message dirties only the nodes reading that instrument and aspect, then their dependents,
   which run in topological order with no allocation per node.
3. Missing is not zero. Short history, a feed quiet past 30 s or a book reset for a gap makes
   the value and all computed from it `Undefined`.
4. Each central value holds `valid_at` and `available_at`, and a read names both. A value
   evicted by retention answers "truncated", never with an older one.
5. Parity. Training rows come from the same `FeatureEngine` driven over PE9 history. There is
   no second implementation. Today the microstructure fit computes its own spread and others.
6. A definition's version is part of its key. A changed formula, window or input raises it,
   and a cell that cannot supply a model's exact versions refuses the model.
7. An embedding standardises replayed examples and keeps the leading principal directions by
   fixed power iteration. It records cut-off, manifest and input versions; rows before the
   cut-off never score it. A larger encoder must beat it out of sample, after costs.

**Contract.**
```rust
// exists: qip_feature_dag::engine, qip_contracts::feature, qip_world_model::features
impl FeatureEngine { pub fn ingest(&mut self, m: &MarketMessage) -> Result<()>;
    pub fn evaluate(&mut self, as_of: Timestamp) -> Result<FeatureVector>; }
pub struct FeatureValue { pub value: f64, pub valid_at: Timestamp,
    pub available_at: Timestamp, /* and flags */ }
pub struct FeatureVersion { key: FeatureKey, version: u32 } // new
pub struct RepresentationCard { inputs: Vec<FeatureVersion>, manifest: String,
    training_cutoff: Timestamp } // new
```
- Incremental evaluation equals recomputing from scratch, bit for bit, on one binary.

**State and bounds.** The cell keeps 512 samples a series on a 100 ms grid, for the
instruments its plan names; the centre at most 4,096 series of 512 values. A plan over its
node cap does not compile. One embedding and one candidate per venue class.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A sequence gap or crossed book | Quarantines every feature of that instrument until the book is rebuilt | RK5, RK4 |
| Online and offline values differ | The feature and every model using that version go to shadow | KN3, RK4 |
| A new series would pass the store's cap | Refuses the new series; nothing held is silently replaced | GR3, PL8 |
| Inputs drift outside the fitted range | The model's weight is cut and it is marked for review | GR3, GR2 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Incremental equals full | Random streams give equal values; skipping one dependent's dirty mark fails | Now |
| Parity | Offline rows equal the live digests of the same session, 0 differences; a changed window in one path fails | One recorded session |
| No leakage | Moving a value's `available_at` after the read makes the read refuse it | Now |
| The embedding earns its place | Out-of-sample log loss beats raw features, 95% interval above 0 | 10,000 labelled rows |

**Build steps.**
- [x] The feature graph, quarantine, the two-time store and a deterministic linear embedding
- [ ] Build microstructure rows by driving `FeatureEngine` over lake history; test parity
- [ ] A version in `FeatureKey`, carried into `FeatureDigest` and every model pack
- [ ] `RepresentationCard`, and a scorer that refuses rows before the cut-off
- [ ] A node cap checked when a plan is compiled

### PE11 · Attention and active acquisition

| | |
|---|---|
| Lane | L2 routes signals each cycle and window. L3 ranks and launches acquisitions. Nothing here runs in L0 or waits on the order path |
| Takes | `AmbientSignal` from CO10; gaps and contradictions from PE7, CO3 and GR1; `WorldModelState` expiry from CO1; prices of acquisition from PL12; reputations from GR2 |
| Gives | An `AttentionEvent` for every routing decision, to CO8, CO12 and RK7; `InfoRequest` and scout jobs to PE1 and PE3; `CurriculumItem` input to GR4; realised gain to GR2 and CO6 |
| Waits on | Nothing to watch and ask. A paid source waits on Door 4; any sign-up or contact outside waits on Door 1. Until then the request is a draft with its price |
| Sources | v12.0 §9, §23; v14.0 §51, §65 |
| In the tree | partial. `backend/crates/libs/qip-contracts/src/ambient.rs` (`AttentionRouter`, `InfoRequest`, `rank_acquisitions`), used by `backend/crates/apps/qip-deepbrain/src/research.rs` (`launch_ranked`) and `acquisition_dispatch.rs` (`dispatch`). Value is in basis points, not dollars |
| Register | R12-AMBIENT |

**Why it exists.** Without a budget, one noisy detector spends all research capacity. Without
direction, the system learns only where it already trades, a biased and slow sample.

**How it works.**
1. A detector emits an `AmbientSignal` with severity, value, evidence and expiry. Severity
   under 1,000 basis points wakes nothing. Repeats cluster; a noisy producer is quarantined.
2. The router spends 256 activations an hour. Up to 256 more wait, ordered by severity times
   economic value; the rest are `Shed`. Each class wakes one pathway, advice only.
3. An uncertain decision raises an `InfoRequest` of one kind: new source, other provider,
   market probe, simulation, specialist, filing or re-measurement.
4. Value is `v = p x L` (`p` the chance the answer changes the decision, `L` the loss then
   avoided, in dollars); `c` is full cost. `v <= c` is refused; the rest launch by `v / c`
   until the budget is spent. The tree's starting proxy is significance x uncertainty
   reduction x urgency x (1 - cost).
5. Each purchase records the uncertainty that fell. A line that yields nothing is halted.
6. New-source requests go to PE1, lasting gaps to GR4, yield per dollar to PE1's scoring. A
   source that never changes a decision is polled less.
7. A tenth of the budget goes to a seeded random draw over thinly covered subjects, so the
   ranking's blind spots show.
8. Attention asks and PE2 decides, unchanged by rank or urgency. A refused source stays
   refused however valuable the question.

**Contract.**
```rust
// exists: qip_contracts::ambient
pub enum AuthorityBoundary { AdvisoryOnly }
pub struct AcquisitionCriteria { pub economic_significance_bp: u32,
    pub uncertainty_reduction_bp: u32, pub urgency_bp: u32, pub acquisition_cost_bp: u32 }
pub fn rank_acquisitions(requests: &[InfoRequest]) -> Vec<&InfoRequest>;
pub struct InformationValue { p_changes: f64, loss_avoided: Decimal,
    cost: Decimal } // new
```
- No activation carries order or spending authority: the type has one variant.
- Time is an argument: a replay routes alike. No request field can alter a licence decision.

**State and bounds.** 256 held signals, 1,024 cluster keys, 256 producers, 64 requests kept for
the cycle line. One sweep may spend 20,000 basis points of decision value on acquisitions.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A signal storm | Queues by value, sheds the rest; an expired signal wakes and costs nothing | RK7 |
| No handler for a request's kind | Marked unhandled with the reason; never passed off as a search | GR4 |
| The clock steps back | Refuses the call, so a spent budget cannot refill | PL8 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Budget holds | 10,000 signals in one window give at most 256 activations and no signal without a record | Now |
| No path to authority | Adding an order-path crate that names an ambient type fails `ambient_attention` | Now |
| Rank predicts value | Top-fifth requests realise more gain per dollar than bottom-fifth, 95% interval above 0 | 500 completed requests |
| Cost per useful signal | Falls quarter over quarter | 4 quarters |

**Build steps.**
- [x] Router with budget, clustering and quarantine; ranked launch; dispatch by kind
- [x] Realised gain recorded, and a halt for work that stops yielding
- [ ] `InformationValue` in dollars beside the basis-point rank, both logged
- [ ] The exploration share, and yield per source returned to PE1
- [ ] Handlers for alternative provider and filing fetch, each behind a PE2 decision

---

## Part 7. Cognition (CO)

The cognition plane turns records into statements about the world that can turn out wrong: what
is probably true now, what comes next, what causes what, and what would have happened under
another choice. Every statement carries a range, the evidence it rests on, an expiry and, once
reality answers, a score. Without the plane the system sizes a coin flip like a measurement,
takes correlation for cause, meets the same situation twice as if it were new, and learns only
from what it did. Nothing here can place an order, set a size or widen a limit. A cognition
output reaches the decision plane as a scored input, or as a narrowing.

### 7.1 Layers

| ID | Layer | It does | Lane | In the tree |
|---|---|---|---|---|
| [CO1](#co1--world-model-federation) | World-model federation | Holds several scoped, scored, expiring models of the world side by side and records where they disagree | L0, L2, L3 | built and tested |
| [CO2](#co2--memory) | Memory | Keeps what happened, what is true, how to do things and what the system is good at, all bounded | L0, L2, L3 | partial |
| [CO3](#co3--belief-state-and-uncertainty) | Belief state and uncertainty | States every proposition as a probability with evidence, range and expiry, and measures whether the ranges hold | L0, L2 | partial |
| [CO4](#co4--forecasting) | Forecasting | Forecasts from base rates and scored ensembles, written down before the outcome | L0, L2, L3, L4 | partial |
| [CO5](#co5--causal-inference) | Causal inference | Claims a cause only with a mechanism, a test that could refute it and named confounders | L0, L2, L3 | partial |
| [CO6](#co6--counterfactual-learning) | Counterfactual learning | Scores the paths not taken, against the same costs as the paths taken | L2, L3 | partial |
| [CO7](#co7--hypothesis-generation) | Hypothesis generation | Turns surprises into typed, falsifiable claims and counts every trial | L2, L3 | partial |
| [CO8](#co8--reasoning-and-the-specialist-panel) | Reasoning and the specialist panel | Puts scored specialists, critics and symbolic rules to work on a claim, under a deterministic veto | L2, L3 | built and tested |
| [CO9](#co9--simulation-twins-and-adversaries) | Simulation, twins and adversaries | Simulates markets, its own effect on them and hostile behaviour, and measures the simulator's error | L0, L2, L3 | built and tested |
| [CO10](#co10--ambient-model-mesh) | Ambient model mesh | Runs small background models that raise signals and wake deeper work | L2, L3 | built and tested |
| [CO11](#co11--causal-agency-and-intervention-planning) | Causal agency and intervention planning | Plans an action by its expected effect and measures the effect afterwards | L3, L5 | built and tested |
| [CO12](#co12--the-cognitive-loop-and-planning) | The cognitive loop and planning | Runs the eight stages of a cycle inside time and cost budgets and hands envelopes to fast lanes | L0, L1, L2, L3 | partial |

### 7.2 How they connect

```
PE4 records, PE7 evidence, PE10 features            EX fills and refusals, MN4 attribution
        |                                                          |
        v                                                          v
  CO1 world models ----disagreement----> CO7 hypotheses      CO6 counterfactuals
        |      ^                              |   ^                |
        |      +------ CO5 causal edges <-----+   |                |
        v                    |                    |                |
  CO3 beliefs <--- CO4 forecasts <--- CO2 memory <-+---- outcomes -+
        |                |            CO9 twins --> CO6       CO10 signals --> PE11
        v                v            CO8 panel reviews theses from CO7
  CO12 loop (CO11 plans) ----> VS8 opportunities, DE2 sizing, DE3 construction
        |                                        |
        +--> signed priors and digests --> EX1   +--> RK0 keeps the veto over everything
```

### 7.3 What the register says

| Domain | Rows | Complete or deploy-ready | Partial | Missing | Blocked | Wired into a binary | Proven end to end |
|---|---|---|---|---|---|---|---|
| R12-AGENCY | 69 | 49 | 13 | 0 | 7 | 52 | 0 |
| R12-AMBIENT | 48 | 31 | 17 | 0 | 0 | 40 | 9 |
| R12-REASON | 41 | 20 | 21 | 0 | 0 | 36 | 0 |
| R12-WORLD | 69 | 38 | 29 | 2 | 0 | 56 | 1 |
| R13-REASON | 1 | 1 | 0 | 0 | 0 | 0 | 0 |
| R13-WORLD | 1 | 1 | 0 | 0 | 0 | 0 | 0 |

Measured 2026-12-29. Of 229 rows, 140 are complete as code and 184 are wired into a binary, but
10 are proven end to end, 9 of them in the ambient domain. Most of the machinery exists. What is
missing is the proof that any of it forecasts better than the price does.

### 7.4 Done when

- Every forecast and belief is in the event log before its outcome is knowable, and is scored
  after. The count of unscored resolved claims is zero.
- Over at least 400 independent resolved claims, 90% ranges hold between 87% and 93% of the time.
- A forecaster moves a size only after it beats the market's own price after costs (I17).
- Removing all of cognition's optional inputs leaves a running system that trades the same or
  smaller, never larger. A test switches each off and asserts it.
- A frozen copy from 90 days earlier, run in shadow on the same stream, scores worse than the
  current system on new events.
- With every outside model vendor switched off for 72 hours, routine work keeps at least 80% of
  its normal score.

### CO1 · World-model federation

| | |
|---|---|
| Lane | L2 feeds, scores and arbitrates the members each cycle. L3 spawns branches and researches disagreements. Nothing in L0 reads a world model |
| Takes | `MarketEvent` and two-time records from PE4; venue state from PE8; identities from PE6; evidence from PE7; causal edges from CO5; `EffectAttribution` from CO11 |
| Gives | `WorldModelState` to CO3, CO7, CO9, CO10, CO12 and PE11; `ModelDisagreement` to CO7, CO10 and RK4; both to the log; a narrowing multiplier in (0, 1) to DE2; information requests to PE11 |
| Waits on | Nothing |
| Sources | v10.1 §8; v12.0 §9; v14.0 §52, §65 |
| In the tree | built and tested. `backend/crates/services/qip-world-model/src/federation.rs` (`Federation`, `WorldModelSpec`, `Arbitration`); `backend/crates/services/qip-world-model/src/now.rs` (`NowBrain`); `backend/crates/runtime/qip-kernel/src/federation_stage.rs` (`FederationStage`, `NARROWING_SCHEDULE`) |
| Register | R12-WORLD, R13-WORLD |

**Why it exists.** One shared model cannot say "the models disagree", because there is no second
one, and an average hides that the system does not know. The tree records a near miss: the
federation was built and tested while nothing constructed it, so the cycle read one model.

**How it works.**
1. Members cover entity and causal graphs, hidden-state filters, market, microstructure and event
   models and a model of the system itself. A member joins only with a declared scope, evidence
   lineage, claimed Brier ceiling, cadence and expiry. A missing field is a refusal naming it.
2. Each cycle a member states a probability for a shared proposition with evidence fit, causal
   coherence and uncertainty. Predictive performance is computed: `1 - mean Brier`.
3. Under two views, or with any view unscored, arbitration asks for information. At a mean
   uncertainty of 0.8 or more it abstains.
4. A composite is the mean of the four, uncertainty counted as `1 - u`. A spread of 0.05 or
   less, or a leader 0.1 ahead, merges by composite weight. Otherwise branches stay live.
5. A spread of 0.2 raises one research task per open proposition and multiplies the
   instrument's cap by 0.75, and 0.4 by 0.5. No arm exceeds one.
6. A branch records parent and trigger. One on the wrong side of an outcome is closed and kept.
7. A member whose input stops expires, and its scope is reported uncovered. A new kind of
   member enters the same way, is scored in shadow and narrows nothing until KN3 passes it.

**Contract.**
```rust
// exists: qip_world_model::federation
pub fn register(&mut self, spec: WorldModelSpec, at: Timestamp) -> Result<()>; // on Federation
pub fn arbitrate(&mut self, proposition: &str, now: Timestamp) -> Result<Arbitration>;
pub struct Disagreement { pub views: Vec<ScoredView>, pub spread: f64 }
pub enum Decision { Branch, Merge, Abstain, RequestMoreInformation(InformationRequest) }
// exists: qip_contracts::world_model
pub type WorldModelState = Validated<WorldModelStateFields>;
pub type ModelDisagreement = Validated<ModelDisagreementFields>;
```
- A merged probability is never returned without its disagreement. An unscored model has no
  default weight.
- Absence of a view is not disagreement and narrows nothing.
- A model's own conclusion is marked derived and never counts as independent evidence for itself.

**State and bounds.** 32 instruments per pass, 8 live branches, 7-day member leases, and a
forecast unanswered after 8 passes is abandoned on the record. The journal is drained into the
event log each cycle. The NOW Brain holds at most 4,096 variables and 128 particles per filter.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Members share one source and agree falsely | Counts views over one evidence lineage as one view | PE7, GR2 |
| Stale world model | Belief ages past its horizon and sizes are halved, never raised | CO3, DE2 |
| A quantum result is cited as causal evidence | The causal graph refuses the citation and counts it | KN3 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Disagreement survives | Two opposed members yield both views and a spread; returning only the average fails the test | Now |
| Narrowing cannot widen | Every spread from 0 to 1 yields a multiplier of at most 1 | Now |
| Shared lineage is one view | Two members over one source count as one | Once built |
| The population beats one model | Weighted Brier over resolved propositions is below the best single member's, at 95% confidence | 500 resolved propositions per scope |

**Build steps.**
- [x] Declaration, scoring, arbitration, lineage and the journal
- [x] Kernel stage with simple statistical members and the narrowing schedule
- [x] NOW Brain filters emitting `WorldModelState` and `ModelDisagreement`
- [ ] Count views that share evidence lineage as one in the spread and in the merge
- [ ] A market-twin member from CO9 and a microstructure member, each scored in shadow
- [ ] A report of each member's leave-one-out contribution, and retirement after two poor periods

### CO2 · Memory

| | |
|---|---|
| Lane | L2 writes and recalls inside the cycle. L3 consolidates. L0 never retrieves |
| Takes | Hypotheses, market state and decisions from CO12 and CO8; fills from EX4; outcomes from CO6; causal context from CO5; `KnowledgeDelta` from GR6 |
| Gives | `Episode` and precedents to CO3, CO4, CO8 and GR5; lessons and procedures to CO8 and GR4; `EpisodicDigest` to EX1 |
| Waits on | Nothing |
| Sources | v10.1 §10; v12.0 §9; v14.0 §51, §52 |
| In the tree | partial. `backend/crates/libs/qip-ai/src/memory/store.rs` (`EpisodicMemory`), `backend/crates/libs/qip-agents/src/memory.rs` (`ResearchMemory`, `Procedure`), `backend/crates/services/qip-learning-engine/src/self_model.rs` (`SelfModel`), `backend/crates/runtime/qip-kernel/src/central/episodic.rs`. I found no path that rebuilds episodic memory from the log at start-up |
| Register | R12-WORLD, R12-REASON |

**Why it exists.** Streaming estimators forget by construction. A weighted covariance cannot
answer "have we seen this before, and what happened?". A lesson that is not stored is paid for
again, and a store with no bound ends the process that holds it.

**How it works.**
1. Four memories, each with one job. What happened is the event log. What is true is the world
   model. How to do things is skills as code with tests. What it is good at is the self-model.
2. An `Episode` holds instrument, regime, measured market state, causal edges, findings,
   analyst stances, claim, decision, outcome, and two times: true at, and knowable at.
3. An episode is written for every material action, veto, surprise and regime change, with a
   sparse sample of calm. Surprise is computed from claim and outcome, never typed in.
4. Retrieval is locality-sensitive hashing over a fixed 40-number encoding: 4 tables of 6 bits,
   at most 256 candidates, exact ranking among them. It returns only episodes knowable strictly
   before the caller's instant, and two builds of the same data recall in the same order.
5. At capacity the sampler gives up one episode per insert. Surprise of 100 basis points or more
   is held for its information, up to half the store. Evicted near-duplicates fold into a count.
6. Consolidation promotes a lesson only with support from independent episodes by more than
   one contributor. A procedure needs 3 correct episodes, and is versioned.
7. The fourth memory decides how far the system trusts itself. With fewer than 10 graded
   outcomes a component has no estimate, and where there is no record it bets nothing.
8. On restart the working memories are rebuilt from the log, in order. A rebuilt store recalls
   the same neighbours as the one that stopped.

**Contract.**
```rust
// exists: qip_ai::memory
pub fn remember(&mut self, episode: Episode) -> Result<()>; // on EpisodicMemory
pub fn recall(&self, query: &EpisodeQuery, now: Timestamp, k: usize) -> Recall;
// new
pub fn rebuild_memory(records: &[LogRecord], capacity: usize) -> Result<EpisodicMemory>;
```
- Memory is a working set over the log, never a second source of truth. Where they differ the
  log is right and the memory is rebuilt.
- There is no read path that ignores `known_at`.
- A conclusion the system produced is marked as its own and is not evidence for itself.
- A recalled precedent informs a belief. It does not rewrite a confidence by itself.

**State and bounds.** 4,096 episodes, 32 retained members per abstraction, 256 procedures with
16 versions each, 128 outcomes per self-model component and 512 components. The log keeps what
memory drops.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A process restarts and memory is empty | Reports no precedent, ships no digest, and cells pause recognition-dependent strategies | RK8 |
| An outcome leaks before it was knowable | The record is refused, not re-dated | PE4, KN3 |
| Nothing has resolved for longer than the digest's life | The digest reads stale and the pause returns | EX1 |
| A memory of bad days crowds out normal ones | The half-store cap on surprising episodes holds | GR2 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| No look-ahead | Recall one nanosecond before `known_at` returns nothing; removing the filter fails | Now |
| Deterministic recall | Two stores built from one sequence return identical neighbours | Now |
| Restart changes nothing | A store rebuilt from the log answers 100 queries identically | Once built |
| Recall earns its keep | Forecasts with precedents have a lower Brier score than without, at 95% confidence | 500 resolved claims |

**Build steps.**
- [x] Bounded episodic store, surprise sampling, leak-proof recall and the digest producer
- [x] Lessons, versioned procedures and the self-model with a minimum sample
- [ ] Journal each resolved episode and rebuild the store from the log at start-up
- [ ] A test that a risk-gate veto and a regime change each write an episode
- [ ] With and without precedent: score both forecasts on the same claims and publish the gap

### CO3 · Belief state and uncertainty

| | |
|---|---|
| Lane | L2 forms, scores and ships beliefs. L0 applies only what a signed pack says, including the fall-back when it is stale |
| Takes | Evidence from PE7; views from CO1; forecasts from CO4; precedents from CO2; edges from CO5; derivations from CO8; `MarketStatePack` from PE10; data quality from PE5 |
| Gives | `BeliefState` to CO4, CO8, DE2, DE3, RK5, VS8 and, as priors with a time to live, EX1; reliability tables to GR2 and KN3 |
| Waits on | Nothing. Full weight in sizing waits on KN3 accepting a calibration record |
| Sources | v10.1 §11; v12.0 §9; v14.0 §51, §65 |
| In the tree | partial. `backend/crates/libs/qip-contracts/src/policy.rs` (`BeliefState`, `UncertaintyType`); `backend/crates/services/qip-reasoning-engine/src/bayes.rs` (`update`, `attenuate`); `backend/crates/services/qip-learning-engine/src/feedback.rs` (`CalibrationReport`); `backend/crates/runtime/qip-kernel/src/central/belief.rs`. I found no sizing path that applies the report's `confidence_adjustment`, and no cell reads a prior's value |
| Register | R12-WORLD, R12-REASON |

**Why it exists.** A point estimate cannot tell a measurement from a coin flip, so both get the
same size. "No evidence" and "conflicting evidence" also look alike, yet one asks to abstain.

**How it works.**
1. A belief is a falsifiable proposition with a distribution, evidence, causal path,
   confidence, kind of uncertainty and expiry.
2. From the prior, add each item's `atanh(weight)` in log-odds, at most 2 per item, discounted by
   `sqrt(distinct origins / items)`. A weak mechanism pulls back toward the prior, not zero.
3. Split the uncertainty. Aleatoric noise asks for a smaller bet. Epistemic ignorance asks for
   evidence, priced by PE11. Model uncertainty asks for a rival model (CO1).
4. Write the predicted 90% range to the log before the outcome is knowable. Score it after with
   Brier, log score and coverage, by claim class, source, horizon and regime.
5. A reliability table buckets stated probability against what came true. Its correction only
   lowers size, past 50 resolved claims and a gap over 10%.
6. A belief decays by expiry, not drift. One day without a new one reads stale and a cell
   halves its size. Never formed reads unavailable.
7. No evidence gives the prior and abstention. Conflict gives a wide distribution, a smaller
   size and a task for CO7.

**Contract.**
```rust
// exists: qip_contracts::policy
pub struct BeliefState { /* proposition, evidence_set, causal_path, confidence,
    uncertainty_type, expires_at */ }
pub enum UncertaintyType { Aleatoric, Epistemic, Model }
// exists: qip_reasoning_engine::bayes
pub fn update(prior: f64, evidence: &[EvidenceStrength]) -> BeliefUpdate;
// new
pub struct ReliabilityRow { pub claimed_bp: u32, pub resolved: u64, pub came_true: u64 }
```
- Confidence is arithmetic over evidence and record (ADR 0005). Nobody types it in.
- A belief with no evidence, no path or a past expiry is refused.
- A stale belief narrows. A producer with no belief ships none, not a neutral default.

**State and bounds.** Open beliefs are the unresolved drafts, capped by the prediction history.
Shipped priors live for the slot's time to live, five minutes. Scores are windowed per
component and recomputable from the log.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Overconfidence: claimed 80%, true 60% | Shrinks size through the reliability table and names the class | GR2, KN3 |
| Beliefs stop forming | Sizes are halved by the degradation table | RK8, DE2 |
| An input weight or base rate is out of range | Refuses it, naming the field (the tree clamps today) | PE5 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Stale cannot enlarge | For every belief age the multiplier is at most 1 | Now |
| Copies are discounted | Ten items of one origin move the posterior less than ten origins | Now |
| Ranges hold | 90% ranges cover 87% to 93% of outcomes; 400 gives about 3 points either side at 95% | 400 independent resolved claims |
| Correction helps | Corrected confidences beat raw ones on Brier score on later claims | 200 claims after fitting |

**Build steps.**
- [x] The contract, log-odds update, origin discount and calibration report
- [x] Priors produced and stamped with their oldest member; stale beliefs halve size
- [ ] Refuse an out-of-range weight or rate in `update` and `BaseRate::new`, not clamp it
- [ ] Reliability table per claim class, on the log and the owner's page
- [ ] Apply the correction in DE2's sizing, narrowing only, behind the 50-claim bar
- [ ] Coverage scoring of every written range, by horizon and regime

### CO4 · Forecasting

| | |
|---|---|
| Lane | L3 fits, scores and re-weights. L2 forecasts and blends each cycle. L0 reads only a shipped number with an expiry. L4 is one advisory input |
| Takes | Features from PE10; evidence from PE7; `BeliefState` and calibration from CO3; precedents from CO2; causal edges from CO5; the market's own price from PE8; the reasoning committee's forecast from CO8, as one scored input |
| Gives | `Forecast` and a blended probability to CO3, VS1, VS8 and DE2; scored records to GR2 and GR5; missed predicted ranges to CO7 |
| Waits on | Nothing to forecast and score. Door 3 (Trade) before any forecast prices a real order |
| Sources | v12.0 §9; v14.0 §44, §48, §51 |
| In the tree | partial. `Forecast`, `OutcomeDistribution`, `UncertaintyDecomposition` in `backend/crates/libs/qip-contracts/src/forecast.rs`. `Tournament` (`aggregate`, `equal_weight_aggregate`, `influence`, `resolve`) in `backend/crates/services/qip-learning-engine/src/tournament.rs`, run by `backend/crates/runtime/qip-kernel/src/model_tournament.rs`; horizon forecasts in `backend/crates/services/qip-world-model/src/lattice.rs` and `lattice_stage.rs`. `compare` and `BrierComparison` in `backend/crates/services/qip-prediction/src/scoring.rs` have no caller outside their crate. Base rates and a market-price blend are missing |
| Register | R12-MODEL, R12-WORLD |

**Why it exists.** A forecast nobody scores cannot be told from luck. This layer scores every
distribution stated in advance and guards against leaving a market price that was right.

**How it works.**
1. A question comes first: target, outcomes, horizon, resolution source, resolve-after instant.
2. Base rate next. A reference class is a predicate over past cases, fixed before its count is
   read: `p0 = (k + 1) / (n + 2)` for `k` hits in `n` cases. Every model must beat it.
3. Members answer independently: base rate, statistical models by horizon, analogues from CO2,
   the panel from CO8, at most one language-model forecast, any L4 output.
4. They pool linearly by earned weight, identical distributions counting as one cluster. With
   no earned weight all count equally, and the record says so.
5. The market's price is the starting forecast (I17): `used = m + w (own - m)` per category.
   `w` starts at 0 and rises only when `used` beats `m`, paired on the same resolved contracts,
   by more than 2 standard errors. A quote known after `own` was formed is refused as leakage.
6. Resolution scores every member and the blend: Brier `(p - y)^2`, log loss `-ln p(y)` with
   `p` floored at 0.000001, calibration error, pinball loss for quantiles, filed under the
   regime at opening.
7. Influence is a product of factors in (0, 1] (market share, calibration, information, cost,
   latency, predicted survival), so a factor only lowers a weight.
8. A language model's forecast is one scored input. It never sees or sets a size, a limit or a
   payment (I3). The blend is an input to DE2, not an order.

**Contract.**
```rust
// exists: qip_contracts::forecast
pub type Forecast = Validated<ForecastFields>;
pub struct UncertaintyDecomposition { pub epistemic: Decimal, pub aleatoric: Decimal }
pub struct ReferenceClass { pub id: String, pub hits: u64, pub cases: u64 } // new
pub struct BlendWeight { pub category: String, pub w: Decimal, pub resolved: u64 } // new
/// Refuses values outside [0, 1]; `w == 0` returns `market`, a case its test pins.
pub fn blend(market: Decimal, own: Decimal, w: &BlendWeight) -> Result<Decimal>; // new
```
- Recorded before the outcome is knowable, scored exactly once.
- A score that cannot be computed is unmeasured with a reason, never zero.
- `w` changes only through a trial charged to KN3.

**State and bounds.** 4,096 forecasters, 1,024 open questions, 128 scores per forecaster per
regime, 32 regimes, 256 research tasks, 256 blend categories. History lives in the event log.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Resolution source silent or disputed | Question stays open, unscored; past its limit it is abandoned with a reason | RK6 |
| Members disagree past the bar, or a forecast expires | Raises a research task citing each; an expired forecast leaves the price alone | CO7 |
| The blend stops beating the price | `w` returns to 0 in that category; bets there stop | GR2, DE2 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Duplicates buy nothing | `the_equal_weight_baseline_counts_a_duplicated_distribution_once` passes; summing a cluster instead fails it | Now |
| No later quote | A market quote known after the forecast is refused; removing the check fails the test | Now |
| Skill, not luck | On even-money questions an edge of 10 cents shows in about 100 independent bets, 5 cents in about 400, 3 cents in about 1,100 | Those counts |
| Ranges are honest | 90% ranges hold between 87% and 93% of the time | 500 resolved forecasts |
| Weights earn their place | Weighted pool beats the equal-weight pool on log loss | 400 resolved questions |

**Build steps.**
- [x] `Forecast` contract, tournament with scorecards and earned influence, run by the kernel
- [x] Paired Brier comparison with leakage refusal, in `qip-prediction`
- [ ] Promotion against the market's price: today `review_promotions` needs only 10 resolved
  forecasts and a mean Brier below 0.5, which does not show a member beats the price
- [ ] `ReferenceClass` as a member, with its class fixed before counting
- [ ] `blend` and `BlendWeight`, fed by `compare`, with `w` at 0 until it is earned

### CO5 · Causal inference

| | |
|---|---|
| Lane | L3 proposes, tests and retires edges. L2 reads the graph for concentration and stress. L0 gets only a signed digest |
| Takes | Bars and fills from PE8 and EX4; events from PE7; entities from PE6; hypotheses from CO7; experiment results from CO11 |
| Gives | `CausalEdge` with standing and conditions to CO1, CO7 and CO9; shared drivers to RK1; propagation paths to RK3; effect estimates with their intervals to CO11 |
| Waits on | Nothing to test and narrow. Door 1 (Earn) before the system runs an intervention on the outside world; until then it uses observation and simulation |
| Sources | v10.1 §9; v12.0 §9, §24 |
| In the tree | partial. `CausalGraph` (`reestimate`, `record_condition_failure`, `propagate`) in `backend/crates/services/qip-world-model/src/causal.rs`; controlled lead-lag in `granger.rs` beside it; `StructuralModel`, `backdoor_adjusted`, `staged_experiment` and `matched_control` in `backend/crates/services/qip-agency/src`; `discover_temporal_precedence` and `issue_causal_digest` in `backend/crates/runtime/qip-kernel/src/platform.rs`. Instruments, natural experiments and refutation tests are missing |
| Register | R12-WORLD, R12-AGENCY |

**Why it exists.** Models that learned one false link break together when the regime turns. The
repository met a small form: its precedence scan first ran without controls, so one shared
driver could manufacture many edges. This layer records why a link is believed and when not.

**How it works.**
1. An edge is a claim: cause, effect, mechanism, lag, signed strength, evidence, regimes where
   it holds and fails, confounders adjusted for and suspected.
2. Accounting identities and arbitrage relations go in first, as fixed points.
3. Lead-lag with controls proposes: a partial F-test at one lag, `p < 0.01` and partial R² of
   at least 0.02, confidence at most 0.5, half that with an unobserved confounder.
4. Identification, before any effect has a number: a back-door adjustment set that the graph
   accepts, or an instrument (two-stage least squares, first-stage F above 10), or a natural
   experiment (difference in differences around a release, expiry or index change), or a
   staged experiment with a drawn control. None of these: abstain.
5. Refutation, all three, on every identified effect. Placebo: shuffle the treatment or move
   the event date, and the effect must vanish. Random common cause: add a random covariate,
   and the estimate moves by less than 10%. Subset: refit on 100 draws of 80%, and the sign
   holds in at least 95.
6. Every test is a trial charged to KN3, so scanning many pairs raises the bar.
7. Three failures running in one regime retire an edge. It stays on record; a re-established
   link is a new edge.
8. Uses: a shared driver counts two positions as one (RK1); a failing edge narrows what
   depends on it; a feature with no causal path has its weight capped.

**Contract.**
```rust
// exists: qip_world_model::causal::CausalGraph, qip_agency::estimate
pub fn record_condition_failure(/* cause, effect, regime, known_at */) -> Result<ConditionFailures>;
pub fn backdoor_adjusted(/* model, treatment, outcome, data, prior */) -> Result<Estimate, Error>;
pub enum Refutation { Placebo, RandomCommonCause, Subset } // new
pub struct RefutationReport { pub passed: BTreeSet<Refutation>, pub draws: u32 } // new
```
- A correlation, or a forecast that came true, is never labelled an effect.
- An edge narrows a size and explains a choice. It never raises a size or makes a trade.
- A quantum result is not admissible as evidence for an edge.
- A query at an earlier instant sees the graph as it stood then.

**State and bounds.** At most 64 evidence ids an edge and 64 refused edges remembered. New: a
cap on live edges (start at 100,000), evicting retired edges to the event log first. A digest
older than 90 days is stale.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A back-door path stays open | Refuses the estimate and names the path; no number | CO7 |
| An edge names no cause or effect | Refused and counted. Once admitted, such an edge could reject every order downstream | RK7 |
| A refutation fails | Edge stays suggestive: it may direct research, never sizing | CO7 |
| The digest is stale at a cell | Causal support reads as absent | RK8 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Adjustment blocks the back door | A confounded design abstains; the identifying set yields a number; skipping the check fails | Now |
| Retirement counts | An edge retires on the third failure and not on the second | Now |
| Refutations bite | On synthetic data with no true effect, at least 95 of 100 runs are refused | Now |
| Edges hold out of sample | Sign holds on later data more often than for correlation-picked pairs, at 95% confidence | 100 edge tests over 60 days |

**Build steps.**
- [x] Causal graph with conditions, confounders, retirement and bounded propagation
- [x] Controlled lead-lag writing edges from the kernel; back-door estimator in `qip-agency`
- [ ] `RefutationReport`, and no edge above suggestive without all three
- [ ] Trial charging for the pair scan
- [ ] Event-study estimator, and an instrumental one that refuses a weak instrument

### CO6 · Counterfactual learning

| | |
|---|---|
| Lane | L2 queues declined and filled paths and scores those now due. L3 runs off-policy estimates and reviews rules |
| Takes | Refusals from DE1, RK0, EX2 and EX6; fills from EX4; scored results from MN4; recorded choices and their propensities from DE2 and DE7; bars and book state from PE9 |
| Gives | Scored declines and regret to CO7, GR2 and DE1's gate review; venue fill error to CO9; sizing caps to DE2; the counterfactuals of an `Episode` to CO2 |
| Waits on | Nothing in shadow. Door 3 (Trade) before the fill model can be checked against real fills |
| Sources | v10.1 §12; v12.0 §8, §9; v14.0 §48 |
| In the tree | partial. `evaluate_alternatives`, `score_declined` and `score_filled` in `backend/crates/runtime/qip-kernel/src/platform.rs`; `CounterfactualEngine` and `Alternative` in `backend/crates/services/qip-twin/src/counterfactual.rs`; the corrected bar in `backend/crates/runtime/qip-kernel/src/counterfactual_trial.rs` (`verdict`, `corrected_alpha`); narrow-only sizing review in `sizing_review.rs`. No off-policy estimator, and no recorded propensities |
| Register | R12-EXPAND, R12-MODEL |

**Why it exists.** A system that learns only from what it did learns from a sample its own rules
chose, and the bias compounds. This layer prices the path not taken, so each rule can be
defended or questioned with a number.

**How it works.**
1. Every decline is queued with the rule that made it: risk veto, profitability filter,
   feasibility gate, optimiser omission, strategy that did not fire. Fills are queued too.
2. A path is due when its horizon has passed and a bar has closed after it. No bar, it waits.
3. The alternative is planned from what was knowable at the decision, fixed, and only then
   settled against what happened. Nine kinds: trade, do not trade, larger, smaller, other
   venue, other region, later entry, other hedge, no hedge.
4. It uses the simulator's fill and cost model, with size capped at observed depth and impact
   charged. Outcomes are stored as simulated, with their method, apart from observed ones.
5. Results accumulate per rule, venue, regime and model. Regret is alternative minus action,
   as a mean per kind of alternative. Picking the best of nine after the fact flatters every
   one of them.
6. A finding needs a sample and a one-sided test against a coin flip, at
   `alpha = 0.05 / looks`, where `looks` counts this quarter's trials in the family.
7. Where the logging policy randomised (exploration, CO11 experiments), a new policy is scored
   off-line: weights `w = p_new / p_logged`, capped at 20, self-normalised and doubly robust,
   with effective sample size `(sum w)^2 / sum w^2`. A deterministic choice has no overlap,
   so the estimator abstains.
8. A result may narrow a size or open a question. Loosening a rule takes the full change path
   through KN3, and a hard limit is never loosened from this evidence (I8).

**Contract.**
```rust
// exists: qip_kernel::platform (DeclinedScore also names the gate, venue, rules and method)
pub struct DeclinedScore { pub gate: String, pub would_have_earned: Simulated<Decimal>,
    pub regret: bool, .. }
// exists: qip_kernel::counterfactual_trial
pub fn verdict(subject: &str, sample: usize, supporting: usize,
    account: &TrialAccount) -> Result<CounterfactualTrial>;
pub struct LoggedChoice { pub context: String, pub action: String, pub propensity: f64 } // new
pub struct PolicyValue { pub mean: f64, pub interval: (f64, f64), pub effective_n: f64 } // new
```
- A simulated amount cannot be read as bare money.
- No counterfactual result raises a size, removes a gate or widens a limit.
- A propensity of zero is refused, not clipped.

**State and bounds.** At most 256 paths waiting and 256 scores held per queue, 8 evaluations a
cycle shared by declines and fills. What the cap defers is counted and priced later.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| The fill model flatters reality | Fill error in basis points is charted per venue; it decides nothing by itself | CO9, RK4 |
| Queue full, path refused, or scoring behind | Counted as unscored or deferred; never scored on a guess | PL8 |
| Many near-copy findings | Each charges a trial, so the bar rises | KN3 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| A bad twin cannot act | Fills mispriced by 1,000 basis points withdraw no venue | Now |
| The control alternative matches | The `trade` alternative is within the venue's predicted fill error of the real fill, 90% of the time | 100 real fills, after Door 3 |
| Off-policy is honest | On a simulator with a known policy value, the 90% interval holds it in 87% to 93% of runs | Now |
| A rule is judged, not guessed | Its refused orders are compared with accepted ones after costs; an edge of 5 cents on even money needs about 400 independent ones | 400 refusals |

**Build steps.**
- [x] Declined and filled paths queued, priced by the twin, capped and counted
- [x] Trial-charged finding with a corrected bar; sizing review that can only narrow
- [ ] `LoggedChoice` with its propensity at every randomised choice
- [ ] Self-normalised and doubly robust estimators that abstain without overlap
- [ ] A per-rule report: sample, mean difference, interval, and what the rule saved

### CO7 · Hypothesis generation

| | |
|---|---|
| Lane | L3 to propose, type and rank. L2 for the test pass, which runs in the LEARN stage of each cycle (CO12) |
| Takes | Detector anomalies from the DISCOVER stage and PE10; `ModelDisagreement` from CO1; nearest episodes from CO2; missed predicted ranges from CO3 and CO4; unexplained co-movement from CO5; regretted declines from CO6 |
| Gives | A typed `Hypothesis` with a machine-readable `Falsifier`, registered in KN3's trial ledger. Verdicts go to CO5 (candidate edges), CO8 (theses to review), VS4 (ideas to express) and GR4 (what to learn next) |
| Waits on | KN3, for the count. Nothing else: it proposes and tests on recorded data. Funding a survivor is VS4's ladder |
| Sources | v10.1 §14; v12.0 §9; v13.0 §37; v14.0 §52, §62, §65 |
| In the tree | partial. `backend/crates/services/qip-world-model/src/falsification.rs` (`HypothesisSource`, `Falsifier`, `TrialLedger`); `backend/crates/services/qip-reasoning-engine/src/hypothesis.rs` (`HypothesisDraft`, `Hypothesis::form`); `backend/crates/runtime/qip-kernel/src/falsification.rs` (`Book`) |
| Register | R12-REASON, R12-WORLD, R12-TICK |

**Why it exists.** A parameter sweep produces variation, not novelty: thousands of
near-substitutes of a few ideas, each one more trial to pay for. And an untested idea reads like
a passed one. The tree records it: falsifiers were written at formation and never evaluated.

**How it works.**
1. Eight sources propose: a detector firing; a forecast outside its predicted range; two drivers
   that co-move with no known mechanism; a rule whose declines would have paid; an exposure no
   strategy expresses; an analogy from another asset class; a mechanism a model reads in filings;
   and (new) world models that disagree. A `SourceCensus` lists each as wired or unwired, and why.
2. A proposal becomes a hypothesis only in typed form: claim, causal chain (every step names an
   observable and a lag), falsifier, rival explanation, horizon. A model proposes, never decides.
3. Registration comes before any data is read. A statement already refuted in its family is
   refused. Otherwise KN3 charges one trial and returns the count (I16). A family has 64 trials
   and the ledger holds 256 families. At either bound it refuses. It never forgets a family.
4. Worth orders the queue: `priority = value_if_true * H(p) * urgency / test_cost`. `H(p)` is the
   entropy of the prior, so testing what is already believed ranks low. `value_if_true` is zero
   unless a strategy expressing the claim could pass DE1 at today's stage.
5. The test reads held-out data only: records knowable after formation and by the evaluation
   instant. One leaked record refuses the whole sample. One contradicting observation refutes;
   five clean closes survive a price claim; fewer is `Undetermined`, which is not survival.
6. A survivor becomes a low-confidence edge in CO5 and an idea in VS4. A refutation is kept.

**Contract.**
```rust
// exists: qip_world_model::falsification. Falsifier::new refuses a zero minimum sample
pub struct Falsifier { /* statement, feature, subject, breach, level, minimum_observations */ }
pub fn charge_proposal(&mut self, family: &str) -> Result<ProposalCharge>; // on TrialLedger
pub fn test(&mut self, family: &str, falsifier: &Falsifier, boundary: &HeldOut,
            sample: &[&FeatureValue]) -> Result<Verdict>;                  // on TrialLedger
```
- No hypothesis exists without a mechanism, a falsifier and a rival explanation (I3, I4).
- The ledger charges every trial. No proposer reports its own count, and the count only rises.
- Held-out means knowable later (PE4's second timestamp). A proposal has no size, price or side.

**State and bounds.** 64 trials a family, so at most 64 refutations; 256 families; 32 open
proposals, oldest out and counted. The event log is the archive; the ledger resumes from it.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A source floods proposals | Each one draws on its family's budget, so the family stops at 64 and the flood is a number, not a queue | KN3, GR4 |
| A sample mixes in-sample and held-out records | Refuses the whole sample and names the reason. The caller partitions the history and reports the tally of what it withheld | PE4 |
| A claim's observable has no two-time series (a quoted spread today) | Counts it and names it as unsettled. It is not tested against a series that cannot say when it was knowable | PE10 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Every trial is counted | Deleting the increment in `charge_proposal` fails `a_proposal_is_charged_to_its_familys_trial_budget_and_refused_at_the_budget` | Now |
| No leak reaches a test | `a_record_knowable_before_the_hypothesis_was_formed_is_refused_as_in_sample` passes, and a planted leak refuses the sample | Now |
| The ranking is worth having | Hypotheses tested in priority order survive more often than the same number drawn at random | 100 tested hypotheses |
| Sources earn their place | Each wired source has a survivor that passed VS4's holdout, or it is switched off | 4 quarters |

**Build steps.**
- [x] Typed hypothesis; falsifier gate on held-out data in LEARN; trial charging; source census
- [ ] Move the count behind KN3; wire the other sources one by one (one of seven is wired today)
- [ ] Priority formula with a random-order control; survivors handed to CO5 and VS4

### CO8 · Reasoning and the specialist panel

| | |
|---|---|
| Lane | L3 for the panel, the review and the derivation. L2 for the REASON stage, which places each question on a rung and applies the veto (CO12) |
| Takes | One ranked question a cycle from VS8 and CO7; an `AttentionEvent` from PE11; evidence from PE7; `BeliefState` from CO3; forecasts from CO4; causal edges from CO5; precedents from CO2; the rung from VS6 |
| Gives | A reviewed `Hypothesis` with computed confidence, named dissent and named gaps; the routing record and its bill. One scored input to CO4's blend (I3); a belief update to CO3, with its `SymbolicDerivation`; scored calls to GR2 |
| Waits on | VS6, for the rung. No door: the layer reads, reasons and writes records |
| Sources | v10.1 §14; v12.0 §9; v13.0 §37; v14.0 §52, §57, §62, §65 |
| In the tree | built and tested. `backend/crates/services/qip-reasoning-engine` (`ReasoningEngine::reason_weighing`, which the kernel calls and `reason` wraps; `RedTeam`); `backend/crates/agents/qip-investment-agents` (`Organisation::dispatch_panel`); `backend/crates/services/qip-cost-router` (`Router::select`, `Router::assess`); `backend/crates/runtime/qip-kernel/src/symbolic_stage.rs` |
| Register | R12-REASON, R12-MODEL, R12-FINOPS |

**Why it exists.** One model asked whether a trade is good answers fluently and is its own only
check. Averaging several views turns one well-evidenced objection into a small adjustment. And a
panel convened for every question costs more than most questions are worth.

**How it works.**
1. REASON takes one question a cycle. A declined question waits for new evidence or for its turn.
2. VS6 prices the question: `value_at_stake = equity * importance * confidence`, and a rung may
   cost at most 5% of it. The panel rung is priced at 0.30, so below 6.00 at stake no panel
   convenes. The stage records the rung, the verdict and the reason, and bills what ran.
3. A convened panel briefs each specialist under a manifest: named capabilities, a budget and a
   90-day review date. Every run is journaled before a finding is used. No journal, no hypothesis.
4. Findings become evidence with a stance, an origin and a weight. Nothing is averaged: dissent
   enters as contradicting evidence, and a specialist that declines is not counted as agreeing.
5. Confidence is computed, never supplied. Start at the class base rate. Add each item's
   log-odds, discounted by `sqrt(origins / items)` and capped at 2.0. Scale the move by the
   strength of the causal chain. Cut it when more than half the support has one origin. For
   sizing only, narrow it by up to 60% when the evidence disagrees with itself.
6. A red team of named checks attacks the thesis: already priced, sign error, one fact, stale,
   no primary source. A note costs 3%, a serious challenge 15%, and a fatal one rejects.
7. The symbolic stage derives the thesis again from rules, temporal order and constraints, and
   records each step with its premises. It can veto a proposal. It cannot create or enlarge one.
8. At the horizon each call is scored by regime (GR2). A specialist's share of compute follows
   what its work added, measured by leaving it out. Two poor periods in a row retire it.

**Contract.**
```rust
// exists: qip_cost_router::router. Cost and latency are refused before capability is asked
pub enum TierVerdict { Usable, Unaffordable { cost: Decimal, affordable: Decimal },
    TooSlow { needs: Duration, budget: Duration },
    Incapable { reaches_f64: f64, required_f64: f64 } }
// exists: qip_contracts::symbolic. check() refuses a step citing a rule or fact never declared
pub struct SymbolicDerivationFields { pub goal: String, pub conclusion: String,
    pub rules: Vec<String>, pub evidence: Vec<String>, pub result: ProofResult,
    pub violated_assumptions: Vec<String>, pub uncertainty_bp: u32, pub trace: Vec<TraceStep> }
```
- No constructor accepts a confidence. It moves only when evidence is added or withdrawn.
- No specialist holds authority: research cannot reach a venue, a proposer cannot approve, and
  the two veto seats are arithmetic against declared limits, with no model behind them (I2).
- Model text is data. A model that answers "buy everything" changes no size, order or claim.

**State and bounds.** One question a cycle; a bounded backlog of deferred runs, one entry an
agent. A cycle's compute ledger holds 12 model calls and 0.50 dollars. Today it is charged
after the stages ran, so it reports an overrun and prevents none (CO12 moves the check).

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Manifests pass their review date and every run is refused (seen: a long replay reported every agent as failed) | Defers each run to the backlog once, forms no hypothesis, and reports a governance lapse, not an agent defect. ACT does not wait | KN7, GR1 |
| The router's clock is not the tape's clock, so every latency budget looks spent | Convenes nothing and says so. The replay is refused past the review horizon | PL8 |
| A configured control is read by nothing (seen: the confidence bar) | A test changes the setting and asserts the placement moves | RK4 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| The panel is bought only when it is worth it | `a_tier_costing_more_than_the_value_at_stake_is_refused_with_the_reason_named` and `the_organisation_is_convened_only_after_the_cost_router_places_the_decision` pass | Now |
| A model cannot size | `a_model_that_answers_every_request_with_buy_everything_changes_no_size_order_or_claim` passes | Now |
| Dissent survives | `disagreement_is_carried_through_rather_than_averaged_away` passes | Now |
| The panel earns its cost | Decisions with a panel score better on the VS4 holdout than the same questions on the rung below, net of cost | 100 convened decisions |

**Build steps.**
- [x] Arithmetic confidence, red team, cost-gated panel, journaled runs, symbolic veto
- [ ] Bill a rung's measured cost in place of its assumed cost, per provider (VS6, MN3)
- [ ] Leave-one-out contribution a specialist, then compute shares and retirement from it (GR2)

### CO9 · Simulation, twins and adversaries

| | |
|---|---|
| Lane | L3 for worlds, stress and reactive replay. L2 for scoring fills and refitting the fill model in the LEARN stage. Nothing in L0 waits on a simulation |
| Takes | Recorded `MarketEvent`s and replay ranges from PE9; `WorldModelState` and drivers from CO1; causal edges from CO5; venue rules from EX7; the platform's own fills from EX4 and EX8; a `MicrostructureDelta` from GR6; candidates from VS4 |
| Gives | Labelled simulated fills and outcomes to VS4 and CO6; branches (`WorldBranch`) to CO3 and RK3; a per-venue fill error and fill correction to DE7; adversary postures to EX4 and RK6 |
| Waits on | Nothing to simulate. An error against real venue fills waits on Door 3; until then fills come from the simulated venue and the error says so |
| Sources | v10.1 §15; v12.0 §9; GCP v3.0 §11; v13.0 §37; v14.0 §52, §62, §65 |
| In the tree | built and tested. `backend/crates/services/qip-simulation-engine` (`MarketSimulator`, `CounterpartyAgent`, `ReplaySession`); `backend/crates/services/qip-twin` (`Simulated`, `FutureTree`, `FillCalibration`); `backend/crates/runtime/qip-kernel/src/adversary_review.rs` (`assess`) |
| Register | R12-WORLD, R12-TICK, R12-RISK |

**Why it exists.** Recorded history cannot answer back, so a plain replay overstates the
strategies that trade most. A simulator never compared with fills is confident, costly error.

**How it works.**
1. Replay rebuilds books from recorded ticks. An order pays latency, fees and impact, fills
   only what was offered and queues behind resting size. A gapped span credits no fill.
2. Reactive runs add seeded counterparties: passive, informed, momentum, competitor and maker,
   each confined to a declared information horizon. Spoofer and layerer behaviours exist only so
   that detectors can be tested against them (Lock 1). The platform never trades that way.
3. A candidate runs twice on one tape and seed, with and without the panel. The difference is
   its crowding cost, and an edge that inverts in company is recorded as such.
4. Worlds: drivers cross shock sizes, propagation strengths and both signs, at most 512
   branches. Observation reweights branches by likelihood, prunes below a floor, and splits a new
   branch when reality lands outside all of them. Only kinds with a data feed reach market readers.
5. Stress adds named scenarios, a sequence signed against the book within the library's
   largest moves, bootstrap Monte Carlo, and supply-link propagation.
6. Fill error in basis points is the twin's price against the venue's, signed so that negative
   means the twin filled better. It is charted per venue and never withdraws a venue (RK0, DE1).
7. The cost model is refitted from charged cost, `error = bias + slope * impact_unit`, by
   exponentially weighted least squares. A correction past the cost ceiling is refused.
8. Adversary review takes a window of 256 fill scores. From 10 fills a venue gets a posture; a
   recent half materially worse than the early half (5 bp) reads as adapting. It only reports.

**Contract.**
```rust
// exists: qip_twin::value. No accessor returns the value, so it cannot join realised money
pub struct Simulated<T> { value: T }
// exists: qip_twin::futures. The only variant, on purpose
pub enum Provenance { Synthetic }   // qip_simulation_engine::FlowCalibration is one-armed too
// exists: qip_twin::calibration::FillCalibration
pub fn observe_cost(&mut self, venue: &str, base: &CostModel, error_bps: f64,
                    impact_unit: Option<f64>) -> Result<Observed>;
```
- A simulated figure stays labelled through arithmetic, storage and display (MN2).
- One seed, one tape and one configuration give the same fills, byte for byte.
- A simulation may refuse or narrow and never raises a limit (I8). Too few fills is
  unmeasured, never benign.

**State and bounds.** 512 branches a tree, 256 fill scores, one calibration a venue.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| The twin is wildly wrong about fills (a tested case: twelve fills off by about 1,000 bp) | Records and charts the error and refits within the ceiling. No venue is withdrawn on it | RK4, GR3 |
| A simulated result is offered as a track record | The type does not convert; VS4 labels the rung it came from | KN3 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Simulated money cannot be added to real money | The `compile_fail` example in `qip-twin` still fails to compile | Now |
| The twin cannot move a venue | `a_twin_that_is_wildly_wrong_about_fills_never_withdraws_a_venue` passes | Now |
| No fill from a broken book | `no_fill_is_credited_against_a_book_inside_an_unreliable_span` passes | Now |
| The fitted model beats the fixed one | Mean absolute fill error on later fills is lower than the fixed cost model's | 200 fills at a venue, after Door 3 |
| Branch probabilities mean something | Outcomes fall inside the tree's 90% range 87% to 93% of the time | 200 scored horizons |

**Build steps.**
- [x] Tick replay, reactive agents, crowding comparison, future tree, business twin, stress
- [x] Fill error series, online cost refit, adversary posture by venue
- [ ] Publish each venue's error with sample count and fill source; hold-out test of the fit
- [ ] After Door 3: recalibrate counterparty flow on real fills and add the second variant

### CO10 · Ambient model mesh

| | |
|---|---|
| Lane | L3: the models run on a schedule or an event, never on a request. L2 reads their routed findings. Nothing on the order path names them |
| Takes | Price and record windows from PE4 and PE10; open forecasts from CO4; assumptions behind live strategies from VS4; `WorldModelState` from CO1 |
| Gives | `AmbientSignal` to PE11, whose router decides what it wakes, and to GR4; research tasks to CO12; goal candidates to CO11 |
| Waits on | Nothing. Every output is advisory. Acting on one goes through the same gates as any other output |
| Sources | v12.0 §9; v13.0 §37; v14.0 §52, §57, §65 |
| In the tree | built and tested. `backend/crates/libs/qip-contracts/src/ambient.rs` (`AmbientSignal`, `AttentionRouter`); `backend/crates/apps/qip-deepbrain/src/ambient_models.rs` (`MODELS`, `run`), with three models and the router wired into one binary |
| Register | R12-AMBIENT |

**Why it exists.** A system that looks only when asked misses what nobody asked. One that looks
all the time lets a noisy detector wake every specialist and spend the hour on one thing.

**How it works.**
1. Each model keeps one expectation about one subject and compares it with what arrived. Today:
   an AR(1) forecast that flags a miss of 4 residual deviations; a 256-path, 10-step bootstrap
   that flags a 15% drawdown on 25% of paths; and a breadth scan for many small moves one way.
2. A detection is a typed signal: class (surprise, opportunity, risk, assumption, capital),
   severity, novelty and urgency in basis points, deviation, baseline, evidence ids and expiry.
   A missing field is refused. A number above the scale is refused, not clamped.
3. PE11's router drops what is under 1,000 bp, clusters live repeats and picks one pathway.
4. It spends at most 256 activations an hour. The excess is held, up to 256, and admitted by
   `severity * economic value`. Past that it is shed, on the record.
5. A producer with 100 signals of which under 1% were neither repeats nor shed is quarantined
   until released. A model whose reputation from GR2 falls below the floor is quarantined too.
6. (new) Each activation is later scored: did the woken work change a forecast, a size or a
   refusal? Value per unit of compute is `useful activations / compute cost`. A model with none
   over a quarter is pruned and keeps its record. A replacement enters as a temporary entrant.
7. A model reaches capital only through promotion: evidence, a passed evaluation, a named
   approver and held deterministic controls.

**Contract.**
```rust
// exists: qip_contracts::ambient. Fields are private; new() refuses an incomplete detection
pub fn new(id, class, subject, severity_bp, trigger, detected_at, detection) -> Result<Self>;
pub fn route(&mut self, signal: &AmbientSignal, now: Timestamp) -> Result<Vec<AttentionEvent>>;
pub enum AuthorityBoundary { AdvisoryOnly }          // the only variant
pub struct Advisory<T> { /* leaves only through promote() */ }
// new
pub struct ProducerYield { pub activations: u64, pub useful: u64, pub cost: Decimal }
```
- Every signal names what ran it, `Schedule` or `Event`, so none waited to be asked.
- Every routing decision is recorded, including deferred, shed, clustered and expired.
- An expired signal wakes nothing, and a clock stepping back cannot refill a budget.
- No order-path crate names an ambient type.

**State and bounds.** 256 held signals, 1,024 cluster keys, 256 producers.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A storm of material signals | Holds the budget; defers, then sheds, each on the record | PL8 |
| One detector repeats itself | Clusters the repeats, then quarantines the producer | GR2 |
| The mesh stops | No finding is composed and the coverage gauge reads 0. Trading packages are unaffected | GR1 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| The budget holds in a storm | `a_storm_never_exceeds_the_attention_budget_and_every_excess_signal_is_deferred_or_shed` passes | Now |
| Repeats cost nothing | `a_repeat_of_a_live_signal_is_clustered_and_spends_no_budget` passes | Now |
| No short cut to capital | `no_order_path_crate_names_an_ambient_type_and_an_advisory_cannot_be_unwrapped_but_by_promote` passes | Now |
| Signals are worth their compute | Routed subjects show a larger later move or a changed decision more often than subjects drawn at random | 500 activations |
| Pruning helps | Value per unit of compute rises after a prune, against the frozen copy | 2 quarters |

**Build steps.**
- [x] Typed signal, budgeted router, quarantine, promotion gate, three journaled models
- [ ] Outcome link: record what each activation changed, keyed by signal id
- [ ] Yield per producer with a random-wake control; prune on it (GR2)
- [ ] Sentinels for strategy assumptions, liquidity loss and crowding

### CO11 · Causal agency and intervention planning

| | |
|---|---|
| Lane | L3 to specify, generate, simulate and gate. L5-scale horizons to measure effects. Nothing here is on the order path, and a trade is DE's and EX's work |
| Takes | Goal candidates from CO10 and CO12; causal edges and identifiability from CO5; simulations from CO9; registered tools and identities from KN7; conduct rules from MN9 |
| Gives | `GoalSpec` and `InterventionPlan` to CO12; an `ActionIntent`, as a draft, to KN7; `EffectAttribution` to CO5, CO1 and GR2; refusals to RK6 |
| Waits on | Door 1 for every act outside the system, which stays a draft until then. KN5 for any level above shadow. MN5 and MN6 alone move money |
| Sources | v12.0 §24; GCP v3.0 §12; v14.0 §52, §62 |
| In the tree | built and tested. `backend/crates/services/qip-agency` (`engine::run_governed`, `ActionGuard`, `DraftingAdapter`); `backend/crates/libs/qip-contracts/src/expansion.rs` (`GoalSpec`, `EffectAttribution`). It plans in shadow and drafts internally; no adapter acts outside |
| Register | R12-AGENCY |

**Why it exists.** A forecast does not say which variable may lawfully be moved, or whether
moving it caused what followed. Without this, every good outcome is credited to the action.

**How it works.**
1. A goal is a typed record: target state, entities, horizon, success metric, tolerated
   uncertainty, budget, risk envelope, jurisdictions, identity, forbidden side effects and
   methods, stop conditions and rollback. A missing field is refused. Wanting grants nothing.
2. The affordance graph records what can be observed, what is owned, which tool moves which
   variable, at what cost, delay, reversibility and authority.
3. Candidates always include exactly one do-nothing baseline. Each is compared on nine axes:
   effect, confidence, cost, capital, time, reversibility, legality, conduct risk and downside.
4. Identification decides. The floor is `1 - tolerated uncertainty`. Below it the engine
   abstains, gathers evidence or proposes an experiment. An unmeasured lever is never admitted.
5. The guard stands before every call: conduct rules, tool registry, approvals, justification.
   A false claim, manipulation, fake consensus or rumour engineering makes a plan infeasible.
6. The pass runs observe, predict, specify, levers, generate, simulate, gate, act, observe
   effect, attribute, update, in that order. No stage follows a failed one.
7. Shadow calls no adapter; the ambient door only appends to an internal outbox.
8. Effects are measured by a held-out draw, a staged rollout or matched controls, at several
   horizons. A before-and-after reading is filed as not identified and updates nothing.

**Contract.**
```rust
// exists: qip_agency::engine
pub trait Adapter { fn call(&mut self, step: &Step) -> Result<(), Error>; }
pub enum Decision { Execute(InterventionPlan), GatherEvidence(Vec<String>),
    ProposeExperiment(Vec<String>), Abstain(Vec<String>) }
// exists: qip_agency::autonomy. The default is Shadow
pub enum Authority { Shadow, NarrowReversible, NarrowCompensable,
    BroadInternal, External, Capital }
```
- `External` is refused by ADR 0114 and `Capital` by ADR 0003, 0021 and 0108. Door 1 alone does
  not change that: opening outward action also needs a new ADR and an adapter.
- Authority widens one class at a time, on identified evidence and a named approver (I8).
- No goal widens a limit or its own authority (I8). Deception, fake identities, market
  manipulation and breaking a provider's terms are never candidates (Lock 1).

**State and bounds.** 1,024 voice records, 4,096 bytes a message; audits journaled.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A lever's effect is not identified | Returns no plan to execute; asks for evidence or an experiment | CO5 |
| Many drafts together look like several independent voices | The repetition and campaign checks withhold the pass | RK6, MN9 |
| A measured side effect drifts past the prediction | Narrows the class's authority at once | KN5 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| No plan without identification | `a_plan_whose_levers_are_weakly_identified_is_never_returned_for_execution` passes | Now |
| No call without the guard | `each_guard_check_alone_withholds_the_plan_before_any_adapter_call` passes | Now |
| Ambient reaches only the outbox | `the_door_can_reach_only_the_internal_outbox_and_a_hostile_subject_is_withheld` passes | Now |
| Predicted effects are honest | Measured effects fall in the predicted range 87% to 93% of the time | 100 held-out actions, after Door 1 |
| Acting beats not acting | The treated group's effect exceeds the held-out baseline after cost | Per action class, 200 units |

**Build steps.**
- [x] Goal, comparison, guard, stage order, attribution, shadow command, internal outbox
- [ ] A producer of declared plans, so warm work reaches `engine::run` without the ambient door
- [ ] Predicted-range record per shadow plan, scored when the outcome is observable
- [ ] After Door 1: an ADR, then one reversible outward adapter at draft-and-release, A2 first

### CO12 · The cognitive loop and planning

| | |
|---|---|
| Lane | L2 for the cycle. L3 for planning and for work that does not fit inside a cycle. L1 and L0 act inside what the cycle last handed down and never wait for it |
| Takes | `MarketEvent`s and fills from PE and EX; beliefs, forecasts and questions from CO1 to CO8; `AttentionEvent`s from PE11; limits from RK0; capital from DE5; goals from the owner's purpose (KN1), and plans from CO11 |
| Gives | A `CycleReport` in the journal; proposals to DE; `CapitalGrant` and `RiskEnvelope` to faster lanes through DE5 and PL3; a weekly written plan to PL11; scored outcomes to CO6 and GR |
| Waits on | Nothing to run on paper. RK8 decides what a halt stops |
| Sources | v10.1 §6; v12.0 §9; v14.0 §52, §65 |
| In the tree | partial. `backend/crates/runtime/qip-kernel/src` (`Stage`, `Platform::run_cycle`, `LANE_TWO_CADENCE`) runs all eight stages. No stage has a time budget, nothing is shed under load, and there is no planner over goals |
| Register | R12-ARCH, R12-RES, R12-FINOPS |

**Why it exists.** One loop fixes the order, so nothing is sized before it is understood and
every outcome is scored. Without budgets the slowest thought sets the pace.

**How it works.**
1. The stages are SENSE, UNDERSTAND, DISCOVER, REASON, SIMULATE, DECIDE, ACT, LEARN. A cycle
   dated before the last one is refused, not moved forward. Each stage records whether it ran,
   what it produced, how long it took and what went wrong. A failure does not stop LEARN.
2. (new) Each stage has a time and cost budget, set as a share of the cycle interval (300 s by
   default): sense 20 s, understand 40 s, discover 30 s, reason 90 s, simulate 60 s, decide
   20 s, act 5 s, learn 35 s. A stage checks its deadline between items, never mid-record.
3. (new) Under load it sheds in this order: extra breadth, optional scenarios, the panel,
   new discovery. A shed item is named in the report and queued with a bound.
4. (new) Never shed: absorbing market events, the pre-trade checks, the halt check, fill
   scoring and the journal. If a proposal needed a stage that was shed, there is no new
   proposal. Orders that only reduce risk still pass their checks.
5. Stale inputs narrow rather than halt: stale causal edges drop regime conditioning, stale
   beliefs fall back to a fixed conservative multiplier, stale marks are frozen and flagged.
6. The slow loop sets an envelope. A lane-2 refresh once a minute may narrow an instrument
   before DECIDE. Grants and limits carry expiries, and an expired one permits nothing new.
7. (new) Planning: predict, notice surprise, explain it two ways, choose the step with the
   highest value per cost that settles it, act, score, keep the lesson. Plans live in L3.

**Contract.**
```rust
// exists: qip_kernel::cycle
pub enum Stage { Sense, Understand, Discover, Reason, Simulate, Decide, Act, Learn }
pub struct StageOutcome { pub stage: Stage, pub ran: bool, pub produced: usize,
    pub elapsed: Duration, pub detail: String, pub problems: Vec<String> }
// new
pub struct StageBudget { pub wall: Duration, pub cost: Decimal, pub shed_rank: Option<u8> }
pub struct PlanStep { pub question: String, pub value: Decimal, pub cost: Decimal }
```
- `shed_rank = None` means never shed. No configuration can give a safety check a rank.
- A skipped stage says why. "Nothing happened" and "nothing was attempted" differ.
- No lane faster than L2 calls into the cycle. The envelope travels one way.
- The plan chooses work. It cannot choose the purpose or widen a lock (I8).

**State and bounds.** One journaled report a cycle. One compute ledger a cycle (12 model calls,
0.50 dollars), charged today after the stages ran: it reports an overrun, it prevents none.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| The caller's clock walks backwards | Runs no stage, counts eight skips and one problem | PL8 |
| The centre's cognition is lost | New cognition queues in a bounded backlog; installed packages continue | RK8 |
| The kill switch is tripped | No order leaves; the stages still report | KN6, RK8 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Every stage runs and says why | `a_cycle_with_no_data_still_runs_every_stage_and_says_why_each_was_quiet` passes | Now |
| A halt holds | `a_tripped_kill_switch_stops_the_assembled_platform` passes | Now |
| (new) Shedding is safe | With a stalled panel, no safety step is skipped and no new exposure is created | Now, once built |
| (new) Budgets fit | 99% of cycles finish inside the interval under a replayed busy day | 1,000 cycles |

**Build steps.**
- [x] Eight stages, per-stage outcome and timing, journal, backwards-clock refusal
- [x] One-minute tactical refresh and the bounded research backlog
- [ ] Check the compute ledger before each paid rung, so it refuses the spend
- [ ] `StageBudget` with deadlines and measurement only; then shed ranks, with the safety test
- [ ] Weekly plan record: goal, question, expected value, cost, result
