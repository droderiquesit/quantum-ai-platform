# NNNN. A cycle's admission, commitment and abandonment ride P1, and the ledger judges each cycle against them

Status: Proposed (wave 1204, lane B28, R12-LEDGER-10114). The orchestrator
numbers it; no number is claimed here (decision 33.287).

## Context

ADR 0652 put `cycle_id` on a cycle leg's `OrderSent` and gave `qip-ledgerd`
a replay, `cycles::evaluate`, that groups register rows by cycle. Its own
"What it costs" names the weakness: it judges only the legs that reached the
ledger, so a lone filled leg reads `Complete`, and a cycle admitted and never
sent leaves no register row at all. ADR 0153 decision 6 kept
`CycleCommitted` on P2, so nothing the cell intended reaches the ledger.

## Decision

1. `Decision::CyclePathAssigned`, `Decision::CycleCommitted` and
   `Decision::CycleAbandoned` are P1 outcomes
   (`qip-edge-node/src/event_fabric/writer.rs::is_outcome`). This amends
   ADR 0153 decision 6 and widens ADR 0100 section 5's P1 row by these three
   kinds. They move no position; they ride P1 because the ledger reads P1 and
   a shed P2 window would make a lost leg read as a finished cycle.
2. `qip-ledgerd` keeps one manifest row per `(cell, cycle_id)` under
   `cycle/`, written in the batch that advances the chain onto the record:
   the admitting session, the committed order list, and the abandonment
   reason. A second commitment naming different legs parks the cell under
   `Integrity`.
3. `cycles::evaluate` judges a cycle with a manifest against it: a committed
   leg the register never opened is listed in `unseen` and bars `Complete`;
   an admitted, uncommitted cycle stays `Open` until its session is
   superseded or the cell abandons it, then reads `Partial`, `Failed`, or
   the new `Missed` when nothing of it was ever sent. A cycle with no
   manifest keeps ADR 0652's judgement and reports `intended_known: false`.
4. The replay is served at `GET /api/v1/ledger/cycles` on the ledger's read
   API.

## What it costs

Three more record kinds on P1, each one per cycle. A manifest row per cycle,
growing as the register does. A verdict is still a report: it is not yet
counted as a break or carried to the centre's halt signer.

## What would make this wrong

A cycle whose session outlives its admission by design (a passive-first
cycle resting across a restart) would read `Missed` or `Partial` on the
restart; if that happens in practice the session rule is too coarse and an
explicit admission time to live is needed.
