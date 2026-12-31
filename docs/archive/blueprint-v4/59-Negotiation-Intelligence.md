# 59. Negotiation support

> [Blueprint v4](README.md). Built today: nothing. Authority: drafting for the owner only.

## What it does

Before a conversation it writes one page. After it, it records what was said and what changed. It does not negotiate.

## The page

| Part | Content |
|---|---|
| Walk-away price | The maximum supportable purchase price, fixed before the first offer. Raising it needs new verified facts |
| Opening offer | With the three facts that justify it |
| Seller objectives | Price, speed, staff, legacy, tax, certainty, each with evidence or marked as a guess |
| Trades | What is cheap for us and valuable to them |
| Our best alternative | The next deal in the pipeline, valued. Without one the page says so in red |
| Identified risks | Each with the term that covers it |
| Questions | Five, open |

Inputs are verified business valuation, financial performance, identified risks, market conditions, seller objectives, financing constraints, alternative transactions and the walk-away price.

```mermaid
flowchart LR
  V[Verified value] --> W[Walk-away price, locked]
  S[Seller's aims, with evidence] --> P[Three packages of equal cost]
  R[Risks found] --> P
  W --> P
  P --> O((Owner talks))
  O --> N[Notes, new facts]
  N -->|verified| V
  N -->|only words| P
```

## Price is one term of eight

Many owners who built a company over decades care about who runs it, whether staff stay and how certain the closing is. A fully financed buyer who can close in 60 days can win at a lower price. The page always offers three packages of equal cost to the buyer and different shape: higher price with a long note, lower price in cash, and a middle price with a consulting period.

## Protection against ourselves

The strongest pressure to overpay arrives after $40,000 of diligence. Three controls:

1. Money already spent is shown on a separate line and excluded from every comparison.
2. The walk-away price is locked in the event log with a date.
3. The challenger ([document 85](85-Independent-Challenge.md)) writes the case for stopping at each stage, from the same evidence.

## Why no agent negotiates

Speaking for the owner can bind the owner. A model can be talked into things by text written for that purpose, and the seller's messages are untrusted input. An agent that reads them and also sends offers breaks the separation in v14.0 invariant I15. The value lies in preparation, which carries no such risk.

## Records

Offers, counter-offers, reasons and dates go into the deal record. After ten deals, won or lost, the platform compares first offer, final price and later performance. Ten is too few for statistics. It is enough to notice that the owner always concedes the working capital target.

## Honesty rules

Drafts never invent a competing bidder, a false deadline or a reason that is not true. This is Lock 1. It is also practical: small markets have few brokers, and they talk.
