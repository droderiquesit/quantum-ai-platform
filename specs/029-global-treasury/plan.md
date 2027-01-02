# Implementation Plan: Capital Manager and Global Treasury

**Branch**: none (package `029-global-treasury`) | **Date**: 2027-01-02 | **Spec**: [spec.md](./spec.md)

## Summary

The code already prices a transfer, keeps settlement calendars, signed corridors and a registry of destinations, and refuses what is not registered. It knows one way at a time. This plan puts a desk on top: dated sheets, a comparison of all roads, ten steps for a new place, eight signs, one number for each movement, and loans as one more road. A flow engine then plans working money all day across simulated wallets, exchanges and a multi-asset bank, inside one mandate, with a second guard that signs or refuses. Above them the Capital Manager judges each call for money: six caps for its size, the place that misses it least, what remains after cost and tax, and what was learned. No part of it can reach a real place.

## Technical Context

**Language/Version**: Rust 2024, toolchain 1.94.1

**Primary Dependencies**: workspace crates only. No new package

**Storage**: store port with a local implementation first (`SD-03`); the deployed store is open (`OD-STORE`)

**Testing**: `cargo test`; `WE-50`; 10,000 random orders of events; a made-up year; planted dangers

**Target Platform**: Linux container

**Project Type**: libraries in the central program, one view, one acceptance suite

**Performance Goals**: one look over 30 places in seconds. A target, not measured

**Constraints**: nothing reaches a bank, an exchange or a lender; money in exact decimals; time is passed in, never read

**Scale/Scope**: 12 to 40 currencies, 30 to 200 places, hundreds of movements a month

## Constitution Check

| Principle | Before design | After design |
|---|---|---|
| I. No live order | Pass | Pass. The desk holds no order and no transfer; its output is a proposal |
| II. Evidence | Pass | Pass. Shadow results are labelled as shadow |
| III. Refuse, fail closed | Pass | Pass. A missing fact, an old sheet or an unanswered question refuses |
| IV. Determinism | Pass | Pass. Costs, times, limits and loan tests are arithmetic; a model may only draft a sheet for a person to confirm |
| V. Reproducible | Pass | Pass. Every look and every movement can be replayed from its records |
| VI. Boundaries | Pass | Pass. New modules stay in two existing service crates; the kernel joins them |
| VII. Tests that can fail | Pass | Pass. Each task names the break that must make its test fail |
| VIII. Secrets, rights, privacy | Pass | Pass. Synthetic data only; no secret in a record or log |

**Unratified proposals relied on**: `INV-03`, `INV-07`, `INV-08`, `INV-16`, `INV-17`, proposals of the blueprint.

**Conflicts**: None with the code. A change of currency stays a person's act in both.

## Project Structure

### Documentation (this feature)

```text
specs/029-global-treasury/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md, tasks.md
├── contracts/treasury.md
└── checklists/
```

### Source Code (repository root)

```text
backend/crates/services/qip-capital-fabric/src/road_sheets.rs     # new, over transfer.rs and settlement.rs
backend/crates/services/qip-capital-fabric/src/currency_sheets.rs # new
backend/crates/services/qip-capital-fabric/src/three_looks.rs     # new, three closes and two calendars
backend/crates/services/qip-capital-fabric/src/avoid_trip.rs      # new
backend/crates/services/qip-capital-fabric/src/road_finder.rs     # new
backend/crates/services/qip-capital-fabric/src/asset_ways.rs      # new
backend/crates/services/qip-capital-fabric/src/new_place.rs       # new, over destination.rs
backend/crates/services/qip-capital-fabric/src/place_types.rs     # new
backend/crates/services/qip-capital-fabric/src/platform_jobs.rs   # new
backend/crates/services/qip-capital-fabric/src/move_signs.rs      # new
backend/crates/services/qip-capital-fabric/src/movements.rs       # new, over journal.rs
backend/crates/services/qip-capital-fabric/src/five_views.rs      # new
backend/crates/services/qip-capital-fabric/src/thirteen_dangers.rs # new
backend/crates/services/qip-treasury/src/foreign_accounts.rs      # new
backend/crates/services/qip-treasury/src/loan_offers.rs           # new
backend/crates/services/qip-treasury/src/loan_questions.rs        # new
backend/crates/services/qip-treasury/src/call_distance.rs         # new
backend/crates/services/qip-treasury/src/ready_money.rs           # new
frontend/portal/src/apps/treasury/world/                          # new view
backend/crates/services/qip-capital-fabric/src/flow_mandate.rs    # new
backend/crates/services/qip-capital-fabric/src/flow_network.rs    # new, hub, venues, edge, three speeds
backend/crates/services/qip-capital-fabric/src/flow_engine.rs     # new
backend/crates/services/qip-capital-fabric/src/flow_worth.rs      # new, no running in circles
backend/crates/services/qip-capital-fabric/src/chain_state.rs     # new
backend/crates/services/qip-capital-fabric/src/coin_health.rs     # new
backend/crates/services/qip-capital-fabric/src/pool_checks.rs     # new
backend/crates/services/qip-capital-fabric/src/flow_failures.rs   # new
backend/crates/services/qip-capital/src/money_calls.rs            # new
backend/crates/services/qip-capital/src/six_caps.rs               # new, over allocation.rs and capacity.rs
backend/crates/services/qip-capital/src/giver.rs                  # new, over reservation.rs
backend/crates/services/qip-capital/src/spread_and_return.rs      # new
backend/crates/services/qip-capital/src/risk_setting.rs           # new
backend/crates/services/qip-capital/src/grow_steps.rs             # new, over compounding.rs
backend/crates/services/qip-capital/src/manager_lessons.rs        # new
backend/crates/services/qip-capital/src/asset_profiles.rs         # new
backend/crates/services/qip-capital-fabric/src/service_sheets.rs  # new
backend/crates/services/qip-capital-fabric/src/own_purse.rs       # new
backend/crates/services/qip-data-finder/src/venue_book.rs         # new
backend/crates/services/qip-market-ingestion/src/venue_family.rs  # new
backend/crates/services/qip-market-ingestion/src/watch_speed.rs   # new
backend/crates/services/qip-brokers/src/venue_orders.rs           # new
backend/crates/tests/qip-acceptance/tests/borrowed_library.rs     # new
backend/crates/services/qip-entity-resolution/src/same_item.rs    # new
backend/crates/services/qip-expansion/src/connector_maker.rs      # new
backend/crates/services/qip-capital-fabric/src/money_plug.rs      # new
backend/crates/services/qip-capital-fabric/src/invented_providers.rs # new, simulation only
backend/crates/services/qip-capital-fabric/src/arrivals.rs        # new
backend/crates/services/qip-capital-fabric/src/connections.rs     # new
backend/crates/tests/qip-acceptance/tests/money_moves.rs          # new
backend/crates/services/qip-capital/src/live_picture.rs           # new
backend/crates/services/qip-capital/src/lead_number.rs            # new
backend/crates/services/qip-capital/src/regret.rs                 # new
backend/crates/services/qip-optimization-engine/src/money_solver.rs # new, over problem.rs
backend/crates/apps/qip-capitald/src/main.rs                      # new program, started by hand in simulation only
backend/crates/tests/qip-acceptance/tests/capital_patterns.rs     # new
backend/crates/services/qip-capital/src/ready_purse.rs            # new
backend/crates/services/qip-capital/src/chance_chain.rs           # new
backend/crates/services/qip-capital/src/collectible_size.rs       # new
backend/crates/services/qip-money-engine/src/vault_share.rs       # new, over earmarks.rs
backend/crates/services/qip-money-engine/src/tax_sheets.rs        # new
backend/crates/services/qip-money-engine/src/what_remains.rs      # new
backend/crates/runtime/qip-kernel/src/capital_clock.rs            # new, the only place where the parts meet
backend/crates/tests/qip-acceptance/tests/capital_manager.rs      # new
backend/crates/services/qip-risk-engine/src/wallet_rules.rs       # new, the second guard, written apart
backend/crates/services/qip-money-engine/src/flow_lots.rs         # new
backend/crates/tests/qip-acceptance/tests/treasury_flow.rs        # new
backend/crates/tests/qip-acceptance/tests/treasury_year.rs        # new
backend/crates/tests/qip-acceptance/tests/forms_treasury.rs       # new
```

**Structure Decision**: the existing crates `qip-capital-fabric` (places, roads, movements) and `qip-treasury` (loans, ready money) grow instead of a third engine. Each new module has one job, so tasks do not meet in one file.

## What is reused, and how it changes

| Existing | Use here | Change |
|---|---|---|
| `transfer.rs` | Cost of one transfer | Tax, the way back and lateness join; several roads are ranked |
| `settlement.rs` | Calendars, arrival or "cannot say" | Two ends and three closes |
| `destination.rs`, `corridor.rs` | Signed places and caps | Ten steps before a place is proposed |
| `journal.rs` | Records that can be replayed | One number for each movement |
| `qip-capital` `collateral.rs`, `margin.rs` | Security and margin | Distance to a lender's call |

## Integration order

1. Sheets (story 1), then roads (story 2) and movements (story 5).
2. New places (story 3) after sheets.
3. Signs (story 4) after roads.
4. Loans (story 6) beside roads, compared there as one more road.
5. Dangers (story 7), then the page and the year (story 8).
6. The flow (story 9) after roads and movements; its guard (story 10) is written by another builder.
7. The Capital Manager (stories 11 to 14) uses the flow and is proved last.

## Observability

Roads thrown out by reason, cost against the official rate, expected and real arrival, late and unknown movements, money on its way, idle money by region, distance to each call. Alerts: a movement late or unknown, five views that differ, a call nearer than 35%, foreign accounts near the reporting line.

## Migration, rollout and rollback

- **Off → shadow**: the desk writes proposals beside the present transfer plan; nothing reads them.
- **Shadow → shown**: the owner sees them on the page, marked as paper.
- **Shown → list**: they feed the one list of `ALG-LEDGER`. The list still moves nothing by itself.
- **Rollback**: switch the desk off; books, duties and the wallet go on without it.

## Complexity Tracking

| Added complexity | Why needed | Simpler alternative rejected because |
|---|---|---|
| None | - | - |
