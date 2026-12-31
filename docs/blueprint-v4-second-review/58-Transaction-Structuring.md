# 58 — Transaction Structuring

What exactly is bought, how the price is paid over time, and which clauses
move risk between buyer and seller. The financing rules and the stored
structure (`acq.structure`) are in [55](55-Acquisition-Financing.md); the
price is in [49](49-Business-Valuation.md); preparing to argue for terms is
in [59](59-Negotiation-Intelligence.md); the legal review is in
[54](54-Legal-Due-Diligence.md).

## 1. Verdict

- **Start from one plain structure and make every departure argue for
  itself.** For a first small purchase: buy the assets and not the company,
  one senior loan, a small seller note, a tenth of the price held back, a
  working capital target, and a written handover [A]. Class `ADD`, priority
  `P1` with the financing model of Phase 5.
- **Terms are price.** The platform compares offers by what the buyer pays in
  each case, never by headline. In the example of section 3.3 the offer with
  the higher headline costs 42,099 dollars less in the case that hurts [E].
- **A contingent payment is tested in the year it falls due.** That is a good
  year, and at the median deal a good year can pay about 6,661 dollars of it
  before coverage falls under the lender's floor [E, section 3.3]. Beside a
  programme loan it is prohibited, and a rebate from the seller does the same
  work (`R-61`).
- **Most of the brief's twelve structures do not fit a first purchase.** They
  are described so that a proposal to use one can be answered in a line.
- **Do not build** a contract generator, a clause library or a tax-driven
  search for structures. The output is a page of terms in plain words that
  counsel can start from.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| Escrow, indemnity, an earn-out, an asset purchase | — | Absent | A whole-word search of the code, scripts, portal and infrastructure finds none of them [V] |
| How the price is paid: bank, seller's note, note on standby, buyer's cash, investors, adding up to one | `Structure` in `backend/crates/services/qip-private-markets/src/valuation.rs` | IMPLEMENTED, TESTED | Working capital is one figure in the price, not a target with an adjustment |
| Mergers of listed companies, as an event on a holding | `backend/crates/libs/qip-market/src/corporate_action.rs` | IMPLEMENTED, TESTED | Cash or shares received per share held. Nothing about negotiating a private deal |
| An obligation with a due date and a stated consequence for missing it | `backend/crates/libs/qip-financial/src/cashflow.rs` | IMPLEMENTED, TESTED | Written for capital calls. The pattern for a seller note or an earn-out; the dates themselves go to the calendar of [41](41-Capital-Management.md) |

## 3. Design

### 3.1 From findings to terms

Each term answers a finding. A term with no finding behind it is noise in a
negotiation, and a finding with no term behind it is a risk the buyer keeps.

```mermaid
flowchart TB
    S["Valued deal and its open findings"] --> Q1{"Is there a contract, licence or lease that cannot move to a new owner?"}
    Q1 -->|"no"| AS["Buy the assets"]
    Q1 -->|"yes"| EQ["Buy the equity, with more held back"]
    AS --> Q2{"Does the business depend on the seller?"}
    EQ --> Q2
    Q2 -->|"yes"| TR["A longer handover by contract, 24 months at most, and more held back"]
    Q2 -->|"no"| Q3{"Do the sides disagree about one measurable fact in the future?"}
    TR --> Q3
    Q3 -->|"yes"| EO["With a programme loan: a rebate from the seller. Without one: a contingent part"]
    Q3 -->|"no"| FX["A fixed price"]
    EO --> R{"Do the rules of 55 pass with every payment at its largest?"}
    FX --> R
    R -->|"no"| B["Change the terms, or stop"]
    R -->|"yes"| C["Counsel and the accountant confirm, then the owner decides"]
```

### 3.2 What a holdback covers

If earnings turn out to be misstated, the buyer has overpaid by the multiple
times the shortfall. On the median deal of
[55](55-Acquisition-Financing.md), a tenth of the price is 42,099 dollars
[E]:

| Earnings misstated by | Overpaid | Share covered by a tenth held back |
|---|---|---|
| 10% | 42,099 | all of it |
| 20% | 84,197 | half |
| 30% | 126,296 | a third |

An indemnity beyond the money held back is a promise, worth what the seller
can still pay when it is called. The model counts it at zero.

### 3.3 Two offers for one business

An example on the same median deal, at the 10% rate of 55, with 90% of the
fixed part borrowed and the owner paid 80,000 dollars. The contingent part
is due only if earnings match the verified figure. The programme's own fee is
left out; it makes both offers worse (55, table 7). All [E].

| | Offer A | Offer B |
|---|---|---|
| Fixed price | 420,987 | 378,888 |
| Contingent part | none | 63,148 |
| Headline | 420,987 | 442,036 |
| Paid if earnings hold | 420,987 | 442,036 |
| Paid if earnings fall by a tenth | 420,987 | 378,888 |
| Cash a year after pay and debt, earnings hold | 15,837 | 21,845, before the contingent part |
| Cash a year after pay and debt, a tenth lower | 245 | 6,253 |
| Coverage in a good year, contingent part paid over three years | 1.26x | 1.01x, fails |

B costs more on average only if the chance that earnings hold is above two
in three, which makes it look the better offer. The business cannot pay it.
Over three years the contingent part leaves 796 dollars of each good year,
and coverage is far under the floor of 1.25x (`R-58`). Inside the floor the
business has 6,661 dollars a year beyond its loan, so a contingent part paid
over three years can be about 19,980 dollars and not 63,148. With the fee
borrowed at the highest rate allowed today it is 4,963 a year and about
14,890 in all. B is refused as written and offered again at that size.

**Beside a programme loan, B is not open at any size.** The agency prohibits a
price that depends on results. It allows the mirror image: a fixed price, and
a rebate from the seller if results fall short, which must pay down the loan
(`R-61`). That is the better trade for a company with debt. The buyer is helped
in the bad year and not charged in the good one. The seller's word is worth what
is held back, so the rebate is agreed no larger than the escrow. The example
above stands for a purchase with cash, with an ordinary bank loan, or on the
seller's own credit.

### 3.4 Versions

| Version | What is added |
|---|---|
| A | Terms as typed fields with a dollar effect; the default of section 1; the tables of section 5 as a checklist |
| B | Counsel's draft compared with the agreed page of terms, difference by difference; earn-out and escrow dates tracked after closing |
| C | Mergers of companies already owned ([64](64-Mergers-and-Acquisitions.md)) |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.acq.terms-modelled.v1` | `svc.acq.structuring` | term set id, deal id, version, structure id, findings answered, findings left open, largest total payment, verdict of 55 | `svc.acq.financing`, `svc.risk.challenge`, the memo |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/acq/deals/{id}/terms` | Every version of the terms, with what each answers | L1 | — |
| `POST /v1/acq/deals/{id}/terms` | Model a set of terms | L2 | kind of purchase, adjustments; dollar effects and open findings out |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `acq.term_set` | id, deal_id, version, structure_id, purchase_kind, adjustments, findings_answered, findings_open, largest_payment, counsel_review_id | `svc.acq.structuring` | confidential |

Counsel's answer uses the record of [57](57-Investor-Discovery.md). Dates
owed after closing use the obligation calendar of
[41](41-Capital-Management.md).

## 5. Brief coverage

What a structure usually does is general knowledge of the field [A]. The
effect column applies the read rules of [55](55-Acquisition-Financing.md):
1.25x coverage (`R-58`), 10% injection (`R-59`), and the rules on what a seller
may keep, be paid and do afterwards (`R-61`).

### 5.1 "Evaluate appropriate transaction structures"

| Structure | Who bears which risk | Fits a small deal when | Effect on the rules of 55 | Counsel confirms |
|---|---|---|---|---|
| Asset purchases | The seller keeps the company and its past; the buyer risks a contract that will not move | **The default** | `R-58` and `R-59` in full | Which liabilities follow the assets anyway; consents to assign |
| Equity purchases | The buyer inherits everything, known or not (`F27`) | A licence, lease or contract cannot be moved | The same | Indemnity strength; tax elections |
| Mergers | The survivor takes on all of both companies | Never as a first purchase | Outside the programme's ordinary case; ask the lender | Votes, filings, dissenters |
| Partial acquisitions | Shared; a minority holder has little control | Rarely: the owner wants a partner more than a business | `R-61` binds the seller. An outsider may buy under half on a buyout's terms; beyond that a first purchase's terms apply (`R-58`) | Information, veto and exit rights |
| Majority recapitalizations | The company carries the debt that pays the seller | Not at this size | `R-58`; `R-61` | The company's solvency after the payment |
| Management buyouts | The buyers know more than the seller; loyalty is divided | Only if the owner already works there | `R-58`: the same 1.25. Two years in the business make a buyer an insider | Duties of managers who are also buyers |
| Leveraged buyouts | The first dollar of any shortfall falls on thin equity | Always, in truth: the base case of 55 is one, at 90% debt | `R-58` sets the ceiling | Security and the guarantee |
| Seller-financed arrangements | The seller bears the credit risk; the buyer bears the balloon (`F19`) | The seller trusts the business enough to wait | On full standby it counts for at most half of the injection (`R-59`); otherwise it is debt under `R-58`. The programme may take it over after 36 months (`R-61`) | Ranking behind the bank; default terms |
| Earnouts | The seller bears the forecast; both bear the argument (`F30`) | One simple, auditable measure is in dispute | Prohibited beside a programme loan (`R-61`). Without one, counted at its largest | Definition, audit rights, what speeds it up |
| Rollover equity | Shared for as long as the seller holds | The seller is needed for years, not months | `R-61`: the seller guarantees the whole loan for at least two years, and many will decline [A] | Minority rights; tax treatment |
| Joint ventures | As the agreement says | Trying a partner before buying one | None: ownership does not change | Scope, deadlock, ending it |
| Staged acquisitions | The buyer learns before paying in full; control is unclear between steps | The seller wants to leave slowly | `R-61` while the seller holds. A step through a new company shared with the seller is not eligible | Price formula for the next step; death or illness between steps |

### 5.2 "Model" the terms around the price

| Term | How it is modelled | Who bears the risk without it | Default here | Effect on the rules of 55 | Counsel confirms |
|---|---|---|---|---|---|
| Purchase price adjustments | Each finding between offer and closing carries its effect on the governing price | The buyer | Always | A lower price lowers debt and injection; the structure is run again | The list of triggers; who settles a dispute |
| Working capital adjustments | A target, the average of the last twelve months; the difference is paid after closing | The buyer (`F28`) | Always | Cash needed on day one, outside `R-58` | The definition and the counting method |
| Escrow arrangements | Part of the price with a third party until a date | The buyer | A tenth for twelve months | None on `R-59`; the lender agrees to the holder | Release conditions |
| Indemnification requirements | Cap, floor and end date; valued at the escrow and no more | The buyer | Yes, backed by the escrow | Offsetting a claim against a standby note needs the lender's consent [A] | Cap, survival, fraud exception |
| Seller transition periods | A dated list of what is handed over: customers, suppliers, prices, access | The buyer (`F26`) | Three months present, then on call to one year | Advice under contract for 24 months at most; no share, office or job (`R-61`) | Status of the seller; promise not to compete |
| Management retention | Named people, the cost of keeping each, paid for staying | The buyer (`F25`) | Where one person holds customers or a licence | The cost lowers cash flow under `R-58` | What is enforceable where the business is |
| Financing contingencies | The offer lapses if no loan arrives on stated terms by a date | The buyer's deposit | Always, naming the rate above which `R-58` fails | Reads the rate table of 55 | Deposit terms |
| Closing conditions | A list of facts that must be true that day | Both | Always: leases, licences, key customers, no material change | The lender's own conditions are copied in | "Material change"; the last date |
| Post-closing obligations | One dated row each: notes, earn-out, releases, filings, handover | Whoever forgets | Always, in the calendar of 41 | End of the standby and of the seller's guarantee | Remedies for a missed one |

The defaults for size and length are assumptions [A]; `Q-271` asks for
practice at this size.

## 6. Controls and authorization

| Act | Level | Note |
|---|---|---|
| Model terms; compare offers; list what counsel must confirm | L2 | Confidential, one deal |
| Choose the terms | The owner | After the challenge of [85](85-Independent-Challenge.md) |
| Send terms; sign a letter or an agreement; pay a deposit | L5 | Protected ([86](86-Autonomy-Authorization.md)). For a binding agreement the platform prepares a summary of obligations and a list of concerns, never the signature |

If a rule of 55 is stale, terms can be modelled and no verdict is shown.

## 7. Cost and value

Arithmetic and one model call to phrase the page; counsel's cost is unknown
(`R-42`) and is a deal cost. The value is entering counsel's office with the
commercial questions settled, and catching the term that fails in a good
year. **Stop condition**: if the first three modelled deals all end on the
default, the comparison of structures is retired and the default becomes a
checklist.

## 8. Validation

- To write; none exists or has run:
  `two_offers_are_compared_by_case_and_not_by_headline`,
  `a_contingent_payment_is_tested_in_the_year_it_is_due`,
  `an_indemnity_is_valued_at_the_money_held_back`,
  `a_term_set_lists_every_finding_it_leaves_open`,
  `rollover_equity_adds_the_sellers_two_year_guarantee`,
  `a_rebate_is_worth_no_more_than_the_money_held_back`.
- The tables of sections 3.2 and 3.3 are the first fixtures.
- Mutation: test the contingent payment at its expected value instead of its
  largest, and the second test must fail.
- Measure: differences between the modelled terms and the signed ones, and
  whether each was foreseen.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| A structure is chosen for its cleverness | Terms nobody can administer after closing | The default, and one written reason per departure |
| Overpayment found after closing (`F15`) | A claim against a seller who has spent the money | Money held back, not promised back |
| Tax is ignored until late | The seller's price expectation moves by more than any term here | The accountant is asked before the letter, not after (`Q-270`) |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-268 | The agency allows a rebate from the seller tied to results (`R-61`). Does the chosen lender, and does it lower the payments or only shorten the loan? | Lender, asked by the owner | Phase 7 |
| Q-269 | Which liabilities would follow the assets in the owner's state and the target's sector? | Counsel | Phase 6 |
| Q-270 | What does an asset purchase change in tax for this buyer and for a typical seller? | Accountant | Phase 6 |
| Q-271 | How much is commonly held back, and for how long, at this size? The reviewed sources do not say (`R-15`) | Counsel or a broker, asked by the owner | Phase 5 |
