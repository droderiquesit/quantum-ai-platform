# ADR (number to be assigned): The model-risk decision seam is the tournament's card entry

- **Status**: Proposed (wave 1204, lane B23; the orchestrator numbers it)
- **Rows**: R12-RISK-4099
- **Applies**: 2026-11-28 decision 7 (25-row floor), the 2026-11-29 design
  decision for R12-RISK-4099 as its verifier revised it.

## Context

§14 lists model risk as six exposures: drift, calibration, regime mismatch,
uncertainty, feature failure and adversarial inputs. The one default path
that consults a model card at decision time is
`Platform::stage_card_forecasts`, where the learning round offers each
production card's forecast to the tournament (ADR 0390). Before this record,
that path called `ModelCard::decision_eligibility`, which refuses some of the
six inside one unclassified sentence and cannot see the decision's regime or
feature row at all.

## Decision

1. **The seam is `stage_card_forecasts`.** Each offered card and forecast is
   judged by `qip_kernel::model_risk_seam::judge` before eligibility, and a
   refusal names its class, one of the six, on the round's withheld line.
2. **Thresholds are the recorded ones**: the card's `drift_threshold`; a
   passing evaluation inside `evaluation_validity` and at least 25 held-out
   rows (decision 7); `validated_regimes`; `training_bounds` (a missing or
   non-finite input is a feature failure, a finite one outside the range is an
   adversarial input); and uncertainty when `|p_up - 0.5| < 1.96 x
   sqrt(0.25 / (rows + 2))`.
3. **The round passes its regime and the live row** (`offer_card_forecasts_in`),
   so all six classes are judged on the default path. A caller without them
   gets the three input-free classes and says so in the code.
4. **`ModelRiskRegister::admit`'s risk-file arm is declared absent** under
   decision 28: nothing in the tree files a `ModelRiskFile` and a
   `CardForecast` carries no `Explanation`, so calling it here would refuse
   every card and empty the tournament.

## What it costs

A card whose forecast sits inside the coin band no longer enters, so the
tournament can hold fewer entrants than before. That is the intended
restriction; nothing is eased.

## What would make this wrong

If the tournament became a decision rather than an advisory ranking, the seam
would move to wherever that decision is taken, and decision 28's absent arm
would need a producer first.
