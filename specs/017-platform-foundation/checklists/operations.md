# Running unattended Checklist: Platform Foundation

**Purpose**: Test whether the requirements are complete, clear and consistent before delivery starts
**Created**: 2027-01-01
**Feature**: [spec.md](../spec.md)

**Note**: Reviewer-owned. `[x]` means a reviewer other than the author judged the requirement good enough. It does not mean anything was built.

## Requirement Completeness

- [ ] CHK001 - Are the nine properties of a workflow all named? [Completeness, Spec §AC-002]
- [ ] CHK002 - Is every important account type given a tier or a rule to find it? [Completeness, Spec §FR-006]

## Requirement Clarity

- [ ] CHK003 - Is "restricted value" defined for redaction? [Clarity, Spec §AC-016]
- [ ] CHK004 - Is the age limit of a dead letter stated in the specification or only in the plan? [Ambiguity, Spec §AC-009]

## Requirement Consistency

- [ ] CHK005 - Do the targets agree with the non-functional requirements? [Consistency, Spec §FR-011]
- [ ] CHK006 - Are differences between the written layout and the blueprint assigned to a decision? [Conflict, OD-ADR]

## Scenario Coverage

- [ ] CHK007 - Is a failure of the workflow engine itself covered? [Coverage, Spec §AC-005]
- [ ] CHK008 - Are a changed clock and a workflow that spans a software change covered? [Edge Case, Spec §AC-003]

## Acceptance Criteria Quality

- [ ] CHK009 - Can each layout rule be shown both to refuse and to accept? [Measurability, Spec §AC-019]

## Dependencies & Assumptions

- [ ] CHK010 - Is it stated that nobody knows what is live, and who will find out? [Assumption]
