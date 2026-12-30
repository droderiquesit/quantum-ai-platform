### PE8 · Market feeds, sequencing and order-book reconstruction

| | |
|---|---|
| Lane | L0 in the cell: decode, sequence, book update and three market-data gates, with no remote call. L3: batch reconstruction over the tick lake (PE9) |
| Takes | Venue bytes with their receipt time, from EX7. The feed's `Entitlement`, from PE2. Silence and skew limits, from the `RiskEnvelope` (RK8) |
| Gives | `MarketMessage` in contiguous order to the book and PE10. `MarketEvent` to PE9. Book reads to DE1, EX3 and EX4. `SnapshotRequest` to EX7. Refusals under `stale_book`, `silent_feed` and `clock_skew` to RK8 |
| Waits on | Door 1 and a PE2 licence decision for each real venue feed. A cell refuses every feed but the simulated one today; until the owner changes that, the simulated venue is the feed |
| Sources | v10.1 §7, §43; v12.0 §4, §8, §16, §27; GCP v3.0 §6; v13.0 §35; v14.0 §65 |
| In the tree | built and tested. `backend/crates/edge/qip-protocols` (`Decoder`), `backend/crates/edge/qip-sequencing` (`Sequencer`, `ClockDiscipline`), `backend/crates/edge/qip-orderbook` (`VenueState`, `L3Book`); gates in `backend/crates/edge/qip-edge/src/cell.rs` (`GATE_STALE_BOOK`, `GATE_SILENT_FEED`, `GATE_CLOCK_SKEW`). Only the simulated feed drives them |
| Register | R12-TICK, R12-REFLEX, R12-RES |

**Why it exists.** A wrong book raises no alarm. A feed can deliver a message late, twice or
never, and each case leaves a book that looks healthy. It has failed here once: the cell's
staleness limit was read by nothing, so a book frozen for an hour could still be routed against.

**How it works.**
1. Decode. One decoder per dialect (FIX, ITCH, SBE, JSON frames) emits `MarketMessage`. A cut
   message consumes nothing, a bad checksum is refused, an unknown type is skipped on record.
2. Sequence, per stream. In order: release. Duplicate: drop. Ahead: hold, for at most 1,024
   messages or 50 ms. Past either bound the gap is abandoned and a `Reset` leaves first.
3. Never guess. `Reset` discards the book. The cell does no I/O, so it posts a standing
   `SnapshotRequest`; EX7 answers with the whole depth, and only once the gap has closed.
4. Book. By order: prices in a `BTreeMap`, each level a queue in arrival order, so queue
   position is exact. By level: price to size, zero removes. A crossed book serves no price.
5. Time. Venue time and receipt time are both kept. The clock offset is the smallest
   difference in a window, published with its uncertainty. No correction moves time backwards.
6. Gate, before an order exists. `stale_book`: the book awaits a snapshot, whatever its age.
   `silent_feed`: nothing heard for 5 s. `clock_skew`: the venue stamps over 500 ms ahead.

**Contract.**
```rust
// exists: qip_contracts::message, qip_sequencing::tracker, qip_orderbook::venue, qip_edge::cell
pub struct MarketMessage { pub object_id: ObjectId, pub origin: Origin, pub body: MessageBody,
                           pub venue_time: Timestamp, pub capture_time: Timestamp }
pub struct ReorderPolicy { pub max_buffered_messages: usize, pub gap_timeout: Duration }
impl VenueState { pub fn is_stale(&self) -> bool; pub fn mid(&self) -> Option<Decimal>; }
pub const GATE_STALE_BOOK: &str = "stale_book"; // beside GATE_SILENT_FEED, GATE_CLOCK_SKEW
```
- A watermark is the highest contiguous sequence, never the highest seen.
- Nothing here reads a clock or draws a random number, so a replay gives the same bytes.
- The order path does arithmetic on memory: no file, no socket, no read of the tick lake.

**State and bounds.** One book per subscribed instrument and venue, one sequence per venue,
feed and partition. Held out of order: 1,024 messages a stream. A restart keeps no book.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A sequence hole does not fill in time | Abandons it, resets the affected books, asks for a snapshot, refuses under `stale_book` and counts the messages lost | RK8, EX7 |
| A feed goes silent past its limit | Refuses every order for that venue under `silent_feed`. The book is not reset: a silence and a known-wrong book are different facts. Resting orders follow the venue's degradation row | RK8 |
| A venue's clock runs ahead of the cell's | Refuses under `clock_skew`, pauses cross-venue cycles and widens the uncertainty on that venue's events | RK8, EX6 |
| A book is crossed in continuous trading | Withholds every derived price, resets and takes one snapshot. A second crossed snapshot is withheld, not retried in a loop | PE5, RK4 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Reorder and replay change nothing | Any reordering inside the window gives the same releases, resets and watermarks, and one stream applied twice gives one snapshot digest. Removing the gap deadline fails the test | Now |
| Each gate fires and lifts | A driven cell is refused under each of the three gates and trades again when the cause clears. Deleting a check fails the test | Now |
| Planted faults are caught | At least 99% of planted gaps, duplicates and crossed books are flagged on a recorded real feed | 10,000 planted faults |

**Build steps.**
- [x] Decoders, sequencer, clock discipline, alignment, both books, checkpoints, flagged replay
- [x] The three gates and the snapshot request in the cell, driven by the simulated feed
- [ ] Wire `LineArbiter` and `FailoverReconciler` into the feed handler; nothing calls them
- [ ] Carry a snapshot's own sequence and end marker, and drop increments older than it
- [ ] Decode into a caller's buffer so a frame allocates nothing, and measure it under replay
- [ ] First real venue feed in shadow, after Door 1 and its PE2 decision

