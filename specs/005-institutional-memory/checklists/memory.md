# Time and provenance Checklist: Institutional Memory

**Purpose**: Test whether the requirements are complete, clear and consistent before delivery starts
**Created**: 2027-01-01
**Feature**: [spec.md](../spec.md)

**Note**: Reviewer-owned. `[x]` means a reviewer other than the author judged the requirement good enough. It does not mean anything was built.

## Requirement Completeness

- [ ] CHK001 - Are all times a fact carries defined, with which one decides what was known? [Completeness, Spec §FR-002]
- [ ] CHK002 - Are the fourteen leak routes listed or referenced exactly? [Completeness, Spec §AC-007]
- [ ] CHK003 - Are the fifteen kinds of memory and five protected classes stated or referenced? [Completeness, Spec §FR-012]

## Requirement Clarity

- [ ] CHK004 - Is the difference between what was believed here and what the source had published clear to a reader? [Clarity, Spec §AC-001, AC-002]
- [ ] CHK005 - Is "material question" defined? [Ambiguity, Spec §AC-029]
- [ ] CHK006 - Are the thresholds for joining records stated with what happens on each boundary? [Clarity, Spec §AC-016 to AC-018]

## Requirement Consistency

- [ ] CHK007 - Do "an answer never changes" and lawful deletion agree? [Consistency, Spec §FR-001]
- [ ] CHK008 - Does the replacement of an existing test follow the repository's rule on tests? [Consistency, Constitution VII]

## Scenario Coverage

- [ ] CHK009 - Is it defined what readers see for history lost before the repair? [Coverage, plan]
- [ ] CHK010 - Are a merge undone after a decision and a removed source both covered to the end? [Coverage, Spec §Edge Cases]

## Non-Functional Requirements

- [ ] CHK011 - Can precision and recall be measured with the sizes of benchmark given? [Measurability, Spec §SC-004, SC-005]

## Dependencies & Assumptions

- [ ] CHK012 - Is the need for a decision on erasing sealed content recorded with what waits for it? [Assumption, OD-ERASE]
