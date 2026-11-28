# ADR 0751: A model is held when the fills it shaped fall short of their counterfactual

- **Status**: Proposed 2026-11-28
- **Date**: 2026-11-28
- **Rows**: R12-MODEL-4025
- **Governing record**: decision 6 of `docs/blueprint/owner-decisions-2026-11-28.md`, and the provisional figure of `owner-decisions-2026-10-31.md`

## Context

Round 85 attributed fills and refusals to the models that shaped them and
journaled the scores keyed by model. Nothing held a model on that record:
under committed configuration no served model stood behind a hypothesis, and
the scores carried counts while the figure was stated in basis points.
ADR 0749 puts a promoted model behind the theses it shapes.

## Decision

1. **The measure.** The shortfall of one scored fill is
   `predicted_outcome_bps - realised_outcome_bps`: the twin's outcome for the
   trade less the venue's, per unit in basis points of the fill price, both
   marked at the same printed exit. `Platform::counterfactual_shortfall_by_model`
   averages it per model over the fills whose scores carry both prices; a fill
   missing either is counted as unpriced and enters no mean.
2. **The hold.** `LearningDesk::roll_back_degraded` first holds every
   production model whose mean shortfall exceeds 0 bps over at least 100
   priced fills (`COUNTERFACTUAL_HOLD_SHORTFALL_BPS`,
   `COUNTERFACTUAL_HOLD_MIN_FILLS`). A hold retires the card in the desk's
   registry, drops its artifact from the promoted set and journals the
   registry. It reactivates no predecessor and promotes nothing.

## What it costs

- A held model stays held: a hold is a retirement, and the desk's next fit
  has to earn production through every test again.
- The cells' model pack is not rewritten by a hold. No cell exists on any
  committed environment; when one does, a hold should also withdraw the
  model from the pack.

## What would make this wrong

- If the twin's outcome is not a fair alternative, the measure holds models
  for the twin's own error. `outcome_error_bps` is charted for that reason.
- If a hold reactivated a predecessor, it would promote a model on evidence
  about a different one; the test refuses that.
- The test stands in the fills' lineage, because no committed path forms a
  proposal a model shaped (ADR 0749). The hold is reached on committed
  configuration only once one does.
