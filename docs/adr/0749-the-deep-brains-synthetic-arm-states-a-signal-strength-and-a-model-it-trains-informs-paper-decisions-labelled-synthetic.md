# ADR 0749: The deep brain's synthetic arm states a signal strength, and a model it trains informs paper decisions labelled synthetic

- **Status**: Proposed 2026-11-28
- **Date**: 2026-11-28
- **Rows**: R12-MODEL-4021 (implemented here); R12-MODEL-4025 (made reachable here, decided in ADR 0751)
- **Governing record**: decision 4 of `docs/blueprint/owner-decisions-2026-11-28.md`

## Context

The adversarial suite runs at promotion and `PromotionClearance` is the only
way into production. On committed configuration no fit on the deep brain's
synthetic arm cleared the learning desk's skill bar, so every round was
refused before the attack: the attack, the clearance and every promotion
test were controls that could not fire on a deployed deep brain. Decision 4
of 2026-11-28 lets a synthetic-trained model inform paper decisions, labelled,
and asks the arm to state the smallest signal strength at which a fit clears
the existing bar.

## Decision

1. **A signal strength on the arm.** `EnvironmentConfig::return_persistence`
   carries a share of each instrument's last realised log return into its
   next. It defaults to zero, so every other arm, the fast brain's
   `Feed::synthetic` included, is unchanged byte for byte. The deep brain's
   arm states `reference::SYNTHETIC_SIGNAL_STRENGTH` = 0.56, the smallest
   value tried at which a fit clears the unchanged skill bar in the 400-cycle
   probe; the grid is recorded under decision 4. A value outside `[0, 1)` is
   refused, not clamped.
2. **Training provenance on the card.** `ModelCard::training_provenance`
   (`TrainingProvenance::Synthetic`) is written on every card the learning
   desk fits, read from the stream's own licensing class, never from the
   arm's configuration.
3. **A promoted model's forecast is evidence in REASON.** A card forecast the
   tournament holds standing on a thesis's subject — admitted only if the card
   is decision-eligible, from the close REASON reads, and inside its bar — is
   entered as evidence for or against a price-direction claim, and its
   reference becomes the thesis's model. The deep brain offers its cards
   every cycle between `sense` and the cycle, because the round's own offer
   came after the cycle and was stale by the next one.
4. **The label reaches the proposal.** DECIDE names every model behind a
   thesis a proposal sized, with the training provenance its card records,
   on the stage detail the cycle journal carries.
5. **A drift-estimator defect is corrected.** `StreamingDrift::compare`
   charged a constant stream an index of about 11.7 against itself, because
   it took each bucket's reference share as the nominal width while the
   tied mass sat at one half. Both sides' shares are now measured at each
   edge with ties counted whole (`TDigest::rank_through`). On this arm
   `range_frac` is zero on every bar, so before the correction the drift
   critic refused every model that had won its shadow rounds.

The skill bar, the shadow stage, the trial, the promotion tests, the
adversarial attack, the drift threshold and the clearance-minting rule are
unchanged.

## What it costs

- A model fitted on a generated world can raise or lower a paper thesis's
  confidence. A thesis that clears review only on such a model's evidence is
  sized and traded on paper. The label is the safeguard: every such proposal
  says so on the record.
- The drift estimator's readings change slightly on continuous data, because
  the reference share is measured rather than assumed; the difference is
  inside the rank error the floor already charges.
- One more serve per cycle on the deep brain, of each production card on the
  subject in hand.

## What would make this wrong

- If a synthetic-trained model's evidence reached anything outside paper
  trading. No such path exists; the three paper-trading layers are untouched.
- If the drift correction made a real shift read as calm. The estimator test
  that a stream moved off a constant still reads as drifted is the check, and
  the existing drift tests stay green.
- If the measured edge moved: the test pinning it fails at 0.55 and at 0.57.
- On committed configuration the deep brain approved no thesis in a
  1,400-cycle run, so the proposal clause is proved on a fixture. If a later
  owner ruling requires it on the committed arm, the arm needs either a
  thesis the panel approves or a licensed feed.
