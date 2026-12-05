# A2 benefit note: the arbitrage cycle family (R12-QUANT-4058)

Taken 2026-12-05 by build lane A07 of wave 1204, at base
`e695778975a9aff7ccdd32cb26f28c9960d4ea06`. Ordered by decision 12 of
`docs/blueprint/owner-decisions-2026-11-29.md`: count one binary per tradable
edge of the `ArbitrageGraph` a `qip-edge` cell builds on the edge node's
committed simulated configuration, and commit the note either way.

## The figure

**n = 0.** The window is 22 < n <= 24. The figure is outside it, below.

## Why it is zero

The cell's graph has one edge per conversion in the cycle whitelist the
centre ships in the policy payload (`graph_from_whitelist_in`,
`backend/crates/apps/qip-edge-node/src/arbitrage.rs`). The centre derives
that whitelist from its arbitrage policy (`CentralPlane::cycle_whitelist_for`),
and `qip-api` reads the policy from the file `QIP_ARBITRAGE_POLICY_PATH`
names. No committed file under `infrastructure/` names that variable, in any
environment. So on committed configuration:

- the centre holds no policy, and every cycle whitelist ships with no
  conversion (`WhitelistOutcome::NoPolicy`);
- the node is armed for a desk (`QIP_ARBITRAGE_STRATEGY=arbitrage-desk`,
  `QIP_ARBITRAGE_MAX_LEGS=4` in the execution node's `startup.sh.tftpl`),
  receives that empty whitelist, and builds no graph. The installer reports
  `Installation::EmptyWhitelist`.

There is no smaller graph than none, so the figure does not depend on where
in the pass it is counted.

## The window

Read from the constants in force, not restated from memory:
`RoutingPolicy::default().exact_enumeration_limit` is the floor and
`qip_quantum::statevector::MAX_QUBITS` is the ceiling. They read 22 and 24 on
the day of this note.

## How it is held

`backend/crates/tests/qip-acceptance/tests/quant_4058_arbitrage_benefit_window.rs`,
test
`the_arbitrage_graph_on_committed_configuration_has_no_edge_so_it_is_below_the_benefit_window`.
It asserts its premises first (the walk of `infrastructure/` finds the node's
own two variables; `qip-api` reads the policy from the variable named), then
that no deployment file names the policy variable, that the default centre
issues a whitelist with no conversion, that the node refuses to build a graph
from it, and that the count is not above the floor.

Run: `cd backend && cargo test -p qip-acceptance --test quant_4058_arbitrage_benefit_window`
Result on 2026-12-05: `test result: ok. 1 passed; 0 failed; 0 ignored`.

Mutations, each restored from a copy and compared identical:

- `QIP_ARBITRAGE_POLICY_PATH` added to
  `infrastructure/gitops/envs/dev/fastbrain.yaml`: failed at line 111, "a
  committed deployment file names QIP_ARBITRAGE_POLICY_PATH, so the centre
  holds an arbitrage policy and the graph is no longer empty".
- The empty-whitelist refusal removed from `graph_from_whitelist_in`: failed
  at line 135, "a graph was built from a whitelist with no conversion".

## What follows

Nothing is built. Under ADR 0150 A2 and ADR 0190 decision 3 no cycle family,
encoding, baseline or benchmark is written, the row stays MISSING, and the
net-edge and plan refusals stand unchanged.

## What would move the figure

An operator mounting an arbitrage policy. Each market in a policy is two
conversions, and a policy may state up to 128 markets (256 conversions, the
node's `MAX_CONVERSIONS`). The figure would then be twice the policy's
markets, less any venue the centre has withdrawn. It lands in the window only
for a policy of exactly twelve markets, since eleven give 22 and thirteen
give 26. A policy chosen to land there would be a problem engineered to
switch the arm on, which ADR 0150 A3 refuses. When a policy is committed the
test above fails by design and names this note; the measurement is then
re-taken from that policy's conversions.

The example in `docs/operations/arbitrage-policy.md` is documentation, not
committed configuration, and is not counted.
