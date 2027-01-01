# Implementation Plan: Command Center

**Branch**: none (package `016-command-center`) | **Date**: 2027-01-01 | **Spec**: [spec.md](./spec.md)

## Summary

The portal already installs on a phone, shows PAPER TRADING on every screen, never stores answers of the API, and puts the kill switch in the frame of each page. What is missing is a home screen that answers in ten seconds, ages on figures, requests in plain words, ranked notices and summaries that are checked. The API today reads and acts in one process, so the last task takes the acting part out.

## Technical Context

**Language/Version**: TypeScript with strict checks for the portal; Rust for the API

**Primary Dependencies**: workspace crates only. No new package

**Storage**: store port with a local implementation first (`SD-03`); the deployed store is open (`OD-STORE`)

**Testing**: Playwright at phone size for each story, with an automated accessibility check; `cargo test -p qip-api`

**Target Platform**: Linux container

**Project Type**: web application and its read API

**Performance Goals**: first content within 1.5 s; cached reads within 300 ms and others within 2 s, for 95 of 100. Targets, not measured

**Constraints**: no order control; no approval on this surface; no new package without review; nothing sensitive stored on the phone

**Scale/Scope**: one owner and a few stewards; 20 reads a second

## Constitution Check

| Principle | Before design | After design |
|---|---|---|
| I. No live order | Pass | Pass. No control can place an order, and the paper label stays on every screen |
| II. Evidence | Pass | Pass. Shadow results are labelled as shadow |
| III. Refuse, fail closed | Pass | Pass. Late, missing and offline data are marked; actions are off when offline |
| IV. Determinism | Pass | Pass. Figures come from records; a model only words them |
| V. Reproducible | Pass | Pass. Each request and its interpretation is kept |
| VI. Boundaries | Pass | Pass. Screens hold no rules; the API loses its acting part |
| VII. Tests that can fail | Pass | Pass. Each task names the break that must make its test fail |
| VIII. Secrets, rights, privacy | Pass | Pass. Notices carry an identifier only; search hides what the person may not see |

**Unratified proposals relied on**: `INV-08` is served by the brake. `BR-08` and `BR-17` govern figures and labels.

**Conflicts**: none

## Project Structure

### Documentation (this feature)

```text
specs/016-command-center/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md, tasks.md
├── contracts/command-center.md
└── checklists/
```

### Source Code (repository root)

```text
frontend/portal/src/app/(portal)/page.tsx            # the home screen
frontend/portal/src/app/(portal)/ask/                # new
frontend/portal/src/components/chrome/{KillSwitch,PaperTradingBanner,AppShell}.tsx
frontend/portal/public/sw.js
backend/crates/apps/qip-api/src/{home,requests,notices}.rs   # new
backend/crates/apps/qip-api/src/{routes,auth}.rs
backend/crates/services/qip-narrator/                # new: summaries checked against records
```

**Structure Decision**: extend the portal instead of starting a new app. The home screen is one answer of the API, so that the ten-second test does not depend on ten calls. Requests in plain words pass through the model gateway and end as one of four kinds; a fixed rule, and not the model, decides that anything with an effect is a draft.

## What is reused, and how it changes

| Existing | Use here | Change |
|---|---|---|
| Installable portal with `sw.js` and `manifest.ts` | The phone app | Extend: last state with its age, actions off |
| `KillSwitch.tsx`, `PaperTradingBanner.tsx`, `AppShell.tsx` | Brake and label on every screen | Extend: press and hold, list of confirmations |
| Route table, input limits and role checks in `qip-api` | The read API | Refactor: acting routes leave, persons replace roles |
| Number finder in `qip-ai/src/language.rs` | Checking summaries | Used with cited records |
| Notice rules (`ALG-EFFECT`) | Delivery | This feature ranks and shows; that one delivers |

## Integration order

1. Home state and screen (story 1).
2. Brake (story 3), as soon as the halt of `ALG-AUTH` exists.
3. Requests (story 2), notices (story 4) and summaries (story 5).
4. Separation of reading and acting last, when authority and effect have their own programs.

## Observability

Time to first content, age of figures at display, requests by kind, refused requests, brake presses and time to confirm, notices by severity and way, minutes asked and spent, summaries refused. Alerts: a highest-severity notice without acknowledgment, a brake without all confirmations.

## Migration, rollout and rollback

- The present screens stay. The new home replaces the first page behind a switch, and the old one remains reachable until the owner decides (`OD-DIRECTION`).
- **Rollback**: turn the switch off.

## Complexity Tracking

| Added complexity | Why needed | Simpler alternative rejected because |
|---|---|---|
| A small service crate for summaries | The check must not live in the screen or in the model adapter | In the screen, it would be a rule in the browser |
