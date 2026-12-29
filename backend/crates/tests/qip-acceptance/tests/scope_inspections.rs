//! Inspection tests that hold two scope lists to the code: Phase 3's exit
//! capabilities (R12-ARCH-7140) and the ten items of "Financial AGI core"
//! (R12-WORLD-1156). Each names a seam and a test that exists today; a seam
//! renamed away, or a test deleted, fails here naming the item, which is the
//! register's "a missing item fails inspection".
//!
//! This is inspection, not behaviour: it proves the named symbol and the
//! named test are still in the tree, not that the test passes. The tests it
//! names run in their own crates' suites.

use qip_kernel::asset_class_registry::AssetClassRegistry;
use std::fs;
use std::path::PathBuf;

fn backend() -> PathBuf {
    qip_acceptance::repository_root().join("backend")
}

fn read(relative: &str) -> String {
    fs::read_to_string(backend().join(relative))
        .unwrap_or_else(|_| panic!("{relative} is named by the scope map and is missing"))
}

fn holds(relative: &str, needle: &str, item: &str) {
    assert!(
        read(relative).contains(needle),
        "scope item `{item}`: `{needle}` is no longer in {relative}"
    );
}

#[test]
fn phase_three_exits_with_a_registry_of_more_than_one_class_beside_treasury_corridors_and_risk() {
    let registry = AssetClassRegistry::shipped().expect("the shipped registry assembles");
    assert!(
        registry.len() > 1,
        "premise: more than one class, or `multiple asset classes` is not shown"
    );
    holds(
        "crates/runtime/qip-kernel/src/asset_class_registry.rs",
        "pub fn shipped",
        "asset registry",
    );
    holds(
        "crates/services/qip-treasury/src/lib.rs",
        "pub mod treasury;",
        "treasury",
    );
    holds(
        "crates/services/qip-capital-fabric/src/corridor.rs",
        "pub struct CorridorId",
        "custody corridors",
    );
    holds(
        "crates/services/qip-risk-engine/src/lib.rs",
        "pub mod pretrade;",
        "risk brain",
    );
    holds(
        "crates/runtime/qip-kernel/tests/asset_classes.rs",
        "fn a_universe_of_registered_classes_assembles_and_one_holding_an_unregistered_class_does_not",
        "asset registry gate",
    );
}

/// (item, seam file, seam symbol, test file, test name).
const FINANCIAL_AGI_CORE: [(&str, &str, &str, &str, &str); 10] = [
    (
        "planning",
        "crates/apps/qip-deepbrain/src/ambient_agency.rs",
        "pub fn route",
        "crates/apps/qip-deepbrain/tests/ambient_agency.rs",
        "fn the_run_loop_routes_activated_ambient_signals_through_the_guard_into_the_outbox",
    ),
    (
        "research",
        "crates/services/qip-expansion/src/plan.rs",
        "pub fn synthesise",
        "crates/services/qip-expansion/tests/loop.rs",
        "fn a_synthesised_plan_builds_a_missing_tool_first_and_runs_the_four_environments_in_order",
    ),
    (
        "tool use",
        "crates/libs/qip-agents/src/tools.rs",
        "pub struct ToolRegistry",
        "crates/libs/qip-agents/tests/expansion_registries.rs",
        "fn a_tool_of_each_of_the_ten_kinds_resolves_by_kind_with_its_scope",
    ),
    (
        "hypothesis generation",
        "crates/runtime/qip-kernel/src/platform.rs",
        "fn stage_reason",
        "crates/runtime/qip-kernel/tests/learning.rs",
        "fn reason_forms_a_hypothesis_from_a_sensed_anomaly_on_the_default_composition",
    ),
    (
        "causal reasoning",
        "crates/services/qip-world-model/src/causal.rs",
        "pub struct CausalGraph",
        "crates/services/qip-world-model/tests/inference.rs",
        "fn a_counterfactual_outcome_equals_the_hand_computed_value_and_cites_the_edges_it_used",
    ),
    (
        "counterfactuals",
        "crates/runtime/qip-kernel/src/platform.rs",
        "fn score_declined",
        "crates/runtime/qip-kernel/tests/learning.rs",
        "fn a_declined_actions_counterfactual_record_names_the_method_that_estimated_it_and_never_joins_the_observed_outcomes",
    ),
    (
        "self-model",
        "crates/services/qip-learning-engine/src/self_model.rs",
        "pub struct SelfModel",
        "crates/services/qip-learning-engine/tests/self_model.rs",
        "fn a_component_that_is_always_wrong_estimates_near_zero_and_one_always_right_near_one",
    ),
    (
        "uncertainty",
        "crates/runtime/qip-kernel/src/platform.rs",
        "fn calibrate_resolved",
        "crates/runtime/qip-kernel/tests/learning.rs",
        "fn a_resolved_prediction_updates_the_calibration_report",
    ),
    (
        "memory",
        "crates/libs/qip-ai/src/memory/store.rs",
        "pub struct EpisodicMemory",
        "crates/runtime/qip-kernel/tests/episodic.rs",
        "fn a_precedent_says_what_the_platform_declined_on_the_episodes_it_recalled_and_whether_it_should_have",
    ),
    (
        "specialist-agent orchestration",
        "crates/agents/qip-investment-agents/src/chief.rs",
        "pub fn dispatch",
        "crates/agents/qip-investment-agents/tests/organisation.rs",
        "fn the_organisation_assembles_and_dispatches",
    ),
];

#[test]
fn every_financial_agi_core_scope_item_names_a_seam_and_a_test_that_still_exist() {
    assert_eq!(
        FINANCIAL_AGI_CORE.len(),
        10,
        "premise: the blueprint lists ten items"
    );
    for (item, seam_file, seam, test_file, test) in FINANCIAL_AGI_CORE {
        holds(seam_file, seam, item);
        holds(test_file, test, item);
    }
}

#[test]
fn the_deep_brain_opens_its_ambient_agency_unconditionally_so_planning_and_tool_use_are_reached() {
    let main = read("crates/apps/qip-deepbrain/src/main.rs");
    let open = main
        .find("AmbientAgency::open")
        .expect("the deep brain's composition root opens the agency");
    let line_start = main[..open].rfind('\n').map_or(0, |i| i + 1);
    let before: Vec<&str> = main[..line_start].lines().rev().take(3).collect();
    assert!(
        before
            .iter()
            .all(|l| !l.trim_start().starts_with("if ") && !l.trim_start().starts_with("match ")),
        "the agency open sits behind a condition: {before:?}"
    );
    assert!(
        main.contains("agency: Some(&mut agency)"),
        "the agency is handed to the run loop"
    );
}

/// R12-AMBIENT-3027: under ADR 0725, accepted by the owner on 2026-11-23, the
/// production organisation for an ambient brain is the deployed deep brain.
/// The attention router is built inside the research loop's node constructor
/// and its finding is journalled by the ambient journal, so the clause holds
/// only while the deep brain's composition root builds both, unconditionally,
/// and hands both to the run loop. The qip-deepbrain tests build the loop by
/// hand and cannot see `main.rs`; an independent reader found on 2026-11-23
/// that deleting either hand-off failed nothing.
///
/// A second reader found the text scan alone too weak: `main.rs` could take
/// the router back out with `research.without_attention_router()` after
/// building the loop, and every check above would still pass. So the test
/// also holds that no source file of any deployed binary calls that
/// constructor; its only callers are tests.
///
/// Mutations, each fired and restored: hand the run loop `research: None`;
/// hand it `ambient: None`; put the research loop's construction behind an
/// `if`; call `research.without_attention_router()` in `main.rs`.
#[test]
fn the_deep_brain_builds_its_attention_router_and_ambient_journal_unconditionally_and_hands_both_to_the_run_loop()
 {
    let main = read("crates/apps/qip-deepbrain/src/main.rs");
    for (construction, what) in [
        (
            "qip_deepbrain::research::ResearchLoop::new_for_node(",
            "the research loop, whose node constructor builds the attention router",
        ),
        (
            "qip_deepbrain::ambient_journal::AmbientJournal::open(",
            "the ambient journal the attention finding is written to",
        ),
    ] {
        let at = main
            .find(construction)
            .unwrap_or_else(|| panic!("the deep brain's composition root builds {what}"));
        let line_start = main[..at].rfind('\n').map_or(0, |i| i + 1);
        let line = &main[line_start..at];
        assert!(
            line.trim_start().starts_with("let mut "),
            "{what} is bound directly, not inside an expression: {line:?}"
        );
        let before: Vec<&str> = main[..line_start].lines().rev().take(3).collect();
        assert!(
            before.iter().all(|l| {
                let l = l.trim_start();
                !l.starts_with("if ") && !l.starts_with("match ") && !l.starts_with("} else")
            }),
            "{what} is built behind a condition: {before:?}"
        );
    }
    let research = read("crates/apps/qip-deepbrain/src/research.rs");
    let node_constructor = research
        .find("pub fn new_for_node(")
        .expect("the research loop has a node constructor");
    let body = &research[node_constructor..];
    let end = body.find("\n    }\n").expect("the constructor ends");
    assert!(
        body[..end].contains("Self::new_holding("),
        "the node constructor builds through new_holding, which builds the attention router"
    );
    for handed in [
        "research: Some(&mut research)",
        "ambient: Some(&mut ambient)",
    ] {
        assert!(
            main.contains(handed),
            "the run loop is not handed `{handed}`"
        );
    }

    // The router-removal constructor is for tests. Its definition is the only
    // mention a deployed source file may hold, and it is in research.rs.
    let definition = "pub fn without_attention_router(";
    assert!(
        research.contains(definition),
        "premise: the research loop still defines the constructor this test guards against"
    );
    let apps = backend().join("crates/apps");
    let mut callers = Vec::new();
    for app in fs::read_dir(&apps).expect("the apps directory") {
        let src = app.expect("an app").path().join("src");
        let Ok(files) = fs::read_dir(&src) else {
            continue;
        };
        for file in files {
            let path = file.expect("a source file").path();
            if path.extension().is_none_or(|ext| ext != "rs") {
                continue;
            }
            let text = fs::read_to_string(&path).expect("a readable source file");
            for (n, line) in text.lines().enumerate() {
                let code = line.split("//").next().unwrap_or_default();
                if code.contains("without_attention_router") && !code.contains(definition) {
                    callers.push(format!("{}:{}", path.display(), n + 1));
                }
            }
        }
    }
    assert!(
        callers.is_empty(),
        "a deployed binary removes the attention router: {callers:?}"
    );
}

/// R12-REFLEX-1165: the reflex node's scope items, each held to the file
/// that composes it. The node's composition root builds the cell
/// (`assemble_with_risk`: feature engine, mode gate, risk gate) and `main`
/// supplies the strategy installer and the gateway; the simulated feed
/// tracks venue state; netting and the inventory-target read happen inside
/// `Cell::work`, which the node calls, so they are pinned in the cell rather
/// than invented as node symbols. A symbol that leaves its file fails here
/// naming the item.
#[test]
fn every_reflex_node_scope_item_is_still_composed_where_the_node_assembles_it() {
    const NODE: &str = "crates/apps/qip-edge-node/src";
    let items: [(&str, String, &str); 9] = [
        (
            "feature engine",
            format!("{NODE}/lib.rs"),
            "features: FeatureEngine",
        ),
        (
            "risk gate",
            format!("{NODE}/lib.rs"),
            ".with_risk_gate(risk_gate)",
        ),
        (
            "mode gate",
            format!("{NODE}/lib.rs"),
            ".with_mode_gate(mode_gate)",
        ),
        (
            "risk assembly",
            format!("{NODE}/main.rs"),
            "assemble_with_risk(",
        ),
        (
            "strategy installer",
            format!("{NODE}/main.rs"),
            "StrategyInstaller::new(",
        ),
        ("gateway", format!("{NODE}/main.rs"), "NodeGateway::open("),
        (
            "venue state",
            format!("{NODE}/feed.rs"),
            "VenueState::aggregated(",
        ),
        (
            "netting",
            "crates/edge/qip-edge/src/cell.rs".to_string(),
            "let nets = net(intents);",
        ),
        (
            "inventory targets",
            "crates/edge/qip-edge/src/cell.rs".to_string(),
            "let targets = self.inventory_targets();",
        ),
    ];
    for (item, file, needle) in &items {
        holds(file, needle, item);
    }
    // The pass that runs `Cell::work` is scheduled, not called from `main`.
    holds(
        &format!("{NODE}/scheduler.rs"),
        "run_pass(cell, simulated, feed, requoter, stats, now)",
        "pass",
    );
    holds(
        &format!("{NODE}/pass.rs"),
        "cell.work(now, &mut gateway)",
        "pass",
    );
}

/// R12-MESH-1167: the arbitrage scope, item by item — 2 to 20 legs,
/// cross-venue, cross-region, cross-asset and cross-currency cycles, and
/// size-aware graph costs — each held to the seam a composition root reaches
/// and a test that names it. The desk is installed by `qip-edge-node`'s
/// `ArbitrageInstaller` from the whitelist `qip-api`'s `load_arbitrage_policy`
/// ships, so the first two rows pin those roots; every other row pins the
/// library seam the installed desk runs through and the test that drives
/// it. A seam renamed away or a test deleted fails here naming the item.
/// What this does not claim: that a cycle crosses a region on a deployed
/// node — the peer saga's seam is spawned behind the peer-mesh switch, and
/// the row's gap says so.
const ARBITRAGE_SCOPE: &[(&str, &str, &str, &str, &str)] = &[
    (
        "desk installed from the centre's whitelist at the node's root",
        "crates/apps/qip-edge-node/src/main.rs",
        "ArbitrageInstaller::new(strategy, config.venues.clone())",
        "crates/apps/qip-edge-node/tests/arbitrage.rs",
        "fn the_node_installs_a_desk_from_the_payloads_whitelist_once_capital_for_it_has_arrived",
    ),
    (
        "policy loaded at the centre's root",
        "crates/apps/qip-api/src/main.rs",
        "fn load_arbitrage_policy()",
        "crates/runtime/qip-kernel/src/central/whitelist.rs",
        "fn a_markets_stated_costs_ship_on_both_of_its_conversions_and_an_impossible_one_is_refused",
    ),
    (
        "2 to 20 legs: the node's leg bound",
        "crates/apps/qip-edge-node/src/arbitrage.rs",
        "pub fn parse_max_legs(",
        "crates/apps/qip-edge-node/tests/arbitrage.rs",
        "fn the_configured_maximum_leg_count_is_refused_outside_two_to_twenty_and_unset_is_the_engine_default",
    ),
    (
        "2 to 20 legs: the search's ceiling",
        "crates/edge/qip-arbitrage/src/search.rs",
        "max_cycle_edges",
        "crates/edge/qip-arbitrage/tests/leg_limit.rs",
        "fn with_the_maximum_at_twenty_cycles_of_two_and_twenty_legs_are_accepted_and_one_and_twenty_one_are_refused",
    ),
    (
        "cross-venue: a transfer edge between venues",
        "crates/edge/qip-arbitrage/src/graph.rs",
        "pub fn add_transfer(",
        "crates/edge/qip-edge/tests/cross_region.rs",
        "fn the_same_cell_with_both_venues_at_home_is_assigned_path_two_exactly_as_before",
    ),
    (
        "cross-venue: a two-venue cycle's legs book on the ledger",
        "crates/edge/qip-arbitrage/src/graph.rs",
        "pub fn add_transfer(",
        "crates/tests/qip-acceptance/tests/cycle_ledger.rs",
        "fn every_filled_leg_of_a_completed_cycle_posts_balanced_and_the_cycle_cash_nets_to_zero",
    ),
    (
        "cross-region: mirror edges and the measured round trip",
        "crates/edge/qip-edge/src/mirror.rs",
        "pub fn with_round_trip(",
        "crates/edge/qip-edge/tests/cross_region.rs",
        "fn a_cell_told_one_of_its_venues_is_abroad_composes_mirror_edges_and_is_assigned_path_three",
    ),
    (
        "cross-region: legs executed between two nodes over the peer wire",
        "crates/apps/qip-edge-node/src/main.rs",
        "qip_peer_link::spawn(settings, Arc::clone(&clock))",
        "crates/edge/qip-peer-link/tests/saga.rs",
        "fn two_nodes_publishing_only_through_their_ports_run_a_cross_region_cycle_to_its_unwind",
    ),
    (
        "cross-asset: a triangle over three instruments",
        "crates/edge/qip-arbitrage/src/graph.rs",
        "pub fn add_trade(",
        "crates/edge/qip-edge/tests/arbitrage.rs",
        "fn a_cycle_on_the_cells_own_books_becomes_its_legs_as_orders_in_one_pass",
    ),
    (
        "cross-currency: a currency conversion leg in the cell's graph",
        "crates/edge/qip-arbitrage/src/graph.rs",
        "pub fn add_trade(",
        "crates/edge/qip-edge/tests/cross_region.rs",
        "\"USDTUSD\"",
    ),
    (
        "size-aware graph costs: spread and slippage charged on the size walked",
        "crates/edge/qip-arbitrage/src/netedge.rs",
        "fn book_cost_fractions(",
        "crates/edge/qip-arbitrage/tests/arbitrage.rs",
        "fn spread_and_slippage_are_charged_as_separate_costs",
    ),
    (
        "size-aware graph costs: a path with no stated size is refused",
        "crates/edge/qip-arbitrage/src/scan.rs",
        "pub struct SizePolicy",
        "crates/edge/qip-arbitrage/tests/arbitrage.rs",
        "fn a_path_with_no_stated_size_is_refused_rather_than_guessed",
    ),
];

#[test]
fn every_arbitrage_scope_item_maps_to_a_seam_a_composition_root_reaches_and_a_named_test() {
    assert_eq!(
        ARBITRAGE_SCOPE.len(),
        12,
        "premise: the map covers the leg bound, three cross dimensions, currency and size-aware costs"
    );
    // The two roots: a desk installed only from the centre's whitelist, a
    // policy loaded only at the API's root. Pinned by the lines the other
    // rows hang off, so a root that stops installing fails here first.
    holds(
        "crates/apps/qip-edge-node/src/main.rs",
        ".in_region(&config.region)",
        "desk installed in the cell's region",
    );
    for (item, seam_file, seam, test_file, test) in ARBITRAGE_SCOPE {
        holds(seam_file, seam, item);
        holds(test_file, test, item);
    }
}

/// R12-MESH-1166: the reflex mesh's scope, item by item: peer exchange,
/// clock sync, reservations, opportunity epochs and bounded-loss multi-leg
/// sagas. Each is held to the seam the edge node's composition root reaches
/// and a test that drives it. The root reads the peer settings and spawns the
/// link, and every row below runs inside what that spawn starts. A seam
/// renamed away or a test deleted fails here naming the item. What this does
/// not claim: that two deployed nodes exchange anything. The spawn is behind
/// the peer-mesh switch, null in every environment, and the row's gap says so.
const REFLEX_MESH_SCOPE: &[(&str, &str, &str, &str, &str)] = &[
    (
        "peer exchange",
        "crates/edge/qip-peer-link/src/wire.rs",
        "pub struct PeerLink",
        "crates/edge/qip-peer-link/tests/peer_mesh.rs",
        "fn two_nodes_carry_a_cycle_through_token_reserved_fire_fill_and_unwind_over_the_socket",
    ),
    (
        "clock sync",
        "crates/libs/qip-peer/src/lib.rs",
        "ClockProbe {",
        "crates/libs/qip-peer/tests/clock.rs",
        "fn a_token_is_admitted_only_while_every_counterpartys_clock_is_measured_and_in_bound",
    ),
    (
        "clock sync",
        "crates/libs/qip-peer/src/lib.rs",
        "ClockProbe {",
        "crates/services/qip-mesh/tests/peer_rules.rs",
        "fn a_node_whose_clock_drifts_out_of_bound_after_joining_neither_fires_nor_sends",
    ),
    (
        "reservations",
        "crates/libs/qip-peer/src/lib.rs",
        "pub struct ReservationBook",
        "crates/services/qip-mesh/tests/peer.rs",
        "fn reservations_never_exceed_the_leg_or_the_grant_and_are_released_when_the_epoch_ends",
    ),
    (
        "opportunity epochs",
        "crates/libs/qip-peer/src/lib.rs",
        "pub fn validate(&self, ttl_ceiling: Duration)",
        "crates/services/qip-mesh/tests/peer.rs",
        "fn an_epoch_with_no_ttl_or_a_ttl_above_the_ceiling_is_refused_and_one_at_the_ceiling_is_admitted",
    ),
    (
        "bounded-loss multi-leg sagas",
        "crates/libs/qip-peer/src/lib.rs",
        "pub fn declare_fire(",
        "crates/services/qip-mesh/tests/peer.rs",
        "fn realized_recovery_loss_never_passes_the_bound_over_every_order_of_unwinds",
    ),
    (
        "bounded-loss multi-leg sagas",
        "crates/edge/qip-peer-link/src/saga.rs",
        "pub struct Saga",
        "crates/edge/qip-peer-link/tests/saga.rs",
        "fn two_nodes_publishing_only_through_their_ports_run_a_cross_region_cycle_to_its_unwind",
    ),
];

#[test]
fn every_reflex_mesh_scope_item_maps_to_a_seam_a_composition_root_reaches_and_a_named_test() {
    // Premise: all five items are mapped, so an item dropped from the list
    // fails here rather than leaving the inspection green over four.
    let items: std::collections::BTreeSet<&str> =
        REFLEX_MESH_SCOPE.iter().map(|row| row.0).collect();
    assert_eq!(
        items.len(),
        5,
        "premise: exchange, clocks, reservations, epochs and sagas are each mapped: {items:?}"
    );
    // The root: the node reads the peer settings and spawns the link, and
    // every seam below runs on what that spawn starts.
    // Lane B108: the root reads the mesh through `PeerMesh::read`, which
    // parses and refuses it as `PeerSettings::read` did and, under
    // `QIP_TLS_MODE=cas`, defers the identity to the one CA Service issues;
    // `PeerSettings::read` refused `cas` and stopped every deployed node.
    holds(
        "crates/apps/qip-edge-node/src/main.rs",
        "PeerMesh::read(",
        "peer settings read at the node's root",
    );
    holds(
        "crates/apps/qip-edge-node/src/main.rs",
        "qip_peer_link::spawn(settings, Arc::clone(&clock))",
        "peer link spawned at the node's root",
    );
    // Lane B108, reader round 69: the post-deploy reader of the deployed
    // mesh, the check a person runs once the pair is released, reading the
    // keys the node serves (held by post_deploy_scripts).
    holds(
        "../scripts/post-deploy/peer-mesh.sh",
        "jq -e '.peer_mesh.received > 0'",
        "the deployed mesh's post-deploy reader",
    );
    for (item, seam_file, seam, test_file, test) in REFLEX_MESH_SCOPE {
        holds(seam_file, seam, item);
        holds(test_file, test, item);
    }
}

/// The ten items of "Asset management" (R12-ASSET-1160): (item, seam file,
/// seam symbol, test file, test name). Every seam is on the kernel's cycle
/// or an operator route the API composes, on every binary's default
/// configuration, and every test drives the platform rather than the
/// helper. Hedging cites the hedge brain every binary feeds candidates to,
/// not the declared-policy review no binary configures; horizons cite the
/// per-position horizon construction records, not the central horizon gate
/// a path variable arms.
const ASSET_MANAGEMENT: [(&str, &str, &str, &str, &str); 10] = [
    (
        "portfolio construction",
        "crates/runtime/qip-kernel/src/platform.rs",
        "fn construct_from(",
        "crates/runtime/qip-kernel/tests/solver_routing.rs",
        "fn a_cycle_that_sizes_a_proposal_journals_the_solver_and_the_classical_baseline_it_was_measured_against",
    ),
    (
        "mandates",
        "crates/runtime/qip-kernel/src/platform.rs",
        "fn review_position_mandates(",
        "crates/runtime/qip-kernel/tests/position_record.rs",
        "fn every_held_position_resolves_to_a_mandate_and_target_or_is_flagged",
    ),
    (
        "horizons",
        "crates/runtime/qip-kernel/src/platform.rs",
        "self.position_horizons",
        "crates/runtime/qip-kernel/tests/position_record.rs",
        "fn a_held_position_record_carries_valuation_confidence_horizon_and_expected_liquidity",
    ),
    (
        "valuation",
        "crates/runtime/qip-kernel/src/platform.rs",
        "pub fn sizing_confidence(",
        "crates/runtime/qip-kernel/tests/valuation_seam.rs",
        "fn a_cycle_whose_thesis_rests_on_a_mark_past_its_review_date_sizes_nothing_and_says_when_it_fell_due",
    ),
    (
        "lifecycle",
        "crates/runtime/qip-kernel/src/position_life.rs",
        "pub fn on_fill(",
        "crates/runtime/qip-kernel/tests/position_life.rs",
        "fn an_exited_unsettled_position_is_not_attributed",
    ),
    (
        "corporate actions",
        "crates/runtime/qip-kernel/src/platform.rs",
        "fn apply_corporate_action(",
        "crates/runtime/qip-kernel/tests/ledger.rs",
        "fn a_split_the_book_took_before_a_restart_is_on_the_log_and_is_not_taken_again_when_the_tape_is_fed_to_the_new_process",
    ),
    (
        "commitments",
        "crates/runtime/qip-kernel/src/platform.rs",
        "pub fn record_capital_call(",
        "crates/runtime/qip-kernel/tests/capital_calls.rs",
        "fn a_capital_call_is_refused_before_anything_is_journalled_and_an_admitted_one_is_on_the_log",
    ),
    (
        "divestment",
        "crates/runtime/qip-kernel/src/platform.rs",
        "fn begin_deliberate_close(",
        "crates/runtime/qip-kernel/tests/position_record.rs",
        "fn a_cycle_whose_tape_makes_construction_target_a_zero_weight_on_a_long_held_at_a_gain_moves_the_position_to_unwinding_although_the_sized_sell_is_below_the_long",
    ),
    (
        "hedging",
        "crates/runtime/qip-kernel/src/platform.rs",
        "fn run_hedge_brain(",
        "crates/runtime/qip-kernel/tests/catalogue_hedge_candidates.rs",
        "fn a_book_failing_a_library_world_is_planned_a_hedge_from_the_committed_catalogue",
    ),
    (
        "attribution",
        "crates/runtime/qip-kernel/src/attribution.rs",
        "pub fn note_release(",
        "crates/runtime/qip-kernel/tests/model_tournament.rs",
        "fn a_filled_order_is_attributed_its_marked_pnl_under_all_seven_keys",
    ),
];

#[test]
fn every_asset_management_scope_item_names_a_seam_and_a_test_that_still_exist() {
    assert_eq!(
        ASSET_MANAGEMENT.len(),
        10,
        "premise: the requirement lists ten items"
    );
    for (item, seam_file, seam, test_file, test) in ASSET_MANAGEMENT {
        holds(seam_file, seam, item);
        holds(test_file, test, item);
    }
}

/// R12-MESH-1166: each Reflex-mesh scope item maps to a caller reached on the
/// committed deployed configuration. The earlier map holds each seam and test
/// to the tree; this holds each item to a caller the composition root runs on
/// the dev configuration, not a helper only a test calls.
///
/// The root's production code (above `#[cfg(test)]`) reads the market source
/// and listing register, opens the venue through `open_venue` (which applies
/// the register and seeds the book), spawns the peer link, and the scheduler
/// publishes `cell_offer` to that link every turn; the execution-node template
/// writes both environment variables; the committed tape and register exist.
///
/// Mutation: drop the `seed_venue_from_path(` call from `open_venue` and the
/// caller assertion fails; remove `port.try_publish(cell_offer(&self.cell,
/// now))` from the scheduler and the reservations caller fails.
#[test]
fn every_reflex_mesh_scope_item_maps_to_a_caller_reached_on_the_committed_deployed_configuration() {
    use qip_acceptance::price_inputs::code_above_the_tests;

    let root = qip_acceptance::repository_root();
    let production = |relative: &str| -> String {
        code_above_the_tests(&fs::read_to_string(root.join(relative)).expect("a source file"))
    };
    let main = production("backend/crates/apps/qip-edge-node/src/main.rs");
    let scheduler = production("backend/crates/apps/qip-edge-node/src/scheduler.rs");
    let template = fs::read_to_string(
        root.join("infrastructure/terraform/modules/execution-node/templates/startup.sh.tftpl"),
    )
    .expect("the startup template");

    // The root reaches every caller on the committed deployed configuration:
    // the configuration reads both variables, the venue is opened through
    // open_venue (register applied, tape seeded) and the link is spawned.
    for (what, needle) in [
        (
            "the market source variable is read at the root",
            "lookup(TAPE_VARIABLE)",
        ),
        (
            "the listing register variable is read at the root",
            "lookup(LISTING_REGISTER_VARIABLE)",
        ),
        (
            "the listing register is applied to the gateway",
            "ListingRegister::read_file(path)?",
        ),
        (
            "the committed tape seeds the simulated venue",
            "seed_venue_from_path(simulated, path, config.feed, started)?",
        ),
        (
            "the venue is opened through open_venue",
            "open_venue(&config, &choice, gateway_venue.clone(), started)?",
        ),
        (
            "the peer link is spawned at the root",
            "qip_peer_link::spawn(settings, Arc::clone(&clock))",
        ),
        (
            "the decision loop holds the peer port",
            "decisions = decisions.with_peers(port)",
        ),
    ] {
        assert!(
            main.contains(needle),
            "the committed deployed configuration no longer has {what}: `{needle}` is absent from main.rs's production code"
        );
    }
    assert!(
        scheduler.contains("port.try_publish(cell_offer(&self.cell, now))"),
        "the scheduler no longer publishes the cell's offer to the peer link"
    );
    for (what, line) in [
        ("the tape path", "QIP_VENUE_TAPE_PATH=${venue_tape_path}"),
        (
            "the listing register path",
            "QIP_LISTING_REGISTER_PATH=${listing_register_path}",
        ),
    ] {
        assert!(
            template.contains(line),
            "the execution-node template no longer writes {what} into node.env: `{line}` is absent"
        );
    }
    for relative in [
        "backend/crates/apps/qip-edge-node/fixtures/dev-venue-tape.jsonl",
        "data/edge/listing-register.json",
    ] {
        let path = root.join(relative);
        assert!(
            fs::metadata(&path).is_ok_and(|meta| meta.len() > 0),
            "the committed deployed configuration names {relative}, which is missing or empty"
        );
    }

    // Every scope item has a caller in the table, and every caller symbol is
    // in production code (or is the test-only map above it).
    let mut items: std::collections::BTreeSet<&str> =
        REFLEX_MESH_SCOPE.iter().map(|row| row.0).collect();
    for (item, caller_file, caller_symbol) in REFLEX_MESH_CALLERS {
        assert!(
            items.remove(item),
            "the caller map names `{item}`, which is not a Reflex-mesh scope item"
        );
        let source = production(caller_file);
        assert!(
            source.contains(caller_symbol),
            "scope item `{item}`: caller `{caller_symbol}` is no longer in {caller_file}'s production code"
        );
    }
    assert!(
        items.is_empty(),
        "these Reflex-mesh scope items map to no caller on the committed deployed configuration: {items:?}"
    );
}

/// The caller each Reflex-mesh scope item reaches on the committed deployed
/// configuration: (item, production file, call or symbol reached).
const REFLEX_MESH_CALLERS: [(&str, &str, &str); 5] = [
    (
        "peer exchange",
        "backend/crates/apps/qip-edge-node/src/main.rs",
        "qip_peer_link::spawn(settings, Arc::clone(&clock))",
    ),
    (
        "clock sync",
        "backend/crates/apps/qip-edge-node/src/main.rs",
        "qip_peer_link::spawn(settings, Arc::clone(&clock))",
    ),
    (
        "reservations",
        "backend/crates/apps/qip-edge-node/src/scheduler.rs",
        "port.try_publish(cell_offer(&self.cell, now))",
    ),
    (
        "opportunity epochs",
        "backend/crates/apps/qip-edge-node/src/scheduler.rs",
        "port.try_publish(cell_offer(&self.cell, now))",
    ),
    (
        "bounded-loss multi-leg sagas",
        "backend/crates/apps/qip-edge-node/src/main.rs",
        "qip_peer_link::spawn(settings, Arc::clone(&clock))",
    ),
];
