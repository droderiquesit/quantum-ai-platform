# Real independence Checklist: Independent Assurance

**Purpose**: Test whether the requirements are complete, clear and consistent before delivery starts
**Created**: 2027-01-01
**Feature**: [spec.md](../spec.md)

**Note**: Reviewer-owned. `[x]` means a reviewer other than the author judged the requirement good enough. It does not mean anything was built.

## Requirement Completeness

- [ ] CHK001 - Is every right that assurance holds, and every right it lacks, listed? [Completeness, Spec §Actors]
- [ ] CHK002 - Does each of the 24 forbidden paths have a stated way to test it in this phase? [Completeness, Spec §AC-011]

## Requirement Clarity

- [ ] CHK003 - Is an exposure defined so that two people count the same number? [Clarity, Spec §AC-004]
- [ ] CHK004 - Is "the promised rate" of finding a regression given a value? [Ambiguity, Spec §AC-005]

## Requirement Consistency

- [ ] CHK005 - Do recovery times agree with the non-functional requirements? [Consistency, Spec §SC-004]
- [ ] CHK006 - Is the 15-minute silence rule the same here and in `ALG-PLATFORM`? [Consistency, Spec §AC-024]

## Scenario Coverage

- [ ] CHK007 - Is the case covered where one person holds the owner and the steward roles? [Coverage, Gap]
- [ ] CHK008 - Is a compromised outside reviewer covered? [Edge Case, Gap]

## Acceptance Criteria Quality

- [ ] CHK009 - Is it testable that assurance cannot repair or release? [Measurability, Spec §AC-023]

## Dependencies & Assumptions

- [ ] CHK010 - Is it stated that no live account is probed in this phase? [Assumption]
