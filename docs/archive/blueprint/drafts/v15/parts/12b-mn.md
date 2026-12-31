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
