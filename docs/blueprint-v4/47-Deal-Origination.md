# 47. Deal origination and screening

> [Blueprint v4](README.md). Built today: nothing. Authority: research only; contact needs the owner.

## Funnel

```mermaid
flowchart TB
  A[All listings from permitted sources] -->|dedupe, normalise| B[Candidates]
  B -->|knock-out rules| C[Screened in]
  C -->|desk valuation| D[Worth an owner's hour]
  D -->|owner requests information| E[Under NDA]
  E -->|verified earnings| F[Letter of intent]
  F -->|full diligence| G[Closed]
```

Planning figures, to be replaced by the platform's own counts: about 1 in 10 listings survives the rules, 1 in 5 of those survives a desk valuation, and the owner should expect to look at hundreds to close one. These are assumptions. The one outside anchor found is that roughly four in ten search funds that finish never buy a company at all ([document 112](112-Research-References.md), S5), and those are full-time searchers with backers.

## Criteria

Criteria are data, versioned, and written before the search. Every field the brief asks for exists: geography, industry, asking price, revenue, EBITDA, seller discretionary earnings, free cash flow, recurring revenue, growth, profit margins, employee count, management structure, customer concentration, owner involvement, remote operation, financing availability, seller financing, automation opportunities, technology compatibility.

| Profile | Revenue | Verified EBITDA | Purpose |
|---|---|---|---|
| Starter | $0.5m to $3m | $150k to $750k | The first purchase one person can finance and run |
| Platform | $3m to $10m | $0.75m to $2m | Second purchase, needs a hired manager |
| Ten million plus | $10 million or more in annual revenue | $1.5m or more | The dedicated search profile the brief requests |
| Bolt-on | Any size | Positive | Smaller companies with strategic acquisition or consolidation opportunities for an owned business |

**A caution about the ten-million profile.** At the average multiple for sales over $1 million, a company with $2 million of earnings costs around $7.5 million before fees. The largest SBA 7(a) loan is $5 million (S14). That deal needs investors or a large seller note, a hired chief executive, and a buyer with a record. The profile runs from day one for learning. It is not the first purchase.

## Knock-out rules

Deterministic, applied in this order, each with a written reason on the record:

1. Not lawful to own, licence cannot transfer, or a sanctioned party is involved.
2. Verified or claimed EBITDA after a replacement manager is zero or less.
3. One customer above 35% of revenue without a long contract.
4. Revenue fell more than 15% in each of the last two years.
5. The price cannot reach 1.25 debt cover under any structure in document 55.
6. The seller refuses tax returns or bank statements at the stage where they are normally given.
7. The business depends on a skill or licence only the owner holds.

## Score for what survives

```
score = cover margin          x 0.30   how far above 1.50 the base case sits
      + earnings quality      x 0.25   share of earnings already verified
      + owner independence    x 0.15
      + recurring revenue     x 0.15
      + improvement potential x 0.10   capped, and never part of price
      + fit with owner skill  x 0.05
```

Weights are a starting judgement. They are refitted only after 50 owner verdicts, and only if the refit predicts later verdicts better.

## Industries

First look: IT managed services, cloud consulting, software development, SaaS, cybersecurity services, data analytics, artificial intelligence services, technology consulting, business process outsourcing, infrastructure management, IT staffing, digital businesses, subscription businesses, remote service companies, recurring revenue businesses, and businesses that could benefit from AI automation.

**Challenge to this list.** Several of these are the businesses AI is most likely to shrink. An IT staffing or basic software shop bought in 2026 at four times earnings may not have those earnings in 2030. The screen therefore adds a question the brief omits: *would this company's customers still pay if a capable AI agent cost them $200 a month?* Unfashionable trades with physical work, permits or routes score better on it, so other industries stay in scope whenever the economic case is compelling.

## Done when

The same listing screened twice gives the same verdict and reasons, and every rejected listing can be searched by reason.
