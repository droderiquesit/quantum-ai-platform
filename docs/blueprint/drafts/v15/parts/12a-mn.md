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
| MN1 | Ledger and state of truth | Double-entry postings on a hash-chained log. Every balance is a fold of that history, proven at every open | L2 | built and tested |
| MN2 | Real and simulated money kept apart | Two money types that cannot be added, two sets of books, and a label on every figure | L2 | partial |
| MN3 | Cost-to-edge accounting | Charges every cost to what caused it: a pessimistic estimate before the trade, the actual after it | L0, L2 | partial |
| MN4 | Profit attribution and kill rules | Attributes every dollar to a strategy and a way, closes each day, stops what loses and revives what changed | L2, L3, L5 | partial |
| MN5 | Treasury and the money order | Sends each incoming dollar to tax, refunds, bills, reserve, growth and the owner's share, in that order | L2 | see entry |
| MN6 | Wallet, corridors and payments | Reads every balance, pays only along signed corridors under the payment rules, and reconciles each account | L2 | see entry |
| MN7 | Accounts, access and credentials | Keeps the register of accounts in the legal person's name: one purpose, one limit and one narrow credential each | L3 | see entry |
| MN8 | Tax and the accounting close | Classifies every event, sets tax aside the same day, prepares estimates and returns, and closes the period | L2, L3 | see entry |
| MN9 | Company, law and conduct | Keeps the legal person, a legal page for each activity, and the conduct rules of Lock 1 | L3 | see entry |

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

