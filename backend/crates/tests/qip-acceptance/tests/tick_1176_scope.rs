//! R12-TICK-1176: the scope of "Historical replay & market simulation" maps
//! to code and named tests (owner decision of 2026-11-29, row R12-TICK-1176).
//!
//! The requirement's scope is "Deterministic event-time replay with
//! microstructure, latency/queue/fill assumptions, fees, rejects, partial
//! fills, impact and multi-leg sagas; counterfactual execution and synthetic
//! rare regimes." Every item is built and reached from the composition root:
//! the deep brain's tick desk constructs a `ReplaySession` from the lake's
//! ticks and the platform's orders, the simulation engine replays them, the
//! kernel's cycle prices counterfactual alternatives, and the synthetic
//! market runs rare conditions. This test reads the tree, so an item whose
//! code or named test is renamed away fails here naming the item.
//!
//! It is an inspection and says nothing about the tick desk being on:
//! `QIP_DEEPBRAIN_TICK_EVERY` is unset in every committed deployment and the
//! desk needs an entitlement grant, which is why the row stays PARTIAL.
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

const TICK_REPLAY: &str = "services/qip-simulation-engine/src/tick_replay.rs";
const TICK_REPLAY_TESTS: &str = "services/qip-simulation-engine/tests/tick_replay.rs";
const MARKET_CONDITIONS: &str = "services/qip-simulation-engine/src/conditions.rs";
const MARKET_CONDITIONS_TESTS: &str = "services/qip-simulation-engine/tests/market_conditions.rs";
const SIMULATION_TESTS: &str = "services/qip-simulation-engine/tests/simulation.rs";
const PARTICIPANTS_TESTS: &str = "services/qip-simulation-engine/tests/participants.rs";
const ACCEPTANCE_TICK_REPLAY: &str = "tests/qip-acceptance/tests/tick_replay.rs";
const COUNTERFACTUAL: &str = "services/qip-twin/src/counterfactual.rs";
const TWIN_TESTS: &str = "services/qip-twin/tests/twin.rs";
const DESK: &str = "apps/qip-deepbrain/src/tick_desk.rs";
const DESK_TESTS: &str = "apps/qip-deepbrain/tests/tick_desk.rs";

/// The nine scope items, in the requirement's words.
const SCOPE: [&str; 9] = [
    "event-time replay with microstructure",
    "latency, queue and fill assumptions",
    "fees",
    "rejects",
    "partial fills",
    "impact",
    "multi-leg sagas",
    "counterfactual execution",
    "synthetic rare regimes",
];

const MAPPED: &[Mapped] = &[
    Mapped {
        item: SCOPE[0],
        code: &[
            (TICK_REPLAY, "pub fn replay("),
            (TICK_REPLAY, "pub struct ReplaySession"),
            (TICK_REPLAY, "pub fn sequence_ticks("),
            (DESK, "ReplaySession::new("),
        ],
        tests: &[
            (
                MARKET_CONDITIONS_TESTS,
                "a_historical_replay_prices_off_the_recorded_closes_and_is_deterministic",
            ),
            (
                TICK_REPLAY_TESTS,
                "a_resting_limit_order_waits_behind_the_size_already_queued_at_its_price",
            ),
            (
                ACCEPTANCE_TICK_REPLAY,
                "the_fabric_replay_engine_over_the_recorded_session_reproduces_and_pins_one_digest",
            ),
        ],
    },
    Mapped {
        item: SCOPE[1],
        code: &[
            (TICK_REPLAY, "pub struct ExecutionModel"),
            (TICK_REPLAY, "pub latency: Duration"),
            (TICK_REPLAY, "pub queue_ahead_on_arrival"),
        ],
        tests: &[
            (
                TICK_REPLAY_TESTS,
                "a_decision_replayed_against_history_pays_latency_fees_impact_and_fills_only_what_was_offered",
            ),
            (
                MARKET_CONDITIONS_TESTS,
                "latency_only_ever_pushes_an_order_later",
            ),
        ],
    },
    Mapped {
        item: SCOPE[2],
        code: &[
            (TICK_REPLAY, "pub fees: Decimal"),
            (TICK_REPLAY, "pub fee_bps: f64"),
        ],
        tests: &[
            (
                TICK_REPLAY_TESTS,
                "a_decision_replayed_against_history_pays_latency_fees_impact_and_fills_only_what_was_offered",
            ),
            (
                PARTICIPANTS_TESTS,
                "a_momentum_participant_buys_into_a_rising_replay_and_pays_latency_and_fees",
            ),
        ],
    },
    Mapped {
        item: SCOPE[3],
        code: &[
            (TICK_REPLAY, "Rejected {"),
            (TICK_REPLAY, "pub enum ExecutionStatus"),
        ],
        tests: &[(
            TICK_REPLAY_TESTS,
            "no_fill_is_credited_against_a_book_inside_an_unreliable_span",
        )],
    },
    Mapped {
        item: SCOPE[4],
        code: &[
            (TICK_REPLAY, "PartiallyFilled"),
            (
                "services/qip-simulation-engine/src/venue.rs",
                "pub fn residual(",
            ),
        ],
        tests: &[(
            MARKET_CONDITIONS_TESTS,
            "a_partial_fill_leaves_the_exact_residual_with_no_drift",
        )],
    },
    Mapped {
        item: SCOPE[5],
        code: &[
            (TICK_REPLAY, "pub impact_cost: Decimal"),
            (TICK_REPLAY, "pub impact_bps_at_full_depth: f64"),
        ],
        tests: &[
            (
                TICK_REPLAY_TESTS,
                "a_decision_replayed_against_history_pays_latency_fees_impact_and_fills_only_what_was_offered",
            ),
            (
                SIMULATION_TESTS,
                "impact_grows_with_the_square_root_of_participation",
            ),
        ],
    },
    Mapped {
        item: SCOPE[6],
        code: &[
            (TICK_REPLAY, "pub struct MultiLegPlan"),
            (TICK_REPLAY, "pub struct MultiLegOutcome"),
            (DESK, "MultiLegPlan"),
        ],
        tests: &[
            (
                TICK_REPLAY_TESTS,
                "a_three_leg_plan_whose_second_venue_fails_unwinds_the_first_leg_and_charges_the_cost",
            ),
            (
                DESK_TESTS,
                "a_proposal_that_sent_orders_on_two_instruments_replays_as_one_saga_and_a_single_instrument_proposal_does_not",
            ),
        ],
    },
    Mapped {
        item: SCOPE[7],
        code: &[
            (COUNTERFACTUAL, "pub struct CounterfactualEngine"),
            ("runtime/qip-kernel/src/platform.rs", "CounterfactualEngine"),
        ],
        tests: &[
            (
                TWIN_TESTS,
                "the_same_seed_produces_identical_counterfactual_sets",
            ),
            (
                TWIN_TESTS,
                "the_counterfactual_fill_uses_the_simulators_cost_model_exactly",
            ),
        ],
    },
    Mapped {
        item: SCOPE[8],
        code: &[
            (MARKET_CONDITIONS, "pub struct ConditionSchedule"),
            (MARKET_CONDITIONS, "pub enum MarketCondition"),
            (MARKET_CONDITIONS, "FlashEvent"),
        ],
        tests: &[
            (
                MARKET_CONDITIONS_TESTS,
                "a_strategy_can_be_run_through_a_flash_event_a_ten_times_slippage_regime_and_an_outage_on_leg_two",
            ),
            (
                MARKET_CONDITIONS_TESTS,
                "a_flash_event_cannot_fill_more_than_the_collapsed_depth",
            ),
        ],
    },
];

/// The composition-root chain: `main.rs` builds the tick desk, the node's pass
/// hands the desk the platform's orders, the desk builds and runs the replay
/// session, and the kernel's cycle owns the counterfactual engine. The desk
/// is off in every committed deployment, which this inspection does not hide.
const CHAIN: &[(&str, &str)] = &[
    (
        "apps/qip-deepbrain/src/main.rs",
        "tick_desk::TickDesk::new(",
    ),
    ("apps/qip-deepbrain/src/node.rs", "maybe_round_with_orders("),
    ("apps/qip-deepbrain/src/node.rs", "platform.run_cycle("),
    (DESK, "ReplaySession::new("),
    ("runtime/qip-kernel/src/platform.rs", "pub fn run_cycle("),
    ("runtime/qip-kernel/src/platform.rs", "CounterfactualEngine"),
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
fn every_scope_item_is_mapped_to_built_code_and_a_named_test() {
    // Premise: every scope item is accounted for exactly once and in order.
    let items: Vec<&str> = MAPPED.iter().map(|m| m.item).collect();
    assert_eq!(
        items, SCOPE,
        "a scope item is missing from the inspection map or named twice"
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

    for (file, token) in CHAIN {
        assert!(
            read(file).contains(token),
            "the path from a composition root is broken: {file} lacks `{token}`"
        );
    }
}
