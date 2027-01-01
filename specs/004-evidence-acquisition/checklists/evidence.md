# Rights and data quality Checklist: Evidence Acquisition

**Purpose**: Test whether the requirements are complete, clear and consistent before delivery starts
**Created**: 2027-01-01
**Feature**: [spec.md](../spec.md)

**Note**: Reviewer-owned. `[x]` means a reviewer other than the author judged the requirement good enough. It does not mean anything was built.

## Requirement Completeness

- [ ] CHK001 - Are all twelve permissions named and defined? [Completeness, Spec §FR-002, blueprint §12]
- [ ] CHK002 - Is it stated who may release something from quarantine and on what ground? [Completeness, Spec §Actors]
- [ ] CHK003 - Is the set of times each fact carries stated or referenced exactly? [Completeness, Spec §FR-008]

## Requirement Clarity

- [ ] CHK004 - Is "most restrictive" defined for permissions that are limits instead of yes or no? [Ambiguity, Spec §FR-003]
- [ ] CHK005 - Is "hostile" defined well enough to build a fixed corpus? [Clarity, Spec §AC-009]
- [ ] CHK006 - Is the missing catch rate recorded as an open parameter with an owner? [Gap, Spec §SC-003]

## Requirement Consistency

- [ ] CHK007 - Do the rules for keeping bytes agree with deletion and with sources that forbid storing? [Consistency, Spec §FR-004, FR-012]
- [ ] CHK008 - Does the discovery requirement agree with what existing sources do today? [Conflict, OD-AUTOSOURCE]

## Scenario Coverage

- [ ] CHK009 - Is it defined what happens to sources already collected whose terms nobody has read? [Coverage, plan]
- [ ] CHK010 - Are a lapsed right during processing and a legal hold during deletion both covered? [Edge Case]

## Non-Functional Requirements

- [ ] CHK011 - Is the 30-day limit for derived items measurable from a stated start? [Measurability, Spec §AC-025]

## Dependencies & Assumptions

- [ ] CHK012 - Is the change from keeping digests to keeping bytes recorded as a licensing decision for each source? [Assumption]
