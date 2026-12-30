# 10. Counterfactual intelligence

> [Blueprint v4](README.md). Built today: trade alternatives only, in `qip-twin`. Authority: advises.

## Three questions

1. *What would have happened if we had not acted?* Needed to credit an improvement.
2. *What happened to the ones we rejected?* Needed to tune the rules.
3. *What would have to be different for the answer to change?* Needed in every memo.

The third is the cheapest and most useful. The deal model can solve backwards: at which price, rate or customer loss does this verdict flip?

## Flip table, from the worked example

| Variable | Value now | Verdict flips at |
|---|---|---|
| Price | 2,387,200 asked | 1,579,697 for 1.50 cover |
| Price for the bank's 1.25 | 2,387,200 asked | 1,940,136 |
| Revenue after buying at the 1.50 price | 0% | A fall of about 12% takes cover to 1.00 |
| Replacement manager | $150,000 | No salary rescues the asking price: even at zero the cover is 1.42 |

The last two rows follow from the example's numbers: each 10% of revenue is worth $108,000 of cash, yearly debt service is $266,667 at the lower price and about $386,000 at the ask.

## Records of rejected options

[Document 73](73-Opportunity-Cost.md) defines the shadow record. The rule that keeps it honest is that all rejects enter, and the follow-up sample is drawn at random. A search that remembers only the missed winners teaches greed.

## Method for improvements

Before a change: write the expected path without it. After: compare with that path and with a group that did not get the change. The gap is the effect, with a range.

```mermaid
flowchart LR
  D[Decision] --> A[What we did]
  D --> B[What we did not do]
  A --> OA[Observed result]
  B --> OB[Later public facts,<br/>or a held-back group]
  OA & OB --> G[Difference, with range]
  G --> R{Rule still right?}
```

## Limits

Counterfactuals are never observed. For a rejected company we may learn only that it sold, not how it did. The record then says "unknown" and is counted as such. The existing trading twin stays as it is. Its method, replaying the same decision under other choices, is copied; its code is not forced onto companies.
