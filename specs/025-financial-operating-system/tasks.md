# Tasks: Financial Operating System

**Input**: Design documents from `specs/025-financial-operating-system/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/, quickstart.md

**Tests**: Required. Each task carries its own tests. *Break* names the fault that must make those tests fail before the task is done.

**Organization**: One task is one reviewable change. Tasks are grouped by user story.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: may run at the same time as other open tasks, because files and contracts do not overlap
- **Key**: durable work key, also used by the issue. **Needs**: tasks or work keys that must be finished first

## Phase 1: Setup (Shared Infrastructure)

No separate setup. New code starts in the first task that needs it.

## Phase 2: Foundational (Blocking Prerequisites)

None.

## Phase 3: User Story 1 - Work in one place (Priority: P1) 🎯 MVP

**Goal**: one workspace that survives.

**Independent Test**: open four windows, restart and continue.

- [ ] T001 [US1] Hold windows, link groups, the context and the brake in `frontend/portal/src/shell/` (new) and keep the shell when an application fails
  - Key: ALG-SHELL-FRAME-01
  - Covers: AC-001, AC-002, AC-003, AC-004, AC-020, AC-023
  - Fields: data-model.md `Workspace.windows`, `Workspace.links`, `Workspace.context`
  - Needs: none
  - Risk: Standard
  - Proof: `npx playwright test tests/shell.spec.ts`; restart, a failing application, a locked window, four widths, keyboard only; the label in a detached window, a window without one; two screens, three themes, a browser without window placement
  - Break: pass the selection as text
- [ ] T002 [US1] Store workspaces by version and decide rights for each person and view in `backend/crates/apps/qip-api/src/workspaces.rs` (new)
  - Key: ALG-SHELL-SAVE-01
  - Covers: AC-001, AC-005, AC-022
  - Fields: data-model.md `Workspace.version`, `Workspace.owner`, `Application.rights`
  - Needs: T001, ALG-AUTH-POLICY-01
  - Risk: High
  - Proof: `cargo test -p qip-api`; a shared workspace with fewer rights, two devices, a right taken away; every role against every row
  - Break: trust the rights stored in the workspace

## Phase 4: User Story 2 - Find and do anything (Priority: P1)

**Goal**: everything is one search away.

**Independent Test**: reach twenty objects by keyboard only.

- [ ] T003 [US2] Give nineteen kinds of object one address, preview and menu, search them first and turn protected commands into drafts, in `backend/crates/apps/qip-api/src/objects.rs` (new) and `frontend/portal/src/components/chrome/CommandPalette.tsx`
  - Key: ALG-SHELL-OBJECTS-01
  - Covers: AC-006, AC-007, AC-008
  - Fields: data-model.md `Object address.kind`
  - Needs: T001, ALG-COMMAND-SEARCH-01
  - Risk: Standard
  - Proof: `npx playwright test tests/objects.spec.ts`; twenty objects by keyboard, a protected command, a record without rights
  - Break: rank by text match alone

## Phase 5: User Story 3 - Move every page into an application (Priority: P1)

**Goal**: no page is lost and no figure is bare.

**Independent Test**: compare the list of old pages with the new ones.

- [ ] T004 [US3] Make a figure without unit, time, source and environment impossible to draw, and draw eight states, in `frontend/packages/ui/`
  - Key: ALG-SHELL-FIGURE-01
  - Covers: AC-011, AC-012
  - Fields: data-model.md `Figure.as_of`, `Figure.source`, `Figure.environment`
  - Needs: none
  - Risk: High
  - Proof: `npm test` of the package and `npx playwright test tests/states.spec.ts`; each companion missing, each state, contrast in both themes
  - Break: make the environment optional
- [ ] T005 [US3] Move the pages of Home, Money, Invest and Control into applications and lead old addresses to them, in `frontend/portal/src/apps/` (new)
  - Key: ALG-SHELL-MONEY-01
  - Covers: AC-009, AC-010, AC-021
  - Fields: data-model.md `Page end.decision`, `Page end.new`, `Application.views`
  - Needs: T003, T004, ALG-LEDGER-STATEMENT-01
  - Risk: Standard
  - Proof: `npx playwright test tests/page-ends.spec.ts`; each page in the list, each old address; no order control exists; a scan of every control and route for an order
  - Break: delete an old page before its view exists
- [ ] T006 [US3] Move the pages of Trade, Discover, Companies, Intelligence, Knowledge and Technology, and build the views whose records exist, in `frontend/portal/src/apps/`
  - Key: ALG-SHELL-SUITES-01
  - Covers: AC-009, AC-010, AC-011
  - Fields: data-model.md `Application.opens`
  - Needs: T005
  - Risk: Standard
  - Proof: `npx playwright test tests/page-ends.spec.ts`; views without records show why they are empty
  - Break: show sample data in an empty view

## Phase 6: User Story 4 - Ask about what is on screen (Priority: P2)

**Goal**: answers stand on records.

**Independent Test**: ask the eleven example questions.

- [ ] T007 [US4] Show the assistant beside any selection with linked numbers and built views in `frontend/portal/src/shell/assistant/` (new)
  - Key: ALG-SHELL-PANEL-01
  - Covers: AC-013, AC-014, AC-015, AC-016
  - Needs: T003, T004, ALG-COMMAND-ASK-01
  - Risk: High
  - Proof: `npx playwright test tests/assistant.spec.ts`; the eleven questions, a planted instruction in a document, a request to approve by text and voice
  - Break: show a number without its link

## Phase 7: User Story 5 - See the whole enterprise (Priority: P2)

**Goal**: the whole can be seen and followed to proof.

**Independent Test**: follow one point on the map to its evidence.

- [ ] T008 [US5] Draw world, intelligence, opportunity, capital and agent views from the same records, with words and tables, in `frontend/portal/src/apps/pictures/` (new)
  - Key: ALG-SHELL-PICTURES-01
  - Covers: AC-017, AC-018, AC-019
  - Needs: T006, ALG-REGION-BRAINS-01
  - Risk: Standard
  - Proof: `npx playwright test tests/pictures.spec.ts`; a path from region to evidence, data that stops, no motion, a screen reader
  - Break: animate while data is stored

## Phase 8: Polish & Cross-Cutting Concerns

None. Each task documents its own behavior.

## Phase 9: User Story 6 - Close what a full reading found missing (Priority: P2)

**Goal**: parts of the blueprint that no story above covers.

**Independent Test**: the made-up case named in each condition.

- [ ] T009 [US6] Show each long task with its progress and cost, let it be stopped, and keep two lists apart, in `frontend/portal/src/shell/long-tasks/` (new)
  - Key: ALG-SHELL-LONGTASKS-01
  - Covers: AC-024 to AC-026
  - Needs: ALG-SHELL-FRAME-01
  - Risk: Standard
  - Proof: `npx playwright test tests/shell/long-tasks.spec.ts`; each condition with its made-up case, once kept and once broken
  - Break: end the task when its window closes
- [ ] T010 [US6] Let the owner speak, see what was heard, and hear it read back, in `frontend/portal/src/shell/voice/` (new)
  - Key: ALG-SHELL-VOICE-01
  - Covers: AC-027 to AC-030
  - Needs: ALG-SHELL-PANEL-01
  - Risk: Standard
  - Proof: `npx playwright test tests/shell/voice.spec.ts`; each condition with its made-up case, once kept and once broken
  - Break: approve by a played recording
- [ ] T011 [US6] Draw every chart and part by the rules of the design system, in `frontend/portal/src/shell/chart-rules/` (new)
  - Key: ALG-SHELL-CHARTS-01
  - Covers: AC-031 to AC-034
  - Needs: ALG-SHELL-FIGURE-01
  - Risk: Standard
  - Proof: `npx playwright test tests/shell/chart-rules.spec.ts`; each condition with its made-up case, once kept and once broken
  - Break: start the axis of bars above zero
- [ ] T012 [US6] Make windows, live changes and time limits usable without a mouse or without sight, in `frontend/portal/src/shell/assisted-use/` (new)
  - Key: ALG-SHELL-ACCESS-01
  - Covers: AC-035 to AC-038
  - Needs: ALG-SHELL-FRAME-01
  - Risk: Standard
  - Proof: `npx playwright test tests/shell/assisted-use.spec.ts`; each condition with its made-up case, once kept and once broken
  - Break: read every price change aloud
- [ ] T013 [US6] Measure how fast the interface really is, and recover after a gap in live data, in `frontend/portal/src/shell/interface-speed/` (new)
  - Key: ALG-SHELL-SPEEDUI-01
  - Covers: AC-039 to AC-042
  - Needs: ALG-SHELL-FRAME-01
  - Risk: Standard
  - Proof: `npx playwright test tests/shell/interface-speed.spec.ts`; each condition with its made-up case, once kept and once broken
  - Break: fill a gap by guessing
- [ ] T014 [US6] Open only applications that are in the register with their rights, objects and data contracts, in `backend/crates/apps/qip-api/src/application_register.rs` (new)
  - Key: ALG-SHELL-APPLIST-01
  - Covers: AC-043 to AC-046
  - Needs: ALG-SHELL-SAVE-01, ALG-SHELL-OBJECTS-01
  - Risk: High
  - Proof: `cargo test -p qip-api application_register`; each condition with its made-up case, once kept and once broken
  - Break: check the rights in the browser only

## Phase 10: User Story 7 - Home: open the day (Priority: P2)

**Goal**: each application of the suite Home answers its question in its first sentence. The older tasks moved pages and built the frame; the content is built here.

**Independent Test**: made-up records, the planted case, and the same on a phone.

- [ ] T015 [US7] Build the application Executive Home with its screens Today, Fifteen answers, Decisions waiting, Briefing, over the records that exist, in `frontend/portal/src/apps/executive-home/` (new)
  - Key: ALG-SHELL-APP-01
  - Covers: AC-047 to AC-050
  - Needs: ALG-SHELL-MONEY-01, ALG-COMMAND-HOME-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/executive-home.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: fill the quiet space with old news
- [ ] T016 [US7] Build the application Tasks and Calendar with its screens Agenda, Tasks, Obligations, Background work, over the records that exist, in `frontend/portal/src/apps/tasks-and-calendar/` (new)
  - Key: ALG-SHELL-APP-59
  - Covers: AC-050 to AC-053
  - Needs: ALG-SHELL-MONEY-01, ALG-LEDGER-DUTIES-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/tasks-and-calendar.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: list only the entries made by hand

## Phase 11: User Story 8 - Money: show the money (Priority: P2)

**Goal**: each application of the suite Money answers its question in its first sentence. The older tasks moved pages and built the frame; the content is built here.

**Independent Test**: made-up records, the planted case, and the same on a phone.

- [ ] T017 [US8] Build the application Financial Overview with its screens Position, Movement, Income, Forecast, over the records that exist, in `frontend/portal/src/apps/financial-overview/` (new)
  - Key: ALG-SHELL-APP-02
  - Covers: AC-054 to AC-057
  - Needs: ALG-SHELL-MONEY-01, ALG-LEDGER-WALLET-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/financial-overview.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: add the sale to income
- [ ] T018 [US8] Build the application Net Worth with its screens Total, By type, By certainty, History, over the records that exist, in `frontend/portal/src/apps/net-worth/` (new)
  - Key: ALG-SHELL-APP-03
  - Covers: AC-057 to AC-060
  - Needs: ALG-SHELL-MONEY-01, ALG-LEDGER-WALLET-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/net-worth.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: show one total without its certainty
- [ ] T019 [US8] Build the application Accounts with its screens List, Account detail, Breaks, Registry, over the records that exist, in `frontend/portal/src/apps/accounts/` (new)
  - Key: ALG-SHELL-APP-04
  - Covers: AC-057, AC-061 to AC-063
  - Needs: ALG-SHELL-MONEY-01, ALG-PLATFORM-ACCOUNTS-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/accounts.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: hide accounts that no record knows
- [ ] T020 [US8] Build the application Banking with its screens Balances, Payments, Receipts, Statements, over the records that exist, in `frontend/portal/src/apps/banking/` (new)
  - Key: ALG-SHELL-APP-05
  - Covers: AC-057, AC-064 to AC-066
  - Needs: ALG-SHELL-MONEY-01, ALG-LEDGER-STATEMENT-01
  - Risk: High
  - Proof: `npx playwright test tests/apps/banking.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: show the proposal as paid
- [ ] T021 [US8] Build the application Treasury with its screens Buckets, Ladder, Rates, Currency, over the records that exist, in `frontend/portal/src/apps/treasury/` (new)
  - Key: ALG-SHELL-APP-06
  - Covers: AC-057, AC-067 to AC-069
  - Needs: ALG-SHELL-MONEY-01, ALG-LEDGER-SUPPLY-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/treasury.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: move it without asking
- [ ] T022 [US8] Build the application Capital Management with its screens Allocation, Grants, Regrets, What if, over the records that exist, in `frontend/portal/src/apps/capital-management/` (new)
  - Key: ALG-SHELL-APP-07
  - Covers: AC-057, AC-070 to AC-072
  - Needs: ALG-SHELL-MONEY-01, ALG-ALLOC-ALLOCATE-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/capital-management.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: show the refusal as a mistake
- [ ] T023 [US8] Build the application Cash Flow with its screens 13 weeks, 24 months, Obligations, Scenarios, over the records that exist, in `frontend/portal/src/apps/cash-flow/` (new)
  - Key: ALG-SHELL-APP-08
  - Covers: AC-057, AC-073 to AC-075
  - Needs: ALG-SHELL-MONEY-01, ALG-LEDGER-CASH-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/cash-flow.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: show only the balance at the end
- [ ] T024 [US8] Build the application Financial Statements with its screens Income, Balance, Cash, Entities, Close, over the records that exist, in `frontend/portal/src/apps/financial-statements/` (new)
  - Key: ALG-SHELL-APP-09
  - Covers: AC-057, AC-076 to AC-078
  - Needs: ALG-SHELL-MONEY-01, ALG-LEDGER-CLOSE-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/financial-statements.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: add both as if they were final
- [ ] T025 [US8] Build the application Revenue Streams with its screens By source, Margin, Trend, Concentration, over the records that exist, in `frontend/portal/src/apps/revenue-streams/` (new)
  - Key: ALG-SHELL-APP-10
  - Covers: AC-057, AC-079 to AC-081
  - Needs: ALG-SHELL-MONEY-01, ALG-ALLOC-BOARD-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/revenue-streams.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: sort by sales

## Phase 12: User Story 9 - Invest: show what is owned (Priority: P2)

**Goal**: each application of the suite Invest answers its question in its first sentence. The older tasks moved pages and built the frame; the content is built here.

**Independent Test**: made-up records, the planted case, and the same on a phone.

- [ ] T026 [US9] Build the application Portfolio Management with its screens Holdings, Exposure, Attribution, Rebalance, over the records that exist, in `frontend/portal/src/apps/portfolio-management/` (new)
  - Key: ALG-SHELL-APP-11
  - Covers: AC-082 to AC-085
  - Needs: ALG-SHELL-MONEY-01, ALG-MARKETS-EXPOSE-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/portfolio-management.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: show the funds as independent
- [ ] T027 [US9] Build the application Investments with its screens Theses, Funds, Real estate, Watchlist, over the records that exist, in `frontend/portal/src/apps/investments/` (new)
  - Key: ALG-SHELL-APP-12
  - Covers: AC-085 to AC-088
  - Needs: ALG-SHELL-MONEY-01, ALG-INVEST-RETIRE-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/investments.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: sort by profit
- [ ] T028 [US9] Build the application Global Markets with its screens World, Sessions, Instrument, News, over the records that exist, in `frontend/portal/src/apps/global-markets/` (new)
  - Key: ALG-SHELL-APP-13
  - Covers: AC-085, AC-089 to AC-091
  - Needs: ALG-SHELL-MONEY-01, ALG-MARKETS-RECORDS-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/global-markets.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: show the last price as live
- [ ] T029 [US9] Build the application Cryptocurrency with its screens Markets, Chains, Custody, Tokens, over the records that exist, in `frontend/portal/src/apps/cryptocurrency/` (new)
  - Key: ALG-SHELL-APP-14
  - Covers: AC-085, AC-092 to AC-094
  - Needs: ALG-SHELL-MONEY-01, ALG-MARKETS-CRYPTO-06
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/cryptocurrency.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: show one total for all coins
- [ ] T030 [US9] Build the application Foreign Exchange with its screens Rates, Exposure, Conversions, over the records that exist, in `frontend/portal/src/apps/foreign-exchange/` (new)
  - Key: ALG-SHELL-APP-15
  - Covers: AC-085, AC-095 to AC-097
  - Needs: ALG-SHELL-MONEY-01, ALG-MARKETS-EXPOSE-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/foreign-exchange.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: show only today's rate

## Phase 13: User Story 10 - Trade: show trading on paper (Priority: P2)

**Goal**: each application of the suite Trade answers its question in its first sentence. The older tasks moved pages and built the frame; the content is built here.

**Independent Test**: made-up records, the planted case, and the same on a phone.

- [ ] T031 [US10] Build the application Trading with its screens Strategies, Ladder of proof, Performance, Costs, over the records that exist, in `frontend/portal/src/apps/trading/` (new)
  - Key: ALG-SHELL-APP-16
  - Covers: AC-098 to AC-101
  - Needs: ALG-SHELL-SUITES-01, ALG-INVEST-PAPER-01
  - Risk: High
  - Proof: `npx playwright test tests/apps/trading.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: rank by result before costs
- [ ] T032 [US10] Build the application Orders with its screens Live, History, Unknown, Order detail, over the records that exist, in `frontend/portal/src/apps/orders/` (new)
  - Key: ALG-SHELL-APP-17
  - Covers: AC-101 to AC-104
  - Needs: ALG-SHELL-SUITES-01, ALG-EXECUTE-ORDERS-01
  - Risk: High
  - Proof: `npx playwright test tests/apps/orders.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: offer to send it again
- [ ] T033 [US10] Build the application Positions with its screens By venue, By strategy, Settlement, Breaks, over the records that exist, in `frontend/portal/src/apps/positions/` (new)
  - Key: ALG-SHELL-APP-18
  - Covers: AC-101, AC-105 to AC-107
  - Needs: ALG-SHELL-SUITES-01, ALG-EXECUTE-VIEWS-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/positions.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: show our figure only
- [ ] T034 [US10] Build the application Arbitrage with its screens Graph, Plans, Courses, Edge life, over the records that exist, in `frontend/portal/src/apps/arbitrage/` (new)
  - Key: ALG-SHELL-APP-19
  - Covers: AC-101, AC-108 to AC-110
  - Needs: ALG-SHELL-SUITES-01, ALG-PLANS-COMPARE-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/arbitrage.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: show the plan as open without the act
- [ ] T035 [US10] Build the application Prediction Markets with its screens Events, Rules, Sets, Resolved, over the records that exist, in `frontend/portal/src/apps/prediction-markets/` (new)
  - Key: ALG-SHELL-APP-20
  - Covers: AC-101, AC-111 to AC-113
  - Needs: ALG-SHELL-SUITES-01, ALG-MARKETS-EVENTS-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/prediction-markets.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: show the gap as profit
- [ ] T036 [US10] Build the application Event and Sports with its screens Schedule, Prices, Limits, over the records that exist, in `frontend/portal/src/apps/event-and-sports/` (new)
  - Key: ALG-SHELL-APP-21
  - Covers: AC-101, AC-114 to AC-116
  - Needs: ALG-SHELL-SUITES-01, ALG-MARKETS-PERSONAL-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/event-and-sports.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: suggest a larger stake
- [ ] T037 [US10] Build the application Hedging with its screens Exposure, Hedges, Effectiveness, Unhedged, over the records that exist, in `frontend/portal/src/apps/hedging/` (new)
  - Key: ALG-SHELL-APP-22
  - Covers: AC-101, AC-117 to AC-119
  - Needs: ALG-SHELL-SUITES-01, ALG-MARKETS-HEDGE-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/hedging.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: show its profit as proof that it works
- [ ] T038 [US10] Build the application Commerce with its screens Finds, Lots, Stock, Margin, over the records that exist, in `frontend/portal/src/apps/commerce/` (new)
  - Key: ALG-SHELL-APP-23
  - Covers: AC-101, AC-120 to AC-122
  - Needs: ALG-SHELL-SUITES-01, ALG-MARKETS-LOTS-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/commerce.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: show the planned margin

## Phase 14: User Story 11 - Discover: show chances and dangers (Priority: P2)

**Goal**: each application of the suite Discover answers its question in its first sentence. The older tasks moved pages and built the frame; the content is built here.

**Independent Test**: made-up records, the planted case, and the same on a phone.

- [ ] T039 [US11] Build the application Opportunities with its screens All, Compare, Pipeline, Rejected, over the records that exist, in `frontend/portal/src/apps/opportunities/` (new)
  - Key: ALG-SHELL-APP-24
  - Covers: AC-123 to AC-126
  - Needs: ALG-SHELL-SUITES-01, ALG-ALLOC-RESCORE-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/opportunities.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: compare them by return only
- [ ] T040 [US11] Build the application Risk with its screens Headroom, Stress, Concentration, Reverse test, over the records that exist, in `frontend/portal/src/apps/risk/` (new)
  - Key: ALG-SHELL-APP-25
  - Covers: AC-126 to AC-129
  - Needs: ALG-SHELL-SUITES-01, ALG-AUTH-BALANCES-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/risk.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: leave out what cannot be computed
- [ ] T041 [US11] Build the application Economic Intelligence with its screens Growth, Inflation, Rates, Calendar, over the records that exist, in `frontend/portal/src/apps/economic-intelligence/` (new)
  - Key: ALG-SHELL-APP-26
  - Covers: AC-126, AC-130 to AC-132
  - Needs: ALG-SHELL-SUITES-01, ALG-BELIEF-FORECAST-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/economic-intelligence.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: replace the old figure silently
- [ ] T042 [US11] Build the application Global Intelligence with its screens World view, Regions, Competing views, Surprises, over the records that exist, in `frontend/portal/src/apps/global-intelligence/` (new)
  - Key: ALG-SHELL-APP-27
  - Covers: AC-126, AC-133 to AC-135
  - Needs: ALG-SHELL-SUITES-01, ALG-REGION-EXCHANGE-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/global-intelligence.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: show the newer view only
- [ ] T043 [US11] Build the application Geographic Intelligence with its screens Map, Country, Exposure, Rules, over the records that exist, in `frontend/portal/src/apps/geographic-intelligence/` (new)
  - Key: ALG-SHELL-APP-28
  - Covers: AC-126, AC-136 to AC-138
  - Needs: ALG-SHELL-SUITES-01, ALG-MARKETS-EXPOSE-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/geographic-intelligence.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: color the country without the reason

## Phase 15: User Story 12 - Companies: run companies from one place (Priority: P2)

**Goal**: each application of the suite Companies answers its question in its first sentence. The older tasks moved pages and built the frame; the content is built here.

**Independent Test**: made-up records, the planted case, and the same on a phone.

- [ ] T044 [US12] Build the application Business Discovery with its screens Search, Screens, Queue, Seller, over the records that exist, in `frontend/portal/src/apps/business-discovery/` (new)
  - Key: ALG-SHELL-APP-29
  - Covers: AC-139 to AC-142
  - Needs: ALG-SHELL-SUITES-01, ALG-ACQUIRE-PARTIES-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/business-discovery.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: offer the draft with a warning
- [ ] T045 [US12] Build the application Acquisitions with its screens Pipeline, Valuation, Diligence, Financing, Closing, over the records that exist, in `frontend/portal/src/apps/acquisitions/` (new)
  - Key: ALG-SHELL-APP-30
  - Covers: AC-142 to AC-145
  - Needs: ALG-SHELL-SUITES-01, ALG-ACQUIRE-BRIEF-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/acquisitions.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: let the draft pass with a note
- [ ] T046 [US12] Build the application Business Operations with its screens Routines, Initiatives, Alarms, over the records that exist, in `frontend/portal/src/apps/business-operations/` (new)
  - Key: ALG-SHELL-APP-31
  - Covers: AC-142, AC-146 to AC-148
  - Needs: ALG-SHELL-SUITES-01, ALG-OPERATE-IMPROVE-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/business-operations.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: show it as running
- [ ] T047 [US12] Build the application Portfolio Companies with its screens List, Company home, Close, People, over the records that exist, in `frontend/portal/src/apps/portfolio-companies/` (new)
  - Key: ALG-SHELL-APP-32
  - Covers: AC-142, AC-149 to AC-151
  - Needs: ALG-SHELL-SUITES-01, ALG-OPERATE-GROUP-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/portfolio-companies.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: fill the gap with last month
- [ ] T048 [US12] Build the application Products with its screens Ideas, Tests, Live, Customers, over the records that exist, in `frontend/portal/src/apps/products/` (new)
  - Key: ALG-SHELL-APP-33
  - Covers: AC-142, AC-152 to AC-154
  - Needs: ALG-SHELL-SUITES-01, ALG-VENTURE-STOP-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/products.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: offer to extend the test
- [ ] T049 [US12] Build the application Intellectual Property with its screens Assets, Life, Licences, Filings, over the records that exist, in `frontend/portal/src/apps/intellectual-property/` (new)
  - Key: ALG-SHELL-APP-34
  - Covers: AC-142, AC-155 to AC-157
  - Needs: ALG-SHELL-SUITES-01, ALG-VENTURE-RIGHTS-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/intellectual-property.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: renew it without a question

## Phase 16: User Story 13 - Intelligence: show the thinking (Priority: P2)

**Goal**: each application of the suite Intelligence answers its question in its first sentence. The older tasks moved pages and built the frame; the content is built here.

**Independent Test**: made-up records, the planted case, and the same on a phone.

- [ ] T050 [US13] Build the application AI Intelligence with its screens Summary, Who said what, Calibration, Cost, over the records that exist, in `frontend/portal/src/apps/ai-intelligence/` (new)
  - Key: ALG-SHELL-APP-35
  - Covers: AC-158 to AC-161
  - Needs: ALG-SHELL-SUITES-01, ALG-TOURNEY-SCORE-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/ai-intelligence.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: show one average for all areas
- [ ] T051 [US13] Build the application Distributed Brains with its screens Map, Brain detail, Messages, Trust, over the records that exist, in `frontend/portal/src/apps/distributed-brains/` (new)
  - Key: ALG-SHELL-APP-36
  - Covers: AC-161 to AC-164
  - Needs: ALG-SHELL-SUITES-01, ALG-REGION-BRAINS-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/distributed-brains.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: draw it as active
- [ ] T052 [US13] Build the application Autonomous Agents with its screens Running, Agent detail, Families, Violations, over the records that exist, in `frontend/portal/src/apps/autonomous-agents/` (new)
  - Key: ALG-SHELL-APP-37
  - Covers: AC-161, AC-165 to AC-167
  - Needs: ALG-SHELL-SUITES-01, ALG-LEARN-CONTRACTS-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/autonomous-agents.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: list them by name
- [ ] T053 [US13] Build the application Model Management with its screens Registry, Compare, Routes, Packs, over the records that exist, in `frontend/portal/src/apps/model-management/` (new)
  - Key: ALG-SHELL-APP-38
  - Covers: AC-161, AC-168 to AC-170
  - Needs: ALG-SHELL-SUITES-01, ALG-EVOLVE-MODELS-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/model-management.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: show it as in order until the last day
- [ ] T054 [US13] Build the application Model Training with its screens Runs, Data sets, Accelerators, Gates, over the records that exist, in `frontend/portal/src/apps/model-training/` (new)
  - Key: ALG-SHELL-APP-39
  - Covers: AC-161, AC-171 to AC-173
  - Needs: ALG-SHELL-SUITES-01, ALG-EVOLVE-TRAIN-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/model-training.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: show the falling error on its own training data
- [ ] T055 [US13] Build the application Quantum Intelligence with its screens Problems, Verdicts, Access, Field, over the records that exist, in `frontend/portal/src/apps/quantum-intelligence/` (new)
  - Key: ALG-SHELL-APP-40
  - Covers: AC-161, AC-174 to AC-176
  - Needs: ALG-SHELL-SUITES-01, ALG-QUANTUM-METHODS-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/quantum-intelligence.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: say that results are promising
- [ ] T056 [US13] Build the application Quantum Experiments with its screens Circuits, Runs, Noise, Against classical, over the records that exist, in `frontend/portal/src/apps/quantum-experiments/` (new)
  - Key: ALG-SHELL-APP-41
  - Covers: AC-161, AC-177 to AC-179
  - Needs: ALG-SHELL-SUITES-01, ALG-QUANTUM-LABEL-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/quantum-experiments.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: drop the word simulation in the title
- [ ] T057 [US13] Build the application Research with its screens Questions, Registry, Findings, Null results, over the records that exist, in `frontend/portal/src/apps/research/` (new)
  - Key: ALG-SHELL-APP-42
  - Covers: AC-161, AC-180 to AC-182
  - Needs: ALG-SHELL-SUITES-01, ALG-LAB-REGISTER-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/research.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: put the three in a hidden list
- [ ] T058 [US13] Build the application Learning with its screens Lessons, Outcomes, Regrets, Changes, over the records that exist, in `frontend/portal/src/apps/learning/` (new)
  - Key: ALG-SHELL-APP-43
  - Covers: AC-161, AC-183 to AC-185
  - Needs: ALG-SHELL-SUITES-01, ALG-LEARN-MONTH-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/learning.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: show accepted lessons only
- [ ] T059 [US13] Build the application Simulation with its screens Worlds, Runs, Validation, over the records that exist, in `frontend/portal/src/apps/simulation/` (new)
  - Key: ALG-SHELL-APP-44
  - Covers: AC-161, AC-186 to AC-188
  - Needs: ALG-SHELL-SUITES-01, ALG-LAB-SIMULATE-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/simulation.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: show the result without the range
- [ ] T060 [US13] Build the application Digital Twins with its screens Twins, State, What if, Drift, over the records that exist, in `frontend/portal/src/apps/digital-twins/` (new)
  - Key: ALG-SHELL-APP-45
  - Covers: AC-161, AC-189 to AC-191
  - Needs: ALG-SHELL-SUITES-01, ALG-LAB-SIMULATE-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/digital-twins.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: answer without the drift

## Phase 17: User Story 14 - Knowledge: show facts and proof (Priority: P2)

**Goal**: each application of the suite Knowledge answers its question in its first sentence. The older tasks moved pages and built the frame; the content is built here.

**Independent Test**: made-up records, the planted case, and the same on a phone.

- [ ] T061 [US14] Build the application Data Sources with its screens Sources, Health, Rights, Value, over the records that exist, in `frontend/portal/src/apps/data-sources/` (new)
  - Key: ALG-SHELL-APP-46
  - Covers: AC-192 to AC-195
  - Needs: ALG-SHELL-SUITES-01, ALG-EVIDENCE-PROPOSE-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/data-sources.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: sort by name
- [ ] T062 [US14] Build the application Knowledge Graph with its screens Explore, Entity, Paths, Evidence, over the records that exist, in `frontend/portal/src/apps/knowledge-graph/` (new)
  - Key: ALG-SHELL-APP-47
  - Covers: AC-195 to AC-198
  - Needs: ALG-SHELL-SUITES-01, ALG-MEMORY-RELATIONS-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/knowledge-graph.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: draw the expired link like the others
- [ ] T063 [US14] Build the application Evidence and Decisions with its screens Decision, Evidence, Replay, Dissent, over the records that exist, in `frontend/portal/src/apps/evidence-and-decisions/` (new)
  - Key: ALG-SHELL-APP-48
  - Covers: AC-195, AC-199 to AC-201
  - Needs: ALG-SHELL-SUITES-01, ALG-MEMORY-LINEAGE-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/evidence-and-decisions.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: replay it with today's facts

## Phase 18: User Story 15 - Technology: show the machine itself (Priority: P2)

**Goal**: each application of the suite Technology answers its question in its first sentence. The older tasks moved pages and built the frame; the content is built here.

**Independent Test**: made-up records, the planted case, and the same on a phone.

- [ ] T064 [US15] Build the application Infrastructure with its screens Regions, Services, Network, Changes, over the records that exist, in `frontend/portal/src/apps/infrastructure/` (new)
  - Key: ALG-SHELL-APP-49
  - Covers: AC-202 to AC-205
  - Needs: ALG-SHELL-SUITES-01, ALG-PLATFORM-DRIFT-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/infrastructure.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: show the reviewed setting as live
- [ ] T065 [US15] Build the application Technology Operations with its screens Incidents, Runbooks, Releases, Debt, over the records that exist, in `frontend/portal/src/apps/technology-operations/` (new)
  - Key: ALG-SHELL-APP-50
  - Covers: AC-205 to AC-208
  - Needs: ALG-SHELL-SUITES-01, ALG-EVOLVE-GATES-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/technology-operations.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: list releases without their effects
- [ ] T066 [US15] Build the application System Health with its screens Objectives, Budgets, Dependencies, over the records that exist, in `frontend/portal/src/apps/system-health/` (new)
  - Key: ALG-SHELL-APP-51
  - Covers: AC-205, AC-209 to AC-211
  - Needs: ALG-SHELL-SUITES-01, ALG-PLATFORM-SILENCE-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/system-health.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: count silence as healthy
- [ ] T067 [US15] Build the application Resource Consumption with its screens Compute, Tokens, Accelerators, Storage, over the records that exist, in `frontend/portal/src/apps/resource-consumption/` (new)
  - Key: ALG-SHELL-APP-52
  - Covers: AC-205, AC-212 to AC-214
  - Needs: ALG-SHELL-SUITES-01, ALG-AUTH-BUDGET-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/resource-consumption.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: show the total only
- [ ] T068 [US15] Build the application Cost Management with its screens Month, By capability, Worth it?, Ceilings, over the records that exist, in `frontend/portal/src/apps/cost-management/` (new)
  - Key: ALG-SHELL-APP-53
  - Covers: AC-205, AC-215 to AC-217
  - Needs: ALG-SHELL-SUITES-01, ALG-ALLOC-WORTH-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/cost-management.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: count hoped-for value

## Phase 19: User Story 16 - Control: keep control (Priority: P2)

**Goal**: each application of the suite Control answers its question in its first sentence. The older tasks moved pages and built the frame; the content is built here.

**Independent Test**: made-up records, the planted case, and the same on a phone.

- [ ] T069 [US16] Build the application Security with its screens Findings, Identities, Devices, Sessions, over the records that exist, in `frontend/portal/src/apps/security/` (new)
  - Key: ALG-SHELL-APP-54
  - Covers: AC-218 to AC-221
  - Needs: ALG-SHELL-MONEY-01, ALG-ASSURE-CONTROLS-01
  - Risk: High
  - Proof: `npx playwright test tests/apps/security.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: print the secret detail in the finding
- [ ] T070 [US16] Build the application Approvals with its screens Waiting, Detail, History, over the records that exist, in `frontend/portal/src/apps/approvals/` (new)
  - Key: ALG-SHELL-APP-55
  - Covers: AC-221 to AC-224
  - Needs: ALG-SHELL-MONEY-01, ALG-AUTH-CONSOLE-01
  - Risk: High
  - Proof: `npx playwright test tests/apps/approvals.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: approve the version first shown
- [ ] T071 [US16] Build the application Audit History with its screens Timeline, Record, Integrity, over the records that exist, in `frontend/portal/src/apps/audit-history/` (new)
  - Key: ALG-SHELL-APP-56
  - Covers: AC-221, AC-225 to AC-227
  - Needs: ALG-SHELL-MONEY-01, ALG-ASSURE-SEAL-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/audit-history.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: show the record as complete
- [ ] T072 [US16] Build the application Administration with its screens People, Roles, Regions, Activations, over the records that exist, in `frontend/portal/src/apps/administration/` (new)
  - Key: ALG-SHELL-APP-57
  - Covers: AC-221, AC-228 to AC-230
  - Needs: ALG-SHELL-MONEY-01, ALG-AUTH-CHANGE-01
  - Risk: High
  - Proof: `npx playwright test tests/apps/administration.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: grant both with a warning
- [ ] T073 [US16] Build the application Settings with its screens Display, Notices, Devices, Voice, Privacy, over the records that exist, in `frontend/portal/src/apps/settings/` (new)
  - Key: ALG-SHELL-APP-58
  - Covers: AC-221, AC-231 to AC-233
  - Needs: ALG-SHELL-MONEY-01, ALG-MOBILE-LOST-01
  - Risk: Standard
  - Proof: `npx playwright test tests/apps/settings.spec.ts`; made-up records, no records, late records, one refused right, phone and desk, keyboard only
  - Break: silence everything

## Phase 20: User Story 17 - Prove this feature against the blueprint's own lists (Priority: P2)

**Goal**: failures are survived, forms and records keep their rules, and worked examples come out the same.

**Independent Test**: each entry of the lists once, with made-up data.

- [ ] T074 [US17] Test the interfaces `IF-79`, `IF-90`, `IF-91` and the record kinds `DE-96`, `DE-97`, `DE-98` against Appendices B and C, in `backend/crates/tests/qip-acceptance/tests/forms_shell.rs` (new)
  - Key: ALG-SHELL-FORMS-01
  - Covers: AC-234, AC-235
  - Needs: T002, T007, T008
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test forms_shell`; each message right, wrong, old and twice; each record kind written, changed and ended
  - Break: let a changed record overwrite the one before it
- [ ] T075 [US17] Run the figures of `WE-44`, `WE-45` through the finished parts, in `backend/crates/tests/qip-acceptance/tests/examples_shell.rs` (new)
  - Key: ALG-SHELL-EXAMPLES-01
  - Covers: AC-236
  - Needs: ALG-SHELL-PANEL-01
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test examples_shell`; every figure, every refusal and every waiting time of the example, on made-up data
  - Break: round a difference away

## Dependencies & Execution Order

- T001 and T004 start alone. T002 and T003 need T001. T005 needs T003 and T004, then T006, then T008. T007 needs T003 and T004.
- The stories added by the full reading of the blueprint come after the tasks they name in *Needs*.

## Parallel Example

```text
At the start:  T001, T004
Later:         T002 beside T003; T007 beside T006
```

## Implementation Strategy

**First useful result**: T001, T003, T004 and T005: a working place for money and decisions.
**Then** T002, T006, T007 and T008.
