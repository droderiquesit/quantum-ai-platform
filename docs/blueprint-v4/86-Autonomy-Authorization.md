# 86. Autonomy and authorization

> [Blueprint v4](README.md). Built today: six trading autonomy levels, operator identity on changes. Authority: this document proposes the map; the owner sets it.

## Five levels

| Level | What | Examples | Approval |
|---|---|---|---|
| 1 Observation | Autonomous monitoring, discovery, research and analysis | Read listings, compute, forecast | None; budget caps |
| 2 Experimentation | Isolated development, simulations, prototypes and model evaluation within approved resource budgets | Branch, sandbox | None; budget caps |
| 3 Low-risk automation | Independently validated and reversible activities: documentation, additional tests, approved software maintenance, nonfinancial bug fixes, preapproved data feed repairs, routine infrastructure recovery, approved account maintenance | Parser repair | Class switched on by the owner after 20 clean cases |
| 4 Controlled production changes | Independent authorization for material production changes, significant functionality and external integrations | New source, release | Owner, tap |
| 5 Protected activities | Table below | Letter of intent | Owner, fresh passkey on the exact text, and usually a professional |

The product today works at levels 1 and 2 only.

## Level 5, explicit human authorization

| Group | Activities |
|---|---|
| Money | Live financial execution; increased financial exposure; financial account creation; financial transfers; new spending authority |
| Borrowing and investors | Loan applications; financial guarantee obligations; investment solicitation; investor commitments |
| Companies | Business acquisitions; business sales; letters of intent; binding agreements; material employment decisions |
| The rules | Security policy changes; agent permission changes; changes to governing objectives; changes to independent evaluation controls; removal of emergency shutdown mechanisms |

For the first three groups the platform **does not carry out the act even after approval.** It prepares, and the owner does it in the bank, with the lawyer or at the table. The approval is a record of intent.

## Relation to v14.0's doors

| Door | Covers | State |
|---|---|---|
| 1 Earn | Sending offers, taking payment | Closed |
| 2 Books and taxes | Accountant, filings | Closed |
| 3 Trade | Real orders | Closed |
| 4 Move money | Transfers | Closed |
| 5, proposed here | Buying or selling a company | **Never opens to the system.** Exists so that nobody opens it by accident under another name |

Accepting any of this needs an owner decision and an accepted decision record. This document changes nothing by itself.

## How an approval works

```mermaid
stateDiagram-v2
  [*] --> Proposed
  Proposed --> Challenged
  Challenged --> Waiting: shown with worst case first
  Waiting --> Approved: passkey on text hash
  Waiting --> Refused
  Waiting --> Expired: 72 hours
  Approved --> Used: once
  Approved --> Withdrawn: owner, any time before use
  Expired --> [*]
  Refused --> [*]
  Used --> [*]
  Withdrawn --> [*]
```

**Silence is never consent.** An approval covers one act, one amount, one text. A changed text needs a new one.

## Agents cannot increase their own authority

Three walls: role files are outside agents' merge rights; the gateway reads limits from a copy signed by the owner; and any attempt is logged and suspends the role. Loosening takes effect after 24 hours, tightening at once.

## Approval fatigue

At most five weighty approvals a week. More means that the levels are wrong or too much is being attempted. Approving in under ten seconds raises a gentle question on the monthly page.
