# Implementation Plan: Financial Operating System

**Branch**: none (package `025-financial-operating-system`) | **Date**: 2027-01-01 | **Spec**: [spec.md](./spec.md)

## Summary

The console is a Next.js application with more than fifty pages, a shell with navigation, command palette and brake, and shared packages for tokens, charts and contracts. This plan turns the frame into a window manager with linked selection and saved workspaces, gives each object one address, moves pages into applications by a recorded list, makes an unlabelled figure impossible to draw, and adds the assistant panel and the pictures.

## Technical Context

**Language/Version**: TypeScript 6 strict, Next.js 16.5.3, React 19.2.8; Rust 2024 for the server side

**Primary Dependencies**: packages that are already installed. No new one

**Storage**: store port with a local implementation first (`SD-03`); the deployed store is open (`OD-STORE`)

**Testing**: Playwright for journeys; the package tests; `npm run lint` and `npm run build`

**Target Platform**: Linux container

**Project Type**: web application and two server modules

**Performance Goals**: the targets of §61.11 at the 75th percentile on a named three-year-old computer. Not measured

**Constraints**: nothing here approves; no order control; an environment label on every figure

**Scale/Scope**: one owner, a few others; 59 applications, 232 views

## Constitution Check

| Principle | Before design | After design |
|---|---|---|
| I. No live order | Pass | Pass. No control can submit an order; paper and simulation labels are part of each figure |
| II. Evidence | Pass | Pass. Shadow results are labelled as shadow |
| III. Refuse, fail closed | Pass | Pass. A right that cannot be checked hides the view |
| IV. Determinism | Pass | Pass. The browser formats and never calculates |
| V. Reproducible | Pass | Pass. Answers and pictures link to records |
| VI. Boundaries | Pass | Pass. New screens in the portal; server modules in `qip-api` |
| VII. Tests that can fail | Pass | Pass. Each task names the break that must make its test fail |
| VIII. Secrets, rights, privacy | Pass | Pass. Synthetic data only; no secret in a record or log |

**Unratified proposals relied on**: `INV-21`, a proposal of the blueprint.

**Conflicts**: two consoles exist today (`frontend/portal` and `qip-web`). The list of page ends keeps the portal and retires the other only after each of its views exists here.

## Project Structure

### Documentation (this feature)

```text
specs/025-financial-operating-system/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md, tasks.md
├── contracts/shell.md
└── checklists/
```

### Source Code (repository root)

```text
frontend/portal/src/shell/              # new: windows, links, workspaces
frontend/portal/src/apps/               # new: applications by suite
frontend/portal/src/app/                # addresses, old ones redirect
frontend/packages/ui/, design-tokens/   # figure, eight states, themes
backend/crates/apps/qip-api/src/        # search, workspaces, rights for views
docs/product/RECONCILIATION.md          # page ends
```

**Structure Decision**: applications are modules with a manifest in one web build, loaded when opened. Selection is a typed value, never text. The figure component requires its four companions by type.

## What is reused, and how it changes

| Existing | Use here | Change |
|---|---|---|
| `AppShell`, `Nav`, `CommandPalette`, `KillSwitch` | Frame, entrance, brake | Windows, links, objects first |
| `EnvironmentBadge`, `PaperTradingBanner`, `Simulated` | Labels | Part of each figure as well as the frame |
| `packages/ui`, `design-tokens`, `charts` | Look and parts | Eight states; the contrast table of §61.11 |
| More than fifty portal pages | Most first views | Moved by list, one suite at a time |
| `PlatformProvider`, `EventFeed` | Live data | Sequence numbers and a fresh snapshot after a gap |

## Integration order

1. The frame (story 1) and addresses (story 2).
2. Pages by suite (story 3), Money first.
3. Assistant (story 4) and pictures (story 5).

## Observability

Time to first view, time to follow a selection, failing applications, views without data, refused views, old addresses still used, answers without evidence. Alerts: a shell failure, a brake that did not draw.

## Migration, rollout and rollback

- **Off → shadow**: the new shell lives beside today's pages for the owner.
- **Shadow → enforce**: suites move one by one; old addresses lead to the new view.
- **Rollback**: each suite returns to its old pages with one setting until all have moved.

## Complexity Tracking

| Added complexity | Why needed | Simpler alternative rejected because |
|---|---|---|
| None | - | - |
