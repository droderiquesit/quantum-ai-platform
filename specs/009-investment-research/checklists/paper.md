# Honest paper results Checklist: Investment Research on Paper

**Purpose**: Test whether the requirements are complete, clear and consistent before delivery starts
**Created**: 2027-01-01
**Feature**: [spec.md](../spec.md)

**Note**: Reviewer-owned. `[x]` means a reviewer other than the author judged the requirement good enough. It does not mean anything was built.

## Requirement Completeness

- [ ] CHK001 - Are all cost items a test must subtract listed? [Completeness, Spec §AC-008, blueprint §26.5]
- [ ] CHK002 - Are the corporate actions a paper book must follow listed? [Completeness, Spec §AC-012]
- [ ] CHK003 - Is it stated who sets the share of volume a paper order may take, and its starting value? [Gap, Spec §AC-011]

## Requirement Clarity

- [ ] CHK004 - Is "a trial" defined for parameter sweeps and for runs that stop early? [Clarity, Spec §AC-002]
- [ ] CHK005 - Is "faded edge" tied to a test fixed beforehand? [Ambiguity, Spec §AC-020]

## Requirement Consistency

- [ ] CHK006 - Do the passing mark of the strategy and the general *t* of 3 agree on which governs? [Consistency, Spec §FR-002]
- [ ] CHK007 - Does every statement about live trading match the constitution and `OD-LIVE`? [Consistency, Spec §FR-009]
- [ ] CHK008 - Is it clear that private funds are neither live orders nor allowed without a mandate? [Consistency, Spec §Clarifications]

## Scenario Coverage

- [ ] CHK009 - Are strategies already running before registration existed covered? [Coverage, plan, Migration]
- [ ] CHK010 - Is the treatment of revised and late prices defined? [Edge Case, Spec §Edge Cases]

## Non-Functional Requirements

- [ ] CHK011 - Can the forward-test length be computed from stated inputs? [Measurability, Spec §Edge Cases]

## Dependencies & Assumptions

- [ ] CHK012 - Is it stated which parts wait for other features and which can start now? [Dependency, tasks.md]
