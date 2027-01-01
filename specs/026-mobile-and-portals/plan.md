# Implementation Plan: Phone, Tablet and Outside Portals

**Branch**: none (package `026-mobile-and-portals`) | **Date**: 2027-01-01 | **Spec**: [spec.md](./spec.md)

## Summary

Today a phone uses the installed web page, and `frontend/mobile` holds only a note that says so. This plan puts what both ways share into one small Rust core, improves the web page first, prepares native apps behind the owner's decision, proves delivery of notices, and gives each outside audience its own door to published extracts.

## Technical Context

**Language/Version**: Rust 2024 for the shared core; TypeScript for web and portals; Kotlin with Compose and Swift with SwiftUI only after `OD-MOBILE`

**Primary Dependencies**: packages already installed. Native toolkits and a binding generator would need the owner's decision and an admission record each

**Storage**: store port with a local implementation first (`SD-03`); the deployed store is open (`OD-STORE`)

**Testing**: Playwright on emulated phones; package tests; real phones for delivery, speed and keys

**Target Platform**: Linux container

**Project Type**: web application, small core library, separate portal application; native apps later

**Performance Goals**: targets of §61.8 and §61.11. Not measured

**Constraints**: no approval, loosening or order control on any portal or notice; no store account, signing key or payment

**Scale/Scope**: one owner, a few devices, a few rooms

## Constitution Check

| Principle | Before design | After design |
|---|---|---|
| I. No live order | Pass | Pass. No control can submit an order, on any device |
| II. Evidence | Pass | Pass. Shadow results are labelled as shadow |
| III. Refuse, fail closed | Pass | Pass. No connection, no proof, no legal answer: refused |
| IV. Determinism | Pass | Pass. Display rules are shared code; nothing is calculated on the phone |
| V. Reproducible | Pass | Pass. Waiting actions, receipts and views of rooms are records |
| VI. Boundaries | Pass | Pass with a decision. Kotlin and Swift would widen the one exception to *Rust everywhere*; they wait for `OD-MOBILE` |
| VII. Tests that can fail | Pass | Pass. Each task names the break that must make its test fail |
| VIII. Secrets, rights, privacy | Pass | Pass. Synthetic data only; no secret in a record or log |

**Unratified proposals relied on**: None beyond those in force.

**Conflicts**: `frontend/mobile/README.md` says the phone is the installed web page; the blueprint now prefers native apps (`DEC-65`). Nothing changes until the owner decides.

## Project Structure

### Documentation (this feature)

```text
specs/026-mobile-and-portals/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md, tasks.md
├── contracts/devices-and-rooms.md
└── checklists/
```

### Source Code (repository root)

```text
frontend/mobile/core/                         # new, shared Rust core
frontend/portal/public/sw.js, src/shell/      # phone layout, offline
frontend/mobile/android/, frontend/mobile/ios/  # only after OD-MOBILE
frontend/rooms/                               # new, portal application for outsiders
backend/crates/apps/qip-api/src/devices.rs    # new, devices and receipts
backend/crates/apps/qip-api/src/extracts.rs   # new, published copies
```

**Structure Decision**: order of work protects the answer. Everything useful with either decision comes first; native screens are one separate task.

## What is reused, and how it changes

| Existing | Use here | Change |
|---|---|---|
| Installed web page, `sw.js`, `InstallApp.tsx`, `offline` page | Phone use today | Five places, ages, waiting actions |
| `KillSwitch.tsx` and the halt routes | The brake | A second route and *not confirmed* |
| `(marketing)` pages | The public site | A check for figures and promises |
| Terraform modules for public and internal edges | Separate doors | A design for rooms; nothing applied |

## Integration order

1. Phone layout on the web (story 1), then brake (story 2) and offline use (story 4).
2. Devices (story 5), then notices (story 3).
3. Rooms (story 6). Native apps after the decision.

## Observability

Delivery by device and minute, unconfirmed stops, waiting actions refused, speed on the named phone, devices by state, views of rooms, refused requests from portals. Alerts: delivery below target, a stop not confirmed in 10 seconds, any request from a portal to the core.

## Migration, rollout and rollback

- **Off → shadow**: receipts and device records are collected.
- **Shadow → enforce**: confirmation needs a registered device. Native apps, if wanted, start with the owner only.
- **Rollback**: the web page. Devices that were ended stay ended.

## Complexity Tracking

| Added complexity | Why needed | Simpler alternative rejected because |
|---|---|---|
| Two more languages, if decided | Widgets, hardware keys and background work are offered only to native apps | One shared toolkit is weaker there; the web lacks them |
