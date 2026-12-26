//! R12-TICK-1175: the scope of "Market intelligence & tick learning" maps to
//! code and named tests, and what is not built is on a pending list that fails
//! when the list and the tree disagree.
//!
//! The requirement's scope is "Tick/trade/quote/L1/L2/L3/auction/options/
//! futures/FX/crypto/funding/liquidation/on-chain and own execution data;
//! normalization, reconstruction, features, replay, training and
//! distillation." The typed market messages, their canonical normalisation,
//! the depth and connector paths, the tick desk and the training and
//! distillation seams are built; options, futures, funding, liquidation and
//! on-chain capture wait on an ADR 0157 licence record and an owner/vendor
//! decision (owner ruling of 2026-10-31, STAY_PARTIAL_EXTERNAL). A row whose
//! only evidence is prose lets a scope item be forgotten in either direction:
//! built and never moved off the list, or listed and never built. This test
//! reads the tree, so either drift fails it naming the item.
//!
//! It is an inspection and says nothing about the tick desk being on:
//! `QIP_DEEPBRAIN_TICK_EVERY` is unset in every committed deployment, which is
//! why the row stays PARTIAL.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;

/// One scope item of the requirement and where it lives.
struct Mapped {
    item: &'static str,
    /// `(file under backend/crates, token the file must contain)`.
    code: &'static [(&'static str, &'static str)],
    /// `(file, test function)`; each must be a `#[test]` in that file.
    tests: &'static [(&'static str, &'static str)],
}

/// A scope item not built, and the tree marker that would show it had been.
struct Pending {
    item: &'static str,
    waits_on: &'static str,
    /// Files that must NOT contain `marker` while the item is pending.
    absent_from: &'static [&'static str],
    marker: &'static str,
}

const MESSAGE: &str = "libs/qip-contracts/src/message.rs";
const SESSION: &str = "services/qip-market-ingestion/src/session.rs";
const CANONICAL: &str = "services/qip-market-ingestion/tests/canonical.rs";
const DEPTH: &str = "services/qip-market-ingestion/src/depth.rs";
const BOOK_DEPTH: &str = "services/qip-market-ingestion/tests/book_depth.rs";
const CONTRACT: &str = "services/qip-market-ingestion/tests/connector_contract.rs";
const FRANKFURTER: &str = "services/qip-market-ingestion/src/connectors/frankfurter_rates.rs";
const COINBASE: &str = "services/qip-market-ingestion/src/connectors/coinbase_ticker.rs";
const TICK_REPLAY: &str = "services/qip-simulation-engine/src/tick_replay.rs";
const DISTILL: &str = "services/qip-training/src/distill.rs";
const FEATURE_ENGINE: &str = "edge/qip-feature-dag/src/engine.rs";
const FEATURE_TESTS: &str = "edge/qip-feature-dag/tests/feature_dag.rs";
const DESK: &str = "apps/qip-deepbrain/src/tick_desk.rs";
const DESK_TESTS: &str = "apps/qip-deepbrain/tests/tick_desk.rs";
const TICK_REPLAY_TESTS: &str = "tests/qip-acceptance/tests/tick_replay.rs";
const LAKE_REPLAY_TESTS: &str = "apps/qip-edge-node/tests/lake_replay.rs";
const TRAINING_TESTS: &str = "services/qip-training/tests/training.rs";

/// The requirement's scope items, split at the separators the statement uses.
const SCOPE: [&str; 21] = [
    "Tick",
    "trade",
    "quote",
    "L1",
    "L2",
    "L3",
    "auction",
    "options",
    "futures",
    "FX",
    "crypto",
    "funding",
    "liquidation",
    "on-chain",
    "own execution data",
    "normalization",
    "reconstruction",
    "features",
    "replay",
    "training",
    "distillation",
];

const MAPPED: &[Mapped] = &[
    Mapped {
        item: "Tick",
        code: &[
            (TICK_REPLAY, "pub struct ReplayTick"),
            (DESK, "let mut ticks: Vec<ReplayTick> = Vec::new();"),
            (DESK, "round.ticks = ticks.len();"),
        ],
        tests: &[
            (
                DESK_TESTS,
                "a_round_replays_the_lake_trains_on_its_labels_and_ships_the_map_only_where_the_licence_permits",
            ),
            (
                LAKE_REPLAY_TESTS,
                "the_lake_seals_the_events_the_cell_normalized_and_replay_from_it_reproduces_them_field_for_field",
            ),
        ],
    },
    Mapped {
        item: "trade",
        code: &[(MESSAGE, "Trade {"), (SESSION, "SensedRecord::Trade")],
        tests: &[
            (
                CANONICAL,
                "every_market_event_kind_normalises_to_its_own_typed_record",
            ),
            (
                BOOK_DEPTH,
                "a_print_the_venue_reported_updates_the_session_without_touching_the_levels",
            ),
        ],
    },
    Mapped {
        item: "quote",
        code: &[(MESSAGE, "Quote {"), (SESSION, "SensedRecord::Quote")],
        tests: &[
            (
                CANONICAL,
                "every_market_event_kind_normalises_to_its_own_typed_record",
            ),
            (
                CANONICAL,
                "a_one_sided_quote_is_refused_rather_than_given_a_zero_side",
            ),
        ],
    },
    Mapped {
        item: "L1",
        code: &[(MESSAGE, "Quote {"), (SESSION, "SensedRecord::Quote")],
        tests: &[
            (
                CANONICAL,
                "every_market_event_kind_normalises_to_its_own_typed_record",
            ),
            (FEATURE_TESTS, "a_one_sided_or_crossed_book_has_no_mid"),
        ],
    },
    Mapped {
        item: "L2",
        code: &[
            (MESSAGE, "LevelSet {"),
            (DEPTH, "pub struct DepthFeedAdapter"),
        ],
        tests: &[
            (
                BOOK_DEPTH,
                "a_snapshot_and_the_increments_after_it_build_the_book_the_venue_published",
            ),
            (
                CANONICAL,
                "every_market_event_kind_normalises_to_its_own_typed_record",
            ),
        ],
    },
    Mapped {
        item: "L3",
        code: &[
            (MESSAGE, "OrderAdded {"),
            (MESSAGE, "OrderReplaced {"),
            (SESSION, "MessageBody::OrderRemoved"),
        ],
        tests: &[
            (
                TICK_REPLAY_TESTS,
                "replaying_one_recorded_session_of_venue_bytes_twice_and_from_a_checkpoint_reproduces_every_event_book_fill_and_flag",
            ),
            (
                CANONICAL,
                "every_market_event_kind_normalises_to_its_own_typed_record",
            ),
        ],
    },
    Mapped {
        item: "auction",
        code: &[
            (MESSAGE, "AuctionUpdate {"),
            (SESSION, "SensedRecord::Auction"),
        ],
        tests: &[(
            CANONICAL,
            "every_market_event_kind_normalises_to_its_own_typed_record",
        )],
    },
    Mapped {
        item: "FX",
        code: &[(FRANKFURTER, "pub struct FrankfurterRatesConnector")],
        tests: &[
            (
                CONTRACT,
                "the_frankfurter_rates_connector_passes_the_connector_contract",
            ),
            (
                CONTRACT,
                "the_frankfurter_connector_fans_one_rate_table_out_into_one_observation_per_pair",
            ),
        ],
    },
    Mapped {
        item: "crypto",
        code: &[(COINBASE, "pub struct CoinbaseTickerConnector")],
        tests: &[
            (
                CONTRACT,
                "the_coinbase_ticker_connector_passes_the_connector_contract",
            ),
            (
                CONTRACT,
                "the_coinbase_connector_decodes_the_recorded_ticker_into_one_tick",
            ),
        ],
    },
    Mapped {
        item: "own execution data",
        code: &[
            (DESK, "pub order_rows: Vec<OrderReplayRow>"),
            (DESK, "fn order_rows("),
            (DESK, "round.order_rows = order_rows("),
        ],
        tests: &[(
            DESK_TESTS,
            "a_tick_round_replays_the_platforms_own_orders_and_records_fill_versus_assumption_rows",
        )],
    },
    Mapped {
        item: "normalization",
        code: &[
            (SESSION, "pub fn normalise("),
            (SESSION, "pub enum Canonical"),
        ],
        tests: &[(
            CANONICAL,
            "every_market_event_kind_normalises_to_its_own_typed_record",
        )],
    },
    Mapped {
        item: "reconstruction",
        code: &[
            (TICK_REPLAY, "pub struct ReplaySession"),
            (TICK_REPLAY, "pub fn book("),
        ],
        tests: &[
            (
                TICK_REPLAY_TESTS,
                "replaying_one_recorded_session_of_venue_bytes_twice_and_from_a_checkpoint_reproduces_every_event_book_fill_and_flag",
            ),
            (
                LAKE_REPLAY_TESTS,
                "a_book_rebuilt_by_resynchronisation_is_sealed_in_the_lake_and_rebuilt_by_replay_from_it",
            ),
        ],
    },
    Mapped {
        item: "features",
        code: &[
            (FEATURE_ENGINE, "pub struct FeatureEngine"),
            (FEATURE_TESTS, "fn engine_for("),
        ],
        tests: &[
            (
                FEATURE_TESTS,
                "incremental_evaluation_equals_recomputing_every_feature_from_scratch",
            ),
            (
                FEATURE_TESTS,
                "dirtiness_reaches_every_feature_computed_from_a_changed_one",
            ),
        ],
    },
    Mapped {
        item: "replay",
        code: &[
            (TICK_REPLAY, "pub fn replay("),
            (DESK, "let mut session = ReplaySession::new("),
            ("apps/qip-edge-node/src/feed.rs", "pub struct ReplayFeed"),
        ],
        tests: &[
            (
                TICK_REPLAY_TESTS,
                "the_fabric_replay_engine_over_the_recorded_session_reproduces_and_pins_one_digest",
            ),
            (
                LAKE_REPLAY_TESTS,
                "replaying_retained_lake_history_through_a_fresh_cell_yields_the_same_decisions",
            ),
        ],
    },
    Mapped {
        item: "training",
        code: &[
            (DESK, "match train_fill_model(&labelled.examples, 0.3)"),
            (
                DESK,
                "match train_volatility_model(&labelled.examples, 0.3)",
            ),
            (DESK, "qip_training::labels::LabelBuilder"),
        ],
        tests: &[
            (
                DESK_TESTS,
                "a_round_replays_the_lake_trains_on_its_labels_and_ships_the_map_only_where_the_licence_permits",
            ),
            (
                DESK_TESTS,
                "every_training_row_carries_its_venue_sequence_and_entitlement",
            ),
        ],
    },
    Mapped {
        item: "distillation",
        code: &[(DISTILL, "pub fn distil(")],
        tests: &[
            (
                TICK_REPLAY_TESTS,
                "a_mutated_distillation_stage_changes_the_digest_of_the_replay_it_learned_from",
            ),
            (
                TRAINING_TESTS,
                "a_linear_teacher_distils_into_a_faithful_linear_student",
            ),
        ],
    },
];

const UNLICENSED: &[&str] = &[
    "apps/qip-deepbrain/src/tick_desk.rs",
    "apps/qip-deepbrain/src/main.rs",
    "services/qip-market-ingestion/src/connectors/mod.rs",
];

const PENDING: &[Pending] = &[
    Pending {
        item: "options",
        waits_on: "an ADR 0157 licence record (owner/vendor decision); no options capture connector is in the tree",
        absent_from: UNLICENSED,
        marker: "OptionContract",
    },
    Pending {
        item: "futures",
        waits_on: "an ADR 0157 licence record (owner/vendor decision); no futures capture connector is in the tree",
        absent_from: UNLICENSED,
        marker: "FuturesContract",
    },
    Pending {
        item: "funding",
        waits_on: "an ADR 0157 licence record (owner/vendor decision); FundingRate is cell state in tests only and no capture connector is in the tree",
        absent_from: UNLICENSED,
        marker: "FundingRateConnector",
    },
    Pending {
        item: "liquidation",
        waits_on: "an ADR 0157 licence record (owner/vendor decision); no liquidation capture connector is in the tree",
        absent_from: UNLICENSED,
        marker: "LiquidationConnector",
    },
    Pending {
        item: "on-chain",
        waits_on: "an ADR 0157 licence record (owner/vendor decision); qip-chain holds typed models but no capture connector is in the tree",
        absent_from: UNLICENSED,
        marker: "OnChainCapture",
    },
];

/// The composition-root chain: each shipped family is built from a binary's
/// `main.rs` and reaches its library seam. The tick desk is off in every
/// committed deployment, which this inspection does not hide.
const CHAIN: &[(&str, &str)] = &[
    (
        "apps/qip-deepbrain/src/main.rs",
        "tick_desk::TickDesk::new(",
    ),
    ("apps/qip-deepbrain/src/main.rs", "node::run_with("),
    ("apps/qip-deepbrain/src/tick_desk.rs", "ReplaySession::new("),
    ("apps/qip-edge-node/src/main.rs", "FeatureEngine::new("),
    ("apps/qip-edge-node/src/main.rs", "run_pass("),
    ("apps/qip-fastbrain/src/main.rs", "Feed::open("),
    ("apps/qip-fastbrain/src/feed.rs", "ConnectorFeed::open("),
    ("apps/qip-api/src/main.rs", "ApiFeed::open("),
    ("apps/qip-api/src/feed.rs", "ConnectorFeed::open("),
];

fn read(relative: &str) -> String {
    let path: PathBuf = qip_acceptance::repository_root()
        .join("backend/crates")
        .join(relative);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// `name` is a `#[test]` function in `text`: the attribute sits within the
/// three lines above its declaration.
fn is_a_test(text: &str, name: &str) -> bool {
    let lines: Vec<&str> = text.lines().collect();
    let declaration = format!("fn {name}(");
    lines.iter().enumerate().any(|(i, line)| {
        line.contains(&declaration)
            && lines[i.saturating_sub(3)..i]
                .iter()
                .any(|above| above.trim() == "#[test]")
    })
}

#[test]
fn every_scope_item_is_mapped_to_built_code_and_a_named_test_or_is_on_the_pending_list() {
    // Premise: every scope item is accounted for exactly once.
    let mut accounted: Vec<&str> = MAPPED.iter().map(|m| m.item).collect();
    accounted.extend(PENDING.iter().map(|p| p.item));
    accounted.sort_unstable();
    let mut scope = SCOPE.to_vec();
    scope.sort_unstable();
    assert_eq!(
        accounted, scope,
        "a scope item is neither mapped nor pending, or is both"
    );
    assert!(!MAPPED.is_empty(), "premise: something is built");

    for mapped in MAPPED {
        assert!(
            !mapped.code.is_empty() && !mapped.tests.is_empty(),
            "{} names no code or no test",
            mapped.item
        );
        for (file, token) in mapped.code {
            assert!(
                read(file).contains(token),
                "scope item `{}`: {file} no longer contains `{token}`",
                mapped.item
            );
        }
        for (file, name) in mapped.tests {
            assert!(
                is_a_test(&read(file), name),
                "scope item `{}`: `{name}` is not a #[test] in {file}",
                mapped.item
            );
        }
    }

    // An unlicensed item is named by this test and must stay visible on the
    // pending list until its capture path exists. A marker that appears in
    // the tree means somebody built it and this list is stale.
    for pending in PENDING {
        assert!(
            !pending.waits_on.is_empty() && !pending.absent_from.is_empty(),
            "unlicensed item `{}` names no wait or no file to watch",
            pending.item
        );
        for file in pending.absent_from {
            assert!(
                !read(file).contains(pending.marker),
                "unlicensed scope item `{}` now has `{}` in {file}; build it or move it off the pending list",
                pending.item,
                pending.marker
            );
        }
    }

    for (file, token) in CHAIN {
        assert!(
            read(file).contains(token),
            "the path from a composition root is broken: {file} lacks `{token}`"
        );
    }
}
