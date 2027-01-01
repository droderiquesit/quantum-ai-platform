# Honest improvement Checklist: Capability Evolution

**Purpose**: Test whether the requirements are complete, clear and consistent before delivery starts
**Created**: 2027-01-01
**Feature**: [spec.md](../spec.md)

**Note**: Reviewer-owned. `[x]` means a reviewer other than the author judged the requirement good enough. It does not mean anything was built.

## Requirement Completeness

- [ ] CHK001 - Are the ten kinds of change and the eleven prohibitions listed or referenced? [Completeness, Spec §FR-005]
- [ ] CHK002 - Are the six cheaper steps before training named? [Completeness, Spec §FR-014]

## Requirement Clarity

- [ ] CHK003 - Is "lineage" defined closely enough to decide who may judge? [Clarity, Spec §FR-002]
- [ ] CHK004 - Is "no measurable difference" given a method and a size? [Ambiguity, Spec §AC-009]

## Requirement Consistency

- [ ] CHK005 - Do the limits on changes each week agree with the rule for an exhausted error budget in `ALG-PLATFORM`? [Consistency]
- [ ] CHK006 - Does the promotion path agree with the deployment path in `ALG-EFFECT`? [Consistency, Spec §FR-001]

## Scenario Coverage

- [ ] CHK007 - Is an urgent security repair covered without weakening the path? [Edge Case, Gap]
- [ ] CHK008 - Is a capability that only exists for emergencies protected from the 90-day rule? [Edge Case, Spec §AC-008]

## Acceptance Criteria Quality

- [ ] CHK009 - Can "net monthly value" be measured for changes without a price? [Measurability, Spec §AC-004]

## Dependencies & Assumptions

- [ ] CHK010 - Is it stated that the engine stays paused and nothing is trained in this phase? [Assumption]
