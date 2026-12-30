# 49. Business valuation

> [Blueprint v4](README.md). Built today: credit and covenant types for issuers; a reference model ships with this set. Authority: arithmetic only.

## The idea in one line

A small company is worth the lowest of three numbers: what similar ones sold for, what its verified cash can repay, and what it would cost to build. **The binding one is almost always the second.**

## A worked example

The company is invented. The rates and multiples are real and dated ([document 112](112-Research-References.md)). Rerun it with `python3 -I docs/blueprint-v4/tools/deal_model.py`.

| Line | USD |
|---|---:|
| Seller's discretionary earnings, as listed | 640,000 |
| Less add-backs with no evidence | -60,000 |
| Less a manager to replace the owner | -150,000 |
| Verified EBITDA | 430,000 |
| Less maintenance capital spending | -30,000 |
| Cash flow available for debt service | 400,000 |

| Test | Price, USD | Times verified EBITDA |
|---|---:|---:|
| Listing at 3.73x reported earnings | 2,387,200 | 5.55x |
| Most the bank test allows (1.25 cover) | 1,940,136 | 4.51x |
| Most this blueprint allows (1.50 cover) | 1,579,697 | 3.67x |
| Still 1.00 cover after revenue falls 20% | 1,020,669 | 2.37x |

An ordinary asking price at an ordinary multiple is 51% above what this blueprint would pay with bank debt. That gap is the main reason most searches should end without a purchase.

## Methods

| Method | Used for | Weight for a small company |
|---|---|---|
| Debt capacity (leveraged buyout valuation) | Maximum supportable purchase price | Highest: sets the ceiling |
| EBITDA multiples and seller discretionary earnings multiples | Market reference | High |
| Precedent transaction analysis | Market reference where the sale is documented | High when data exists |
| Discounted cash flow | Check on assumptions: which growth rate does the price imply? | Medium. Run it backwards, not forwards |
| Comparable company analysis | Only with a large discount for size and illiquidity | Low |
| Revenue multiples | Software with strong retention only | Low |
| Asset-based valuation, liquidation valuation | Floor, and lender recovery | Sets the downside |
| Replacement cost | The build alternative | Medium |
| Sum-of-the-parts valuation | Two or more distinct businesses | When it applies |
| Probability-weighted scenario valuation | Combines the scenarios below | Always |

Methods that disagree by more than 30% are shown as a disagreement, not averaged away.

## Inputs

Historical revenue, revenue growth, gross margin, operating margin, adjusted EBITDA, normalized EBITDA, free cash flow, working capital, accounts receivable, accounts payable, existing liabilities, capital expenditure, deferred revenue, customer acquisition costs, customer lifetime value, churn, recurring revenue, contract duration, management replacement costs, owner compensation, financial add-backs, debt-like obligations and cash conversion. Each is a `Claim` ([document 104](104-Event-Schemas.md)) with one of four labels:

| Label | Source | May support a price |
|---|---|---|
| Seller-reported financial information | Listing, seller's spreadsheet | For screening only |
| Independently verified financial information | Bank statement, tax transcript, customer confirmation | Yes |
| Estimated financial information | Benchmark, model | Range only |
| Platform assumptions | Stated by us | Must be listed beside the result |

An add-back is rejected until a document supports it. Seller-provided adjustments get no benefit of the doubt, because they are multiplied by the purchase multiple: one unproven $10,000 add-back costs $37,300 at 3.73 times.

## Outputs

Enterprise value, equity value (enterprise value less debt and debt-like obligations, plus surplus cash), estimated fair value range, maximum supportable purchase price, required equity, estimated financing requirement, expected acquisition expenses, working capital requirements and risk-adjusted economic value.

| Scenario | Rule |
|---|---|
| Conservative | Verified earnings, largest customer lost in year two, rates up two points, exit at one turn less than paid |
| Base | Verified earnings, no growth, exit at the multiple paid |
| Upside | Contracted improvements only. Shown, and excluded from the maximum price |

```mermaid
flowchart LR
  C[Claims with labels] --> N[Normalise earnings]
  N --> M1[Market multiples]
  N --> M2[Debt capacity]
  N --> M3[Cash flow, run backwards]
  M1 --> R[Range and disagreements]
  M2 --> R
  M3 --> R
  R --> P[Maximum price]
  X[Challenger] -. objections .-> R
```

## Validation

Value past transactions blind and compare with the real price. The stated 80% range should hold about 80% of the time. If it holds more often the ranges are too wide to be useful; less often, they are false comfort.
