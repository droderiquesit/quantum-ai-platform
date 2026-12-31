# 43. Financial execution

> [Blueprint v4](README.md). Built today: simulated broker and exchange; no named broker for orders. Authority: paper orders only; money moves by hand.

## Nothing here moves money

This document exists to say what is **not** built and what would have to be true first.

| Act | Today | Gate |
|---|---|---|
| Paper order | Platform | None |
| Real order | Not possible: the trading loop accepts only the simulator ([02](02-Existing-Architecture-Audit.md)) | Door 3 (v14.0 §59) |
| Paying a bill | Owner, in the bank's app | Stays there |
| Receiving a customer payment | Owner's payment provider | Door 1 |
| Transfer between accounts | Owner | Door 4, not recommended |
| Loan application, purchase | Owner and professionals | Never automated |

## Payment proposals

The useful middle step is a list: payee, amount, reason, due date, matching invoice, and whether the bank details changed since last time. The owner pays by hand. **A changed bank account number is confirmed by phone on a known number**, since that single fraud empties small companies.

```mermaid
sequenceDiagram
  participant I as Invoice
  participant P as Platform
  participant O as Owner
  participant B as Bank app
  I->>P: read, matched to order
  P->>P: duplicate? new bank details? over budget?
  P->>O: proposal with flags
  O->>B: owner pays
  B-->>P: monthly statement, read-only file
  P->>P: matched, or open item
```

## If Door 3 ever opens

Requirements are in v14.0 §48 and §59. This review adds four:

1. The order process holds the only broker credential, with trading permission and **no withdrawal permission**.
2. Limits also set at the broker, by the owner, in the broker's own screens.
3. The first month trades at the smallest size the broker allows, whatever the model says.
4. A dead man's rule: with no owner sign-in for seven days, no new orders.

## Execution quality

For patient monthly trades, limit orders near the middle of the spread and avoiding the open and close are enough. Advanced routing is not useful at this size. The existing edge cells were designed for a speed this platform cannot reach from rented hosting and does not need.

## Failure

An order's answer never arrives: ask the broker by the order's unique key and never resend blindly. Books and broker differ: stop, and a person looks. Both are handled in the simulator already.
