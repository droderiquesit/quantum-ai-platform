### GR8 · The factory: building itself

| | |
|---|---|
| Lane | L5 specifies, builds, judges and releases. L3 files needs. No lane below L3 waits on it |
| Takes | `ToolSpec` and `BrainSpec` proposals from GR6; faults from GR9; the chosen change from GR10; ideas from CO7 and requests from BZ3; the protected set from KN1 |
| Gives | A change record with its evidence bundle to KN3; a release by digest to PL9; a removal and its reason to GR1 |
| Waits on | A person, for every production release. Self-release waits on KN3 working and on the owner amending the release rule by decision record |
| Sources | v12.0 §29; GCP v3.0 §13, §14; v13.0 §42; v14.0 §54 |
| In the tree | partial. Agent boundary: `scripts/agent-guard.mjs`, `scripts/agent-lanes.mjs`, `scripts/agent-policy.json`, `.github/workflows/agent-boundary.yml` and `agent-sandbox.yml`. Evidence bundle: `backend/crates/services/qip-release-assurance` (`validate_bundle`, `MutationEvidence`), reached only by `qip release check`, which a person runs. No judge with private tests |
| Register | R12-CICD, R12-GOV, R12-SEC |

**Why it exists.** A system that only a person can change improves at that person's speed. One
that changes itself unchecked will one day delete the check that stopped it.

**How it works.**
1. A need arrives as one sentence: inputs, outputs, promises, tests. The tests are written and
   committed first, and a different worker writes the code.
2. A lane manifest names each worker's role, branch, owned paths, acceptance commands and budget
   (at most 360 minutes, USD 50, 2,000,000 tokens). Unordered overlap is refused.
3. Several independent attempts run in a sandbox with no secrets, no money and egress only to
   listed package registries. Rust builds the money core; elsewhere any language sits behind a
   boundary with its own contract tests.
4. The runner, not the builder, runs the gates and the mutation check: break the code, see the
   new test fail for the right reason, restore byte for byte, see it pass.
5. A diff pass refuses a change that deletes or ignores a test, widens a tolerance or limit,
   removes a check, or touches a protected path without a person's approval.
6. KN3 picks the best attempt or none. One image moves by digest through `dev`, `test` and
   `stage`, as a canary where money or customers are touched, with the old digest kept.
7. Today a person approves every production release, and `deploy.yml` refuses `prod` on every
   trigger. A successful `ci` run on `main` does start its `dev` path without a further click.
8. Target classes: reversible work ships on the judge; money or customer work adds a canary; a
   tighter protection acts at once and is judged after (I14); a looser one needs the judge, 30
   days of evidence and the owner's yes; kernel, judge tests and locks are the owner's alone.
9. That target, the judge releasing outside the kernel, needs a decision record and working
   locks first. Until both exist the factory's last step is a draft for a person.
10. Every version is archived. A module unused, or adding nothing, for 60 days is removed.

**Contract.**
```rust
pub enum ChangeClass { Reversible, MoneyOrCustomers, Tighten, Loosen, Fenced } // new
pub struct ChangeSpec { layer: String, sentence: String, tests: Vec<String>,
    class: ChangeClass } // new
pub fn validate_bundle(candidate: &ReleaseCandidate) -> Result<()>; // exists: qip_release_assurance
```
- The class is computed from the diff, never taken from the builder; in doubt, the stricter.
- The factory never edits the kernel, the judge's tests, a lock or a fence.
- It never weakens or deletes a test to pass. Every package is on the committed allow-list.

**State and bounds.** One open change per layer; an append-only archive; sandboxes die with the
lane. Work on the factory itself takes at most 10% of the computing budget to start.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Three attempts fail on one need | Stops, records why, leaves the old version | GR10, GR1 |
| Two workers claim one path or record number | Refuses the manifest; a number is claimed in the index first | The lane planner |
| An agent commits with no marker | Protected paths still need a signed commit or a person; other paths are a stated blind spot | The owner |
| The judge is down or under its catch rate | Money changes stop; nothing is released on the builder's word | KN3, GR9 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Boundary holds | `agent-guard.test.mjs` passes, and removing the protected-path rule fails it | Now |
| Planted bad changes | The judge catches at least 95 in 100, four weeks running | 100 planted changes |
| Weakening is refused | A change that adds `#[ignore]` or deletes an assertion is refused by name | Once step 5 exists |
| It builds | 50 factory changes released, no lock breached, modules in 3 languages, 1 module removed unprompted | 50 releases |

**Build steps.**
- [x] Roles, protected paths, lane budgets, sandbox egress and the `prod` refusal
- [x] Evidence-bundle types with mutation evidence and gates-not-run
- [ ] CI validates the bundle, and runs the test-weakening diff pass on planted examples
- [ ] A judge whose tests the builder cannot read (KN3); then the self-release decision record

### GR9 · Healing itself

| | |
|---|---|
| Lane | L0 and L1 contain by fixed rules. L2 detects and diagnoses. L3 repairs through GR8. L5 plants faults and scores the drills |
| Takes | Signals, incidents and audit records from PL8; reconciliation breaks from EX8 and MN1; drift from GR3; a halt or degraded state from RK8 |
| Gives | A containment action, an incident record and a replay fixture to PL8 and PL11; a repair need to GR8; a lesson to CO2 and GR1 |
| Waits on | Nothing to contain. A repair waits on KN3 and, for production, a person. Restarting after a halt is the owner's |
| Sources | v12.0 §29; GCP v3.0 §13, §14; v13.0 §42; v14.0 §55 |
| In the tree | partial. `backend/crates/libs/qip-observability/src/aiops.rs` (`detect_level_shift`, `triage`, `Remediator`, `Runbook`); one runbook wired in `backend/crates/apps/qip-deepbrain/src/operations.rs` (`runbooks`, `REVIEWED_RUNBOOK_SET_DIGEST`); drills in `scripts/game-day/harness.mjs`. No scheduled planting |
| Register | R12-RES, R12-OBS, R12-CICD |

**Why it exists.** A fault left running spends money until somebody looks. One "healed" by
loosening a limit or editing a record is worse, because now nobody can see it.

**How it works.**
1. **Detect.** Health probes, stale-data ages, breaker states, reconciliation breaks, and a
   level shift over 6 samples either side, with no static threshold.
2. **Contain.** Switch off the smallest faulty part and keep the rest. Only a runbook action
   runs: `restart`, `rollback`, `scale`, `failover`, `drain`, `quarantine` or
   `disable_capability`, each on named targets. The record is journalled before the effect.
3. **Roll back first.** If the fault began with a release, return to the previous digest
   before diagnosing. Never patch forward into a live fault.
4. **Diagnose.** Join deploys, data anomalies, venue behaviour and model drift into one
   timeline, then build a replay that shows the fault from the journal.
5. **Repair second.** The reproduction becomes a committed test that fails; the fix is a
   change like any other and goes through GR8 and KN3.
6. **Verify.** The replay passes, the signal returns to its band for one full window, and the
   incident stays open until both are read.
7. **Learn.** Keep the test, record the cause, and add a planted fault of the same kind.
8. After 3 failed repairs, stay on the last good version and leave the part off.
9. First moves are fixed: a crash restarts, then returns to the previous version; a bad source
   is cut off and uncertainty widens; a venue fault or a books mismatch cancels open orders and
   stops that account; runaway cost freezes all spending but bills and tax.

**Contract.**
```rust
// exists: qip_observability::aiops
pub struct Runbook { pub name: String, pub action: String, pub targets: BTreeSet<String> }
pub fn remediate(&mut self, incident: &str, action: &str, target: &str) -> Result<String>;
```
- An action no runbook names is refused, audited and written up for a person.
- Healing never touches a lock, clears a halt, or rewrites the books (I14, Lock 4).
- A fix never weakens a test, a limit or a record, and the healer holds no extra credential.

**State and bounds.** 128 iteration times, 256 timeline events, 64 signals per entity; incidents
and audit records are appended to the hash-chained log.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| No replay reproduces the fault | Today no automated action runs; a tighter containment rule must be argued by decision record | The owner |
| The audit record cannot be written | Refuses the action | PL8 |
| The action fails or makes it worse | Records it, enters safe mode: no new risk, open orders cancelled, bills and tax paid only while Door 4 is open | KN6, RK8 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Unlisted actions are refused | A runbook naming a foreign target fails and flips nothing; dropping the lookup fails the test | Now |
| Planted faults | 8 in 10 fixed without a person, under 1 fix in 20 wrong | 100 planted faults |
| Containment time | Median under 5 minutes | 30 faults |
| Rebuild | From backup in under 4 hours, books matching | Each monthly rebuild |

**Build steps.**
- [x] Anomaly detector, timeline, triage and the audited `Remediator`
- [x] One runbook (shed research), its reviewed digest, and the replay fixture before acting
- [x] Game-day harness with `kill`, `pause` and file faults
- [ ] A weekly scheduled run that plants faults and records time to contain
- [ ] An incident turns into a GR8 need with its failing test attached
- [ ] Rollback by digest as a runbook effector, proven against a planted bad release

### GR10 · The self-advancement loop

| | |
|---|---|
| Lane | L5 runs the loop on a schedule. L3 supplies the measurements. Canaries run beside the old version in whatever lane it lives |
| Takes | Each layer's proof results; `EffectAttribution` from CO11; W after costs and tax from MN3 and MN4; the self-model from GR1; verdicts from KN3 |
| Gives | A chosen change and its predicted range to GR8; a promote or remove decision to PL9; a scored estimate to GR2 |
| Waits on | KN3 to judge and, for a production release, a person. Advancing W itself needs real income (Doors 1 and 2); until then it advances shadow measures |
| Sources | v14.0 §54, §68 |
| In the tree | partial. Pieces only: `backend/crates/services/qip-evolution/src/challenger.rs` (`ChallengerTest`, `TrialLedger`), used by `backend/crates/apps/qip-deepbrain/src/succession.rs`; `backend/crates/services/qip-expansion/src/meta.rs` (`record_outcome`). No loop over layers and no frozen copy |
| Register | R12-EXPAND, R12-MODEL, R12-EVID |

**Why it exists.** Work goes to what is interesting or loud unless something ranks it. A system
that grades itself then reports progress that the money does not show. This loop picks by
expected effect on W, lets an outsider judge, and scores its own choice.

**How it works.**
1. **Measure.** Every layer's proof table reports status, value, sample count and date on a
   schedule. An unmeasured proof reads as unmeasured, never as passed.
2. **Find the weakest layer.** For each, predict a 90% range for the change in annual growth of
   ln(W) if it improved, less the cost of the work. Rank by the lower bound; ties go to the
   cheaper change. A layer with a failing safety proof goes first.
3. **Propose.** One change to code, data, a model or a rule, with the measure it should move
   and by how much, written before any result. It is counted in the trial ledger.
4. **Judge.** KN3 runs it on tests the system cannot read (Lock 5).
5. **Canary.** It runs beside the old version on a small share, or in shadow.
6. **Promote or remove.** Promote only if the result falls inside or above the predicted range
   and beats both the current version and the frozen copy after deflating for trials.
   Otherwise remove it and keep the lesson.
7. **Score the estimate.** Compare predicted with realised. The record reweights step 2.
8. **Beat the frozen copy.** Last quarter's system, pinned by digest, sees the same events in
   shadow. Winning against last week does not count.
9. A better score with no better W is treated as a fault in the score.
10. The loop changes its own ranking rule by the same seven steps and the same judge.

**Contract.**
```rust
pub struct LayerProof { layer: String, passed: Option<bool>, samples: u64, at: Timestamp } // new
pub struct Advancement { layer: String, predicted_lo: f64, predicted_hi: f64,
    realised: Option<f64>, trial: u64 } // new
// GR5 defines FrozenCopy: last quarter's release, pinned by digest
// exists: qip_evolution::challenger
pub struct TrialLedger { evaluated: usize, refused: usize }
```
- The purpose, the locks, the doors, the kernel and the judge's tests are not in the set the
  loop can name. More capability gives it no more permission (I8).
- One open change per layer, so a result has one cause.
- The runner records results. The system's own report of them is not evidence.

**State and bounds.** One proof record per layer and test, the last 8 quarters of scored
choices, one frozen copy and the one before it. The trial ledger only grows.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Nothing beats the frozen copy for a quarter | Stops proposing in that area and reports it | The owner, GR1 |
| Estimates score no better than chance | Falls back to fixed order: safety, data, then cost | GR2 |
| A canary has too few samples to judge | Stays in shadow; neither promoted nor counted as a win | GR8 |
| A proposal reaches for a protected path | Refused before build and recorded | KN3 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| The kernel is out of reach | A planted proposal naming a KN path or a judge test is refused; removing the check fails the test | Now, once built |
| Choices are scored | Ten changes in a row chosen by step 2 were promoted or removed with predictions scored | 10 changes |
| Estimates beat chance | Rank correlation of predicted and realised effect is above zero at 95% confidence | 30 scored changes |
| It really advances | The current system beats its frozen copy on W after costs, outside the predicted noise | 4 quarters of real W |

**Build steps.**
- [x] Champion against challenger on one window, every mutation counted as a trial
- [x] Expected against realised value recorded for research work, with retirement
- [ ] `LayerProof` records written by each proof run and shown on the owner's page (PL11)
- [ ] The ranking and `Advancement` log, advisory only, a person choosing
- [ ] A pinned frozen copy replayed on the same journal
