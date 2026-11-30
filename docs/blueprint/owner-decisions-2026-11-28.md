# Owner decisions, 2026-11-28

The owner wrote on 2026-11-28, answering a question about why no register
row had closed since 2026-11-23: "Just make the decisions for me to complete
this". The orchestrator made the decisions below under that instruction.
Each one answers a question that an earlier record left open for the
owner. Each is provisional. Any of them can be replaced by a later owner
ruling, through an ADR where the decision says it needs one.

## What this instruction does not cover

The instruction does not lift any of these, and nothing below relies on
lifting one:

- **No live-order path.** The platform submits no live order. All three
  paper-trading layers stay as they are: the Terraform refusal in
  `infrastructure/terraform/variables.tf`, `AutonomyLevel::deployable` at
  the composition roots, and the paper-only `Cell` type with the
  `Determinism::Required` arm.
- **No weakening of what exists.** No test, guard, scanner or existing
  limit value is weakened.
- **No new dependency without an ADR** (ADR 0109).
- **Decision 39 stands.** Billing stays paused and nothing is deployed. No
  agent dispatches `infra.yml` or `deploy.yml`. A decision to deploy or
  to spend is a separate instruction, and this one does not give it.

## Decisions

### 1. R12-WORLD-1181: which views can contradict, and what a contradiction does

- **Decision.** A contradiction is counted only between two members that
  claim the same kind of state:
  - two members reading the present; or
  - two members of the same scenario.

  When a scenario or counterfactual member (`stress-world`,
  `alternate-future`) opposes a member reading the present, the
  disagreement is recorded as dispersion, in the spread the review already
  journals. It is not recorded as a contradiction.
- **Why.** `alternate-future` is built as `1 - stress`. Its opposition to
  any present-state view therefore comes from how it is built, not from
  evidence. Counting it made every one of the 2,320 instrument
  arbitrations on the demonstration tape a contradiction, so the detector
  measured nothing.
- **Decision.** On a contradiction past `CONTRADICTION_MARGIN`, REASON
  abstains. Any thesis on the contradicted instrument is withheld for that
  pass, at any confidence. The information request naming the two views is
  still journaled. This replaces the round-85 cap, which admitted the
  thesis at confidence 0.5 and still approved it.
- **Why.** The row asks the platform to "decide to abstain". A thesis held
  to even odds and then approved has not abstained. Withholding is the
  more restrictive of the two.
- **Said out loud.** Under this rule, fewer theses are withheld than if
  scenario members counted. Counting them would have withheld every thesis
  on the tape.
- **How the margin is measured.** `CONTRADICTION_MARGIN` is measured on
  the feed a deployed fast brain reads, `Feed::synthetic`, and the
  distribution of view gaps is recorded. If that feed produces no
  contradiction between two present-state members, the record says so in
  those words.

### 2. R12-WORLD-3036: the blind-spot discount, the uncertainty reading and the boundary

- **Decision.** Evidence from a component in a blind-spot cell carries
  half the weight grading would give it: `0.5 × min(UNGRADED_WEIGHT,
  SelfModel::factor)`. A blind-spot cell is a (component, sector) cell with
  no graded resolved thesis.
- **Why.** The two ends are both ruled out:
  - Weight 0 starved the shipped review (`qip-fastbrain` `tests/tape.rs`).
  - The earlier cap, equal to the weight the origin already carries,
    changed no weight in any configuration.

  Half is the one discount that keeps the evidence and still says it is
  less known. It only ever lowers a weight, and it never touches sizing.
- **Decision.** The self-model reports an explicit uncertainty reading
  for each component:
  - the number of resolved theses behind its grade;
  - the share of the grade that comes from the prior,
    `PSEUDO_COUNTS / (PSEUDO_COUNTS + n)`;
  - whether `n` is below `MINIMUM_SAMPLE`.
- **Why.** The shrinkage is already applied, so this introduces no new
  figure. It makes the shrinkage readable instead of implicit.
- **Decision.** The capability boundary is drawn per instrument, not per
  asset class. The boundary is the set of instruments the feed serves with
  fresh bars, and REASON refuses a thesis on an instrument outside it.
- **Why.** The committed universe holds one asset class. A class boundary
  therefore fires only when the whole feed has stopped. An instrument
  boundary fires when one instrument's bars stop. It is the more
  restrictive of the two.

### 3. R12-WORLD-6015: a byte ceiling on the fast brain's in-memory log

- **Decision.** On memory storage, the fast brain's in-memory event log is
  bounded at one quarter of the committed container memory. For the 2 GiB
  in `infrastructure/terraform/catalogue.tf` that is 512 MiB. At the
  ceiling:
  - the oldest sealed records are released from memory as a whole range;
  - a checkpoint record carrying the released range's last hash and its
    record count is appended;
  - the chain still verifies from that checkpoint forward.

  Before the ceiling is applied, the bytes each cycle writes are measured,
  and duplicated payload is removed first.
- **Why.** This is the only option that needs no billed resource. A
  durable log would need storage outside the container, and Decision 39
  keeps spending the owner's. A Cloud Run container's own disk is memory,
  so a file log would exhaust the same 2 GiB.
- **Said out loud.** On memory storage, the fast brain's log no longer
  replays from genesis. It replays from the most recent checkpoint. That
  log never survived a restart anyway. No durable record changes: the deep
  brain's committed storage target is also `memory`.
- **ADR required.** The change to `replay_journal` is recorded in a
  Proposed ADR before it lands.

- **Note, 2026-11-30 (decision 9's build session).** Bounding the log
  alone did not keep the committed fast brain under its container. With
  the 512 MiB ceiling installed, resident memory still grew by about
  185 KB a cycle, in the organisation's audit trail and the federation's
  forecasts. Both are now bounded; see measurement 5 under decision 9.

### 4. R12-MODEL-4021: whether a model trained on synthetic data may inform paper decisions

- **Decision.** Yes, on paper and with a label:
  - The model card records training provenance `synthetic`.
  - Every proposal such a model shapes carries that provenance in its
    journaled detail, so the desk can always tell.
- **Decision.** The deep brain's synthetic arm states a signal strength.
  It is the smallest value at which a fit clears the existing skill bar,
  measured in the 400-cycle probe and recorded with the measurement. The
  skill bar is unchanged, and so is every promotion test, the adversarial
  attack and `PromotionClearance`.
- **Why.** The platform is paper-only, so a model that informs a paper
  decision moves no capital. Keeping synthetic-trained models out entirely
  would leave the promotion path unreachable on committed configuration.
  Every safeguard on that path would then be a control that cannot fire.
  The label keeps the result attributable, which is the platform's purpose.
- **Not covered.** A synthetic-trained model never informs anything
  outside paper trading. No such path exists, and this decision creates
  none.

### 5. R12-EXPAND-6033: whether a counterfactual twin score is an episode

- **Decision.** A counterfactual twin score is not a `SyntheticEpisode`.
  It scores a real decision against an alternative, and it is already
  journaled in `CounterfactualJournal` and replays from there.
  `SyntheticEpisode` covers generated worlds:
  - scenario generation;
  - agent simulations, including the capacity probe's seeded
    `MarketSimulator::synthetic` run;
  - Monte Carlo tail worlds drawn beyond history.

  This is a reading of ADR 0149 decision 18, not an amendment to it.
- **Why.** A second record of the same score would be a second source of
  truth for a fact the journal already holds.
- **What remains code.** Two pieces of work are left:
  - journal `MonteCarlo` episodes with their seeds, from the tail worlds
    and the capacity probe;
  - add a test that fails when the Conditional arm's push is deleted.

### 6. R12-MODEL-4025: the shortfall measure for the counterfactual hold

- **Decision.** The provisional hold figure stands: hold a model when the
  mean counterfactual shortfall exceeds 0 bps over at least 100 scored
  fills (owner-decisions-2026-10-31). The shortfall of one scored fill is
  the alternative's outcome minus the realised outcome, per unit of the
  fill's notional, in basis points. It is computed from the prices the
  score already carries.
- **Not covered.** If the score carries no prices, the measure is not
  invented from counts. The record says the score needs prices.
- **The hold only restricts.** It holds or rolls back a model. It never
  promotes or reinstates one.

### 7. R12-MODEL-6074: the tolerance for a candidate miscalibrated under stress or regime shift

ADR 0392, which is accepted, leaves this calibration tolerance to the owner.
It is judged only once the owner gives one. The owner gave it on 2026-11-28
through the delegation quoted at the top of this file, and this decision
supplies it. It does not amend ADR 0392.

- **Decision: the tolerance.** A regression candidate is miscalibrated in a
  regime when its empirical coverage of the `CONFORMAL_ALPHA` interval on
  that regime's holdout rows falls below the nominal `1 - CONFORMAL_ALPHA`
  by more than `1.645 x sqrt(alpha x (1 - alpha) / n)`, where `n` is the
  number of those rows. The figure 1.645 is the one-sided 95% binomial
  sampling tolerance. Coverage is measured on rows later than the ones the
  interval was calibrated on, because coverage on the calibration rows
  always passes.
- **Decision: the row floor.** It is 25 rows: the smallest `n` at which
  that tolerance is below the nominal miss rate `alpha` (0.1) itself.
  - **At entry**, a candidate with fewer than 25 rows in the regime it
    claims is refused.
  - **In a shadow round**, a stressed or shifted round with fewer than 25
    rows is lost, not scored. A round cannot be won on rows too few to
    measure.
- **Decision: what counts as a regime shift.** A shift is any holdout
  regime that differs from the regime the candidate's training window was
  judged in, not only a regime labelled stressed. Shifted rows face the
  same tolerance and the same floor as stressed ones.
- **Why.** Each figure follows from the sampling arithmetic and from
  `CONFORMAL_ALPHA`, which the platform already states. Each one only
  refuses or loses a candidate. None of them lowers the skill bar or any
  existing promotion test.

### 8. R12-TICK-2074: a publication delay on the synthetic feed, and the probe's time scale

- **Decision: the publication delay.** The synthetic feed stamps every
  tick and bar with a publication delay of one fast-brain cadence:
  `capture_time = at + DEFAULT_CYCLE_INTERVAL`, which is 100 ms,
  `qip-fastbrain` `config.rs`. This is synthetic data, labelled synthetic.
- **Why.** A delay of zero makes the delayed-feed condition vacuous on the
  feed a deployed node reads. One cadence is the smallest delay that a
  running node can observe: the value lands one cycle after it was true.
- **Decision: the capacity probe's time scale.** The probe's step is the
  lower edge of the latency band calibrated from `run_cycle`'s measured
  samples, with a floor of 1 microsecond and at most 32 steps. Per-step
  volatility is rescaled from the daily estimate by the square root of the
  step's share of a trading day. A series with no bars is read as daily.
- **Why.** Each arrival must cross a step, or a measured latency moves
  nothing. The square-root rescaling keeps per-step volatility consistent
  with the daily figure it comes from. This is simulation arithmetic, not
  a risk limit or a sizing figure.

### 9. The default synthetic feed carries a stated signal, so the default cycle can act

- **What blocked it.** A 900-cycle probe counted 0 proposals, 0 fills and
  0 scored sources (recorded on R12-DATA-2025). It ran on:
  - the committed universe, `data/datasets/universe.json`;
  - `PlatformConfig::default`, with the shipped limits;
  - the synthetic feed.

  REASON rejected every thesis, at confidence 0.12 to 0.31 against the 0.5
  it requires. So on committed configuration, every row whose clause needs
  an open position, a fill, a scored fill or a stressed book is vacuous.
  Two independent readers refuted R12-EXPAND-6033 on exactly that ground on
  2026-11-28.
- **Decision.** The action bar of 0.5 stays as it is, and so does every
  limit. Instead, the synthetic market feed states a signal strength: a
  persistent per-instrument return component, such as a drift or an
  autocorrelated term. Its value is the smallest at which the default cycle
  forms at least one thesis above the existing bar, and the paper desk
  opens at least one position within the first 1,000 cycles. That holds on
  the committed universe, with the shipped limits, at the committed cadence
  and seed. The strength is measured and recorded with the measurement, and
  the feed stays labelled synthetic.
- **Why.** The feed is synthetic, so its signal is a parameter of a
  demonstration, like the material-news rate decided on 2026-11-24. A feed
  with no learnable signal leaves every control downstream of a position
  unable to fire. Lowering the bar instead would make the platform act on
  weaker evidence everywhere, real data included. Raising the signal of a
  labelled synthetic feed changes only the demonstration.
- **Not covered.** No real-data path changes, and no bar or limit value
  moves. Positions are paper positions under the existing three paper
  layers. If no strength makes the default cycle act without some other
  change, the record says what else blocked it, in those words.

- **Measurement 1, 2026-11-29: the probe reproduced, signal at zero.**
  The probe is now committed:
  `backend/crates/apps/qip-fastbrain/tests/default_cycle_probe.rs`, run
  with `cargo +1.94.1 test --release -p qip-fastbrain --test default_cycle_probe --
  <cycles> <step_ms> <signal_strength>`. It drives `node::step_with` over
  `Feed::synthetic` at seed 20,260,822 (`FastBrainConfig::default`), on
  `PlatformConfig::default()`, `data/datasets/universe.json` and
  `LimitSet::conservative_default()`, from a fixed start of
  2025-11-29T08:00:00Z (outside the synthetic session, which the deployed
  node's wall-clock start may or may not be). It classifies each cycle by the
  first stage that stopped the thesis.
  - At the committed cadence, 1,000 cycles at 100 ms: cycles 1 to 749 stop
    at DISCOVER with nothing queued. Cycles 750 to 1,000 (251) stop at
    REASON with the hypothesis rejected, at confidence 0.11 (156 cycles),
    0.12 (14), 0.13 (10), 0.15 (10), 0.29 (10), 0.30 (18), 0.31 (22) and
    0.32 (11). DECIDE proposed nothing and ACT released nothing; the log
    holds 0 `OrderProposed`, 0 `OrderFilled`, 0 `SourceAlphaScored`. Every
    one of the 251 theses is the same queue head: a `VolatilityShift` by
    `volatility-shift` on MRDN, z -3.08 over 74 samples, claim
    volatility-overpriced. On the last cycle the panel had one supporter,
    `equity-analyst` (negative, conviction 0.99, "a combined trend and
    reversion reading of -0.554"), one dissenter, `simulation-analyst`
    (positive, 0.18), and no view from every other member: no macro
    history, no spread, option, rate, issuer or causal record exists on
    this feed.
  - At the 2026-11-22 probe's step, 900 cycles at 300 s: cycles 1 to 61
    stop at DISCOVER, cycles 62 to 900 (839) at REASON, at confidence 0.12
    to 0.37 (the two modes are 0.12-0.13, 261 cycles, and 0.32-0.33, 278
    cycles); 0 proposals, 0 releases, 0 fills. This reproduces the earlier
    record (0.12 to 0.31), with a slightly wider top.
  - So the stage that stops every thesis is REASON, below the 0.5 bar,
    and no other gate is reached: no proposal exists for a limit, a
    refusal or the kill switch to act on.

- **Measurement 2, 2026-11-29: no feed strength alone makes the default
  cycle act.** The feed now states its signal as
  `EnvironmentConfig::signal_strength`
  (`qip-market-ingestion/src/synthetic/mod.rs`): a persistent drift per
  instrument of `strength` per-step volatilities, its direction fixed by
  seed and symbol, with no random draw, so zero is the old world exactly.
  The shipped value stays **0.0**, because the measurement found no value
  that meets this decision's terms. Every run below is the committed probe
  at the committed seed, universe, limits and configuration, 1,000 cycles
  at 100 ms unless stated; none proposed, released or filled anything.

  | Signal | Start (UTC) | First thesis | Confidence REASON reached | Queue head, every thesis |
  |---|---|---|---|---|
  | drift 0 | 08:00 | cycle 750 | 0.11-0.32 | VolatilityShift, MRDN, n 74 |
  | drift 0.1 | 08:00 | 750 | 0.14-0.40 | the same |
  | drift 0.3 | 08:00 | 750 | 0.43 | the same |
  | drift 0.5 | 08:00 | 664 | 0.38 | LiquidityDeterioration, MRDN, n 30 |
  | drift 1 | 08:00 | 667 | 0.38 | the same |
  | drift 2 | 08:00 | 750 | 0.43 | VolatilityShift, MRDN, n 74 |
  | drift 5 | 08:00 | 663 | 0.38 | LiquidityDeterioration, MRDN, n 30 |
  | drift 0 | 15:00 (in session) | 620 | 0.13-0.42 | PriceMove, NWSC, z +3.94, n 60 |
  | drift 1 | 15:00 (in session) | 620 | 0.10 | the same |
  | AR(1) on returns, phi -0.5 | 08:00 | 781 | 0.13-0.29 | LiquidityDeterioration, NWSC |
  | AR(1), phi +0.3 | 08:00 | 670 | 0.11-0.31 | VolatilityShift, MRDN |
  | AR(1), phi +0.6 | 08:00 | 616 | 0.11-0.28 | LiquidityDeterioration, MRDN |

  The AR(1) rows were a temporary encoding, measured and then removed;
  only the drift is in the tree. Two longer runs did not change the
  verdict:
  - drift 0 at 100 ms, 3,000 cycles: first thesis at cycle 750, 2,251
    theses at 0.11 to 0.34, all on the MRDN `VolatilityShift` head,
    nothing proposed;
  - drift 1 at 100 ms, run for 3,000 cycles and killed by the container's
    memory limit at cycle 2,761 (another job shared the limit): first
    thesis at cycle 666, every one of the 2,095 theses after it at 0.38,
    on the same queue head, nothing proposed;
  - drift 1 at the research step of 300 s, 1,000 cycles: first thesis at
    cycle 62, 939 theses at 0.10 to 0.32, every one on the same queue head
    (a `VolatilityShift` on VNTG, z +3.24, n 60), nothing proposed.

  **What else blocks it**, from the probe's output and the code it ran
  through:
  1. *One question per thousand cycles.* REASON works only the head of the
     opportunity queue (`Platform::reason_about_the_queue` takes
     `self.queue.first()`), and a rejected thesis does not retire its
     opportunity: DISCOVER drops one only when it stops being live, at
     `EngineConfig::time_to_live`, five days of feed time
     (`qip-opportunity-engine/src/engine.rs`), which at 100 ms is about
     4.3 million cycles. In every run one opportunity took the head at its
     detection and held it to the end of the run: 2,251 consecutive
     cycles at 100 ms with no signal, 2,095 at drift 1, and 939 cycles, 78 hours of synthetic time, at 300 s. So the
     cycle reasoned about a single question per run, however long it ran. Detection itself starts late: the
     detectors need about 60 bars, and the fast brain's 1-second bars at
     100 ms give the first opportunity between cycles 616 and 781.
  2. *The anomaly's weight is capped by how little history exists.* REASON
     attenuates the panel's posterior toward the 0.25 prior by the
     anomaly's confidence, `min(|z| / 4, 1) × n / (n + 60)`
     (`Anomaly::confidence`, `qip-opportunity-engine/src/detector.rs`).
     With n from 30 to 74 inside the first 1,000 cycles the weight is at
     most 0.55, and at that weight the posterior must exceed about 0.71
     before the confidence reaches 0.5; at n 30 (the liquidity detector's
     window) it would need about 0.9. With both directional analysts
     agreeing at conviction 1.00 and 0.60, the confidence reached 0.43,
     which back-calculates through the attenuation to a posterior of about
     0.69.
  3. *Two directional readers, both trend-following, against contrarian
     claims.* On this feed only `equity-analyst` (0.65 × 20-bar momentum +
     0.35 × 10-bar reversion) and `simulation-analyst` (expected return
     over 14 days) take a direction. The other 27 take none: most find no
     input the synthetic feed carries (no macro history, spread, option,
     rate, issuer, causal or licensed alternative-data record), and the
     rest (risk, control and probe members) report a neutral reading. `mechanism_for`
     in `platform.rs` maps every directional anomaly, `PriceMove` and
     `StructuralBreak`, to a reversion claim (a rise is `Overvalued`). So a
     drift strong enough to move both readers contradicts the price
     theses: NWSC's in-session PriceMove fell from 0.42 at drift 0 to 0.10
     at drift 1. It supports only the fixed-sign non-directional theses
     (volatility overpriced, spread widens) on instruments it pushes down,
     where (2) caps the confidence at 0.38 to 0.43.

  None of the three is a feed parameter. Each would be changed in the
  kernel or the panel (the queue discipline, the anomaly weight, the claim
  a directional anomaly maps to, or the panel's inputs), and each of those
  is a control or a reasoning rule this decision does not cover. So no
  value is recorded for the strength, the bar stays at 0.5, every limit
  is unchanged, and this is left for the owner.

- **Decision 24, 2026-11-29: REASON's queue discipline.** Made by the
  orchestrator (session_01DCyuGC9sjZ7o9nZDdT166K) under the owner's
  delegation of 2026-11-28, after measurement 2, and recorded here by the
  decision 9 build session.
  - **Why.** Blocker 1 of measurement 2 is the binding one. `PriceMove`'s
    sample size is bounded by its 60-bar window, so its weight never
    exceeds 0.5. `VolatilityShift`'s baseline is every return before the
    recent window, so its sample size grows with history: the detector
    reports `sample_size: returns.len()`
    (`qip-opportunity-engine/src/detector.rs`; checked by the build
    session before building). It stayed at n 74 only because the opportunity
    detected at cycle 750 held the head of the queue until its five-day time
    to live, so no later detection, with more history, was ever reasoned
    about.
  - **Decision.**
    - (a) REASON still convenes on at most one opportunity per cycle, so
      the panel's cost is unchanged.
    - (b) It works the highest-ranked live opportunity that it has not
      rejected on its current evidence. An opportunity REASON rejected
      waits until DISCOVER detects it again with changed evidence (a new z
      or sample size). Then its evidence is refreshed to the latest
      detection and it becomes eligible again. It still expires at its time
      to live.
    - (c) The rejection, the evidence it was rejected on, and the refresh
      are journaled, so a replay reproduces which question could be asked
      on each cycle.
    - (d) These stay as they are: the 0.5 bar, `Anomaly::confidence` and
      its 60 pseudo-count, `mechanism_for`, the panel, every limit,
      refusal, gate and kill switch, and the paper boundary. Nothing that
      decides whether to trade is eased. Only the order in which questions
      are asked changes.
    - (e) Decision 9's bound was the orchestrator's figure, not a control,
      and it is revised: the default cycle must open a paper position
      within 20,000 cycles (about 33 minutes at the committed 100 ms
      cadence), not 1,000. Measure with signal 0 first. Only if 0 does not
      act, find the smallest drift that does, and record it with the run.
  - **What the build session added to (b).** An opportunity on which no
    thesis can be formed at all (`mechanism_for` names no mechanism) counts
    as rejected, because otherwise it would hold REASON on a question that
    has no answer until its time to live. An approved opportunity stays
    eligible, as it did before. A new detection on an instrument that has a
    declined opportunity refreshes that opportunity rather than queueing a
    second question about it. If the evidence is identical, the detection is
    the question already declined, and it is dropped. The code is
    `qip-kernel/src/queue_discipline.rs`; its journal record is
    `QueueDiscipline` on `Topic::OpportunityRanked`.

- **Decision 24, amended 2026-11-29.** The orchestrator's ruling (A), as
  a round-robin, after the build session reported that decision 24 as
  first written moved `qip-fastbrain` `tests/tape.rs`. On the committed tape
  the stored anomaly does not change while the panel's findings do. The
  question REASON rejected at 0.37 on cycles 359 to 364 had been approved
  from cycle 367 when it was re-asked. Waiting for a re-detection pushed
  the approvals to cycles 528 to 547, after which nothing was asked. So no
  construction crossed LEARN's first calibration, and that crossing is the
  premise of finding M4.
  - **24(b) now reads:** REASON works the highest-ranked live opportunity
    it has not declined since that opportunity was last refreshed or last
    re-queued. A declined opportunity becomes eligible again in either of
    two ways:
    - DISCOVER refreshes its evidence (as built), or
    - every other live opportunity has been asked once since it was
      declined, so the eligible set is worked round-robin.

    With a single live opportunity, it is re-asked every cycle, exactly as
    before decision 24.
  - **Why not "when any agent's finding changes":** knowing whether a
    finding changed means convening the panel, which is the cost 24(a)
    caps. **Why not accept the moved test:** losing an observed calibration
    crossing on the committed tape is a regression, not a fact to record.
  - **Unchanged:** one panel convening per cycle, the bar,
    `Anomaly::confidence`, novelty damping, the verifier society and every
    critic, limit and gate.
  - **Built** as `qip_kernel::queue_discipline::is_eligible`. Every asking
    is journaled, a decline as `Declined` and an approval as `Kept`, so a
    replay of the log can work out whose turn it was.

- **Measurement 3, 2026-11-29: decision 24 built; the default cycle
  still opens no position.** These runs use the committed probe in a
  release build, at the committed seed, universe, limits, configuration
  and 100 ms cadence, with decision 24's queue discipline in the kernel.
  Each was asked for 20,000 cycles. None got there: the container
  (15 GiB) killed every run for lack of memory first, because the
  in-memory event log grows by about 0.8 MB a cycle (13.9 GB at cycle
  16,977).

  | Signal | Start (UTC) | Cycles reached | Questions REASON asked | Approved on review | Released, filled |
  |---|---|---|---|---|---|
  | 0 | 08:00 | 17,062 | 10 | 1, cycle 1,460 | 0 |
  | 0 | 15:00 (in session) | 16,211 | 12 | 0 (best 0.38) | 0 |
  | drift 0.1 | 08:00 | 16,644 | 10 | 1, cycle 1,460 | 0 |
  | drift 0.3 | 08:00 | 15,979 | 9 | 1 | 0 |
  | drift 1 | 08:00 | 16,364 | 9 | 1 | 0 |
  | drift 2 | 08:00 | 16,559 | 10 | 1, cycle 1,460 | 0 |

  Decision 24 did what it was for. The first question (MRDN, cycle 750)
  is declined on its evidence and asked again only after a refresh. REASON
  then asks nine to twelve questions per run instead of one. The second
  question is about ATFB, whose `VolatilityShift` has the history decision
  24 predicted (n 145, z -4.54). There the review approved the thesis at
  0.557 before the federation cap.

  **What stops it now**, in those words:
  1. *The verifier society refutes the one approved thesis.* ADR 0170's
     `missing_variable` critic (`qip-learning-engine/src/verifier.rs`,
     `MissingVariableCritic`) refutes any prediction made while a panel
     member reports a missing input. Here the input is
     `microstructure-analyst`'s "no traded volume in the latest bar of
     ATFB; the queue at the touch cannot be timed"
     (`qip-investment-agents/src/fast.rs`). At 100 ms the fast brain reads
     1-second bars, and outside the synthetic session the world's trade intensity is 0.05
     against at least 0.45 inside it (`price::intraday_intensity`), so the
     latest bar is often empty. So
     REASON records "approved but refuted by the verifier society" and
     DECIDE has nothing to size. That held at every drift: a drift does not
     put trades in a bar.
  2. *Questions are rare.* After the first few, DISCOVER seldom detects
     anything new. The opportunity engine damps a repeat detection on the
     same instrument by 0.6 for each detection inside seven days
     (`OpportunityEngine::novelty_of`), which can take a repeat below its
     0.25 score floor. So for
     the last 15,000 or more cycles of each run, every queued question
     waited on new evidence and REASON sat idle.
  3. *The 20,000-cycle bound is beyond the memory of the run itself.* At
     about 0.8 MB a cycle, 20,000 cycles needs about 16 GB. A deployed
     fast brain's 2 GiB container (`catalogue.tf`) would reach about 2,500
     cycles. That is R12-WORLD-6015's ceiling, in flight on
     `wave1128-world-6015`.

  None of the three is a feed signal strength. The first is a verifier
  control. The second is a detector rule. The third is the event log's
  bound. This build touches none of them, so no strength is recorded and
  the shipped strength stays 0.0.

- **Measurement 4, 2026-11-29: decision 24 as amended; still no
  release.** The committed probe ran in a release build, at the committed
  seed, universe, limits, configuration and 100 ms cadence, with signal 0
  and the round-robin in the kernel. Every run stopped at the first ACT
  release or at 15,000 cycles, whichever came first.
  - **From the 15:00 in-session start**, as the orchestrator asked: the run
    was killed for lack of memory at cycle 5,981. REASON convened on 5,362
    cycles, once a cycle from cycle 620 on, because the round-robin always
    has a question to ask. The review approved nothing; the best confidence
    was 0.38. So in session the verifier society is never reached, and what
    stops the cycle is REASON's confidence below the 0.5 bar. Measurement
    2's blockers 2 and 3 (an anomaly weight capped by short history, and
    two trend-reading analysts against reversion claims) are what hold it
    there.
  - **From the 08:00 off-session start**, 3,000 cycles: the review approved
    103 theses, every one on ATFB's `VolatilityShift` (z -4.54, n 145),
    which the round-robin now re-asks in turn. None was proposed:
    - 71 were refuted by the verifier society's `missing_variable` critic:
      "microstructure-analyst: no traded volume in the latest bar of ATFB;
      the queue at the touch cannot be timed";
    - 32, from cycle 1,774 on, were refuted because the society "could not
      attack" them. The model tournament refused the question: "1024
      questions are open; resolve or abandon one before opening ...". That
      is `MAX_OPEN_QUESTIONS` in `qip-learning-engine/src/tournament.rs`.
      Each convening opens a question, which resolves only at its horizon.
      With the panel convened every cycle, the bound fills in about 1,000
      cycles.

    So off-session, two controls stop every approved thesis: the
    `missing_variable` critic on a zero-volume latest bar, and the
    tournament's open-question bound. Neither is touched here. Both go to
    the owner.
  - **Memory, measured on the in-session run.** This run sampled every
    500 cycles. Between cycles 500 and 5,500:
    - resident memory grew from 367,532 KiB to 12,767,740 KiB, about 2.48
      MB a cycle. This is three times measurement 3's 0.8 MB, because the
      panel now convenes every cycle;
    - the event log grew from 9,947 to 274,579 records, about 53 a cycle;
    - the log's payloads, serialised as JSON, grew from 26.0 MB to 883.5 MB,
      about 171 KB a cycle.

    The heaviest topics at cycle 5,500, by serialised bytes:

    | Topic | Records | Bytes |
    |---|---|---|
    | `AgentRunCompleted` | 146,430 | 469.5 MB |
    | `WorldModelUpdated` | 16,500 | 214.1 MB |
    | `EvidenceAttached` | 4,881 | 47.1 MB |
    | `LearningCompleted` | 5,500 | 45.1 MB |
    | `MarketQuote` | 33,000 | 25.5 MB |

    So the component that grows is the kernel's record of what it did, and
    above all the panel's 30 agent runs per convening. Market data is not
    what grows.

    The serialised log explains only about 7% of the resident growth. The
    rest was not attributed by this probe; it was not heap-profiled. Two
    likely holders are named here as candidates, not as measured: each
    `AnyEvent` holds its payload as a `serde_json::Value`, a tree far larger
    in memory than its JSON text, and `Platform` keeps a second in-memory
    copy in its journal (`DurableLogTransport::in_memory("kernel-journal")`).
  - **Would R12-WORLD-6015's 512 MiB bound alone cover this?** Not on this
    evidence. If the bound counts serialised bytes, the log reaches 512 MiB
    at about cycle 3,100. By then the process held about 7 GB resident
    here, so a 2 GiB container would already be gone. The bound covers the
    deployed case only if it bounds the log's in-memory footprint, and the
    journal's copy and anything else holding the same records are bounded
    with it. This probe cannot confirm that. A heap profile of one run would
    settle it.

- **Decision 27, 2026-11-29: a convening reuses its opportunity's open
  tournament question.** Made by the orchestrator under the owner's
  delegation, after measurement 4.
  - **The problem.** Every convening opened a tournament question of its
    own. Under decision 24's round-robin REASON convenes once a cycle, so
    `MAX_OPEN_QUESTIONS` (1,024) filled with duplicates by about cycle
    1,774. From then on the verifier society could attack nothing, and every
    approved thesis was refused as "it could not be attacked". A control
    that saturates on duplicates stops guarding.
  - **Decision.** When REASON convenes on an opportunity whose question is
    still open (same opportunity, same subject, same horizon), this
    convening's forecasts go to that open question, and no new one is
    opened.
    - `MAX_OPEN_QUESTIONS` is unchanged, and it still refuses when it is
      genuinely full.
    - The question still resolves at its horizon, scored on its forecasts.
    - This eases nothing; it removes duplicates.
    - The reuse is journaled, so a replay shows it.
  - **As built** (`qip-kernel/src/model_tournament.rs`). The stage maps
    opportunity, subject and horizon to the open question. The tournament
    takes one view per forecaster per question (a revision would score as
    a second opinion), so on reuse a forecaster already on the question
    keeps its first view, and only forecasters new to it are entered. Each
    reuse is journaled as `TournamentReview::reused` (`ReusedQuestion`:
    the question, this convening's hypothesis, the opportunity, the
    forecasters added). The field is omitted when empty, so older entries
    replay.
  - **Measured** (`qip-fastbrain` `tests/tournament_reuse.rs`, committed
    configuration, 1,900 cycles, 1,151 convenings): the open-question
    count stays below the cap, and no thesis was refused at the cap. With
    the reuse removed, the same run holds 1,024 open questions.

- **Measurement 5, 2026-11-30: where the fast brain's memory went, and
  the bounds that hold it.** This is the orchestrator's task 2 after
  decision 27, built on R12-WORLD-6015's log ceiling (merged from
  `wave1128-world-6015`, ADR 0748, decision 3). All runs used the
  committed probe in a release build, with signal 0, the 15:00 in-session
  start (the panel convenes on every cycle) and the committed 100 ms
  cadence.

  | Configuration | RSS at cycle 1,000 | RSS at cycle 5,000 | RSS at cycle 15,000 | Growth per cycle |
  |---|---|---|---|---|
  | Unbounded (measurement 4) | 1,450 MB | 11,525 MB | killed at 5,981 | about 2.48 MB |
  | Log ceiling only, `MEMORY_LOG_CEILING_BYTES` (512 MiB) | 649 MB | about 1,280 MB (extrapolated; measured 1,204 MB at cycle 4,000) | not run | about 185 KB |
  | Log ceiling, audit-trail bound and federation forecast fix | 551 MB | 614 MB | 651.5 MB | about 7 KB on average, 3 KB over the last 5,000 cycles |

  **Per component, in bytes per cycle**, apportioned by turning each bound
  on in turn:
  - *The event log and the kernel journal* held every record twice, with
    no bound by size: about 2.3 MB of the 2.48 MB. The log's payloads
    serialised to about 171 KB a cycle, and their in-memory form was
    larger. The heaviest topic was `AgentRunCompleted`, the panel's 30 runs
    per convening. ADR 0748's ceiling bounds both copies.
  - *The organisation's `AuditTrail`* (`qip-agents` `governance.rs`) was a
    third, unbounded copy of every agent run. Massif put about 35 MB on its
    vector's growth between two snapshots, with the cloned findings and
    briefs beside it.
  - *Each federation member's `forecasts` map* (`qip-world-model`
    `federation.rs`). A proposition carries the cycle it was asked in
    (`<subject>:next-close-up@<cycle>`). A resolution removed the view and
    left its forecast, so every cycle added one forecast per member for
    ever. Massif put about 44 MB on `Federation::assess` between the same
    two snapshots. In the bound's test at 760 cycles, members held 33,095
    forecasts for 61 current views.

  The last two together were the 185 KB a cycle that the log ceiling left.
  `SelfModel` grew only until about cycle 2,500 (3.6 MB serialised, then
  flat: its windows hold 128 outcomes per component). Predictions and
  precedents cap at 1,024 and proposals at 256.

  **The bounds.**
  - `AUDIT_TRAIL_CAPACITY` = 1,024 runs, drained a quarter at a time. The
    figure is the restrictive one: about 34 convenings of the 30-member
    panel. Every run is journaled to the bounded log, so dropping the
    trail's oldest runs loses nothing replay needs. The totals since start
    (`AuditTotals`) are kept beside the records, so `qip-api`'s observed-use
    figures are still totals.
  - The federation drops a proposition's forecast with its view when the
    proposition resolves or is abandoned. This is not a bound by figure:
    it removes a record of a view that no longer exists.

  **Headroom.** At cycle 15,000 the process held 651.5 MB, about 32% of
  the 2 GiB container (`catalogue.tf`). About 3 KB a cycle remains,
  unattributed and slowing. At that rate it would take more than 400,000
  further cycles, about 11 hours at 100 ms, to reach 2 GiB, so it is not
  bounded here. It is recorded as open.

### 10. R12-WORLD-1181: a contradiction is between views of the same instrument at the same horizon

The owner ruled this on 2026-11-28, answering the question the R12-WORLD-1181
build session stopped on.

- **The problem.** Under decision 1, the shared test fixture (a quiet run,
  then a 9% drop) holds two present-state readings: momentum points down
  and mean-reversion points up. Both are present-state views, so the thesis
  was withheld at any confidence, and about 60 tests across `qip-kernel`,
  `qip-api`, `qip-deepbrain` and `qip-acceptance` failed. A feed with a
  persistent drift (decision 9) would set momentum against reversion more
  often, and would withhold the very theses decision 9 needs.
- **Decision.** Two views contradict only when both conditions hold:
  - they are the same kind (decision 1); and
  - they make claims about the same instrument over the same horizon.

  Views of different horizons, such as momentum's over the next bars and
  reversion's over a longer window, answer different questions. Their
  disagreement is recorded as dispersion, not as a contradiction.
- **Why.** Momentum and reversion are expected to point opposite ways after
  a shock, because each is a claim about a different stretch of time.
  Counting that as a contradiction would withhold every thesis that follows
  a shock, which makes abstention a constant rather than a reading.
- **Said out loud.** This withholds fewer theses than decision 1 alone did.
  It does not touch the 0.5 action bar or any limit. Abstention on a true
  same-horizon contradiction stays as decision 1 states it.
- **What remains code.** On branch `wave1128-world-1181`:
  - make `contradictions_in` and `state_claim` compare horizon as well as
    kind;
  - re-measure the synthetic-feed margin band in `qip-fastbrain`
    `tests/contradiction.rs` and record it under decision 1;
  - restore the failing suites to green with no assertion weakened.

## Not decided here

- **R12-RISK-3022: the central plane's gated halt through `qip-api`'s
  mesh.** The mesh would name edge cells, and no cell exists: every
  environment has `execution_nodes = {}` or `execution_nodes_enabled =
  false`. A mesh configured to cells that do not exist would be vacuous.
  Enabling a cell is a deployment, and Decision 39 keeps deployment the
  owner's.
