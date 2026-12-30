# 51 — Commercial Due Diligence

Whether the customers will still be there, and still paying, once the seller
has gone. The engine, the data room, the registers and the rule on
professionals are in [50](50-Financial-Due-Diligence.md); lawful public
sources are in [14](14-Global-Data-Intelligence.md).

## 1. Verdict

- **At this size the commercial question is the customer list, not the
  market.** In the worked example, losing one customer worth a tenth of
  revenue leaves the business unable to pay both its owner and its bank
  [E, section 3.2]. No market report changes that sum. Class `ADD`, priority
  `P1`, Phase 6.
- **One export answers most of it.** Revenue by customer by month gives
  concentration, retention, growth, price against volume and season. It is
  used only after its totals tie to the bank.
- **The reason for sale is a claim and is tested like one.** It is stored as
  seller-reported until the record agrees with it.
- **"Can revenue be increased?" is answered from what customers did, or with
  "not shown".** The answer goes to [60](60-Business-Transformation.md) as a
  candidate. It never reaches the base value.
- **Do not build**: a market-size model, a competitor database, a review
  scraper, a sentiment score or a customer-survey tool. Do not buy a market
  report for a deal near the median.

## 2. What exists today

Searched across the whole repository outside this folder, without regard to
case: "customer concentration", "customer retention", "customer churn",
"sales pipeline", "market size" and "pricing power" match no file [V].
"Cohort" matches groups of agents and of cells, not of customers. `TESTED`
means a test exists; none was run here.

| Thing | Path | State | Use here |
|---|---|---|---|
| Typed relations: customer, supplier, competitor | `backend/crates/services/qip-world-model/src/relationship.rs` | IMPLEMENTED, TESTED | The shape of a link between two companies, with a source. No revenue share |
| Supply links as shares, with bounded effects | `backend/crates/services/qip-twin/src/business.rs` | IMPLEMENTED, TESTED | How a loss travels along links; fractions only, no money |
| Name resolution | `backend/crates/services/qip-entity-resolution` | IMPLEMENTED, TESTED | One customer billed under three spellings is one customer |
| Licence check before a public source is read | `backend/crates/services/qip-data-finder/src/admission.rs` | IMPLEMENTED, TESTED | A competitor's public page passes the same gate |
| Customer revenue, retention, price or pipeline analysis | — | Absent | |

## 3. Design

### 3.1 The evidence, cheapest first

```mermaid
flowchart TB
    EX["Revenue by customer by month, from the seller"] --> TIE{"Totals tie to the bank?"}
    TIE -->|"no"| BACK["A finding: back to the reconciler"]
    TIE -->|"yes"| KEY["Names resolved, then replaced by keys"]
    KEY --> CON["Concentration"]
    KEY --> RET["Retention by year of first sale"]
    KEY --> PV["Price against volume"]
    CON --> DEBT["Coverage with the largest customer gone"]
    RET --> CALL["Questions for the owner's calls"]
    PV --> CALL
    DEBT --> FND["Findings: price, terms, or dead"]
    CALL --> FND
    PUB["Public facts on the trade and the area"] --> FND
```

| # | Evidence | Cost | What it settles |
|---|---|---|---|
| 1 | Three years of revenue by customer by month, one export from the billing system | One request | Concentration, retention, growth, season |
| 2 | Its totals against the bank and the statements ([50](50-Financial-Due-Diligence.md) section 3.3) | Arithmetic | Whether the export is real |
| 3 | Contracts or standing orders of the five largest customers, with their payment terms | Reading | How long revenue is promised, whether a sale ends it ([54](54-Legal-Due-Diligence.md)), and how long growth would wait for its cash ([63](63-Business-Scaling.md)) |
| 4 | The customers who left, and where they went | One question, checked against the export | Whether the seller's account matches the record |
| 5 | Area and trade statistics; new registrations in the trade | Free to read [A] | Whether the trade is growing or crowding |
| 6 | Calls to a few of the largest customers | The owner's time, and the risk of alarming them | Whether they mean to stay |

Calls come last on purpose: after a letter of intent, with the seller's
written consent, made by the owner (`Q-235`). A customer who hears of the sale
from a stranger may leave before it happens [A].

### 3.2 What one customer is worth to the debt

The example of [55](55-Acquisition-Financing.md): earnings of 155,921
dollars, owner's pay of 80,000, debt service of 60,084, so 15,837 is left.
Revenue is implied at 601,410 dollars, the price over the average revenue
multiple of 0.7 (`R-13`). How much of a lost customer's revenue was profit is
a grid [A], because fixed costs stay when a customer goes. All results [E].

| Share of revenue lost | 30% of it was profit | 50% of it was profit | 70% of it was profit |
|---|---|---|---|
| 5% | 1.11x; 6,815 left | 1.01x; 801 left | 0.91x; 5,213 short |
| 10% | 0.96x; 2,206 short | 0.76x; 14,234 short | 0.56x; 26,262 short |
| 20% | 0.66x; 20,248 short | 0.26x; 44,304 short | below zero; 68,361 short |

Every cell is under the lender's floor of 1.25x (`R-02`), whose margin here is
816 dollars a year before the programme's own fee and nothing after it. So the question is not whether a large customer is a
risk, but who carries it: a lower price, or a part of the price that is paid
only while the customer stays ([58](58-Transaction-Structuring.md)). The
largest share is also the input of limit `EL-09`
([42](42-Financial-Risk.md)).

### 3.3 Why are they selling?

| Stated reason | Agrees with it | Calls it into question |
|---|---|---|
| Retirement | A long-standing registration; steady accounts | Revenue turning down in the last four quarters; a recent large loan or lease |
| Another venture | A non-compete accepted without argument [A] | The new venture is in the same trade |
| Partners parting | Changes in the filed ownership | An open dispute ([54](54-Legal-Due-Diligence.md)) |
| Health or family | Recorded as "personal"; no detail is asked or stored | — |
| None given | — | Asked again; silence is a finding |

One test costs nothing: what the seller will put at stake. A seller who
carries a note on standby loses money if the story is false, and a refusal is
worth a question [A] (`R-05`).

### 3.4 Can revenue be increased?

| Claim | Evidence that counts | Evidence that does not |
|---|---|---|
| Prices are too low | The last price rise, and who left after it | The seller's opinion |
| More buyers exist | Enquiries turned away, with dates | A market-size figure |
| Present customers would buy more | Requests recorded in the job or order system | A cross-selling plan |
| A new area or channel would work | A sale already made there | A map |

Version A does all of the above by export, arithmetic and the owner's calls.
Version B reads the same figures from an owned company
([62](62-Portfolio-Company-Operations.md)). Version C may license market data
when a named decision needs it ([22](22-Value-of-Information.md)).

## 4. Contracts

Findings and questions use the records of [50](50-Financial-Due-Diligence.md).
This document adds one path and one table, and no event.

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/acq/deals/{id}/customers` | Concentration, retention, and price against volume | L1 | window; figures by key, never by name |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `acq.customer_revenue` | deal_id, customer_key, month, amount, document_ref | `svc.acq.diligence` | confidential; personal where the customer is a person |

## 5. Brief coverage

What to expect at the median size is [A].

| Item | The question | Evidence | At the median size, expect |
|---|---|---|---|
| Market size | Is there room for the present revenue, not for a dream of it? | Census and business-pattern counts by trade and area | It decides nothing: the business serves a sliver of one area |
| Market growth | Is the trade shrinking? | The same series over ten years | A shrinking trade lowers the price; a growing one does not raise it |
| Customer concentration | What happens to coverage when the largest leaves? | Section 3.2 | The most likely potential deal breaker here |
| Competitive position | Why do customers choose this business, and whom did the lost ones choose? | Lost customers; public prices; the owner's calls | Location, habit and the seller's name |
| Pricing power | Did a price rise ever stick? | The export: price against volume | No rise in years, which is a finding and a chance |
| Sales pipeline | What is already sold and not yet billed? | Signed work with dates | None is kept. Recorded as unknown, not as zero and not as the seller's estimate |
| Customer retention | Of the customers of three years ago, who still buys? | Retention by year of first sale | The figure the seller has never computed |
| Brand reputation | What do customers say when the seller is not asking? | Reviews the owner reads and extracts ([14](14-Global-Data-Intelligence.md)); public complaint records | The seller's personal reputation, which may not transfer |
| Customer acquisition economics | What does one more customer cost, and does it pay back? | Marketing spend against new customers | Referrals, so no figure; growth by advertising is unproven |
| Threat of technological disruption | What would these customers use instead? | What the lost ones bought; which paid tasks software now does | Slow for work done on site, fast for documents, content and code |

The two questions [45](45-Private-Equity-Architecture.md) sends here are
answered in sections 3.3 and 3.4.

## 6. Controls and authorization

| Act | Level |
|---|---|
| Compute over the export; draft questions for a call | L2 |
| Read a competitor's public page | L1, where a licence record allows it ([24](24-Data-Governance.md)) |
| Contact a customer, a supplier, a competitor or the seller | L5: the owner; for customers, with the seller's written consent |
| Pose as a customer, or hide who is asking | Never |

Customer names stay in the raw document. Tables, prompts and memos carry a
key and a share. If the customer is a person, the row is personal data and is
deleted with the case (`Q-138`).

## 7. Cost and value

- **Cost**: one request, arithmetic, tokens for a few contracts, a handful of
  calls. No data is bought.
- **Value**: section 3.2. In its last column a tenth of revenue is worth 42,099
  dollars of earnings a year, as much as the buyer's whole injection [E].
- **Stop the case** when the seller will not show revenue by customer, when
  the export does not tie, or when the largest customer's departure breaks
  coverage and the seller will not share that risk.
- **Stop the analysis** when one customer already decides the answer. More
  charts do not change it.

## 8. Validation

- `a_customer_export_that_does_not_tie_to_revenue_is_not_used`,
  `concentration_is_computed_on_resolved_customers_not_on_invoice_names`,
  `an_absent_pipeline_is_recorded_as_unknown_not_as_zero`,
  `no_customer_name_appears_outside_the_raw_document`.
- Mutation: splitting one planted customer into three spellings must leave
  the concentration figure unchanged. If the resolver is bypassed, the test
  fails.
- After a purchase: the ten largest customers twelve months later, against
  what the findings said of each.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| Related customers look separate | Concentration is hidden | Resolution, then one direct question to the seller |
| A call alarms a customer | The loss it was meant to rule out | Late, few, with consent, by the owner |
| The largest customer leaves after closing (`F22`) | Section 3.2 | Part of the price contingent on it; reserves |
| Public facts on a small private rival are thin | A confident paragraph with nothing behind it | "Unknown" is an accepted answer |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-234 | What share of revenue in one customer ends a case for this owner, and above what share must part of the price depend on that customer staying? | Owner, with counsel | Phase 6 |
| Q-235 | How many customers may be called before signing, at what point, and in whose presence? | Owner; the seller, in each case | Phase 6 |
