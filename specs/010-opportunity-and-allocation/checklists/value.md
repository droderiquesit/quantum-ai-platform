# Fair comparison Checklist: Opportunity and Allocation

**Purpose**: Test whether the requirements are complete, clear and consistent before delivery starts
**Created**: 2027-01-01
**Feature**: [spec.md](../spec.md)

**Note**: Reviewer-owned. `[x]` means a reviewer other than the author judged the requirement good enough. It does not mean anything was built.

## Requirement Completeness

- [ ] CHK001 - Are the sixteen criteria and their cautious defaults listed or referenced? [Completeness, Spec §FR-001]
- [ ] CHK002 - Is every owner setting that blocks a run named with what it blocks? [Completeness, Spec §FR-007]

## Requirement Clarity

- [ ] CHK003 - Is "net value" defined so that two people compute the same number? [Clarity, Spec §Terms]
- [ ] CHK004 - Is "unattributed" distinguished from "shared between owners"? [Ambiguity, Spec §FR-010]

## Requirement Consistency

- [ ] CHK005 - Is the number of opportunity classes the same everywhere, and the conflict in the source explained? [Conflict, Spec §Clarifications]
- [ ] CHK006 - Are paper results kept apart from real uses of money in every requirement? [Consistency, Spec §Scope]

## Acceptance Criteria Quality

- [ ] CHK007 - Can "ranks better than a simple rule" be decided from stated measures? [Measurability, Spec §AC-009]

## Scenario Coverage

- [ ] CHK008 - Is it defined what happens to commitments already made when a limit is tightened? [Coverage, Spec §Edge Cases]
- [ ] CHK009 - Are refunds, credits and currency differences on invoices covered? [Edge Case, Gap]

## Non-Functional Requirements

- [ ] CHK010 - Is the largest problem that must be solved exactly stated? [Clarity, plan, Research]

## Dependencies & Assumptions

- [ ] CHK011 - Is it stated that no billing account is connected in this phase? [Assumption]
