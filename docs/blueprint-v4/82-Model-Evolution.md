# 82. Model evolution

> [Blueprint v4](README.md). Built today: forecaster registry with champion and challenger. Authority: proposes; owner or rule approves by class.

## Three things called "model"

| Thing | Changed by | Proof |
|---|---|---|
| Rented language model | Vendor or us | Task test sets |
| Small statistical models | Retraining on schedule | Later data |
| Rules and thresholds | People | Replay on old decisions |

All three share one path. A new prompt is a new model and takes the same exam.

```mermaid
stateDiagram-v2
  Candidate --> Exam
  Exam --> Rejected: worse, or not better by the margin
  Exam --> Shadow: better
  Shadow --> Champion: 30 days or 100 cases, still better
  Shadow --> Rejected
  Champion --> Previous: replaced
  Previous --> Champion: rollback in one step
  Previous --> Archived: 90 days
```

## The exam

| Rule | Reason |
|---|---|
| At least 50 real cases per task, corrected by a person | Benchmarks of others do not transfer |
| New cases added monthly, old ones never removed | Forgetting shows |
| Margin set beforehand | Noise looks like progress |
| Report errors by kind, not only the average | One invented figure outweighs ten missing ones |
| Cost and time beside quality | The cheaper equal wins |
| Cases kept away from any prompt or training | A learned exam measures memory |

## Fine-tuning and own training

Not now. It needs thousands of corrected examples and a stable task. Trigger: over 5,000 corrected pages, and a small tuned model would save more than $200 a month.

## Drift

Twenty fixed cases per task run daily and cost cents. A fall of more than the set margin stops routing to that model and wakes the previous one. For statistical models, incoming data is compared with training data, and the score with its baseline.

## Model card

Task, version, exam result, known weak spots, data allowed, cost, owner, date of next look. Half a page, generated.

## Proof that new models help

The exam shows quality. Value is shown one level up: did memos need fewer corrections, did verdicts change, was the owner faster? If quality rose and nothing else changed, the cheaper model returns.
