# A2 benefit note: the simulation scenario family (R12-QUANT-4060)

Taken 2026-12-06 by build lane B15 of wave 1204, at base `d0220ca`. Ordered by
decision 12 of `docs/blueprint/owner-decisions-2026-11-29.md`: count the
candidate states the simulation stage selects among per cycle on committed
configuration. Committed either way.

## The figure

Window: 22 < n <= 24 (`RoutingPolicy::default().exact_enumeration_limit`,
`qip_quantum::statevector::MAX_QUBITS`, read in the test).

| reading | n | in window |
|---|---|---|
| shipped cycle (no book, so `stress_report()` is None) | **0** | no |
| a book failing a library world (fixture of the 4056 note) | **24** | **yes, at the ceiling** |

The 24 is 9 library scenarios + 0 causal + 1 adversarial + 14 tail worlds.

## Why the family is not landed on that reading

- The stress tester evaluates all 24 worlds; it selects among none. A QUBO
  needs a selection (a subset to choose); the only selection in the stage
  is the hedge search, already measured in the 4056 note (n = 8 or 30, outside).
- The tail worlds are built from the book, so 24 is a property of the fixture
  book. Committed configuration holds no position (the shipped reading, 0).
- A continuous Monte Carlo draw gets no QUBO (A4).
- A multi-bit encoding chosen to reach the window is A3's refused enlargement.

Landing a family on a figure that sits exactly on the ceiling under a
constructed book would be a problem engineered to switch the arm on. That is
an owner call, not a build: whether "states the stage selects among" means the
stressed worlds. Nothing is built; the family stays parked and the row open.

## How it is held

`backend/crates/runtime/qip-kernel/tests/quant_4060_simulation_benefit_window.rs`:
the shipped reading is refused inside the window; the book reading is held as
an equality at 24 so any move in the figure forces this note to be retaken.
Mutation: `standard_library()` made to drop one scenario: the book test failed
"left: 23 right: 24"; file restored, `cmp` identical, green again. The shipped
reading's assertion has no mutation that fires (n = 0 is far from the window);
it guards only against the shipped cycle starting to stress a book.
