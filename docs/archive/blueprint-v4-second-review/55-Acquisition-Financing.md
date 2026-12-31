# 55 — Acquisition Financing

How a purchase could be paid for, computed rather than asserted, and what
each structure costs the owner if the business does worse than hoped.
Valuation is in [49](49-Business-Valuation.md); lenders are in
[56](56-Lender-Discovery.md); investors in
[57](57-Investor-Discovery.md); the terms of a deal in
[58](58-Transaction-Structuring.md).

## 1. Verdict

- **At the median business for sale, the arithmetic just fails.** At the
  market's average multiple, with the smallest permitted equity and 80,000
  dollars a year for the owner, the loan is covered 1.26 times at a 10%
  rate, against a floor of 1.25. That leaves out the programme's own fee.
  With the fee borrowed, at the highest rate a lender may charge today, it is
  1.23. The price would have to be 412,606 dollars and not 420,987, or the
  owner would have to live on 78,458. At 12% it fails without the fee, and at
  100,000 dollars of pay it fails at every rate tested [E, section 3.2].
- **Low cash in is not low risk.** The structure with the least buyer cash,
  21,049 dollars, carries the largest personal guarantee, 378,888 dollars.
  Where the business's own assets do not cover the loan, the lender must take
  the buyer's home as well (`R-62`). The platform reports all three together,
  always.
- **Zero personal cash is not available under the lending programme** for a
  first purchase. At least half of the tenth must be money nobody expects
  back from the business: savings, a gift, or a personal loan repaid from
  other income (`R-59`). Outside the programme it exists only where investors
  supply the equity and own most of the business, or a seller finances
  everything, and the model shows what each costs.
- **The second purchase is easier than the first.** A company held for two
  full fiscal years that buys another in its own trade needs cover of 1.15,
  and the lender may ask for no cash (`R-58`, `R-59`). On the same business
  that is worth 35,879 dollars of price [E]. It is a reason to hold one
  company well first, and no reason to buy two.
- **The brief's ten-million-dollar profile needs other people's money.** At
  the reported multiple the price is 5.8 to 11.6 million dollars, the
  programme loan stops at 5 million (`R-08`), and up to 5.4 million more must
  be found beyond the minimum equity [E].
- **Nothing that borrows is built until `OD-02` is decided.** A calculator is
  not a loan, and the first one arrived on 2026-12-30. v14.0's Lock 2 forbids debt
  the owner is personally liable for, its rule of zero forbids loans at the
  start, and its section 47.1 lets a small business be bought only from 250,000
  dollars of capital. Programme lending requires a guarantee (`R-62`). Class
  `ADD`, priority `P1` for the model, `P2` for anything that touches a lender.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| Decimal money, exact arithmetic | `backend/crates/libs/qip-financial` | IMPLEMENTED, TESTED | The type every figure below uses when built |
| Capital envelopes for strategies | `backend/crates/services/qip-capital` | IMPLEMENTED, TESTED | Not about debt |
| Commitments, capital calls and dated marks for fund interests | `backend/crates/libs/qip-financial/src/asset_class.rs`, the kernel's asset-class registry | IMPLEMENTED, TESTED | Holding a fund interest, not buying a company |
| A covenant type: a ceiling or a floor, contractual or assumed, with its headroom and state | `backend/crates/libs/qip-financial/src/credit.rs` | IMPLEMENTED, TESTED | Written for credit the platform holds, not for a loan the owner owes. Reuse the type |
| Yearly debt service, its cover, a guaranty fee by band, a seller's note paid or on standby, and six bad cases | `backend/crates/services/qip-private-markets/src/valuation.rs`, `loan.rs` | IMPLEMENTED, TESTED | The start of `svc.acq.financing`. The lending terms are data with a source and a last valid day. The committed ones came from a second-hand account, and its own backlog (`BL-019`) waits for the agency's text. That text was read later the same day and agrees with them (`R-56`, `R-65`). Not in the committed terms: the cases where the fee is waived, the higher guaranteed share of a loan up to 150,000 dollars (`R-08`), and the rules of section 3.3 |
| A month-by-month schedule, a covenant on what the owner owes, a personal guarantee as an obligation | — | Absent | A search of the code finds a guarantee only among the words a draft may not contain [V] |
| The deal model behind section 3.2 | `tools/bp4.py`, `tools/deal-inputs.json` | A review artefact in Python | The specification by example for what `qip-private-markets` still lacks. The two were written apart and agree to the cent on 27 deals (section 8) |

## 3. Design

### 3.1 The financing engine

`svc.acq.financing` is the financing intelligence engine: it evaluates how
to finance each potential business acquisition. It takes a valued deal and
returns every structure that survives the rules, each with its numbers, its
stress results and its exposure. It is deterministic code. A model may say where
each term stands in a term sheet, and code reads it there. It never computes a
ratio and never decides eligibility.

```mermaid
flowchart TB
    V["Valued deal: verified earnings, price range"] --> G["Generate structures from the option set"]
    E["Eligibility facts: derived values only, from OD-03"] --> G
    R["Programme rules, each with source and read date"] --> G
    G --> C["Compute the 24 quantities per structure"]
    C --> F1{"Coverage at historical cash flow at least the floor?"}
    F1 -->|"no"| X["Rejected, with the reason"]
    F1 -->|"yes"| S["Stress: seven conditions"]
    S --> F2{"Survives without new money, with reserves?"}
    F2 -->|"no"| X
    F2 -->|"yes"| L2{"Personal guarantee within the owner's written cap?"}
    L2 -->|"no"| X
    L2 -->|"yes"| OUT["Ranked structures with exposure shown first"]
    OUT --> CH["svc.risk.challenge"]
    CH --> OWN["Owner: any application is an L5 act"]
```

Rules of the engine:

1. **Historical cash flow only** for the coverage test: the last full fiscal
   year, or the average of the last two (`R-58`). A projection, or a saving
   the platform plans to make later, may be shown, labelled, and never used
   to pass.
2. **The owner is paid first in the model.** Coverage is computed after a
   stated owner's pay or manager's cost. A structure that passes only at
   zero pay is rejected.
3. **Every rule carries its source and the date it was read.** A rule older
   than ninety days is re-read before a structure that depends on it is
   shown as viable. This is how the brief's instruction to validate current
   eligibility requirements and financing terms using authoritative sources
   is held. The first reading is done, in the agency's own text of
   2026-10-01 (`R-58` to `R-65`).
4. **Exposure is the first column the owner sees**, ahead of return: buyer
   cash, the guaranteed amount, and the cash left in the worst stress.
5. **A structure that needs growth to work is rejected.** So is one that
   leaves less than the stated months of debt service in reserve.
6. **The lender's floor is not the owner's.** 1.25 decides whether a structure
   may be shown. The owner's own margin, 1.50 to start [A], decides whether a
   memo may say pursue ([42](42-Financial-Risk.md), `EL-04`). The first review
   proposed it, and the example for the screen on `main` already uses it [V].
   The owner may change it between cases and never during one (`Q-380`).

### 3.2 The model, on a median business

The tables are arithmetic over `tools/deal-inputs.json`, written by
`bp4.py deal` and checked by `bp4.py check`. Earnings, multiple, coverage
floors, equity share, term and loan cap are research rows [V]. **The rates in
the first six tables are a grid for sensitivity, not quotes.** The last two
use the highest rate the programme allows today and its fee (`R-54` to
`R-56`). What a lender would quote this owner is not known (`R-40`). The
owner's pay and the scenario shares are assumptions [A]. No figure describes
a real business.

<!-- dealmodel:begin -->
| Item | Value | Basis |
|---|---|---|
| Seller's discretionary earnings | $155,921 | R-13 median cash flow, second quarter 2026 |
| Purchase price at 2.7 times earnings | $420,987 | R-13 average cash-flow multiple |
| Equity injection at 10% | $42,099 | R-59; a tenth of every cost of the purchase, and here only of the price |
| Senior loan at 90% | $378,888 | the remainder |
| Term | 10 years, level monthly payments | R-65, the longest the programme allows for a purchase without real estate |

| Rate (illustrative) | Monthly payment | Annual debt service | Coverage if the owner is paid $60,000 | Coverage if the owner is paid $80,000 | Coverage if the owner is paid $100,000 |
|---|---|---|---|---|---|
| 8% | $4,597 | $55,163 | 1.74x | 1.38x | 1.01x fails |
| 10% | $5,007 | $60,084 | 1.60x | 1.26x | 0.93x fails |
| 12% | $5,436 | $65,231 | 1.47x | 1.16x fails | 0.86x fails |
| 14% | $5,883 | $70,594 | 1.36x | 1.08x fails | 0.79x fails |

| Rate (illustrative) | Largest annual debt service at 1.25x | Largest loan | Maximum supportable purchase price | As a multiple of earnings |
|---|---|---|---|---|
| 8% | $60,737 | $417,168 | $463,520 | 2.97 |
| 10% | $60,737 | $383,002 | $425,558 | 2.73 |
| 12% | $60,737 | $352,782 | $391,980 | 2.51 |
| 14% | $60,737 | $325,982 | $362,202 | 2.32 |

| Earnings decline | Earnings | Coverage | Cash left after the owner's pay and the debt | Result |
|---|---|---|---|---|
| 0% | $155,921 | 1.26x | $15,837 | holds |
| 10% | $140,329 | 1.00x | $245 | covenant breach, still pays |
| 20% | $124,737 | 0.74x | -$15,348 | cannot pay both |
| 30% | $109,145 | 0.49x | -$30,940 | cannot pay both |

| Scenario | Buyer cash | Outside equity | Senior debt | Seller note | Year-one debt service | Coverage | Cash to equity after pay and debt | Personally guaranteed |
|---|---|---|---|---|---|---|---|---|
| Conventional acquisition | $105,247 | $0 | $315,740 | $0 | $62,900 | 1.21x | $13,021 | $315,740 |
| Seller-financed acquisition | $84,197 | $0 | $0 | $336,789 | $67,093 | 1.13x | $8,828 | none assumed |
| Low buyer-capital acquisition | $21,049 | $0 | $378,888 | $21,049 on standby | $60,084 | 1.26x | $15,837 | $378,888 |
| Investor-backed acquisition | $21,049 | $105,247 | $294,691 | $0 | $46,732 | 1.62x | $29,189 | $294,691 |
| Independent sponsor acquisition | $4,210 | $164,185 | $252,592 | $0 | $50,320 | 1.51x | $25,601 | none assumed |
| Mixed debt and equity acquisition | $42,099 | $63,148 | $252,592 | $63,148 | $56,157 | 1.35x | $19,764 | $252,592 |
| All-equity acquisition | $420,987 | $0 | $0 | $0 | $0 | no debt | $75,921 | none assumed |
| Acquisition followed by refinancing | $84,197 | $0 | $0 | $336,789 | $85,869 | 0.88x | -$9,948 | none assumed |
| — after refinancing at the end of year 3 | — | — | $155,072 | $0 | $24,591 | 3.09x | $51,330 | $155,072 |

| Earnings margin (illustrative) | Earnings | Price at 5.8 times | Programme loan cap | Minimum 10% equity | Still to fund | Debt service on the capped loan | Coverage before any other debt |
|---|---|---|---|---|---|---|---|
| 10% | $1,000,000 | $5,800,000 | $5,000,000 | $580,000 | $220,000 | $792,904 | 1.26x |
| 15% | $1,500,000 | $8,700,000 | $5,000,000 | $870,000 | $2,830,000 | $792,904 | 1.89x |
| 20% | $2,000,000 | $11,600,000 | $5,000,000 | $1,160,000 | $5,440,000 | $792,904 | 2.52x |

| The base deal, owner paid $80,000 | Rate | Fee added to the loan | Loan | Annual debt service | Coverage | Dollars a year above the 1.25x floor | Highest price that passes | Highest price at the owner's own margin, 1.50x, at the rate a loan of that size allows |
|---|---|---|---|---|---|---|---|---|
| As in the tables above | 10% | $0 | $378,888 | $60,084 | 1.26x | $816 | $425,558 | $354,632 |
| At the highest rate allowed today, fee waived | 10.25% | $0 | $378,888 | $60,716 | 1.25x | $27 | $421,134 | $329,965 |
| At the highest rate allowed today, fee borrowed | 10.25% | $8,701 | $386,719 | $61,970 | 1.23x fails | -$1,542 | $412,606 | $323,284 |

| The same earnings and pay, at 10.25% with the fee borrowed | Cover asked for | Cash in | Highest price that passes | As a multiple of earnings |
|---|---|---|---|---|
| A first purchase | 1.25x | 10% | $412,606 | 2.65 |
| A later one, by a company already owned, in its own trade | 1.15x | 10% | $448,485 | 2.88 |
| The same, where the lender asks for no cash | 1.15x | 0% | $402,709 | 2.58 |
<!-- dealmodel:end -->

What the tables say:

- **Table 2.** The business pays the bank or the owner. At the median size
  it rarely pays both with room to spare.
- **Table 3.** The most this buyer could pay and still pass is 2.3 to 3.0
  times earnings, depending on the rate. The market's average is 2.7
  (`R-13`). An average deal at an average price is at the edge of what the
  rules allow.
- **Table 4.** The structure breaches its coverage at a 10% decline and
  cannot pay both the owner and the bank at 20%.
- **Table 5.** More equity from others raises coverage and cuts the
  guarantee, at the cost of ownership. The seller note on a five-year term
  falls short by 9,948 dollars a year, and the programme may take it over only
  after 36 months in place and current (`R-61`). The buyer must find 29,845
  dollars [E] before the bet on a lender can even be placed.
- **Table 6.** A company with ten million dollars of revenue is a different
  kind of transaction: investors, a sponsor structure and professional
  advisers, not a small loan.
- **Table 7.** Two facts the other tables leave out. The most a lender may
  charge on this loan today is 10.25%: a prime rate of 7.25% plus 3 points
  (`R-54`, `R-55`). And the programme takes 3% of the part it guarantees,
  which may be paid from the loan (`R-56`, `R-65`). Together they turn 816 dollars
  a year above the floor into 1,542 below it. The fee is waived on a loan of
  up to 700,000 dollars to a manufacturer, to the food trades the notice
  lists and to a business in a rural area. The same deal then passes, by 27
  dollars. An address can be worth 8,528 dollars of price, so the platform
  asks for it before it rejects a case.
- **The last column of table 7.** At the owner's own margin of 1.50 the most to
  pay is 323,284 dollars. That is 2.1 times earnings, and 23% under the price of
  the median deal [E]. A deal at the market's average multiple fails it, and
  that is what a margin is for. The loan is then under 350,000 dollars, where a
  lender may charge 11.75% and not 10.25% (`R-55`), so a smaller loan costs more
  for each dollar.
- **Table 8.** The same business is worth more to a company that already owns
  one in its trade, because less cover is asked of it. The conditions: two
  full fiscal years under the same owners, all of the other company, the same
  four-digit industry group, and, for the row without cash, a business that
  stays liquid with a net worth that is not negative (`R-58`, `R-59`). In that
  row the whole price and the fee are borrowed, under a guarantee.

### 3.3 What the rulebook changes

The agency's own text was read on 2026-12-30. It confirms every figure above.
It also holds rules that no summary had mentioned, and each changes a design
that would otherwise look finished.

| The rule | What it changes here |
|---|---|
| The lender must take the equity in property the buyer owns alone, and consider property held with a spouse, wherever the business's assets do not cover the loan. Equity under a quarter of the property's value is left alone (`R-62`) | A service business owns little that counts, so a buyer with a home should expect a claim on it. The memo says so in the line under the guarantee. `OD-02` is a decision about a house |
| A spouse's shares count with the buyer's (`R-62`) | Splitting the shares does not avoid the guarantee. Whoever would sign is asked first (`Q-93`) |
| Every owner must be a citizen or national living in the country, however small the share (`R-63`) | One co-owner can end the loan. Eligibility is asked before the first hour of modelling (`OD-03`) |
| The tenth is a tenth of all costs, not of the price (`R-59`) | Each 10,000 dollars of costs adds 1,000 to the cash and 9,000 to the loan. A required report the buyer has paid for counts toward the cash |
| The lender orders the valuation, and the debt may not pass it (`R-58`, `R-60`) | The platform's value decides what to offer. The lender's decides what can be borrowed. A gap between the two is paid in cash |
| The seller leaves: up to 24 months of advice under contract, no job and no share (`R-61`) | The handover of [61](61-Post-Acquisition-Planning.md) is a contract with an end date |
| No price that depends on results (`R-61`) | An earn-out and a programme loan exclude each other. A rebate from the seller is allowed and must pay down the loan ([58](58-Transaction-Structuring.md)) |
| Only the last full year, or the last two, count (`R-58`) | Improvements the platform would bring afterwards carry none of the loan. They are upside and never the case |
| A buyer who could pay, or whom a bank would lend to anyway, is turned away. So is a business whose control lies with a manager, or with an investor who does not guarantee (`R-64`) | Savings can end a case as surely as debts can. And no design in which a parent or a platform runs the company at its own discretion can be financed this way ([67](67-Holding-Company-Management.md)) |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.acq.structure-evaluated.v1` | `svc.acq.financing` | deal id, structure id, the computed quantities, pass or reject with reason, rule versions used | `svc.acq.pipeline`, `svc.risk.challenge` |
| `evt.acq.rule-reread.v1` | `svc.acq.financing` | rule id, source, read date, changed or unchanged | `svc.acq.pipeline` |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `POST /v1/acq/deals/{id}/structures` | Evaluate structures for a deal | L2 | option set, owner's pay, reserve months; structures out |
| `GET /v1/acq/deals/{id}/structures` | The evaluated structures | L1 | — |
| `GET /v1/acq/financing-rules` | The programme rules in force, with sources and read dates | L1 | — |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `acq.financing_rule` | id, programme, rule, value, source, read_at | `svc.acq.financing` | internal |
| `acq.structure` | id, deal_id, shares, terms, computed quantities, verdict, reason | `svc.acq.financing` | confidential |
| `acq.stress_result` | structure_id, condition, coverage, cash_left, verdict | `svc.acq.financing` | confidential |

## 5. Brief coverage

### 5.1 The twenty-two financing options

`Guarantee` says whether the owner is normally personally liable, which is
what `OD-02` turns on. Facts are [V] only where a research row is cited;
the rest is general knowledge of the field [A], to be confirmed with a
lender or counsel before use.

| Option | What it is | Guarantee | Fits this owner when | Version |
|---|---|---|---|---|
| Conventional commercial loans | A bank loan without a government guaranty; more equity, shorter term | Usually | There is collateral or a long record | B |
| SBA acquisition financing where eligible | A guaranteed loan of up to 5 million dollars (`R-08`), 10% injection (`R-59`), 1.25 coverage on historical cash flow (`R-58`) | Yes, and the buyer's home where assets fall short (`R-62`) | Eligibility holds (`R-63`, `R-64`, `OD-03`) and `OD-02` allows it | A, modelled |
| Seller financing | The seller is paid over time | Negotiated | The seller trusts the buyer and wants a higher price | A, modelled |
| Seller notes | The instrument of seller financing; on full standby it can count toward half the injection (`R-59`). The programme may take it over after 36 months (`R-61`) | Negotiated | Alongside a programme loan | A, modelled |
| Earnouts | Part of the price depends on later results. Prohibited beside a programme loan (`R-61`) | No | Buyer and seller disagree about the future, and the programme is not used | A, modelled as a contingent liability |
| Seller equity rollover | The seller keeps a share. Under the programme that is a partial buyout, and a seller left with under 20% guarantees the whole loan for at least two years (`R-61`) | The seller's | The seller's knowledge is the business | B |
| Private credit | Non-bank lenders at higher rates | Varies | The deal is too large or unusual for a bank | C |
| Search fund capital | Investors fund a search and then a purchase; about 58% of searchers ever acquire (`R-16`), 48% in a recent cohort (`R-17`) | No | The owner will operate full time | B, research |
| Private equity sponsorship | A fund buys; the owner is a minority partner or manager | No | The target is far above the owner's means | C |
| Independent sponsor financing | The sponsor finds the deal and raises equity for it; common terms in `R-18` | Sometimes | The ten-million-dollar profile | B, research |
| Family office investment | Patient equity from one family | No | A relationship exists | C |
| Strategic investors | A company invests for its own reasons | No | The target matters to their business | C |
| Equity partnerships | A co-owner brings cash or skill | Shared | A named partner exists | B |
| Mezzanine financing | Subordinated debt with an equity feature | Rarely | Earnings are several million dollars | C |
| Asset-based lending | A line against receivables and inventory | Often | The target has such assets | B |
| Equipment financing | A loan secured on equipment | Often | The target is equipment-heavy | B |
| Receivables financing | Selling or borrowing against invoices | Often | Working capital, not the purchase | B |
| Revenue-based financing | Repayment as a share of revenue | Rarely | Recurring revenue with high margins | B |
| Acquisition lines of credit | A committed line for several purchases | Yes | A roll-up is under way | C |
| Management buyout financing | The existing managers buy, with any of the above | Varies | The owner is already inside the company | C |
| Joint ventures | A shared entity for one purpose | Per agreement | A partner holds something essential | C |
| Co-investment structures | Investing beside a sponsor in one deal | No | As a passive use of capital ([66](66-Private-Equity-Fund-Investing.md)) | C |

The engine evaluates combinations of financing sources, not single options:
a structure is a set of shares that sums to the price, and table 5 shows
eight such combinations.

### 5.2 The twenty-four quantities per structure

| Quantity | Definition | In the model today |
|---|---|---|
| Purchase price | What the buyer pays for the business | Yes |
| Enterprise value | Price plus debt assumed less cash acquired | Equal to price in the example; no debt assumed |
| Buyer equity | The buyer's own cash | Yes |
| External investor equity | Cash from investors | Yes |
| Senior debt | First-ranking loan | Yes |
| Subordinated debt | Debt that ranks behind the senior loan | The seller note is the only one |
| Seller financing | The amount the seller is owed | Yes |
| Earnout obligations | Contingent payments, at their expected and maximum value | Specified, not in the example |
| Financing fees | Lender and guaranty fees | The programme's fee: table 7 (`R-56`). A lender's own fees: not known (`R-40`) |
| Closing expenses | Legal, diligence, quality of earnings (`R-19`) | Not known (`R-42`) |
| Working capital | Cash the business needs on day one | An input; zero in the example |
| Cash reserves | Months of debt service held back | Rule 5; a stated number |
| Interest expense | The interest part of the payments in a year | Inside debt service |
| Monthly debt payments | Level payment per month | Yes |
| Annual debt service | Twelve monthly payments, every instrument | Yes |
| Debt service coverage ratio | Historical cash flow after the owner's pay, divided by annual debt service | Yes |
| Leverage ratio | Total debt divided by earnings | Derivable: 2.43 for the base structure |
| Covenant headroom | Coverage less the floor, in dollars of earnings | Table 4 |
| Ownership dilution | The share of equity others hold | From the shares |
| Investor distributions | What investors are paid, and when | Specified; depends on terms (`R-18`). Nothing beyond their tax on money that counts toward the injection (`R-59`) |
| Personal guarantee exposure | The amount the owner owes if the business cannot pay | Yes, last column. Property behind it is named in words, never by address (`R-62`) |
| Refinancing requirements | Debt that falls due before it is repaid | The last scenario, at the end of year three (`R-61`) |
| Break-even cash flow | Earnings at which pay and debt are just covered | Table 4, between a 10% and 20% decline |
| Downside liquidity | Cash and undrawn credit after the worst stress | Table 4, last rows |

### 5.3 The eight financing scenarios

Conventional acquisition; Seller-financed acquisition; Low buyer-capital
acquisition; Investor-backed acquisition; Independent sponsor acquisition;
Mixed debt and equity acquisition; All-equity acquisition; Acquisition
followed by refinancing. Each is a row of table 5, with its shares in the
inputs file.

### 5.4 Low or zero personal cash

The brief asks the platform to determine whether low or zero personal cash
contribution is genuinely feasible for a particular transaction. The
engine's answer has three parts, always together: the smallest buyer cash
the rules allow for this deal; the guarantee that comes with it; and the
cash left in the worst stress. It does not characterize low personal cash
contribution as zero financial risk, because the tables show the opposite.

### 5.5 The seven stress conditions

| Condition | How it is applied | Fails when |
|---|---|---|
| Revenue decline | Revenue down 10%, 20% and 30% at the business's own cost structure | Coverage is under 1.0 at the middle case |
| Customer loss | The largest customer, then the largest three, removed | The same |
| Increased interest rates | The rate grid, on every floating instrument | Coverage is under the floor at the next step up |
| Higher expenses | Wages and the largest cost line up by stated shares | Coverage is under 1.0 |
| Delayed growth | Any growth in the plan arrives a year late, or not at all | The structure needed it |
| Failed integration | The seller leaves early; a stated share of revenue leaves with them | Coverage is under 1.0 |
| Unexpected capital requirements | A stated sum is needed in year one | Reserves do not cover it |

The engine rejects financing structures that depend on unsupported growth
assumptions or inadequate cash reserves: rules 1 and 5.

## 6. Controls and authorization

| Action | Level | Note |
|---|---|---|
| Model structures; read published rules | L2 | — |
| Store eligibility facts | L2, derived values only | The owner's documents and identifiers never enter the repository or a prompt (`OD-03`) |
| Prepare a lender package | L2, as a draft | Marked not for sending |
| Contact a lender; submit an application; accept terms; sign a guarantee | L5 | Loan applications and financial guarantee obligations are protected ([86](86-Autonomy-Authorization.md)) |

The brief's integrity rules are held structurally. The platform does not
conceal liabilities, misrepresent finances, misstate equity contributions or
circumvent lender requirements: every figure in a package traces to a stored
document; the source of every dollar of equity is a required field; and a
structure built to get round a rule is rejected by the rule it gets round.

## 7. Cost and value

Cost: the engine is arithmetic; its running cost is close to nothing.
Reading a term sheet is one model call. Value: the cheapest moment to learn
that a deal cannot carry its debt is before a letter of intent, and this
engine answers in seconds what otherwise takes a lender's weeks. Stop
condition: if no candidate in a quarter passes at a price a seller would
accept, the search criteria in [48](48-Business-Discovery.md) are wrong or
the market is, and the platform says so and recommends no action.

## 8. Validation

- `bp4.py check` proves the tables equal the arithmetic of the inputs and
  that every scenario's shares sum to one.
- The Rust implementation is tested against these same tables to the dollar.
  A first comparison ran on 2026-12-30: 27 deals through this model and
  through the screen in `qip-private-markets`, which another session wrote
  apart from it. Yearly debt service, coverage, fee and highest price agreed
  to the cent [V]. The program that ran it was not kept, so a
  committed test is the first piece of work here.
- Named tests: `a_structure_that_passes_only_at_zero_owner_pay_is_rejected`,
  `projected_cash_flow_never_satisfies_the_coverage_floor`,
  `a_rule_older_than_ninety_days_blocks_a_viable_verdict`,
  `the_guaranteed_amount_is_shown_before_the_return`,
  `a_standby_seller_note_counts_for_at_most_half_the_injection`,
  `a_sellers_note_is_not_refinanced_before_thirty_six_months`,
  `a_price_that_depends_on_results_is_refused_beside_a_programme_loan`,
  `a_later_purchase_gets_the_lower_floor_only_after_two_full_years`.
- When a real term sheet exists, the model's prediction of its terms is
  scored, and the error is a measure in [98](98-Performance-Metrics.md).

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| A rule changed since it was read | A structure is shown as viable when it is not | Rule 3. Two points on which summaries disagreed are settled by the agency's text (`R-58`, `R-63`). The fee schedule lasts one fiscal year, to 2027-09-30 (`R-56`) |
| The owner's pay is understated to make a deal pass | Personal hardship in year one | The pay is the owner's stated figure, recorded with the request |
| Add-backs inflate earnings | Coverage is fiction | Only verified earnings enter the engine ([49](49-Business-Valuation.md), [50](50-Financial-Due-Diligence.md)) |
| A guarantee is signed without its worst case understood | The loss Lock 2 exists to prevent | `OD-02`; the worst case in dollars is the first line of the request |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-28 | What are the current rate, fees and term a lender would actually offer this owner (`R-40`)? | A lender, asked by the owner | Phase 5 |
| Q-29 | What yearly pay does the owner need from an acquired business, and for how long could it be lower? | Owner (`OD-05`) | Phase 3 |
| Q-30 | What is the largest amount the owner will personally guarantee, if any? | Owner (`OD-02`) | Phase 5 |
| Q-31 | Does the seller's guarantee of at least two years (`R-61`) make equity rollover unattractive to sellers in practice? | A lender or broker, asked by the owner | Phase 5 |
| Q-380 | Is 1.50 the owner's own margin above the lender's 1.25, and is twelve months the right reserve for a bad year? | Owner | Phase 5 |
