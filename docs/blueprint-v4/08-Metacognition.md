# 8. Metacognition

> [Blueprint v4](README.md). Built today: Brier scoring and a self-model exist; they score synthetic prices. Authority: advises; may force abstention.

## In practice

Three habits: say how sure you are, check later, and speak less where you have been wrong.

| Habit | Mechanism | Built? |
|---|---|---|
| State probability and date | Forecast record, append-only | Types exist |
| Score | Brier score against a simple baseline | Exists |
| Adjust | Calibration by topic; wide range below 50 scored items | Partly |
| Abstain | Rule below | To build |

## The abstain rule

The platform answers "not enough to say" when any of these is true:

1. A deciding claim is only seller-reported or a platform assumption.
2. The topic's past score is no better than the baseline.
3. Inputs are older than their allowed age.
4. Two independent readings of the same document disagree.
5. The range covers both a yes and a no.

It then names the one fact that would settle the matter and what that fact costs. An abstention is counted as work done.

## Forecast record

| Field | Example |
|---|---|
| Question | Will this listing still be open in 60 days? |
| Probability | 0.65 |
| Baseline | 0.72, share of all listings |
| Resolves | Date and the source that decides |
| Topic | Listings, regional trades |
| Later | Outcome, score, note |

Short questions such as this one matter. A purchase resolves in years. Listing questions resolve in weeks and teach calibration cheaply.

## Loop

```mermaid
stateDiagram-v2
  [*] --> Asked
  Asked --> Abstained: rule fires
  Asked --> Forecast: probability recorded
  Forecast --> Resolved: date reached
  Resolved --> Scored
  Scored --> Trusted: beats baseline
  Scored --> Widened: does not
  Widened --> Asked
  Trusted --> Asked
  Abstained --> Asked: missing fact arrives
```

## Known traps

- A model's own statement of confidence is not calibration. Only scored history is.
- Easy questions raise the score. Difficulty is measured against the baseline, never in absolute terms.
- Fifty is a rule of thumb. The table always shows the count beside the score.

## Cost and failure

Storage and arithmetic only. If scoring stops, every topic falls back to "unscored" after 30 days and memos say so. Independent check: the owner picks five resolved forecasts a quarter and looks up the truth personally.
