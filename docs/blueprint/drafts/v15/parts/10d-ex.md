### EX6 · Reflex mesh and multi-leg arbitrage

| | |
|---|---|
| Lane | L0 for the scan and the legs inside one cell; L1 for cross-cell epochs, reservations and unwind; L3 at the centre to propose the cycle whitelist and place inventory |
| Takes | Books (PE8); the signed `CycleWhitelist` of conversions and the desk's `CapitalGrant` (DE5); venue facts and settlement terms (EX7, EX8); peer edge states from other cells |
| Gives | Legs that are never netted, to EX1's one order path; the `OpportunityToken` of each committed cycle, to peer cells and the journal; offsetting orders for a broken cycle; refusals by gate and a journal to EX8, MN4 and CO6; rebalance tasks to DE5 and MN5 |
| Waits on | Door 3 for any real venue. Until then every leg fills on a simulator, and the peer cycle fills in paper on its own thread. A second cell waits on income (PL1) |
| Sources | v10.1 §31, §32; v12.0 §17; GCP v3.0 §7; v14.0 §48, §72 |
| In the tree | partial. `backend/crates/edge/qip-arbitrage/src` (`ArbitrageGraph`, `OpportunityScanner`, `unwind_plan`); `backend/crates/edge/qip-edge/src/arbitrage.rs` (`ArbitrageDesk`); `backend/crates/edge/qip-peer-link/src` (`ReflexPort`, `Saga`); `backend/crates/libs/qip-peer/src` (`OpportunityEpoch`). Linked by the node. No two deployed cells have coordinated |
| Register | R12-MESH, R12-REFLEX, R12-EXEC |

**Why it exists.** A multi-leg trade is one decision sent as several orders, and each can fail
alone: the system then holds a position nobody chose, with every single-order limit satisfied.
Speed alone is not an edge it can hold at small capital. The edge is in what it knows and in
complete, costed arithmetic: every fee, delay, borrow, tax and failed leg charged first.

**How it works.**
1. A node is (instrument, venue, representation, settlement stage, region). An edge is a
   trade, transfer or synthetic with its own costs. A free edge across stage or region is
   refused. Only conversions on the signed whitelist exist; uncovered books are reported.
2. Search finds cycles of 2 to 20 legs whose rate product exceeds one, confirmed in
   `Decimal`. It prices each at size on the cell's own books and deducts fees, slippage, carry,
   borrow, transfer, tax, settlement risk and fill probability. A stale book quotes zero.
3. A path router assigns one of eight execution paths, from four orders on one session to
   mirrored inventory that needs no live coordination. An unassignable cycle is refused.
4. Admission is whole or nothing: the per-pass cap, each leg's feasibility (DE1) and envelope,
   fixed cost against edge, settlement (EX8), fill-time dispersion, a region capital hold and
   message budget. The desk opens nothing while sizing is narrowed or a venue clock is skewed.
5. Legs go in plan order, least reversible first, on release instants that line up arrivals. A
   slow leg may rest first. A short fill resizes later legs, or stops them below the minimum.
6. A broken cycle withdraws what rests, sends one offsetting order per book its fills left
   open through `Cell::send`, and trips the cell's kill switch.
7. Across cells the pass only offers: its touch and a bounded `LegAuthority` go into a queue
   that cannot wait. A session thread pairs it with a peer crossing by at least 5 basis points
   after the measured round trip, reserves on both sides, and declares FIRE only when every
   leg is held at full size and the loss bound covers the worst recovery.

**Contract.**
```rust
// exists: qip_peer_link::boundary::ReflexPort
pub fn try_publish(&self, offer: impl Into<Offer>) -> bool; // full queue: counted drop
pub fn status(&self) -> PeerStatus;
// exists: qip_arbitrage::legs
pub fn unwind_plan(filled: impl IntoIterator<Item = (VenueId, ObjectId, BookSide, Decimal)>)
    -> Vec<UnwindOrder>;
```
- The port has no method that receives, joins, locks, waits or sleeps. An acceptance test reads
  the file and fails if one appears.
- A leg is never netted (EX3). FIRE never overrides the sending cell's own gate.
- A cycle whose guarantees cannot be met is rejected, never treated as riskless.

**State and bounds.** 4 open peer cycles, 2-second epochs, 64 edges per peer state.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A later leg is refused after earlier legs went out | Offsets the fills and halts the cell. An offset it cannot price is journaled as a break and the position stands | EX8, RK8 |
| A peer is partitioned or slow mid-epoch | The pass is untouched; the epoch expires unfired | EX8, PL8 |
| Fills drift inventory between regions | Raises a rebalance task naming the epoch | DE5, MN5 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| The pass never waits for a peer | With the peer unreachable, the decision thread and journal keep their deadlines; making `try_publish` block fails the test | Now |
| Broken cycles end flat | A three-leg cycle refused at leg three sends one offset per filled leg, then halts | Now |
| Predicted net edge is honest | At least 85% of realised results fall inside the 90% predicted range | 200 completed cycles |

**Build steps.**
- [x] Graph, search, whole-cycle admission, offset-then-halt, the no-wait port and paper saga
- [ ] Score every declined cycle against what it would have done, after unwind cost (CO6)
- [ ] Fill peer legs through the simulated venue (EX7), with rejects and partial fills
- [ ] Two simulated cells with injected delay and partition; unwind stays inside its bound

### EX7 · Venue adapters and onboarding

| | |
|---|---|
| Lane | L0 for the session and order calls; L3 for onboarding, measurement and review |
| Takes | Orders from EX1's one seam; venue terms and the legal page (MN9); account and credential entries (MN7); declarations and measurements of the venue (PE8); refusal evidence (DE1) |
| Gives | Acknowledgements, fills, open orders and custody statements to EX4 and EX8; rules, fees and fill times to DE1, DE7 and EX6; a venue's rung and any withdrawal to EX1 and RK8 |
| Waits on | Door 1 for a real venue account and Door 3 for a real order. Until then the only targets are the simulator and provider sandboxes, and no venue rises above the `simulated` rung |
| Sources | v10.1 §34; v12.0 §18; v14.0 §48, §59, §70 |
| In the tree | partial. `backend/crates/services/qip-brokers/src` (`VenueAdapter`, `AdapterClass`, `SimulatedExchange`, `DexVenue`, `RestOrderEntryAdapter`); `backend/crates/services/qip-lifecycle/src/venue_ladder.rs` (`VENUE_PROMOTION_CEILING`); `backend/crates/runtime/qip-kernel/src/venue_review.rs` (`assess`). No provider sandbox is connected |
| Register | R12-EXEC, R13-EXEC |

**Why it exists.** A venue that misdescribes its fees or order types surprises the system when
money is at risk, and one used against its terms loses the account. One contract and one ladder
make the hundredth venue a repeat of the first.

**How it works.** Adding a venue is a checklist. Each item is a record, and a missing one stops
the climb.
1. Legal check, read first: the owner may use this venue from where they live, and its terms
   permit automated trading (MN9, Lock 1). A silent term is asked about, never assumed.
2. Account in the legal person's real name, one purpose, one credential, no withdrawal right
   (MN7). A named operator approves the venue's terms before any signup.
3. Declaration: protocol, order types, minimum, tick and lot, rate limits, fee schedule with
   fixed floors, settlement terms, withdrawal policy and the reconciliation read.
4. Sandbox certification: connect, log on, lose the heartbeat, submit, partly fill, cancel,
   answer late, reject, resend. An ambiguous submit is not retried unless the venue dedups.
5. Conformance: every adapter passes one suite. An undeclared capability is refused.
6. Observed, then simulated (the current ceiling): measure book, fees and latency against
   step 3, then trade on recorded data and reconcile.
7. First shadow period: decisions on live data recorded and not sent, orders compared with what
   the book then did. Capped and full rungs are Door 3 acts, one venue per written acceptance.
8. An order book is not the only model. A request-for-quote venue needs a quote honour rate.
   A pool venue needs curve slippage, block-time finality, a front-running estimate and
   contract risk as its own exposure, or it stays observe-only.
9. A venue that draws most feasibility refusals is withdrawn. Two operators reinstate it.

**Contract.**
```rust
// exists: qip_brokers::adapter
pub enum AdapterClass { Simulated, Sandbox } // there is no third variant
pub trait VenueAdapter: Broker { /* venue_id, class, connection, requirements, orders */ }
// exists: qip_lifecycle::venue_ladder
pub const VENUE_PROMOTION_CEILING: GateStage = GateStage::Paper;
// new
pub struct VenueAcceptance { pub venue: VenueId, pub legal_page: String, pub expires_at: Timestamp }
```
- Order entry needs a `ReadyTicket`; cancelling does not. The adapter stamps fills simulated.
- The REST adapter refuses any address off the loopback proxy, before its credential is read. It
  cannot see where a hand-set listener forwards to: a committed sandbox list is the missing check.
- A credential reaches the process as a file and never appears in a record or log (MN7).

**State and bounds.** One session and rule table per venue. 512 fills and 256 kB per response.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Session drops or heartbeat stops | Ready ticket lapses, resting orders are cancelled where possible, then records are compared | EX8, RK6 |
| A submit times out with no answer | Treats the order as unknown and does not resend without venue dedup | EX4, EX8 |
| Measurement or terms differ from the record, or the legal page expires | Holds or demotes the venue and withdraws resting orders | DE1, MN9 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| One contract, no live class | Every adapter passes conformance, and no configuration yields a live venue | Now |
| Sandbox certification | All step 4 scripts pass against the provider's sandbox with no unexplained difference | First sandbox session |
| Shadow costs are honest | At least 85% fall inside the predicted range | 100 shadow orders per venue |

**Build steps.**
- [x] Adapter trait, simulated exchange and pool venue, REST order entry, conformance and safety
- [x] Ladder capped at `Paper`; withdrawal on refusal evidence with two-person return
- [x] A venue address off the loopback proxy is refused at every ceiling, before the credential
- [ ] Committed sandbox host list; refuse any endpoint not on it (EX1 reads the same list)
- [ ] `VenueAcceptance` record: no rung above observed without an unexpired legal page
- [ ] Certify one provider sandbox against the step 4 scripts

### EX8 · Reconciliation, dispersion and settlement

| | |
|---|---|
| Lane | L0 for the cell's comparison and the dispersion and settlement gates; L1 for halt delivery; L2 for the centre and the ledger |
| Takes | Confirmed fills and the drop copy, the venue's open-order account and custody statement (EX7); the cell's journal and `CellStateDelta` (EX1); settlement terms per venue |
| Gives | `ReconciliationBreak` and halts to RK8; a refusal under `settlement_reservation` or `fill_dispersion`; release instants to EX6; settled and in-settlement cash to MN1; fill times to DE7 |
| Waits on | Door 3 for a real venue's records. Until then the other side of every comparison is the simulator's |
| Sources | v10.1 §31, §32; v14.0 §48, §55 |
| In the tree | partial. `backend/crates/edge/qip-edge/src` (`DropCopyReconciler`, `Discrepancy`, `ResumeDiscipline`, `SettlementTerms`, `ReleaseSchedule`); `backend/crates/runtime/qip-kernel/src/central/plane.rs` (`BreakOrigin`, `record_halt`); `backend/crates/apps/qip-ledgerd/src/store.rs` (`compare_custody`). No real venue record has been compared |
| Register | R12-EXEC, R12-REFLEX |

**Why it exists.** A system that trusts its own record checks every limit against fiction. A
restarted cell once traded without knowing what the dead process left resting: both records
were empty, so they agreed. A cycle spending unsettled proceeds is funded by nothing.

**How it works.**
1. Cell against venue, every pass: confirmed fills against the drop copy, both directions, on
   quantity and price. A resting unfilled order is on neither side. A clean result retires
   closed orders.
2. On restart the cell forms no order until each venue's own account of open orders agrees.
3. Ledger against venue: the venue's custody statement against the cell's booked fills at the
   same chain position. Any difference halts the whole cell.
4. Centre against cell: `ingest` takes the cell's breaks and adds its own, a fill on an order
   it never saw sent or beyond that size. Directions are `cell_over_venue`, `venue_over_cell`,
   `detail_only` and `unsent_fill`.
5. A break is journaled, counted and halts the cell. Nothing is auto-corrected. The owner
   clears it. Today the API refuses to, because it cannot date the operator's presence.
6. Dispersion: the cell times each venue from send to report. A cycle whose venues differ by
   more than the bound is refused. Legs are released `max_median - median` apart, so they
   arrive together. A venue with too few samples is counted, not refused.
7. Settlement: a venue is instant or on a calendar with cut-off, availability time and
   holidays. A leg that would spend proceeds still settling vetoes the whole cycle. There is no
   margin or credit bridge, so only settled capital and held inventory fund a leg.
8. A venue with no terms is assumed neither instant nor slow: its dependent legs go unjudged
   and a gauge counts it. EX7 lets no such venue climb to shadow. A multi-venue trade is
   complete when every leg's proceeds are usable on its own calendar, not at the last fill.

**Contract.**
```rust
// exists: qip_edge::dropcopy
pub enum Discrepancy { UnknownToCell { .. }, UnknownToVenue { .. },
    QuantityDiffers { .. }, PriceDiffers { .. } }
// exists: qip_edge::settlement::SettlementTerms
pub fn available_at(&self, filled_at: Timestamp) -> Result<Timestamp>;
// exists: central::plane
pub enum BreakOrigin { Book, UnsentFill }
```
- Only the venue's own statement clears a restart. The cell never synthesises one.
- A break halts. No code edits a record to make two agree.

**State and bounds.** Break details are capped and the excess counted. An account names at most
256 orders. Fill times keep 64 samples per venue and need 3. The default bound is 250 ms.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Cell and venue disagree | Trips the cell's kill switch | RK8, MN1 |
| Venue custody differs from the ledger | Offers a halt the API carries to the cell, unacknowledged until sent | MN1, RK8 |
| Custody statements age | Sizes down: stale after 2 missed periods, unavailable after 4 | RK6, RK8 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Both directions and weekends | Each of the four arms fires on a planted case, and a Friday T+1 fill waits for Monday | Now |
| Planted breaks are caught | 100% of 1,000 planted differences halt before the next order | Now, on the simulator |
| Equalising works | Median leg-arrival spread halves against unscheduled sends | 200 delayed cycles |

**Build steps.**
- [x] Drop-copy, restart, custody and centre comparisons; dispersion and settlement gates
- [ ] Keep a break halt across a restart until the owner clears it; I found nothing that does
- [ ] Refuse, not skip, a dependent leg at a venue with no terms once that venue is shadowed
- [ ] Owner's page action that clears a halt with a fresh proof of presence (PL11)
