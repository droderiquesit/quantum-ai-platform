# 51. Commercial due diligence

> [Blueprint v4](README.md). Built today: nothing. Authority: customer contact needs seller and owner consent.

## The question

Will the customers still be there, paying the same, two years after the owner leaves?

## Tests

| Area | Evidence | Red flag |
|---|---|---|
| Customer concentration | Revenue by customer, three years | One above 20%, or five above 50% |
| Customer retention | Cohorts rebuilt from invoices, not from the seller's churn figure | Older cohorts shrink faster |
| Customer acquisition economics | Spend against new customers, by channel | Growth came from one channel or from the owner's friends |
| Pricing power | Price rises in the last three years, and who left | None ever tried |
| Sales pipeline | Stage history from the CRM, with ages | Deals older than twice the usual cycle |
| Market size, market growth | Counted from the bottom: number of buyers times what they pay | Only a purchased report supports it |
| Competitive position | Lost-deal reasons, job adverts, public prices | Nobody can say why customers choose this company |
| Brand reputation | Reviews over time, read for authenticity | A burst of praise before the listing |
| Threat of technological disruption | The $200 agent question in [document 47](47-Deal-Origination.md) | Customers already experiment with the substitute |

```mermaid
flowchart LR
  I[Invoices, 3 years] --> C[Cohorts and concentration]
  L[Lost deals, job adverts,<br/>public prices] --> P[Position]
  C & P --> Q[Questions for calls]
  Q --> K[Customer calls,<br/>seller agrees]
  K --> V{Would they stay?}
  V -->|yes| R[Revenue counted]
  V -->|no or unknown| X[Revenue cut, or stop]
```

## Concentration as arithmetic

In the [worked example](49-Business-Valuation.md) the largest customer is 18% of revenue. Losing it takes cash flow from $400,000 to $205,600. At the asking price the debt is then covered only 0.53 times and a $150,000 reserve lasts ten months. One phone call decides the investment. That is why customer interviews come before the final price and not after it.

## Customer calls

Sellers resist early contact, reasonably. The sequence is: anonymised customer data first; then, after a letter of intent, calls with the largest customers arranged by the seller; then signed renewals or an earnout tied to them. The platform drafts questions and records answers. The owner makes the calls.

Five questions carry most of the value:

1. What would you do if this company closed tomorrow?
2. Whom do you call when something breaks?
3. What did you last complain about?
4. Who else did you consider?
5. Is your contract up for review this year?

If the answer to the second is the owner's first name, the transition terms in [document 58](58-Transaction-Structuring.md) must keep that person involved, or the price falls.

## Market evidence the platform can gather alone

Public prices, job adverts, permits, government contract awards, review histories, web archive copies and filings by listed competitors. All of it is a permitted read. None of it proves demand by itself. It is used to find contradictions with what the seller says.

## Output

A one-page view: three reasons customers stay, three reasons they might leave, evidence label for each, and the revenue at risk in dollars. The figure feeds the stress cases directly.
