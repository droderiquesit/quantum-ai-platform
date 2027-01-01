# Price and confidentiality Checklist: Company Acquisition

**Purpose**: Test whether the requirements are complete, clear and consistent before delivery starts
**Created**: 2027-01-01
**Feature**: [spec.md](../spec.md)

**Note**: Reviewer-owned. `[x]` means a reviewer other than the author judged the requirement good enough. It does not mean anything was built.

## Requirement Completeness

- [ ] CHK001 - Are all limits that form the ceiling listed with values and their source? [Completeness, Spec §FR-002, FR-006]
- [ ] CHK002 - Is the evidence needed for each stage of a deal listed? [Gap, Spec §AC-017]

## Requirement Clarity

- [ ] CHK003 - Is the grade of evidence that lets an add-back count stated? [Clarity, Spec §FR-001]
- [ ] CHK004 - Is "first screen" defined so that a guarantee cannot be missed on a phone? [Ambiguity, Spec §FR-005]
- [ ] CHK005 - Is "possible match" in screening defined, with who may clear it? [Clarity, Spec §AC-027]

## Requirement Consistency

- [ ] CHK006 - Do the coverage limits agree between the chapter and the risk limits? [Consistency, blueprint §29.9, RL-16]
- [ ] CHK007 - Does "the other side never sees the ceiling" hold for briefs, drafts and lender packages? [Consistency, Spec §Clarifications]

## Scenario Coverage

- [ ] CHK008 - Is it stated what happens when a deal ends but a law requires keeping a document? [Edge Case, Spec §AC-026]
- [ ] CHK009 - Is new evidence after a signed letter covered? [Coverage, Spec §Edge Cases]
- [ ] CHK010 - Are scanned documents and other languages covered, or excluded openly? [Gap]

## Non-Functional Requirements

- [ ] CHK011 - Are expiry dates for loan rules, lists and market multiples required? [Completeness, Spec §Assumptions]

## Dependencies & Assumptions

- [ ] CHK012 - Is it stated which parts stay synthetic until each owner decision? [Assumption, Spec §Open decisions]
