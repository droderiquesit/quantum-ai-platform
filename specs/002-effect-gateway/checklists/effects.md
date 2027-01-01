# Effect safety Checklist: Effect Gateway

**Purpose**: Test whether the requirements are complete, clear and consistent before delivery starts
**Created**: 2027-01-01
**Feature**: [spec.md](../spec.md)

**Note**: Reviewer-owned. `[x]` means a reviewer other than the author judged the requirement good enough. It does not mean anything was built.

## Requirement Completeness

- [ ] CHK001 - Is the order of checks complete for every way a warrant can be invalid? [Completeness, Spec §FR-002]
- [ ] CHK002 - Is it stated what an adapter must offer before an irreversible effect may use it? [Completeness, data-model]
- [ ] CHK003 - Are the five things whose absence is probed each defined well enough to look for? [Completeness, Spec §AC-020]

## Requirement Clarity

- [ ] CHK004 - Is "unknown" distinguished from "not done" in every place that uses them? [Clarity, Spec §FR-004, FR-005]
- [ ] CHK005 - Is the moment of consumption defined relative to the halt check? [Clarity, Spec §AC-005]

## Requirement Consistency

- [ ] CHK006 - Do the message requirements agree with the standing refusal in ADR 0114? [Conflict, OD-OUTREACH]
- [ ] CHK007 - Does recording a person's payment use the same fields as an automated effect? [Consistency, Spec §FR-011]

## Scenario Coverage

- [ ] CHK008 - Are recovery requirements defined for a stop at each step? [Coverage, Spec §AC-004]
- [ ] CHK009 - Is a provider's later reversal covered? [Edge Case]
- [ ] CHK010 - Is it defined what happens when the alert path itself fails? [Edge Case]

## Non-Functional Requirements

- [ ] CHK011 - Can "within 5 minutes" and "within 24 hours" be measured as written? [Measurability, Spec §SC-003, SC-004]

## Dependencies & Assumptions

- [ ] CHK012 - Is it plain that no real provider is connected by these tasks? [Assumption]
