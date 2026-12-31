# 49 — Business Valuation

A comprehensive business valuation capability: what a business is worth to
this buyer, how sure anyone can be, and which of twelve methods deserve to
be run. The earnings that go in are verified in
[50](50-Financial-Due-Diligence.md); what the debt can carry is in
[55](55-Acquisition-Financing.md).

## 1. Verdict

- **For a small business bought with debt, the binding number is what the
  loan can carry, not what a cash-flow model says.** The valuation engine
  therefore reports two prices side by side: a fair value range from market
  evidence, and the maximum supportable purchase price from the financing
  engine. The lower one governs. Class `ADD`, priority `P1`.
- **One tenth of stated earnings failing to verify turns a deal that passes
  the lender's test into one that fails it** [E, computed in section 3.3].
  Verification is where the money is; method choice is secondary.
- **Every number carries one of four provenance classes, and arithmetic
  keeps the weakest.** A value built on seller-reported earnings is a
  seller-reported value, however sophisticated the model above it.
- **Three of the twelve methods carry a small-business valuation; four are
  checks; five are for other situations.** Running all twelve on every
  listing would produce twelve numbers and no more knowledge.
- **One piece of the repository values a company, since 2026-12-30.** The
  other files that say "valuation", over three hundred of them, are about
  traded instruments. The new screen answers the question this document puts
  first, what the debt can carry, and none of the twelve methods.

## 2. What exists today

| Thing | Path | State | Use here |
|---|---|---|---|
| Decimal money; exact arithmetic | `backend/crates/libs/qip-financial` | IMPLEMENTED, TESTED | Every figure |
| Statistics, distributions, simulation | `backend/crates/libs/qip-numerics`, `backend/crates/services/qip-simulation-engine` | IMPLEMENTED, TESTED | Scenario weighting; ranges |
| Dated marks on illiquid holdings | `backend/crates/runtime/qip-kernel/src/asset_class_registry.rs` | IMPLEMENTED, TESTED | The holder's view of a mark, not how to derive one |
| Evidence records | `backend/crates/libs/qip-evidence` | IMPLEMENTED, TESTED | Provenance |
| Claimed earnings less unsupported adjustments, less a paid manager and upkeep; the highest price at which both cover rules hold; a fee schedule with its source and its last valid day | `backend/crates/services/qip-private-markets/src/valuation.rs`, shown by `qip deal screen` | IMPLEMENTED, TESTED | `KEEP`: the start of `svc.acq.valuation`. It believes the figures it is given |
| Any of the twelve methods; a comparables set; a provenance class on each input | — | Absent | |

## 3. Design

### 3.1 From documents to a range

```mermaid
flowchart TB
    L["Listing: seller-reported figures"] --> F["Financial facts, each with provenance"]
    DOC["Tax returns, bank statements, ledgers from the seller"] --> F
    F --> N["Normalization: add-backs accepted only with a document"]
    N --> E["Earnings in three classes: verified, estimated, assumed"]
    COMP["Comparables: market reports with read dates"] --> M["Methods that apply to this case"]
    E --> M
    M --> R["Fair value range: conservative, base, upside"]
    E --> FIN["svc.acq.financing: maximum supportable purchase price"]
    R --> G{"Lower of the two governs"}
    FIN --> G
    G --> OUT["Valuation record: range, governing price, weakest provenance"]
    OUT --> CH["svc.risk.challenge"]
```

### 3.2 Provenance

The brief requires four classes to be kept apart. They are a field on every
financial fact, and the ordering is strict.

| Class | Meaning | Example | Rank |
|---|---|---|---|
| Independently verified financial information | Agrees with a document the seller does not control, or two documents that agree | Revenue that matches bank deposits and the filed tax return | 1, strongest |
| Estimated financial information | Derived by the platform from verified facts by a stated method | Working capital need from verified receivables and payables | 2 |
| Seller-reported financial information | Stated by the seller or broker, not yet checked | Earnings in a listing | 3 |
| Platform assumptions | Chosen by the platform or the owner | A discount rate; the owner's pay | 4, weakest for facts about the business |

Rules:

1. **Weakest input wins.** A derived number's class is the weakest class of
   its inputs. The memo shows the class beside every figure.
2. **The platform does not accept seller-provided adjustments without
   validation.** An add-back enters normalized earnings only with a document
   that shows the expense existed, was not needed to run the business, and
   will not recur. Otherwise it is shown and excluded.
3. **Verification never downgrades silently.** A figure that fails to verify
   keeps the seller's value beside the verified one, with the difference.

### 3.3 What verification is worth

Arithmetic over `tools/deal-inputs.json`, written by `bp4.py deal` and
checked by `bp4.py check`. Earnings and multiple are research row `R-13`
[V]; the unverified shares are a grid [A], because no base rate for failed
add-backs was found; the rate is illustrative (`R-40`) and the programme's
own fee is left out. With the fee and the highest rate allowed today, the
first row's price is 412,606 dollars and it fails as well
([55](55-Acquisition-Financing.md), table 7).

<!-- valuation:begin -->
Asking price: $420,987, which is 2.7 times stated earnings of $155,921. Financing as in [55](55-Acquisition-Financing.md): 10% equity, 10 years, 10% (illustrative), owner paid $80,000.

| Stated earnings that do not verify | Verified earnings | Value at the market multiple | Maximum supportable purchase price | Overpayment at the asking price | Coverage if bought at the asking price |
|---|---|---|---|---|---|
| 0% | $155,921 | $420,987 | $425,558 | $0 | 1.26x |
| 10% | $140,329 | $378,888 | $338,160 | $42,099 | 1.00x fails |
| 20% | $124,737 | $336,789 | $250,762 | $84,197 | 0.74x fails |
| 30% | $109,145 | $294,691 | $163,364 | $126,296 | 0.49x fails |
<!-- valuation:end -->

Reading it: at the asking price, a buyer who discovers after closing that a
tenth of the earnings were never there has overpaid by 42,099 dollars and
owns a business that covers its debt exactly once, with nothing left. The
maximum supportable purchase price falls faster than the market value
because the owner's pay and the lender's floor do not shrink with it.

### 3.4 Scenarios

The engine produces conservative, base and upside scenarios for every case.
They differ by what evidence they admit, not by optimism:

| Scenario | Earnings admitted | Multiple | Improvements |
|---|---|---|---|
| Conservative | Independently verified only | The lower of the market figure and the supportable multiple | None |
| Base | Verified and estimated | The market figure for the segment, with its read date | None |
| Upside | The base, plus seller-reported items with a plausible document trail | The same | None. Initiatives are kept out of every scenario by construction ([60](60-Business-Transformation.md) section 3.1) |

The purchase decision is made on the conservative scenario. The upside is
shown to explain what the seller believes.

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.acq.valuation-computed.v1` | `svc.acq.valuation` | deal id, valuation id, methods run, the range, governing price, weakest provenance, comparables read dates | `svc.acq.financing`, `svc.acq.pipeline` |
| `evt.acq.adjustment-decided.v1` | `svc.acq.valuation` | deal id, adjustment id, accepted or excluded, document reference, amount | `svc.acq.pipeline` |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `POST /v1/acq/deals/{id}/valuations` | Compute a valuation | L2 | methods, assumptions; valuation out |
| `GET /v1/acq/deals/{id}/valuations` | Valuations for a case, newest first | L1 | — |
| `GET /v1/acq/deals/{id}/facts` | Financial facts with provenance | L1 | period, line item |
| `POST /v1/acq/deals/{id}/adjustments` | Propose or decide an add-back | L2 to propose and to exclude; accepting needs a document reference | adjustment, document |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `acq.financial_fact` | id, deal_id, line_item, period, amount, provenance, document_ref | `svc.acq.valuation` | confidential |
| `acq.adjustment` | id, deal_id, kind, amount, status, document_ref, reason | `svc.acq.valuation` | confidential |
| `acq.valuation` | id, deal_id, scenario, method, low, high, governing_price, weakest_provenance | `svc.acq.valuation` | confidential |
| `acq.comparable` | id, segment, measure, value, source, read_at | `svc.acq.valuation` | internal |

## 5. Brief coverage

### 5.1 The twelve methods

| Method | Role for a small business | When it is run | What it needs that is usually missing |
|---|---|---|---|
| Seller discretionary earnings multiples | Primary | Always, for owner-operated businesses | Verified earnings; a current multiple for the segment (`R-13`) |
| EBITDA multiples | Primary above about a million dollars of earnings | When a manager, not the owner, runs it | A market multiple for the size band (`R-14`) |
| Leveraged buyout valuation | Primary, as the supportable price | Always when debt is used | The lender's actual terms (`R-40`) |
| Revenue multiples | Check | Always, as a sanity check (`R-13` gives 0.7) | Nothing; weak on its own |
| Comparable company analysis | Check | When listed peers exist | Peers are far larger; a size discount is a judgement |
| Precedent transaction analysis | Check | When transaction data is licensed | Private deal data is paid and thin |
| Asset-based valuation | Check, and a floor | Asset-heavy businesses | An appraisal |
| Discounted cash flow | Situational | Contracted recurring revenue with history | A defensible forecast; without one it is assumptions compounded |
| Liquidation valuation | Situational | Distress; the lender's downside | An appraisal at forced-sale values |
| Replacement cost | Situational | The build-or-buy comparison ([70](70-Business-Creation.md)) | A costed plan to rebuild the cash flow, including time |
| Sum-of-the-parts valuation | Situational | Businesses with separable lines | Segment financials sellers rarely keep |
| Probability-weighted scenario valuation | Situational | Binary risks: a contract renewal, a licence | Probabilities with any basis |

### 5.2 What is analyzed

Each item is a typed line in `acq.financial_fact`. `Verified from` names the
independent document.

| Item | Why it matters | Verified from |
|---|---|---|
| Historical revenue | The base of everything | Bank deposits; filed returns |
| Revenue growth | Direction, and whether it is price or volume | Period statements |
| Gross margin | Pricing power | Cost records; supplier invoices |
| Operating margin | Efficiency after overheads | Statements against returns |
| Adjusted EBITDA | The seller's view of earnings | The adjustments schedule, line by line |
| Normalized EBITDA | The platform's view | Only documented adjustments |
| Free cash flow | What can actually service debt | Cash statements; bank records |
| Working capital | Cash the buyer must supply on day one | Aged balances over twelve months |
| Accounts receivable | Whether revenue turns into cash | Aging report; collections in the bank |
| Accounts payable | Hidden borrowing from suppliers | Aging report; supplier statements |
| Existing liabilities | What comes with the business | Lien searches; loan statements |
| Capital expenditure | Earnings that are really maintenance | Asset register; invoices |
| Deferred revenue | Cash received for work not yet done; a liability to the buyer | Contracts; billing records |
| Customer acquisition costs | What growth costs | Marketing spend against new customers |
| Customer lifetime value | Whether acquisition pays | Cohort revenue |
| Churn | The leak under the growth | Customer lists across periods |
| Recurring revenue | What a lender values | Contracts and billing, not labels |
| Contract duration | How far revenue is promised | The contracts, including change-of-owner clauses |
| Management replacement costs | The salary the seller did not pay themselves | Market pay for the role |
| Owner compensation | The largest add-back, and the most abused | Payroll and returns |
| Financial add-backs | The gap between reported and adjusted | Each one, with its document |
| Debt-like obligations | Leases, unpaid taxes, accrued leave, earn-outs owed | Agreements; filings |
| Cash conversion | Earnings that never become cash are not earnings | Earnings against operating cash flow over three years |

### 5.3 What is calculated

| Output | Definition | Class it can reach |
|---|---|---|
| Enterprise value | The value of the operating business regardless of how it is financed | That of its earnings |
| Equity value | Enterprise value less debt and debt-like obligations taken on, plus cash acquired | The weaker of earnings and liabilities |
| Estimated fair value range | Conservative to upside, from the methods that apply | Shown per scenario |
| Maximum supportable purchase price | The highest price at which coverage holds on verified historical cash flow after the owner's pay | Verified, given the lender's terms |
| Required equity | The injection, a tenth of every cost and not of the price alone (`R-59`), plus reserves not financed | Estimated |
| Estimated financing requirement | Price plus costs plus working capital, less equity | Estimated |
| Expected acquisition expenses | Diligence, quality of earnings (`R-19`), legal (`R-42`), the programme's fee (`R-56`), a lender's own fees (`R-40`) | Assumed until quoted |
| Working capital requirements | The peg: normal working capital the seller should leave, and the shortfall | Estimated |
| Risk-adjusted economic value | The base value weighted by the chance of closing and of the first two years going to plan, less the cost of trying | Assumed; shown with its inputs |

## 6. Controls and authorization

| Act | Level |
|---|---|
| Read documents the owner supplied; compute | L2 |
| Accept an add-back | L2 with a document reference; otherwise excluded |
| Change a method's assumptions | L3, recorded, with the old and new result |
| State a value to anyone outside | L5: the owner; a platform valuation is not an appraisal and says so on its face. The lender orders its own and may not use one made for the buyer (`R-60`) |

Documents from a seller arrive under a confidentiality agreement the owner
signed. They are classified confidential at intake, stored encrypted, read
only by a model tier accepted for that class (`OD-12`), and deleted on the
terms of the agreement.

## 7. Cost and value

The methods are arithmetic. The cost is reading documents: less than a cent for
a listing, and about 9 dollars to read 2,000 pages twice in diligence [E]
([50](50-Financial-Due-Diligence.md) section 7). Value: section 3.3. An error of one tenth in earnings is worth more
than the platform costs in a year at any scenario in
[93](93-FinOps.md).

## 8. Validation

- `bp4.py check` proves the table in section 3.3 equals its inputs.
- `a_derived_number_carries_the_weakest_provenance_of_its_inputs`,
  `an_add_back_without_a_document_is_excluded_from_normalized_earnings`,
  `the_governing_price_is_the_lower_of_fair_value_and_supportable_price`,
  `the_conservative_scenario_admits_only_verified_earnings`,
  `a_statement_that_does_not_reconcile_is_rejected_not_repaired`.
- Extraction accuracy is measured on a private set of statements with known
  answers before any extracted figure is used.
- After the fact: valuations are compared with the prices at which watched
  listings actually sold, where that becomes known.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| Precision theatre: a range to the dollar on unverified inputs | False confidence | Provenance beside every figure; ranges, not points |
| A stale multiple | Systematic over- or under-valuation | Comparables carry read dates; older than a quarter is flagged |
| A model misreads a scanned statement | A wrong fact | Reconciliation: totals must add, periods must tie, or the document is rejected |
| Anchoring on the asking price | The range drifts toward it | The valuation is computed before the asking price is shown to the reviewer agent |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-39 | Which licensed source of private transaction multiples, if any, is worth its price? | A value-of-information trial ([22](22-Value-of-Information.md)) | Phase 5 |
| Q-40 | What discount should apply for owner dependence, and can it be estimated from outcomes rather than asserted? | Research, once outcomes exist | Phase 6 |
