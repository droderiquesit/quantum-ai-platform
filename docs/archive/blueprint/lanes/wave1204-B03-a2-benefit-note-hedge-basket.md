# A2 benefit note: the hedge-basket family (R12-QUANT-4056)

Taken 2026-12-06 by build lane B03 of wave 1204, at base
`01ab70a`. Ordered by decision 12 of
`docs/blueprint/owner-decisions-2026-11-29.md`: count one binary per hedge
candidate `paper_hedge_candidates` yields, plus one per forecast world the
search protects, on committed configuration. Committed either way.

## The figure

Window: 22 < n <= 24 (`RoutingPolicy::default().exact_enumeration_limit` and
`qip_quantum::statevector::MAX_QUBITS`, read in the test, not restated).

| reading | candidates | worlds | n |
|---|---|---|---|
| worlds the search protects | 6 | 2 | **8** |
| every world the search is asked about | 6 | 24 | **30** |

Both are outside the window: 8 below the floor, 30 above the ceiling. No
reading lands in it.

## Where the figures come from

- **6 candidates.** `data/datasets/universe.json` lists six instruments, all
  common stock, and `paper_hedge_candidates` declares each common stock. The
  three central roots (`qip-api`, `qip-fastbrain`, `qip-deepbrain`) pass it
  into `PlatformConfig::with_hedge_candidates`.
- **2 protected, 24 asked.** A book that fails a library world (720,000 long
  on 1,000,000 equity, the fixture of `tests/catalogue_hedge_candidates.rs`)
  is stressed: 9 library scenarios, 0 causal stresses, 1 adversarial
  sequence, 14 tail worlds, 24 distinct names. The search protected 2.
- **Without a book, no world is stressed.** The shipped cycle holds no
  position, so the stress report is empty and the problem has no world; n is
  the 6 candidates alone, below the floor on every reading.

## How it is held

`backend/crates/runtime/qip-kernel/tests/quant_4056_hedge_benefit_window.rs`,
test `the_hedge_basket_problem_on_the_committed_catalogue_is_outside_the_benefit_window`.
It asserts its premises first (window is 22/24, a candidate exists, one
hedge record was journaled, at least one world was protected), then refuses
either reading inside the window.

Mutation: `paper_hedge_candidates` made to yield 21 candidates (cycled): the
test failed with "the hedge-basket problem has 23 binaries on the protected
reading, which is inside the benefit window (22, 24]"; `config.rs` restored
and `cmp` reported it identical; the test passed again.

## What follows

Nothing is built. Under ADR 0150 A2 and ADR 0190 decision 3 no hedge-basket
or tail-scenario family is written, the row stays MISSING, and the classical
Greek and liquidity refusals in the Hedge Brain stand. A multi-bit encoding
chosen to reach the window is A3's refused enlargement.

## What would move the figure

A catalogue of 16 to 18 common stocks beside a book failing two worlds (n =
22 + 2 is 24 at 22 candidates). A catalogue chosen to land there would be a
problem engineered to switch the arm on, which A3 refuses. The test fails by
design when the catalogue changes the figure into the window, and names this
note.
