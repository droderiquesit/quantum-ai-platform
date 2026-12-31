### MN4 · Profit attribution and kill rules

| | |
|---|---|
| Lane | L2 attributes, closes the day and fires the loss stops. L3 judges each way's test and watches the causes of death. L5 reads the verdicts. A cell's own loss halt is RK8's, in L0 |
| Takes | `LedgerEvent`s from MN1, each marked real or simulated by MN2; cost postings and estimate gaps from MN3; fills and sale prices from EX8; sales and refunds from BZ5; the buckets of MN5; the keys stamped at decision time (strategy, model, evidence, path) from DE2 and EX4 |
| Gives | Result by strategy and way, W and the daily report to PL11; verdicts and `RouteRecord`s to DE6, VS4, BZ11 and GR5; budget stops to RK8; scored results to CO6 and GR2; after-cost profit to MN8 |
| Waits on | Door 2 for real money. Until then it attributes and kills on simulated books (A1), and every figure is labelled simulated. No kill needs a door or a person |
| Sources | v10.1 §43; v13.0 §34, §43; v14.0 §44, §47, §48, §58 |
| In the tree | partial. Exact attribution is wired: `backend/crates/runtime/qip-kernel/src/attribution.rs` (`AttributionPass`, `AttributionLineage`) and `backend/crates/services/qip-learning-engine/src/keyed_attribution.rs` (`KeyedAttribution`, `Dimension`, `UNATTRIBUTED`). The stops and closes are linked by nothing: `backend/crates/services/qip-money-engine/src/risk.rs` (`RiskBook`, `KillRecord`, `RetirementRecord`), `backend/crates/services/qip-money-engine/src/close.rs` (`CloseBook`). The day's realised result is wired: `backend/crates/runtime/qip-kernel/src/daily_profit.rs` folds the log, takes off venue fees and the compute bill, refuses unless it equals the live book, and answers `GET /pnl`. Missing: the ways above eight, a test with a date and a sample size, a cause of death, revival, and W |
| Register | R12-CAPITAL, R13-CAPITAL, R13-LEDGER |

**Why it exists.** A losing way with no written stop keeps its budget on hope, and a gross
figure hides the loss. So every dollar gets an owner, and every way gets its stop before it spends.

**How it works.**
1. Each posting names a way (W1 to W13) and a strategy, or is refused. A fill that netted
   several intents is split by the strategy shares its ledger event carries.
2. A position's result is split into named parts that close to it: market move, factor, carry,
   financing, fees, spread, impact, shortfall and currency.
3. The total is grouped by strategy, model, belief, evidence source, capital policy, risk rule
   and path. Each grouping must equal the books' total, or the close blocks.
4. At the UTC cut-off the close reconciles to MN1 and computes W = cash + Treasury bills +
   positions at today's sale price - bills owed - tax owed - refunds still claimable. Growth is
   the average yearly change in ln(W), without the owner's deposits and withdrawals.
   The daily report says why. It is not a quota: no shortfall raises a size.
5. Before a way spends, its `RouteRecord` states the claim, the cheapest way to prove it wrong,
   the most it may spend, the date, the sample size and the number.
6. Loss stops need no sample: a breached loss budget or drawdown limit, or a rolling net edge
   below its floor over a full window, stops it in the same call.
7. At the date or sample size, code gives the verdict. Number reached: the budget doubles, inside
   the loss floor. More than half way: one more round, one thing changed. Otherwise it stops. A
   short sample never doubles: the way returns to shadow.
8. A stop records its cause of death as a condition on a measured fact (a task's cost, a rule).
   When that changes, a new record opens, counted by KN3 as a new trial. The old one stays.

**Contract.**
```rust
// exists: qip_learning_engine::keyed_attribution::KeyedAttribution
pub fn by(&self, dimension: Dimension) -> Result<BTreeMap<String, Decimal>>;
// exists, not wired: qip_money_engine::risk::RiskBook
pub fn record_pnl(&mut self, key: &StrategyKey, pnl: Decimal, at: Timestamp) -> Result<RiskVerdict>;
// new: written before the first dollar, never edited
pub struct RouteRecord { pub way: Way, pub claim: String, pub budget: Decimal,
    pub deadline: Timestamp, pub samples: u32, pub target: Decimal }
// new
pub enum RouteVerdict { Double, OneMoreRound { changed: String }, Stop { revive_when: String } }
```
- No model or agent raises a budget, clears a stop or edits a `RouteRecord` (I8). The one
  raise is the doubling the record fixed in advance, applied by code.
- Profit comes only from the ledger (I7): residual zero, and no "other" bucket.

**State and bounds.** At most 200 tests open. A fixed net-edge window and at most 256 profit
points a strategy. Dead records stay in the log; the revival watch reads at most 1,000 a day.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A grouping or the report differs from the ledger by any amount | Blocks the close and the report, and opens an incident. No booked figure is edited | MN1, RK8, PL11 |
| A position has no sale price today | Counts it as zero in W and lists it as unpriced | RK4, PL11 |
| Two controls live in crates nothing links. This is the tree today: a kill rule that cannot fire reads as protection | One producer in the running composition, with a test that a breaching loss stops the next order | PL2, KN3 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Every grouping closes | For random fills, including netted ones, each grouping equals the book total; `an_attribution_with_nonzero_residual_is_refused` covers the unwired engine | Now |
| Stops fire and cannot be cleared | `breaching_the_loss_budget_kills_the_strategy_and_widening_is_refused` passes, and removing the breach branch fails it | Now |
| A short sample never doubles | A way past its date below its sample size is not doubled, whatever its mean | Now |
| Dead ways come back | One way is closed with no human action, and one is revived because its cause of death changed | The first year of records |

**Build steps.**
- [x] Exact attribution in the kernel's LEARN pass, grouped over seven dimensions
- [x] The day, 7-day and 30-day realised result at `GET /pnl`, reconciled to the book, on the console
- [ ] `RiskBook` and the close fed by the running ledger, then `RouteRecord` and revival
- [ ] A way on every posting, and W from the ledger alone, both replaying to the same value

### MN9 · Company, law and conduct

| | |
|---|---|
| Lane | L3 writes, reviews and rechecks legal pages. Conduct checks run in code where the action leaves: L0 at the cell's send, L2 at the desk and at every outside adapter |
| Takes | A proposed activity from BZ10, BZ11, EX7 or PE2; provider terms; the legal person's record; a qualified professional's review; orders from EX4, words from BZ4 and BZ5; the owner's signature through KN7 |
| Gives | A `LegalPage` for each activity to KN4, BZ2, BZ5, BZ10 and BZ12; a route clearance or a named refusal to KN4, MN7 and BZ10; tax rules with source and confirmer to MN8; conduct refusals to RK8 and, through KN2, to MN1 |
| Waits on | The owner and a professional's review of each route's page before Door 1 opens for it. A company when earnings begin and a route needs one, and before the first real trade at the latest. Until then pages are drafts (A2) |
| Sources | v12.0 §13; v13.0 §34, §43; v14.0 §45, §50, §59, §63, §70 |
| In the tree | partial. Eligibility by jurisdiction is wired: `backend/crates/libs/qip-compliance/src/eligibility.rs` (`EligibilityRegister`, `EligibilityRecord`), read by the kernel's strategy factory. Order conduct is wired: `backend/crates/services/qip-execution-engine/src/conduct.rs` (`ConductWatch`). Linked by nothing: `ConductGate` in `backend/crates/services/qip-daily-mandate` and `check_conduct` in `backend/crates/services/qip-money-engine`. `PreActionGate` in `backend/crates/libs/qip-contracts/src/action.rs` has no caller outside its own module. Missing: the legal person's record, the legal page, route clearance and a retention schedule |
| Register | R12-GOV, R13-GOV |

**Why it exists.** One ban can freeze every account under a name. And software cannot own the
business: [Utah](https://le.utah.gov/~2024/bills/hbillenr/HB0249.pdf) and
[Idaho](https://legislature.idaho.gov/statutesrules/idstat/Title5/T5CH3/SECT5-346/) bar legal
personhood for artificial intelligence. A person or company owns, signs and files.

**How it works.**
1. The legal person is one record, held by reference and never in the repository: an individual
   first, then a company whose type and place are chosen with a licensed professional.
2. Refused at intake, with no override: managing other people's money, advice on one person's
   situation, deposit taking, lending, brokerage and dealing.
3. Each route has one page before its first dollar: rules with sources, duties, bans and open
   questions. Known traps include bot rules for contests, the
   [publisher exclusion](https://www.law.cornell.edu/uscode/text/15/80b-2) for research and
   margin rules [phasing in to October 2027](https://www.finra.org/rules-guidance/notices/26-10).
4. A qualified professional reviews the page before Door 1. The system's own reading is never
   clearance, and an open question keeps the route closed.
5. A review yields an eligibility record: where, by whom, from when, until when. Pages are
   rechecked on their date or when a source changes, event contracts monthly, given a
   [rule proposed in December 2026](https://www.coindesk.com/policy/2026/12/03/cftc-proposes-new-protections-for-retail-investors-as-it-embraces-prediction-markets).
6. Lock 1 is checked in code on every outside action (I9). No self or wash trade, spoofing,
   layering, stuffing or painted price. No fake person, review or urgency, hidden promotion or
   claim to be human. No non-public information, breach of terms or defeated human check.
7. Each action and refusal is logged with the page version it relied on. Nothing is edited.

**Contract.**
```rust
// exists: qip_compliance::eligibility::EligibilityRegister
pub fn check(&self, subject: &Subject, jurisdiction: &str, at: Timestamp) -> Result<(), Refusal>;
// new: a draft until a professional is named and no question is open
pub struct LegalPage { pub activity: String, pub places: BTreeSet<String>,
    pub sources: Vec<String>, pub open: Vec<String>, pub reviewed_by: Option<String>,
    pub reviewed_at: Option<Timestamp>, pub recheck_by: Timestamp, pub digest: String }
// new: the only way a page becomes a record the register holds
pub fn clear_route(page: &LegalPage, at: Timestamp) -> Result<EligibilityRecord>;
```
- No model output fills `reviewed_by` or closes a question (I3). A changed page is re-reviewed.
- Accounts and the company exist only in the legal person's real name.

**State and bounds.** At most 500 live pages, 50 sources and 20 open questions each. Old pages
stay in the log for the period each states. Conduct windows are capped by age.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| No page, an open question, or an expired or revoked record | Refuses the action by name. It never assumes permission from silence | KN4, BZ10, PL11 |
| Terms forbid an agent, or say nothing | Stops; the owner or the provider is asked. No second identity, no workaround | MN7, PL11 |
| A conduct pattern is detected | Refuses the next order or message and records it | RK8, PL11 |
| Two breaches of a lock in a year | Shuts the system down for redesign | KN6, PL11 |
| Words and revenue pass no wired check. This is the tree today | Every outside adapter calls one gate, and a test fails a build that sends without it | PL2, KN3 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| No page, no activity | An action on a route with no current record is refused; removing the check fails the test | Now |
| No self-clearance | `clear_route` refuses a page with no reviewer or one open question, under mutation | Now |
| Conduct fires | Wash, spoofing and fabricated-revenue fixtures, and a request to manage another's money, are each refused | Now |
| Every outside action is covered | 100% of outside actions on the log name a clearance that was current | The first action after Door 1 |

**Build steps.**
- [x] Eligibility with expiry and revocation; order conduct at the cell and the desk
- [ ] `LegalPage`, the refusal of an unreviewed page, and `clear_route`
- [ ] One gate for words and revenue that every outside adapter must call
- [ ] First Door 1 page (a contest) for professional review; then recheck and retention
