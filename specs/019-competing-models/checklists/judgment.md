# Fair competition Checklist: Competing Models and Collective Judgment

**Purpose**: Test whether the requirements are complete, clear and consistent before delivery starts
**Created**: 2027-01-01
**Feature**: [spec.md](../spec.md)

**Note**: Reviewer-owned. `[x]` means a reviewer other than the author judged the requirement good enough. It does not mean anything was built.

## Requirement Completeness

- [ ] CHK001 - Is the scoring rule named for each kind of answer: yes or no, number, distribution? [Completeness, Spec §FR-003]

## Requirement Clarity

- [ ] CHK002 - Is "enough settled questions" given as a number? [Clarity, Spec §AC-010]
- [ ] CHK003 - Is the review period defined? [Ambiguity, Spec §AC-011, AC-015]

## Requirement Consistency

- [ ] CHK004 - Do calibration rules in `ALG-BELIEF` and scores here agree on what is counted? [Consistency, Spec §Dependencies]

## Scenario Coverage

- [ ] CHK005 - Is it stated what happens when no independent rival exists for a decision that needs a challenge? [Coverage, Spec §AC-016]

## Edge Case Coverage

- [ ] CHK006 - Are rounds with one answer covered? [Edge Case, Spec §Edge Cases]

## Acceptance Criteria Quality

- [ ] CHK007 - Can "never makes a decision larger" be tested without the allocator? [Measurability, Spec §AC-012]

## Dependencies & Assumptions

- [ ] CHK008 - Is it clear that the group's benefit is unproven? [Assumption, Spec §Clarifications]
