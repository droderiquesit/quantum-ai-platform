# 55. Acquisition financing

> [Blueprint v4](README.md). Built today: covenant types for issuers (`qip-financial`); a reference model ships with this set. Authority: modelling only; every application is the owner's.

## The rule that decides most deals

At the current ceiling rate of 10.25% over ten years, one dollar of yearly cash flow carries $4.99 of debt at 1.25 cover and $4.16 at 1.50. Asking prices for companies over $1 million averaged 3.73 times seller earnings, and those earnings usually still have to pay a manager. The two facts together mean that **a typical listing cannot carry a typical loan**. Finding the exceptions is the job.

## The same company, six ways

From `tools/deal_model.py`. Company invented, rules and rates dated in [document 112](112-Research-References.md). Cash flow is $400,000. Worst stress is revenue down 20%.

**At the asking price, $2,387,200**

| Structure | Total need | Debt | Buyer cash | Investor equity | Monthly debt service | Cover | Worst stressed cover |
|---|---:|---:|---:|---:|---:|---:|---:|
| Conventional, 10% buyer cash | 2,677,474 | 2,409,726 | 267,747 | 0 | 32,179 | 1.04 | 0.48 |
| 5% buyer cash, 5% seller note on full standby | 2,677,474 | 2,543,600 | 133,874 | 0 | 32,179 | 1.04 | 0.48 |
| Bank 65%, seller note 25%, cash 10% | 2,658,297 | 2,392,467 | 265,830 | 0 | 33,104 | 1.01 | 0.46 |
| Seller-financed 60%, cash 40% | 2,612,200 | 1,567,320 | 1,044,880 | 0 | 23,655 | 1.41 | 0.65 |
| Investor-backed: bank 50%, investors 45%, buyer 5% | 2,646,941 | 1,323,471 | 132,347 | 1,191,123 | 17,673 | 1.89 | 0.87 |
| All equity | 2,612,200 | 0 | 2,612,200 | 0 | 0 | n/a | n/a |

**At the most this blueprint pays, $1,579,697**

| Structure | Total need | Debt | Buyer cash | Investor equity | Monthly debt service | Cover | Worst stressed cover |
|---|---:|---:|---:|---:|---:|---:|---:|
| Conventional, 10% buyer cash | 1,849,000 | 1,664,100 | 184,900 | 0 | 22,222 | 1.50 | 0.69 |
| 5% buyer cash, 5% seller note on full standby | 1,849,000 | 1,756,550 | 92,450 | 0 | 22,222 | 1.50 | 0.69 |
| Bank 65%, seller note 25%, cash 10% | 1,836,024 | 1,652,422 | 183,602 | 0 | 22,864 | 1.46 | 0.67 |
| Seller-financed 60%, cash 40% | 1,804,697 | 1,082,818 | 721,879 | 0 | 16,343 | 2.04 | 0.94 |
| Investor-backed: bank 50%, investors 45%, buyer 5% | 1,828,699 | 914,349 | 91,435 | 822,914 | 12,210 | 2.73 | 1.26 |
| All equity | 1,804,697 | 0 | 1,804,697 | 0 | 0 | n/a | n/a |

Even at the lower price, no structure with 10% down survives a 20% revenue fall on cash flow alone. It survives on reserves, for a time. That is what a 1.50 rule buys: 1.09 cover after a 10% fall, where the asking price gives 0.76.

## Low or zero personal cash

**Is it genuinely feasible?** Sometimes low, almost never zero.

- An SBA-backed first purchase needs at least 10% of the project cost as equity. Secondary sources agree that seller notes on full standby, other standby debt and minority investors together may cover at most half of it. The buyer brings the rest, 5% or more, from funds that are not borrowed (S2).
- In the example 5% is $92,450 to $133,874, plus living costs, plus money already spent on deals that died.
- Owners of 20% or more normally give an unlimited personal guarantee. **Low cash is not zero financial risk. It is a small deposit on a large personal debt.** The model prints the guarantee exposure beside the cash figure, always.

A structure that reaches zero by hiding a side loan from the lender, inflating the price, or calling a loan a gift is loan fraud. The engine has no field for it. It does not conceal liabilities, misrepresent finances, misstate equity contributions or circumvent lender requirements.

## Rules in force, checked 2026-12-30

| Rule | Value | Source |
|---|---|---|
| Cover ratio, first purchase | 1.25 on past earnings. Forecast improvements do not count | S1 |
| Cover ratio, expansion in the same six-digit industry code | 1.15 | S1 |
| Quality of earnings report | Purchases of $3 million or more, ordered by the lender | S1 |
| Independent valuation | Every purchase. A price above it must come from cash equity or a standby note | S1, S2 |
| Citizenship | All direct and indirect owners and guarantors must be US citizens or nationals living in the US | S1 |
| Largest 7(a) loan | $5 million | S14 |
| Highest variable rate over $350,000 | Prime plus 3 points: 10.25% at prime 7.25% | S12 |
| Upfront fee, fiscal 2027 | 3.5% of the guaranteed part up to $1 million, 3.75% above | S13 |

These came from law-firm and lender summaries. The official text was not read. Each is stored with its source and a check date, and a figure older than 90 days blocks a financing memo until it is checked again.

## Sources of money

| Option | Fits | Cost and catch |
|---|---|---|
| Conventional commercial loans | Hard assets, strong borrower | Cheaper; more equity |
| SBA acquisition financing where eligible | First purchase | Rules above, personal guarantee |
| Seller financing, seller notes | Almost every small deal | Also a test: a seller who refuses any note is telling you something |
| Earnouts | Disagreement about the future | Dispute risk. Lender rules may bar them; ask first |
| Seller equity rollover | Seller stays useful | Governance terms needed |
| Private credit, mezzanine financing, subordinated debt | EBITDA above about $2 million | Expensive; covenants |
| Search fund capital, private equity sponsorship, independent sponsor financing, family office investment, strategic investors, equity partnerships, co-investment structures, joint ventures | Price above what debt can carry | Dilution, control terms, securities law |
| Asset-based lending, receivables financing, equipment financing, acquisition lines of credit | Assets that can be pledged | Balance moves with the assets |
| Revenue-based financing | Software with steady receipts | High implied rate |
| Management buyout financing | Team already runs it | Retention risk removed, price often lower |

## Calculated for every structure

Purchase price, enterprise value, buyer equity, external investor equity, senior debt, subordinated debt, seller financing, earnout obligations, financing fees, closing expenses, working capital, cash reserves, interest expense, monthly debt payments, annual debt service, debt service coverage ratio, leverage ratio, covenant headroom, ownership dilution, investor distributions, personal guarantee exposure, refinancing requirements, break-even cash flow and downside liquidity.

Scenarios always run: conventional acquisition, seller-financed acquisition, low buyer-capital acquisition, investor-backed acquisition, independent sponsor acquisition, mixed debt and equity acquisition, all-equity acquisition, and acquisition followed by refinancing.

**Refinancing is never a rescue.** A structure that works only if it is refinanced fails.

## Stress, and what gets rejected

| Scenario | Cash flow | Cover at the ask | Cover at the 1.50 price | Months a $150,000 reserve lasts at the ask |
|---|---:|---:|---:|---:|
| Base, verified | 400,000 | 1.04 | 1.50 | no shortfall |
| Revenue down 10% | 292,000 | 0.76 | 1.09 | 19.1 |
| Revenue decline of 20% | 184,000 | 0.48 | 0.69 | 8.9 |
| Customer loss, the largest | 205,600 | 0.53 | 0.77 | 10.0 |
| Increased interest rates, 3 points | 400,000 | 0.92 | 1.33 | 50.0 |
| Higher expenses, fixed costs up 8% | 328,000 | 0.85 | 1.23 | 31.0 |
| Revenue down 10% and rates up 2 points | 292,000 | 0.70 | 1.01 | 14.2 |

Delayed growth costs nothing, because no growth was assumed. Failed integration is modelled as the fixed-cost case for 12 months. Unexpected capital requirements are drawn from the reserve.

A structure is rejected if any of these holds:

1. Base cover on verified earnings is below 1.50.
2. Cover after a 10% revenue fall is below 1.00.
3. Reserves plus undrawn credit last under 12 months in the worst single stress.
4. The personal guarantee exceeds the loss number the owner set in writing.
5. It depends on unsupported growth assumptions or a refinancing.

In the example, the 1.50 price passes rules 1 and 2. In the worst stress its yearly shortfall is about $82,700, so a $150,000 reserve lasts about 22 months and rule 3 passes. The asking price fails all three.

```mermaid
flowchart TB
  E[Verified earnings] --> D[Debt capacity at 1.50]
  D --> S[Try each structure]
  S --> T[Stress each one]
  T --> G{Five rejection rules}
  G -->|any fails| N[Rejected, with the rule named]
  G -->|all pass| M[Memo for the owner and the lender]
```
