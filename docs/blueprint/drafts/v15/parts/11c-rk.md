### RK3 · Stress and scenarios

| | |
|---|---|
| Lane | L2 reprices the open book every cycle and withholds capital. L3 searches for new and worse worlds. L0 runs no scenario and acts inside the bound it was shipped |
| Takes | Positions and equity from MN1; betas and price history from PE10; the causal graph from CO5 and generated worlds from CO9; days to exit from RK1; a regime flip from RK5 |
| Gives | `StressReport`; the stressed reserve that DE5 withholds; scenario loss limits in the `RiskEnvelope` RK0 enforces; failed worlds to DE3 for hedges, to CO6 and to RK7 |
| Waits on | Nothing for the paper book. Stressing money at a real venue waits on Door 3 |
| Sources | v10.1 §23, §25; v12.0 §14; v14.0 §66 |
| In the tree | partial. Library and tester in `backend/crates/libs/qip-contracts/src/scenario.rs` (`standard_library`, `StressTester`, `causal_scenario`); generated worlds in `backend/crates/services/qip-survival/src/tail.rs` (`survival_worlds`, `composed_scenario`); reserve in `backend/crates/services/qip-survival/src/survival.rs` (`tail_response`); run each cycle by `stress_the_book` in `backend/crates/runtime/qip-kernel/src/platform.rs`. No reverse stress. `ScenarioLimit` in `backend/crates/libs/qip-contracts/src/risk_envelope.rs` is enforced by nothing |
| Register | R12-RISK |

**Why it exists.** A tail figure from RK2 comes from the returns the book has seen. The loss that
ends a book is often one it has not seen: a gap, a venue that stops answering, a model that was
wrong about which legs offset. Without this layer the first test of that world is the world.

**How it works.**
1. A scenario is named factor shocks, a stressed correlation, a liquidity multiplier of at least
   1 and stated provenance. A position moves by `notional x beta x shock` (sign inverted for
   rates and credit) and pays `gross x base cost x multiplier` to leave.
2. The library holds 8 entries, historical and invented. Built beside it: two entries joined, a
   shock walked through the causal graph from each driver at both signs, and a sequence signing
   every library factor against the book, bounded by the largest library move.
3. Worlds off the book need no beta: counterparty failure (20% of custodied gross), model
   failure (worst excursion, 50% where history is short), liquidity freeze, venue outage, gap,
   correlation inversion, poisoned marks, multi-market shock, contagion and regime flip.
4. Reverse stress asks what move reaches a halt. With book sensitivities `w`, factor covariance
   `S` and loss to halt `L`, the most plausible move is `m* = -L S w / (w' S w)`, at
   `L / sqrt(w' S w)` standard deviations. Liquidity is solved by bisection on the multiplier.
5. A result becomes a limit twice. The worst loss fraction `f` above a tolerance of 0.20
   withholds `(f - 0.20) x equity` before any opportunity is funded. Each `ScenarioLimit` caps
   the loss of one named world, checked by RK0 on the book after the trade.
6. A loss that is not a number refuses the construction; what nothing measures is named. Library and book worlds run every cycle, before DECIDE; L3 searches daily for a worse one.
   Each quarter a worst real day outside the tested set adds a scenario through KN3, which may
   add or harshen and never soften by itself.

**Contract.**
```rust
// exists: qip_contracts::scenario, and ScenarioLimit in qip_contracts::risk_envelope
pub struct Scenario { pub name: String, pub description: String, pub shocks: Vec<FactorShock>,
    pub stressed_correlation: Option<f64>, pub liquidity_multiplier: f64, pub historical: bool }
pub struct ScenarioLimit { pub scenario: String, pub max_loss: Decimal }
pub struct ReverseStress { pub loss_to_halt: Decimal, pub move_by_factor: BTreeMap<String, f64>,
    pub distance_sigma: f64, pub unsized_factors: Vec<String> } // new
```
- The reserve only removes capital. No scenario result raises a budget (I8).
- A generated world replays from the log. A limit naming a world nobody computed refuses.

**State and bounds.** One report held, history on the log; causal walks stop at 4 mechanisms.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A position has no beta, or no rates or credit beta exists | Names both as unmodelled; the off-book worlds still charge the position | RK4 |
| The stage did not run | New risk stops until a report exists for the current book | RK8 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| A failed world withholds | A paper book losing more than 20% in one world has `(f - 0.20) x equity` less to deploy; removing the reserve fails the test | Now |
| A scenario limit fires | A trade that takes a named world past `max_loss` is refused under that name | Now |
| Reverse stress is right | Applying `m*` through `StressTester` gives a loss within 1% of `L` on a linear book | Now |
| Unmodelled is not safe | A book with no beta reports every position unmodelled and a non-zero model-failure loss | Now |
| Days were covered | Each quarter's worst real day was no worse than the worst tested world | 4 quarters |

**Build steps.**
- [x] Library, composed, adversarial, causal and generated worlds each cycle, with the reserve
- [ ] Authorise the joint generated world from a root; no root does, so it is reported only
- [ ] Factor betas for rates, credit and volatility, and stress at current marks, not at cost
- [ ] Enforce `ScenarioLimit` in the RK0 gate
- [ ] `ReverseStress` for market, liquidity and gap moves; then the quarterly coverage check

### RK4 · Model and data risk

| | |
|---|---|
| Lane | L2 applies the contraction at each construction. L3 measures drift and calibration and runs the challenger. L0 only honours model and data health requirements it was shipped |
| Takes | `ModelPack` from VS5; resolved claims from CO6; `ModelDisagreement` from CO3 and CO8; drift from GR3; quality and poisoning findings from PE5; belief age from GR1 |
| Gives | A size multiplier in (0, 1] to DE2 and DE5; eligibility refusals to VS6; demotions to VS4; health requirements in the `RiskEnvelope` to RK0; withdrawn theses to CO3; findings to RK7 |
| Waits on | Nothing. A contraction acts first and is judged after |
| Sources | v12.0 §14; v13.0 §35, §37; v14.0 §66 |
| In the tree | partial. `ModelRegistry` and `ModelCard` in `backend/crates/libs/qip-ai/src/registry.rs`; `ConfidenceSignals` in `backend/crates/services/qip-survival/src/confidence.rs`; poisoning by `evidence_poisoning` in `backend/crates/runtime/qip-kernel/src/evidence_intake.rs`. `ModelRiskRegister` in `backend/crates/libs/qip-compliance/src/model_risk.rs` has no production caller, and no cell reads `HealthRequirement` (`backend/crates/libs/qip-contracts/src/risk_envelope.rs`). No inventory spans every model; calibration is pooled |
| Register | R12-MODEL, R12-RISK |

**Why it exists.** A model fails quietly. Its output still arrives, on time and in range, after
the world it learned has gone. Sizing that trusts yesterday's score bets most on the model that
has just stopped working.

**How it works.**
1. Every model that can move a size has one inventory row: reference, owner layer, purpose,
   class, artifact digest, last score and sample count, review date, known limits. No row, no
   decision.
2. A card decides only if it is in production, not retired, passed an evaluation still inside
   its validity window, has drift under its threshold, and is used in a regime and input range
   it was measured in.
3. Drift is the population stability index of each input; the worst feature is the model's.
4. Calibration is the Brier score over resolved claims: a multiplier of 1 to 0.20, 0.75 to
   0.25, 0.50 to 0.30 and 0.25 beyond. Dissent in the panel, drift over its own error floor, a
   never-graded regime and a weak component have their own tables. Each trigger takes its
   weakest reading, and the triggers multiply.
5. Overfitting is charged at admission by a deflated Sharpe over the lifetime count of trials
   (KN3). Decay is rechecked live; a refused model demotes the strategy it drives.
6. A challenger runs beside the champion on the same inputs in shadow. It takes over only when
   its score difference has a predicted range above zero after the trial count is charged.
7. Data is a model input with its own health: age and completeness. A poisoned source is
   quarantined, claims resting on it are withdrawn, and queued theses go with them.

**Contract.**
```rust
// exists: qip_survival::confidence
pub fn calibration_multiplier(brier: f64) -> Result<Decimal>; // no table entry above one
// exists: qip_contracts::risk_envelope
pub enum HealthSubject { Model, Data }
pub struct ModelRiskRow { pub reference: String, pub owner_layer: String, pub purpose: String,
    pub brier: Option<f64>, pub resolved: u64, pub review_due: Timestamp } // new
```
- Factors in (0, 1] multiply to (0, 1]; recovery only removes a contraction (I8).
- A malformed score is an error, never a multiplier of 1.
- A model's output never sets a size or limit by itself (I3).
- Under 200 resolved claims a model is advisory and stays in shadow.

**State and bounds.** At most 4,096 cards, never evicted; 256 readings per confidence signal.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Evaluation expired or missing | The card is refused and its strategy demoted. A model with no resolved claim stays in shadow | VS4, GR5 |
| A poisoned or stale feed | Quarantines, withdraws theses; the health requirement stops the cell using it | PE5 |
| All models degrade together | Factors compound and size falls toward the floors; new risk follows the envelope | RK5, RK8 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Contraction only | Every table entry is at most 1; setting one to 1.25 fails `every_schedule_is_contraction_only` | Now |
| Refused means unused | A drifted or expired card is refused and its strategy demoted | Now |
| A planted fault is caught | A model with inverted outputs is contracted on the replay where it was planted | 200 resolved claims |
| Calibration predicts loss | Decisions taken under a contraction scored worse at full size than the rest, at 95% confidence | 500 decisions |

**Build steps.**
- [x] Model registry with eligibility, drift recording and demotion through the factory review
- [x] Confidence contractions applied to released capital; poisoning quarantine
- [ ] One inventory over every model; the kernel files and admits through `ModelRiskRegister`
- [ ] Calibration per model and regime, not one pooled score
- [ ] The planted-fault drill, run under RK7
