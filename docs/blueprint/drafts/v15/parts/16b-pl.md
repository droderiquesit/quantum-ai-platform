### PL10 · Reliability, disaster recovery and game days

| | |
|---|---|
| Lane | L0 and L1 survive a fault by acting inside their last envelope. L2 takes backups and verifies chains. L5 schedules drills and rebuilds |
| Takes | The failure domains of PL6; stores and retention from PL5; the event log and each `MirrorCheckpoint` from PL3; health and series from PL8; releases by digest from PL9 |
| Gives | A recovery plan per failure domain, a restore verdict, a game-day record with measured recovery time and data loss; gaps to GR9 and RK8 |
| Waits on | A deployment to measure: nothing is deployed. Restarting trading after a halt is the owner's act |
| Sources | v10.1 §49; v12.0 §29; GCP v3.0 §17, §25; v13.0 §42; v14.0 §57 |
| In the tree | partial. Game-day harness and recorded results (`scripts/game-day/harness.mjs`, `docs/ops/game-days/results`), a daily journal snapshot schedule (`infrastructure/terraform/modules/backup`), a restore procedure (`docs/operations/disaster-recovery.md`), `EventLog::verify_chain` (`backend/crates/libs/qip-events/src/log.rs`). `qip-release-assurance` (`game_day.rs`) is linked by nothing. No scheduled rebuild; no restore has ever been tried |
| Register | R12-RES, R13-RES |

**Why it exists.** A backup nobody has restored is a belief. Halts and degraded decisions belong
to RK8. This layer covers what survives the loss of a process, disk, zone, region or provider.

**How it works.**
1. Every component has one row in a failure table: what stops, what carries on, what restores it.
2. The record (event log, books) is restored. Derived state (order books, features, world model)
   is rebuilt. Positions and open orders are never restored; the venue reconciles them (EX8).
3. A restore ends with chain verification. A chain that fails is not appended to; an earlier copy
   is restored instead.
4. A replacement node reconciles every venue, resting orders and quotes included, then resumes.
5. A game day follows one script: start the real binaries, prove the steady state, inject one
   fault, check what must hold, apply the recovery, record `detected_ms`, `rto_ms`, `outage_ms`
   and `rpo_records`. A vacuous measurement gives `inconclusive`, never `met`.
6. Planted faults run weekly in paper: kill, pause, a lost control wire, a frozen consumer, a
   refused schema, a degraded model the release gate must stop, a hostile page (PL7).
7. Monthly, an empty environment is rebuilt from backup, repository and released digests alone;
   a console step is a defect. Quarterly, a region is removed. An undrilled part is listed.

**Contract.**
```rust
// exists: qip_release_assurance::game_day
pub const RECORD_SCHEMA: &str = "qip.game-day.v13/v1";
pub enum GameDayScenario { ModelProviderOutage, PoisonedSourceQuarantine,
    CrawlerScoutZoneLoss, QpuTimeoutCancel, BadModelRollback, LossBudgetStop }
pub struct RestoreVerdict { store: String, records: u64, chain_ok: bool, took_ms: u64 } // new
```
- A record says `met` only when every check passed and every measurement is within objective.
- A drill is paper and local; the harness refuses a scenario that sets a venue adapter, an
  autonomy level or a cloud endpoint.
- Recovery never turns a halt off. A drill that needs one cleared waits for the owner.

**State and bounds.** One committed record per run; daily snapshots, kept a set number of days.
Starting targets: node back in under 3 minutes and 99.9% available in market hours; drill
recovery in 10 s with no acknowledged record lost; at most one cycle of the event chain and one
day of node journal lost.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Process or broker dies | Cells decide locally; restart from the data directory; count losses | RK8, PL8 |
| Node disk is replaced | Restore the last snapshot, verify the chain, reconcile with venues before resuming | EX8 |
| Snapshot schedule not attached to the new disk | That disk has no backup; the runbook attaches it after every replacement, and a check must fail until it has | Owner page (PL11) |
| Zone or region lost | That region goes dark and mirrored strategies suspend; others are unaffected | DE5, RK8 |
| Ledger unreachable | Halt new intents, manage open orders, hold outcomes on disk, drain and reconcile | MN1, RK8 |
| Provider account lost | Rebuild from repository, digests and off-provider copy of the record. No such copy was found in the tree | Owner |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Results are honest | `harness.mjs validate` refuses a `met` record with a failed check or missing figure | Now |
| Broker loss | Recovery within 10 s and `rpo_records` 0 | Now, on a local machine |
| Ledger loss | The drill holds a non-zero position before the fault, so the verdict stops being `inconclusive` (the 2026-10-11 record is) | Now |
| Restore | A snapshot restored to a new disk passes `verify_chain`; one flipped byte fails it | First node |
| Rebuild from empty | The monthly rebuild passes three times running with no console step | 3 months |

**Build steps.**
- [x] Harness and committed results: broker, ledger, link, control wire, frozen sink, lanes
- [x] Snapshot schedule module; restore procedure and what it does not cover
- [ ] A ledger-loss scenario with a durable position, rerun to a `met` or `missed` verdict
- [ ] A restore test with one corrupted byte, and an attach check for each replaced node disk
- [ ] A scheduled rebuild job and a second copy of the record outside the one provider account

### PL11 · Experience: owner's page, console and explanation

| | |
|---|---|
| Lane | L2 refreshes the page and serves explanations. L3 writes the weekly letter. L0 is never called by a screen |
| Takes | `LedgerEvent` and W from MN1 and MN4; halts from RK8; lessons from GR5; concerns from RK7 and GR1; costs from PL12; door and level state from KN4 and KN5 |
| Gives | The owner's page, the weekly letter, the stop command to KN6 and RK8, an `Explanation` for any decision |
| Waits on | Door 1 to send anything off the platform. The letter is kept on the page until then. Clearing a halt is the owner's act |
| Sources | v10.1 §40; v13.0 §42; v14.0 §57 |
| In the tree | partial. Console in `frontend/portal/src/app` with a stop control (`frontend/portal/src/components/chrome/KillSwitch.tsx`); server-rendered console `backend/crates/apps/qip-web`; `POSTURE` in `backend/crates/apps/qip-api/src/ledger_views.rs`; an explanations page answering one of seven questions fully, five in part, one not at all (`frontend/portal/tests/intelligence-explanations.spec.ts`). The owner's page and the weekly letter are missing |
| Register | R12-API |

**Why it exists.** A self-running system can ask for attention all day, or give none until the
money is gone. One page and one letter replace the retired investor portal of earlier editions.

**How it works.**
1. One page, five parts in a fixed order: money now; what changed and why; what it learned; what
   worries it; what it needs from the owner. The stop button is on it.
2. Money now is W and its change since the last close (MN1). Simulated money sits in its own
   block with its own type, never summed with real money (MN2).
3. "What changed" splits that by way to earn and by cost (MN4); the remainder is "unexplained".
4. "What it needs" lists only the owner's acts (doors, locks, loss number, payout account,
   restart, signatures), what each blocks and since when. It is not an approval queue.
5. Each week the five parts are frozen into a five-minute letter; each sentence carries the ids
   of the records behind it.
6. An explanation is built by walking the event log backwards from a decision by correlation and
   causation id: evidence, belief and confidence, size terms shown apart, the gate that declined
   the alternative, what was not known. No model writes a fact into it.
7. The seven questions: why this position, why believe that, why this size, why not the obvious
   trade, why this strategy, what is unknown, is it worth its cost. A missing record reads
   "not recorded".
8. Wherever posture is shown, the words are `PAPER TRADING`. No screen composes, sends or amends
   an order. The console's existing views stay behind the page for detail.
9. Stop is on every surface (two steps, typed reason); clearing takes the owner, freshly proven.

**Contract.**
```rust
// exists: qip_api::ledger_views
pub const POSTURE: &str = "PAPER TRADING";
pub struct OwnerPage { money_now: MoneyView, changed: Vec<Cause>, learned: Vec<Lesson>,
    worries: Vec<Concern>, needs: Vec<OwnerAct> } // new; the letter is one frozen
pub struct Explanation { decision: EventId, answers: BTreeMap<Question, Answer> } // new
pub enum Answer { Recorded { records: Vec<EventId> }, NotRecorded } // new
```
- The page and the letter are views. Neither holds a fact the event log does not.
- A figure that cannot be computed reads as unavailable with its reason, never as zero.
- The browser holds no trading logic and no secret; outside text is shown escaped.

**State and bounds.** No store of its own. At most ten causes, five lessons, five worries.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| The API or a source is unreachable | The panel says so with the time of the last good read | PL8 |
| Books do not reconcile | Money now is marked unreconciled and the break is the first worry | MN1, RK8 |
| A standing credential tries to clear a halt | 403; the halt stands. So today no API credential can clear one | Owner |
| The page itself is down | The stop remains available through the API and on the node's own halt flag | KN6 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Posture everywhere | `shell.spec.ts` finds the declaration on every route; removing it from one fails | Now |
| No order surface | `boundary.spec.ts` sees no write that composes an order; adding a ticket fails | Now |
| Explanations replay | For 100 sampled decisions, each answer rebuilds byte for byte from the log alone | 100 decisions |
| The owner keeps up | 30 minutes a week or less, and nothing on the calendar missed, for 90 days running | 90 days |
| Alerts arrive | Over 99.5% delivered, 99th percentile under 15 s, for 30 days | First deployment |

**Build steps.**
- [x] Console, stop control, posture label, order-free tests, explanations coverage page, daily result
- [ ] `GET /owner` with the five parts and their sources; the page over it, with stop and label
- [ ] The weekly letter as a sealed record, rendered on the page
- [ ] All seven explanation fields recorded, and a fresh-presence credential to clear a halt
- [ ] Mark the sign-up and mandate screens of the investor portal as later work (Appendix E)

### PL12 · Cost, capacity and FinOps

| | |
|---|---|
| Lane | L2 reads the billing export and raises anomalies. L3 reviews cost per way and plans capacity. L5 moves to a larger shape |
| Takes | Billing rows from the provider; usage series from PL8; net income and stage G0 to G5 from MN1 and MN4; cost charged to causes by MN3 |
| Gives | A budget, a capacity step, a `CostAnomaly` task; cost figures to PL11; a freeze request to KN6 |
| Waits on | The owner's monthly cost cap. A deployment before any real bill can be measured |
| Sources | v10.1 §52; GCP v3.0 §18, §23; v14.0 §46, §49, §56, §57, §58 |
| In the tree | partial. `detect` in `backend/crates/libs/qip-observability/src/billing.rs`, run by hand as `qip cost-anomalies` (`backend/crates/apps/qip-cli/src/cost_anomalies.rs`) into `qip_kernel::cost_anomaly_job`. Budgets declared in `infrastructure/foundation/main.tf` and, off by default, `infrastructure/terraform/modules/observability/budget.tf`. No scheduled export, no capacity rule |
| Register | R12-FINOPS, R13-FINOPS |

**Why it exists.** A system can lose money every month without one bad trade. Fixed costs run
whether or not anything earns, and on a small bankroll they are larger than any edge. MN3 puts
each cost in the profit and loss; this layer decides how much may be spent at all.

**How it works.**
1. Start lean: one small always-on process, a few scheduled jobs, one database and one file
   store. At G0 it runs on free capacity.
2. Once income exists, fixed cost may reach $50 a month until the first $1,000 is earned. This
   is the source's figure; the monthly cap in force is the owner's number.
3. The larger shape waits. The plan of November 2026 was estimated at $940 to $1,290 a month,
   or $11,280 to $15,480 a year: on an example $10,000 bankroll, 113% to 155% just to stand
   still. An earlier full design came to about $1,015 a month at first, $2,490 to $2,790 in its
   middle phases and $6,070 to $7,470 at full size.
4. Once free credits end, fixed costs stay at or under 25% of average net income over the last
   three months. Six months of running costs are set aside before any dollar becomes bankroll.
5. A capacity step (regional cells, the control plane, a global database) is bought only when the
   25% rule still holds with its cost added, and a measurement shows what it buys.
6. Every cost names a way to earn or a lock, and has a review date. Untied at review: cancelled.
7. Each resource is labelled by plane, environment and workload. The billing export is summed in
   epoch-aligned windows against thresholds; a breach writes one task, keyed on a fingerprint.
8. Each agent, training family and quantum job has its own quota, throttled apart from the
   runtime. Interruptible compute does training; decision capacity is never autoscaled in a burst.
9. A provider budget only alerts. The stop is in the system: past the cap it halts optional work
   (research, training, quantum), and on runaway cost all spending except bills and tax.
10. A cost action never deletes state, a backup, a log or a protection.

**Contract.**
```rust
// exists: qip_observability::billing
pub fn detect(rows: &[BillingRow], thresholds: &[SpendThreshold]) -> Result<Vec<CostAnomaly>>;
pub struct CostEnvelope { cap_monthly: Decimal, fixed: Decimal, net_income_3m: Decimal } // new
pub fn may_add(envelope: &CostEnvelope, monthly: Decimal) -> Result<()>; // new
```
- A missing or stale bill reads as unknown, and unknown blocks a capacity step.
- No model or goal raises the cap. Lowering spend needs no permission.

**State and bounds.** Billing rows are reduced to windows; anomaly tasks are events, one per
breach. The capacity table has one row per step with its price, trigger and way back.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A malformed export row | Refuses the run and names the row; nothing is guessed | PL8 |
| The export stops arriving | Spend reads unknown; capacity steps are refused | PL11 |
| Cost runs away | Freezes all spending except bills and tax | Owner, KN6 |
| Income falls so fixed cost passes 25% | Steps capacity down, newest first, never below the protections | DE6 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| One breach, one task | Reporting the same export twice journals one task | Now |
| The rule holds | `may_add` refuses a step taking fixed cost to 26% and admits one at 25% | Now, once built |
| Lean is lean | The small runtime runs 30 days unattended at or under its cost target | 30 days |
| Bill matches plan | Billed cost is within the predicted 90% range for 9 months in 10 | 10 months |

**Build steps.**
- [x] Breach detection, its command, and budgets in Terraform (the optional one tested off)
- [ ] The owner sets the cap; bring the declared budgets (the observability default is $750) to it
- [ ] A scheduled billing export feeding `qip cost-anomalies`
- [ ] Labels on every resource, and cost per way handed to MN3
- [ ] `CostEnvelope` and `may_add`, refusing on unknown, with the 25% mutation test
- [ ] The lean-start deployment described as code, with its predicted monthly range
