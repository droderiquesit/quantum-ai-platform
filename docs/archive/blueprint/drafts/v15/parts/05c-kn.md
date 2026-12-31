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
