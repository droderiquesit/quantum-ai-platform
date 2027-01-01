# Safe autonomy Checklist: Regional and Local Intelligence

**Purpose**: Test whether the requirements are complete, clear and consistent before delivery starts
**Created**: 2027-01-01
**Feature**: [spec.md](../spec.md)

**Note**: Reviewer-owned. `[x]` means a reviewer other than the author judged the requirement good enough. It does not mean anything was built.

## Requirement Completeness

- [ ] CHK001 - Are all limits that narrow with age listed, or is the rule stated for every limit? [Completeness, Spec §AC-005]
- [ ] CHK002 - Is the twenty-attribute contract of a brain referenced where a reviewer can find it? [Completeness, Spec §FR-001, blueprint §53.8]

## Requirement Clarity

- [ ] CHK003 - Is "a new kind of risk" defined well enough to test? [Clarity, Spec §AC-005]
- [ ] CHK004 - Is it clear what proves that a silent region's positions are closed? [Ambiguity, Spec §AC-010]

## Requirement Consistency

- [ ] CHK005 - Do halt states of `ALG-AUTH` and the narrowing steps combine in one stated way? [Consistency, Spec §FR-006]

## Scenario Coverage

- [ ] CHK006 - Are requirements given for an envelope that ends during a joint plan? [Edge Case, Spec §Edge Cases]

## Acceptance Criteria Quality

- [ ] CHK007 - Can "never passes the limit" be checked by a stated number of random orders? [Measurability, Spec §SC-002]

## Non-Functional Requirements

- [ ] CHK008 - Is the largest allowed clock error stated or owned by someone? [Gap, Spec §AC-016]

## Dependencies & Assumptions

- [ ] CHK009 - Is it stated that no cloud region is created by this feature? [Assumption, Spec §Assumptions]
