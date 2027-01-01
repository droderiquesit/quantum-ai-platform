# Separate companies Checklist: Company Operations and Exit

**Purpose**: Test whether the requirements are complete, clear and consistent before delivery starts
**Created**: 2027-01-01
**Feature**: [spec.md](../spec.md)

**Note**: Reviewer-owned. `[x]` means a reviewer other than the author judged the requirement good enough. It does not mean anything was built.

## Requirement Completeness

- [ ] CHK001 - Are all crossings that are allowed between companies listed? [Completeness, Spec §Story 1]
- [ ] CHK002 - Is it stated what minority holders and lenders may read? [Completeness, Spec §Actors]

## Requirement Clarity

- [ ] CHK003 - Are verified, contracted, probable and speculative defined without overlap? [Clarity, Spec §Clarifications]
- [ ] CHK004 - Is "late" defined for a report pack? [Ambiguity, Spec §AC-007]

## Requirement Consistency

- [ ] CHK005 - Does "two closed months" mean the same here and in `ALG-LEDGER`? [Consistency, Spec §FR-005]
- [ ] CHK006 - Do the ten choices match those in the source, and are they all present? [Consistency, blueprint §32.6]

## Scenario Coverage

- [ ] CHK007 - Is a person who works for two companies covered? [Edge Case, Gap]
- [ ] CHK008 - Is a company sold in the middle of a month covered in the group report? [Edge Case, Gap]
- [ ] CHK009 - Are closing a company and the order of its duties covered? [Coverage, Spec §Edge Cases]

## Non-Functional Requirements

- [ ] CHK010 - Is it stated which figures come from advisers and carry their name? [Clarity, Spec §Assumptions]

## Dependencies & Assumptions

- [ ] CHK011 - Is it clear that nothing here needs a real company to be built and tested? [Assumption]
