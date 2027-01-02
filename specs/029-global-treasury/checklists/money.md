# Money that moves and borrows Checklist: Capital Manager and Global Treasury

**Purpose**: Test whether the requirements are complete, clear and consistent before delivery starts
**Created**: 2027-01-02
**Feature**: [spec.md](../spec.md)

**Note**: Reviewer-owned. `[x]` means a reviewer other than the author judged the requirement good enough. It does not mean anything was built.

## Requirement Clarity

- [ ] CHK001 - Is the sum of working money, as opposed to the reserve, defined so that no one can stretch it? [Clarity, Spec §FR-030]

## Requirement Completeness

- [ ] CHK002 - Is it stated who holds which part of the key, and what happens when one is lost? [Gap, blueprint §68.5]
- [ ] CHK003 - Is every way money can be in two places, or in none, covered by a state? [Completeness, Spec §FR-016]
- [ ] CHK004 - Is it stated who reads terms again after 90 days? [Gap, blueprint §67.14]

## Requirement Clarity

- [ ] CHK005 - Is "whole cost" exact enough for two people to get the same cent? [Clarity, blueprint §67.5]
- [ ] CHK006 - Is it clear when a currency is *with care* and when *controlled*? [Ambiguity, Spec §AC-003]

## Requirement Consistency

- [ ] CHK007 - Do the limits here agree with `RR-R11` and chapter 35? [Consistency, blueprint §67.10]
- [ ] CHK008 - Does the wallet of `ALG-LEDGER` own the ranges and this feature only the roads? [Consistency, Spec §Scope]

## Scenario Coverage

- [ ] CHK009 - Are frozen accounts, returned parts and renamed currencies covered? [Coverage, Spec §Edge Cases]
- [ ] CHK010 - Is a loan covered from offer to register, including a refused draw? [Coverage, Spec §FR-022]

## Acceptance Criteria Quality

- [ ] CHK011 - Can "known in time" be measured? [Measurability, Spec §SC-002]

## Dependencies & Assumptions

- [ ] CHK012 - Is it stated what works before `OD-BORROW` and `OD-WALLET` are answered? [Assumption, Spec §Open decisions]
