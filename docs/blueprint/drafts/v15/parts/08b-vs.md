### VS4 · Strategy lifecycle and the proof ladder

| | |
|---|---|
| Lane | L3 builds and judges evidence. L2 reviews live results each cycle. L5 retires and replaces. L0 applies the retirement rules it was sent |
| Takes | A compiled strategy from VS3, packs from VS5, the trial count from KN3, fills from EX8, attribution from MN4, scores from CO6 |
| Gives | The rung, the predicted range and the kill rules to VS5, DE5 and DE6. Retirements to EX9. Failures to GR5 |
| Waits on | Door 3 for any rung that holds real money. Until then `Pilot` and `Scaled` are rehearsed on the simulator only |
| Sources | v10.1 §19, §20; v14.0 §48 |
| In the tree | partial. `backend/crates/services/qip-lifecycle/src` (`gates::HoldoutGate`, `ledger::LifecycleLedger`, `trials::TrialBook`, `demotion::DemotionMonitor`), driven from `backend/crates/runtime/qip-kernel/src/central/factory.rs` (`StrategyFactory`). Market-price score at shadow and a one-look holdout: missing |
| Register | R12-MODEL, R12-GOV |

**Why it exists.** The best of 500 edgeless strategies on a year of data shows a Sharpe near 3.

**How it works.**
1. The stages are `qip_contracts::gate::GateStage`. `next` moves one rung. One failed check
   fails a gate: no score lets a good backtest outweigh a leak.

| Rung | What it takes to enter. All checks must hold |
|---|---|
| `Candidate` | Reason, other side and kill rule written (VS3) |
| `Holdout` | Point-in-time series from recorded bars, at least 250 observations, a walk-forward pass, at least 3 purged folds with an embargo, at least 30% of in-sample performance kept, no feature leak, deflated Sharpe probability at least 0.95 |
| `Paper` | Simulated on live data: at least 100 fills with every cost, mean cost within 25% of the assumption, at most 10% of orders unfillable, size within capacity |
| `Shadow` | Entered from `Paper`. No order leaves. It now collects the evidence `Pilot` asks for |
| `Pilot` | At least 200 decisions over 60 days, 98% direction agreement with research, better than the market's price after costs, two named people, two or more kill conditions, a capital envelope that expires within 30 days |
| `Scaled` | 90 days of pilot, at least 100 real fills at the cost shadow predicted, the lower end of the proven edge above zero, size at most half of capacity, a second and separate dual approval |
| `Retired` | Final. The idea returns only as a new candidate with new evidence |

2. The runner counts trials, never the researcher. `TrialBook` charges each run to its family
   in a hash chain, 500 a quarter. The deflated Sharpe ratio uses the lifetime count.
3. Minimum track record, with `SR` per period and `SR0` the best that luck gives:
   `n = 1 + (1 - g3 x SR + (g4 - 1)/4 x SR^2) x (z / (SR - SR0))^2`. At `z = 1.645` an annual
   Sharpe of 1 on normal daily returns needs about 680 days, even with one trial. Before `n`
   the report says "not yet shown".
4. Held-out data is read once for each family. Results are compared with random same-day,
   same-sector picks and with holding the market, by a test that stays valid however often read.
5. Admission records a 95% predicted range around the holdout Sharpe, never widened.
6. Demotion needs no approver. It fires on live Sharpe under 30% of baseline or outside the
   band, volatility doubled or halved (each after 20 observations), a kill condition (loss,
   drawdown, losing days, cost overrun), a model failing review or an expired envelope. Still
   decaying 90 days after leaving capital means retired. Bankroll-wide stops belong to RK8.

**Contract.**
```rust
// exists: qip_contracts::gate, qip_lifecycle::{ledger, trials, demotion}
pub enum GateStage { Candidate, Holdout, Paper, Shadow, Pilot, Scaled, Retired }
pub fn advance(from: GateStage, approval: Option<Approval>, at: Timestamp) -> Result<AuthorisedPromotion>;
pub const fn demote_to(&self, from: GateStage) -> GateStage;      // on DemotionTrigger
// new
pub fn minimum_track_record(d: &DeflatedSharpe, z: f64) -> Result<usize>; // refuses SR <= SR0
```
- No call site can build a promotion that skips a rung or lacks its approval (two names).

**State and bounds.** At most 4,096 live strategies. One verified trial journal for each family.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| The trial journal does not verify | The process does not start; it never restarts the count at zero | KN3 |
| The trial count is unknown, or one person signs twice | Refuses; an unknown count is not zero | KN3, KN7 |
| A strategy is retired while it holds positions | Schedules an unwind; today nothing in the tree moves them | EX9 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| No skipped rung or anonymous promotion | Refused; removing the check fails its test | Now |
| Noise does not pass | 1,000 strategies with no edge produce at most 50 holdout passes | Now, on generated data |
| Automatic demotion | A drill decays a strategy's edge and it returns to `Shadow` with no human action | Now, on the simulator |

**Build steps.**
- [x] Seven stages, five gates, durable trial book, holdout band, automatic demotion and retirement
- [ ] `minimum_track_record`, printed beside every Sharpe ratio the console serves
- [ ] One-look holdout ledger for each family; `qip-numerics` `WalkForward` as a `Holdout` check
- [ ] Market-price and random-pick scores as `Pilot` checks; unwind on retirement (EX9)
- [ ] Decay from `Scaled` to `Shadow`, not `Pilot`; pilot ceiling of 1% a position, 10% in total

### VS5 · Model and strategy foundry

| | |
|---|---|
| Lane | L3 builds and packages. L5 decides what is rebuilt, replaced or retired. L0 only loads a pack it can verify |
| Takes | Datasets from PE4 and PE10, fitted models from GR5, students from GR7, `StrategySpec` from VS3, rung and predicted range from VS4 |
| Gives | `ModelPack` and `StrategyPack` to EX1, EX2, VS6 and KN3, each announced through PL3 by a `ControlPackAnnouncement`. Model cards to RK4. `ActivationRecord` to the event log |
| Waits on | Nothing to build a pack. Publishing one needs two named people and the signing key, which no running process holds |
| Sources | v10.1 §20; v12.0 §10; v13.0 §37; v14.0 §52 |
| In the tree | partial. `backend/crates/libs/qip-contracts/src/policy.rs` (`ModelPack`, `PackProvenance`), `backend/crates/libs/qip-contracts/src/model_activation.rs` (`ActivationRecord`), `backend/crates/libs/qip-contracts/src/strategy_pack.rs`, `backend/crates/libs/qip-ai/src/registry.rs` (`ModelCard`), `backend/crates/apps/qip-cli/src/model_pack.rs`. Nothing writes an `ActivationRecord` yet. `StrategyPack` is defined, unsigned and used by nothing. Rebuild-and-compare: missing |
| Register | R12-MODEL, R13-MODEL, R12-CONTRACT |

**Why it exists.** A model that cannot be traced cannot be explained or withdrawn. Here a pack's
signature was once checked only for being non-empty, so any string loaded.

**How it works.**
1. A campaign builds a dataset from point-in-time records and writes a manifest: rows, time
   range, feature definitions, labels, their horizon and the random seed. Features knowable
   after a row's instant are refused.
2. The classical baseline is fitted and calibrated first. A larger model, or a quantum variant
   (DE4), is kept only if it beats the baseline out of time and across regimes.
3. Five tests run on the exact bytes to be promoted: replay, calibration, classical baseline,
   risk envelope, adversarial. A self-fitted model then wins 3 shadow rounds on new data.
4. A distilled student is attacked separately and must match its teacher: rank correlation at
   least 0.85, decision agreement 0.95, at most 64 cost steps and 64 KiB, no failure on probes.
5. The registry holds one card for each version: class, stage, purpose, owner, features,
   datasets, drift threshold, evaluation expiry, artifact digest and rollback parent. Only
   `Production` allows a decision. A failed re-evaluation retires it and records why.
6. The pack signs its digest, features, calibration, allowed universes, time budget, expiry,
   rollback parent, two publishers, inline model, source commit and data manifest digest. A
   cloud-held key signs; the builder only prints the bytes to sign.
7. A `StrategyPack` lists, for each strategy, its plan digest, hypotheses, universes,
   dependencies, capacity, performance envelope and retirement rules. The design adds its
   reason, other side, trial count and predicted range, and signs it the same way. A cell cut
   off from the centre can then retire a strategy by itself.
8. The builder runs each build twice from the manifest and commit. Different digests mean no
   pack. A cell verifies, records activation, and rolls back to the parent on refusal or drift.

**Contract.**
```rust
// exists: qip_contracts::{policy, model_activation, strategy_pack}
pub fn verify(&self, verifier: &dyn ArtefactVerifier, now: Timestamp) -> Result<()>; // ModelPack
pub fn admit(model: &str, pack: &ModelPack, activation_epoch: u64, activated_at: Timestamp,
             verifier: &dyn ArtefactVerifier) -> Result<ActivationRecord>;
pub type StrategyPack = Validated<StrategyPackFields>;
// new
pub struct BuildManifest { pub source_commit: String, pub data_manifest: String, pub seed: u64 }
pub fn reproduce(manifest: &BuildManifest, claimed_digest: &str) -> Result<()>;
```
- A pack is unsigned until two people publish it, and an expired pack does not load.
- No provenance, no activation record. An abbreviated commit or digest is refused.

**State and bounds.** At most 4,096 model cards with 16 alias moves each. A cell holds the
released pack and its rollback parent. Manifests and activations stay in the log.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| The signature, expiry or publisher check fails | The pack is not loaded; the cell keeps what it may still use, or runs no model | EX1, RK4 |
| A model drifts past its threshold or its evaluation expires | It may not drive a decision; strategies using it drop to `Shadow` | VS4, RK4 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Tamper | Changing any signed field after signing makes `verify` fail | Now |
| Reproduce | Ten rebuilds from one manifest give one digest | When `reproduce` exists |
| Lineage walk | From any activation record a reader reaches the commit, manifest and approval | When a cell writes records |

**Build steps.**
- [x] Signed `ModelPack` with provenance, two-person publish command, activation record type
- [x] Model cards, five promotion tests, shadow rounds, distilled-student bars
- [ ] One `ModelPack` name: rename the kernel's lineage record and any other type that shares it
- [ ] Cell writes an `ActivationRecord` on load; `reproduce` runs before the signing step
- [ ] `StrategyPack` signature class, producer in the foundry, consumer in the cell

### VS6 · Model portfolio, gateway and cost router

| | |
|---|---|
| Lane | L2 and L3 route and call. L4 solvers are a rung that never blocks. L0 calls nothing remote: it runs released models inline |
| Takes | A decision with its value at stake, latency budget, required confidence and determinism. Model cards from VS5, trust from GR2 |
| Gives | A routing with its recorded reason and charge, to CO8 and RK0. Validated text to PE7 and CO7. Spend to MN3 and PL12 |
| Waits on | Nothing to route. Paying a provider waits on Door 4; until then the owner funds the capped account |
| Sources | v12.0 §10; v13.0 §37; v14.0 §52, §65 |
| In the tree | partial. `backend/crates/services/qip-cost-router` (`Router::select`, `Router::determine`, `ReputationBook`, `SpendBook`), used by the kernel. `backend/crates/services/qip-frontier-ai/src/gateway.rs` (`ModelGateway`, `GatewayCall::try_new`) is built, not wired |
| Register | R12-MODEL, R13-MODEL, R12-FINOPS |

**Why it exists.** It prices thought against what it can earn, and keeps models off risk checks.

**How it works.**
1. The ladder has nine rungs, cheapest first: deterministic code, statistical model, tiny model,
   specialist model, agent, agent panel, large model, simulation, solver.
2. A request states its value at stake, latency budget, required confidence and determinism.
   `Required` returns `DeterministicRouting`, a type with no field that can name a model. Only
   that routing can mint the gate a hard-limit evaluation demands.
3. Otherwise the router climbs from the bottom and takes the first rung that is affordable
   (cost at most 5% of value at stake), fast enough and strong enough, in that order.
4. Escalation climbs one rung when the answer's confidence, shrunk toward one half for a small
   record, misses the bar. It carries a top rung and a money ceiling. Past either, it refuses.
5. A model fills a rung on its record in the same asset class, region, regimes and horizon.
6. Models are admitted by role: a domain evaluation, calibration, prompt-injection and leakage
   tests, cost, latency, data terms, pinned version, owner, expiry and rollback.
7. The gateway is the only way out. It takes the cheapest admitted, healthy offer inside the
   latency ceiling, and fails over to the next. An agent or strategy without a spend cap is
   refused. The interface is the same whoever serves the call.
8. Output is validated against a schema. A numeric value in it is rejected, fetched text is
   passed as untrusted data, and no model holds a credential or a send tool.
9. Every choice records its reason, conditions, tokens, latency and cost. A rung whose measured
   value per correct call falls below its cost is retired.

**Contract.**
```rust
// exists: qip_cost_router
pub fn select(&self, context: &DecisionContext) -> Result<Routing>;
pub fn determine(&self, subject: impl Into<String>, conditions: Conditions)
    -> Result<DeterministicRouting>;
pub enum Routing { Deterministic(DeterministicRouting), Judged(JudgedRouting) }
// exists: qip_frontier_ai::gateway
pub fn dispatch(&mut self, call: &GatewayCall, now: Timestamp) -> Result<GatewayResponse>;
// new: the gateway accepts a judged routing and nothing else, and bills what ran
pub fn from_judged(routing: &JudgedRouting, role: ModelRole, caps: &SpendCaps) -> Result<GatewayCall>;
pub struct Billed { pub tokens: u32, pub latency: Duration, pub cost: Decimal }
```
- A pre-trade check never reaches a model (I2). No model output sets size or payment (I3).

**State and bounds.** One reputation and one spend book, keyed by fixed rungs and conditions.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Every admitted provider is down or too slow | Refuses the call; the decision waits or takes its deterministic default | GR9, PL8 |
| A spend cap is reached | Refuses further calls; hard limits and halts are unaffected | MN3, PL12 |
| A model returns a number or breaks its schema | Rejects the whole answer and records a failure against the model | GR2, RK4 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| No model on deterministic work | A `Required` request in every regime and horizon names no model; a test that tries fails to compile or is refused | Now |
| Frugality | A cheaper rung would not have met the bar on a replay of routed decisions | 200 resolved decisions |
| The ladder is earned | Each rung's measured hit rate replaces its assumed one and still rises with cost | 100 resolved calls per rung |

**Build steps.**
- [x] Ladder, determinism split, escalation limits, reputation and spend books
- [x] Gateway with admission, failover, spend caps and refusal of deterministic work, in tests
- [ ] One `Determinism` type: the gateway takes the router's routing and carries every call
- [ ] Bill measured tokens and latency in place of the fixed figure for each rung
- [ ] Replace the assumed resolving power with each rung's scored record
