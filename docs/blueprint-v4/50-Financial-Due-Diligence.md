# 50. Financial due diligence

> [Blueprint v4](README.md). Built today: nothing. Authority: professional review required.

## Principle

**Follow the cash, from outside records.** A seller controls the profit and loss statement. The seller does not control the bank's copy of the statements, the tax authority's transcript, the payroll processor's filings or what a customer says when asked.

## Proof of cash

```mermaid
flowchart LR
  BANK[Bank statements,<br/>read-only link or bank copy] --> POC{Proof of cash}
  TAX[Tax transcripts,<br/>with seller consent] --> POC
  BOOKS[Accounting export] --> POC
  PAY[Processor and payroll reports] --> POC
  POC -->|within 2%| OK[Verified]
  POC -->|difference| GAP[Unexplained item<br/>blocks the price]
```

| Test | Compares | Stop if |
|---|---|---|
| Revenue tie-out | Deposits by month against reported revenue, 24 to 36 months | Unexplained difference above 2% |
| Tax return reconciliation when authorized | Filed returns, obtained from the tax authority with the seller's signed consent, against the books | Books show profit the returns do not |
| Customer list tie-out | Invoices against deposits, by customer | Top customers cannot be matched to deposits |
| Payroll tie-out | Payroll filings against claimed staff | Staff paid outside payroll |
| Cut-off | Invoices and credits in the 60 days around each year end | Revenue pulled forward |
| Digit and pattern checks | Round numbers, duplicate invoices, new customers just before the sale | Used to choose samples, never as proof of fraud |

## Quality of earnings

Quality of earnings covers revenue recognition, customer profitability, expense normalization, working capital, outstanding debt, unrecorded liabilities, capital expenditure requirements and cash flow sustainability. The platform prepares the working file. A qualified accountant signs the report. Published price ranges for small deals run from about $8,000 to $50,000 ([document 112](112-Research-References.md), S6). Since 1 October 2026 the SBA requires a report on purchases of $3 million or more. The lender orders it, and it may not be prepared by or for the buyer or the seller (S1). So the platform's own work never replaces it. It lets the buyer walk away before paying for it.

Below that size the owner will be tempted to skip it. Do not. The same accountant can do a reduced scope: proof of cash, add-backs and working capital.

| Item | Method | Common finding |
|---|---|---|
| Working capital | Monthly average over 24 months sets the target | Seller collects early and pays late before closing |
| Unrecorded liabilities | Payments in the 90 days after each year end, tax notices, unused leave, deferred revenue, warranty | Customer prepayments spent by the seller |
| Customer profitability | Margin by customer after service time | The largest customer earns nothing |
| Capital expenditure | Asset list with ages | Three years of skipped replacement counted as profit |

## Where a language model may be used

It reads statements, contracts and returns into cited claims. It never adds up. Four of six leading models tested in 2026 invented figures when a document was incomplete ([document 112](112-Research-References.md), S9). So each extracted number keeps its page, box and quoted text, a second extraction by different means must agree, and totals are recomputed by ordinary code. A number without a location is dropped.

## Data room

Documents arrive with permission, into one bucket per deal, encrypted, with an expiry date taken from the confidentiality agreement. The pipeline is ingestion, malware scan, document classification, extraction, reconciliation, review. It lists missing documents, unanswered questions, inconsistent information and potential deal breakers, oldest first.

**A gap in the brief:** most confidentiality agreements restrict who may see the documents. Sending them to a model vendor may break the agreement. The deal record therefore states whether outside processing is allowed. If not, only local extraction runs.

## Handover to the human

Material legal, tax and financial findings need qualified professional review. The report separates what was proved, what was not, and what the seller declined to provide. A declined request is a finding.
