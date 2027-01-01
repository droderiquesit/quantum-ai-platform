# Plans that fail safely Checklist: Opportunities with Many Legs

**Purpose**: Test whether the requirements are complete, clear and consistent before delivery starts
**Created**: 2027-01-01
**Feature**: [spec.md](../spec.md)

**Note**: Reviewer-owned. `[x]` means a reviewer other than the author judged the requirement good enough. It does not mean anything was built.

## Requirement Completeness

- [ ] CHK001 - Are all cost parts of an edge listed? [Completeness, Spec §AC-003]

## Requirement Clarity

- [ ] CHK002 - Is the bound for a partial state defined when a market gaps? [Clarity, Spec §SC-002]
- [ ] CHK003 - Is "a proof of equality" described well enough to refuse a bad one? [Ambiguity, Spec §AC-002]

## Requirement Consistency

- [ ] CHK004 - Do reserves here and loss budgets of `ALG-REGION` count the same loss once? [Consistency, Spec §AC-010]

## Scenario Coverage

- [ ] CHK005 - Are plans with more than twelve legs covered by a proven bound? [Coverage, research.md]

## Edge Case Coverage

- [ ] CHK006 - Are early closes, over-fills and shared stock covered? [Edge Case, Spec §Edge Cases]

## Acceptance Criteria Quality

- [ ] CHK007 - Can the value of the four-leg example be recomputed by hand from stated inputs? [Measurability, Spec §AC-004]

## Dependencies & Assumptions

- [ ] CHK008 - Is profit from such plans marked as a hypothesis? [Assumption, Spec §Assumptions]
