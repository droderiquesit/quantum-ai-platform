# Money integrity Checklist: Enterprise Ledger

**Purpose**: Test whether the requirements are complete, clear and consistent before delivery starts
**Created**: 2027-01-01
**Feature**: [spec.md](../spec.md)

**Note**: Reviewer-owned. `[x]` means a reviewer other than the author judged the requirement good enough. It does not mean anything was built.

## Requirement Completeness

- [ ] CHK001 - Are all six classes of break defined with who resolves them and by when? [Completeness, Spec §AC-013]
- [ ] CHK002 - Is it stated how opening balances enter the books? [Completeness, plan]
- [ ] CHK003 - Is the content of the offline copy defined well enough to test a seven-day outage? [Completeness, Spec §AC-020]

## Requirement Clarity

- [ ] CHK004 - Is "available" defined once and used the same way everywhere? [Clarity, Spec §Terms]
- [ ] CHK005 - Are business days defined for entities in different countries? [Ambiguity]
- [ ] CHK006 - Is soft-closed distinguished from closed in every requirement about periods? [Clarity, Spec §FR-016]

## Requirement Consistency

- [ ] CHK007 - Do the rules for reservations agree with those of limits and budgets in ALG-AUTH? [Consistency, Spec §FR-007]
- [ ] CHK008 - Can paper results and enterprise money be confused under any requirement? [Consistency, Constitution I]

## Scenario Coverage

- [ ] CHK009 - Are requirements defined for a refund, a reversal by the bank and a partial payment? [Coverage]
- [ ] CHK010 - Is recovery from a failed chain check defined? [Coverage, Spec §AC-007]

## Non-Functional Requirements

- [ ] CHK011 - Can each success figure be measured with synthetic data as written? [Measurability, Spec §SC]

## Dependencies & Assumptions

- [ ] CHK012 - Is the effect of the open store decision on the five ledger rules stated? [Assumption, OD-STORE]
