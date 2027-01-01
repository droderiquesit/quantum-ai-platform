# Tasks: Markets, Hedging and Goods

**Input**: Design documents from `specs/024-markets-and-hedging/`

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

## Phase 3: User Story 1 - Give every market a record (Priority: P1) 🎯 MVP

**Goal**: each market shows its rules and its state.

**Independent Test**: register one market of each class with one fact missing.

- [ ] T001 [US1] Keep one record for each market with missing facts and state in `backend/crates/libs/qip-financial/src/catalogue.rs`
  - Key: ALG-MARKETS-RECORDS-01
  - Covers: AC-001, AC-002, AC-003
  - Fields: data-model.md `Market record.state`, `Market record.legal_state`, `Market record.result_source`
  - Needs: ALG-EXECUTE-LAW-01
  - Risk: Standard
  - Proof: `cargo test -p qip-financial`; one market of each class with one fact missing
  - Break: use a default fee

## Phase 4: User Story 2 - Read the rules of an event first (Priority: P1)

**Goal**: event contracts are judged by their text.

**Independent Test**: settle 50 past contracts from their text.

- [ ] T002 [P] [US2] Refuse unclear text, count one event once and keep to operators' rules in `backend/crates/services/qip-prediction/src/resolution.rs`
  - Key: ALG-MARKETS-EVENTS-01
  - Covers: AC-004, AC-005, AC-006, AC-009
  - Needs: T001
  - Risk: Standard
  - Proof: `cargo test -p qip-prediction`; 50 settled contracts, planted unclear ones, a complete set with a tie rule
  - Break: value by price alone
- [ ] T003 [US2] Let anyone lower a personal limit, only the person raise it after a wait, and never enlarge after a loss, in `backend/crates/services/qip-prediction/src/access.rs`
  - Key: ALG-MARKETS-PERSONAL-01
  - Covers: AC-007, AC-008
  - Fields: data-model.md `Personal limit.waiting_time`, `Personal limit.set_by`
  - Needs: T002, ALG-AUTH-LIMITS-01
  - Risk: High
  - Proof: `cargo test -p qip-prediction`; a raise by software, a raise before the wait, a losing run
  - Break: shorten the wait for a small raise

- [ ] T004 [US2] Compare prices of sites, prove a method on paper bets against the closing price, count tax and write bet cards, in `backend/crates/services/qip-prediction/src/bet_card.rs` (new)
  - Key: ALG-MARKETS-BETS-01
  - Covers: AC-021, AC-022, AC-023, AC-024, AC-025
  - Fields: data-model.md `Bet card.amount`, `Bet card.ends_at`, `Bet card.placed`, `Bet card.worst_price`
  - Needs: T002, T003
  - Risk: High
  - Proof: `cargo test -p qip-prediction bet_card`; the worked bet to the cent, 499 and 500 paper bets, a bet recorded after its result, an ended card; a scan that finds no sign-in to a betting site; two places with different answers and one without
  - Break: judge a method by wins alone

## Phase 5: User Story 3 - Protect the whole enterprise (Priority: P1)

**Goal**: the enterprise sees one risk once.

**Independent Test**: plant one currency risk in three places.

- [ ] T005 [P] [US3] Add up exposures of positions, companies, debts and costs in `backend/crates/services/qip-portfolio-engine/src/exposure.rs` (new)
  - Key: ALG-MARKETS-EXPOSE-01
  - Covers: AC-010
  - Fields: data-model.md `Exposure.risk`, `Exposure.place`
  - Needs: none
  - Risk: Standard
  - Proof: `cargo test -p qip-portfolio-engine`; one risk in three places, a missing book
  - Break: add amounts of different currencies
- [ ] T006 [US3] Compare six ways to protect with cost, stress and basis, review effectiveness and refuse harmful hedges, in `backend/crates/libs/qip-risk/src/hedge_search.rs`
  - Key: ALG-MARKETS-HEDGE-01
  - Covers: AC-011, AC-012, AC-013
  - Fields: data-model.md `Hedge.stress`, `Hedge.basis_risk`, `Hedge.effectiveness`
  - Needs: T005, ALG-AUTH-LIMITS-01
  - Risk: High
  - Proof: `cargo test -p qip-risk`; the example of §60.5 by hand, a hedge that fails its review, one that breaks a limit; existing hedge tests pass unchanged
  - Break: leave out doing nothing

## Phase 6: User Story 4 - Buy and sell goods without fooling yourself (Priority: P2)

**Goal**: goods are valued honestly.

**Independent Test**: value 200 units with returns and slow sales.

- [ ] T007 [P] [US4] Value goods at landed cost over outcomes and days, refuse doubtful rights and start with a test lot, in `backend/crates/libs/qip-financial/src/commerce_resale.rs`
  - Key: ALG-MARKETS-LOTS-01
  - Covers: AC-014, AC-015, AC-016, AC-020
  - Fields: data-model.md `Commerce lot.outcomes`, `Commerce lot.days`, `Commerce lot.write_down_on`, `Commerce lot.resale_right`
  - Needs: T001
  - Risk: Standard
  - Proof: `cargo test -p qip-financial`; the example of §60.6 by hand, a recalled product, slow sales; a fake and a variant
  - Break: value all units at the best price

## Phase 7: User Story 5 - Create only what may be offered (Priority: P3)

**Goal**: new contracts wait for the law.

**Independent Test**: design one contract and ask what it needs.

- [ ] T008 [US5] Check new contracts for result rules, hostile traders and licences, and refuse an offer, with journeys in `backend/crates/tests/qip-acceptance/tests/market_journeys.rs` (new) and the code in `backend/crates/services/qip-execution-engine/src/market_creation.rs`
  - Key: ALG-MARKETS-DESIGN-01
  - Covers: AC-017, AC-018, AC-019
  - Needs: T002, T006, T007
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test market_journeys`; a design that can be cornered, one without a legal answer; simulated venue only; one life cycle for each class, one class without a tax treatment
  - Break: allow an offer after a good simulation

## Phase 8: Polish & Cross-Cutting Concerns

None. Each task documents its own behavior.

## Phase 9: User Story 6 - Keep the working rules of earlier designs (Priority: P2)

**Goal**: no useful old rule is lost.

**Independent Test**: one made-up case for each rule.

- [ ] T009 [US6] Enforce 12 working rules, each with its own made-up case, in `backend/crates/libs/qip-financial/src/working_rules_1.rs` (new)
  - Key: ALG-MARKETS-KEPT-01
  - Covers: AC-026
  - Needs: T001
  - Risk: High
  - Proof: `cargo test -p qip-financial working_rules_1`; rules `RR-M23`, `RR-M24`, `RR-M25`, `RR-M26`, `RR-M27`, `RR-M37`, `RR-M38`, `RR-M40`, `RR-M49`, `RR-M52`, `RR-M53`, `RR-M61`, each broken once and kept once
  - Break: skip one rule and answer as if it had been checked
- [ ] T010 [US6] Enforce 11 working rules, each with its own made-up case, in `backend/crates/services/qip-risk-engine/src/working_rules_2.rs` (new)
  - Key: ALG-MARKETS-KEPT-02
  - Covers: AC-027
  - Needs: T009
  - Risk: High
  - Proof: `cargo test -p qip-risk-engine working_rules_2`; rules `RR-R10`, `RR-R13`, `RR-R14`, `RR-R15`, `RR-R16`, `RR-R23`, `RR-R24`, `RR-R25`, `RR-R26`, `RR-R27`, `RR-R28`, each broken once and kept once
  - Break: skip one rule and answer as if it had been checked
- [ ] T011 [US6] Enforce 10 working rules, each with its own made-up case, in `backend/crates/services/qip-risk-engine/src/working_rules_3.rs` (new)
  - Key: ALG-MARKETS-KEPT-03
  - Covers: AC-028, AC-029
  - Needs: T010
  - Risk: High
  - Proof: `cargo test -p qip-risk-engine working_rules_3`; rules `RR-R30`, `RR-R39`, `RR-R40`, `RR-R45`, `RR-R46`, `RR-R52`, `RR-R53`, `RR-R54`, `RR-R58`, `RR-R59`, each broken once and kept once
  - Break: skip one rule and answer as if it had been checked

## Phase 10: User Story 7 - Close what a full reading found missing (Priority: P2)

**Goal**: parts of the blueprint that no story above covers.

**Independent Test**: the made-up case named in each condition.

- [ ] T012 [US7] Describe every position by the same eleven answers and the same five outputs, in `backend/crates/libs/qip-financial/src/eleven_answers.rs` (new)
  - Key: ALG-MARKETS-ALIKE-01
  - Covers: AC-030 to AC-032
  - Needs: ALG-MARKETS-RECORDS-01
  - Risk: Standard
  - Proof: `cargo test -p qip-financial eleven_answers`; each condition with its made-up case, once kept and once broken
  - Break: leave a gap without naming it
- [ ] T013 [US7] Test each of the five sources of a betting advantage by its own rule on paper, in `backend/crates/libs/qip-financial/src/betting_edges.rs` (new)
  - Key: ALG-MARKETS-FIVEEDGES-01
  - Covers: AC-033 to AC-037
  - Needs: ALG-MARKETS-BETS-01
  - Risk: Standard
  - Proof: `cargo test -p qip-financial betting_edges`; each condition with its made-up case, once kept and once broken
  - Break: compare prices before the margin is taken off
- [ ] T014 [US7] Give protection against rare losses its own budget and reproduce the currency example, in `backend/crates/libs/qip-financial/src/rare_losses.rs` (new)
  - Key: ALG-MARKETS-RARELOSS-01
  - Covers: AC-038 to AC-041
  - Needs: ALG-MARKETS-HEDGE-01
  - Risk: Standard
  - Proof: `cargo test -p qip-financial rare_losses`; each condition with its made-up case, once kept and once broken
  - Break: end the protection after one quiet month

## Phase 11: User Story 8 - Bring its brains to life (Priority: P2)

**Goal**: each brain answers from its own inputs, keeps its own memory, is judged from outside and fails as written.

**Independent Test**: made-up inputs, a planted case and a switched-off brain.

- [ ] T015 [US8] Build the Market brain, whose purpose is written as "Explain prices, regimes, liquidity and participant behavior", with the inputs "Prices, volumes, positioning", the outputs "Regime, fair-value ranges, anomalies" and a memory of its own: "Regime library", in `backend/crates/services/qip-mesh/src/brains/market.rs` (new)
  - Key: ALG-MARKETS-BRAIN-05
  - Covers: AC-042 to AC-045
  - Needs: ALG-REGION-BRAINS-01, ALG-MARKETS-RECORDS-01
  - Risk: Standard
  - Proof: `cargo test -p qip-mesh brains::market`; the planted case, an input removed, the brain switched off, a case from its memory found again; measure: regime and volatility forecasts; fastest path `EP-3`; first methods to try: State-space models, change-point detection, transformers on series
  - Break: use the whole series to name the regime of an early day
- [ ] T016 [US8] Build the Hedging brain, whose purpose is written as "Find the cheapest protection against unwanted exposure", with the inputs "Net exposures, hedge instruments, costs", the outputs "Hedge proposals, hedge ratios, unhedgeable list" and a memory of its own: "Hedge effectiveness", in `backend/crates/services/qip-mesh/src/brains/hedging.rs` (new)
  - Key: ALG-MARKETS-BRAIN-19
  - Covers: AC-045 to AC-048
  - Needs: ALG-REGION-BRAINS-01, ALG-MARKETS-HEDGE-01
  - Risk: High
  - Proof: `cargo test -p qip-mesh brains::hedging`; the planted case, an input removed, the brain switched off, a case from its memory found again; measure: exposure removed per dollar, basis loss; fastest path `EP-2`; first methods to try: Regression and scenario hedges, tail optimization
  - Break: always propose a hedge
- [ ] T017 [US8] Build the Prediction brain, whose purpose is written as "Price events that resolve yes or no", with the inputs "Event contracts, polls, models, rules text", the outputs "Probabilities, resolution risks" and a memory of its own: "Resolved questions", in `backend/crates/services/qip-mesh/src/brains/prediction.rs` (new)
  - Key: ALG-MARKETS-BRAIN-20
  - Covers: AC-045, AC-049 to AC-051
  - Needs: ALG-REGION-BRAINS-01, ALG-MARKETS-EVENTS-01
  - Risk: Standard
  - Proof: `cargo test -p qip-mesh brains::prediction`; the planted case, an input removed, the brain switched off, a case from its memory found again; measure: brier score against the market; fastest path `EP-3`; first methods to try: Calibrated ensembles, market combination
  - Break: price the headline
- [ ] T018 [US8] Build the Event and Sports Markets brain, whose purpose is written as "Handle sports, entertainment and regulated wagering markets where lawful", with the inputs "Schedules, injuries, odds, rule books", the outputs "Probabilities, limits by person and place" and a memory of its own: "Resolved events, rule disputes", in `backend/crates/services/qip-mesh/src/brains/event_and_sports_markets.rs` (new)
  - Key: ALG-MARKETS-BRAIN-43
  - Covers: AC-045, AC-052 to AC-054
  - Needs: ALG-REGION-BRAINS-01, ALG-MARKETS-BETS-01
  - Risk: High
  - Proof: `cargo test -p qip-mesh brains::event_and_sports_markets`; the planted case, an input removed, the brain switched off, a case from its memory found again; measure: calibration, closing-price comparison; fastest path `EP-3`; first methods to try: Rating models, simulation of contests
  - Break: keep the forecast for the old date
- [ ] T019 [US8] Build the Digital Asset brain, whose purpose is written as "Understand chains, tokens, exchanges and custody", with the inputs "Chain data, exchange data, code audits", the outputs "Token risk, flows, custody status" and a memory of its own: "Failures and exploits", in `backend/crates/services/qip-mesh/src/brains/digital_asset.rs` (new)
  - Key: ALG-MARKETS-BRAIN-44
  - Covers: AC-045, AC-055 to AC-057
  - Needs: ALG-REGION-BRAINS-01, ALG-MARKETS-RECORDS-01
  - Risk: High
  - Proof: `cargo test -p qip-mesh brains::digital_asset`; the planted case, an input removed, the brain switched off, a case from its memory found again; measure: losses avoided, flow forecasts; fastest path `EP-3`; first methods to try: Graph analysis, contract checks
  - Break: value the coins at the last price
- [ ] T020 [US8] Build the Physical Commerce brain, whose purpose is written as "Buy and resell goods, and manage stock", with the inputs "Listings, fees, freight, returns", the outputs "Buy lists, landed margin, restock plans" and a memory of its own: "Sell-through by item", in `backend/crates/services/qip-mesh/src/brains/physical_commerce.rs` (new)
  - Key: ALG-MARKETS-BRAIN-45
  - Covers: AC-045, AC-058 to AC-060
  - Needs: ALG-REGION-BRAINS-01, ALG-MARKETS-LOTS-01
  - Risk: Standard
  - Proof: `cargo test -p qip-mesh brains::physical_commerce`; the planted case, an input removed, the brain switched off, a case from its memory found again; measure: realized landed margin; fastest path `EP-4`; first methods to try: Demand forecasts, landed-cost model
  - Break: compare the price with the best sale seen

## Phase 12: User Story 9 - Trade digital assets on paper from data to custody (Priority: P2)

**Goal**: from prices and chain data to a practice trade, a transfer and safe keeping, all with made-up coins.

**Independent Test**: a made-up exchange and a made-up chain that fail on command.

- [ ] T021 [US9] Read coin prices and order books that never close, in `backend/crates/services/qip-market-ingestion/src/connectors/digital.rs` (new)
  - Key: ALG-MARKETS-CRYPTO-01
  - Covers: AC-061, AC-062
  - Needs: ALG-EVIDENCE-CONVERT-01
  - Risk: High
  - Proof: `cargo test -p qip-market-ingestion digital`; made-up exchange, chain and coins only; each condition once kept and once broken
  - Break: set every dollar coin to exactly one dollar
- [ ] T022 [US9] Read a chain and wait until a payment is final, in `backend/crates/services/qip-chain/src/reader.rs` (new)
  - Key: ALG-MARKETS-CRYPTO-02
  - Covers: AC-063, AC-064
  - Needs: ALG-EVIDENCE-CONVERT-01
  - Risk: High
  - Proof: `cargo test -p qip-chain reader`; made-up exchange, chain and coins only; each condition once kept and once broken
  - Break: count a payment after its first block
- [ ] T023 [US9] Write a risk sheet for every token, in `backend/crates/services/qip-chain/src/token_risk.rs` (new)
  - Key: ALG-MARKETS-CRYPTO-03
  - Covers: AC-065 to AC-067
  - Needs: ALG-MARKETS-CRYPTO-02
  - Risk: High
  - Proof: `cargo test -p qip-chain token_risk`; made-up exchange, chain and coins only; each condition once kept and once broken
  - Break: take the name of a known coin as proof
- [ ] T024 [US9] Practice trades with the published rules of Coinbase and Kraken, in `backend/crates/services/qip-brokers/src/venues/digital.rs` (new)
  - Key: ALG-MARKETS-CRYPTO-04
  - Covers: AC-068, AC-069
  - Needs: ALG-MARKETS-CRYPTO-01, ALG-INVEST-PAPER-01, ALG-EXECUTE-SUITE-01
  - Risk: High
  - Proof: `cargo test -p qip-brokers digital`; made-up exchange, chain and coins only; each condition once kept and once broken
  - Break: fill every paper order at the last price without a fee
- [ ] T025 [US9] Rehearse a transfer that cannot be undone, in `backend/crates/services/qip-effects/src/adapters/digital.rs` (new)
  - Key: ALG-MARKETS-CRYPTO-05
  - Covers: AC-070 to AC-072
  - Needs: ALG-EFFECT-GATE-01, ALG-EFFECT-RECON-01, ALG-MARKETS-CRYPTO-02
  - Risk: High
  - Proof: `cargo test -p qip-effects digital`; made-up exchange, chain and coins only; each condition once kept and once broken
  - Break: send the full amount again after a lost answer
- [ ] T026 [US9] Show every coin by place, keeper, chain and state, in `backend/crates/services/qip-chain/src/custody.rs` (new)
  - Key: ALG-MARKETS-CRYPTO-06
  - Covers: AC-073, AC-074
  - Needs: ALG-LEDGER-WALLET-01, ALG-MARKETS-CRYPTO-02
  - Risk: High
  - Proof: `cargo test -p qip-chain custody`; made-up exchange, chain and coins only; each condition once kept and once broken
  - Break: show the sum without the places
- [ ] T027 [US9] Test the ways coins can earn, after every cost, in `backend/crates/services/qip-lifecycle/src/digital.rs` (new)
  - Key: ALG-MARKETS-CRYPTO-07
  - Covers: AC-075, AC-076
  - Needs: ALG-INVEST-COUNT-01, ALG-INVEST-HONEST-01, ALG-MARKETS-CRYPTO-03
  - Risk: High
  - Proof: `cargo test -p qip-lifecycle digital`; made-up exchange, chain and coins only; each condition once kept and once broken
  - Break: show the reward without the fall of the coin
- [ ] T028 [US9] Keep books and tax lots for coins, in `backend/crates/services/qip-money-engine/src/digital_lots.rs` (new)
  - Key: ALG-MARKETS-CRYPTO-08
  - Covers: AC-077, AC-078
  - Needs: ALG-LEDGER-BOOKS-01
  - Risk: High
  - Proof: `cargo test -p qip-money-engine digital_lots`; made-up exchange, chain and coins only; each condition once kept and once broken
  - Break: book the move as a sale
- [ ] T029 [US9] Live through a bad day for coins, in `backend/crates/tests/qip-acceptance/tests/digital_day.rs` (new)
  - Key: ALG-MARKETS-CRYPTO-09
  - Covers: AC-079, AC-080
  - Needs: ALG-MARKETS-CRYPTO-03, ALG-MARKETS-CRYPTO-04, ALG-MARKETS-CRYPTO-05, ALG-MARKETS-CRYPTO-06, ALG-MARKETS-CRYPTO-08
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test digital_day`; made-up exchange, chain and coins only; each condition once kept and once broken
  - Break: add the locked coins back at their old price
- [ ] T030 [US9] Study pools and bridges without using them, in `backend/crates/services/qip-chain/src/pools.rs` (new)
  - Key: ALG-MARKETS-CRYPTO-10
  - Covers: AC-081, AC-082
  - Needs: ALG-MARKETS-CRYPTO-02, ALG-MARKETS-CRYPTO-03
  - Risk: High
  - Proof: `cargo test -p qip-chain pools`; made-up exchange, chain and coins only; each condition once kept and once broken
  - Break: assume the price shown before the swap

## Phase 13: User Story 10 - Take every class of market through its whole life (Priority: P2)

**Goal**: each class of §60.2 is entered, valued, stressed, settled, taxed and closed once.

**Independent Test**: one made-up instrument of each class from entry to tax.

- [ ] T031 [US10] Carry one made-up instrument of the class Public equities from entry to tax, as its share of AC-019, and refuse what the class does not allow, in `backend/crates/tests/qip-acceptance/tests/life_public_equities.rs` (new)
  - Key: ALG-MARKETS-CLASS-01
  - Covers: AC-083 to AC-085
  - Needs: ALG-MARKETS-RECORDS-01, ALG-INVEST-PAPER-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test life_public_equities`; the whole life, the special case, no answer on the law
  - Break: keep the old number of shares after the split
- [ ] T032 [US10] Carry one made-up instrument of the class ETFs and funds from entry to tax, as its share of AC-019, and refuse what the class does not allow, in `backend/crates/tests/qip-acceptance/tests/life_etfs_and_funds.rs` (new)
  - Key: ALG-MARKETS-CLASS-02
  - Covers: AC-085 to AC-087
  - Needs: ALG-MARKETS-RECORDS-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test life_etfs_and_funds`; the whole life, the special case, no answer on the law
  - Break: value the fund at its market price only
- [ ] T033 [US10] Carry one made-up instrument of the class Bonds from entry to tax, as its share of AC-019, and refuse what the class does not allow, in `backend/crates/tests/qip-acceptance/tests/life_bonds.rs` (new)
  - Key: ALG-MARKETS-CLASS-03
  - Covers: AC-085, AC-088, AC-089
  - Needs: ALG-MARKETS-RECORDS-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test life_bonds`; the whole life, the special case, no answer on the law
  - Break: forget the interest between two payments
- [ ] T034 [US10] Carry one made-up instrument of the class Options from entry to tax, as its share of AC-019, and refuse what the class does not allow, in `backend/crates/tests/qip-acceptance/tests/life_options.rs` (new)
  - Key: ALG-MARKETS-CLASS-04
  - Covers: AC-085, AC-090, AC-091
  - Needs: ALG-MARKETS-RECORDS-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test life_options`; the whole life, the special case, no answer on the law
  - Break: treat it as a small share position
- [ ] T035 [US10] Carry one made-up instrument of the class Futures from entry to tax, as its share of AC-019, and refuse what the class does not allow, in `backend/crates/tests/qip-acceptance/tests/life_futures.rs` (new)
  - Key: ALG-MARKETS-CLASS-05
  - Covers: AC-085, AC-092, AC-093
  - Needs: ALG-MARKETS-RECORDS-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test life_futures`; the whole life, the special case, no answer on the law
  - Break: look at the result only at the end
- [ ] T036 [US10] Carry one made-up instrument of the class Foreign exchange from entry to tax, as its share of AC-019, and refuse what the class does not allow, in `backend/crates/tests/qip-acceptance/tests/life_foreign_exchange.rs` (new)
  - Key: ALG-MARKETS-CLASS-06
  - Covers: AC-085, AC-094, AC-095
  - Needs: ALG-MARKETS-RECORDS-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test life_foreign_exchange`; the whole life, the special case, no answer on the law
  - Break: test only the moves of calm years
- [ ] T037 [US10] Carry one made-up instrument of the class Commodities from entry to tax, as its share of AC-019, and refuse what the class does not allow, in `backend/crates/tests/qip-acceptance/tests/life_commodities.rs` (new)
  - Key: ALG-MARKETS-CLASS-07
  - Covers: AC-085, AC-096, AC-097
  - Needs: ALG-MARKETS-RECORDS-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test life_commodities`; the whole life, the special case, no answer on the law
  - Break: show the change of the near price as our result
- [ ] T038 [US10] Carry one made-up instrument of the class Digital assets from entry to tax, as its share of AC-019, and refuse what the class does not allow, in `backend/crates/tests/qip-acceptance/tests/life_digital_assets.rs` (new)
  - Key: ALG-MARKETS-CLASS-08
  - Covers: AC-085, AC-098, AC-099
  - Needs: ALG-MARKETS-RECORDS-01, ALG-MARKETS-CRYPTO-08, ALG-MARKETS-CRYPTO-05
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test life_digital_assets`; the whole life, the special case, no answer on the law
  - Break: count coins on the way as available
- [ ] T039 [US10] Carry one made-up instrument of the class Prediction markets from entry to tax, as its share of AC-019, and refuse what the class does not allow, in `backend/crates/tests/qip-acceptance/tests/life_prediction_markets.rs` (new)
  - Key: ALG-MARKETS-CLASS-09
  - Covers: AC-085, AC-100, AC-101
  - Needs: ALG-MARKETS-RECORDS-01, ALG-MARKETS-EVENTS-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test life_prediction_markets`; the whole life, the special case, no answer on the law
  - Break: assume that one answer always wins
- [ ] T040 [US10] Carry one made-up instrument of the class Sports and regulated gambling from entry to tax, as its share of AC-019, and refuse what the class does not allow, in `backend/crates/tests/qip-acceptance/tests/life_sports_and_regulated_gambling.rs` (new)
  - Key: ALG-MARKETS-CLASS-10
  - Covers: AC-085, AC-102, AC-103
  - Needs: ALG-MARKETS-RECORDS-01, ALG-MARKETS-BETS-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test life_sports_and_regulated_gambling`; the whole life, the special case, no answer on the law
  - Break: count the tax on the net result
- [ ] T041 [US10] Carry one made-up instrument of the class Private companies from entry to tax, as its share of AC-019, and refuse what the class does not allow, in `backend/crates/tests/qip-acceptance/tests/life_private_companies.rs` (new)
  - Key: ALG-MARKETS-CLASS-11
  - Covers: AC-085, AC-104, AC-105
  - Needs: ALG-MARKETS-RECORDS-01, ALG-ACQUIRE-STRUCTURE-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test life_private_companies`; the whole life, the special case, no answer on the law
  - Break: show profit before debt as our income
- [ ] T042 [US10] Carry one made-up instrument of the class Venture capital from entry to tax, as its share of AC-019, and refuse what the class does not allow, in `backend/crates/tests/qip-acceptance/tests/life_venture_capital.rs` (new)
  - Key: ALG-MARKETS-CLASS-12
  - Covers: AC-085, AC-106, AC-107
  - Needs: ALG-MARKETS-RECORDS-01, ALG-VENTURE-TRANCHE-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test life_venture_capital`; the whole life, the special case, no answer on the law
  - Break: plan with the average result of the winners
- [ ] T043 [US10] Carry one made-up instrument of the class Funds and alternatives from entry to tax, as its share of AC-019, and refuse what the class does not allow, in `backend/crates/tests/qip-acceptance/tests/life_funds_and_alternatives.rs` (new)
  - Key: ALG-MARKETS-CLASS-13
  - Covers: AC-085, AC-108, AC-109
  - Needs: ALG-MARKETS-RECORDS-01, ALG-INVEST-FUNDS-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test life_funds_and_alternatives`; the whole life, the special case, no answer on the law
  - Break: count promised money as free
- [ ] T044 [US10] Carry one made-up instrument of the class Real estate from entry to tax, as its share of AC-019, and refuse what the class does not allow, in `backend/crates/tests/qip-acceptance/tests/life_real_estate.rs` (new)
  - Key: ALG-MARKETS-CLASS-14
  - Covers: AC-085, AC-110, AC-111
  - Needs: ALG-MARKETS-RECORDS-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test life_real_estate`; the whole life, the special case, no answer on the law
  - Break: use the asking rent for twelve months
- [ ] T045 [US10] Carry one made-up instrument of the class Commercial lending from entry to tax, as its share of AC-019, and refuse what the class does not allow, in `backend/crates/tests/qip-acceptance/tests/life_commercial_lending.rs` (new)
  - Key: ALG-MARKETS-CLASS-15
  - Covers: AC-085, AC-112, AC-113
  - Needs: ALG-MARKETS-RECORDS-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test life_commercial_lending`; the whole life, the special case, no answer on the law
  - Break: keep the full value until the loan is written off
- [ ] T046 [US10] Refuse a request for a licensed service and turn it into a question for counsel, in `backend/crates/tests/qip-acceptance/tests/life_capital_markets_services.rs` (new)
  - Key: ALG-MARKETS-CLASS-16
  - Covers: AC-085, AC-114
  - Needs: ALG-MARKETS-RECORDS-01, ALG-EXECUTE-LAW-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test life_capital_markets_services`; the whole life, the special case, no answer on the law
  - Break: let it pass as advice
- [ ] T047 [US10] Carry one made-up instrument of the class Market making from entry to tax, as its share of AC-019, and refuse what the class does not allow, in `backend/crates/tests/qip-acceptance/tests/life_market_making.rs` (new)
  - Key: ALG-MARKETS-CLASS-17
  - Covers: AC-085, AC-115, AC-116
  - Needs: ALG-MARKETS-RECORDS-01, ALG-REFLEX-QUOTE-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test life_market_making`; the whole life, the special case, no answer on the law
  - Break: count rebates as profit while prices move against us
- [ ] T048 [US10] Carry one made-up instrument of the class Fast and statistical trading from entry to tax, as its share of AC-019, and refuse what the class does not allow, in `backend/crates/tests/qip-acceptance/tests/life_fast_and_statistical_trading.rs` (new)
  - Key: ALG-MARKETS-CLASS-18
  - Covers: AC-085, AC-117, AC-118
  - Needs: ALG-MARKETS-RECORDS-01, ALG-INVEST-RETIRE-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test life_fast_and_statistical_trading`; the whole life, the special case, no answer on the law
  - Break: test it with the speed we would like to have

## Phase 14: User Story 11 - Prove this feature against the blueprint's own lists (Priority: P2)

**Goal**: failures are survived, forms and records keep their rules, and worked examples come out the same.

**Independent Test**: each entry of the lists once, with made-up data.

- [ ] T049 [US11] Test the interfaces `IF-86`, `IF-87` and the record kinds `DE-92`, `DE-93` against Appendices B and C, in `backend/crates/tests/qip-acceptance/tests/forms_markets.rs` (new)
  - Key: ALG-MARKETS-FORMS-01
  - Covers: AC-119, AC-120
  - Needs: T004, T008
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test forms_markets`; each message right, wrong, old and twice; each record kind written, changed and ended
  - Break: let a changed record overwrite the one before it

## Dependencies & Execution Order

- T001 first; T005 is free. T002 and T007 follow T001, T006 follows T005, T003 follows T002 and T004 follows T003. T008 closes.
- The rule tasks come last and need T001.
- The stories added by the full reading of the blueprint come after the tasks they name in *Needs*.

## Parallel Example

```text
At the start:  T001, T005
Later:         T002, T007, T006
```

## Implementation Strategy

**First useful result**: T005, which shows shared risks the books hide today.
**Then** T001, T006, T002 and T007. T008 last.
