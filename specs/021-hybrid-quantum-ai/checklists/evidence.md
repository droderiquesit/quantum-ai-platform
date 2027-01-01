# Honest quantum claims Checklist: One Laboratory for AI and Quantum Methods

**Purpose**: Test whether the requirements are complete, clear and consistent before delivery starts
**Created**: 2027-01-01
**Feature**: [spec.md](../spec.md)

**Note**: Reviewer-owned. `[x]` means a reviewer other than the author judged the requirement good enough. It does not mean anything was built.

## Requirement Completeness

- [ ] CHK001 - Are the conditions a result must carry listed in full? [Completeness, Spec §AC-004]
- [ ] CHK002 - Is the number of instances for a verdict given or taken from `ALG-LAB`? [Gap, Spec §AC-008]

## Requirement Clarity

- [ ] CHK003 - Is "equal total cost" defined with its parts? [Clarity, Spec §AC-008]
- [ ] CHK004 - Is the line between quantum-inspired and quantum simulation clear? [Clarity, Spec §Terms]

## Requirement Consistency

- [ ] CHK005 - Do the rules here and in `ALG-LAB` give one verdict for one experiment? [Consistency, specs/008]

## Scenario Coverage

- [ ] CHK006 - Is later access to hardware covered without a new lifecycle? [Coverage, Spec §Edge Cases]

## Edge Case Coverage

- [ ] CHK007 - Is the path that runs today under `OD-QUANTUM` named in the separation test? [Edge Case, tasks.md]

## Acceptance Criteria Quality

- [ ] CHK008 - Is the separation provable by removal and not by reading? [Measurability, Spec §AC-014]

## Dependencies & Assumptions

- [ ] CHK009 - Is it stated that no benefit is assumed? [Assumption, Spec §Assumptions]
