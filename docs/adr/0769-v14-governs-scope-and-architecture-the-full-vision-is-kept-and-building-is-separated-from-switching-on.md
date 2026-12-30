# ADR 0769: v14.0 governs scope and architecture, the full vision is kept, and building is separated from switching on

- **Status**: **Accepted in direction** 2026-12-30, by the owner's written
  directive of that day, recorded in
  [owner decisions 2026-12-30](../blueprint/owner-decisions-2026-12-30.md).
  Decision 5 is this session's reading of an unclear point and stays open to
  correction.
- **Date**: 2026-12-30
- **Edition it governs**: [Master Blueprint v14.0](../blueprint/source/algorik-master-blueprint-v14.0.md), §73 to §76
- **Related**: [ADR 0768](0768-the-blueprint-targets-real-money-earned-before-it-is-traded-through-four-doors-only-the-owner-opens-and-five-locks-stay.md)
  (proposed), [ADR 0003](0003-paper-trading-by-default.md),
  [ADR 0004](0004-capability-gated-agents.md),
  [ADR 0006](0006-classical-baseline-always.md),
  [ADR 0008](0008-edge-cells-decide-alone.md)

## Context

An independent review of 2026-12-30 (`docs/blueprint-v4`, 117 documents)
recommended narrowing the platform to a tool for buying a small business, and
freezing or removing quantum, mesh, regional cells and seven unlinked crates.
The owner read it and rejected the reduction. Its defect findings were asked
for; its change of purpose was not.

Two texts then competed for a reader's attention. v14.0 calls itself the target.
ADR 0768, which would adopt it, is proposed, so v13.0 still governed wherever
they differ. The owner asked for one clearly named blueprint.

## Decision

1. **v14.0 is the governing blueprint for scope and architecture.** It carries
   v13.0, v12.0 and GCP v3.0. Older editions stay as sources. No new edition or
   parallel set is started.
2. **The whole vision is kept.** Every engine and capability in the earlier
   editions stays in scope. Business acquisition is one engine among eight. Cost,
   difficulty or lack of an early use can move a capability later. It cannot
   remove one.
3. **When a capability is built and when it is switched on are two decisions.**
   Anything may be built and tested locally. Each capability with an effect
   outside the process has its own switch, off by default, checked independently
   of the code that wants it (§73.3).
4. **The review is advice.** Its P3, P4 and proposals to freeze, park or remove
   are not accepted. Verified defects are adopted one by one (§75).
5. **ADR 0768 is not accepted by this record.** The directive names v14.0 as the
   blueprint to update and in the same text keeps trading on paper. So v14.0's
   scope, layers and invariants govern now, while each row of its §44.3 and each
   door of its §59 waits for the owner to accept ADR 0768. Until then v13.0's text
   stands on those rows.
6. **Progress has one home.** `docs/blueprint/components` holds the component
   register, gap matrix, delivery plan and backlog, rendered from the tree.

## What it costs

- A wide scope kept open costs attention. Crates nobody calls must still compile
  and pass their tests, and the review's warning about that cost remains true.
- One blueprint in two states of authority is harder to read than one accepted
  text. §44.3 and §59 must be read beside ADR 0768 until the owner decides.
- Independent switches add code and tests to every capability that acts.

## What would make this wrong

- The owner accepts or declines ADR 0768. Decision 5 then ends.
- Work spreads so widely that no phase reaches its exit line. The delivery plan
  would then need fewer open phases, which is a change of order and not of scope.
- A switch turns out to share its check with the code it guards. It is then not a
  switch.
