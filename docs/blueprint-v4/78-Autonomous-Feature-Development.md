# 78. Autonomous feature development

> [Blueprint v4](README.md). Built today: feature and slice skills in the repository. Authority: drafts on a branch.

## From annoyance to feature

```mermaid
flowchart LR
  S[Signal: manual step,<br/>request, abstention] --> P[One-paragraph proposal]
  P --> O{Owner: worth it?}
  O -->|no| N[Closed with reason]
  O -->|yes| A[Acceptance example<br/>from real data]
  A --> B[Build behind a switch]
  B --> T[Owner uses it, 2 weeks]
  T -->|used| K[Switch removed]
  T -->|not used| D[Code deleted]
```

## Proposal format

What hurts, how often, for whom. What changes for them. Smallest version. What it costs to build and keep. Which measure moves. What gets removed. Six lines; longer ones are returned.

## Where ideas come from

| Source | Trust |
|---|---|
| The owner doing the same thing three times | High |
| A paying customer | High |
| Abstentions and missing data | High |
| Competing products | Medium |
| A model asked for ideas | Low; at most three a month reach the owner |

## Size

One task fits one agent session and one review on a phone: under 400 changed lines, tests included. Larger work is cut by user-visible result, not by layer. A slice that only adds types for later is refused. That habit produced unused crates.

## Quality bar

Acceptance example passes, screen checked at phone width, failure shown in plain words, event recorded, cost measured, help text one sentence long. New outside calls and new authority need their own approval.

## Kill rule

A feature not opened for 60 days is proposed for deletion with its code, tests and documents. Exceptions are safety functions, which are tested instead of used.

## Challenge

Agents are eager builders and poor judges of need. So the agent that proposes does not score, and the one that builds does not decide whether it is finished.
