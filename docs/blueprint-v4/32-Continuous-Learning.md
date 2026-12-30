# 32. Continuous learning

> [Blueprint v4](README.md). Built today: test-then-train, drift detection, champion and challenger; data mostly synthetic. Authority: proposes; changes are authorized.

## The bottleneck is outcomes

The tree already has most of the machinery: trials counted, drift detected, champions compared. It lacks **real results to learn from**. One checked listing teaches more than another learning algorithm.

## Cycle

```mermaid
flowchart LR
  O[OBSERVE] --> G[DISCOVER<br/>KNOWLEDGE GAPS] --> C[COLLECT] --> V[VALIDATE] --> L[LEARN]
  L --> H[GENERATE<br/>HYPOTHESES] --> E[EXPERIMENT] --> S[SIMULATE] --> EV[EVALUATE]
  EV --> I[INDEPENDENTLY<br/>VERIFY] --> A[AUTHORIZE] --> D[DEPLOY]
  D --> M[MONITOR] --> ME[MEASURE] --> AD[ADAPT] --> O
```

| Stage | Who | Rule |
|---|---|---|
| Observe to validate | Code | Same path as all data |
| Learn, generate hypotheses | Model or person | Written before the test |
| Experiment, simulate, evaluate | Code | On data not seen in design |
| Independently verify | Separate role with its own data access | [85](85-Independent-Challenge.md) |
| Authorize | By level ([86](86-Autonomy-Authorization.md)) | Never the author |
| Deploy to adapt | Code | Reversible, watched 30 days |

## What it learns from

| Source | Teaches | Speed |
|---|---|---|
| Listing outcomes | Calibration, price reality | Weeks |
| Failed acquisition opportunities, missed opportunities | Knock-out rules | Months |
| Business acquisitions, portfolio company performance | Whether diligence predicted anything | Years, few |
| Successful investments, failed investments, financial losses | Little per case; needs many | Years |
| Software defects, operational failures, engineering improvements | Tests and checklists | Days |
| Market changes, scientific discoveries | Assumptions to refresh | Monthly |

Fast, cheap feedback is used to train habits for the slow and expensive kind.

## Capabilities

| Capability | State | Decision |
|---|---|---|
| Automated hypothesis generation | Partly | Keep, with a quota: ten per week |
| Experiment design, experiment tracking, reproducible research, dataset versioning | Built | Keep one registry |
| Negative result retention | Built | Keep |
| Champion/challenger testing | Built | Extend to prompts and rules |
| Independent replication | Missing | Second program, written from the description alone |
| Concept drift detection, model degradation detection | Built | Point at real data |
| Catastrophic forgetting prevention | n/a | Old test sets stay in the exam forever |

Improvements must work outside the training environment: on later data, on another source, or on another company. One of the three, stated beforehand.

## Failure

Learning the wrong lesson from three cases. Rules based on under 20 outcomes are marked provisional and may tighten limits but never loosen them.
