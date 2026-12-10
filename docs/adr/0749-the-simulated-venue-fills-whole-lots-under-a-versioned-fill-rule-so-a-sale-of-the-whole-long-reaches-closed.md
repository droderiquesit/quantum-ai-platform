# ADR 0749: The simulated venue fills whole lots under a versioned fill rule, so a sale of the whole long reaches Closed

- **Status**: **Proposed 2026-12-10, for the owner.** It follows decision 13
  of `docs/blueprint/owner-decisions-2026-11-29.md` (R12-ASSET-1160) and
  departs from its wording in one stated place (decision 2 below), which the
  owner should confirm. It changes simulator arithmetic only; it adds no venue,
  no order path and no live capability, and touches none of the three
  paper-trading layers. The index row in `docs/adr/README.md` is not written
  here; it is in `docs/blueprint/lanes/wave1204-B21-R12-ASSET-1160-protected.patch`.
- **Date**: 2026-12-10
- **Reads**: ADR 0424 (the venue works a sale's remainder and never a
  purchase's), `SimulationSettings::immediate_fill_fraction`
  (`qip-execution-engine/src/broker.rs`), `Platform::begin_deliberate_close`.
- **Rows**: R12-ASSET-1160.

## Context

ADR 0424 let a sale's remainder be worked, and a divestment still does not
reach `Closed` on the default cycle. `SimulatedBroker` fills
`immediate_fill_fraction` (0.6) of an order to nine decimal places, with no lot
grid, so a sale of three lots fills 1.8 and leaves 1.2; the worked remainder
and every later fill are fractions of a lot, and `stage_act_orders` refuses an
order below a lot. The position is left `Unwinding` with a sub-lot residue that
nothing can sell.

## Decision

1. **The fill rule is versioned.** `FillRule::Fractional` is the rule every
   journal sealed before this ADR was written under. `FillRule::WholeLots` is
   the rule settings are built with from now on. `SimulationSettings` carries
   the rule; settings read without the field are `Fractional`, never the
   current default, so a sealed journal replays under the rule it was written
   under. `frictionless()` keeps `Fractional`, because flooring would be a
   friction.
2. **Under `WholeLots` every immediate and worked fill is floored to whole
   multiples of the venue's lot, in `Decimal`, with two floors on the floor.**
   A fill is at least one lot when at least one lot remains to be filled
   (a one-lot order does not fill 0% and rest as a purchase ADR 0424 leaves
   unworked), and a fill is never more than was asked. Where the whole
   quantity at issue is below a lot there is no whole lot to fill and the share
   is left as the fractional rule made it: fund units and event contracts are
   sized in fractions, and flooring them to nothing made them untradeable
   (three kernel tests failed that way in the first build of this change, and
   are the evidence for this paragraph).
3. **Unchanged:** a purchase's remainder stays unworked, a sale's is worked
   toward flat (ADR 0424), and closing sells keep the lot gate.

## Consequences

- A sale of three lots fills one lot immediately and two when worked, so the
  desk reaches flat and the position can reach `Closed`.
- Fixtures that pinned a fill sized under the fractional rule change with the
  default rule. Each is re-pinned to the whole-lot figure, not loosened.
- A configuration digest that includes the settings changes once, because the
  rule is now a field of them.

## What would make this wrong

A venue whose lot is not one. `SimulatedBroker` states a lot of one; the rule
takes the lot as a parameter so a venue with another grid floors to it.
