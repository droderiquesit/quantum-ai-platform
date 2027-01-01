# Honest experiments Checklist: Research Laboratory

**Purpose**: Test whether the requirements are complete, clear and consistent before delivery starts
**Created**: 2027-01-01
**Feature**: [spec.md](../spec.md)

**Note**: Reviewer-owned. `[x]` means a reviewer other than the author judged the requirement good enough. It does not mean anything was built.

## Requirement Completeness

- [ ] CHK001 - Are all fields that the lock covers listed? [Completeness, Spec §FR-001, data-model.md]
- [ ] CHK002 - Is it stated which decisions need a challenge and who may replace the second provider? [Completeness, Spec §FR-005]
- [ ] CHK003 - Is it stated how one in five results is chosen for replication, so that it cannot be steered? [Gap, Spec §FR-004]

## Requirement Clarity

- [ ] CHK004 - Are "confirmatory" and "exploratory" defined so that nobody can relabel after the fact? [Clarity, Spec §AC-001]
- [ ] CHK005 - Is "equal cost" defined with all its parts? [Clarity, Spec §Clarifications]
- [ ] CHK006 - Is "independently written" defined for replication code? [Ambiguity, Spec §AC-007]

## Requirement Consistency

- [ ] CHK007 - Does removing the veto keep everything blocked that is blocked today until answered? [Consistency, plan, Migration]
- [ ] CHK008 - Do validity labels agree with decision classes used elsewhere? [Consistency, blueprint §21.4]

## Scenario Coverage

- [ ] CHK009 - Are void, aborted and harmful experiments each covered? [Coverage, Spec §Edge Cases]
- [ ] CHK010 - Is the rule stated for data found wrong after the run? [Edge Case]

## Non-Functional Requirements

- [ ] CHK011 - Can "70% of planted flaws" be measured from a set the challenger never sees? [Measurability, Spec §SC-001]

## Dependencies & Assumptions

- [ ] CHK012 - Is today's quantum step in the cycle described, with what changes if the owner decides to move it? [Conflict, OD-QUANTUM]
