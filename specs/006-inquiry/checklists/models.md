# Model and tool safety Checklist: Inquiry

**Purpose**: Test whether the requirements are complete, clear and consistent before delivery starts
**Created**: 2027-01-01
**Feature**: [spec.md](../spec.md)

**Note**: Reviewer-owned. `[x]` means a reviewer other than the author judged the requirement good enough. It does not mean anything was built.

## Requirement Completeness

- [ ] CHK001 - Are the labels that decide where data may go listed or referenced? [Completeness, Spec §FR-005]
- [ ] CHK002 - Are all nine origins of questions named or referenced? [Completeness, Spec §Story 3, blueprint §10.6]
- [ ] CHK003 - Is the retention of prompts and answers stated? [Completeness, Spec §Assumptions]

## Requirement Clarity

- [ ] CHK004 - Is "a number shown as a result" distinguished from other numbers on a page? [Ambiguity, Spec §FR-001]
- [ ] CHK005 - Is "outside effect" defined so that a new tool can be classified without judgment? [Clarity, Spec §FR-014]
- [ ] CHK006 - Are the limits of a run given as figures, and is it said who may change them? [Clarity, Spec §FR-011]

## Requirement Consistency

- [ ] CHK007 - Do fallback, retry and refusal rules agree when a label forbids the fallback? [Consistency, Spec §FR-005, FR-007]
- [ ] CHK008 - Does "people can always ask" agree with "no budget, no run"? [Consistency, Spec §Clarifications]

## Scenario Coverage

- [ ] CHK009 - Are a crash during a model call and a charge for an answer that never arrived covered? [Edge Case, Gap]
- [ ] CHK010 - Is it defined what is shown when two calculations disagree? [Coverage, Spec §AC-002]

## Non-Functional Requirements

- [ ] CHK011 - Can "better than a single call to the strongest model" be measured from a named set? [Measurability, Spec §SC-005]

## Dependencies & Assumptions

- [ ] CHK012 - Is the rule for private data before `OD-MODELS` is decided stated and restrictive? [Assumption, Spec §Open decisions]
