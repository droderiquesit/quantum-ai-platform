# Truthful confidence Checklist: Belief and Calibration

**Purpose**: Test whether the requirements are complete, clear and consistent before delivery starts
**Created**: 2027-01-01
**Feature**: [spec.md](../spec.md)

**Note**: Reviewer-owned. `[x]` means a reviewer other than the author judged the requirement good enough. It does not mean anything was built.

## Requirement Completeness

- [ ] CHK001 - Is the needed grade stated for every decision class, including money and title? [Completeness, Spec §FR-002, blueprint §10.3]
- [ ] CHK002 - Are all states of a claim and the ways between them defined? [Completeness, data-model.md]

## Requirement Clarity

- [ ] CHK003 - Is "an input that could reverse the decision" defined so that two people pick the same inputs? [Ambiguity, Spec §AC-004]
- [ ] CHK004 - Is the start and end of the one-minute limit stated? [Clarity, Spec §AC-011]
- [ ] CHK005 - Is "material" defined for a contradiction that blocks? [Ambiguity, Spec §FR-011]

## Requirement Consistency

- [ ] CHK006 - Do "scored once" and "a corrected outcome adds a score" agree? [Consistency, Spec §FR-009, Edge Cases]
- [ ] CHK007 - Are the 30 and 80 forecast thresholds used the same way in specification and source? [Consistency, blueprint §10.3]

## Acceptance Criteria Quality

- [ ] CHK008 - Is the small-sample uncertainty of calibration part of what must be shown? [Measurability, Spec §Assumptions]

## Scenario Coverage

- [ ] CHK009 - Is it defined what happens when a retraction arrives while an approval is being used? [Edge Case]
- [ ] CHK010 - Are rates for finding planted defects recorded as open, with an owner? [Gap, Spec §SC-004]

## Dependencies & Assumptions

- [ ] CHK011 - Is the place of existing market beliefs stated until `OD-DIRECTION` is decided? [Assumption]
- [ ] CHK012 - Is the order with `ALG-MEMORY` and `ALG-AUTH` stated for correction? [Dependency]
