# Market honesty Checklist: Markets, Hedging and Goods

**Purpose**: Test whether the requirements are complete, clear and consistent before delivery starts
**Created**: 2027-01-01
**Feature**: [spec.md](../spec.md)

**Note**: Reviewer-owned. `[x]` means a reviewer other than the author judged the requirement good enough. It does not mean anything was built.

## Requirement Completeness

- [ ] CHK001 - Is every class of market in the blueprint's map given a state? [Completeness, blueprint §60.1]
- [ ] CHK002 - Is the waiting time for raising a personal limit stated or owned? [Gap, Spec §AC-007]

## Requirement Clarity

- [ ] CHK003 - Is "unclear resolution text" defined by a test two readers can repeat? [Clarity, research.md]
- [ ] CHK004 - Is the agreed share for hedge effectiveness a number? [Clarity, Spec §AC-012, blueprint §60.5]

## Requirement Consistency

- [ ] CHK005 - Does one event counted as one position agree with the limits of `ALG-AUTH`? [Consistency, Spec §AC-005]

## Scenario Coverage

- [ ] CHK006 - Are cancelled events, ties and early closes covered? [Coverage, Spec §Edge Cases]
- [ ] CHK007 - Is a person who wants to stop entirely covered? [Gap, Spec §AC-007]

## Acceptance Criteria Quality

- [ ] CHK008 - Can the example lot and the example hedge be recomputed by hand? [Measurability, blueprint §60.5, §60.6]

## Dependencies & Assumptions

- [ ] CHK009 - Is it stated that nothing here is legal advice? [Assumption, research.md]
