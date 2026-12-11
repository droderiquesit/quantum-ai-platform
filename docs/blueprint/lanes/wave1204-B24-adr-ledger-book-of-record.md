# qip-ledgerd's balances are the book of record for cash and positions; the kernel's desk book is a working copy checked against them once the ledger has applied the acknowledged ship, and a disagreement refuses new desk orders until a recorded correction

Status: Proposed

Drafted by lane B24 of wave 1204 for R12-LEDGER-5004, from owner decision 14
of 2026-10-31 (`docs/blueprint/owner-decisions-2026-10-31.md`) and its
verbatim ruling, closure and skeptic in
`docs/blueprint/lanes/wave1031-owner-rulings-2-2026-10-31.json`. The ruling
is ADR_THEN_IMPLEMENT and **the skeptic's text governs** where it corrected
the decider's closure; this draft follows the skeptic. The orchestrator
numbers it. No code in this lane implements it.

## Context

Principle 6: two independent claims about the same fact will disagree, and
the louder one will be wrong. Today the platform holds two books of cash and
positions in production and reads neither against the other:

- the kernel's desk book, which admission reads;
- `qip-ledgerd`'s balances, booked from the fills `qip-desk-ship` ships and
  served at `/api/v1/ledger/balance`.

`desk_ledger.rs` ships an outcome copy and reads nothing back. Agreement
between the two is shown only in tests
(`qip-acceptance/tests/vertical_slice_ledgerd.rs`).

Two facts the skeptic established shape the design:

1. `qip-desk-ship` acknowledges a batch once the fabric broker has archived
   it, **not** once `qip-ledgerd` has booked it. The ledger consumes
   asynchronously, so a read made straight after an acknowledgement sees a
   trailing ledger.
2. `read_api.rs`'s `handle_balance` returns a bare number for one account
   and unit, with no applied chain position. A reader cannot tell a trailing
   ledger from a wrong one.

## Decision

1. **Authority.** `qip-ledgerd`'s balances are the platform's book of record
   for cash and instrument positions. The kernel's desk book is a working
   copy used for admission. A cell keeps its own book because it must trade
   with no centre (ADR 0214); the centre reconciles that book under ADR 0208
   and never reads it as a balance.
2. **The read carries its position (a contract change).** The ledger's
   balance read for the desk chain returns, beside each balance, the applied
   desk-chain position: the sequence of the last desk-chain entry the ledger
   has applied. A balance without its position is refused by the reader.
3. **When the comparison runs.** After each acknowledged ship, the `qip-api`
   composition root reads the desk accounts' balances per unit, with the
   existing in-tree HTTP client and an explicit timeout (no new crate;
   ADR 0109 would govern one). It hands the reading to a `Platform` method.
   The comparison runs **only once the applied position has reached the
   acknowledged ship's sequence**.
4. **Lag is not a break.** While the ledger's applied position trails the
   acknowledged ship, desk order intake is refused **as lag**, naming the two
   positions, following the `Platform::ledger_lagging` precedent and the
   R12-RES-7099 ruling. No break is recorded, and the refusal lifts on
   catch-up.
5. **A break.** A difference in any desk account and unit at an equal
   position is a desk-ledger break. It is journaled as its own record before
   it takes effect. While it is open, desk order intake refuses, naming the
   break.
6. **Clearing.** A break clears only on a recorded correction (a journaled
   record naming the person, the account, the unit and the corrected amount)
   followed by an agreeing read at an equal position. A later agreeing read
   alone never clears it. Neither book is overwritten by the comparison.
7. **Scope.** Halting and refusing add a refusal and move no money. Positions
   and grants for R12-LEDGER-8007 ride this path.

## Tests this obliges (from the ruling and the skeptic)

- Vertical slice: a desk posting the ledger drops halts new desk orders with
  a named reconciliation break. Mutation: skip the comparison.
- Kernel: a later agreeing read does not clear an open desk-ledger break.
- Kernel or slice: a ledger trailing the acknowledged ship refuses as lag and
  records no break. Mutation: compare without the position check.

## What it costs

- One more read per acknowledged ship, bounded by a timeout.
- Desk intake pauses while the ledger trails. That is the restrictive side,
  and it is what a book of record means: the desk does not trade past what
  the record has applied.
- The row then waits on deployment: `qip-ledgerd`, a fabric broker and a desk
  token. No committed environment runs `qip-ledgerd` today.

## What would make this wrong

- A break cleared by a read alone, or by overwriting either book.
- A comparison made before the ledger's applied position reached the
  acknowledged ship, which would halt the desk on normal lag.
- The kernel's desk book read as authoritative anywhere a decision is
  recorded after this lands.
