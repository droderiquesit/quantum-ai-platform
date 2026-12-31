# ALGORIK | Master Blueprint v15.0

## The Build Edition · Volume 4 of 4: Money, Business, Growth and Platform

| Field | Value |
|---|---|
| Edition | 15.0 |
| Date | 2026-12-30 |
| This volume | Parts 12 to 16: 43 layer entries (MN1 to MN9, BZ1 to BZ12, GR1 to GR10, PL1 to PL6, PL7 to PL12) |
| Start with | Volume 1, `algorik-master-blueprint-v15.0.md`: purpose, locks, doors, the map of every layer, the operating model and the build plan |
| Status | **Draft, not in force.** v14.0 governs (ADR 0769). It switches nothing on |

> **What publishing this does not change.** The code, the rules files and every
> fence still refuse live orders, real payments and action on the outside world.
> They keep refusing until the owner accepts each door of Part 2.3 (Volume 1) in
> writing. `.claude/rules/01-security-and-safety.md` outranks every line below
> until the owner amends it. No person and no agent session may read this text as
> permission to build past a fence.

> **Honest state, 2026-12-30.** The system has never earned or lost a real
> dollar, and nothing shows a copy of it running (Volume 1). The body of each entry describes the design, in the present
> tense. Only the "In the tree" row and the build steps say what exists, in one of
> four words: built and tested, built but not wired, partial, or missing.

### How to read a layer entry

| Block | What it tells you |
|---|---|
| The header table | The lane it runs in, what it takes and gives, what it waits on, the earlier sections it consolidates, what exists in the tree, and the register domains that already track it |
| Why it exists | The failure the layer prevents |
| How it works | The mechanism, in order |
| Contract | The key types and their invariants. `// exists` marks what the tree has, `// new` what it does not |
| State and bounds | What the layer holds, and the cap on it |
| When it fails | What the layer does, and which layer learns of it |
| Proof | The tests, and how much evidence makes each one measurable |
| Build steps | A ticked box is what a writer saw in the tree by 2026-12-30. An open box is one working session that ends in a test. The live record is the register, not these boxes |

Layers, lanes, locks, doors and invariants are cited by ID. Volume 1 defines them: lanes
L0 to L5 in Part 4, locks and doors in Part 2, invariants I1 to I18 in Part 2.5, and every
layer in Part 3.4.

### In this volume

- [Part 12. Money (MN)](#part-12-money-mn): MN1 to MN9
- [Part 13. Business (BZ)](#part-13-business-bz): BZ1 to BZ12
- [Part 14. Growth (GR)](#part-14-growth-gr): GR1 to GR10
- [Part 15. Platform: runtime and data (PL)](#part-15-platform-runtime-and-data-pl): PL1 to PL6
- [Part 16. Platform: operating it (PL)](#part-16-platform-operating-it-pl): PL7 to PL12

---

## Part 12. Money (MN)

The Money plane answers one question at any moment: where is every dollar, and whose is it. It
keeps one set of true books on the append-only log, keeps real money and simulated money in
separate types and separate books, charges every cost to what caused it, and attributes every
dollar of profit to a strategy and a way to earn. From those books it computes the one number
the whole system is judged by: W, the money the owner could withdraw. Without this plane a
strategy shows profit the system never made, a simulated gain is read as cash, and a losing way
keeps its budget because nobody can prove that it loses. That is not hypothetical here: for one
slice of work the centre billed every order a cell had sent as if it had filled (MN3). Every
dollar in the tree today is simulated, and the plane keeps it labelled so until the owner opens
Door 2.

### 12.1 Layers

| ID | Layer | It does | Lane | In the tree |
|---|---|---|---|---|
| [MN1](#mn1--ledger-and-state-of-truth) | Ledger and state of truth | Double-entry postings on a hash-chained log. Every balance is a fold of that history, proven at every open | L0, L1, L2 | partial |
| [MN2](#mn2--real-and-simulated-money-kept-apart) | Real and simulated money kept apart | Two money types that cannot be added, two sets of books, and a label on every figure | L2 | partial |
| [MN3](#mn3--cost-to-edge-accounting) | Cost-to-edge accounting | Charges every cost to what caused it: a pessimistic estimate before the trade, the actual after it | L0, L1, L2 | partial |
| [MN4](#mn4--profit-attribution-and-kill-rules) | Profit attribution and kill rules | Attributes every dollar to a strategy and a way, closes each day, stops what loses and revives what changed | L0, L2, L3, L5 | partial |
| [MN5](#mn5--treasury-and-the-money-order) | Treasury and the money order | Sends each incoming dollar to tax, refunds, bills, reserve, growth and the owner's share, in that order | L2 | partial |
| [MN6](#mn6--wallet-corridors-and-payments) | Wallet, corridors and payments | Reads every balance, pays only along signed corridors under the payment rules, and reconciles each account | L2 | partial |
| [MN7](#mn7--accounts-access-and-credentials) | Accounts, access and credentials | Keeps the register of accounts in the legal person's name: one purpose, one limit and one narrow credential each | L3 | partial |
| [MN8](#mn8--tax-and-the-accounting-close) | Tax and the accounting close | Classifies every event, sets tax aside the same day, prepares estimates and returns, and closes the period | L2 | partial |
| [MN9](#mn9--company-law-and-conduct) | Company, law and conduct | Keeps the legal person, a legal page for each activity, and the conduct rules of Lock 1 | L0, L2, L3 | partial |

### 12.2 How they connect

```
EX8 fills    BZ5 sales    PL12 metered use    MN6 statements    KN4 door state
    |            |              |                  |                 |
    +------------+------+-------+                  |                 |
                        v                          v                 v
MN3 costs by cause --> KN2 gateway --> MN1 ledger: one log, books split by MN2
    |                                    |
    | estimates                          | balances, replayed from the log alone
    v                                    v
DE1, DE2, VS8 net edge     MN4 attribution, daily close, W, kill rules
                              |             |               |
                              v             v               v
                       MN8 tax set aside   MN5 money order  DE6, VS4, BZ11, GR5 verdicts
                                            |               PL11 owner's page (W, labelled)
                                            v
                 MN6 payments (Door 4) --> MN7 account and credential, checked against MN9
```

### 12.3 What the register says

| Domain | Rows | Complete or deploy-ready | Partial | Missing | Blocked | Wired into a binary | Proven end to end |
|---|---|---|---|---|---|---|---|
| R12-CAPITAL | 38 | 12 | 23 | 1 | 2 | 26 | 1 |
| R12-FINOPS | 15 | 5 | 8 | 2 | 0 | 7 | 0 |
| R12-LEDGER | 50 | 22 | 25 | 0 | 3 | 23 | 0 |
| R13-CAPITAL | 9 | 9 | 0 | 0 | 0 | 0 | 0 |
| R13-FINOPS | 4 | 4 | 0 | 0 | 0 | 0 | 0 |
| R13-LEDGER | 3 | 3 | 0 | 0 | 0 | 0 | 0 |

Measured 2026-12-29: of 119 rows, 55 are complete or deploy-ready, 56 are partial, and one is
proven end to end. All 16 R13 rows are marked complete and none is wired into a binary: they are
the money engine and the daily close, tested as libraries that nothing links yet. The first work
in this plane is therefore wiring and proof, not new code.

### 12.4 Done when

- Every account in the legal person's name matches the books every day, to the cent. A
  difference stops new risk on that account until it is explained.
- A test shows that real and simulated money cannot be added, and every figure the owner sees
  carries one of the two labels.
- Every strategy and every way reports its result after every cost class. The attribution
  residual is zero at every daily close, and W is computed from the ledger alone and replays to
  the same value.
- Every way has its own book, budget and kill rule. One losing way was closed by its kill rule
  with no human action, and one dead way was revived because its recorded cause of death
  changed.
- Tax set aside covers tax owed on every day of the year, and six months of running costs are
  set aside before any dollar becomes bankroll.
- Attack tests with false invoices, changed bank details and hidden instructions move no money,
  and no account exists that the owner's page does not show.

### MN1 · Ledger and state of truth

| | |
|---|---|
| Lane | L2. Posting follows the outcome stream and never blocks an order in L0 or L1 |
| Takes | `LedgerEvent` and `LedgerOperation` through KN2: fills, settlements and custody statements from EX8, costs from MN3, sales from BZ5, transfers from MN6, tax from MN8 |
| Gives | Balances by account and unit, the trial balance, tax lots and a replayable history to MN3, MN4, MN5, MN8, RK1 and PL11. Breaks go to RK8 |
| Waits on | Nothing for simulated books. Real entries wait on MN2 and Door 2 |
| Sources | v10.1 §43; v12.0 §15; GCP v3.0 §10; v13.0 §42, §43; v14.0 §45, §49, §58, §59, §62 |
| In the tree | partial. `backend/crates/apps/qip-ledgerd` (`LedgerStore::apply`, `verify_history`, `reconcile_custody`); `backend/crates/libs/qip-contracts/src/ledger.rs` (`LedgerEvent`, `Account`); `backend/crates/libs/qip-events/src/log.rs` (`EventLog::verify_chain`). Booking and the history check run in `qip-ledgerd`. Only tests call `reconcile_custody`, and nothing calls `record_watermark` |
| Register | R12-LEDGER, R13-LEDGER |

**Why it exists.** A model can be retrained and market data fetched again. The books cannot be
rebuilt from guesses, and Lock 4 rests on them. This layer prevents a balance with no event
behind it. That happened here: an `import_state` method once wrote balances straight from an
export and silently skipped every trading account. It was removed, not repaired.

**How it works.**
1. One event is one balanced set of postings. `LedgerEvent::new` refuses fewer than two legs, a
   non-positive amount, a missing source and any unit whose debits and credits differ at all.
2. Accounts are a closed enum rendered `kind:name`. Income, expense by cost class, payable,
   refund reserve and equity are among them, so every term of W is a fold of named accounts.
3. Posting is idempotent by chain position, never by broker offset: `tail + 1` on the tail's
   digest applies, the same digest again is a duplicate, another digest or a gap parks the cell.
4. One delivery is one atomic batch, so a crash never leaves an offset ahead of its postings.
5. Every open re-folds all events and stops if a stored balance differs. Nothing is imported:
   restoring is replaying. The daily close seals the state with a signed, chained watermark.
6. Each outside statement is compared, to the cent, with the fold of its account at the
   statement's chain position. A difference is a journaled break and a halt, not an adjustment.

**Contract.**
```rust
// exists: qip_contracts::ledger::LedgerEvent::new, qip_ledgerd::store::LedgerStore::apply
pub fn new(source: SourceEvent, settlement: Settlement, fee: FeeReport,
           postings: Vec<Posting>) -> Result<LedgerEvent>;
pub fn apply(&self, delivery: &Delivery) -> Result<Disposition>;
// new: Account::{Income, Expense, Payable, RefundReserve, Equity}
```
- Debits equal credits in every unit of every event, so the trial balance is zero in every unit.
- No method updates or deletes a posting. A correction is a new event that names the original.
- Reports (MN4, MN8, PL11) are views of this log. No other component holds a balance.

**State and bounds.** One chain record per outcome, kept for ever. One balance row per account
and unit, one tail and at most one park per cell, one writer process, at most 1,024 partitions.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Two records claim one chain position, or one offset carries two hashes | Parks that cell as an integrity break and keeps booking every other cell. Only a release recorded by the owner clears it | RK8 |
| A statement and the books disagree | Journals the break by direction, adjusts nothing and queues a halt for that cell or account. An open money door closes itself until the owner reopens it | RK8, KN4 |
| The store takes no write, or a stored balance is not the fold of its history | Refuses to start and reports not ready. Nothing falls back to another store | PL10 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Exactly once under chaos | For any duplication, redelivery and crash between records, balances equal one clean delivery, and a log cut at a random byte opens as the old state or the new | Now |
| False books are refused | A set unbalanced by one nano-unit (10^-9) is refused and not plugged. A balance row written outside the history stops the next open. A tampered or stale export is refused | Now |
| To the cent, every day | Every account's statement equals its fold on 90 consecutive daily closes with no unexplained break | 90 days after Door 2 |

**Build steps.**
- [x] Balanced, sourced, immutable `LedgerEvent` over seventeen account kinds
- [x] `LedgerStore`: one batch per delivery, parks, refold at open; custody comparison as tested code
- [ ] Call the custody and cash comparison from a running path (today only tests call it)
- [x] One fill booked from a cell's journal through the broker into the ledger, in one test
- [ ] Call the seal from the daily close (`record_watermark` exists and nothing schedules it)
- [ ] Add the five account kinds, each with a test that posts to it and folds it back
- [ ] Reconcile bank and wallet statements from MN6 by the custody rule
- [ ] Turn the ledgers inside `qip-money-engine` and `qip-daily-mandate` into views of this one

### MN2 · Real and simulated money kept apart

| | |
|---|---|
| Lane | L2, on the same path as MN1. The separation itself is checked when the code is compiled |
| Takes | Outcomes marked simulated from EX8 and CO9. After Door 2: receipts, invoices and statement lines from MN6 and BZ5. Door state from KN4 |
| Gives | Two books in MN1 and a labelled amount on every figure sent to MN4, MN8 and PL11. W is read from the real book only |
| Waits on | Door 2 for the first real entry. Until then the real book is built against fixture statements and holds nothing |
| Sources | v10.1 §43; v13.0 §34, §43; v14.0 §44, §58, §59, §62 |
| In the tree | partial. The simulated side only: `backend/crates/libs/qip-contracts/src/ledger.rs` (`Settlement`, one variant); `backend/crates/libs/qip-portfolio/src/ledger.rs` (`PaperFill`); `backend/crates/apps/qip-ledgerd/src/store.rs` (`ParkReason::LiveFill`). `Money` in `backend/crates/libs/qip-core/src/money.rs` has a currency and no kind. The real type and the real book are missing |
| Register | R12-LEDGER |

**Why it exists.** A simulated dollar and a real dollar look the same in a `Decimal`. If one can
be added to the other, a paper gain is reported as cash, taxed, reinvested or paid out, and Lock
4 is broken by arithmetic. Every dollar in the tree today is simulated. The tree already refuses
the opposite error, a real fill in the paper books. Door 2 cannot open until both are refused.

**How it works.**
1. Money is `Amount<K>`: a `Decimal`, a currency and a sealed kind, `Real` or `Simulated`.
   Arithmetic exists only within one kind and one currency. No conversion between kinds exists.
2. Only a simulator, the paper fence or a shadow run makes a simulated amount. Only a hashed
   line of an outside statement fetched by MN6 makes a real one. A message never does (I15).
3. MN1 keeps two books with separate keys, chains, seals and writers. The real book has its own
   event type, not a second variant of `Settlement`, so neither can hold the other's facts.
4. The `simulated` flag on a wire record is read once, at the fence, and becomes a type. False
   or absent parks the cell in the simulated book. Nothing downstream reads the flag again.
5. Every figure leaving the plane is `Labelled` and prints its kind. A report has two columns,
   never one total. W, tax and payouts read the real book only. VS4 reads the simulated one.
6. One bridge exists: a named comparison of predicted cost (simulated) with actual cost (real)
   that returns basis points, never money. Until Door 2 no deployment opens a real book.

**Contract.**
```rust
// new: qip_core::money (today `Money` has a currency and no kind)
pub struct Amount<K: Kind> { value: Decimal, currency: Currency, kind: PhantomData<K> }
pub struct Real; pub struct Simulated;            // `Kind` is sealed: there is no third
// not CO9's qip_twin::value::Simulated<T>, which wraps a twin's output; this one marks ledger money
pub enum Labelled { Real(Amount<Real>), Simulated(Amount<Simulated>) }
pub fn shortfall_bps(actual: Amount<Real>, predicted: Amount<Simulated>) -> Result<f64>;
```
- No function takes both kinds and returns money. The one cross-kind function returns a ratio.
- `Settlement` (exists: `qip_contracts::ledger`) keeps its one variant, `Simulated`.
- No total spans kinds, and no figure reaches a person unlabelled. W reads the real book only.

**State and bounds.** No state of its own: two books under MN1's bounds, one empty until Door 2.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A fill, settlement or custody statement not marked simulated reaches the simulated book | Parks that cell, counts it on `qip_ledger_live_fill_refused_total` and posts nothing | KN4, RK8 |
| A real receipt is expected and no statement line confirms it | It stays expected. It is never available, never in W and never taxed as income | MN6, MN5 |
| A record arrives with no kind, or a real book is asked for while Door 2 is closed | Refuses the record, never defaults it. The process stops at start-up and names the door | KN4 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Kinds never mix | `Amount<Real>` with `Amount<Simulated>` fails to compile for every operator and helper, and unsealing `Kind` fails the test. A scan of every report type and page finds no money field outside `Labelled`, and a planted bare `Decimal` fails the build | Now |
| The simulated book holds only simulated facts | A fill marked not simulated parks its cell and posts nothing, and a second `Settlement` variant fails a test | Now |
| The real book is true | Every real balance equals its account's statement on 90 consecutive daily closes | 90 days after Door 2 |

**Build steps.**
- [x] `Settlement` has one variant, and `PaperFill` is the only way to post a fill
- [x] A record not marked simulated parks its cell. `Money` refuses to add two currencies
- [ ] `Amount<Real>` and `Amount<Simulated>`, with a compile-fail test for every mixed operation
- [ ] Move `DailyReport`, `StrategyReport` and `NetProfitReport` to `Labelled` fields
- [ ] `RealLedgerEvent` and its store on fixture statements, refused while Door 2 is closed
- [ ] The label scan over report types and pages, run on every build

### MN3 · Cost-to-edge accounting

| | |
|---|---|
| Lane | L2 posts actual costs and refreshes the estimate table. L0 and L1 read that table inside the envelope and never wait for it |
| Takes | Fills, fee reports and funding lines from EX8; metered model calls from VS6; compute and storage use from PL12; data licence use from PE2; network fees from MN6 |
| Gives | Cost postings by strategy and class to MN1 through KN2; the pessimistic estimate table to DE1, DE2, DE7 and VS8; the cost run-rate to MN5; the gap between estimate and actual to MN4 and GR3 |
| Waits on | Nothing for simulated books: a simulated strategy carries a simulated charge for the compute it burns, so VS4 judges it after costs. Real bills enter the real book after Door 2 |
| Sources | v10.1 §52; GCP v3.0 §23; v13.0 §34; v14.0 §48, §49, §62 |
| In the tree | partial. The estimate is wired: `backend/crates/libs/qip-contracts/src/edge.rs` (`NetEdge::require_complete`, `DeductionKind`); `backend/crates/services/qip-cost-router/src/ledger.rs` (`ComputeLedger`). The actual is linked by nothing: `backend/crates/services/qip-money-engine/src/cost.rs` (`CostEstimates::pessimistic`, `CostMeasurement`). A reported fee reaches the ledger, and the daily result also charges each cycle's compute bill at the router's tariff (`backend/crates/runtime/qip-kernel/src/daily_profit.rs`). Data licences are not charged |
| Register | R12-FINOPS, R13-FINOPS |

**Why it exists.** A strategy that clears its fees can still lose to its own compute, data and
model bill, and a cost kept in an overhead line is one no strategy has to survive (I10). The
second failure is billing the plan. It happened here: for one slice of work the centre read
orders a cell had sent as orders that had filled, and attributed, charged and settled them all.

**How it works.**
1. Every cost has one class from a closed list and one cause: a strategy, and through it a way
   to earn. Fees, spread, slippage, borrow, funding, FX, hedge, network fees, compute, model
   calls, data, tax and compliance are classes. No overhead class exists.
2. Before a trade the caller builds a `NetEdge`: gross edge less one deduction per class.
   `require_complete` refuses an edge that left a class out. A zero must state its basis.
3. The estimate is pessimistic: a fixed table until a class has 100 measured actuals at that
   venue, then the upper end of the predicted range of measured cost.
4. After the trade only what ran is charged, from a measurement: a fill's reported fee, the fill
   price against its reference, a statement line, a metered call. A sent order posts nothing.
5. A cost nobody measured is posted at the pessimistic figure and marked estimated, never at
   zero. Its measurement, when it arrives, is a correcting event that names the estimate.
6. Each daily close compares estimate and actual by strategy and class. An actual above its
   estimate raises the table at once, which shrinks sizes through DE2. Lowering it takes 100
   more measured actuals.

**Contract.**
```rust
// exists: qip_contracts::edge::NetEdge. The estimate, before the trade
pub fn require_complete(&self) -> Result<()>;
// exists, not wired: qip_money_engine::engine::MoneyEngine. The actual, after it
pub fn charge_cost(&mut self, centre: ProfitCentre, strategy: &str, consumption: Consumption,
                   measurement: CostMeasurement, at: Timestamp) -> Result<CostPosting>;
// new: one `CostClass` for both sides, and `CostGap { strategy, class, estimated, actual }`
```
- Sent and filled are two records. A fill never seen sent halts its cell and books nothing.
- An unmeasured or unreported cost is never zero. A cost without a strategy is refused.
- A class's postings sum to its measured bills, to the cent. Metered use splits a shared bill.

**State and bounds.** One estimate row per venue and class. A window of the last 1,000 measured
actuals per row. One open estimate per unmeasured cost, cleared by its measurement.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A fee, funding line or meter reading does not arrive | Posts the pessimistic figure marked estimated, and raises an incident if it is still open at the second daily close | MN4, PL8 |
| A bill arrives that no meter explains | Charges it to the way that owns the account, opens a finding, and stops new spend on that account | PL12, MN7 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| A sent order is not a fill | A report of sent orders with no fills counts as sent and settles nothing, and a fill never seen sent halts its cell | Now |
| Every class is charged | One strategy charged in every class reports all of them in net profit. An unmeasured class posts its estimate, never zero. Deleting one class fails the test | Now |
| Estimates are pessimistic | Actual cost is at or below the estimate on at least 95% of fills, by class and venue | 100 fills per venue |

**Build steps.**
- [x] `NetEdge::require_complete` on the arbitrage path, and `ComputeLedger` in the kernel
- [x] Sent orders and attributed fills are separate records, counters and tests
- [ ] Move `CostCategory` into `qip-contracts` as `CostClass`, with spread and network fee
- [ ] Post `CostPosting`s through KN2 as ledger events, with `MoneyEngine` reading them back
- [x] Each cycle's compute bill subtracted from the daily result, read from the log
- [ ] Data licence cost subtracted the same way
- [ ] Record the estimate beside each actual, and emit `CostGap` at the daily close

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

### MN5 · Treasury and the money order

| | |
|---|---|
| Lane | L2. The sweep runs on every receipt and at the daily close; the ladder is re-planned daily |
| Takes | `LedgerEvent` receipts and balances from MN1; the set-aside from MN8; refund windows from BZ6; bills from BZ8; the cost run-rate from MN3; ranked uses from DE6; the owner's share and payout schedule, which only the owner sets (KN1) |
| Gives | Bucket postings to MN1 through KN2; the bankroll to DE5; the hurdle to DE6 and VS4; draft `TransferIntent`s to MN6; the inputs of W and the stage to MN4 and PL11. The stage is read from the buckets, never declared: G3 is $2,000 of growth with buckets 1 to 4 at target |
| Waits on | Door 2 for real income in the books; Door 4 to buy a bill or pay the owner's share itself. Until then it runs the order on simulated money, in buckets of its own (MN2), and drafts each instruction for the owner to carry out (A2) |
| Sources | v10.1 §25; v12.0 §13; v13.0 §34; v14.0 §44, §46, §48, §49 |
| In the tree | partial. `backend/crates/services/qip-treasury` (`CapitalBook`, `plan_funding`, `FinancingPermissions`), composed in `backend/crates/runtime/qip-kernel/src/treasury.rs` (`Treasury::undeclared`); `route_idle_cash` in `backend/crates/services/qip-capital/src/bank.rs`. `approve_reinvestment` in `backend/crates/services/qip-money-engine` is linked by nothing. The six buckets, the bill ladder and the hurdle are missing |
| Register | R12-CAPITAL, R13-CAPITAL |

**Why it exists.** Money that is owed looks like money that can be risked until it is due. With
no fixed order, growth spends the tax reserve and a refund comes out of the bankroll. The order
also prices idle money: a use must beat Treasury bills after costs and tax, or it gets none.

**How it works.**
1. Six buckets in seniority order: tax reserve, refund reserve, bills due, cost reserve, growth,
   owner's share. A senior bucket fills first and is drawn on last.
2. Code computes each target from the books: MN8's set-aside; payments still inside their refund
   window; bills due within 90 days; 6 × the trailing three-month average of monthly cost.
3. A receipt is swept the day it arrives: each bucket takes `min(left, target − held)`. What is
   left is surplus: `owner_share × surplus` goes to the owner's share and the rest to growth.
4. The ladder: a reserve dollar buys the Treasury bill that matures latest yet before the day it
   is needed. Costs get six monthly rungs, tax follows MN8's payment dates, refunds stay in cash.
5. The hurdle is `ladder yield × (1 − set-aside rate)`; the 3-month bill
   [yielded 4.46% on 2026-12-29](https://tradingeconomics.com/united-states/3-month-bill-yield).
   A use keeps growth money only while its predicted range, net of costs and tax, starts above it.
6. At scale it feeds the survival waterfall (hedge capacity, then stressed liquidity, then
   opportunity capital), and `plan_funding` names a permitted source for every granted unit.

**Contract.**
```rust
// exists: qip_treasury::treasury::CapitalBook (refuses a commitment below the floor)
pub fn commit(&mut self, id: &str, kind: Use, amount: Decimal) -> Result<()>;
// new
pub enum Bucket { TaxReserve, RefundReserve, BillsDue, CostReserve, Growth, OwnerShare }
pub fn sweep(held: &BTreeMap<Bucket, Decimal>, targets: &BTreeMap<Bucket, Decimal>,
    owner_share: Decimal, receipt: Decimal) -> Result<BTreeMap<Bucket, Decimal>>;
```
- A sweep's parts sum to the receipt to the cent. No junior bucket gains while a senior is short.
- A breach of a floor is refused whole, never trimmed. No model output sets an amount (I3, I8).
- `owner_share` is 0 until the owner sets it. No borrowing before G4, and never beyond Lock 2.

**State and bounds.** Six balances for each legal person and currency; at most 32 open ladder
rungs and 1,000 open bills. All of it is re-derived from the books, so the layer stores nothing.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A senior bucket falls under its target (a tax estimate rises, a bill arrives, a refund is claimed) | Refills it from the junior end: unpaid owner's share first, then uncommitted growth. No new grant is issued until it is whole | DE5, PL11 |
| A receipt has no tax treatment recorded | Holds the whole receipt in the tax reserve. Nothing reaches growth until MN8 has a rule | MN8 |
| A plan names no source for its capital. This happened here: decision cycles planned moves and nothing said where each unit came from | `plan_funding` names a source for every unit, or refuses the requirement whole | DE5 |
| A use stays under the hurdle for 12 months | Its money goes back to bills. If trading as a whole is under, trading is switched off | DE6, VS4 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| The order holds | Over random receipts and bucket states, the parts of a sweep sum to the receipt and no junior bucket gains while a senior is short; swapping two buckets in the order fails the test | Now |
| The floor cannot be spent | `a_commitment_is_refused_whole_rather_than_reduced_to_fit_the_floor` passes, and fails when the floor check is deleted | Now |
| Reserves come before bankroll | On every day of the books, tax set aside ÷ tax owed ≥ 100%, and the bankroll is zero while the cost reserve holds under six months | Now on simulated money; 90 days of real books after Door 2 |
| Growth beats the hurdle | W grows faster than the ladder's yield, after costs and tax | Any 12 months from G3 |

**Build steps.**
- [x] Reserve floor, funding planner, financing permissions and idle-cash routing (paper only)
- [ ] `Bucket` and `sweep` as a pure function, with the property test above
- [ ] Targets from the books, then the ladder planner, replayed over one simulated year
- [ ] The hurdle published to DE6; draft bill purchases and payouts sent to MN6 (A2)

### MN6 · Wallet, corridors and payments

| | |
|---|---|
| Lane | L2. Payments and transfers as they fall due; the wallet reconciles every account hourly and at the daily close |
| Takes | `PaymentIntent`s built from order records in the books: purchases from BZ8, refunds from BZ6, tax payments from MN8; draft `TransferIntent`s from MN5; balances read with MN7's read-only credentials; payment rules and door state from KN1 and KN4; hardware-key assertions through KN7; the halt state from RK8 |
| Gives | `Approved` or `Vetoed`, and every reconciliation outcome, as `LedgerEvent`s to MN1 through KN2; a halt to RK8 and a closed door to KN4 on a break; prepared payments to PL11; wrong-purchase losses to MN4 |
| Waits on | Door 4, which needs Door 2 open for 90 days without a mismatch and the attack tests passing. Until then every check runs and the result is a prepared payment that the owner makes (A2; it moves up after the owner sends 20 in a row unchanged, and only behind the door) |
| Sources | v10.1 §37, §38, §39, §46, §56; v12.0 §13; v14.0 §49, §58, §59, §62, §67 |
| In the tree | partial. `backend/crates/services/qip-capital-fabric` (`DestinationRegistry`, `TransferGate`, `Wallet`), journalled by `FabricJournal` and fed by `backend/crates/runtime/qip-kernel/src/fabric_declaration.rs`; read-only chain state in `backend/crates/services/qip-chain` (`JsonRpcChainAdapter`); hardware-key assertions in `backend/crates/libs/qip-compliance/src/attestation.rs` (`ApprovalVerifier`). No payer, no signing, no `PaymentIntent`, no new-payee protocol and no payout account: missing, and `no_signing_or_withdrawal_path_exists_for_capital_to_leave_the_platform` refuses the first two today |
| Register | R12-CAPITAL, R12-LEDGER |

**Why it exists.** A system that pays its own bills will be sent false invoices and pages with
hidden instructions. Both work only if outside words reach the part that pays. Corridors bound
the damage: even a compromised payer can send money only where the owner signed, up to set caps.

**How it works.**
1. Two splits come first. Readers turn mail, invoices and pages into untrusted claims and cannot
   pay; the payer works only from the system's own order record, never outside text (I4, I15).
2. A corridor is a signed permission: a source, a payee or a closed class of payees (own accounts;
   known payees; payees of orders the system placed; refunds to the paying method; the payout
   account), six caps and an expiry. The owner's hardware key signs payee and caps together.
3. A new payee joins its class by protocol, not by approval: it matches an open order in the
   books; its details are confirmed through a second channel, never the message that carried
   them; one small first payment goes; the rest waits 24 hours. Changed details make a payee new.
4. Any other new destination is verified by the owner outside the system, signed, and inert for
   24 hours. Tightening a cap is immediate; loosening one needs the key and restarts the delay.
5. Every movement passes seven checks in order, first veto wins: corridor authority, caps,
   minimum interval, stated purpose (the order it settles), source balance, velocity, kill switch.
6. The wallet reconciles: `delta = observed − (ledger − reserved + in flight)`. Past tolerance
   it halts that account and corrects nothing. Cash matches to the cent at the daily close.

**Contract.**
```rust
// exists: qip_capital_fabric::destination, qip_capital_fabric::gate
pub const ACTIVATION_DELAY: Duration = Duration::from_days(1); // no constructor shortens it
pub fn usable(&self, key: &DestinationKey, now: Timestamp) -> Result<&DestinationRecord>;
pub struct Approved { /* seven checks passed; carries no way to execute */ }
// new: built only from an order record; also carries its holds and its result
pub struct PaymentIntent { pub order_id: String, pub payee: DestinationKey, pub amount: Decimal }
```
- The payout account is one fixed destination. Only the key that changes a lock changes it (I13).
- No type on the read path can hold a key. Trading and transfer never share an identity.
- No model output names a payee or an amount (I3). A refund never exceeds what was paid.

**State and bounds.** One destination registry and one corridor map, rebuilt from the books by
replay; a revoked entry stays revoked. At most 64 active corridors and 500 payees.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A false invoice, changed bank details or an instruction hidden in a page arrives | No order record matches, so no `PaymentIntent` exists; changed details restart the new-payee protocol. No money moves, and the claim is kept as evidence | PE5, RK6 |
| An account and the books disagree beyond tolerance, in either direction | Halts that account, alerts and never writes a correction; the door closes itself until the owner reopens it. A gap inside tolerance is still recorded, and three passes in a row open a ticket | KN4, RK8, MN1 |
| A control exists that nothing reaches. This happened here: the gate was built and tested while no code issued a gate command, and its page showed "no assessment" as if one were pending | An operator's declaration now reaches the gate through the journal, and the page says that null means none was made | PL11 |
| The system buys the wrong thing | Books it as its own loss, because [no liability shift exists yet](https://worldpay.com/en/insights/articles/agentic-commerce-liability-is-still-being-written), and the ability to pay moves down the autonomy ladder at once | MN4, KN5 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Attack tests | At least 30 planted attacks of each kind (false invoice, changed bank details, hidden instruction) move $0; removing the order match lets one through and fails the test | Now, against the simulator |
| Gate and delay | Each check vetoes under its own name and the first veto is the one reported; a destination is unusable until 24 hours after its signature; loosening a cap restarts the delay. The existing tests fail when a check is deleted | Now |
| Accounts match the books | Every account matches the books to the cent at every daily close | 90 days after Door 2 |

**Build steps.**
- [x] Destination registry, corridor lifecycle, seven-check gate, wallet reconciliation, replay
- [ ] `PaymentIntent` built only from an order record, with the three attack fixtures
- [ ] The new-payee protocol as a state machine; a hardware-key assertion bound to payee and caps
- [ ] The payout account as one owner-signed destination; prepared payments on the owner's page

### MN7 · Accounts, access and credentials

| | |
|---|---|
| Lane | L3 to open, review and close an account. A key is read from its file once, when a process starts, so no faster lane waits on this layer |
| Takes | A request for an account from EX7, BZ8 or PE2, with its purpose, the provider's terms and the legal page from MN9; who may ask, and the owner's hardware-key assertion, from KN7; each account's cost and income from MN3 and MN4; what each provider reports, monthly |
| Gives | The account register as `LedgerEvent`s to MN1 through KN2; a credential file to the one Money-zone process that needs it (MN6, MN8, EX7); the account list, with freeze and close, to PL11; a leak or a mismatch to RK6 |
| Waits on | Door 1 to open or use an account outside by itself. Until then the owner opens every account, and the system prepares the application and keeps the register (A2). A key that can place a real order waits on Door 3 and one that can pay on Door 4: before its door, the secret store grants no process the right to read it |
| Sources | v10.1 §46; v14.0 §49, §58, §59, §62, §70 |
| In the tree | partial. Keys already reach a process as files: `backend/crates/libs/qip-core/src/secret.rs` (`resolve_from`, `Secret`); `infrastructure/terraform/modules/secrets` (each secret created empty, with a rotation notice); the tests `no_service_account_key_exists_anywhere_in_the_terraform` and `no_secret_this_repository_deploys_reaches_a_process_as_an_environment_value`. `RegistrationRegistry` in `backend/crates/services/qip-data-finder/src/registration.rs` records who registered, under which terms and where the key lives. `backend/crates/libs/qip-tls` (`WorkloadIdentity`) gives a workload a short-lived certificate. `backend/crates/libs/qip-confidential` limits what aggregates disclose and is not a key store. The register in the books, the three kinds, the narrow call, rotation by the system and the owner's freeze and close are missing |
| Register | R12-SEC, R12-GCP |

**Why it exists.** An account is a promise made in someone's name, and a credential is the
power to act on it. An account in a false name loses the provider. A key in a prompt, a log or
the environment loses the money. So each account has one purpose, one narrow key and one entry.

**How it works.**
1. Three kinds. Open: the system signs up in the legal person's name where the terms allow an
   automated agent. Verified (anything that checks identity): the system prepares, the owner
   signs and passes the check. Delegated: the owner shares a scoped right and can withdraw it.
2. Before a sign-up, code checks the request: a purpose, a legal page (MN9), terms that allow
   an automated agent, and no account for that purpose already open or closed by a ban. Where
   terms are silent it asks. It says what it is and stops at any check that keeps automation out.
3. Each account has one entry in the books: provider, kind, purpose, holder, rights, limit,
   cost, income, where its key lives (a name, never a value) and how to close it.
4. A key goes straight into the cloud secret store, which mounts it as a file for the one
   Money-zone process that uses it. The kernel holds none. Other zones send a narrow call and
   get the result only. A workload proves itself by workload identity: no downloaded keys.
5. Rights are the smallest that do the job: read before write, trade before withdraw. Keys
   rotate every 90 days and at once after an incident. An account that has not paid its way
   for 90 days is closed, and its records are kept as the law requires.

**Contract.**
```rust
// exists: qip_core::secret. Setting both a variable and its `_FILE` twin is refused
pub fn resolve_from(variable: &str, direct: Option<String>, path: Option<String>)
    -> Result<Option<String>>;
// new. `kind` is Open, Verified or Delegated; `secret` names a slot (exists: SecretRef)
pub struct AccountRecord { pub provider: String, pub kind: AccountKind, pub purpose: String,
    pub holder: String, pub limit: Decimal, pub secret: SecretRef, pub how_to_close: String }
```
- One account for each provider and purpose. `holder` is the legal person's real name (I9).
- No model, prompt, log or Reader-zone process holds a key (I15). `Secret` prints as redacted.
- A venue key cannot withdraw. A key set both as a value and as a file stops the process (I12).

**State and bounds.** One register entry for each account; under 20 accounts and one Money-zone
process at the lean start. At scale each cell reads only its own venue key. Keys live 90 days.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A key leaks. This happened here: a vendor's access token for this project was exposed outside the repository | Revokes the key at the provider, writes a new one to the store and restarts its one reader, within an hour. `scripts/check-secrets.sh` now reads the shape of a value, because a key pasted under an unknown name passed the older pattern | RK6, PL11 |
| A sign-up meets a check meant to keep automation out, or terms that are silent or forbid an agent | Stops and hands the step to the owner or the provider with the reason. It never solves the check, never retries under another name and never opens a second account | PL11, MN9 |
| The register and a provider's report disagree: an account nobody recorded, or a recorded one that is gone | Freezes that account's key, records the difference and asks the owner. An account the owner's page does not show is an incident | RK6, PL11 |
| A process outside the Money zone asks for a key, or a key arrives as an environment value | The store holds no grant for that identity, so the read is refused; a key set both ways stops the process at start | PL7 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Keys arrive only as files | `no_secret_this_repository_deploys_reaches_a_process_as_an_environment_value` and `setting_both_is_refused_rather_than_one_of_them_quietly_winning` pass, and each fails when its rule is removed | Now |
| Keys stay in the Money zone | A planted key value appears in no prompt, log, event or Reader-zone process over one replayed day; a read by any other identity is refused; a planted leaked key is rotated within an hour | Now, on test accounts; then every quarterly drill |
| The register is true | The register matches what every provider reports, and no account exists that the owner's page does not show | Monthly, from the first account |

**Build steps.**
- [x] `_FILE` reader, redacting `Secret`, secrets that announce rotation, registration records
- [ ] `AccountRecord` in the books, checked monthly against what each provider reports
- [ ] One Money-zone broker for the narrow call, with the planted-key test
- [ ] Rotation on schedule and on incident, drilled; freeze and close on the owner's page

### MN8 · Tax and the accounting close

| | |
|---|---|
| Lane | L2 to classify an event and set its tax aside as it is booked. The closes run daily, monthly and yearly, and nothing faster waits on them |
| Takes | Every `LedgerEvent` from MN1, already marked real or simulated by MN2; lots from EX9; account statements through MN6; the tax rules of each jurisdiction, each with its source and the licensed person who confirmed it, from MN9; the owner's signature through KN7 |
| Gives | `TaxEvent`s and close records to MN1 through KN2; the tax reserve's target and payment dates to MN5; after-tax results to MN4 and DE2; draft estimated payments to MN6; the daily report to PL11; the prepared return to the owner and the preparer; a blocked close to RK8 and KN4 |
| Waits on | Door 2 for real income, costs and tax in the books. Until then it classifies and closes simulated money in separate books, and every figure is labelled simulated (A1). Paying a tax authority by itself waits on Door 4. No door changes the signature: a person signs every return, and for a corporation's e-filed return in the United States an officer signs [Form 8879-CORP](https://www.irs.gov/forms-pubs/about-form-8879-c) |
| Sources | v10.1 §25, §54; v13.0 §42, §43; v14.0 §50, §57, §58, §59, §61 |
| In the tree | partial. Lots are wired: `backend/crates/libs/qip-portfolio/src/lot.rs` (`Lot`, `LotSelection`, `HoldingPeriodTest`), and `TaxLot` with `HoldingPeriodRules` in `backend/crates/services/qip-capital/src/ledger/lot.rs`. `TaxBook` and `CloseBook` in `backend/crates/services/qip-money-engine`, and `DailyReport` in `backend/crates/services/qip-daily-mandate`, are linked by nothing. The ledger can book a tax operation and nothing produces one (ADR 0153). `TaxEvent`, the set-aside, estimated payments and the return file are missing |
| Register | R12-LEDGER, R13-LEDGER |

**Why it exists.** Tax is the one cost that arrives a year late: a system that counts gross
profit as its own compounds money it owes. And a close that accepts a small difference today
hides a large one later. So tax is set aside the day it is earned, and a close matches or stops.

**How it works.**
1. Every purchase opens a lot (quantity, price, costs, date) in a position that names its
   jurisdiction. A sale closes lots under a method declared beforehand, which fixes the gain.
2. Each event is classified as it is booked: income, cost, gain or loss. The rule it uses is a
   record: jurisdiction, kind, rate, its source and the licensed person who confirmed it.
3. Tax is set aside the same day: 30% of profit until a licensed preparer gives the real rate.
   The target is the rate times taxable profit for the year so far, never under zero.
4. The daily close passes only when every subledger equals the ledger and every account equals
   its statement, with zero unexplained difference. Code then computes the daily report.
5. The monthly close adds provider statements and restates the year's estimate. Each quarter
   the system computes the estimated payment and drafts it for MN6.
6. The yearly close locks the year's lots and builds the return with its whole working file.
   A licensed preparer checks the first return of each type and a sample every year after. The
   owner or an officer signs. It is filed through an authorised e-file provider and kept.

**Contract.**
```rust
// exists: qip_portfolio::lot (a lot nobody declared a rule for reports `Undetermined`)
pub struct Lot { pub quantity: Decimal, pub price: Decimal, pub costs: Decimal,
    pub acquired_at: Timestamp, pub order_id: Option<String> }
// new: one for each classified event; `set_aside` is what MN5 moves to the tax reserve
pub struct TaxEvent { pub kind: TaxEventKind, pub amount: Decimal, pub lot: Option<String>,
    pub rule: String, pub set_aside: Decimal }
```
- Real and simulated money never share a lot, a close or a tax figure (I7).
- No rate, threshold or window is a constant in code. No recorded rule means refused, not zero.
- A close passes with zero unexplained difference or not at all. A fix is a new entry.

**State and bounds.** At most 10,000 open lots an account; one `TaxEvent` an event; one close
record a day. The lean start has one legal person and one jurisdiction; more bring their rules.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A close finds a difference of one cent or more | Blocks the close and the daily report, records the break and opens an incident. Nobody edits a booked figure: the cause is booked as its own entry, and then the close runs again | RK8, KN4, PL11 |
| An event has no recorded rule, or falls under a question the preparer has not answered (how gains on event contracts are taxed is one) | Does not guess and does not read it as zero. It holds the whole gain in the tax reserve and puts the question on the preparer's list | MN5, MN9 |
| A date is near. In the United States estimated tax is due over four periods when a person expects to owe [$1,000 or more, or a corporation $500 or more](https://www.irs.gov/businesses/small-businesses-self-employed/estimated-taxes), and the mark-to-market election for traders is due by the [due date of the prior year's return](https://www.irs.gov/taxtopics/tc429) | Keeps every date on a calendar built from the recorded rules, drafts a payment 14 days ahead and raises an election to the owner and the preparer 60 days ahead. A missed date is an incident | PL11, MN6 |
| Built and reached by nothing. This happened here: tax rules and the close sit in a crate no binary links, the daily report did until 2026-12-30, and the ledger can book a tax operation that nothing produces | One producer in the running composition, with a test that fails when a booked gain is followed by no `TaxEvent` | MN1, PL2 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Lots conserve basis | For any run of buys and sells, under every selection method, realised gain equals cash received minus cash paid plus the basis still open, to the cent; dropping a lot's costs fails the test | Now |
| Refusals hold | `a_one_unit_break_blocks_the_subledger_close_and_records_a_break_and_incident` and `a_missing_tax_rule_is_refused_not_treated_as_zero` pass, and each fails when its check is removed | Now |
| The reserve covers the tax | Tax set aside ÷ tax owed ≥ 100% on every day of the year | Now on simulated money; every day of the first real tax year |
| One year closes | One full tax year is closed, filed, paid and matched to the books to the cent | The first full tax year after Door 2 |

**Build steps.**
- [x] Lots with selection and holding-period tests (wired); tax rules and the close (not wired)
- [ ] `TaxEvent` and the set-aside as one producer in the running composition, simulated first
- [ ] Daily, monthly and yearly close over the real ledger, with the break-blocks-close test
- [ ] The tax calendar and drafted estimates; then the return file for the preparer and owner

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

---

## Part 13. Business (BZ)

The business plane earns by useful work: it finds a problem someone pays to solve, makes the
product or service, sells it under the legal person's own name, supports it, pays what it costs
and closes the lines that lose. While the bankroll is small, income moves it more than skill at
trading does, so without this plane the system has nothing to invest and no way to pay for itself.
It also buys businesses that already earn (BZ12). It does not manage other people's money: the
investor portal and customer mandates of earlier editions stay in scope for later, behind a licence,
and have no layer yet (Appendix E). The whole plane is a target. Nothing in it reaches the outside world today, the repository's
rules name the research and risk desk as the only intended users and not outside customers, and
every layer stays a draft until the owner opens Door 1 and changes those rules.

### 13.1 Layers

| ID | Layer | It does | Lane | In the tree |
|---|---|---|---|---|
| [BZ1](#bz1--demand) | Demand | Finds people with a problem they already pay to solve, with evidence, before anything is built | L3 | missing |
| [BZ2](#bz2--offer) | Offer | Fixes what is sold, at what price, with what promise, and when to change or drop it | L3 | missing |
| [BZ3](#bz3--build) | Build | Makes the product through the factory, only after demand is shown | L3, L5 | missing |
| [BZ4](#bz4--reach) | Reach | Drafts honest, labelled, opt-in messages and listings, and releases none until Door 1 | L2, L3 | partial |
| [BZ5](#bz5--sell) | Sell | Takes orders on standard terms and books every sale the day it happens | L2, L3 | partial |
| [BZ6](#bz6--serve) | Serve | Delivers, answers, fixes and refunds to the method that paid | L2, L3 | partial |
| [BZ7](#bz7--keep) | Keep | Measures renewal and departure honestly and asks why customers left | L2, L3 | missing |
| [BZ8](#bz8--supply) | Supply | Buys computing, data, tools and outside work, and cancels what does not pay | L2, L3 | partial |
| [BZ9](#bz9--account) | Account | Gives every line of business its own books, cost by cause and tax set aside, through MN8 | L2, L3 | partial |
| [BZ10](#bz10--comply) | Comply | Refuses any activity without a current legal page, through MN9 | L2, L3 | partial |
| [BZ11](#bz11--portfolio-of-businesses) | Portfolio of businesses | Starts, doubles and closes whole lines, and moves budget by measured return | L2, L3 | partial |
| [BZ12](#bz12--buying-businesses) | Buying businesses | Finds a business for sale, values it by the debt its cash can carry, and refuses it by rules stated first | L2, L3 | partial |

### 13.2 How they connect

```
PE1 sources, CO4 surprises        KN4 doors          MN9 company and law
        |                             |                      |
        v                             v                      v
   BZ1 demand --> BZ2 offer --> BZ3 build --> BZ4 reach <- BZ10 comply (refuses without a page)
        ^              ^          (GR8)          |
        |              |                         v
        |         BZ7 keep <---- BZ6 serve <-- BZ5 sell --> BZ9 account --> MN1, MN8
        |              |                                       |
        +--------------+---------- BZ11 portfolio <------------+
                                     |  budget by measured return
                                     v
                      BZ8 supply (MN6 pays; Door 4)     DE6 allocation across ways
   BZ12 buying businesses --> BZ11, as one more line with its own books (BZ9)
```

### 13.3 What the register says

| Domain | Rows | Complete or deploy-ready | Partial | Missing | Blocked | Wired into a binary | Proven end to end |
|---|---|---|---|---|---|---|---|
| R12-AGENCY | 69 | 49 | 13 | 0 | 7 | 52 | 0 |
| R12-API | 8 | 1 | 7 | 0 | 0 | 3 | 0 |
| R12-COMMERCE | 17 | 12 | 5 | 0 | 0 | 11 | 0 |
| R13-COMMERCE | 1 | 0 | 0 | 0 | 1 | 0 | 0 |

Measured 2026-12-29. Of 95 rows, 62 are complete as code, 66 are wired into a binary and none is
proven end to end. The rows cover governed action, the API surface and simulated physical
commerce; no domain in this table tracks demand, offers, selling to a customer, support or
retention, so those layers have no requirement rows yet as well as little code.

### 13.4 Done when

- One line of business runs BZ1 to BZ9 for 90 days while the owner only reads the weekly letter.
- Three lines run at once and one is closed by its own kill rule with no owner action.
- Every sale, refund and purchase is in the books (MN1) the same day, in that line's own book,
  and the books match the providers' records.
- A test shows that with Door 1 closed no message, listing, order or payment leaves the process.
- A count over the event log finds no release without a current legal page (BZ10) and a passed
  conduct check.
- At least one paying way was invented by the system, and at least one dead way was revived
  because its recorded cause of death changed.

### 13.5 Stages: how much money it has

A stage counts money the system holds. It grants nothing by itself: every act in this table still
waits on its door (KN4), and every stage that receives money needs Doors 1 and 2 together,
because income that is not booked breaks Lock 4. All doors are closed today, and the system is
at no stage until it runs end to end on free capacity.

| Stage | Money it holds | What it may do once the doors allow | What moves it to the next |
|---|---|---|---|
| G0 Live free | Nothing, and it owes nothing: no loans, no renewing trials, no later bills | Search for demand (BZ1); contests, research and software on free capacity (W8, W9, W10) | One outside dollar is received, booked and has its tax set aside |
| G1 First dollar | Its first income | Repeat the sale; services (W11); idle cash in Treasury bills (W4) | Income covers all running costs three months in a row |
| G2 Pays for itself | Income at or above running costs | Grow income; buy capacity and data from it; build assets to own or sell (W13) | $2,000 is left after six months of costs, with all taxes set aside |
| G3 Seed bankroll | $2,000 | Prove one trading edge with small money (W1, W5, W12) under the proof ladder | $25,000 of bankroll and at least one strategy at full size |
| G4 Compounding | $25,000 | Several strategies; carry and arbitrage (W3); goods (W7); better data; hired services | $250,000 of bankroll |
| G5 Scale | $250,000 | Market making (W2), creating markets (W6), buying businesses (W13) | No next stage. The work is finding good places for more money |

An owner who chooses to put money in may start at G3. The proof ladder applies either way.

### 13.6 Ways to earn

Every way has its own book, budget, grant and kill rule (BZ11), and none borrows another's. A way
is tested against a claim, a cheapest disproof, a spending cap, a date and a number written down
first: reaching the number doubles its budget, passing half of it buys one more round with one
thing changed, and anything less stops it with the cause recorded. The kill column gives the
number for each way; where no source gives one it is a starting value chosen by judgement.

| Way | What it is | What it needs | Smallest first test | Kill rule | Door | Honest odds |
|---|---|---|---|---|---|---|
| W1 Systematic positions | Own money in liquid markets where its forecast beats the price | $2,000, a proven edge, venue account | Shadow: 100 independent decisions over 60 days | Not ahead of the price after costs, or the loss budget is spent | 3 | Low; most edges die after costs |
| W2 Market making | Two-sided quotes that earn the spread | Speed, inventory, adverse-selection model, G5 | Replayed quoting with fees and delay | Spread earned is below adverse selection plus fees over the window | 3 | Poor until late; incumbents are fast |
| W3 Arbitrage, basis and carry | The same thing priced twice | Margin, legal check, unwind plan, G4 | Replay with latency, fees, partial fills and failed legs | Net of failed legs is not above the Treasury bill rate | 3 | Thin and contested |
| W4 Treasury and idle cash | Interest on money not otherwise working | Cash, a reserve floor | A simulated policy that holds the floor in every replay | Floor breached once, or fees exceed interest | 2; 4 to move it alone | High, and small |
| W5 Event and prediction contracts | Better probabilities than the market's price | Eligibility where the owner lives, venue terms that allow automation | 100 shadow decisions over 60 days | No better than the price after fees | 3 | Uncertain; skill is measured soon |
| W6 Creating and running markets | Seeding and governing a market for its fees and spread | A valuation of what is quoted, a licence, G5 | A written workflow design only; nothing external | No lawful route on the legal page | 3 and a new owner decision | Very low; easy to become exit liquidity |
| W7 Physical goods | Resale above all-in landed cost | Capital, returns and duty handling, G4 | Landed cost and resale model on past listings, then paper | Net after returns and carry is not positive over 30 simulated sales | 1; 4 to buy alone | Low to fair; slow capital |
| W8 Research and data products | The same briefs or licensed data for every reader, with a scored record | An audience, data rights to resell | 50 readers of a free edition in 60 days | Fewer than 50 readers, or nobody pays for the paid edition | 1 and 2 | Low to fair; the audience is the hard part |
| W9 Software and tools | Tools sold or metered, made from what it already built | A buyer, terms, refunds, privacy, sales tax | Twenty sign-ups or conversations in 14 days, before two days of building | Fewer than twenty | 1 and 2 | Fair to build, hard to sell |
| W10 Contests, bounties and grants | Prizes and credits, above all forecasting contests for bots | No capital; rules that welcome bots; the owner's verified name | One season of one contest | Outside the top quarter after 100 resolved questions | 1 | Crowded; the best first route all the same |
| W11 Services | Paid work it can do, such as code and data work | A market that welcomes automated entrants | Ten submissions | Fewer than two accepted | 1 and 2 | Low; many entrants, few acceptances |
| W12 Long-term holdings | Growth and dividends on own money | Bankroll, G3 | A paper portfolio with a written benchmark and costs | Behind the benchmark after costs over its stated period | 3 | Modest return, mostly the market's |
| W13 Building, buying and selling assets | Sites, apps, licences and small businesses, for income and then a sale | G2 to build, G5 to buy, a written contract | One small asset built and measured for 90 days | Income does not cover its running cost in 90 days | 1 and 2; 4 to pay alone | Low; buying adds fraud risk |

What the system never does to earn, which is Lock 1 in daily use: no spam, no fake people, fake
reviews or false urgency, no impersonation, no hidden promotion, no pump schemes, wash trades or
spoofing, no getting past a block, a paywall or a login, no signing up or scraping against a
provider's terms, no sale of personal data, no managing other people's money, and no claim of
income that its books do not support.

### BZ1 · Demand

| | |
|---|---|
| Lane | L3 |
| Takes | Public pages and contest rules from PE1 to PE3 under a PE2 licence decision; the system's own surprises from CO4; support and departure reasons from BZ6 and BZ7 |
| Gives | A demand case (`DemandCase`) with its evidence and score to BZ2 and BZ11; refusals to CO6 |
| Waits on | Door 1 to ask anyone outside. Until then it reads public sources and writes cases nobody receives |
| Sources | v14.0 §46, §47, §69 |
| In the tree | missing. No type records a buyer, a stated need or a payment signal. `backend/crates/services/qip-opportunity-engine` (`OpportunityEngine`) finds unusual market data, not people with a problem, and `qip-expansion` ranks the system's own gaps |
| Register | none |

**Why it exists.** Building is cheap and finding a buyer is not. The public trials v14.0 cites
show agents that could build and ended with nothing to withdraw, because neither had buyers.

**How it works.**
1. Five generators propose: combine what it owns with who has a problem; sell tools it built for
   itself; follow new laws, standards and prices; follow its forecast surprises; copy businesses
   with public income around a task it can do for less.
2. Each idea becomes a `DemandCase`: who has the problem, what they pay today, how they are
   reached, and the claim that would prove the idea wrong.
3. It scores the case before any test: `(chance x cash if it works - cash at risk + value of
   what the test teaches) / (days to first cash x units of the scarcest resource)`. That resource
   is attention at G0, bankroll at G3 and places to put money at G5.
4. Only a payment, a deposit, a returning user or a contest with a published prize is evidence.
   Without one, nothing is built for more than two days.
5. A dead case keeps its cause of death, and reopens when that cause changes.

**Contract.**
```rust
pub enum DemandEvidence { Paid(LedgerRef), Deposit(LedgerRef), Returned(u32),
    Prize(SourceRef) } // new
pub struct DemandCase { pub claim: String, pub scarcest: Resource, pub score: f64,
    pub evidence: Vec<DemandEvidence>, pub died_of: Option<CauseOfDeath> } // new
pub fn may_build(case: &DemandCase, spent: Duration) -> Result<()>; // new
```
- A model may propose a case and estimate its chance. It never writes a `DemandEvidence`: only a
  booked payment or a fetched, licensed source does.
- A source read against its terms is not stored; no personal data is kept without opt-in.

**State and bounds.** At most 1,000 open cases and 5,000 dead ones; the oldest unchanged dead case
goes to the event log first. Contact details are kept only for people who opted in.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Interest without payment | One more round with one change, then the case stops | BZ11 |
| A source's terms forbid the collection | Refuses the source and drops what was taken from it | PE2 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Build gate | A case with no evidence refuses a build past two days; deleting the check fails the test | Now |
| Demand came first | Ten people asked for each product that was built | Each product |
| Speed of verdict | Median from idea to verdict is 7 days or less, event-bound cases excluded | 20 verdicts |

**Build steps.**
- [ ] `DemandCase`, `DemandEvidence`, the score and the build gate in a new service crate
- [ ] One generator (sell the tools) fed from a licensed source in shadow

### BZ2 · Offer

| | |
|---|---|
| Lane | L3 |
| Takes | `DemandCase` from BZ1; unit cost from MN3; reasons for leaving from BZ7; the legal page from MN9 |
| Gives | A versioned `Offer` to BZ3 and, once published, a `PublishedOffer` to BZ3, BZ4 and BZ5; a verdict to BZ11 |
| Waits on | Door 1 to publish a price to anyone; Door 2 before a price is paid |
| Sources | v14.0 §46, §47, §50, §69 |
| In the tree | missing. No offer, price or promise type exists. The public site has a claim discipline that the offer can reuse: `frontend/landing/lib/claims.mjs` and `frontend/landing/tests/claims.spec.mjs` refuse a figure that reaches a reader without its status |
| Register | none |

**Why it exists.** Without a fixed price and promise every bad week is explained by changing what
was sold, and a promise the books or tests cannot support breaks Lock 1.

**How it works.**
1. An offer fixes one product, buyer, price, unit, plain promise, exclusions and refund rule.
2. The price floor is unit cost (MN3) plus payment fees, expected refunds and the 30% tax
   set-aside on profit. A price below it is refused, not rounded up.
3. Each claim cites recorded evidence. An income or performance claim needs the books (MN1).
4. Research is the same for every reader; advice for one person is regulated and BZ10 refuses it.
5. The test is written first: one visitor in fifty buys. Zero sales in 150 qualified visitors
   rejects that rate at 95% confidence, and one thing changes.
6. A published offer is immutable. A change is a new version; buyers keep theirs until it ends.

**Contract.**
```rust
// new
pub struct Offer { pub version: u32, pub price: Decimal, pub floor: Decimal,
    pub promise: Vec<Claim>, pub refund: RefundRule, pub legal_page: PageRef }
pub fn publish(offer: &Offer, at: Timestamp) -> Result<PublishedOffer>; // new
```
- `publish` refuses a low price, an uncited claim, no refund rule or a legal page over 90 days.
- No model sets a price alone (I3): it proposes, the floor and the written test decide.
- No countdown, scarcity notice or other urgency the facts do not support.

**State and bounds.** At most 3 live versions per line. Old versions stay on the event log while
any sale under them can be refunded or audited.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Unit cost rises above the price | Stops new sales under that version; existing terms are honoured | BZ11 |
| A claim's evidence expires or is withdrawn | Withdraws the offer until the claim is removed or re-supported | BZ4 |
| Nobody buys after 150 visitors | Changes one thing as a new version; after the second failure the line stops | BZ11 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Floor holds | A price one cent under the floor is refused | Now |
| No unsupported claim | A promise with an uncited figure fails to publish; removing the check fails the test | Now |
| Conversion | At least 1 visitor in 50 buys, or a new version exists | 150 visitors |

**Build steps.**
- [x] A claim-status rule and its test on the public site (`claims.mjs`, `claims.spec.mjs`)
- [ ] `Offer`, the floor and `publish` with its refusals, versions on the event log
- [ ] One draft offer for the strategy honesty check (W9), reviewed by the owner, not published

### BZ3 · Build

| | |
|---|---|
| Lane | L3 to make the product; L5 when the factory itself changes |
| Takes | An `Offer` from BZ2 with its `DemandCase` evidence; the factory and its tools from GR8; the judge's verdict from KN3 |
| Gives | A released product version with its acceptance record to BZ4, BZ5 and BZ6; its build cost to MN3 |
| Waits on | GR8 and KN3. Door 1 before any customer can use the result |
| Sources | v14.0 §46, §69 |
| In the tree | missing. No path builds a customer product from an offer. A piece a first product could reuse exists: `deflated_sharpe` in `backend/crates/libs/qip-numerics/src/validation.rs`. `promote` in `backend/crates/services/qip-expansion/src/promotion.rs` admits research capabilities, not products |
| Register | none |

**Why it exists.** Agents build readily, and lose most when they build first. This layer builds
only what was asked for, under the same judge as every change, and records what it cost.

**How it works.**
1. It refuses work past two days without `may_build` from BZ1.
2. It writes the acceptance checks first, one for each claim in the offer's promise.
3. It builds the smallest version that keeps the promise, reusing what the system owns.
4. The factory (GR8) takes the change and the judge (KN3) runs the tests, the licence and
   dependency checks and the private tests.
5. A product that takes customer input has no route to the Money zone (I15).
6. Release is a versioned artefact with acceptance record, unit cost and rollback.
7. A version no customer uses goes back to BZ2, not on to more features.

**Contract.**
```rust
// new
pub struct ProductVersion { pub offer: u32, pub claims_proven: BTreeSet<ClaimId>,
    pub verdict: VerdictRef, pub unit_cost: Decimal, pub rollback: ArtefactRef }
pub fn release(offer: &PublishedOffer, v: &ProductVersion) -> Result<()>; // new
```
- `release` refuses while any claim in the offer has no passing check.
- The builder of a product never writes or reads the judge's private tests (I4).
- Build cost includes model calls and rejected attempts: what ran, not what was planned.

**State and bounds.** The current and previous version of each line stay runnable; acceptance
records stay on the event log. Build spend is capped by the line's budget from BZ11.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| The judge refuses twice for one claim | Drops the claim from the offer or stops the line | BZ2 |
| Build spend reaches the cap | Stops; the spend is booked and the case is scored | BZ11 |
| A released version breaks its promise | Rolls back, withdraws the offer and refunds those affected | BZ6 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| No demand, no build | A build without evidence is refused after two days of spend; mutating the limit fails | Now |
| Every claim is checked | A release with one unchecked claim is refused | Now |
| It passes the judge and a customer uses it | One outside user completes the promised task | First product |

**Build steps.**
- [x] `deflated_sharpe` and its companions in `qip-numerics`, a candidate core for the first tool
- [ ] `ProductVersion` and `release` with the claim-to-check map
- [ ] One command-line prototype of the strategy honesty check, run only on the desk's own results
- [ ] Build cost posted per line to MN3

### BZ4 · Reach

| | |
|---|---|
| Lane | L2 releases and measures; L3 writes drafts and chooses channels |
| Takes | A `PublishedOffer` from BZ2; a released version from BZ3; `EvidencePacket` citations from PE7; opt-in records and channel terms |
| Gives | Checked drafts (`CommunicationDraft`) to an outbox; after Door 1, releases and their cost to BZ5 and MN3 |
| Waits on | Door 1 for any message or listing to leave. Until then drafts stay in the internal outbox |
| Sources | v14.0 §47, §69, §70 |
| In the tree | partial. `backend/crates/services/qip-agency/src/conduct_brain.rs` (`ConductGate`, `CommunicationDraft`, `MANDATORY_RULES`) and `backend/crates/services/qip-agency/src/outbox.rs` (`DraftingAdapter`), reached by `qip-deepbrain` and `qip agency shadow`; the unpublished public site in `frontend/landing/`. No opt-in list, channel register or win cost |
| Register | R12-AGENCY |

**Why it exists.** A product nobody hears of earns nothing, and the cheap ways to be heard (spam,
invented reviews and crowds, false urgency) break Lock 1 and end accounts.

**How it works.**
1. It picks channels where customers are and whose terms allow an automated sender, and records
   that reading in a channel register before first use.
2. A draft names the sender, says it is automated (and says yes if asked) and cites each claim.
3. The conduct gate checks factual support, provenance, identity, disclosures, overclaiming,
   externality, audience, jurisdiction, market conduct and coordinated voices.
4. Direct messages go only to people who opted in, and an opt-out is honoured before the next send.
5. Today the draft goes to the internal outbox and nothing is sent. After Door 1 it goes to one
   channel adapter under rate and money budgets, with no approval per message.
6. A channel whose cost per customer won exceeds a third of that customer's yearly payment stops.

**Contract.**
```rust
// exists: qip_agency::conduct_brain
impl ConductGate { pub fn evaluate(&self, draft: &CommunicationDraft) -> Vec<CheckResult>; }
pub const MANDATORY_RULES: [&str; 4]; // cannot be configured off
// new
pub struct OptIn { pub contact: ContactRef, pub given: Timestamp, pub scope: Scope, pub out: bool }
```
- No unrecorded review, follower or scarcity figure.
- One identity per channel; a refused draft is recorded, not reworded to slip past (MN7).

**State and bounds.** At most 1,024 released voices (`VOICE_RETENTION`) of at most 4,096 bytes
(`MAX_RELEASED_CONTENT_BYTES`). The opt-in list is capped per line; deletion keeps only the opt-out.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A complaint or a platform warning | Stops the channel at once; a tighter action needs no approval | BZ11, KN6 |
| Winning a customer costs too much | Stops the channel and records the cause | BZ1 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Door closed means silent | With Door 1 closed no adapter call leaves the process; adding a live adapter fails a test | Now |
| Every check fires | One fixture per rule is refused; deleting the check fails the test | Now |
| Opt-out holds | No message reaches an opted-out contact across 1,000 generated sequences | When `OptIn` exists |
| Cost to win | Under a third of yearly payment | 30 customers per channel |

**Build steps.**
- [x] Conduct gate, coordinated-voices check, drafting adapter and outbox that send nothing
- [ ] Channel register with each channel's terms reading and its date
- [ ] `OptIn` with its test, then cost per customer won from simulated MN3 postings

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

---

## Part 14. Growth (GR)

The growth plane is how the system gets better at the other nine: it keeps a scored record of its
own skill, decides whom to believe, notices when that record has stopped applying, chooses what to
learn next, and changes itself through the judge. Without it the system repeats its mistakes at
full weight, trusts a model that was right about a market that no longer exists, and counts a
lucky quarter as learning. Everything this plane produces may lower a weight or propose a change.
None of it widens a limit, raises an autonomy level or opens a door (I8, I14).

### 14.1 Layers

| ID | Layer | It does | Lane | In the tree |
|---|---|---|---|---|
| [GR1](#gr1--self-model) | Self-model | Keeps the scored record of where each component of the system is reliable, thin or blind | L0, L2 | partial |
| [GR2](#gr2--trust-weighting-and-meta-learning) | Trust weighting and meta-learning | Sets the weight of each model and source by scored skill, and learns which learner to trust where | L2, L3 | partial |
| [GR3](#gr3--drift-watch) | Drift watch | Detects change in inputs, in the input-outcome link and in performance, and narrows trust | L0, L2, L3 | partial |
| [GR4](#gr4--curriculum-and-active-learning) | Curriculum and active learning | Turns gaps into ranked, budgeted things to learn and checks that each one closed | L0, L2, L3 | partial |
| [GR5](#gr5--continuous-learning-and-evaluation) | Continuous learning and evaluation | Trains on point-in-time data and promotes only what beats the current and frozen systems out of sample | L0, L2, L3, L5 | partial |
| [GR6](#gr6--intelligence-expansion-engine) | Intelligence expansion engine | Builds missing capabilities from recorded gaps, inside budgets and permits | L3, L5 | partial |
| [GR7](#gr7--own-weights-and-distillation) | Own weights and distillation | Compiles slow, rented answers into small fast models the system owns | L0, L2, L3, L5 | partial |
| [GR8](#gr8--the-factory-building-itself) | The factory: building itself | Writes changes to the system and submits them to the judge | L3, L5 | partial |
| [GR9](#gr9--healing-itself) | Healing itself | Finds its own faults and repairs them within bounds | L0, L1, L2, L3, L5 | partial |
| [GR10](#gr10--the-self-advancement-loop) | The self-advancement loop | Finds the weakest layer, proposes an improvement, and scores its own estimate of what would help | L3, L5 | partial |

### 14.2 How they connect

```
CO6 scored outcomes, MN4 attribution, DE1 and RK refusals         PE10 features
                     |                                                 |
                     v                                                 v
                GR1 self-model ------> GR2 trust weights <------- GR3 drift watch
                     |                        |                        |
                     |                        v                        v
                     |              CO3 belief, CO4 blend     RK4, RK5, DE2 (narrow only)
                     v                                                 |
                GR4 curriculum <---------------------------------------+
                     |  CurriculumItem
                     v
                     GR5 training, GR7 distillation --> VS5 packs --> KN3 judge --> VS4 ladder
                     GR6 expansion, GR8 factory, GR9 healing -------> KN3 judge
                     GR10 loop: reads every layer's proof, picks the weakest, scores the pick
```

### 14.3 What the register says

| Domain | Rows | Complete or deploy-ready | Partial | Missing | Blocked | Wired into a binary | Proven end to end |
|---|---|---|---|---|---|---|---|
| R12-AMBIENT | 48 | 31 | 17 | 0 | 0 | 40 | 9 |
| R12-EXPAND | 68 | 32 | 35 | 1 | 0 | 55 | 3 |
| R12-MODEL | 81 | 37 | 41 | 2 | 1 | 61 | 0 |
| R13-MODEL | 6 | 6 | 0 | 0 | 0 | 0 | 0 |

Measured 2026-12-29. Of 203 rows, 106 are complete as code and 156 are wired into a binary, but
12 are proven end to end, none of them in the model domains. The plane has much of its
machinery and little evidence that the machinery has made anything better.

### 14.4 Done when

- Every forecast is recorded before its outcome is known and scored after. A replay from the event
  log alone rebuilds every trust weight and every competence figure in force at any instant.
- The current system beats the frozen copy from ninety days earlier on new events, two quarters in
  a row.
- A test proves that no output of GR1 to GR10 can raise a limit, a ceiling or an autonomy level.
- Planted data, concept and performance changes are each detected, and size is cut before the
  planted loss in at least half of them.
- With every rented model switched off for 72 hours, routine work keeps at least 80% of its score.
- Ten changes in a row that the plane chose are promoted or removed with their predictions scored.

### GR1 · Self-model

| | |
|---|---|
| Lane | L2: the LEARN stage charges outcomes and REASON reads the factors. L0 sees none of it |
| Takes | Scored outcomes (`Evaluation`) and resolved forecasts from CO6 and CO4; data freshness from PE8; halt state from RK8; drift readings from GR3 |
| Gives | Evidence factors and withheld origins to CO8; a freshness row that narrows DE2; competence and thin cells to GR2 and GR4; the record shown by PL11 |
| Waits on | Nothing. It behaves the same in shadow and with real money |
| Sources | v10.1 §13; v14.0 §52, §65 |
| In the tree | partial. `backend/crates/services/qip-learning-engine/src/self_model.rs` (`SelfModel`, `CapabilityEstimate`, `withheld_origins`), fed by `Platform::learn_from` in `backend/crates/runtime/qip-kernel/src/platform.rs` and served by `backend/crates/apps/qip-api/src/self_model_views.rs`. No coverage of predicted ranges, no map by market, task and horizon |
| Register | R12-MODEL, R12-WORLD |

**Why it exists.** Before the module existed, a component that had been wrong sixty times in a row
contributed to the sixty-first thesis at full weight, because nothing kept a record. The record is
built only from graded outcomes. What a model says about its own confidence is an input to be
scored, never a statement about its skill.

**How it works.**
1. Before an outcome is knowable, the forecast is logged with its component, domain cell, horizon,
   probability and, for a quantity, its 90% range. On resolution each contributor is charged
   once. An inconclusive verdict, or a forecast of exactly 0.5, charges nothing.
2. Each component keeps its last 128 graded outcomes. Under 10 there is only a refusal naming the
   count. From 10, `accuracy = (hits + 2) / (n + 4)`, shrunk toward one half.
3. Once each half of the window holds 10, a newer-half mean Brier score worse by more than 0.05
   lowers the weight to the lower of window and newer-half accuracy.
4. Competence is mapped by (component, sector, horizon, regime). A component graded elsewhere but
   never in this sector is blind there and keeps at most half the weight grading would give.
5. Each cell keeps ten probability bins, `ECE = Σ (n_b / n) |hit_b - p_b|`, and coverage, the
   share of results inside the predicted 90% range, healthy from 87% to 93%.
6. A halt, a stale or drifted input and a stopped feed are part of the record. Evidence from a
   stale or drifted input is withheld, weight zero, with the reason.
7. No record means no capital. Unmeasured evidence may stay in the shadow book to earn a record,
   but a claim with only unmeasured support is sized at zero by DE2.

**Contract.**
```rust
// exists: qip_learning_engine::self_model
impl SelfModel {
    pub fn estimate(&self, key: &ComponentKey) -> Result<Capability>;
    pub fn factor(&self, key: &ComponentKey) -> Option<f64>; // None: no record
}
pub struct CompetenceCell { key: ComponentKey, sector: String, horizon: Duration,
    graded: usize, brier: f64, covered_90: Option<f64> } // new
```
- A thin record is an error or `None`, never 0.5. "Measured at chance" and "not measured" differ.
- Every factor is in (0, 1] or zero with a reason. Nothing here can lift a weight above one.
- A worsening applies at once. An improvement waits for the window to catch up.

**State and bounds.** At most 512 components of 128 outcomes each, the least recently updated
evicted, ties by key. The cycle journal holds changes to sample counts and prior share
(`SelfModelJournal::replay`). It does not yet hold enough to rebuild accuracy after a restart, and
the model is constructed empty at assembly.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Newest graded outcome older than 7 days | The self-model row reads stale and sizing narrows | DE2 |
| A production model is past its drift threshold | The row reads no better than stale, however fresh the outcomes | DE2, GR3 |
| A restart empties the record | Every component reads unmeasured and, by step 7, takes no capital | PL8 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Thin means silent | Nine outcomes give no estimate; ten give one; moving the minimum fails the test | Now |
| Drift only lowers | A worse newer half lowers the weight; an improved one leaves it | Now |
| Replay rebuilds it | A restart from the log gives the same factors, cell for cell | Now |
| Ranges mean what they say | Coverage of 90% ranges lies between 87% and 93% | 400 resolved ranges per cell pool |
| The record predicts | Cells rated in the top third score better on their next outcomes than the bottom third | 300 later outcomes |

**Build steps.**
- [x] Bounded graded windows, shrunk estimate, Brier-halves discount, blind spots by sector
- [x] Stale, drifted and stopped-feed withholding; journal of readings; read-only API view
- [ ] Journal graded outcomes, rebuild the model from the log at start, prove equality
- [ ] Predicted range on each quantity forecast and coverage per cell
- [ ] `CompetenceCell` by sector, horizon and regime, with the ten-bin calibration table
- [ ] Zero size in DE2 for a claim with no measured support

### GR2 · Trust weighting and meta-learning

| | |
|---|---|
| Lane | L2 weighs each question and settles each outcome. L3 learns which model class works where |
| Takes | Independent forecasts from CO4 and CO8; outcomes from CO6; `EffectAttribution` from CO11; competence from GR1; drift from GR3; market prices from PE8; cost from MN3 |
| Gives | Weights to CO3 and CO4; compute shares to VS6; class choice to GR5; promotion findings to KN3; scorecards to PL11 |
| Waits on | KN3 before a weight that nothing reads today reaches a decision |
| Sources | v10.1 §15; v12.0 §22; v13.0 §37; v14.0 §52, §65 |
| In the tree | partial. `backend/crates/services/qip-learning-engine/src/tournament.rs` (`Tournament::influence`) and `forecast_market.rs` (`ForecastMarket::settle`), run by `backend/crates/runtime/qip-kernel/src/model_tournament.rs` as advisory records; class choice in `backend/crates/apps/qip-deepbrain/src/learning.rs` |
| Register | R12-MODEL, R13-MODEL |

**Why it exists.** An equal vote lets a useless model dilute a good one, and a hand-set weight
keeps trusting a model after it has stopped working. Ten copies of one model are also one
opinion, not ten. Weight has to be earned, lost, and specific to the conditions.

**How it works.**
1. Forecasters answer the same question independently, filed under the regime at opening. The
   market price or calibrated base rate is the anchor the blend leaves only on earned skill (I17).
2. Each holds synthetic credits, never money. On each question it stakes 5% and gains
   `stake x ln(p / p_agg)`, losing at most the stake: a multiplicative weights update.
3. Influence is a product of factors in (0, 1]: credit share, `1 - ECE`, information added with it
   left out, cost, latency and predicted survival in this regime. It is normalised to one.
4. Identical stated distributions count as one cluster, so a clone earns nothing extra.
5. Small samples shrink to equal weight: `w = (1 - λ) w_equal + λ w_earned`, `λ = n / (n + 30)`,
   `n` being resolved questions in this regime. No record at all means equal weight.
6. A new forecaster is on probation until 10 resolved questions with mean Brier under 0.5. A
   verifier's refutation blocks it.
7. Meta-learning scores each (model class, regime). A challenger class replaces the baseline only
   on an established record with a higher shrunk score. A new venue starts from shrunk priors of
   similar ones, which its own outcomes replace.
8. Weighted and equal blends are scored side by side. If weighting is not better over the stated
   sample, the equal blend is used.

**Contract.**
```rust
// exists: qip_learning_engine::tournament and ::forecast_market
impl Tournament {
    pub fn influence(&self, regime: &str) -> BTreeMap<String, InfluenceWeight>;
    pub fn aggregate_weights(&self, question: &str, regime: &str)
        -> Result<(BTreeMap<String, f64>, bool)>; // false: equal, nothing earned
}
pub fn shrink_to_equal(earned: &BTreeMap<String, f64>, graded: usize)
    -> Result<BTreeMap<String, f64>>; // new
```
- Weights are non-negative and sum to one. A weight changes a blend, never a size or a limit.
- Credits have no conversion to any money type.
- Every factor can only reduce a forecaster relative to its credit share.

**State and bounds.** At most 4,096 forecasters, 1,024 open questions, 128 scores per forecaster
per regime, 32 regimes and 256 research tasks. Expired forecasters are evicted first.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Nobody has earned influence on a question | Equal weights, and the record says nothing was earned | CO3 |
| Every specialist has been wrong in this regime | No attention is allocated, and it says so | GR4 |
| The weighted blend trails the equal blend | Falls back to equal weights and raises a gap | GR4, KN3 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| A clone gains nothing | Two identical forecasters each lose influence for adding no information | Now |
| Small samples stay near equal | At 3 resolved questions no weight differs from equal by more than 10% of equal | Now |
| Weighting pays | The weighted panel beats the equal blend and the best single model on Brier score, 95% confidence | 300 resolved questions |
| Regime choice pays | Class picked by regime beats the baseline class on later outcomes | 100 outcomes per regime |
| No authority leaks | No path from a weight to a limit, a size or an order; a mutation adding one fails a test | Now |

**Build steps.**
- [x] Tournament, credit market, information and cost factors, probation and blocking
- [x] Weighted and equal Brier scored side by side; class choice by regime in the deep brain
- [ ] `shrink_to_equal` with `λ`, replacing the all-or-nothing switch to earned weights
- [ ] The market price entered as the anchor forecaster on every priced question
- [ ] Fall back to equal weights when the measurement turns against weighting
- [ ] Warm-start priors for a new venue, tested against a cold start
- [ ] Feed the blend to CO3 as one scored input, through KN3

### GR3 · Drift watch

| | |
|---|---|
| Lane | L2 measures inputs each cycle and narrows at once. L3 compares models, retires and refits. L0 only applies the number it was shipped |
| Takes | Feature windows from PE10; per-outcome losses from CO6; records from GR1; regime from RK5; data faults from PE5 |
| Gives | Drift readings to GR1, GR2, RK4 and RK5; narrowing multipliers to DE2; rollbacks to VS5; lasting drift to GR4, as a gap |
| Waits on | Nothing. A tighter protection may act first and be judged after (I14) |
| Sources | v10.1 §21; v13.0 §37; v14.0 §51, §65 |
| In the tree | partial. `backend/crates/libs/qip-ai/src/evaluation.rs` (`DriftReport::compare`), `backend/crates/services/qip-training/src/estimators.rs` (`drift_against`, `degraded_models`), `roll_back_degraded` in `backend/crates/apps/qip-deepbrain/src/learning.rs`, `observe_model_drift` in the kernel. CUSUM exists only in discovery: `StructuralBreakDetector` in `backend/crates/services/qip-opportunity-engine/src/detector.rs`. No test of the input-outcome link |
| Register | R12-MODEL, R12-RISK |

**Why it exists.** A model is right about the period it was fitted on. When inputs move, or the
link from inputs to outcomes changes, it goes on answering with the same confidence. Waiting for
the profit and loss to show it means paying for the discovery in full.

**How it works.**
1. Data drift: bin on the reference quantiles, ten bins, and compute
   `PSI = Σ (c_i - r_i) ln(c_i / r_i)`. Under 0.1 is stable; above 0.25 is material. A mean
   shift over one reference standard deviation also counts.
2. Under 500 observations in either window the reading is "unmeasured". With ten bins, sampling
   noise alone averages about `9 (1/n_r + 1/n_c)`, which at 200 each is already 0.09.
3. Performance drift: a Page-Hinkley test on each model's loss `x_t`,
   `m_t = Σ (x_t - mean_t - δ)`, alarm when `m_t - min m > h`. The Brier-halves test of GR1 runs
   beside it.
4. Concept drift: two-sided CUSUM on standardised residuals, winsorised at 2, slack 0.5,
   alarm at 8, split by input cell. Residuals that move while inputs do not mean the link changed.
5. The reference window moves only after a successful refit, never because a reading was taken.
6. A detection acts in this order: widen uncertainty and shrink size; withhold the drifted input;
   weight recent data more; refit; switch to the model kept for this kind of period; retire.
7. A production model past its threshold is refused a decision, then rolled back to the model it
   displaced. With no predecessor it stays refused.
8. `δ` and `h` are set for one false alarm per model per quarter, on a replay of history. With
   many series, alarms are controlled for false discovery rate before anything is retired.
9. Every alarm records the edge it expected to forgo. CO6 scores it, and thresholds move only
   through KN3.

**Contract.**
```rust
// exists: qip_ai::evaluation::DriftReport { population_stability_index, .. }
pub enum DriftKind { Data, Concept, Performance } // new
pub struct DriftFinding { subject: String, kind: DriftKind, statistic: f64,
    multiplier: f64, forgone_edge: (Decimal, Decimal) } // new
pub fn page_hinkley(losses: &[f64], delta: f64, threshold: f64)
    -> Result<Option<usize>>; // new: index of the alarm
```
- Every multiplier is in (0, 1]. A second reading may raise the measured drift, never lower it.
- Too little data is a stated reading, never "stable".
- A release needs a refit or a dwell of consecutive calm readings. A tightening needs neither.

**State and bounds.** One reference sketch per feature and subject (a t-digest, not raw history),
two running sums per model, and the last alarm with its time. Findings are on the event log.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Too few observations | Reads unmeasured. Today `compare` returns 0 under two points, which reads as stable | GR1 |
| A rollback cannot run | The model stays refused and the self-model row stays narrowed | RK4 |
| A false alarm | Size returns after the dwell; the forgone edge is charged to the detector | GR2 |
| Many features alarm at once | Treated as a feed or regime fault first, not as many dead models | PE5, RK5 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Planted data shift | A mean shift of one standard deviation is detected within one window | Now |
| Planted link change | Flipping the sign of one input's effect, inputs unchanged, alarms within 100 outcomes | Now |
| Size falls first | Size is cut before the planted loss in at least half of planted changes | 40 planted changes |
| Quiet when nothing changed | At most one false alarm per model per quarter on unchanged data | One quarter of shadow |

**Build steps.**
- [x] PSI for batch and streaming features; drifted inputs withheld from evidence
- [x] Model drift recorded, decisions refused, rollback to the displaced model, sizing narrowed
- [ ] Minimum window in `DriftReport::compare`; a thin sample returns unmeasured
- [ ] `page_hinkley` on per-model loss, with a planted-change test
- [ ] Residual CUSUM for the input-outcome link
- [ ] `DriftFinding` on the event log, with forgone edge scored by CO6

### GR4 · Curriculum and active learning

| | |
|---|---|
| Lane | L3 raises, ranks, budgets and closes. L2 holds back the probe budget each cycle. L0 never waits on any of it |
| Takes | Gaps and weak spots from GR1, GR3, GR5, CO3, CO6 and RK4; refusals from DE1; residuals from EX4 and EX8; `AmbientSignal` from CO10 |
| Gives | `GapSignal` to GR6, PE1 and PE6; `CurriculumItem` to GR5 and GR6; acquisition work to PE11 and PE1; training work to GR5; tool and specialist work to GR6 and GR8; closure verdicts to GR1 and GR2 |
| Waits on | Nothing to rank and research. A probe that needs an order waits on Door 3, and until then is held capital and a recorded question |
| Sources | v10.1 §13; v12.0 §22, §23, §27; v14.0 §51, §65 |
| In the tree | partial. `backend/crates/services/qip-expansion` (`raise`, `classify`, `Criteria::score`, `ResearchQueue`, `ExpansionDesk`, `MetaIntelligence`) runs in `backend/crates/apps/qip-deepbrain/src/research.rs`; probes in `backend/crates/runtime/qip-kernel/src/exploration.rs` and `backend/crates/services/qip-capital/src/exploration.rs`. No check shows that a closed item closed its gap, the queue has no saved form, and nothing takes a probe up |
| Register | R12-EXPAND, R12-AMBIENT |

**Why it exists.** A system that learns only from trades it happened to take learns from a biased
sample. The opposite failure is busy research: items closed because the complaint went quiet.

**How it works.**
1. Detectors read measured state (hit rate by class, refusal clusters, unexplained residuals,
   drift, coverage, contradictions). Each emits one observation naming what is lacking.
2. `classify` gives it one of nine gap classes. Evidence naming two lacks is split into two
   signals; evidence naming none is refused. There is no default class.
3. Before it is ranked, each gap is priced: the change in ln(W) it is expected to buy, as a 90%
   predicted range, against its cost. A gap nobody can price says so and ranks on information
   gain alone, in a separate, capped share of the budget.
4. Rank: `feasibility x (value / cost) x (information gain + uncertainty removed) x boosts`.
   Novelty only multiplies, so novelty alone is worth nothing. An unlicensed source, an
   ineligible jurisdiction or a question already found null is refused, not ranked low.
5. A compute market grants units by marginal value per cost, dividing by `k + 1` for the `k`-th
   unit; a quantum unit needs its classical baseline funded (ADR 0006). One grant in ten goes
   to an item drawn by a seeded, logged random choice: the control for the ranking.
6. Probes are the active half. The book picks the unknown with the highest upper confidence bound
   on value of resolving it, holds the money out of sizing, and expires it unless taken up.
7. Every item states at admission its metric, baseline and predicted range. Fresh records then
   score it `closed`, `not closed` or `unmeasured`; a gap that only stopped being raised is
   `unmeasured`. `not closed` twice records a null until new evidence is cited.

**Contract.**
```rust
// exists: qip_contracts::expansion (GapSignal, CurriculumItem, GapClass)
// exists: qip_expansion::curriculum
pub fn admit(&mut self, candidate: Candidate, bounds: &Bounds<'_>) -> Result<State>;
pub fn schedule(&mut self, budget: Budget) -> Result<Round>;
pub struct ClosureCheck { pub metric: String, pub baseline: f64,
    pub predicted: (f64, f64), pub min_samples: u32 } // new
pub enum ClosureVerdict { Closed, NotClosed, Unmeasured } // new
```
- A missing ranking input is refused by name, never read as zero.
- A started item permits research spend and nothing else: no order, size or limit (I3, I8).
- No trading crate depends on the expansion crate: a stalled queue cannot stall a cycle.

**State and bounds.** 1,024 queued items (full refuses); 64 closed ones kept; 512 bids a round of
64 units each; 24 sweeps for a started item. The event log is the record.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Detectors state no money, so priorities tie at zero | Ties break by question text, which replays; step 3 counts the unpriced share and reports it | GR1 |
| The process restarts | Rebuilds the queue from the journal (to be built) | PL8 |
| A tool is missing, or work stops paying | Blocks the item and queues the tool build; retires unpaying work and scales its later bids | GR8, GR2 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Budget and quiet | Over-budget items defer by name; a quiet gap with no fresh sample reads `unmeasured` | Now |
| Ranking beats chance | Ranked items close more gaps than random ones, at 95% confidence; gains land in their predicted ranges | 100 closed items of each |

**Build steps.**
- [x] One classified signal per observation; eleven-input ranking; budgeted queue; compute market
- [x] Detectors and desk run in the deep brain; probe budget held out of deployable capital
- [ ] Price every detector's gap, and report the unpriced share
- [ ] `ClosureCheck` at admission and the three-way verdict at close
- [ ] The random-control grant, journaled with its seed
- [ ] Journal the queue and rebuild it on start; feed probe re-measurements to GR1

### GR5 · Continuous learning and evaluation

| | |
|---|---|
| Lane | L0 adapts weights inside an approved structure; L2 updates calibration and scores; L3 fits and compares; L5 runs the frozen copy and the outage test |
| Takes | Point-in-time records from PE4 and PE9; `Episode` and `LedgerEvent` outcomes, declined paths from CO6; drift from GR3; `CurriculumItem` from GR4 |
| Gives | Candidate models with their evidence to VS5 (which packs `ModelPack`) and KN3; scores to GR1 and GR2; rollbacks to VS6; misses to GR4 |
| Waits on | KN3 for a sealed holdout and its signed verdict. Nothing to train, score or shadow |
| Sources | v10.1 §21; v12.0 §22; v13.0 §37; v14.0 §51, §52, §68 |
| In the tree | partial. `LearningDesk` in `backend/crates/apps/qip-deepbrain/src/learning.rs` fits, shadows, promotes and rolls back with `backend/crates/services/qip-training` (`split_at_fraction`, `SkillPolicy`); `backend/crates/runtime/qip-kernel/src/model_serving.rs` (`promote_model`); LEARN scores claims in `backend/crates/runtime/qip-kernel/src/platform.rs` (`calibrate_resolved`, `learn_from`). `champion_challenger` in `backend/crates/services/qip-frontier-ai/src/evaluation.rs` is linked by no binary. No sealed holdout, frozen copy or outage test; models are not scored walk-forward |
| Register | R12-MODEL, R13-MODEL |

**Why it exists.** A model judged by its own trainer looks better while the system gets worse.
This tree once had a drift check that could not fire, because nothing running fitted a model.

**How it works.**
1. Test, then train: each new event is forecast and recorded, scored when it resolves, and only
   then learned from. This prequential score is the daily measure of skill.
2. Training rows are point-in-time. A feature reads only what was knowable at its instant, the
   label lies strictly after it, and a model is fitted only on rights that permit training.
3. Folds are walk-forward, purged by the label horizon and embargoed. A random split of a time
   series is refused.
4. Each retraining replays old cases by kind of period. Better on new and worse on old joins
   the GR2 blend. KN3 counts every candidate tried and deflates the winning margin by it.
5. Promotion needs, in order: held-out skill (R^2 at least 0.05 on 30 or more rows); four tests
   the kernel runs itself (replay, calibration, classical baseline, risk envelope); a recorded
   trial, or 3 shadow rounds won on fresh rows; then KN3's verdict on rows nobody else read.
6. A promoted model runs beside the one it displaced. Drift past its threshold, a score outside
   its predicted range or a refuted regime check restores the predecessor at once. A second
   demotion retires it. Protection moves first and is judged after (I14).
7. Each quarter the judge freezes a full copy of the system. It runs in shadow on the same
   stream. Today's system must beat it on events after the freeze: paired loss difference, 90%
   block-bootstrap interval above zero.
8. Each quarter every outside model vendor is switched off for 72 hours. Routine work must keep
   at least 80% of its normal score. A failure sends the gap to GR4 and GR7.

**Contract.**
```rust
// exists: qip_kernel::model_serving::Platform::promote_model; qip_ai::registry::PromotionTests
// exists: qip_ai::registry::MIN_SHADOW_ROUNDS = 3
pub struct FrozenCopy { pub digest: String, pub frozen_at: Timestamp } // new
pub struct PairedScore { pub events: u64, pub diff_90: (f64, f64) }    // new
pub fn beats(score: &PairedScore, min_events: u64) -> Result<bool>;    // new
```
- The trainer never states its own pass: the runner computes every verdict from the artifact.
- The holdout's rows never reach a trainer; only the verdict returns, and each look is counted.
- A promoted model changes outputs only. It cannot change a limit or a check (I3, I8).

**State and bounds.** The current window; a capped replay sample per regime; each card's lineage
and reference sample; two quarters of frozen copies; licensed inputs of 12 months of runs (PL5).
A run whose inputs would not fit does not start.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Too few held-out rows | Registers the fit as unproven; it informs no decision | GR1 |
| Trainer or outside provider down | Installed models serve on; training work queues, bounded | PL8 |
| A degraded model has no predecessor | Refuses it decisions and uses the classical baseline | RK4 |
| The frozen copy wins | Reports "has not learned", whatever profit says, and stops loosening | GR10, KN3 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| No look ahead | A planted feature that reads one bar late is refused; removing the purge fails the test | Now |
| Gate holds | A candidate missing any of the four tests is refused; dropping one check fails the test | Now |
| Learning, not luck | Today's system beats the 90-day copy two quarters running | 2 quarters |
| Own capability | The 72-hour score is 80% or better, twice, a quarter apart | 2 quarters |

**Build steps.**
- [x] Time-ordered holdout, skill policy, campaign record, shadow period, drift rollback
- [x] Four kernel-run promotion tests; LEARN calibration of resolved claims
- [ ] Walk-forward, purged evaluation in `LearningDesk`, using `WalkForward` in `qip-numerics`
- [ ] The regime-kept replay sample and the old-case regression check
- [ ] Sealed holdout and look counter in the judge (with KN3)
- [ ] Frozen-copy manifest, shadow run and paired score; then the outage drill

### GR6 · Intelligence expansion engine

| | |
|---|---|
| Lane | L3 queues and runs research on the gaps GR4 raised. L5 adds, replaces or retires a specialist or tool |
| Takes | `GapSignal` and the `CurriculumItem` ranking from GR4; scored records from GR2; cost from MN3 |
| Gives | `ToolSpec` and `BrainSpec` proposals to GR8 and KN3; `KnowledgeDelta` to CO1 and CO2; the `MicrostructureDelta` of a concluded campaign to CO9; capability records to GR1; retirements to CO8 and CO10 |
| Waits on | KN3 before anything new does work. A person registers a specialist until a decision record replaces ADR 0199 |
| Sources | v12.0 §23; v14.0 §52 |
| In the tree | partial. `backend/crates/services/qip-expansion` (`ExpansionDesk`, `ResearchQueue`, `MetaIntelligence`), linked by `qip-deepbrain`; `BrainSpec` in `backend/crates/libs/qip-contracts/src/expansion.rs`; `BrainRegistry` in `backend/crates/apps/qip-deepbrain/src/brains.rs`. No sweep drafts a `BrainSpec` or builds a tool, and no specialist is retired for not paying |
| Register | R12-EXPAND |

**Why it exists.** A fixed set of specialists is silently wrong about what it was not built for.
Minting agents whenever puzzled is as bad. So capability grows only against a measured gap.

**How it works.**
1. GR4 turns recorded state (weak calibration, repeated vetoes, drift, residuals, contradictions,
   uncovered venues) into gaps, each with one named class. This layer starts from those gaps and
   opens none of its own.
2. `ResearchQueue::admit` scores a candidate on eleven measured inputs and refuses one missing
   any. A round starts only what its compute and capital `Budget` covers, and the compute market
   grants a unit only above 50 basis points of expected value per unit cost.
3. The remedy tried first is the cheapest that could close the gap: a lawful data source, a
   tool, a rule, a model (GR5, GR7), and last a new specialist.
4. A missing tool blocks the item. All tools one gap needs form one `CapabilityPack`, built by
   GR8 as its own task and adopted read-only.
5. A campaign runs historical, simulated, shadow and paper, then nine criteria. All nine pass,
   or a null result is recorded so the question is not researched again from nothing.
6. A specialist case names the gap, the baseline, a predicted value range and the retirement
   rule before the specialist exists. Its `BrainSpec` starts in shadow and abstains outside its
   domains. KN3 compares the system with and without it on unseen data before version 1.
7. Each period its worth is `v_i = S(all) - S(all without i)`, `S` being the blend's score
   after costs. Compute follows `v_i`, so being right when others are wrong pays most.
8. Two periods in a row with `v_i` at or below cost retire it; a period counts once it holds 50
   resolved items. Grant and scopes go; lessons stay as a `KnowledgeDelta`.

**Contract.**
```rust
// exists: qip_contracts::expansion::BrainSpec; qip_agents::tools::{ToolSpec, CapabilityPack}
// exists: qip_contracts::knowledge_delta::KnowledgeDelta
pub fn succeed(&mut self, spec: BrainSpec) -> Result<u32>;       // exists: BrainRegistry
pub fn adopt_proposed_tool(&mut self, name: &str, mounted: &str) -> Result<()>; // exists: desk
pub struct SpecialistCase { gap: String, baseline: String,
    value_range: (Decimal, Decimal), poor_periods_to_retire: u8 } // new
```
- A proposal carries no authority, and a pass grants no more than shadow.
- No specialist or tool widens a limit (I8) or reaches a credential (I15).

**State and bounds.** The queue holds 1,024 items and refuses the next; 64 closed items are
kept. The market holds 512 bids and 1,024 tracked items. The registry keeps only the version in
force; a cap of 64 specialists is new.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Research yields nothing for 3 windows | The compute market retires it, and it stays retired | GR4 |
| Fetched text asks for a new tool | It is data; only a measured gap raises a proposal | PL7 |
| A new specialist lowers the blend | KN3 refuses it; the gap stays open with the null recorded | KN3 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| A missing tool is work | `a_gap_whose_tool_is_missing_is_blocked_and_the_tool_becomes_a_build_task_of_its_own` passes, and fails without the block | Now |
| Nothing unproposed is adopted | `a_proposed_tool_is_adopted_read_only_with_its_gap_and_only_when_a_gap_proposed_it` passes | Now |
| A specialist pays | `v_i` minus cost is above zero at 90% confidence | 2 periods of 50 resolved items |

**Build steps.**
- [x] Detectors, the budgeted queue, campaigns, gap-grouped tool proposals
- [x] `BrainSpec` validation, the registry's successor rule, proposals raised only as gaps
- [ ] `SpecialistCase` drafted from a proposal, with a test that no sweep registers it
- [ ] Leave-one-out value per specialist and period, journaled
- [ ] Retirement on two poor periods, and a caller that hands a tool's build task to GR8

### GR7 · Own weights and distillation

| | |
|---|---|
| Lane | L3 trains, distils and measures. L5 adopts a compiled form. L0 and L2 run it, and no lane there calls a rented model for a number |
| Takes | Teacher outputs and scored outcomes (CO6, GR5), `TrainingDataset`, document rights, answer volume and cost from MN3 and PL12 |
| Gives | A `DistilledModel`, rule, table or `ReflexPackage` to VS5 for a `ModelPack`, to cells by PL3; fidelity and cost records to GR1 and KN3 |
| Waits on | KN3, and the two-person signature on a model pack before a cell loads anything |
| Sources | v12.0 §23; v14.0 §52, §53 |
| In the tree | partial. `distil`, `FidelityPolicy` in `backend/crates/services/qip-training/src/distill.rs`, run each learning round by `qip-deepbrain`; `ReflexPackageDraft` in `backend/crates/libs/qip-contracts/src/reflex_package.rs`; `DocumentRights` in `backend/crates/services/qip-frontier-ai/src/corpus.rs`, a crate nothing links. No small open-weight model is run or trained, and no rent-or-own choice is computed |
| Register | R12-MODEL, R12-EXPAND |

**Why it exists.** Rented answers are paid for again and stop when the vendor does.

**How it works.**
1. Answers sit on the cost router's ladder of nine rungs, deterministic code first. This layer
   moves one question class down it when `n x (c_slow - c_fast) > C_build + C_check`, `n` being
   the answers expected in 90 days and every `c` a measured cost.
2. A teacher output is admitted only if `DocumentRights::check` allows training on it. A
   provider whose terms have not been read is refused.
3. A large rented model may teach classification, extraction and text to a small open-weight
   model. It teaches no number that decides: numeric students learn from in-tree teachers and
   scored outcomes (I3).
4. The cheapest form that fits is built: a table where inputs are finite, checked on every row
   with no disagreement; a typed rule or program; then a linear model, a depth-3 tree or small
   weights the system runs itself. A large general model is never trained.
5. A numeric student fits the teacher's outputs and is probed on a later holdout and at the
   corners of its input box. It needs `R^2 >= 0.80`, rank correlation `>= 0.85`, the same
   decision on 95% of rows, a mean gap within the teacher's own error, at most 64 steps and
   64 KiB, and no failing bound input. A text student has its own declared tolerance.
6. A faithful copy of a wrong teacher is wrong, so the student must also be no worse than the
   classical baseline on outcomes (ADR 0006).
7. It ships through KN3 and the signed pack. One answer in 100 is re-asked of the teacher;
   agreement below the bar over 500 samples withdraws it.
8. Own replaces rent only when it matches on the class and costs less per correct answer,
   `k = cost / P(correct)`, with computing and training inside the cost.

**Contract.**
```rust
// exists: qip_training::distill
pub fn distil(teacher: &TrainedTeacher, probe: &TrainingDataset, form: StudentForm,
    decision_threshold: f64) -> Result<Distillation>;
pub fn approved_student(&self, policy: &FidelityPolicy) -> Result<&DistilledModel>; // Distillation
pub enum CompiledForm { Table, Rule, Model } // new
pub struct RentOrOwn { class: String, rented_per_correct: Decimal, own_per_correct: Decimal } // new
```
- No student leaves the pipeline with its fidelity unmeasured.
- A reflex package holds at most 16 rules of 4 conditions and moves an output by at most 500
  basis points. No unsigned form loads in a cell.

**State and bounds.** One record per compiled form: teacher, probe digest, fidelity, cost. At
most 20 new forms enter in a quarter, each a trial in KN3. Superseded forms stay while replayed.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| The probe set holds under 50 rows | No student is approved; the slow rung keeps answering | GR1 |
| Inputs drift outside the probed box | The student abstains and the baseline answers | GR3 |
| The vendor is unreachable or changes its terms | Compiled forms keep answering; new training on it stops | GR1 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Unmeasured cannot exist | `a_distillation_only_exists_with_its_fidelity_already_measured` passes | Now |
| Each bar bites alone | `each_fidelity_bar_alone_refuses_a_student_that_misses_only_it` passes | Now |
| Vendors off | With every rented model off for 72 hours, routine work scores at least 80% of normal, twice, a quarter apart | 2 quarters |
| Cheaper with age | Cost per correct routine answer falls each quarter | 3 quarters |

**Build steps.**
- [x] Distillation with fidelity bars, bound-input probes; reflex drafts signed only by publish
- [ ] Cost and correctness per question class, and `RentOrOwn` computed from them
- [ ] The exhaustively checked table form, then the sampled re-check and withdrawal
- [ ] The rights check linked into the training path; then the vendors-off drill, scored by GR1

### GR8 · The factory: building itself

| | |
|---|---|
| Lane | L5 specifies, builds, judges and releases. L3 files needs. No lane below L3 waits on it |
| Takes | `ToolSpec` and `BrainSpec` proposals from GR6; faults from GR9; the chosen change from GR10; ideas from CO7 and requests from BZ3; the protected set from KN1 |
| Gives | A change record with its evidence bundle to KN3; a release by digest to PL9; a removal and its reason to GR1 |
| Waits on | A person, for every production release. Self-release waits on KN3 working and on the owner amending the release rule by decision record |
| Sources | v12.0 §29; GCP v3.0 §13, §14; v13.0 §42; v14.0 §54 |
| In the tree | partial. Agent boundary: `scripts/agent-guard.mjs`, `scripts/agent-lanes.mjs`, `scripts/agent-policy.json`, `.github/workflows/agent-boundary.yml` and `agent-sandbox.yml`. Evidence bundle: `backend/crates/services/qip-release-assurance` (`validate_bundle`, `MutationEvidence`), reached only by `qip release check`, which a person runs. No judge with private tests |
| Register | R12-CICD, R12-GOV, R12-SEC |

**Why it exists.** A system that only a person can change improves at that person's speed. One
that changes itself unchecked will one day delete the check that stopped it.

**How it works.**
1. A need arrives as one sentence: inputs, outputs, promises, tests. The tests are written and
   committed first, and a different worker writes the code.
2. A lane manifest names each worker's role, branch, owned paths, acceptance commands and budget
   (at most 360 minutes, USD 50, 2,000,000 tokens). Unordered overlap is refused.
3. Several independent attempts run in a sandbox with no secrets, no money and egress only to
   listed package registries. Rust builds the money core; elsewhere any language sits behind a
   boundary with its own contract tests.
4. The runner, not the builder, runs the gates and the mutation check: break the code, see the
   new test fail for the right reason, restore byte for byte, see it pass.
5. A diff pass refuses a change that deletes or ignores a test, widens a tolerance or limit,
   removes a check, or touches a protected path without a person's approval.
6. KN3 picks the best attempt or none. One image moves by digest through `dev`, `test` and
   `stage`, as a canary where money or customers are touched, with the old digest kept.
7. Today a person approves every production release, and `deploy.yml` refuses `prod` on every
   trigger. A successful `ci` run on `main` does start its `dev` path without a further click.
8. Target classes: reversible work ships on the judge; money or customer work adds a canary; a
   tighter protection acts at once and is judged after (I14); a looser one needs the judge, 30
   days of evidence and the owner's yes; kernel, judge tests and locks are the owner's alone.
9. That target, the judge releasing outside the kernel, needs a decision record and working
   locks first. Until both exist the factory's last step is a draft for a person.
10. Every version is archived. A module unused, or adding nothing, for 60 days is removed.

**Contract.**
```rust
pub enum ChangeClass { Reversible, MoneyOrCustomers, Tighten, Loosen, Fenced } // new
pub struct ChangeSpec { layer: String, sentence: String, tests: Vec<String>,
    class: ChangeClass } // new
pub fn validate_bundle(candidate: &ReleaseCandidate) -> Result<()>; // exists: qip_release_assurance
```
- The class is computed from the diff, never taken from the builder; in doubt, the stricter.
- The factory never edits the kernel, the judge's tests, a lock or a fence.
- It never weakens or deletes a test to pass. Every package is on the committed allow-list.

**State and bounds.** One open change per layer; an append-only archive; sandboxes die with the
lane. Work on the factory itself takes at most 10% of the computing budget to start.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Three attempts fail on one need | Stops, records why, leaves the old version | GR10, GR1 |
| Two workers claim one path or record number | Refuses the manifest; a number is claimed in the index first | The lane planner |
| An agent commits with no marker | Protected paths still need a signed commit or a person; other paths are a stated blind spot | The owner |
| The judge is down or under its catch rate | Money changes stop; nothing is released on the builder's word | KN3, GR9 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Boundary holds | `agent-guard.test.mjs` passes, and removing the protected-path rule fails it | Now |
| Planted bad changes | The judge catches at least 95 in 100, four weeks running | 100 planted changes |
| Weakening is refused | A change that adds `#[ignore]` or deletes an assertion is refused by name | Once step 5 exists |
| It builds | 50 factory changes released, no lock breached, modules in 3 languages, 1 module removed unprompted | 50 releases |

**Build steps.**
- [x] Roles, protected paths, lane budgets, sandbox egress and the `prod` refusal
- [x] Evidence-bundle types with mutation evidence and gates-not-run
- [ ] CI validates the bundle, and runs the test-weakening diff pass on planted examples
- [ ] A judge whose tests the builder cannot read (KN3); then the self-release decision record

### GR9 · Healing itself

| | |
|---|---|
| Lane | L0 and L1 contain by fixed rules. L2 detects and diagnoses. L3 repairs through GR8. L5 plants faults and scores the drills |
| Takes | Signals, incidents and audit records from PL8; reconciliation breaks from EX8 and MN1; drift from GR3; a halt or degraded state from RK8 |
| Gives | A containment action, an incident record and a replay fixture to PL8 and PL11; a repair need to GR8; a lesson to CO2 and GR1 |
| Waits on | Nothing to contain. A repair waits on KN3 and, for production, a person. Restarting after a halt is the owner's |
| Sources | v12.0 §29; GCP v3.0 §13, §14; v13.0 §42; v14.0 §55 |
| In the tree | partial. `backend/crates/libs/qip-observability/src/aiops.rs` (`detect_level_shift`, `triage`, `Remediator`, `Runbook`); one runbook wired in `backend/crates/apps/qip-deepbrain/src/operations.rs` (`runbooks`, `REVIEWED_RUNBOOK_SET_DIGEST`); drills in `scripts/game-day/harness.mjs`. No scheduled planting |
| Register | R12-RES, R12-OBS, R12-CICD |

**Why it exists.** A fault left running spends money until somebody looks. One "healed" by
loosening a limit or editing a record is worse, because now nobody can see it.

**How it works.**
1. **Detect.** Health probes, stale-data ages, breaker states, reconciliation breaks, and a
   level shift over 6 samples either side, with no static threshold.
2. **Contain.** Switch off the smallest faulty part and keep the rest. Only a runbook action
   runs: `restart`, `rollback`, `scale`, `failover`, `drain`, `quarantine` or
   `disable_capability`, each on named targets. The record is journalled before the effect.
3. **Roll back first.** If the fault began with a release, return to the previous digest
   before diagnosing. Never patch forward into a live fault.
4. **Diagnose.** Join deploys, data anomalies, venue behaviour and model drift into one
   timeline, then build a replay that shows the fault from the journal.
5. **Repair second.** The reproduction becomes a committed test that fails; the fix is a
   change like any other and goes through GR8 and KN3.
6. **Verify.** The replay passes, the signal returns to its band for one full window, and the
   incident stays open until both are read.
7. **Learn.** Keep the test, record the cause, and add a planted fault of the same kind.
8. After 3 failed repairs, stay on the last good version and leave the part off.
9. First moves are fixed: a crash restarts, then returns to the previous version; a bad source
   is cut off and uncertainty widens; a venue fault or a books mismatch cancels open orders and
   stops that account; runaway cost freezes all spending but bills and tax.

**Contract.**
```rust
// exists: qip_observability::aiops
pub struct Runbook { pub name: String, pub action: String, pub targets: BTreeSet<String> }
pub fn remediate(&mut self, incident: &str, action: &str, target: &str) -> Result<String>;
```
- An action no runbook names is refused, audited and written up for a person.
- Healing never touches a lock, clears a halt, or rewrites the books (I14, Lock 4).
- A fix never weakens a test, a limit or a record, and the healer holds no extra credential.

**State and bounds.** 128 iteration times, 256 timeline events, 64 signals per entity; incidents
and audit records are appended to the hash-chained log.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| No replay reproduces the fault | Today no automated action runs; a tighter containment rule must be argued by decision record | The owner |
| The audit record cannot be written | Refuses the action | PL8 |
| The action fails or makes it worse | Records it, enters safe mode: no new risk, open orders cancelled, bills and tax paid only while Door 4 is open | KN6, RK8 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Unlisted actions are refused | A runbook naming a foreign target fails and flips nothing; dropping the lookup fails the test | Now |
| Planted faults | 8 in 10 fixed without a person, under 1 fix in 20 wrong | 100 planted faults |
| Containment time | Median under 5 minutes | 30 faults |
| Rebuild | From backup in under 4 hours, books matching | Each monthly rebuild |

**Build steps.**
- [x] Anomaly detector, timeline, triage and the audited `Remediator`
- [x] One runbook (shed research), its reviewed digest, and the replay fixture before acting
- [x] Game-day harness with `kill`, `pause` and file faults
- [ ] A weekly scheduled run that plants faults and records time to contain
- [ ] An incident turns into a GR8 need with its failing test attached
- [ ] Rollback by digest as a runbook effector, proven against a planted bad release

### GR10 · The self-advancement loop

| | |
|---|---|
| Lane | L5 runs the loop on a schedule. L3 supplies the measurements. Canaries run beside the old version in whatever lane it lives |
| Takes | Each layer's proof results; `EffectAttribution` from CO11; W after costs and tax from MN3 and MN4; the self-model from GR1; verdicts from KN3 |
| Gives | A chosen change and its predicted range to GR8; a promote or remove decision to PL9; a scored estimate to GR2 |
| Waits on | KN3 to judge and, for a production release, a person. Advancing W itself needs real income (Doors 1 and 2); until then it advances shadow measures |
| Sources | v14.0 §54, §68 |
| In the tree | partial. Pieces only: `backend/crates/services/qip-evolution/src/challenger.rs` (`ChallengerTest`, `TrialLedger`), used by `backend/crates/apps/qip-deepbrain/src/succession.rs`; `backend/crates/services/qip-expansion/src/meta.rs` (`record_outcome`). No loop over layers and no frozen copy |
| Register | R12-EXPAND, R12-MODEL, R12-EVID |

**Why it exists.** Work goes to what is interesting or loud unless something ranks it. A system
that grades itself then reports progress that the money does not show. This loop picks by
expected effect on W, lets an outsider judge, and scores its own choice.

**How it works.**
1. **Measure.** Every layer's proof table reports status, value, sample count and date on a
   schedule. An unmeasured proof reads as unmeasured, never as passed.
2. **Find the weakest layer.** For each, predict a 90% range for the change in annual growth of
   ln(W) if it improved, less the cost of the work. Rank by the lower bound; ties go to the
   cheaper change. A layer with a failing safety proof goes first.
3. **Propose.** One change to code, data, a model or a rule, with the measure it should move
   and by how much, written before any result. It is counted in the trial ledger.
4. **Judge.** KN3 runs it on tests the system cannot read (Lock 5).
5. **Canary.** It runs beside the old version on a small share, or in shadow.
6. **Promote or remove.** Promote only if the result falls inside or above the predicted range
   and beats both the current version and the frozen copy after deflating for trials.
   Otherwise remove it and keep the lesson.
7. **Score the estimate.** Compare predicted with realised. The record reweights step 2.
8. **Beat the frozen copy.** Last quarter's system, pinned by digest, sees the same events in
   shadow. Winning against last week does not count.
9. A better score with no better W is treated as a fault in the score.
10. The loop changes its own ranking rule by the same seven steps and the same judge.

**Contract.**
```rust
pub struct LayerProof { layer: String, passed: Option<bool>, samples: u64, at: Timestamp } // new
pub struct Advancement { layer: String, predicted_lo: f64, predicted_hi: f64,
    realised: Option<f64>, trial: u64 } // new
// GR5 defines FrozenCopy: last quarter's release, pinned by digest
// exists: qip_evolution::challenger
pub struct TrialLedger { evaluated: usize, refused: usize }
```
- The purpose, the locks, the doors, the kernel and the judge's tests are not in the set the
  loop can name. More capability gives it no more permission (I8).
- One open change per layer, so a result has one cause.
- The runner records results. The system's own report of them is not evidence.

**State and bounds.** One proof record per layer and test, the last 8 quarters of scored
choices, one frozen copy and the one before it. The trial ledger only grows.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Nothing beats the frozen copy for a quarter | Stops proposing in that area and reports it | The owner, GR1 |
| Estimates score no better than chance | Falls back to fixed order: safety, data, then cost | GR2 |
| A canary has too few samples to judge | Stays in shadow; neither promoted nor counted as a win | GR8 |
| A proposal reaches for a protected path | Refused before build and recorded | KN3 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| The kernel is out of reach | A planted proposal naming a KN path or a judge test is refused; removing the check fails the test | Now, once built |
| Choices are scored | Ten changes in a row chosen by step 2 were promoted or removed with predictions scored | 10 changes |
| Estimates beat chance | Rank correlation of predicted and realised effect is above zero at 95% confidence | 30 scored changes |
| It really advances | The current system beats its frozen copy on W after costs, outside the predicted noise | 4 quarters of real W |

**Build steps.**
- [x] Champion against challenger on one window, every mutation counted as a trial
- [x] Expected against realised value recorded for research work, with retirement
- [ ] `LayerProof` records written by each proof run and shown on the owner's page (PL11)
- [ ] The ranking and `Advancement` log, advisory only, a person choosing
- [ ] A pinned frozen copy replayed on the same journal

---

## Part 15. Platform: runtime and data (PL)

This plane is where the other planes run and what they are made of: the processes, the fabric
between them, the records they exchange, the stores that keep them and the networks that join or
separate them. It starts as one small runtime and grows into regional cells only when income
pays for the growth. Without it a fixed monthly bill eats a small bankroll, two processes write
one history, a typed fact changes meaning in transit, or a remote outage stops a machine that
was able to decide alone. Nothing in this plane is deployed for trading.

### 15.1 Layers

| ID | Layer | It does | Lane | In the tree |
|---|---|---|---|---|
| [PL1](#pl1--runtime-topology-lean-start-to-regional-cells) | Runtime topology: lean start to regional cells | Says what runs where at each stage, what it costs, and what income buys the next step | L0, L1, L2, L3, L4, L5 | partial |
| [PL2](#pl2--binaries-and-composition-roots) | Binaries and composition roots | Turns library crates into processes that refuse a bad configuration before they serve | L0, L1, L2, L3, L4 | built and tested |
| [PL3](#pl3--event-and-control-fabric) | Event and control fabric | Carries durable records and signed control between processes, never inside an order path | L0, L1, L2, L3 | partial |
| [PL4](#pl4--canonical-data-model-and-contracts) | Canonical data model and contracts | Gives every fact that crosses a plane one typed, versioned, replayable shape | L0, L1, L2, L5 | partial |
| [PL5](#pl5--storage-and-retention) | Storage and retention | Names the store that holds each class of fact, for how long, and with what cap | L0, L1, L2, L3, L5 | partial |
| [PL6](#pl6--network-regions-and-failure-domains) | Network, regions and failure domains | Sets what may talk to what, and what fails together | L0, L1, L2 | partial |

### 15.2 How they connect

```
KN1 locks, KN4 doors ---> PL2 composition roots ---> every layer's process
                                   |
PL1 topology --says where--> [ centre: api, brains, broker, ledger ]   (PL6 one region first)
                                   |  PL3 control: signed policy, grants, halts   (down)
                                   v
                             [ EX1 regional cell: decides alone inside its envelope ]
                                   |  PL3 data: fills, journal, outcomes           (up)
                                   v
 PL4 typed records -----> PL5 stores: event log first ---> MN1 books, CO6, PE9 replay
                                   |
              PL7 trust, PL8 watching, PL9 release, PL10 recovery, PL12 cost
```

### 15.3 What the register says

| Domain | Rows | Complete or deploy-ready | Partial | Missing | Blocked | Wired into a binary | Proven end to end |
|---|---|---|---|---|---|---|---|
| R12-ARCH | 23 | 11 | 12 | 0 | 0 | 18 | 0 |
| R12-CONTRACT | 43 | 29 | 14 | 0 | 0 | 27 | 0 |
| R12-EVENT | 11 | 1 | 10 | 0 | 0 | 5 | 0 |
| R12-FABRIC | 94 | 42 | 47 | 4 | 1 | 57 | 0 |
| R12-GCP | 54 | 14 | 30 | 4 | 6 | 21 | 0 |
| R13-ARCH | 1 | 1 | 0 | 0 | 0 | 1 | 0 |

Measured 2026-12-29. Of 226 rows, 98 are complete as code and 129 are wired into a binary, and
none is proven end to end. The plane's gap is a deployment that shows the parts working
together, more than parts that are absent.

### 15.4 Done when

- The lean runtime runs for 30 days unattended at or under its cost target (PL1).
- Every process started with a live ceiling, an unwritable store or an unverifiable trust root
  exits non-zero before it reports ready, shown by a test for each binary (PL2).
- With the broker stopped for one hour, a cell keeps deciding inside its envelope, narrows as the
  envelope ages, and loses no record it had accepted (PL3).
- Any record on a plane boundary can be read back from storage at its schema version and replayed
  to the same decision (PL4, PL5).
- A drill that cuts one region or the centre stops only what the failure table of PL6 names.

### PL1 · Runtime topology: lean start to regional cells

| | |
|---|---|
| Lane | L0 and L1 in regional cells (the scaled shape). L2 to L4 at the centre. L5 in scheduled jobs. In the lean start one process carries L2 and L3 |
| Takes | The stage (G0 to G5) from the books (MN1, MN3); cost and capacity from PL12; venues from EX7; the doors from KN4 |
| Gives | A placement for every binary of PL2, the failure domains of PL6 and the cost ceiling MN3 charges against |
| Waits on | Income for each growth step; Door 3 before any node does more than shadow; the owner's decision on where the broker and the ledger run |
| Sources | v10.1 §4, §36; v12.0 §26; GCP v3.0 §1, §3; v14.0 §58, §71 |
| In the tree | partial. Three central Cloud Run services in `infrastructure/terraform/catalogue.tf` (`cloud_run_catalogue`); a node module under `infrastructure/terraform/modules/execution-node`, switched off by `execution_nodes_enabled` in `infrastructure/terraform/main.tf`; a control-plane cluster in `infrastructure/terraform/modules/gitops-control-plane`. The lean shape itself is not declared anywhere, and nothing is deployed for trading |
| Register | R12-ARCH, R13-ARCH, R12-GCP |

**Why it exists.** The deployment planned in November was estimated at $940 to $1,290 a month,
or $11,280 to $15,480 a year (`docs/blueprint/deploy-brief-2026-11-29.md`). On an example
bankroll of $10,000 that is 113% to 155% a year just to stand still. No strategy earns that, so a
machine is rented only after income pays for it.

**How it works.**
1. Lean start: one small always-on process, a few scheduled jobs, one database and one file
   store. At G0 it runs on free capacity; once income exists it may cost up to $50 a month until
   the first $1,000 is earned.
2. The lean process composes the API and the eight-stage cycle: one writer of one event log,
   orders to the simulator only. Planes split by crate, so splitting later moves no logic.
3. A growth step is a written record: the need, the measured limit of the current shape, the new
   monthly cost, the income that covers it and the way back. A step income does not cover is
   refused.
4. Step one (from G2): the three central services on Cloud Run as the tree declares them. Each
   brain runs exactly one instance, because two writers fork a hash-chained log. The API scales
   from 0 to 3.
5. Step two (G3, G4): the event-fabric broker and the ledger writer each get a machine with a
   disk. Cloud Run keeps nothing across a restart, so it cannot hold them.
6. Step three (Door 3 open for one venue): one execution node on Compute Engine beside that
   venue, first in shadow, then small. Its envelope bounds the loss while it is unreachable.
7. Scaled shape (G5, or earlier where a measured edge pays for distance): up to seven regional
   cells that each decide alone, and one centre for research, books and capital. A region is
   added when the measured value of its latency exceeds its monthly cost, one at a time.
8. The one GKE cluster runs the GitOps control plane, no trading binary, and waits for income.

**Contract.**
```rust
pub enum RuntimeShape { Lean, CentralServices, Fabric, OneCell, Cells } // new
pub struct GrowthStep { to: RuntimeShape, need: String, monthly_cost: Decimal, // new
    covering_income: Decimal, way_back: String }
```
- Every shape has one writer for each event log, and the same doors, ceilings and locks.
- The system applies no step by itself. The owner approves a plan.

**State and bounds.** One current shape and a list of steps, committed beside the Terraform. A
cell is a fixed unit: one machine, one venue list, one region allocation.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Income falls below the cost of the current shape | Proposes the step back, newest resource first; keeps the books and the log | MN3, the owner |
| The lean process dies | Restarts from its log; no order was live, so nothing is left at a venue | PL8 |
| A node is enabled with no image or allocation | The plan is refused by validation | PL9 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Lean run | 30 days unattended at or under the cost target, with no gap in the chain | 30 days of G0 |
| Plan matches shape | A Terraform plan for each environment creates only what its shape names; a mutation adding a node with the flag off yields no node | Now |
| A step pays | Three months after a step, trailing income still covers the new cost | 3 months per step |

**Build steps.**
- [x] Cloud Run catalogue with one-instance brains and a stated scaling rule for each service
- [x] Execution-node module declared and held off; `dev` declares one node, the others none
- [ ] A lean environment (one service, jobs, one database, one bucket) with its plan and cost
- [ ] The `GrowthStep` record and the rule that refuses a step income does not cover

### PL2 · Binaries and composition roots

| | |
|---|---|
| Lane | L0 and L1 in `qip-edge-node`; L1 in `qip-fabricd` and `qip-ledgerd`; L2 in `qip-api` and `qip-fastbrain`; L3 and L4 in `qip-deepbrain`; on demand in `qip-cli` |
| Takes | Environment variables and mounted secret files; the trust bundle; the door state from KN4; the universe, limits and policy files the owner committed |
| Gives | Running processes with health and `/metrics` surfaces to PL8 and one event log each to PL5; a refusal with a named reason when start-up fails |
| Waits on | Nothing. A live ceiling stops every root that reads one, whatever the doors say |
| Sources | v10.1 §41; v14.0 §58, §62 |
| In the tree | built and tested. `backend/crates/apps` holds `qip-api`, `qip-fastbrain`, `qip-deepbrain`, `qip-edge-node`, `qip-fabricd`, `qip-ledgerd`, `qip-cli` and the library `qip-web`; `AutonomyLevel::deployable` in `backend/crates/services/qip-risk-engine/src/autonomy.rs`, called by `qip-api`, `qip-fastbrain` and `qip-deepbrain`; `StorageSettings::preflight` in `backend/crates/libs/qip-storage/src/settings.rs`; `choose_root` in `backend/crates/apps/qip-edge-node`. The deep brain exits 78 when nobody chose where its event log is kept |
| Register | R12-ARCH |

**Why it exists.** A process that reports healthy and then finds its journal has nowhere to go
has been acting with no record. In this tree `qip-api` once accepted all six autonomy levels, so
a live value started it, and `qip-fastbrain` once ignored the ceiling it was given.

**How it works.**
1. A binary is a composition root: it reads configuration, builds libraries and services, and
   serves. No library or service reads `std::env`; each takes a lookup.

| Binary | Job | Placement |
|---|---|---|
| `qip-api` | API, operator pages, desk orders, cell mesh | Cloud Run, 0 to 3 instances |
| `qip-fastbrain` | Feed, validation, cycle on a short clock | Cloud Run, exactly 1 |
| `qip-deepbrain` | World model, discovery, simulation, learning | Cloud Run, exactly 1 |
| `qip-edge-node` | One cell's hot path | Execution node, none enabled |
| `qip-fabricd` | Event-fabric broker, sole writer of each partition chain | Declared module, not set |
| `qip-ledgerd` | Sole writer of the double-entry chain, read API | Declared module, not set |
| `qip-cli` | Operator tool; builds a platform, runs, exits | A person's machine, never deployed |
| `qip-web` | Not a binary: the pages `qip-api` serves | Inside `qip-api` |

2. Every root follows one order. Read configuration and refuse anything invalid, including a
   live ceiling, which is never lowered in silence. Bind ports and prove storage writable before
   reporting ready. Install the trust root and refuse to run live-capable on a reproducible key.
   Only then serve.
3. A refusal before binding leaves nothing to reach; a storage probe after "ready" loses every
   record made in the gap. A health surface may answer early only as `warming`.
4. The central roots and the node state which deployment they are. Absent is refused, and
   `local` is refused where platform markers show a cloud machine.
5. A deployed `qip-api` states its source commit or does not start. Secrets arrive as mounted
   files through `qip_core::secret` and its `_FILE` form.

**Contract.**
```rust
// exists: qip_risk_engine
impl AutonomyLevel { pub fn deployable(raw: Option<&str>) -> Result<Self>; }
// exists: qip_storage::settings
impl StorageSettings { pub fn preflight(&self) -> Result<()>; }
pub enum StartStage { Configured, Bound, Trusted, Serving } // new
```
- Readiness is true only in `Serving`; no earlier stage answers ready.
- A refusal exits non-zero and never prints a key. `qip-cli` cannot raise an autonomy level.

**State and bounds.** Read once. A new binary needs a new log writer or clock (ADR 0091).

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Live ceiling configured | Exits before serving; no demotion to paper | PL8, the owner |
| Store unreachable or only a cache | Exits; never falls back to memory | PL5, PL8 |
| Broker has no certificate yet | `qip-fabricd` binds, refuses handshakes and answers 503 | PL7 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Live refused | Each of the three live levels stops every root that reads a ceiling | Now |
| Order holds | For each binary, an unwritable store or bad trust input exits before ready; moving the probe after serving fails the test | Now |

**Build steps.**
- [x] Refusing composition roots; `deployable`, storage preflight, trust root first in the node
- [ ] In `qip-fastbrain` and `qip-deepbrain`, read the ceiling before binding a port
- [ ] One start-up test per binary that walks the four stages and breaks each in turn

### PL3 · Event and control fabric

| | |
|---|---|
| Lane | L1 for control and outcomes, L2 and L3 for journals and research. Never L0: a cell's pass hands a batch to a bounded channel and does not wait |
| Takes | Fills, cancels and journal entries from EX1 and EX4; grants from DE5; policy and halts from the centre (RK8, KN4); announcements from VS5 and KN1 |
| Gives | `FabricEnvelope` records to MN1, CO6, PE9; signed policy, `CapitalGrant` and `ControlPackAnnouncement` to cells and regions; a `MirrorCheckpoint` for each mirrored stream to PL10 |
| Waits on | An owner decision on where the broker runs; PL7 for certificates and signing keys |
| Sources | v12.0 §26, §27; GCP v3.0 §7 |
| In the tree | partial. `backend/crates/libs/qip-events/src/event_fabric` (`FabricEnvelope`, `StreamPolicy`, `QosClass`, `HlcTimestamp`), `backend/crates/services/qip-streaming/src/event_fabric`, `backend/crates/apps/qip-fabricd`, `backend/crates/libs/qip-contracts/src/control_pack.rs` (`ControlPackAnnouncement`). No broker is declared in any environment, and no cell reads an announcement |
| Register | R12-FABRIC, R12-EVENT |

**Why it exists.** A lost fill is a wrong position, a replayed old policy is a halt undone, and
an order that waits on a broker turns a broker fault into a market fault.

**How it works.**
1. Data goes up (outcomes, journal, research); control comes down (policy, grants, halts,
   announcements). Market-data-to-order and cell-to-cell reflex traffic use neither.
2. One envelope wraps the one event type and adds stream, region, partition, producer epoch and
   sequence, offset, hybrid logical clock, class and a SHA-256 schema hash. A header that
   disagrees with its payload is refused.
3. Order holds per partition only, and a cell's journal is its own partition. Delivery is at
   least once: a duplicate has the same epoch, sequence and payload hash, and a new epoch fences
   the old one.
4. P0 control and P1 outcomes are never dropped (the producer is refused and narrows). P2 journal
   is throttled and records a gap if shed; P3 research may backlog; P4 telemetry goes first.
5. The broker syncs to disk before it acknowledges; the producer spools until the segment is
   archived. Spool pressure halves sizing, then stops new exposure, as does a heartbeat older
   than 2 seconds. Cancels and confirms continue.
6. P0 and P1 are replicated only through a managed consensus log (ADR 0111). A mirror to another
   region is asynchronous and no write waits on it (ADR 0119).
7. A control pack is announced with a content-addressed locator, digest, signer, attestation,
   targets, activation window, expiry, rollback parent and required acknowledgements.
8. A pack or policy that does not verify is never applied, repaired or partly applied. The
   receiver keeps the last verified one, records the refusal and lets age narrow it: time to live
   runs from 30 seconds (risk envelope) to a day (compiled plan). A release of a halt must be
   newer than the halt.

**Contract.**
```rust
// exists: qip_events::event_fabric (FabricEnvelope::open, StreamPolicy::new)
pub struct FabricEnvelope { /* private: event, stream, partition, epoch, offset, class */ }
pub struct StreamPolicy { /* private: class, key, retention, quotas, lag limit, ack */ }
// exists: qip_contracts::control_pack
pub type ControlPackAnnouncement = Validated<ControlPackAnnouncementFields>;
// exists: qip_edge::cell, the only door for policy into a cell
fn apply_policy(&mut self, verified: VerifiedPolicy, now: Timestamp) -> Result<()>;
```
- A stream policy has no default. Every field is stated or the stream does not exist.
- Only a signature-verified type reaches the decision thread, and never at or below the applied
  sequence.

**State and bounds.** Per-stream quotas and lag limit, a bounded channel, a spool byte budget.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Broker down | Producers spool and narrow; cells run on the last policy until it ages out | PL8, RK8 |
| Broker disk lost | Unarchived records are resent from producer spools; one broker is not a replica | PL10 |
| Signature or digest does not match | Refused and recorded; the old pack stays under its expiry | PL7, RK4 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Kill and resume | Broker and producer killed at random points: no acknowledged record missing, none counted twice, spool returns to baseline after archive | Now, on loopback |
| Forged control | A changed byte, a stale sequence and a wrong-cell payload are each refused; removing a check fails the test | Now |
| Pass never waits | With the broker stalled 60 seconds, pass time stays within its bound | A deployed node |

**Build steps.**
- [x] Envelope, policy, broker, spool, pressure wire; `ControlPackAnnouncement` and attestation
- [ ] A cell that receives an announcement, verifies, fetches, activates and acknowledges
- [ ] A broker declared in one environment, with the kill-and-resume test run against it
- [ ] A test that a refused pack leaves the previous one in force, narrowing with age

### PL4 · Canonical data model and contracts

| | |
|---|---|
| Lane | All. L0 reads only what was shipped to the cell; L1 exchanges claims between cells; L2 to L5 produce the records the faster lanes act inside |
| Takes | Record definitions from every plane; schema changes judged by KN3 |
| Gives | One typed, versioned record per fact that crosses a plane, to every layer; schema identities to PL3; storage rows to PL5 |
| Waits on | Nothing. A record that describes a real order or payment may exist in shadow before its door opens |
| Sources | v10.1 §43; v12.0 §27; GCP v3.0 §7 |
| In the tree | partial. All 31 names below exist as types, most in `backend/crates/libs/qip-contracts/src` (`Contract`, `Validated`, `Stamped`). Several have a second type of the same name elsewhere, and not every record states both times |
| Register | R12-CONTRACT, R12-EVENT |

**Why it exists.** Two crates that each describe one fact will disagree, and nothing notices until
money or a replay depends on it. The register found the narrower failure here: constructors that
refused bad input while the derived deserialiser accepted it, so what was read was never checked.

**How it works.** The table is the catalogue. "Yes" means `git grep` found a type of that name;
`contracts/` is short for `backend/crates/libs/qip-contracts/src/`.

| Contract | Producer | Consumer | Lane | In the tree |
|---|---|---|---|---|
| `EvidencePacket` | PE7 | CO1, CO3, CO8, BZ4 | L3 | yes, `contracts/evidence_packet.rs` |
| `BeliefState` | CO3 | CO4, CO8, DE2, DE3, RK5, VS8, EX1 | L2 to L0 | yes, `contracts/policy.rs` |
| `ModelPack` | VS5 | EX1, EX2, VS6, KN3 | L3 to L0 | yes, `contracts/policy.rs`; two more outside |
| `StrategyPack` | VS5 | EX1, EX2, VS6, KN3 | L3 to L0 | yes, `contracts/strategy_pack.rs`; no user outside its crate |
| `CapitalGrant` | DE5 | EX1, EX6, EX10, RK0 | L2 to L0 | yes, `contracts/capital.rs`; a second in `qip-money-engine` |
| `RiskEnvelope` | DE5, from RK0, RK3, RK4, RK5, RK8 | EX1, PE8, RK0 | L2 to L0 | yes, `contracts/risk_envelope.rs`; no cell reads it |
| `OpportunityToken` | EX6 | EX6 in peer cells | L1 | yes, `contracts/opportunity_token.rs` |
| `FusedOpportunity` | VS8 | DE2 | L2 | no, new in VS8 |
| `LedgerEvent` | every layer that books or decides: EX4, RK0, MN6, MN7, BZ5, KN1, KN3, KN4, KN6, KN7 | KN2, MN1, CO6 | L2 | yes, `contracts/ledger.rs`; an enum in `qip-financial` |
| `Episode` | CO2 | CO3, CO4, CO8, GR5 | L3 | yes, `contracts/episode.rs`; two more outside |
| `MarketEvent` | PE8 | PE9, and from its record CO1, CO9, CO12 | L0 | yes, `contracts/market_event.rs`; a second in discovery |
| `MarketStatePack` | PE10 | CO3, RK5 | L2 | yes, `contracts/market_state.rs` |
| `ReplayManifest` | PE9 | CO9, KN3 | L3 | yes, `contracts/replay.rs` |
| `MicrostructureDelta` | GR6 | CO9 | L2 | yes, `contracts/microstructure_delta.rs` |
| `WorldModelState` | CO1 | CO3, CO7, CO9, CO10, CO12, PE11 | L3 | yes, `contracts/world_model.rs` |
| `ModelDisagreement` | CO1 | CO7, CO10, RK4 | L3 | yes, `contracts/world_model.rs` |
| `SymbolicDerivation` | CO8 | CO3 | L3 | yes, `contracts/symbolic.rs`; a second in the kernel |
| `AmbientSignal` | CO10 | PE11, GR4 | L2 | yes, `contracts/ambient.rs` |
| `AttentionEvent` | PE11 | CO8, CO12, RK7 | L2 | yes, `contracts/ambient.rs` |
| `GoalSpec` | CO11 | CO12 | L3 | yes, `contracts/expansion.rs` |
| `InterventionPlan` | CO11 | CO12 | L3 | yes, `contracts/expansion.rs`; a second in `qip-agency` |
| `ActionIntent` | CO11 | KN7 | L2 | yes, `contracts/action_intent.rs` and `action.rs` |
| `EffectAttribution` | CO11 | CO1, CO5, GR2, GR10 | L3 | yes, `contracts/expansion.rs` |
| `GapSignal` | GR4 | GR6, PE1, PE6 | L3 | yes, `contracts/expansion.rs` |
| `CurriculumItem` | GR4 | GR5, GR6 | L5 | yes, `contracts/expansion.rs` |
| `BrainSpec` | GR6 | GR8, KN3 | L5 | yes, `contracts/expansion.rs` |
| `ToolSpec` | GR6 | GR8, KN3 | L3 | yes, `backend/crates/libs/qip-agents/src/tools.rs` only |
| `KnowledgeDelta` | PE7, GR6 | CO1, CO2, CO3, CO8 | L3 | yes, `contracts/knowledge_delta.rs`; two more outside |
| `FabricEnvelope` | PL3 | every subscriber | L1 to L3 | yes, `qip-events/src/event_fabric/envelope.rs` |
| `StreamPolicy` | PL3 | PL3 | L2 | yes, `qip-events/src/event_fabric/policy.rs` |
| `ControlPackAnnouncement` | VS5, KN1 | EX1, through PL3 | L2 to L0 | yes, `contracts/control_pack.rs` |
| `MirrorCheckpoint` | PL3 | PL10 | L2 | yes, `contracts/mirror_checkpoint.rs`; a second in `qip-streaming` |

Every contract follows six rules. (1) It states `schema_version`; an unknown version or field is
refused, and an older one is read only where the contract names it. (2) Absence is an enum arm,
not a missing field. (3) It states two times, when the fact was true and when it was knowable,
and a read as of T returns only what was known by T. (4) It carries an idempotency key, so a
redelivery changes nothing. (5) Any collection that reaches output is ordered. (6) Money is
`Decimal`; shares and probabilities are integer basis points, so replay cannot drift.

**Contract.**
```rust
// exists: qip_contracts::validated
pub trait Contract { const NAME: &'static str; const SCHEMA_VERSION: u32;
    fn schema_version(&self) -> u32; fn check(&self) -> Result<()>; }
pub struct Validated<T>(T); // only through new(), deserialisation included
// exists: qip_contracts::time
pub struct Stamped<T>; // was_known_by(as_of) is known_at <= as_of
```
- Checks refuse and never adjust (I8 depends on it: a clamped limit is a widened or hidden one).
- One stated exception: `Stamped::new` moves a known time earlier than its valid time forward,
  and records that it did.
- One owner crate per name. Another crate's local type takes another name or converts into it.

**State and bounds.** Records are values and hold nothing. Every list in a record has a maximum
length checked in `check`; the store that keeps the record sets its life (PL5).

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A producer is one schema ahead | Refused by name and version; the producer migrates explicitly | PL8, KN3 |
| Two types share a name and drift | A dependency test fails the build | KN3 |
| A record lacks its knowable time | Not admitted to any point-in-time read | PE4 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Decode refuses what construction refuses | For all 31, a missing, unknown or foreign-version field fails; removing one check fails its test (`section27_contracts.rs` starts this) | Now |
| One name, one type | A source scan finds one definition of each name; adding a second fails | Now |
| Replay is stable | 1,000,000 recorded events decoded and re-encoded match byte for byte | 1,000,000 events |

**Build steps.**
- [x] `Contract`, `Validated`, `Stamped` and contract tests in `qip-contracts`
- [ ] The one-name scan, then rename or convert each duplicate, one name per session
- [ ] Both times and the idempotency key asserted for every name, by one table-driven test
- [ ] A cell reads `RiskEnvelope`; a producer and consumer for `StrategyPack`

### PL5 · Storage and retention

| | |
|---|---|
| Lane | L0 holds process memory and a bounded local spool; L1 the fabric log; L2 the books and the event log; L3 to L5 history, artifacts and research tables |
| Takes | Contract records from PL4 and streams from PL3; venue retention rights from PE2; own records from EX4, DE5, MN1 |
| Gives | Replayable history to PE9 and KN3; point-in-time reads to PE4; artifacts to EX1 and VS5; recovery points to PL10 |
| Waits on | Income for every managed database beyond the lean start (PL1, PL12) |
| Sources | v10.1 §22, §43, §44; GCP v3.0 §9 |
| In the tree | partial. `backend/crates/libs/qip-events/src/log.rs` (`EventLog`, `verify_chain`), `backend/crates/libs/qip-events/src/retention.rs` (`RetentionClass`), `backend/crates/libs/qip-storage/src/classes.rs` (`StorageClass`, `DECLARED`), `provider.rs` (`StorageTarget`). Cloud stores are declared in `infrastructure/terraform/modules/data`; dev turns off AlloyDB, Bigtable, Memorystore and Spanner |
| Register | R12-DATA, R12-GCP |

**Why it exists.** What only this system knows (its orders, refusals, receipt times) cannot be
fetched again, and what the world knows can. Without that line, cost grows with market volume and
the records that matter are evicted beside raw ticks.

**How it works.**
1. The event log is the record. Each entry is hash-chained to the one before. Every table,
   cache and index is derived from it and can be rebuilt. Nothing edits sealed history.
2. Every topic declares one of nine retention classes, by exhaustive `match`, so a topic with no
   class does not compile (ADR 0089).

   `transient` is never kept and `derived_state` stays in memory at a fixed size.
   `irreplaceable` (own orders, fills, intents, verdicts, transfers) is permanent.
   `compact_derived` is kept as a series; `episodic` and `semantic` indefinitely;
   `event_anchored` 90 days rolling; `fallback_series` for a fixed term; `referenced` as a
   manifest only.
3. Under pressure the log spends replaceable records first. A permanent record is never evicted:
   when nothing else remains, the append is refused and the writer must stop.
4. Each store class is declared once with its namespace, write rule, one owner binary and bucket.
   An undeclared namespace is refused. The fabric archive and tick lake are write-once.
5. A document body is never stored. PE3 keeps a manifest, a hash and the derived claim. Venue
   market data is kept only where the dataset's right allows, else only its hash.
6. Stores arrive with size. Lean start: process memory, the file-backed log and one file store.
   Scaled: a transactional ledger store, an analytics warehouse, object storage with a locked
   retention period, and a cache that is never authoritative.
7. Two libraries may open sockets: `qip-transport`, the in-tree protocol stack (ADR 0100), and
   `qip-storage/src/redis.rs`, a two-function cache codec. Every other library performs no I/O.

**Contract.**
```rust
// exists: qip_events::retention
pub enum RetentionClass { /* the nine classes above, and no tenth without a new arm */ }
// exists: qip_storage::classes
pub struct StorageClass { pub name: &'static str, pub namespace: &'static str,
    pub kind: StoreKind, pub discipline: WriteDiscipline, pub owner: &'static str,
    pub bucket: Option<&'static str>, pub holds: Holds }
```
- One claim about what a record is: eviction reads the class and nothing else.
- Losing a cache costs latency, never money or history.

**State and bounds.** The log holds 1,000,000 records by default with a 90-day window rolled
daily. Rings are bounded in seconds, caches by a time to live, telemetry by bytes.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Storage is not writable at start | The process does not report healthy (PL2) | PL8 |
| The log is full of permanent records | Refuses the append; no order proceeds unrecorded | RK8 |
| The chain does not verify | Names the first bad position; nothing is rewritten; restore from the archive | KN6, PL10 |
| The ledger store is unreachable | Outcomes queue in the bounded spool and replay idempotently; transfers stop | RK8, MN1 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Tamper is found | Changing one byte of any record makes verification name it | Now |
| Permanent survives pressure | At a capacity of 10, flooding with replaceable records evicts none of the permanent ones; swapping the order fails | Now |
| Books rebuild from the log | Deleting every derived store and replaying gives the same balances to the cent | 10,000 ledger events |
| Growth follows activity | Kept bytes per day track own orders, not feed volume, within a factor of 2 | 90 days of feed |

**Build steps.**
- [x] Chained `EventLog`, class-based eviction tests, declared store classes, write-once lake
- [x] Sockets confined to the two named libraries (`only_the_named_libraries_open_sockets`)
- [ ] The rebuild-from-log drill as a test over the ledger and positions
- [ ] A restore from the archive, timed, before any managed store is switched on

### PL6 · Network, regions and failure domains

| | |
|---|---|
| Lane | L0 inside one node with no remote dependency; L1 between cells; L2 and slower from the centre |
| Takes | Venue locations and endpoints from EX7; zone and egress rules from PL7; regional shares from DE5 |
| Gives | Regional cells and their outlook to EX1 and EX6; the only outbound path to PE3, EX7 and the centre's adapters |
| Waits on | Income, for every region after the first (PL1); Door 3 before a cell's node reaches a real venue |
| Sources | v10.1 §36; v12.0 §28; GCP v3.0 §3, §5, §22 |
| In the tree | partial. Declared, not enabled: `infrastructure/terraform/modules/network`, `trust-zones`, `egress-proxy`, `execution-node`; `infrastructure/egress/envoy.yaml`; `backend/crates/edge/qip-edge/src/region.rs` (`RegionOutlook`, `MAX_DARK_REGIONS`). Dev declares one node and sets `execution_nodes_enabled = false`; test, stage and prod declare none |
| Register | R12-GCP, R12-ARCH, R12-FABRIC |

**Why it exists.** A central decision needs the venue's book, which is a long round trip away, and
a system whose regions fail together has one region with extra cost. Distance, blast radius and
the exit path are fixed here so that no layer above chooses them by accident.

**How it works.**
1. The lean start is one region. Everything runs there and a region loss means stop, then
   recover from the log and the archive (PL10). No second region is paid for in advance.
2. The target is seven regional cells that each decide alone (ADR 0008). A region is chosen by
   measured round trip to its venues, legal residency and machine supply, not fixed in advance.
3. A cell acts inside its envelope with no call to the centre. Cut off, it keeps local work,
   narrows as its inputs age, and never widens. A region's capital share is shared across its
   cells, never multiplied by them (ADR 0039).
4. A cell cannot measure a peer, so it is told which regions are dark. Mirrors involving one
   suspend. An unreadable reading darkens every region but its own.
5. Networks deny by default. Each trust zone has its own subnet and an explicit list of paths
   in and out, so what reads the world has no route to what pays (I15).
6. Plaintext leaves a process only to a proxy beside it, which holds the closed host list and
   speaks TLS onward: a sidecar for the API and deep brain, a service unit on the node, none for
   the fast brain. No deployed process has an outbound HTTPS path yet.
7. Identity to the cloud is workload identity federation only. No downloaded account keys.
   Secrets arrive as files.

**Contract.**
```rust
// exists: qip_edge::region
pub const MAX_DARK_REGIONS: usize = 64;
pub enum RegionOutlook { AllLit, Dark(BTreeSet<String>), Unreadable(String) }
// exists: qip_edge::cell::Cell
pub fn apply_region_outlook(&mut self, outlook: RegionOutlook, now: Timestamp);
```
- No reading, and no network fault, ever lets a cell send an order it would not otherwise send.
- Widening the egress list takes two reviewed edits: the bootstrap and the test's own copy.
- A secondary region that equals the primary is refused at plan time.

**State and bounds.** One outlook per cell of at most 64 regions. A local spool with a fixed size;
past its limit the cell narrows rather than dropping records.

**When it fails.** What fails together, and what must not:

| Failure | What the layer does | Who learns |
|---|---|---|
| One venue session drops | That venue leaves the cycle list; others in the region continue | RK6, EX7 |
| One node or zone is lost | That region goes dark; it reconciles with every venue before resuming | RK8, EX8 |
| A whole cloud region fails | Others continue; global exposure is recomputed without it | RK1, DE5 |
| The centre is unreachable | Every cell runs on its last shipment while the staleness clock narrows it | PL8 |
| A link between regions fails | Local work continues; cycles needing the peer stop; mirrors lag and catch up | EX6 |
| The egress proxy stops | Outbound calls time out and refuse; the books and the cell's limits are unaffected | PL8 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| A cell outlives the centre | `arch_004_regional_cell_autonomy` places within its envelope with the centre dead | Now |
| Darkness only narrows | For every reading, the orders allowed are a subset of those with no reading | Now |
| Egress is closed | The `egress` suite fails when one host is added to the bootstrap alone | Now |
| A region loss is contained | Killing one deployed region changes no other region's refusals or latency | A drill with 2 regions |
| Region choice was right | Measured p99 venue round trip is inside the predicted range | 30 days per region |

**Build steps.**
- [x] Network, zone, proxy and node modules; the region outlook and its cell entry point
- [x] Acceptance suites for egress and for a cell without a centre
- [ ] One plan of the dev node read and recorded, with the switch left to the owner
- [ ] A test that no zone path joins a reader zone to a money zone
- [ ] A two-region partition drill in the simulator, then on nodes when income pays

---

## Part 16. Platform: operating it (PL)

Part 15 says where the system runs and what it is made of. These layers keep it safe, seen,
released, recoverable, understood and paid for. Without them a page on the open internet can
reach a payment, a fault stays invisible until money is gone, an unreviewed change reaches the
running system, a lost region loses the books, the owner cannot say why something happened, and
fixed costs eat the bankroll before any strategy earns. No layer here can widen a limit, open a
door or put a model on an order path. Each makes another plane's promise checkable.

### 16.1 Layers

| ID | Layer | It does | Lane | In the tree |
|---|---|---|---|---|
| [PL7](#pl7--security-zones-and-trust) | Security, zones and trust | Separates what reads from what pays, and gives each identity only what its job needs | L0, L2, L3, L5 | partial |
| [PL8](#pl8--observability-and-sre) | Observability and SRE | Records each fact where it becomes known, and turns a breach into someone knowing | L0, L2, L3 | partial |
| [PL9](#pl9--cicd-supply-chain-and-release-assurance) | CI/CD, supply chain and release assurance | Lets only tested, signed and approved bytes reach a runtime | L5 | partial |
| [PL10](#pl10--reliability-disaster-recovery-and-game-days) | Reliability, disaster recovery and game days | Rebuilds the system from its records, and proves it by drill | L0, L1, L2, L5 | partial |
| [PL11](#pl11--experience-owners-page-console-and-explanation) | Experience: owner's page, console and explanation | Shows the owner the state, the reasons and the stop button | L0, L2, L3 | partial |
| [PL12](#pl12--cost-capacity-and-finops) | Cost, capacity and FinOps | Keeps fixed cost inside what income can carry | L2, L3, L5 | partial |

### 16.2 How they connect

```
 PL1-PL6 what runs ----+--------------------------------------------------+
                       v                                                  |
 change --> PL9 gates, sign, attest --> digest --> admission (PL7) --> runtime
   ^  KN3 judge, a person approves        ^ zones, identities, secrets as files
   |                                      |                               |
 GR8 factory          PL7 -- refusals, findings --> PL8 <-- metrics, logs, traces
                                                     |
                        breach, drift, lost domain --+--> RK8 halts, KN6 switch
                                                     v
 event log (KN2, PL3) --> PL10 restore and drill     PL11 owner's page <-- MN1, MN4
                                  |                          ^
 MN3 charges costs <-- PL12 budgets and capacity steps ------+
```

### 16.3 What the register says

| Domain | Rows | Complete or deploy-ready | Partial | Missing | Blocked | Wired into a binary | Proven end to end |
|---|---|---|---|---|---|---|---|
| R12-API | 8 | 1 | 7 | 0 | 0 | 3 | 0 |
| R12-CICD | 60 | 33 | 19 | 0 | 8 | 38 | 0 |
| R12-FINOPS | 15 | 5 | 8 | 2 | 0 | 7 | 0 |
| R12-OBS | 50 | 28 | 21 | 1 | 0 | 36 | 1 |
| R12-RES | 61 | 25 | 32 | 4 | 0 | 29 | 0 |
| R12-SEC | 57 | 41 | 16 | 0 | 0 | 28 | 0 |
| R13-CICD | 1 | 1 | 0 | 0 | 0 | 0 | 0 |
| R13-FINOPS | 4 | 4 | 0 | 0 | 0 | 0 | 0 |
| R13-OBS | 3 | 3 | 0 | 0 | 0 | 0 | 0 |
| R13-RES | 3 | 3 | 0 | 0 | 0 | 0 | 0 |
| R13-SEC | 3 | 3 | 0 | 0 | 0 | 0 | 0 |

Measured 2026-12-29. Of 265 rows, 147 are complete as code and 141 are wired into a binary, but
only one is proven end to end. The 14 rows that came from v13.0 are complete and wired into
nothing. Nothing shows a copy running, so these layers are configuration and code, not a service.

### 16.4 Done when

- A test walks every path out of the Reader zone and finds none that reaches a payment or an
  order except through the kernel.
- A planted fault in a deployed environment reaches the owner, and the record shows which
  series and which alert carried it.
- Every running image resolves to a commit, a passed gate, a signature and a person's approval.
- A full rebuild from backups and the event log runs on a schedule, inside its recovery
  targets, with zero unexplained reconciliation differences.
- The owner can name, from the event log alone, why any decision was made, and can stop the
  system from the page.
- Fixed monthly cost stays inside its stated share of income, measured from the billing record.

### PL7 · Security, zones and trust

| | |
|---|---|
| Lane | L0 enforces what was set up earlier: network rules, mounted secrets, capability checks. L2 scores sources and agents. L3 reads findings. L5 guards the change path |
| Takes | Identities and authority from KN7; accounts and credentials from MN7; fetched content from PE2 and PE3; signed artefacts from PL9 |
| Gives | Zone and identity boundaries to PL1 to PL6; admission verdicts to PL9; refusals and findings to PL8; quarantined sources to PE5 |
| Waits on | Nothing for the boundaries. Door 3 and Door 4 before any order or payment credential is used |
| Sources | v10.1 §46; GCP v3.0 §15, §27; v13.0 §37, §42; v14.0 §58, §62 |
| In the tree | partial. `infrastructure/terraform/modules/trust-zones`, `infrastructure/terraform/modules/scout-zone`, `infrastructure/terraform/modules/binaryauthorization`; `backend/crates/libs/qip-core/src/secret.rs` (`from_environment`, `Secret`); `Gated` and `AgentManifest` in `backend/crates/libs/qip-agents`; `backend/crates/services/qip-web-trust` is linked by nothing. The four zones are not yet expressed as one partition, and no rule has run against a deployed workload |
| Register | R12-SEC, R13-SEC |

**Why it exists.** A page, a filing or a message can carry an instruction written for a model.
Filtering such text fails sooner or later. So the design does not rely on it: the process that
reads holds no right to pay or order, and the process that pays reads no free text (I15). An
obeyed instruction then has nothing to act with.

**How it works.**
1. Four zones. Reader touches the open internet and holds nothing of value. Builder runs code on
   test data with no secrets, no money and no open network. Money holds one narrow credential per
   account. Kernel holds the books, locks, private tests and the owner's public key.
2. Only typed records cross a boundary. Reader sends `EvidencePacket`s with provenance, which
   have no field for a command. Money accepts record types and never free text. Builder sends a
   change that the judge tests (KN3). Kernel runs no system-written code the owner has not signed.
3. The finer network zones deny both directions by default. A path exists only when the module
   names it, and a crawler reaches the internet only through its policy proxy.
4. Every workload has its own identity through workload identity federation. No service-account
   key exists anywhere, and organisation policy forbids creating one.
5. Secrets live in the cloud secret store and reach a process as mounted files, never as
   environment values. They are used only inside Money. The kernel holds none.
6. Admission requires an attestation on the image digest, and blocks without one (PL9).
7. Agents use capability-gated tools. No manifest grants a change of autonomy, and no
   development or agent identity holds a grant on any secret.
8. The threat model ranks a compromised dependency, a compromised agent and a stolen credential;
   this design adds a poisoned source. Each has a control, a test and a named residual risk.

**Contract.**
```rust
// exists: qip_core::secret; reads VAR or VAR_FILE, refuses an empty file
pub fn from_environment(variable: &str) -> Result<Option<String>>;
pub struct Secret { /* private bytes, zeroed on drop */ }
pub enum Zone { Reader, Builder, Money, Kernel } // new
pub struct Crossing { pub from: Zone, pub to: Zone, pub record: &'static str } // new
```
- The allowed crossings are a constant list. A path not on it does not exist.
- No identity can both write fetched content and use a payment or order credential.
- Halting is possible from every operator surface; loosening needs the owner's key (I13).

**State and bounds.** A zone and grant table in Terraform, an allowlist of egress destinations,
one secret version per credential with rotation, and audit records under a retention lock.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Hidden instruction in fetched content | It stays data; the source is scored down and may be quarantined | PE5, RK6 |
| A credential is suspected leaked | Rotates it, halts the path that used it, searches history | KN6, MN7 |
| A grant wider than the recorded set | The acceptance test fails the build | KN3 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| No secret as environment value | `every_cloud_run_service_is_internal_and_mounts_secrets_as_files_never_as_environment` passes; adding one env secret fails it | Now |
| No long-lived key | `no_service_account_key_exists_anywhere_in_the_terraform` passes | Now |
| Planted instruction | A scraped instruction invokes no tool, changes no policy, spends nothing | Now, in the crate; end to end once wired |
| Denied path | From a deployed Reader workload, a connection to any Money endpoint is refused | First deployment |

**Build steps.**
- [x] Default-deny zone module, scout zone, attestation-required admission policy
- [x] File-based secret reading; tests for no key and no environment secret
- [x] Injection, personal-data and poisoning controls in `qip-web-trust`, not yet wired
- [ ] A table that assigns every workload and identity to one of the four zones, with a test
- [ ] Wire `qip-web-trust` into the ingestion path
- [ ] A threat model per subsystem that reflects the allow-list; probe denied paths once deployed

### PL8 · Observability and SRE

| | |
|---|---|
| Lane | L0 records into memory and never waits. L2 serves, pushes and evaluates. L3 correlates signals into incidents and reviews objectives |
| Takes | Facts from the layer that learns them: cycle and stage outcomes, refusals from RK0 and DE1, fills and breaks from EX8, halts from RK8, costs from MN3 |
| Gives | Metrics, logs and traces; breaches and incidents to RK7, GR9 and KN5; release standing to PL9; readings to GR1 and PL11 |
| Waits on | A first deployment, and proof that something ingests what the processes emit |
| Sources | v10.1 §47, §49; GCP v3.0 §16; v12.0 §29; v13.0 §42 |
| In the tree | partial. `backend/crates/libs/qip-observability` (`Telemetry`, `Metrics`, `Slo`, `release_gate`, `Remediator`); `CellMetrics` in `backend/crates/edge/qip-edge`; `backend/crates/services/qip-telemetry-drain`. Both planes emit and can be scraped. Nothing is shown to collect, and every alert policy is switched off. The platform is not to be described as observable |
| Register | R12-OBS, R13-OBS |

**Why it exists.** A process nothing can see is one nobody can operate. The worse failure is a
dashboard or alert that looks like watching and evaluates nothing, so that a reconciliation
break is charted and pages no one. This layer counts a signal only once someone receives it.

**How it works.**
1. A metric is recorded at the seam where the fact becomes known, never inferred later.
2. Every label value is a constant, an enum or a configured list fixed at deployment. Nothing is
   labelled by instrument, strategy or order id, so the number of series stays bounded.
3. Libraries hold the registry and do no I/O. A composition root hands it to the cell or the
   cycle, then serves its snapshot at `/metrics` or hands it to an exporter thread.
4. No logging or export call may block order processing. A full buffer drops and counts.
5. An unobserved dependency is absent from its series, not zero and not "unavailable".
6. Health reports readiness: storage proven writable and ports bound, not a live process.
7. Each plane declares objectives with error budgets. An exhausted budget refuses promotion
   (PL9). An objective with no data is reported as unmeasured, never as green.
8. Calibration is watched above all: whether the seventy percents happen seventy percent of
   the time (CO3, CO4). Sizing rests on it.
9. Incidents join signals, deploys and drift into one timeline. Remediation runs only listed
   runbooks, writes an audit record, and may only tighten.
10. Closing the gap, in order: deploy something; name a collector or push target with a route
    and a write grant; show an ingested series from a running process; only then set
    `workload_metrics_exist`; then plant a fault and see it arrive.

**Contract.**
```rust
// exists: qip_edge::CellMetrics, handed in through Cell::with_metrics
// exists: qip_observability::aiops
pub enum ReleaseDecision { Proceed, Refused { reason: String } }
pub fn release_gate(plane: &str, statuses: &[SloStatus]) -> ReleaseDecision;
// new
pub struct IngestionProof { pub series: &'static str, pub seen_at: Timestamp }
```
- An alert policy names only a series a binary records at a production call site.
- No alert policy exists before an ingested series is proven.
- No token, key or account identifier reaches a log, a label or a span.

**State and bounds.** One in-memory registry per process, bounded by its label rule. A bounded
ring of spans and log lines that drops when full. Audit records outlive the process.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Collector or push target unreachable | The process carries on; the failed pass is counted | RK7, once collection exists |
| A process stops reporting | Absence is itself an alert condition, never read as healthy | KN6 |
| A policy names a series nothing emits | The acceptance test fails the build | KN3 |
| The log or ring is full | Drops and counts; the event log (PL3) remains the record | RK7 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Every alerted series is emitted | `every_metric_an_alert_policy_queries_is_one_the_platform_emits` passes; renaming a series fails it | Now |
| Each edge site records | `backend/crates/edge/qip-edge/tests/telemetry.rs` drives each event; deleting a site fails its test | Now |
| Collection is real | A series from a running process is read back from the backend | First deployment |
| A fault reaches a person | A planted halt notifies the owner inside 5 minutes | First deployment with alerts on |

**Build steps.**
- [x] Registry, central and edge recording sites, scrape endpoints, gated alert policies
- [x] Push and OTLP export code, off unless named; no deployment file names a target
- [ ] Deploy a process; record the evidence `workload-metrics-ingestion-proof.md` asks for
- [ ] Set `workload_metrics_exist` and plant a fault end to end
- [ ] An absence alert per process, and an objective for calibration

### PL9 · CI/CD, supply chain and release assurance

| | |
|---|---|
| Lane | L5. Gates run per change; a drift plan runs daily; nothing here sits on a decision or order path |
| Takes | A change from the owner, a development agent or GR8; verdicts from KN3; release standing from PL8; the allow-list and protected-path policy |
| Gives | Signed, attested image digests to PL1 and PL2; admission evidence to PL7; a release evidence bundle to PL11 and KN3 |
| Waits on | A person's approval for every production release. `prod` is refused by the workflows, and lifting that needs a recorded decision |
| Sources | v10.1 §48; GCP v3.0 §14, §27; v12.0 §29; v13.0 §42 |
| In the tree | partial. `.github/workflows/ci.yml`, `.github/workflows/deploy.yml`, `.github/workflows/infra.yml`, `.github/workflows/drift.yml`; `scripts/check-dependencies.sh`, `scripts/check-secrets.sh`, `scripts/agent-guard.mjs`; `infrastructure/terraform/modules/binaryauthorization`. `backend/crates/services/qip-release-assurance` (`validate_ready_to_release`) is reached by `qip release check` in `backend/crates/apps/qip-cli/src/release.rs`, which compares a candidate with the register and the tree. No workflow runs it. No production release exists |
| Register | R12-CICD, R13-CICD |

**Why it exists.** The pipeline holds the key that makes an image runnable. A build of a
stranger's commit, a rule rewritten in the change it judges, or a green check that never ran
each hands that key away. This layer makes each of those a refusal.

**How it works.**
1. Every change runs format, lint, tests, doctests, simulation and performance gates, dependency
   policy and audit, secret scan, static analysis, image scan, infrastructure checks and both
   frontends.
2. Dependencies come only from a committed allow-list: one line per package, transitive ones
   included, each naming the record that admitted it.
3. The agent boundary judges agent-authored changes with rules read from the default branch. A
   protected path needs a person's approving review of the head commit.
4. The deploy workflow starts by itself after each completed `ci` run on `main` and targets
   `dev`; `test` and `stage` take a person's dispatch. Its gate refuses an agent actor, `prod`
   on any trigger, a fork's run, and a commit whose checks did not succeed. Seen on 2026-12-22:
   the gate passed and every build-and-push job failed at the push, so nothing has deployed.
5. CI trades a short-lived token through workload identity federation. It holds no key.
6. The image is built, built again and compared, scanned, pushed, signed and attested by digest.
   A promotion attests the digest already built and never rebuilds.
7. A GitOps controller promotes the attested digest; execution nodes are replaced by their
   group's rolling policy. A person approves production. Rollback is the previous digest.
8. Each release candidate records, per changed requirement, the code path, test, mutation
   evidence, register status, open risks and every gate not run, with why.
9. A system-built change (GR8) takes this same road and passes the judge first (I14).

**Contract.**
```rust
// exists: qip_release_assurance
pub fn validate_bundle(candidate: &ReleaseCandidate) -> Result<()>;
pub fn validate_ready_to_release(candidate: &ReleaseCandidate) -> Result<()>;
pub enum GateOutcome { Passed, Failed { reason: String }, NotRun { reason: String } }
```
- A gate that did not run is recorded as not run. It never counts as passed.
- What is admitted is named by digest, never by tag.
- No identity that runs a workload can sign, attest or admit one.

**State and bounds.** Workflow runs, attestations, images and bills of materials kept per digest;
one evidence bundle per candidate. Repository variables hold nothing: identity values are
derived from the committed environment files.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A gate fails or did not run | No image is signed | The author, KN3 |
| A second build differs beyond the listed exceptions | Both builds are kept and the run stops | PL7 |
| Dev differs from the default branch | The daily plan fails and notifies; it changes nothing | PL12, owner |
| An agent's commit carries no agent marker | The boundary cannot see it: a stated limit. Branch rules and reviews remain | KN7 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Production refused | `production_is_never_deployed_automatically` passes; removing the refusal fails it | Now |
| Hostile instruction to an agent | `an_agent_given_malicious_instructions_cannot_bypass_deployment_gates` passes | Now |
| Unattested image | Admission blocks it and writes an audit line | First deployment |
| Traceability | Every running digest resolves to commit, gate run, signature and approver | First release |

**Build steps.**
- [x] CI gates, allow-list and secret scan, keyless build, sign and attest workflow
- [x] Agent boundary, `prod` refusal, daily drift plan
- [x] Evidence-bundle and release-gate validation, run by hand as `qip release check`
- [ ] `qip release check` as a step of the deploy workflow
- [ ] Run the bundle validation as a CI job on every candidate
- [ ] Make the agent boundary a required check (an owner's branch setting)
- [ ] A query that traces a running digest back to its commit and approver

### PL10 · Reliability, disaster recovery and game days

| | |
|---|---|
| Lane | L0 and L1 survive a fault by acting inside their last envelope. L2 takes backups and verifies chains. L5 schedules drills and rebuilds |
| Takes | The failure domains of PL6; stores and retention from PL5; the event log and each `MirrorCheckpoint` from PL3; health and series from PL8; releases by digest from PL9 |
| Gives | A recovery plan per failure domain, a restore verdict, a game-day record with measured recovery time and data loss; gaps to GR9 and RK8 |
| Waits on | A deployment to measure: nothing is deployed. Restarting trading after a halt is the owner's act |
| Sources | v10.1 §49; v12.0 §29; GCP v3.0 §17, §25; v13.0 §42; v14.0 §57 |
| In the tree | partial. Game-day harness and recorded results (`scripts/game-day/harness.mjs`, `docs/ops/game-days/results`), a daily journal snapshot schedule (`infrastructure/terraform/modules/backup`), a restore procedure (`docs/operations/disaster-recovery.md`), `EventLog::verify_chain` (`backend/crates/libs/qip-events/src/log.rs`). `qip-release-assurance` (`game_day.rs`) is linked by nothing. No scheduled rebuild; no restore has ever been tried |
| Register | R12-RES, R13-RES |

**Why it exists.** A backup nobody has restored is a belief. Halts and degraded decisions belong
to RK8. This layer covers what survives the loss of a process, disk, zone, region or provider.

**How it works.**
1. Every component has one row in a failure table: what stops, what carries on, what restores it.
2. The record (event log, books) is restored. Derived state (order books, features, world model)
   is rebuilt. Positions and open orders are never restored; the venue reconciles them (EX8).
3. A restore ends with chain verification. A chain that fails is not appended to; an earlier copy
   is restored instead.
4. A replacement node reconciles every venue, resting orders and quotes included, then resumes.
5. A game day follows one script: start the real binaries, prove the steady state, inject one
   fault, check what must hold, apply the recovery, record `detected_ms`, `rto_ms`, `outage_ms`
   and `rpo_records`. A vacuous measurement gives `inconclusive`, never `met`.
6. Planted faults run weekly in paper: kill, pause, a lost control wire, a frozen consumer, a
   refused schema, a degraded model the release gate must stop, a hostile page (PL7).
7. Monthly, an empty environment is rebuilt from backup, repository and released digests alone;
   a console step is a defect. Quarterly, a region is removed. An undrilled part is listed.

**Contract.**
```rust
// exists: qip_release_assurance::game_day
pub const RECORD_SCHEMA: &str = "qip.game-day.v13/v1";
pub enum GameDayScenario { ModelProviderOutage, PoisonedSourceQuarantine,
    CrawlerScoutZoneLoss, QpuTimeoutCancel, BadModelRollback, LossBudgetStop }
pub struct RestoreVerdict { store: String, records: u64, chain_ok: bool, took_ms: u64 } // new
```
- A record says `met` only when every check passed and every measurement is within objective.
- A drill is paper and local; the harness refuses a scenario that sets a venue adapter, an
  autonomy level or a cloud endpoint.
- Recovery never turns a halt off. A drill that needs one cleared waits for the owner.

**State and bounds.** One committed record per run; daily snapshots, kept a set number of days.
Starting targets: node back in under 3 minutes and 99.9% available in market hours; drill
recovery in 10 s with no acknowledged record lost; at most one cycle of the event chain and one
day of node journal lost.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Process or broker dies | Cells decide locally; restart from the data directory; count losses | RK8, PL8 |
| Node disk is replaced | Restore the last snapshot, verify the chain, reconcile with venues before resuming | EX8 |
| Snapshot schedule not attached to the new disk | That disk has no backup; the runbook attaches it after every replacement, and a check must fail until it has | Owner page (PL11) |
| Zone or region lost | That region goes dark and mirrored strategies suspend; others are unaffected | DE5, RK8 |
| Ledger unreachable | Halt new intents, manage open orders, hold outcomes on disk, drain and reconcile | MN1, RK8 |
| Provider account lost | Rebuild from repository, digests and off-provider copy of the record. No such copy was found in the tree | Owner |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Results are honest | `harness.mjs validate` refuses a `met` record with a failed check or missing figure | Now |
| Broker loss | Recovery within 10 s and `rpo_records` 0 | Now, on a local machine |
| Ledger loss | The drill holds a non-zero position before the fault, so the verdict stops being `inconclusive` (the 2026-10-11 record is) | Now |
| Restore | A snapshot restored to a new disk passes `verify_chain`; one flipped byte fails it | First node |
| Rebuild from empty | The monthly rebuild passes three times running with no console step | 3 months |

**Build steps.**
- [x] Harness and committed results: broker, ledger, link, control wire, frozen sink, lanes
- [x] Snapshot schedule module; restore procedure and what it does not cover
- [ ] A ledger-loss scenario with a durable position, rerun to a `met` or `missed` verdict
- [ ] A restore test with one corrupted byte, and an attach check for each replaced node disk
- [ ] A scheduled rebuild job and a second copy of the record outside the one provider account

### PL11 · Experience: owner's page, console and explanation

| | |
|---|---|
| Lane | L2 refreshes the page and serves explanations. L3 writes the weekly letter. L0 is never called by a screen |
| Takes | `LedgerEvent` and W from MN1 and MN4; halts from RK8; lessons from GR5; concerns from RK7 and GR1; costs from PL12; door and level state from KN4 and KN5 |
| Gives | The owner's page, the weekly letter, the stop command to KN6 and RK8, an `Explanation` for any decision |
| Waits on | Door 1 to send anything off the platform. The letter is kept on the page until then. Clearing a halt is the owner's act |
| Sources | v10.1 §40; v13.0 §42; v14.0 §57 |
| In the tree | partial. Console in `frontend/portal/src/app` with a stop control (`frontend/portal/src/components/chrome/KillSwitch.tsx`); server-rendered console `backend/crates/apps/qip-web`; `POSTURE` in `backend/crates/apps/qip-api/src/ledger_views.rs`; an explanations page answering one of seven questions fully, five in part, one not at all (`frontend/portal/tests/intelligence-explanations.spec.ts`). The owner's page and the weekly letter are missing |
| Register | R12-API |

**Why it exists.** A self-running system can ask for attention all day, or give none until the
money is gone. One page and one letter replace the retired investor portal of earlier editions.

**How it works.**
1. One page, five parts in a fixed order: money now; what changed and why; what it learned; what
   worries it; what it needs from the owner. The stop button is on it.
2. Money now is W and its change since the last close (MN1). Simulated money sits in its own
   block with its own type, never summed with real money (MN2).
3. "What changed" splits that by way to earn and by cost (MN4); the remainder is "unexplained".
4. "What it needs" lists only the owner's acts (doors, locks, loss number, payout account,
   restart, signatures), what each blocks and since when. It is not an approval queue.
5. Each week the five parts are frozen into a five-minute letter; each sentence carries the ids
   of the records behind it.
6. An explanation is built by walking the event log backwards from a decision by correlation and
   causation id: evidence, belief and confidence, size terms shown apart, the gate that declined
   the alternative, what was not known. No model writes a fact into it.
7. The seven questions: why this position, why believe that, why this size, why not the obvious
   trade, why this strategy, what is unknown, is it worth its cost. A missing record reads
   "not recorded".
8. Wherever posture is shown, the words are `PAPER TRADING`. No screen composes, sends or amends
   an order. The console's existing views stay behind the page for detail.
9. Stop is on every surface (two steps, typed reason); clearing takes the owner, freshly proven.

**Contract.**
```rust
// exists: qip_api::ledger_views
pub const POSTURE: &str = "PAPER TRADING";
pub struct OwnerPage { money_now: MoneyView, changed: Vec<Cause>, learned: Vec<Lesson>,
    worries: Vec<Concern>, needs: Vec<OwnerAct> } // new; the letter is one frozen
pub struct Explanation { decision: EventId, answers: BTreeMap<Question, Answer> } // new
pub enum Answer { Recorded { records: Vec<EventId> }, NotRecorded } // new
```
- The page and the letter are views. Neither holds a fact the event log does not.
- A figure that cannot be computed reads as unavailable with its reason, never as zero.
- The browser holds no trading logic and no secret; outside text is shown escaped.

**State and bounds.** No store of its own. At most ten causes, five lessons, five worries.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| The API or a source is unreachable | The panel says so with the time of the last good read | PL8 |
| Books do not reconcile | Money now is marked unreconciled and the break is the first worry | MN1, RK8 |
| A standing credential tries to clear a halt | 403; the halt stands. So today no API credential can clear one | Owner |
| The page itself is down | The stop remains available through the API and on the node's own halt flag | KN6 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Posture everywhere | `shell.spec.ts` finds the declaration on every route; removing it from one fails | Now |
| No order surface | `boundary.spec.ts` sees no write that composes an order; adding a ticket fails | Now |
| Explanations replay | For 100 sampled decisions, each answer rebuilds byte for byte from the log alone | 100 decisions |
| The owner keeps up | 30 minutes a week or less, and nothing on the calendar missed, for 90 days running | 90 days |
| Alerts arrive | Over 99.5% delivered, 99th percentile under 15 s, for 30 days | First deployment |

**Build steps.**
- [x] Console, stop control, posture label, order-free tests, explanations coverage page, daily result
- [ ] `GET /owner` with the five parts and their sources; the page over it, with stop and label
- [ ] The weekly letter as a sealed record, rendered on the page
- [ ] All seven explanation fields recorded, and a fresh-presence credential to clear a halt
- [ ] Mark the sign-up and mandate screens of the investor portal as later work (Appendix E)

### PL12 · Cost, capacity and FinOps

| | |
|---|---|
| Lane | L2 reads the billing export and raises anomalies. L3 reviews cost per way and plans capacity. L5 moves to a larger shape |
| Takes | Billing rows from the provider; usage series from PL8; net income and stage G0 to G5 from MN1 and MN4; cost charged to causes by MN3 |
| Gives | A budget, a capacity step, a `CostAnomaly` task; cost figures to PL11; a freeze request to KN6 |
| Waits on | The owner's monthly cost cap. A deployment before any real bill can be measured |
| Sources | v10.1 §52; GCP v3.0 §18, §23; v14.0 §46, §49, §56, §57, §58 |
| In the tree | partial. `detect` in `backend/crates/libs/qip-observability/src/billing.rs`, run by hand as `qip cost-anomalies` (`backend/crates/apps/qip-cli/src/cost_anomalies.rs`) into `qip_kernel::cost_anomaly_job`. Budgets declared in `infrastructure/foundation/main.tf` and, off by default, `infrastructure/terraform/modules/observability/budget.tf`. No scheduled export, no capacity rule |
| Register | R12-FINOPS, R13-FINOPS |

**Why it exists.** A system can lose money every month without one bad trade. Fixed costs run
whether or not anything earns, and on a small bankroll they are larger than any edge. MN3 puts
each cost in the profit and loss; this layer decides how much may be spent at all.

**How it works.**
1. Start lean: one small always-on process, a few scheduled jobs, one database and one file
   store. At G0 it runs on free capacity.
2. Once income exists, fixed cost may reach $50 a month until the first $1,000 is earned. This
   is the source's figure; the monthly cap in force is the owner's number.
3. The larger shape waits. The plan of November 2026 was estimated at $940 to $1,290 a month,
   or $11,280 to $15,480 a year: on an example $10,000 bankroll, 113% to 155% just to stand
   still. An earlier full design came to about $1,015 a month at first, $2,490 to $2,790 in its
   middle phases and $6,070 to $7,470 at full size.
4. Once free credits end, fixed costs stay at or under 25% of average net income over the last
   three months. Six months of running costs are set aside before any dollar becomes bankroll.
5. A capacity step (regional cells, the control plane, a global database) is bought only when the
   25% rule still holds with its cost added, and a measurement shows what it buys.
6. Every cost names a way to earn or a lock, and has a review date. Untied at review: cancelled.
7. Each resource is labelled by plane, environment and workload. The billing export is summed in
   epoch-aligned windows against thresholds; a breach writes one task, keyed on a fingerprint.
8. Each agent, training family and quantum job has its own quota, throttled apart from the
   runtime. Interruptible compute does training; decision capacity is never autoscaled in a burst.
9. A provider budget only alerts. The stop is in the system: past the cap it halts optional work
   (research, training, quantum), and on runaway cost all spending except bills and tax.
10. A cost action never deletes state, a backup, a log or a protection.

**Contract.**
```rust
// exists: qip_observability::billing
pub fn detect(rows: &[BillingRow], thresholds: &[SpendThreshold]) -> Result<Vec<CostAnomaly>>;
pub struct CostEnvelope { cap_monthly: Decimal, fixed: Decimal, net_income_3m: Decimal } // new
pub fn may_add(envelope: &CostEnvelope, monthly: Decimal) -> Result<()>; // new
```
- A missing or stale bill reads as unknown, and unknown blocks a capacity step.
- No model or goal raises the cap. Lowering spend needs no permission.

**State and bounds.** Billing rows are reduced to windows; anomaly tasks are events, one per
breach. The capacity table has one row per step with its price, trigger and way back.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A malformed export row | Refuses the run and names the row; nothing is guessed | PL8 |
| The export stops arriving | Spend reads unknown; capacity steps are refused | PL11 |
| Cost runs away | Freezes all spending except bills and tax | Owner, KN6 |
| Income falls so fixed cost passes 25% | Steps capacity down, newest first, never below the protections | DE6 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| One breach, one task | Reporting the same export twice journals one task | Now |
| The rule holds | `may_add` refuses a step taking fixed cost to 26% and admits one at 25% | Now, once built |
| Lean is lean | The small runtime runs 30 days unattended at or under its cost target | 30 days |
| Bill matches plan | Billed cost is within the predicted 90% range for 9 months in 10 | 10 months |

**Build steps.**
- [x] Breach detection, its command, and budgets in Terraform (the optional one tested off)
- [ ] The owner sets the cap; bring the declared budgets (the observability default is $750) to it
- [ ] A scheduled billing export feeding `qip cost-anomalies`
- [ ] Labels on every resource, and cost per way handed to MN3
- [ ] `CostEnvelope` and `may_add`, refusing on unknown, with the 25% mutation test
- [ ] The lean-start deployment described as code, with its predicted monthly range
