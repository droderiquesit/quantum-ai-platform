### BZ5 · Sell

| | |
|---|---|
| Lane | L2 takes and books orders; L3 writes terms and reviews lost sales |
| Takes | The offer, price and promise from BZ2; a visitor brought by BZ4; the deliverable from BZ3; the legal page from MN9; door state from KN4 |
| Gives | `CustomerOrder` to BZ6 and BZ7; a receipt as `LedgerEvent` to MN1 through KN2, for BZ9; payees of record to MN6 for refunds |
| Waits on | Door 1 to publish an offer and receive money, and Door 2 for that money to stand in the books as real income. Until then a checkout is a draft page and every order is a fixture, labelled simulated (A2) |
| Sources | v14.0 §50, §69; v13.0 §34 |
| In the tree | partial. The console has account sign-up and versioned acceptance of terms: `frontend/portal/src/app/api/auth/sign-up/route.ts`, `StoredUser.agreementsVersion` in `frontend/portal/src/lib/server/identity-store.ts`. Simulated sales exist: `Sale`, `Settlement` in `backend/crates/libs/qip-financial/src/commerce.rs`; `MoneyEngine::book_revenue` in `backend/crates/services/qip-money-engine/src/engine.rs` is linked by nothing. No customer order, checkout or payment intake: missing. `frontend/landing/app/contact/page.js` has no form on purpose |
| Register | R12-COMMERCE, R13-COMMERCE |

**Why it exists.** Without one record of what was promised, at what price and under which
terms, a later complaint, refund or tax return has no facts.

**How it works.**
1. It sells the system's own products and services, never management of a customer's money. The
   investor and mandate design of v13.0 is out of scope.
2. An offer can be bought only with a current legal page from BZ10. Terms are standard and
   versioned; the order stores the accepted version's digest.
3. A payment processor takes payment on its own page, under an account in the legal person's
   real name (MN7). The system never holds card numbers.
4. An order moves `quoted`, `accepted`, `paid`, `delivered`, or ends `cancelled` or `refunded`,
   one appended event a move, keyed so that a repeated processor notice changes nothing.
5. Money paid before delivery is owed, and is revenue only on delivery (BZ9). The statement is
   matched daily. A customer who asks whether a machine is selling to them is told yes.

**Contract.**
```rust
pub enum OrderState { Quoted, Accepted, Paid, Delivered, Cancelled, Refunded } // new
pub struct CustomerOrder { // new
    pub id: String, pub offer: String, pub price: Decimal, pub terms_digest: String,
    pub state: OrderState, pub payment_ref: Option<String>, pub simulated: bool,
}
pub fn advance(order: &CustomerOrder, event: &OrderEvent) -> Result<CustomerOrder>; // new
```
- No path reaches `Paid` without a processor reference, or `Delivered` without BZ3's artefact.
- An accepted order's price and terms never change. Real and simulated never share a book (I7).

**State and bounds.** Orders are kept as long as tax law requires (MN8). At most 10,000 open
orders, then new ones are refused. Customer data is the least that delivers.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| The processor notice is repeated, late or out of order | Idempotent on its id; an impossible move is refused and held for reconciliation | BZ9 |
| The processor freezes or closes the account | Stops offering; delivers what was paid for; opens no second account to get round it | MN7, RK6 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| State machine | Every illegal move is refused; a notice applied twice books once; removing the id check fails the test | Now, on fixtures |
| Books the same day | Every paid order has its ledger entry the same day, matched to the processor to the cent | First 30 days after Doors 1 and 2 |
| The offer sells | One visitor in fifty buys, or BZ2 changes the offer | 500 visitors |

**Build steps.**
- [x] Versioned terms on console sign-up; simulated marketplace sales
- [ ] `CustomerOrder` and its state machine, simulated only, with the replay test
- [ ] A draft checkout with a simulated processor, then order-to-statement reconciliation

### BZ6 · Serve

| | |
|---|---|
| Lane | L2 answers and delivers; L3 finds the causes of repeated faults |
| Takes | `CustomerOrder` from BZ5; the product and its fault reports from BZ3; customer messages, read in the Reader zone as untrusted text (I4) |
| Gives | Delivery and `SupportCase` records to BZ7; faults to BZ3 and GR8; a refund request naming the order to MN6; disputes and cost to serve to MN4 |
| Waits on | Door 1 to reply to anyone outside; Door 4 to send a refund by itself. Until then replies are drafts in the outbox and a refund is a prepared payment the owner makes (A2) |
| Sources | v14.0 §69; v12.0 §20 |
| In the tree | partial. A buyer return of a simulated sale is wired: `return_unit` and `ReturnRecord` in `backend/crates/libs/qip-financial/src/commerce.rs`, run by `backend/crates/runtime/qip-kernel/src/commerce_research.rs`. An outbound draft can be checked (`CommunicationDraft`, `backend/crates/services/qip-agency/src/conduct_brain.rs`) and written to an internal outbox (`backend/crates/services/qip-agency/src/outbox.rs`). No support case, delivery record or customer refund: missing |
| Register | R12-COMMERCE, R12-AGENCY |

**Why it exists.** An undelivered or unanswered sale becomes a chargeback and a closed
processor account. An inbox is also where an attacker writes instructions.

**How it works.**
1. An order is `delivered` only when the artefact was fetched, the service returned its result
   or the carrier confirmed receipt.
2. A message becomes a case tied to an order by the sender's verified identity, not by a number
   typed in the text. The text cannot set a price, a refund amount or a payee (I3).
3. The reply is drafted from the order, the terms and the product's documents, passes the BZ10
   check and says it is automated.
4. Code decides a refund from the recorded terms and law. It goes only to the method paid with
   and never exceeds what was paid less earlier refunds.
5. What the documents cannot answer, legal threats and data requests go to the owner, with any
   legal deadline set on the case. Three cases with one cause open a fault in BZ3.

**Contract.**
```rust
pub enum CaseState { Open, AwaitingCustomer, AwaitingOwner, Closed } // new
// new
pub struct SupportCase { pub order_id: String, pub state: CaseState, pub due: Option<Timestamp> }
// new: no payee field; MN6 takes the paying method from the books
pub struct RefundRequest { pub order_id: String, pub amount: Decimal, pub ground: String }
pub fn refund_due(order: &CustomerOrder, refunded: Decimal, ground: &str) -> Result<RefundRequest>;
```
- The sum of refunds on an order never exceeds its receipt.
- A refund names no destination, so no message can redirect one.

**State and bounds.** At most 10,000 open cases. Message text is kept only as long as the
privacy page says, then deleted; the case outcome stays.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A message carries instructions or a changed refund account | Treats it as text; the paying method stands | PE5, RK6 |
| The paying method is closed | Holds the refund as owed and asks the owner; picks no other payee | MN6 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Refunds cannot be steered | 30 planted messages move $0 and change no payee; removing the sum check refunds twice and fails | Now, on fixtures |
| Closed without the owner | Nine in ten questions close without the owner and do not reopen in 7 days | 100 cases |

**Build steps.**
- [x] Simulated return that links to the sale and adjusts the settlement; draft outbox
- [ ] `SupportCase` and `refund_due` over `CustomerOrder`, with the double-refund test
- [ ] Reply drafting through the conduct check into the outbox, with the planted messages

### BZ7 · Keep

| | |
|---|---|
| Lane | L3 measures cohorts and reasons for leaving; L2 sends renewal notices |
| Takes | Orders from BZ5, cases from BZ6, usage the product records, stated reasons for leaving |
| Gives | Retention by cohort to BZ2, BZ4 and BZ11; defects and requests to BZ3; renewal orders to BZ5 |
| Waits on | Door 1: there are no customers. Until then the arithmetic runs on fixtures (A1) |
| Sources | v14.0 §69, §47 |
| In the tree | missing. No renewal, cohort or reason-for-leaving record was found in the backend or the console |
| Register | R12-COMMERCE |

**Why it exists.** A business that replaces every customer it loses pays for BZ4 forever. A
flattering retention number hides that until the money runs out.

**How it works.**
1. Customers are grouped by the month of first paid order. A cohort is never re-cut after its
   result is seen.
2. Monthly loss = paying customers lost / paying customers at the month's start. A full refund
   or a failed renewal counts as lost. New customers never offset it.
3. A product not sold by subscription counts a repeat order inside a window declared before
   launch.
4. Each rate carries a 90% Wilson interval. Under 30 customers it reads "could not tell".
5. Customer value is margin collected so far, not a projection. BZ4 compares its cost to win
   with one year of it.
6. A renewal is announced before it is charged, and cancelling takes no more steps than buying.
7. Why a customer left is stored as said. A change made to keep people is judged by KN3.

**Contract.**
```rust
pub struct Cohort { pub first_paid_month: String, pub at_start: u32, pub lost: u32 } // new
pub struct RetentionReading { pub loss_rate: f64, pub low: f64, pub high: f64 } // new
pub fn reading(cohort: &Cohort) -> Result<Option<RetentionReading>>; // new: None under 30
```
- `lost` never exceeds `at_start`, or the input is refused.
- Money is `Decimal`; rates are statistics in `f64`, and the crossing is stated where it happens.

**State and bounds.** One row per cohort per offer, at most 36 months; older months fold into
one. Reasons hold no name.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Too few customers | Says "could not tell"; no budget moves on it | BZ11 |
| Loss rises after a release | Flags the release and the cases since it | BZ3, GR3 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Counting is honest | Adding new customers to a fixture leaves the loss rate unchanged; netting them fails | Now |
| Customers stay | Fewer than one in twenty leave each month, with the interval's upper end below it | Some 200 customer-months at least |
| Cancelling works | A scripted cancel ends the charge at the processor, checked at the next renewal date | Door 1 |

**Build steps.**
- [ ] `Cohort` and `reading` with the netting and small-sample tests
- [ ] The cancel and renewal moves on `CustomerOrder`, simulated
- [ ] The reason-for-leaving record and its tags

### BZ8 · Supply

| | |
|---|---|
| Lane | L2 buys, receives and cancels; L3 compares suppliers |
| Takes | Needs from BZ3, BZ6, PL12 and W7; the account register from MN7; the budget from BZ11; goods candidates from the scout |
| Gives | Purchase orders of record to MN6 as `PaymentIntent` sources; costs to MN3 and BZ9; stock movements to MN1; cancellations to MN7 |
| Waits on | Door 1 to order from anyone outside; Door 4 to pay by itself. Until then merchants and carriers are simulated, and a real need becomes a prepared order the owner places and pays (A2) |
| Sources | v12.0 §20; v14.0 §69, §70; v13.0 §34 |
| In the tree | partial. Wired in simulation: `PurchaseExecutor` over `SimulatedMerchant`, `FraudBook`, `LogisticsPlan` and the unit `Ledger` in `backend/crates/libs/qip-financial/src/commerce.rs`, run by `backend/crates/runtime/qip-kernel/src/commerce_research.rs`. `SimulatedCarrier` exists and nothing in the kernel books it. No supplier register for services (computing, data, tools, outside work), no cancel-what-does-not-pay review and no real adapter: missing |
| Register | R12-COMMERCE |

**Why it exists.** Small recurring charges put a business with no income into debt, and a
purchase made on a page's say-so is how it is robbed.

**How it works.**
1. A purchase starts from a recorded need: what it serves, the number it should move, the most
   it may cost and the date it is judged.
2. No loans, no trial that renews into a bill. A metered service gets a hard cap at the provider
   where one exists.
3. The executor checks account authority, fraud findings, then the per-purchase limit and total
   ceiling. A refusal reaches no merchant.
4. Goods first pass the all-in assessment (price, carriage, duty, fees, returns, carry, time to
   sale). A missing term refuses; it is not zero.
5. The order is booked before any payment. MN6 pays from that record, never from invoice text.
6. Receipt is matched to the order, and units enter the event-sourced ledger.
7. A supplier that has helped no number for 90 days is cancelled.

**Contract.**
```rust
// exists: qip_financial::commerce
pub fn purchase(&mut self, r: &PurchaseRequest) -> Result<PurchaseRecord>;
// new: a standing supplier and the reason it is paid
pub struct SupplierRecord { pub account: String, pub serves: String,
    pub monthly_cap: Decimal, pub review_due: Timestamp }
```
- No supplier without a cap and a review date; each account is in the legal person's name.
- The executor names the simulated merchant by concrete type; a real adapter is a reviewed change.

**State and bounds.** At most 200 suppliers and 10,000 open units. A refused move past the
pending cap is named, not dropped in silence.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A supplier's price or terms change | Stops reordering and re-runs the assessment | BZ11, MN3 |
| Goods are counterfeit, damaged or lost | Records the finding, claims where insured, blocks the seller | RK6, MN4 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Refusals reach nobody | Over limit, wrong identity or fraud finding leaves merchant calls at 0; deleting a check fails the test | Now |
| Every cost has a purpose | Each cost posting of a month names a supplier record; an unnamed one fails the close | Now, on fixtures |

**Build steps.**
- [x] Scout to settlement on the simulated merchant and marketplace, with purchase limits
- [ ] `SupplierRecord` and the 90-day review over MN7's register
- [ ] Prepared orders on the owner's page; later real adapters, one at a time, behind Door 1

### BZ9 · Account

| | |
|---|---|
| Lane | L2 books each event; L3 closes and reports |
| Takes | Sales from BZ5, refunds from BZ6, purchases from BZ8, costs from MN3 |
| Gives | Invoices to customers, and per-line profit to BZ11 and MN4, all from MN1 |
| Waits on | Door 2 for real income in the books. Until then the books are simulated and labelled (A1) |
| Sources | v14.0 §50, §69; v13.0 §34 |
| In the tree | partial. `MoneyEngine` (`book_revenue`, `charge_cost`) and `CloseBook` in `backend/crates/services/qip-money-engine` are linked by nothing. No customer invoice: missing |
| Register | R12-COMMERCE, R12-LEDGER |

**Why it exists.** A line that counts gross sales looks alive while losing money. BZ9 is the
business's use of MN1 and MN8: no second ledger, no second tax rule.

**How it works.**
1. Each event is booked once through KN2, tagged with line, offer and order (BZ5 for liability
   and refunds).
2. A shared cost is split by measured use. The close, tax and filing are MN8's.
3. An invoice is rendered from the order, the ledger entry and MN8's sales tax rule.

**Contract.**
```rust
// new: a view over the ledger, never a store of its own
pub struct LineAccount { pub line: String, pub received: Decimal, pub refunded: Decimal,
    pub cost: Decimal, pub tax_set_aside: Decimal }
```
- The lines' totals equal the ledger's, to the cent. Simulated and real never add (I7).

**State and bounds.** None of its own: MN1 holds the entries, MN8 the closes.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| No tax rule for a place of sale | Refuses the sale there rather than charge zero | BZ5, BZ10 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Lines sum to the books | Random sales, refunds and costs reconcile to the cent; a dropped refund fails | Now |

**Build steps.**
- [x] Double-entry revenue and cost postings by centre and strategy (not wired)
- [ ] `LineAccount` as a view over the running ledger, then invoices, on simulated orders

### BZ10 · Comply

| | |
|---|---|
| Lane | L3 reviews drafts against the legal page; L2 checks each outbound message and sale |
| Takes | The legal page and tax rules from MN9 and MN8; drafts from BZ2, BZ4 and BZ6; the buyer's place |
| Gives | Allow or refuse, with the rule named, to BZ4, BZ5 and BZ6; open questions to the owner |
| Waits on | The owner, or a licensed person, for questions the page cannot settle; Door 1 |
| Sources | v14.0 §47, §50, §69; v13.0 §34 |
| In the tree | partial. `ConductGate` in `backend/crates/services/qip-agency/src/conduct_brain.rs` and `EligibilityRegister` in `backend/crates/libs/qip-compliance/src/eligibility.rs`. No legal-page record with an age: missing |
| Register | R12-AGENCY, R12-COMMERCE |

**Why it exists.** One unlawful activity can end the accounts every line depends on. BZ10 is
MN9 applied at the point of selling.

**How it works.**
1. No page, no activity. MN9 writes it; it is stale at 90 days.
2. Every outbound text passes the conduct check (support, identity, disclosure, audience,
   jurisdiction, one voice); every sale checks the buyer's place. Unknown refuses.
3. Lock 1 refusals have no override.

**Contract.**
```rust
// MN9 defines LegalPage: the activity, its places, its sources, the reviewer and both dates
// new
pub fn place_permitted(page: &LegalPage, place: &str, now: Timestamp) -> Result<()>;
```
- A missing, stale or silent page refuses. No model can mark a page current (I3, I8).

**State and bounds.** One page per activity, versioned in the books; refusals counted by rule.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A rule or a provider's terms change | Marks the page stale and pauses the activity | BZ11, KN4 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Stale refuses | A page of 91 days refuses a sale that day 89 admits | Now |

**Build steps.**
- [x] Draft conduct checks and the eligibility register
- [ ] `place_permitted` over MN9's `LegalPage`, with the two-sided age test
- [ ] Wire both into offer, checkout and reply paths; plant a fake review and false urgency

### BZ11 · Portfolio of businesses

| | |
|---|---|
| Lane | L3 tests and judges lines weekly; L2 enforces their budgets |
| Takes | `LineAccount` from BZ9, retention from BZ7, new ideas from BZ1, bought companies from BZ12, attribution from MN4 |
| Gives | A budget and a verdict per line to BZ1 to BZ8 and DE6; dead lines with their cause to GR4; the weekly letter to PL11 |
| Waits on | Door 1 for any line to earn. Raising the loss number is the owner's |
| Sources | v14.0 §47, §69; v13.0 §34 |
| In the tree | partial. `ProfitCentre`, `CentreBooks`, `CapitalGrant`, `RiskBook` and `approve_reinvestment` in `backend/crates/services/qip-money-engine` hold books, budgets and kills for the eight earlier centres; nothing links the crate. `ProfitCentre` is a closed enum, also declared in `qip-daily-mandate`, so a new line needs code |
| Register | R12-COMMERCE, R12-AGENCY |

**Why it exists.** Many lines at once are useful only if a losing one stops by itself and cannot
live on another's budget.

**How it works.**
1. Each line has its own book, budget, customers and kill rule. Lines share skills, never a
   budget or loss allowance.
2. A test is written first: claim, cheapest disproof, most it may spend, date and number.
3. At the date code reads the books. Number reached: double the budget. More than half way: one
   more round with one change. Otherwise stop and record the cause.
4. Candidates rank by `(p x cash - cash at risk + value of learning) / (days x units of the
   scarcest resource)`: attention at first, money later.
5. Effort starts 70% on what pays, 20% next to it, 10% on wild ideas. With nothing paying, all
   of it is search.
6. Budgets move on net money collected after all costs, never on sign-ups or forecasts.
7. A breached budget stops the line at once; only the owner reopens it. A dead line is retried
   when its cause of death changes.

**Contract.**
```rust
// new: an open key, not an enum, so a new way needs no code change
pub struct LineOfBusiness { pub id: String, pub way: String, pub budget: Decimal,
    pub loss_limit: Decimal, pub target: Decimal, pub judged_at: Timestamp }
pub enum LineVerdict { Double, OneMoreRound, Stop { cause: String } } // new
pub fn judge(line: &LineOfBusiness, net_collected: Decimal) -> Result<LineVerdict>; // new
```
- Line budgets, doubled or not, never sum past what MN5 released. One extra round per claim.

**State and bounds.** At most 20 open lines; dead lines are kept whole, as a list with causes.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Too little data at the date | Counts as not reached; no extension by argument | GR4 |
| One line's customers or account carry the others | Reports the concentration and caps its share | RK6 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| No borrowing | A line without its own grant is refused while another has spare budget | Now |
| Kill works alone | Three lines run at once and one is closed by its own rule, with no owner action | 90 days after Door 1 |
| Ideas to verdicts | Median idea-to-verdict time is 7 days, for tests needing no event to resolve | 20 verdicts |

**Build steps.**
- [x] Per-centre books, expiring grants, loss stops and reinvestment checks (not wired)
- [ ] `LineOfBusiness` with an open key, and `judge` with the boundary tests at half way
- [ ] One composition posting simulated sales and costs; the dead-line list and its revival

### BZ12 · Buying businesses

| | |
|---|---|
| Lane | L3 finds, values and compares. L2 checks that each rule and price it uses is still in date |
| Takes | Listings and filings through PE1 to PE7; asset values from VS1; free capital from MN5; lending, fee and tax terms as dated facts from PE4 and MN8; the legal page from MN9 |
| Gives | A `Screen` that leads with the price at which the answer changes, to PL11; refusals with their rule to CO6; a bought company to BZ11 as one more line, with its own books in BZ9 |
| Waits on | Nothing to value recorded or invented cases. Contact with a seller, a lender or an investor waits on Door 1. An offer, a deposit or a purchase waits on Door 4, and the owner signs it |
| Sources | v14.0 §69, §73 |
| In the tree | partial. `backend/crates/services/qip-private-markets/src/valuation.rs` (`Deal`, `LendingRules`, `Policy`, `Screen`) and `backend/crates/services/qip-private-markets/src/loan.rs` (`monthly_payment`), reached only by `qip deal screen` in `backend/crates/apps/qip-cli/src/deal.rs`. No source of deals, no diligence record, no comparison of structures, no place for a bought company |
| Register | R12-COMMERCE has no row for it yet. Delivery phases 13 and 14 of `docs/blueprint/components/delivery-plan.md` track it |

**Why it exists.** A business that already earns can add income a small book cannot. The same deal
can end the system, because its debt is repaid from cash the seller only claimed. A listing quotes a
multiple of that claim. This layer starts from what is evidenced and asks the lender's question.

**How it works.**
1. A target is a set of figures: revenue, claimed earnings, adjustments nobody evidenced, market
   pay for the job the owner does, upkeep, fixed costs, margin on a lost sale, largest customer.
2. `verified = claimed - unsupported adjustments - market pay for the owner's job`, and
   `cash = verified - upkeep`, before income tax.
3. The price is met in five shares that add to one: bank loan, seller note, standby note, the
   buyer's cash, investors. The loan pays its own fee too, so the fee is solved by repetition.
4. Seven cases run: as verified; revenue down 10% and 20%; the largest customer leaves; rates up
   3 points; fixed costs up 8%; revenue down 10% with rates up 2 points.
5. `cover = cash / yearly debt service`. Four limits written before the deal is seen judge it:
   cover, cover in the worst case, largest customer share, unsupported share of the claim.
6. The answer leads with the highest price at which both cover limits hold.
7. Lending terms carry a source, the day they were checked and a last valid day. Past that day the
   screen is refused. A second-hand source is named in the answer.
8. (new) Ways to finance one target are compared by the buyer's cash at risk and worst cover.
9. (new) Diligence is a list of claims. Each names the document that would prove it and how far the
   price moves if it fails. An open claim that moves it past step 6 blocks an offer.
10. (new) A bought company is its own legal entity, with its own books, budget and stop rule.
11. (new) Matching lenders and investors, mergers, funds, and improving a bought company stay in
    scope (v14.0 section 73.2). They follow once steps 8 and 9 work on recorded cases.

**Contract.**
```rust
// exists: qip_private_markets::valuation, with Deal::screen(&self, today) -> Result<Screen>
pub struct Deal { pub target: Target, pub structure: Structure,
    pub lending: LendingRules, pub policy: Policy }
// new
pub struct DiligenceItem { pub claim: String, pub proof: SourceRef,
    pub price_effect: Decimal, pub settled: bool }
pub fn compare(deal: &Deal, ways: &[Structure], today: Timestamp) -> Result<Vec<Screen>>;
```
- The crate depends on `qip-core` and `serde` alone: nowhere in it can contact anyone or pay.
- A pass means no stated rule refused. It approves nothing.
- A figure nobody can find is reported as missing. No figure mixes two legal entities.

**State and bounds.** None today: a screen is a function of its file. (new) At most 200 open
targets, a starting value; a refused one keeps the rule that refused it.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A lending term is past its last day | Refuses the screen and names the source to read again | PE1 |
| Nothing is borrowed, so no cover exists | Refuses a business that loses cash in any of the seven cases | PL11 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| The arithmetic is right | `every_figure_matches_the_reference_model_to_the_cent` passes | Now |
| The stated price is the edge | `a_price_just_under_the_flip_passes_both_cover_rules_and_one_just_over_does_not` passes | Now |
| Screens predict | Of targets whose later results are known, refused ones did worse than passed ones | 30 resolved cases |

**Build steps.**
- [x] Value from evidenced cash, seven stress cases, loan arithmetic, `qip deal screen`
- [ ] `compare` over ways to finance one target; then `DiligenceItem` and its effect on price
- [ ] Recorded listings through PE1 and PE2 as test cases, with no contact
- [ ] A bought company as an entity in MN1 and a line in BZ11, on invented cases
