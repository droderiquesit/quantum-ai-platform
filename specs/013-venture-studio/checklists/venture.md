# Stopping early Checklist: Venture Studio

**Purpose**: Test whether the requirements are complete, clear and consistent before delivery starts
**Created**: 2027-01-01
**Feature**: [spec.md](../spec.md)

**Note**: Reviewer-owned. `[x]` means a reviewer other than the author judged the requirement good enough. It does not mean anything was built.

## Requirement Completeness

- [ ] CHK001 - Are the measures that every stop rule must cover listed? [Completeness, Spec §FR-001]
- [ ] CHK002 - Is the evidence for each stage listed or referenced? [Completeness, Spec §FR-005]

## Requirement Clarity

- [ ] CHK003 - Is the start of "within one day" stated? [Clarity, Spec §AC-002]
- [ ] CHK004 - Is it stated whether committed bills that arrive after a stop count as spending? [Ambiguity, Spec §AC-002]

## Requirement Consistency

- [ ] CHK005 - Do stage limits, tranche limits and the total limit agree on which governs? [Consistency, Spec §AC-005, AC-014]
- [ ] CHK006 - Is contact with customers limited in the same way here and in `ALG-EFFECT`? [Consistency, OD-OUTREACH]

## Scenario Coverage

- [ ] CHK007 - Are refunds, chargebacks and partial months covered in the economics? [Edge Case, Gap]
- [ ] CHK008 - Is a venture with two products or two buyers covered? [Edge Case, Gap]

## Acceptance Criteria Quality

- [ ] CHK009 - Is "steady within its bounds" measurable for the hand-over? [Measurability, Spec §AC-020]

## Dependencies & Assumptions

- [ ] CHK010 - Is it stated that no campaign runs and no account is opened in this phase? [Assumption]
