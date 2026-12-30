### GR6 · Intelligence expansion engine

| | |
|---|---|
| Lane | L3 detects gaps, queues and runs research. L5 adds, replaces or retires a specialist or tool |
| Takes | `GapSignal` from GR1, GR3, CO6, EX and RK refusals; the `CurriculumItem` ranking of GR4; scored records from GR2; cost from MN3 |
| Gives | `ToolSpec` and `BrainSpec` proposals to GR8 and KN3; `KnowledgeDelta` to CO1 and CO2; capability records to GR1; retirements to CO8 and CO10 |
| Waits on | KN3 before anything new does work. A person registers a specialist until a decision record replaces ADR 0199 |
| Sources | v12.0 §23; v14.0 §52 |
| In the tree | partial. `backend/crates/services/qip-expansion` (`ExpansionDesk`, `ResearchQueue`, `MetaIntelligence`), linked by `qip-deepbrain`; `BrainSpec` in `backend/crates/libs/qip-contracts/src/expansion.rs`; `BrainRegistry` in `backend/crates/apps/qip-deepbrain/src/brains.rs`. No sweep drafts a `BrainSpec` or builds a tool, and no specialist is retired for not paying |
| Register | R12-EXPAND |

**Why it exists.** A fixed set of specialists is silently wrong about what it was not built for.
Minting agents whenever puzzled is as bad. So capability grows only against a measured gap.

**How it works.**
1. Detectors turn recorded state into `Observation`s (weak calibration, repeated vetoes, drift,
   residuals, contradictions, uncovered venues). `raise` makes each one gap with a named class;
   one that fits no class is refused, never filed under a default.
2. `ResearchQueue::admit` scores a candidate on eleven measured inputs and refuses one missing
   any. A round starts only what its compute and capital `Budget` covers, and the compute market
   grants a unit only above 50 basis points of expected value per unit cost.
3. The remedy tried first is the cheapest that could close the gap: a lawful data source, a
   tool, a rule, a model (GR5, GR7), and last a new specialist.
4. A missing tool blocks the item. All tools one gap needs form one `CapabilityPack`, built by
   GR8 as its own task and adopted read-only.
5. A campaign runs historical, simulated, shadow and paper, then nine criteria. All nine pass,
   or a null result is recorded so the question is not researched again from nothing.
6. A specialist case names the gap, the baseline, a predicted value range and the retirement
   rule before the specialist exists. Its `BrainSpec` starts in shadow and abstains outside its
   domains. KN3 compares the system with and without it on unseen data before version 1.
7. Each period its worth is `v_i = S(all) - S(all without i)`, `S` being the blend's score
   after costs. Compute follows `v_i`, so being right when others are wrong pays most.
8. Two periods in a row with `v_i` at or below cost retire it; a period counts once it holds 50
   resolved items. Grant and scopes go; lessons stay as a `KnowledgeDelta`.

**Contract.**
```rust
// exists: qip_contracts::expansion::BrainSpec; qip_agents::tools::{ToolSpec, CapabilityPack}
// exists: qip_contracts::knowledge_delta::KnowledgeDelta
pub fn succeed(&mut self, spec: BrainSpec) -> Result<u32>;       // exists: BrainRegistry
pub fn adopt_proposed_tool(&mut self, name: &str, mounted: &str) -> Result<()>; // exists: desk
pub struct SpecialistCase { gap: String, baseline: String,
    value_range: (Decimal, Decimal), poor_periods_to_retire: u8 } // new
```
- A proposal carries no authority, and a pass grants no more than shadow.
- No specialist or tool widens a limit (I8) or reaches a credential (I15).

**State and bounds.** The queue holds 1,024 items and refuses the next; 64 closed items are
kept. The market holds 512 bids and 1,024 tracked items. The registry keeps only the version in
force; a cap of 64 specialists is new.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Research yields nothing for 3 windows | The compute market retires it, and it stays retired | GR4 |
| Fetched text asks for a new tool | It is data; only a measured gap raises a proposal | PL7 |
| A new specialist lowers the blend | KN3 refuses it; the gap stays open with the null recorded | KN3 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| A missing tool is work | `a_gap_whose_tool_is_missing_is_blocked_and_the_tool_becomes_a_build_task_of_its_own` passes, and fails without the block | Now |
| Nothing unproposed is adopted | `a_proposed_tool_is_adopted_read_only_with_its_gap_and_only_when_a_gap_proposed_it` passes | Now |
| A specialist pays | `v_i` minus cost is above zero at 90% confidence | 2 periods of 50 resolved items |

**Build steps.**
- [x] Detectors, the budgeted queue, campaigns, gap-grouped tool proposals
- [x] `BrainSpec` validation, the registry's successor rule, proposals raised only as gaps
- [ ] `SpecialistCase` drafted from a proposal, with a test that no sweep registers it
- [ ] Leave-one-out value per specialist and period, journaled
- [ ] Retirement on two poor periods, and a caller that hands a tool's build task to GR8

### GR7 · Own weights and distillation

| | |
|---|---|
| Lane | L3 trains, distils and measures. L5 adopts a compiled form. L0 and L2 run it, and no lane there calls a rented model for a number |
| Takes | Teacher outputs and scored outcomes (CO6, GR5), `TrainingDataset`, document rights, answer volume and cost from MN3 and PL12 |
| Gives | A `DistilledModel`, rule, table or `ReflexPackage` to VS5 for a `ModelPack`, to cells by PL3; fidelity and cost records to GR1 and KN3 |
| Waits on | KN3, and the two-person signature on a model pack before a cell loads anything |
| Sources | v12.0 §23; v14.0 §52, §53 |
| In the tree | partial. `distil`, `FidelityPolicy` in `backend/crates/services/qip-training/src/distill.rs`, run each learning round by `qip-deepbrain`; `ReflexPackageDraft` in `backend/crates/libs/qip-contracts/src/reflex_package.rs`; `DocumentRights` in `backend/crates/services/qip-frontier-ai/src/corpus.rs`, a crate nothing links. No small open-weight model is run or trained, and no rent-or-own choice is computed |
| Register | R12-MODEL, R12-EXPAND |

**Why it exists.** Rented answers are paid for again and stop when the vendor does.

**How it works.**
1. Answers sit on the cost router's ladder of nine rungs, deterministic code first. This layer
   moves one question class down it when `n x (c_slow - c_fast) > C_build + C_check`, `n` being
   the answers expected in 90 days and every `c` a measured cost.
2. A teacher output is admitted only if `DocumentRights::check` allows training on it. A
   provider whose terms have not been read is refused.
3. A large rented model may teach classification, extraction and text to a small open-weight
   model. It teaches no number that decides: numeric students learn from in-tree teachers and
   scored outcomes (I3).
4. The cheapest form that fits is built: a table where inputs are finite, checked on every row
   with no disagreement; a typed rule or program; then a linear model, a depth-3 tree or small
   weights the system runs itself. A large general model is never trained.
5. A numeric student fits the teacher's outputs and is probed on a later holdout and at the
   corners of its input box. It needs `R^2 >= 0.80`, rank correlation `>= 0.85`, the same
   decision on 95% of rows, a mean gap within the teacher's own error, at most 64 steps and
   64 KiB, and no failing bound input. A text student has its own declared tolerance.
6. A faithful copy of a wrong teacher is wrong, so the student must also be no worse than the
   classical baseline on outcomes (ADR 0006).
7. It ships through KN3 and the signed pack. One answer in 100 is re-asked of the teacher;
   agreement below the bar over 500 samples withdraws it.
8. Own replaces rent only when it matches on the class and costs less per correct answer,
   `k = cost / P(correct)`, with computing and training inside the cost.

**Contract.**
```rust
// exists: qip_training::distill
pub fn distil(teacher: &TrainedTeacher, probe: &TrainingDataset, form: StudentForm,
    decision_threshold: f64) -> Result<Distillation>;
pub fn approved_student(&self, policy: &FidelityPolicy) -> Result<&DistilledModel>; // Distillation
pub enum CompiledForm { Table, Rule, Model } // new
pub struct RentOrOwn { class: String, rented_per_correct: Decimal, own_per_correct: Decimal } // new
```
- No student leaves the pipeline with its fidelity unmeasured.
- A reflex package holds at most 16 rules of 4 conditions and moves an output by at most 500
  basis points. No unsigned form loads in a cell.

**State and bounds.** One record per compiled form: teacher, probe digest, fidelity, cost. At
most 20 new forms enter in a quarter, each a trial in KN3. Superseded forms stay while replayed.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| The probe set holds under 50 rows | No student is approved; the slow rung keeps answering | GR1 |
| Inputs drift outside the probed box | The student abstains and the baseline answers | GR3 |
| The vendor is unreachable or changes its terms | Compiled forms keep answering; new training on it stops | GR1 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Unmeasured cannot exist | `a_distillation_only_exists_with_its_fidelity_already_measured` passes | Now |
| Each bar bites alone | `each_fidelity_bar_alone_refuses_a_student_that_misses_only_it` passes | Now |
| Vendors off | With every rented model off for 72 hours, routine work scores at least 80% of normal, twice, a quarter apart | 2 quarters |
| Cheaper with age | Cost per correct routine answer falls each quarter | 3 quarters |

**Build steps.**
- [x] Distillation with fidelity bars, bound-input probes; reflex drafts signed only by publish
- [ ] Cost and correctness per question class, and `RentOrOwn` computed from them
- [ ] The exhaustively checked table form, then the sampled re-check and withdrawal
- [ ] The rights check linked into the training path; then the vendors-off drill, scored by GR1
