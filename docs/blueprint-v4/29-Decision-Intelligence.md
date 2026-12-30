# 29. Decision intelligence

> [Blueprint v4](README.md). Built today: decision records exist for trades. Authority: prepares; the named person decides.

## A decision is a record

| Field | Content |
|---|---|
| Question | One sentence, with a date |
| Options | At least three, always including doing nothing |
| Claims used | Links, with labels |
| Result of the arithmetic | Program version and inputs |
| What would change the answer | From [document 10](10-Counterfactual-Intelligence.md) |
| Objections | From the challenger, with replies |
| Decision, person, time | Approval hash |
| Forecast | What we expect, when we look again |

The same record serves a company, a data subscription, a strategy or a software change. Small and reversible decisions use three fields: question, choice, date.

## Lifecycle

```mermaid
stateDiagram-v2
  [*] --> Framed
  Framed --> Evidence
  Evidence --> Framed: question was wrong
  Evidence --> Computed
  Computed --> Challenged
  Challenged --> Evidence: objection stands
  Challenged --> Presented
  Presented --> NoAction
  Presented --> Approved
  Presented --> Rejected
  Approved --> Carried_out: by a person or a bounded service
  Carried_out --> Reviewed
  NoAction --> Reviewed
  Rejected --> Reviewed
  Reviewed --> [*]
```

## How much care

| Size of worst case | Care |
|---|---|
| Under $100 and reversible | Rule decides, weekly list |
| Under one month's budget | One-line proposal, owner taps |
| Larger, or irreversible | Full record, challenger, a night in between |
| Personal guarantee, purchase, hiring | All of it, plus outside professional advice |

"A night in between" is deliberate. No good company is lost in 12 hours, and most regret is made in the evening on a phone.

## Judging decisions, not results

A good choice can end badly. The review asks first whether the evidence and arithmetic were right at the time, then what happened. Mixing the two teaches superstition. After 30 decisions of a kind, results start to say something.

## Behaviour

Known traps, each with a mechanical guard:

| Trap | Guard |
|---|---|
| Falling in love with a deal | Walk-away price locked before the first offer |
| Sunk cost | Past spending hidden from the comparison |
| First number heard | The model values before the asking price is shown |
| Confirmation | Challenger writes first when the owner's note is enthusiastic |
| Fatigue | No more than five approvals of weight a week |

## Failure

A decision made outside the system, by phone for example, is entered within a day as "made outside". Hiding it would do more harm than the exception.
