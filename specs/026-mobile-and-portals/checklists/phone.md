# Phone and portals Checklist: Phone, Tablet and Outside Portals

**Purpose**: Test whether the requirements are complete, clear and consistent before delivery starts
**Created**: 2027-01-01
**Feature**: [spec.md](../spec.md)

**Note**: Reviewer-owned. `[x]` means a reviewer other than the author judged the requirement good enough. It does not mean anything was built.

## Requirement Completeness

- [ ] CHK001 - Does every capability in the device table have a requirement for the phone? [Completeness, blueprint §61.8]
- [ ] CHK002 - Is it stated what the web page cannot do if native apps are declined? [Completeness, Spec §Assumptions]

## Requirement Clarity

- [ ] CHK003 - Is the older phone for speed tests named? [Gap, Spec §AC-004]
- [ ] CHK004 - Is "cannot prove itself" defined for both platforms? [Ambiguity, Spec §AC-014]

## Requirement Consistency

- [ ] CHK005 - Do phone rules here agree with `ALG-AUTH` on approvals and with `ALG-COMMAND` on notices? [Consistency, Spec §Dependencies]

## Scenario Coverage

- [ ] CHK006 - Is the change to a new phone covered without a weak moment? [Coverage, Spec §Edge Cases]
- [ ] CHK007 - Is a stop covered when both routes fail? [Coverage, Spec §AC-005]

## Acceptance Criteria Quality

- [ ] CHK008 - Is it stated how delivery is measured when a phone is off? [Measurability, Spec §AC-008]

## Dependencies & Assumptions

- [ ] CHK009 - Are costs and accounts that only the owner can open listed? [Dependency, Spec §Assumptions]
