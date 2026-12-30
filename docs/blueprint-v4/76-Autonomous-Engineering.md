# 76. Autonomous engineering

> [Blueprint v4](README.md). Built today: coding agents in cloud sessions, 13 roles, 20 skills, seven required checks. Authority: branches only; merging by the owner.

## The organisation is one person and a queue

| Role | Who |
|---|---|
| Decides what and accepts | Owner |
| Writes | One coding agent at a time, two at most |
| Reviews | A second run that did not see the first one's reasoning |
| Judges | CI and the evaluation service |

A permanent autonomous engineering department would produce code all day. Code is a liability until used, and this repository has 1.4 million lines of proof.

## What gets improved, in order

| Target | Now |
|---|---|
| Source code, architecture | Remove, then simplify, then add |
| Data pipelines | Real sources |
| Testing | Faster gate for small changes |
| Operational efficiency, infrastructure | One host, restore |
| User experience | Inbox |
| Commercial capabilities | First paid report |
| Algorithms, AI models | Only with a failing measure |
| Business processes, portfolio company software | After a purchase |
| Development processes | Fewer rules and shorter instructions |

## Weekly rhythm for one developer on a phone

```mermaid
flowchart LR
  M[Monday: pick 3 tasks,<br/>each under a day] --> W[Agent works<br/>one task, one branch]
  W --> C[Checks and second review]
  C --> P[Owner reads a 10-line<br/>summary, merges or not]
  P --> W
  P --> F[Friday: use the product,<br/>write down what annoyed]
  F --> M
```

Friday is the important day. The platform has been built at length and never deployed for use.

## Priority

Economic value, technical feasibility, risk reduction and operating cost, in that order, with the score of [document 74](74-Capability-Expansion.md). Security defects and wrong money figures jump the queue.

## Debt

Counted, not lamented: lines without callers, functions over 200 lines in changed files, tests that have never failed, documents nobody opened. One item a week is paid off.

## Limits

An agent may not merge, deploy, change protected paths or open a second branch to escape a failed check. Three failed attempts end the task with a note. Existing guards stay as they are.

## Failure

Green checks and a wrong result. The remedy is a person using the feature the same day, and one acceptance example from real life in every task.
