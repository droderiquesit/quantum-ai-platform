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

