# Implementation Plan: Company Operations and Exit

**Branch**: none (package `012-company-operations-and-exit`) | **Date**: 2027-01-01 | **Spec**: [spec.md](./spec.md)

## Summary

Almost nothing here exists, and no company is owned. One useful piece does: a close rule that accepts no difference. This plan builds the separation and the group report first, because a mistake there cannot be undone, then initiatives and the two comparisons. Everything runs on synthetic companies.

## Technical Context

**Language/Version**: Rust 2024, toolchain 1.94.1

**Primary Dependencies**: workspace crates only. No new package

**Storage**: store port with a local implementation first (`SD-03`); the deployed store is open (`OD-STORE`)

**Testing**: `cargo test`; a parent and two synthetic companies with planted differences; the published tables as fixtures

**Target Platform**: Linux container

**Project Type**: libraries; pages arrive with `ALG-COMMAND`

**Performance Goals**: a group report of ten companies within seconds. Target, not measured

**Constraints**: a company is part of every key; exact decimals; no real company data

**Scale/Scope**: a handful of companies, one pack a month from each

## Constitution Check

| Principle | Before design | After design |
|---|---|---|
| I. No live order | Pass | Pass. No payment or signature exists here |
| II. Evidence | Pass | Pass. Shadow results are labelled as shadow |
| III. Refuse, fail closed | Pass | Pass. A late pack makes a report incomplete; a conflict in ownership gives no answer |
| IV. Determinism | Pass | Pass. Classes, eliminations and comparisons are rules |
| V. Reproducible | Pass | Pass. Reports are remade from the same packs |
| VI. Boundaries | Pass | Pass. One new service crate; consolidation extends the books |
| VII. Tests that can fail | Pass | Pass. Each task names the break that must make its test fail |
| VIII. Secrets, rights, privacy | Pass | Pass. A reader's company is taken from identity, never from the request |

**Unratified proposals relied on**: `INV-12`. A new rule. The owner ratifies it under `OD-CONSTITUTION`.

**Conflicts**: the blueprint defines a verified saving in two ways. The specification uses both with different names.

## Project Structure

### Documentation (this feature)

```text
specs/012-company-operations-and-exit/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md, tasks.md
├── contracts/companies.md
└── checklists/
```

### Source Code (repository root)

```text
backend/crates/services/qip-companies/               # new: access, packs, initiatives, agreements, reviews
backend/crates/services/qip-money-engine/src/group.rs   # new: eliminations, currency, group report
backend/crates/services/qip-private-markets/src/     # growth comparison, sale and holding
backend/crates/tests/qip-acceptance/tests/company_journeys.rs   # new
```

**Structure Decision**: the new crate holds no formula and no ledger. It takes packs and results as input, so a company's books never have to be opened to run a group report.

## What is reused, and how it changes

| Existing | Use here | Change |
|---|---|---|
| Zero-difference close in `qip-money-engine` | Rule for intercompany items | Applied to pairs of companies |
| Books for each entity (`ALG-LEDGER`) | Packs come from locked months | Signed export of one month |
| Structures and ceiling (`ALG-ACQUIRE`) | Add-on, sale and holding cases | Used as functions |
| Causal estimates (`ALG-BELIEF`) | Evidence for a saving | Called when a control group exists |
| Tenant checks in the API (audit, `AU-01`) | Pattern for refusing other tenants | Company instead of tenant, in every key |

## Integration order

1. The wall (story 1), then the group report (story 2).
2. Initiatives (story 3) and agreements (story 4).
3. Comparisons for growth (story 5) and keeping (story 6) at any time after the ceiling exists.

## Observability

Refused reads and payments across companies, packs due and late, differences by pair, initiatives by class and overdue reviews, savings claimed against verified, company reviews done. Alerts: any read across companies, a guarantee outside the register, a pack five days late.

## Migration, rollout and rollback

- None. No company data exists. The first real company starts with its own books, and its packs enter in shadow for one closed month before a group report is used.
- **Rollback**: the group report is made by hand from the same packs.

## Complexity Tracking

| Added complexity | Why needed | Simpler alternative rejected because |
|---|---|---|
| A new service crate | No existing one may see several companies | In the ledger it could open books directly, which the wall forbids |

## Added after the coverage review

A monthly test of loan terms.

- `backend/crates/services/qip-companies/src/covenants.rs`: uses the lender's definitions stored with the structure, never a house definition

The constitution check above still holds: no live path, no new outside service, no new dependency.
