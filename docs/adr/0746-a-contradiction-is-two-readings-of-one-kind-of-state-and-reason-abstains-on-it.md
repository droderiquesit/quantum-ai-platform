# ADR 0746: A contradiction is two readings of one kind of state, and REASON abstains on it

- **Status**: Proposed 2026-11-28, for the owner
- **Date**: 2026-11-28
- **Rows**: R12-WORLD-1181
- **Under**: owner decision 1 of `docs/blueprint/owner-decisions-2026-11-28.md`

## Context

R12-WORLD-1181 asks the world-model federation to detect contradictions and
to decide to branch, merge, abstain or request information. Round 85
(`5ed3fee16`) recorded a `ViewContradiction` whenever any view sat past
`CONTRADICTION_MARGIN` above even odds and any other sat past it below. REASON
then held a thesis on the contradicted instrument to a confidence of 0.5.

Two independent readers refuted that on these grounds:

- The scenario and counterfactual members are built to oppose the present.
  `alternate-future` is `1 - stress`. On the demonstration tape every one of
  the 2,320 opposed arbitrations had a scenario or counterfactual member on
  the far side, so the detector fired on every input and measured nothing.
- A thesis held to 0.5 and then approved has not abstained. The best thesis
  on the tape (MRDN, cycle 370) was capped and still approved.
- The margin was measured on the tape, which no committed configuration
  selects, and the test compared the detector with a copy of its own rule.

The owner delegated the decision on 2026-11-28 (decision 1).

## Decision

1. **Same kind only.** Two views contradict only when they claim the same
   kind of state: two readings of the present, or two members of one
   scenario (`federation_stage::state_claim`). The stress world, the rare
   regime, the alternate future and standing aside are each their own world.
   Every other root member reads the present. A scenario or counterfactual
   member opposing a reading of the present is dispersion, and the review
   already journals it as spread.
2. **Copies are not sides.** A branch (`<root>~branch-<n>`) and a merge
   (`merge-<n>`) are fed a copy of the reading they follow each pass. They
   are never one side of a contradiction. The member they copy is counted.
3. **Abstain.** When UNDERSTAND records a contradiction on an instrument's
   next close, REASON withholds any thesis on that instrument for that pass,
   at any confidence and whatever review said. The thesis is demoted beside
   the symbolic veto, so it counts as not approved. Its decision arm queues
   nothing for DECIDE. The stage reports it as
   `abstained: world models contradict on …`. The information request naming
   both views is still journaled. `CONTRADICTED_CONFIDENCE_CAP` is removed.
4. **The margin is measured where a deployment reads.** That is
   `Feed::synthetic` on the committed seed and cycle interval. The
   measurement and its band are recorded under decision 1.
   `qip-fastbrain/tests/contradiction.rs` fails if the margin leaves the band
   or if the feed moves the band.

Replay rechecks contradictions from the recorded views with the same rule, so
replay stays reproducible. No journaled field is added.

## What it costs

- **Fewer contradictions, by design.** On 900 cycles of the synthetic feed,
  1,912 arbitrations had a scenario world opposing a lone side of the
  present. Under this rule none of them is a contradiction, and those
  theses are not withheld for that reason. The owner decision says so out
  loud.
- **More withheld theses than a cap.** A thesis the cap would have admitted
  at 0.5 is now not traded at all on that pass. On the synthetic run, 111
  thesis cycles abstained and 40 did not.
- **The margin sits on an edge, not in a gap.** On the synthetic feed the
  present-state gaps are continuous from near zero to about 0.28. 250
  arbitrations sit at a gap of exactly 0.1 because the regional
  microstructure member reads on a 0.05 grid. A margin any higher would drop
  all 250. The figure is kept at 0.1 because no record states another.
- **A record written under the round-85 rule no longer replays.** Its
  journaled contradictions include scenario pairs, so the recheck refuses
  them. Nothing is deployed, and a fast brain on memory storage keeps no log
  across a restart, so no such record is known to exist.
- **Merges stay rare on the default path.** The scenario members read near 0
  or 1, so the spread never counts as agreement. A merge then needs a clear
  leader while two branches are live. Two of 18 seeded walks produced one
  within 120 passes. A test pins one of them.

## What would make this wrong

- If a scenario member's opposition to the present turns out to carry
  evidence rather than construction, the rule hides it. That happens once
  scenarios are fitted to outcomes rather than built as transforms of the
  tape.
- If the domain (breadth) member or the microstructure member is too coarse
  to count as a reading of the present, most present-state contradictions
  come from coarse readings. The domain member reads 0 or 1 when its class
  holds one instrument. Then the abstention withholds theses on noise, and
  those members' kind should be revisited.
- If withholding costs more than the losses it avoids, measured once fills
  are scored against the contradicted instruments, a narrower response would
  be better: for example, a smaller size rather than none.
- If the synthetic feed is replaced by a licensed one, the band must be
  measured again on that feed, and the test pins the synthetic measurement
  only.
