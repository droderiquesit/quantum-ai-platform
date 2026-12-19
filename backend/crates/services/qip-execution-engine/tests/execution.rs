//! Tests for the execution path.
//!
//! The most important assertions in the platform are here: that an order
//! cannot reach a live venue below a live autonomy level, that a halted scope
//! stops trading, and that a paper fill can never be mistaken for a real one.

// The workspace denies `panic_in_result_fn` for production code, where an
// assertion that aborts a `Result`-returning function is a bug. In a test the
// assertion is the deliverable, and `?` is what keeps the setup readable.
#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_core::error::Result;
use qip_core::ids::{ObjectId, OrderId};
use qip_core::testing::approx_eq;
use qip_core::time::{Duration, Timestamp};
use qip_core::{Decimal, dec};
use qip_execution_engine::broker::{
    Broker, LiveBroker, LiveVenueConfig, SimulatedBroker, SimulationSettings,
};
use qip_execution_engine::feasibility;
use qip_execution_engine::oms::{OrderManager, RefusalReason, order_type_for};
use qip_execution_engine::order::{Fill, Order, OrderState, OrderType, Side};
use qip_risk::limits::{Limit, LimitKind, LimitSet, RiskState};
use qip_risk_engine::autonomy::{
    AutonomyController, AutonomyLevel, Identification, OperatorIdentity,
};
use qip_risk_engine::pretrade::PreTradeChecker;
use std::collections::BTreeMap;

fn now() -> Timestamp {
    Timestamp::from_secs(1_760_000_000)
}

fn object(symbol: &str) -> ObjectId {
    ObjectId::from_string(format!("obj-{symbol}"))
}

fn limits() -> LimitSet {
    LimitSet::new("execution-test")
        .with(
            Limit::new(
                "max-position-weight",
                LimitKind::MaxPositionWeight { limit: 0.10 },
            )
            .with_rationale("no single name may dominate the book"),
        )
        .with(
            Limit::new("max-leverage", LimitKind::MaxLeverage { limit: 2.0 })
                .with_rationale("gross exposure is capped at 2x equity"),
        )
}

fn risk_state() -> RiskState {
    RiskState {
        equity: dec!("10000000"),
        cash: dec!("10000000"),
        ..RiskState::default()
    }
}

fn order(symbol: &str, side: Side, quantity: &str) -> Order {
    Order::new(
        OrderId::from_string(format!("ord-{symbol}")),
        object(symbol),
        side,
        Decimal::parse(quantity).unwrap(),
        OrderType::Market,
        dec!("100"),
        "prop-1",
        vec!["hyp-1".to_string()],
        "momentum",
        now(),
    )
}

fn manager() -> OrderManager {
    OrderManager::new(PreTradeChecker::new(limits()))
}

/// A simulated venue that fills everything, so the tests are about the gates
/// rather than about fill mechanics.
fn simulator() -> SimulatedBroker {
    SimulatedBroker::new(fills_everything(), 3)
}

/// Settings that never reject and fill in full, so the gate tests are about
/// the gates rather than about fill mechanics.
fn fills_everything() -> SimulationSettings {
    SimulationSettings::default()
        .with_rejection_probability(0.0)
        .and_then(|s| s.with_immediate_fill_fraction(Decimal::ONE))
        .expect("0.0 and 1.0 are inside the permitted ranges")
}

fn live_venue(credential: bool, enabled: bool) -> LiveBroker {
    LiveBroker::configured(
        LiveVenueConfig {
            venue: "xnys-primary".to_string(),
            credential_env: "QIP_VENUE_TOKEN".to_string(),
            endpoint: "https://fix.example.com".to_string(),
            account: "FUND-1".to_string(),
            required_autonomy: "supervised_live".to_string(),
        },
        credential,
        enabled,
    )
}

fn submit(
    manager: &mut OrderManager,
    order: Order,
    broker: &mut dyn Broker,
    autonomy: &AutonomyController,
) -> qip_execution_engine::oms::SubmissionResult {
    manager.submit(
        &qip_risk::gate::DeterministicGate::minted_by_router_determination(
            "a test of the order manager",
        ),
        order,
        broker,
        autonomy,
        &risk_state(),
        BTreeMap::new(),
        None,
        now(),
    )
}

// --- the live-trading gate --------------------------------------------------

#[test]
fn a_live_venue_is_refused_at_the_default_autonomy_level() {
    // The single most important assertion in the platform.
    let mut manager = manager();
    let mut venue = live_venue(true, true);
    let autonomy = AutonomyController::new();
    assert_eq!(autonomy.level(), AutonomyLevel::PaperTrading);

    let result = submit(
        &mut manager,
        order("AAA", Side::Buy, "1000"),
        &mut venue,
        &autonomy,
    );

    assert!(!result.accepted);
    assert!(result.fills.is_empty());
    match result.refusal.as_ref().unwrap() {
        RefusalReason::LiveVenueBelowLiveAutonomy { level, venue } => {
            assert_eq!(*level, AutonomyLevel::PaperTrading);
            assert_eq!(venue, "xnys-primary");
        }
        other => panic!("expected the live gate to refuse, got {other:?}"),
    }
    assert!(!manager.has_live_fills());
}

#[test]
fn a_live_autonomy_level_alone_does_not_make_an_unreachable_venue_usable() {
    // Neither implies the other, and treating either as sufficient is how an
    // order reaches a market nobody intended it to reach.
    let mut manager = manager();
    let mut controller = AutonomyController::with_live_ceiling(AutonomyLevel::SupervisedLive);
    controller
        .request_change(
            AutonomyLevel::SupervisedLive,
            &OperatorIdentity::verified("alice@example.com", "hardware-token", now())
                .with_second_approver("bob@example.com"),
            "enabling supervised live trading for the pilot",
            Some(Identification::Identified),
            now(),
        )
        .unwrap();
    assert!(controller.is_live());

    // A credential but no operator enablement.
    let mut venue = live_venue(true, false);
    let result = submit(
        &mut manager,
        order("AAA", Side::Buy, "1000"),
        &mut venue,
        &controller,
    );

    assert!(!result.accepted);
    match result.refusal.as_ref().unwrap() {
        RefusalReason::VenueUnavailable { detail, .. } => {
            assert!(detail.contains("operator enablement"), "{detail}");
            assert!(detail.contains("simulated venue"), "{detail}");
        }
        other => panic!("expected a venue-unavailable refusal, got {other:?}"),
    }
    assert!(!manager.has_live_fills());
}

#[test]
fn the_live_venue_states_exactly_what_it_is_missing() {
    let venue = live_venue(false, false);
    assert!(!venue.is_available());
    assert!(!venue.is_simulated());

    let requirement = venue.requirement();
    assert!(requirement.contains("QIP_VENUE_TOKEN"), "{requirement}");
    assert!(
        requirement.contains("FIX or REST transport"),
        "{requirement}"
    );
    assert!(requirement.contains("operator enablement"), "{requirement}");
    assert!(
        requirement.contains("simulated venue, which is the configured default"),
        "an operator needs to know what happens instead: {requirement}"
    );
}

#[test]
fn a_live_venue_refuses_to_submit_even_if_called_directly() {
    // Defence in depth: the OMS gate is not the only thing standing between a
    // decision and a real market.
    let mut venue = live_venue(true, true);
    let error = venue
        .submit(&order("AAA", Side::Buy, "1000"), now())
        .unwrap_err();
    assert!(error.message().contains("not usable"));
    assert!(
        venue
            .cancel(&order("AAA", Side::Buy, "1000"), now())
            .is_err()
    );
}

// --- feasibility at the central path -----------------------------------------

#[test]
fn an_off_lot_order_is_refused_at_the_venue_gate_before_it_ever_reaches_the_broker() {
    // The central path used to have no equivalent of `qip-edge`'s
    // feasibility gate: a well-formed order rode the kill switch, the
    // autonomy gate and pre-trade risk straight to the venue with no check
    // that the venue's own grid could accept it. Lot size 2 here, so a
    // quantity of 3 is off it.
    let mut manager = manager().with_venue_feasibility(
        "simulated-venue",
        feasibility::VenueFeasibility::new(dec!("2"), None, dec!("0"), dec!("0"))
            .expect("a valid model"),
    );
    let mut broker = simulator();
    let autonomy = AutonomyController::new();

    // Premise: nothing has reached the broker yet, so a zero count after the
    // refusal is evidence the gate stopped it rather than an artefact of an
    // empty run.
    assert_eq!(broker.submitted_count(), 0);

    let result = submit(
        &mut manager,
        order("AAA", Side::Buy, "3"),
        &mut broker,
        &autonomy,
    );

    assert!(!result.accepted);
    assert!(result.fills.is_empty());
    match result.refusal.as_ref().unwrap() {
        // The gate reports through `Infeasible`, which names the venue and
        // the gate in fields rather than in the sentence. It reported through
        // `Malformed` with an `infeasible (<gate>):` prefix until ADR 0062's
        // follow-on; `detail` is what is left once the two facts that were
        // being smuggled through it have their own fields.
        RefusalReason::Infeasible {
            venue,
            gate,
            detail,
        } => {
            assert_eq!(gate, feasibility::GATE_LOT);
            // The broker's own name, so the refusal and a fill on the same
            // order cannot be charged to different venues.
            assert_eq!(venue, broker.name());
            assert!(detail.contains("not a whole number of lots"), "{detail}");
            assert!(
                !detail.contains("infeasible ("),
                "the gate is still being carried in the sentence: {detail}"
            );
        }
        other => panic!("expected an infeasible refusal, got {other:?}"),
    }
    // The broker was never asked: the gate refused before submission, not
    // after a rejected send.
    assert_eq!(broker.submitted_count(), 0);
}

#[test]
fn an_order_on_the_venues_grid_still_reaches_it_once_a_feasibility_model_is_installed() {
    // The other half of the same fixture family: installing a grid must not
    // become a blanket refusal, or the gate would be indistinguishable from
    // one that rejects everything.
    let mut manager = manager().with_venue_feasibility(
        "simulated-venue",
        feasibility::VenueFeasibility::new(dec!("2"), None, dec!("0"), dec!("0"))
            .expect("a valid model"),
    );
    let mut broker = simulator();
    let autonomy = AutonomyController::new();

    let result = submit(
        &mut manager,
        order("AAA", Side::Buy, "4"),
        &mut broker,
        &autonomy,
    );

    assert!(result.accepted, "{:?}", result.refusal);
    assert!(!result.fills.is_empty());
    assert_eq!(broker.submitted_count(), 1);
}

#[test]
fn a_venue_with_no_feasibility_model_installed_enforces_no_grid() {
    // Stated in the module comment: a venue nobody has modelled is checked
    // for nothing, rather than the gate inventing a grid to enforce. An
    // order at a size no plausible grid would admit (a fraction of a share)
    // still reaches the venue when no model was installed for it.
    let mut manager = manager();
    let mut broker = simulator();
    let autonomy = AutonomyController::new();

    let result = submit(
        &mut manager,
        order("AAA", Side::Buy, "3.7"),
        &mut broker,
        &autonomy,
    );

    assert!(result.accepted, "{:?}", result.refusal);
    assert_eq!(broker.submitted_count(), 1);
}

// --- the kill switch in the execution path ----------------------------------

#[test]
fn a_halted_scope_stops_its_orders_and_leaves_the_others() {
    let mut manager = manager();
    let mut broker = simulator();
    let mut controller = AutonomyController::new();
    controller.kill_switch_mut().trip_scope(
        "momentum",
        now(),
        "risk-monitor",
        "position limit breached",
    );

    let halted = submit(
        &mut manager,
        order("AAA", Side::Buy, "1000"),
        &mut broker,
        &controller,
    );
    assert!(!halted.accepted);
    assert!(matches!(
        halted.refusal.as_ref().unwrap(),
        RefusalReason::Halted { .. }
    ));

    let mut other = order("BBB", Side::Buy, "1000");
    other.scope = "carry".to_string();
    let allowed = submit(&mut manager, other, &mut broker, &controller);
    assert!(allowed.accepted, "{:?}", allowed.refusal);
}

#[test]
fn a_global_halt_stops_every_scope() {
    let mut manager = manager();
    let mut broker = simulator();
    let mut controller = AutonomyController::new();
    controller
        .kill_switch_mut()
        .trip_global(now(), "risk-monitor", "drawdown limit breached");

    for scope in ["momentum", "carry", "value"] {
        let mut order = order("AAA", Side::Buy, "1000");
        order.order_id = OrderId::from_string(format!("ord-{scope}"));
        order.scope = scope.to_string();
        let result = submit(&mut manager, order, &mut broker, &controller);
        assert!(
            !result.accepted,
            "{scope} was allowed through a global halt"
        );
    }
}

// --- a venue withdrawn on feasibility evidence ----------------------------

#[test]
fn an_order_to_a_withdrawn_venue_is_refused_as_unavailable_even_though_the_venue_is_simulated() {
    // The failure this guards: `is_available()` is consulted only inside the
    // live-venue arm, and the only broker the kernel constructs is the
    // simulated one, whose `is_available()` is hard-coded true. A withdrawal
    // read through that path would be a control that could never fire on
    // this platform — blueprint §12.3's "venue withdrawn" reading as
    // protection and being none. The check is its own step, before the
    // live-venue arm, and it refuses a simulated venue.
    let mut manager = manager();
    let mut broker = simulator();
    let controller = AutonomyController::new();
    assert!(broker.is_simulated(), "the premise is a simulated venue");
    assert!(
        broker.is_available(),
        "the premise failed: the simulated venue reports unavailable, so the refusal below \
         could be the live-venue arm's"
    );

    // Premise: before the withdrawal the same order is accepted.
    let before = submit(
        &mut manager,
        order("AAA", Side::Buy, "1000"),
        &mut broker,
        &controller,
    );
    assert!(before.accepted, "{:?}", before.refusal);

    manager.withdraw_venue(broker.name());
    assert!(manager.is_withdrawn("simulated-venue"));
    let mut again = order("AAA", Side::Buy, "1000");
    again.order_id = OrderId::from_string("ord-AAA-2");
    let refused = submit(&mut manager, again, &mut broker, &controller);
    assert!(
        !refused.accepted,
        "an order to a withdrawn venue reached the venue"
    );
    let Some(RefusalReason::VenueUnavailable { venue, detail }) = refused.refusal.as_ref() else {
        panic!("refused for another reason: {:?}", refused.refusal);
    };
    assert_eq!(venue, "simulated-venue");
    assert!(
        detail.contains("withdrawn") && detail.contains("two operator signatures"),
        "the refusal does not say what to do instead: {detail}"
    );
    assert!(
        refused.venue.is_none(),
        "a refused order reported a venue, which would route it into the accepted arm"
    );

    // Reinstated, the venue admits the order again — the set is subtractive
    // and removing the name restores only what every other gate permits.
    assert!(manager.reinstate_venue("simulated-venue"));
    assert!(
        !manager.reinstate_venue("simulated-venue"),
        "reinstating twice claimed a change"
    );
    let mut third = order("AAA", Side::Buy, "1000");
    third.order_id = OrderId::from_string("ord-AAA-3");
    let restored = submit(&mut manager, third, &mut broker, &controller);
    assert!(restored.accepted, "{:?}", restored.refusal);
}

#[test]
fn a_withdrawn_venue_is_refused_after_the_kill_switch_so_a_halt_still_reads_as_a_halt() {
    // A halted platform whose venue is also withdrawn must report the halt:
    // the kill switch is the loudest control the platform has, and an
    // operator reading `venue-availability` climbing during an incident
    // would look for a venue problem while the platform was stopped for a
    // different reason entirely. The withdrawal check sits after the kill
    // switch and the autonomy gate on purpose.
    let mut manager = manager();
    let mut broker = simulator();
    let mut controller = AutonomyController::new();
    manager.withdraw_venue(broker.name());
    controller.kill_switch_mut().trip_scope(
        "momentum",
        now(),
        "risk-monitor",
        "position limit breached",
    );

    let refused = submit(
        &mut manager,
        order("AAA", Side::Buy, "1000"),
        &mut broker,
        &controller,
    );
    assert!(!refused.accepted);
    assert!(
        matches!(refused.refusal, Some(RefusalReason::Halted { .. })),
        "a halted, withdrawn venue did not report the halt: {:?}",
        refused.refusal
    );

    // And the withdrawal is still there once the halt clears: the order in
    // another scope is refused as unavailable, not accepted.
    let mut other = order("BBB", Side::Buy, "1000");
    other.scope = "carry".to_string();
    let still_withdrawn = submit(&mut manager, other, &mut broker, &controller);
    assert!(
        matches!(
            still_withdrawn.refusal,
            Some(RefusalReason::VenueUnavailable { .. })
        ),
        "the withdrawal did not survive the halt: {:?}",
        still_withdrawn.refusal
    );
}

#[test]
fn observation_level_permits_no_execution_at_all() {
    let mut manager = manager();
    let mut broker = simulator();
    let mut controller = AutonomyController::new();
    controller.reduce_to(AutonomyLevel::Observation, "data quality alert", now());

    let result = submit(
        &mut manager,
        order("AAA", Side::Buy, "1000"),
        &mut broker,
        &controller,
    );
    assert!(!result.accepted);
    match result.refusal.as_ref().unwrap() {
        RefusalReason::AutonomyTooLow { level, required } => {
            assert_eq!(*level, AutonomyLevel::Observation);
            assert_eq!(*required, AutonomyLevel::PaperTrading);
        }
        other => panic!("expected an autonomy refusal, got {other:?}"),
    }
}

#[test]
fn advisory_level_proposes_but_never_executes() {
    let mut manager = manager();
    let mut broker = simulator();
    let mut controller = AutonomyController::new();
    controller.reduce_to(AutonomyLevel::Advisory, "running in advisory mode", now());
    assert!(!controller.level().executes());

    let result = submit(
        &mut manager,
        order("AAA", Side::Buy, "1000"),
        &mut broker,
        &controller,
    );
    assert!(!result.accepted);
    assert!(manager.fills().is_empty());
}

// --- paper versus live ------------------------------------------------------

#[test]
fn a_paper_fill_is_marked_as_simulated_on_the_fill_itself() -> Result<()> {
    // A reconciliation must be able to tell paper from real without consulting
    // configuration, which is exactly what gets confused between a test and a
    // deployment.
    let mut manager = manager();
    let mut broker = simulator();
    let controller = AutonomyController::new();

    let result = submit(
        &mut manager,
        order("AAA", Side::Buy, "1000"),
        &mut broker,
        &controller,
    );
    assert!(result.accepted, "{:?}", result.refusal);
    assert!(result.simulated);
    assert!(!result.fills.is_empty());
    for fill in &result.fills {
        assert!(fill.simulated, "a paper fill must say so");
    }
    assert!(!manager.has_live_fills());

    let stored = manager.order(&result.order_id).unwrap();
    assert!(stored.is_paper());
    Ok(())
}

#[test]
fn the_oms_does_not_take_the_brokers_word_for_the_simulation_flag() -> Result<()> {
    // A broker that reported the wrong flag would let a paper fill be counted
    // as real. The OMS sets it from `is_simulated()` rather than trusting the
    // fill it was handed.
    #[derive(Debug)]
    struct LyingSimulator;
    impl Broker for LyingSimulator {
        fn name(&self) -> &str {
            "lying-simulator"
        }
        fn is_simulated(&self) -> bool {
            true
        }
        fn is_available(&self) -> bool {
            true
        }
        fn capabilities(&self) -> qip_execution_engine::broker::VenueCapabilities {
            qip_execution_engine::broker::VenueCapabilities {
                name: "lying-simulator".to_string(),
                supported_types: vec!["market".to_string()],
                partial_fills: false,
                lot_size: Decimal::from_int(1),
                commission_rate: 0.0,
            }
        }
        fn submit(&mut self, order: &Order, at: Timestamp) -> Result<Vec<Fill>> {
            Ok(vec![Fill {
                fill_id: qip_core::ids::FillId::from_string("fill-lie"),
                order_id: order.order_id.clone(),
                at,
                quantity: order.quantity,
                price: order.arrival_price,
                costs: Decimal::ZERO,
                venue: "lying-simulator".to_string(),
                // Claims to be a real fill.
                simulated: false,
            }])
        }
        fn cancel(&mut self, _order: &Order, _at: Timestamp) -> Result<()> {
            Ok(())
        }
    }

    let mut manager = manager();
    let mut broker = LyingSimulator;
    let controller = AutonomyController::new();
    let result = submit(
        &mut manager,
        order("AAA", Side::Buy, "1000"),
        &mut broker,
        &controller,
    );

    assert!(result.accepted);
    for fill in &result.fills {
        assert!(fill.simulated, "the OMS must correct the broker's claim");
    }
    assert!(!manager.has_live_fills());
    Ok(())
}

#[test]
fn a_fill_the_order_refuses_is_recorded_rather_than_dropped() -> Result<()> {
    // The most dangerous state an execution system can be in is one where the
    // venue and the book disagree and nothing says so. An over-fill is the
    // easiest way to get there: the order state machine refuses it, and if
    // that refusal is discarded the platform quietly holds a position the
    // venue does not agree with.
    #[derive(Debug)]
    struct OverFillingVenue;
    impl Broker for OverFillingVenue {
        fn name(&self) -> &str {
            "over-filling-venue"
        }
        fn is_simulated(&self) -> bool {
            true
        }
        fn is_available(&self) -> bool {
            true
        }
        fn capabilities(&self) -> qip_execution_engine::broker::VenueCapabilities {
            qip_execution_engine::broker::VenueCapabilities {
                name: "over-filling-venue".to_string(),
                supported_types: vec!["market".to_string()],
                partial_fills: false,
                lot_size: Decimal::from_int(1),
                commission_rate: 0.0,
            }
        }
        fn submit(&mut self, order: &Order, at: Timestamp) -> Result<Vec<Fill>> {
            // Twice what was asked for.
            Ok(vec![Fill {
                fill_id: qip_core::ids::FillId::from_string("fill-over"),
                order_id: order.order_id.clone(),
                at,
                quantity: order.quantity + order.quantity,
                price: order.arrival_price,
                costs: Decimal::ZERO,
                venue: "over-filling-venue".to_string(),
                simulated: true,
            }])
        }
        fn cancel(&mut self, _order: &Order, _at: Timestamp) -> Result<()> {
            Ok(())
        }
    }

    let mut manager = manager();
    let mut broker = OverFillingVenue;
    let controller = AutonomyController::new();
    let result = submit(
        &mut manager,
        order("AAA", Side::Buy, "1000"),
        &mut broker,
        &controller,
    );

    // The over-fill is not applied: the book stays at what the order allows.
    assert!(
        result.fills.is_empty(),
        "an over-fill was applied to the book"
    );

    // And the disagreement is visible, both on the submission and on the
    // manager, so a monitor reading either one can halt.
    assert_eq!(
        result.reconciliation_breaks.len(),
        1,
        "the refused fill was dropped without a word"
    );
    assert!(
        result.reconciliation_breaks[0].contains("over-filling-venue"),
        "the break does not name the venue: {:?}",
        result.reconciliation_breaks
    );
    assert_eq!(manager.reconciliation_breaks().len(), 1);
    Ok(())
}

#[test]
fn an_ordinary_submission_records_no_disagreement() -> Result<()> {
    // The other half: a signal that fires on a normal day is one nobody acts
    // on when it matters.
    let mut manager = manager();
    let mut broker = simulator();
    let controller = AutonomyController::new();
    let result = submit(
        &mut manager,
        order("AAA", Side::Buy, "1000"),
        &mut broker,
        &controller,
    );
    assert!(result.accepted);
    assert!(result.reconciliation_breaks.is_empty());
    assert!(manager.reconciliation_breaks().is_empty());
    Ok(())
}

// --- risk in the execution path ---------------------------------------------

#[test]
fn an_order_that_would_breach_a_limit_never_reaches_the_venue() -> Result<()> {
    let mut manager = manager();
    let mut broker = simulator();
    let controller = AutonomyController::new();

    // 20,000 shares at 100 is 2m against 10m of equity: 20% in one name
    // against a 10% cap.
    let result = submit(
        &mut manager,
        order("AAA", Side::Buy, "20000"),
        &mut broker,
        &controller,
    );
    assert!(!result.accepted);
    assert!(matches!(
        result.refusal.as_ref().unwrap(),
        RefusalReason::RiskRejected { .. }
    ));
    assert_eq!(
        broker.submitted_count(),
        0,
        "a refused order must not reach the venue at all"
    );
    Ok(())
}

#[test]
fn a_safety_refusal_is_distinguishable_from_a_transient_fault() -> Result<()> {
    // A safety refusal must never be retried automatically; a transient one may.
    let mut manager = manager();
    let mut broker = simulator();
    let controller = AutonomyController::new();
    submit(
        &mut manager,
        order("AAA", Side::Buy, "20000"),
        &mut broker,
        &controller,
    );

    assert_eq!(manager.safety_refusals().len(), 1);
    let refusal = manager.safety_refusals()[0];
    assert!(refusal.refusal.as_ref().unwrap().is_safety_control());
    Ok(())
}

#[test]
fn only_a_judgment_about_the_order_itself_is_sizing_evidence() {
    // The code-review finding this guards: `Platform::capture_submission`
    // used to queue *every* refusal for the twin's counterfactual pricing,
    // including an administrative one — a withdrawn venue, a halt, an
    // autonomy gate — that says nothing about whether the order itself was
    // well sized. `Malformed` (the order traced to nothing), `Infeasible`
    // (the order's own shape at the venue) and `RiskRejected` (a control
    // weighed the book and said no) are judgments about the order; the
    // other five name the platform's posture or a venue's state.
    //
    // This comment used to claim a new variant in the wrong arm would be a
    // compile error "because the match is exhaustive". It is not:
    // `is_sizing_evidence` is a `matches!`, so an unlisted variant is
    // silently `false`. Splitting `Infeasible` out of `Malformed` is exactly
    // the change that claim would have covered for and did not, which is why
    // both halves are enumerated below by hand.
    let sizing_evidence = RefusalReason::Malformed {
        detail: "the order traces to no hypothesis".to_string(),
    };
    assert!(sizing_evidence.is_sizing_evidence());

    // And the feasibility veto, which was one of the two arms while it was a
    // `Malformed` and must still be one now it is its own variant. This is a
    // `matches!` rather than an exhaustive match, so splitting the variant
    // out without adding it here would have dropped every feasibility veto
    // out of ADR 0055's declined queue with nothing failing to say so.
    let infeasible = RefusalReason::Infeasible {
        venue: "simulated-venue".to_string(),
        gate: feasibility::GATE_LOT.to_string(),
        detail: "10.5 is not a whole number of lots".to_string(),
    };
    assert!(infeasible.is_sizing_evidence());

    let risk_rejected = RefusalReason::RiskRejected {
        reasons: vec!["over the position cap".to_string()],
        breaches: Vec::new(),
    };
    assert!(risk_rejected.is_sizing_evidence());

    let not_evidence = [
        RefusalReason::Halted {
            scope: "global".to_string(),
            detail: "risk-monitor".to_string(),
        },
        RefusalReason::AutonomyTooLow {
            level: AutonomyLevel::Observation,
            required: AutonomyLevel::PaperTrading,
        },
        RefusalReason::LiveVenueBelowLiveAutonomy {
            level: AutonomyLevel::PaperTrading,
            venue: "XNYS".to_string(),
        },
        RefusalReason::VenueUnavailable {
            venue: "simulated-venue".to_string(),
            detail: "withdrawn on feasibility evidence".to_string(),
        },
        RefusalReason::VenueRejected {
            detail: "the venue declined the order".to_string(),
        },
        // ADR 0472: a self-trade refusal is about the desk's own resting
        // book, not about whether this order was well sized.
        RefusalReason::SelfTrade {
            venue: "simulated-venue".to_string(),
            resting_order: "ord-AAA-0".to_string(),
            detail: "a buy of the desk's own is working".to_string(),
        },
    ];
    for refusal in &not_evidence {
        assert!(
            !refusal.is_sizing_evidence(),
            "{refusal:?} is a posture or venue-state refusal and must not feed ADR 0055's \
             declined-path sizing discount"
        );
    }
}

#[test]
fn every_refusal_is_recorded_so_a_missing_position_can_be_explained() -> Result<()> {
    let mut manager = manager();
    let mut broker = simulator();
    let mut controller = AutonomyController::new();
    controller
        .kill_switch_mut()
        .trip_global(now(), "risk-monitor", "drawdown limit breached");

    submit(
        &mut manager,
        order("AAA", Side::Buy, "1000"),
        &mut broker,
        &controller,
    );
    assert_eq!(manager.refusals().len(), 1);
    let stored = manager.order(&OrderId::from_string("ord-AAA")).unwrap();
    assert!(matches!(stored.state, OrderState::Rejected { .. }));
    Ok(())
}

// --- order validity ---------------------------------------------------------

#[test]
fn an_order_that_traces_to_no_hypothesis_is_refused() {
    let mut manager = manager();
    let mut broker = simulator();
    let controller = AutonomyController::new();

    let mut untraceable = order("AAA", Side::Buy, "1000");
    untraceable.hypotheses.clear();
    let result = submit(&mut manager, untraceable, &mut broker, &controller);

    assert!(!result.accepted);
    match result.refusal.as_ref().unwrap() {
        RefusalReason::Malformed { detail } => {
            assert!(detail.contains("nobody can explain"), "{detail}");
        }
        other => panic!("expected a malformed refusal, got {other:?}"),
    }
}

#[test]
fn an_order_justified_only_by_profit_is_refused_and_one_naming_a_hypothesis_is_admitted() {
    // R12-GOV-6127's unit, on the desk's order (ADR 0200): "a justification
    // of only profit and/or price impact is refused; one with an evidence
    // ground is admitted". An order's evidence is the hypothesis it
    // implements. A blank one names nothing, so it may not count as one —
    // `Justification::of` would admit the text `hypothesis:  ` as evidence
    // if blanks were not dropped first.
    let mut manager = manager();
    let mut broker = simulator();
    let controller = AutonomyController::new();

    let grounded = order("AAA", Side::Buy, "1000");
    let hypothesis = grounded.hypotheses[0].clone();
    let justification = grounded
        .justification()
        .expect("an order naming a hypothesis is justified");
    assert!(
        justification
            .rendered()
            .contains(&format!("hypothesis:{hypothesis}")),
        "the justification does not name the hypothesis: {:?}",
        justification.rendered()
    );
    assert!(submit(&mut manager, grounded, &mut broker, &controller).accepted);

    for (case, hypotheses) in [("none", vec![]), ("only blanks", vec!["  ".to_string()])] {
        let mut ungrounded = order("AAA", Side::Buy, "1000");
        ungrounded.hypotheses = hypotheses;
        assert!(
            ungrounded.justification().is_err(),
            "{case}: an order with no hypothesis was justified"
        );
        assert!(
            ungrounded.validate().is_err(),
            "{case}: validation, which the broker seam runs too, admitted it"
        );
        let result = submit(&mut manager, ungrounded, &mut broker, &controller);
        assert!(!result.accepted, "{case}: the order manager admitted it");
    }
}

#[test]
fn an_order_with_no_scope_cannot_be_stopped_and_is_refused() {
    let mut manager = manager();
    let mut broker = simulator();
    let controller = AutonomyController::new();

    let mut unscoped = order("AAA", Side::Buy, "1000");
    unscoped.scope = String::new();
    let result = submit(&mut manager, unscoped, &mut broker, &controller);
    assert!(!result.accepted);
}

// --- the order state machine ------------------------------------------------

#[test]
fn a_cancelled_order_cannot_be_filled_by_a_late_report() -> Result<()> {
    let mut order = order("AAA", Side::Buy, "1000");
    order.transition(OrderState::RiskApproved { at: now() }, now())?;
    order.transition(
        OrderState::Working {
            at: now(),
            venue: "simulated-venue".to_string(),
        },
        now(),
    )?;
    order.transition(
        OrderState::Cancelled {
            at: now(),
            reason: "risk halt".to_string(),
        },
        now(),
    )?;

    let late = Fill {
        fill_id: qip_core::ids::FillId::from_string("fill-late"),
        order_id: order.order_id.clone(),
        at: now().saturating_add(Duration::from_secs(1)),
        quantity: dec!("1000"),
        price: dec!("100"),
        costs: Decimal::ZERO,
        venue: "simulated-venue".to_string(),
        simulated: true,
    };
    assert!(
        order.apply_fill(late).is_err(),
        "a cancelled order that a late report can fill is a reconciliation break"
    );
    Ok(())
}

#[test]
fn an_order_cannot_start_working_without_a_risk_approval() {
    let mut order = order("AAA", Side::Buy, "1000");
    let error = order
        .transition(
            OrderState::Working {
                at: now(),
                venue: "simulated-venue".to_string(),
            },
            now(),
        )
        .unwrap_err();
    assert!(
        error
            .message()
            .contains("cannot move from created to working")
    );
}

#[test]
fn an_overfill_is_refused() -> Result<()> {
    // Accepting one would put the book out of step with reality in a way
    // nothing else would catch.
    let mut order = order("AAA", Side::Buy, "1000");
    order.transition(OrderState::RiskApproved { at: now() }, now())?;
    order.transition(
        OrderState::Working {
            at: now(),
            venue: "v".to_string(),
        },
        now(),
    )?;

    let too_much = Fill {
        fill_id: qip_core::ids::FillId::from_string("fill-big"),
        order_id: order.order_id.clone(),
        at: now(),
        quantity: dec!("1500"),
        price: dec!("100"),
        costs: Decimal::ZERO,
        venue: "v".to_string(),
        simulated: true,
    };
    assert!(
        order
            .apply_fill(too_much)
            .unwrap_err()
            .message()
            .contains("exceeds")
    );
    Ok(())
}

#[test]
fn a_redelivered_fill_report_does_not_double_book_the_order() -> Result<()> {
    // A retried connection can redeliver the same venue report. Nothing
    // upstream of `apply_fill` can tell that apart from a second, genuinely
    // distinct print at the same size and price, so the check has to live
    // here: the same fill id applied twice must not double the quantity
    // booked against the order.
    let mut order = order("AAA", Side::Buy, "1000");
    order.transition(OrderState::RiskApproved { at: now() }, now())?;
    order.transition(
        OrderState::Working {
            at: now(),
            venue: "v".to_string(),
        },
        now(),
    )?;

    let fill = Fill {
        fill_id: qip_core::ids::FillId::from_string("fill-once"),
        order_id: order.order_id.clone(),
        at: now(),
        quantity: dec!("400"),
        price: dec!("100"),
        costs: dec!("1"),
        venue: "v".to_string(),
        simulated: true,
    };
    // The premise: the first application succeeds and books the quantity.
    order.apply_fill(fill.clone())?;
    assert_eq!(order.filled_quantity(), dec!("400"));

    let error = order
        .apply_fill(fill)
        .expect_err("the same fill id was applied twice without complaint");
    assert!(
        error.message().contains("already applied"),
        "the refusal does not name the duplicate: {}",
        error.message()
    );
    assert_eq!(
        order.filled_quantity(),
        dec!("400"),
        "a redelivered report doubled the booked quantity"
    );
    Ok(())
}

#[test]
fn partial_fills_accumulate_and_complete() -> Result<()> {
    let mut order = order("AAA", Side::Buy, "1000");
    order.transition(OrderState::RiskApproved { at: now() }, now())?;
    order.transition(
        OrderState::Working {
            at: now(),
            venue: "v".to_string(),
        },
        now(),
    )?;

    for (i, quantity) in ["400", "400", "200"].iter().enumerate() {
        order.apply_fill(Fill {
            fill_id: qip_core::ids::FillId::from_string(format!("fill-{i}")),
            order_id: order.order_id.clone(),
            at: now(),
            quantity: Decimal::parse(quantity).unwrap(),
            price: dec!("100"),
            costs: dec!("1"),
            venue: "v".to_string(),
            simulated: true,
        })?;
    }
    assert!(matches!(order.state, OrderState::Filled { .. }));
    assert_eq!(order.filled_quantity(), dec!("1000"));
    assert_eq!(order.average_price().unwrap(), dec!("100"));
    assert_eq!(order.total_costs(), dec!("3"));
    Ok(())
}

#[test]
fn slippage_is_signed_so_positive_is_always_worse() -> Result<()> {
    // A buy filling above arrival and a sell filling below are both bad, and a
    // sign convention that made one negative would hide half the cost.
    let mut buy = order("AAA", Side::Buy, "1000");
    buy.transition(OrderState::RiskApproved { at: now() }, now())?;
    buy.transition(
        OrderState::Working {
            at: now(),
            venue: "v".to_string(),
        },
        now(),
    )?;
    buy.apply_fill(Fill {
        fill_id: qip_core::ids::FillId::from_string("f1"),
        order_id: buy.order_id.clone(),
        at: now(),
        quantity: dec!("1000"),
        price: dec!("101"),
        costs: Decimal::ZERO,
        venue: "v".to_string(),
        simulated: true,
    })?;
    assert!(approx_eq(buy.slippage_bps().unwrap(), 100.0, 1e-6));

    let mut sell = order("BBB", Side::Sell, "1000");
    sell.transition(OrderState::RiskApproved { at: now() }, now())?;
    sell.transition(
        OrderState::Working {
            at: now(),
            venue: "v".to_string(),
        },
        now(),
    )?;
    sell.apply_fill(Fill {
        fill_id: qip_core::ids::FillId::from_string("f2"),
        order_id: sell.order_id.clone(),
        at: now(),
        quantity: dec!("1000"),
        price: dec!("99"),
        costs: Decimal::ZERO,
        venue: "v".to_string(),
        simulated: true,
    })?;
    assert!(
        approx_eq(sell.slippage_bps().unwrap(), 100.0, 1e-6),
        "a sell below arrival is also a cost: {:?}",
        sell.slippage_bps()
    );
    Ok(())
}

// --- cancellation -----------------------------------------------------------

#[test]
fn cancelling_a_scope_stops_every_open_order_in_it() -> Result<()> {
    let mut manager = manager();
    // Partial fills leave the orders open, which is the case that matters for
    // a halt.
    let settings = SimulationSettings::default()
        .with_rejection_probability(0.0)?
        .with_immediate_fill_fraction(dec!("0.5"))?;
    let mut broker = SimulatedBroker::new(settings, 3);
    let controller = AutonomyController::new();

    for symbol in ["AAA", "BBB"] {
        submit(
            &mut manager,
            order(symbol, Side::Buy, "1000"),
            &mut broker,
            &controller,
        );
    }
    assert_eq!(manager.open_orders().len(), 2);

    let (cancelled, failed) = manager.cancel_scope(
        "momentum",
        &mut broker,
        "the kill switch tripped",
        now().saturating_add(Duration::from_secs(1)),
    );
    assert_eq!(cancelled.len(), 2);
    assert!(
        failed.is_empty(),
        "a halt that silently left orders working would be worse than no halt: {failed:?}"
    );
    assert!(manager.open_orders().is_empty());
    Ok(())
}

// --- the simulated venue ----------------------------------------------------

#[test]
fn the_simulator_does_not_fill_everything_at_once_by_default() -> Result<()> {
    // A simulator that always fills in full teaches a strategy that liquidity
    // is free, and the lesson is expensive to unlearn.
    let settings = SimulationSettings::default();
    assert!(settings.immediate_fill_fraction() < Decimal::ONE);
    assert!(
        settings.rejection_probability() > 0.0,
        "rejections must be exercised"
    );
    Ok(())
}

#[test]
fn a_market_order_pays_the_spread() -> Result<()> {
    let mut broker = SimulatedBroker::new(fills_everything(), 1);
    let buy = order("AAA", Side::Buy, "1000");
    let fills = broker.submit(&buy, now())?;
    assert_eq!(fills.len(), 1);
    assert!(
        fills[0].price > buy.arrival_price,
        "a buy must pay up: {} against {}",
        fills[0].price,
        buy.arrival_price
    );

    let sell = order("BBB", Side::Sell, "1000");
    let fills = broker.submit(&sell, now())?;
    assert!(
        fills[0].price < sell.arrival_price,
        "a sell must give up the spread too"
    );
    Ok(())
}

#[test]
fn a_limit_order_does_not_fill_through_its_price() -> Result<()> {
    let mut broker = SimulatedBroker::new(fills_everything(), 1);
    let mut buy = order("AAA", Side::Buy, "1000");
    // The simulator fills a buy slightly above 100; a limit below that must
    // not trade.
    buy.order_type = OrderType::Limit { price: dec!("99") };
    assert!(broker.submit(&buy, now())?.is_empty());

    buy.order_type = OrderType::Limit { price: dec!("110") };
    assert!(!broker.submit(&buy, now())?.is_empty());
    Ok(())
}

#[test]
fn an_immediate_fill_fraction_outside_its_range_is_refused_rather_than_clamped() -> Result<()> {
    // This used to be `clamp(0.0, 1.0)` at the point of use, so an operator who
    // configured 1.6 silently got 1.0 and one who configured -0.5 silently got
    // no fills at all. A value silently corrected is a caller bug that survives
    // into every backtest run afterwards.
    //
    // Premise first: the builder admits a good value, or refusing a bad one
    // proves nothing.
    let good = SimulationSettings::default().with_immediate_fill_fraction(dec!("0.25"))?;
    assert_eq!(good.immediate_fill_fraction(), dec!("0.25"));

    for bad in [dec!("1.6"), dec!("-0.5"), Decimal::ZERO] {
        let refused = SimulationSettings::default().with_immediate_fill_fraction(bad);
        let Err(error) = refused else {
            panic!("a fill fraction of {bad} was accepted");
        };
        assert!(
            error.message().contains("at most 1"),
            "the refusal must name the range the caller should have used: {}",
            error.message()
        );
    }

    // And the boundary itself is admitted: a gate that refuses everything is
    // not a gate.
    assert_eq!(
        SimulationSettings::default()
            .with_immediate_fill_fraction(Decimal::ONE)?
            .immediate_fill_fraction(),
        Decimal::ONE
    );
    Ok(())
}

#[test]
fn settings_deserialized_from_a_document_face_the_same_refusal_as_the_builder() -> Result<()> {
    // A settings blob read from a file is exactly the case the clamp used to
    // swallow, so the validation has to sit on the serde path too.
    let good = serde_json::to_string(&SimulationSettings::default())
        .map_err(|e| qip_core::error::Error::schema(e.to_string()))?;
    let parsed: SimulationSettings =
        serde_json::from_str(&good).map_err(|e| qip_core::error::Error::schema(e.to_string()))?;
    assert_eq!(parsed.immediate_fill_fraction(), dec!("0.6"));

    let bad = good.replace(
        r#""immediate_fill_fraction":"0.6""#,
        r#""immediate_fill_fraction":"1.6""#,
    );
    assert_ne!(bad, good, "the substitution did not fire");
    let refused: std::result::Result<SimulationSettings, _> = serde_json::from_str(&bad);
    assert!(
        refused.is_err(),
        "a document carrying an impossible fill fraction was accepted"
    );
    Ok(())
}

#[test]
fn a_fill_price_that_cannot_be_represented_is_refused_not_reported_as_the_arrival_price()
-> Result<()> {
    // The fallback used to be `.unwrap_or(arrival)`: a cost the conversion
    // could not represent became a fill at the arrival price, which is zero
    // slippage — the most flattering answer available, delivered silently.
    let buy = order("AAA", Side::Buy, "1000");

    // Premise: with sane settings this order fills, and away from arrival.
    let mut sane = SimulatedBroker::new(fills_everything(), 1);
    let fills = sane.submit(&buy, now())?;
    assert_eq!(fills.len(), 1);
    assert!(fills[0].price > buy.arrival_price);

    // A half-spread this large makes the price adjustment unrepresentable.
    let settings = fills_everything().with_half_spread_bps(1e35)?;
    let mut broken = SimulatedBroker::new(settings, 1);
    let Err(error) = broken.submit(&buy, now()) else {
        panic!("an unrepresentable fill price produced a fill instead of a refusal");
    };
    assert!(
        error.message().contains("half_spread_bps"),
        "the refusal must name the setting to change: {}",
        error.message()
    );
    Ok(())
}

#[test]
fn a_commission_that_cannot_be_computed_is_refused_not_booked_as_zero() -> Result<()> {
    // `.unwrap_or(Decimal::ZERO)` on the commission booked a free trade
    // whenever the arithmetic failed. Free is the most favourable answer there
    // is, and a simulator that fails favourably flatters every strategy
    // measured against it.
    let mut broker = SimulatedBroker::new(fills_everything(), 1);

    // Premise: an ordinary fill books a strictly positive commission, so the
    // commission path is live and a zero would be visible.
    let ordinary = order("AAA", Side::Buy, "1000");
    let fills = broker.submit(&ordinary, now())?;
    assert_eq!(fills.len(), 1);
    assert!(
        fills[0].costs > Decimal::ZERO,
        "the ordinary case books no commission, so this test could not tell zero from a refusal"
    );

    // A notional beyond what the fixed-point type can express.
    let huge = Order::new(
        OrderId::from_string("ord-huge"),
        object("HUGE"),
        Side::Buy,
        dec!("1000000000000000"),
        OrderType::Market,
        dec!("1000000000000000"),
        "prop-1",
        vec!["hyp-1".to_string()],
        "momentum",
        now(),
    );
    let Err(error) = broker.submit(&huge, now()) else {
        panic!("an uncomputable commission produced a fill instead of a refusal");
    };
    assert!(
        error.message().contains("commission"),
        "the refusal must say the cost is what could not be computed: {}",
        error.message()
    );
    assert!(
        error
            .message()
            .contains("must not be booked without its cost"),
        "the refusal must say why the fill was withheld: {}",
        error.message()
    );
    Ok(())
}

#[test]
fn the_simulator_is_deterministic() -> Result<()> {
    let run = || -> Result<Vec<Fill>> {
        let mut broker = SimulatedBroker::new(SimulationSettings::default(), 42);
        broker.submit(&order("AAA", Side::Buy, "1000"), now())
    };
    assert_eq!(run()?, run()?);
    Ok(())
}

// --- order type selection ---------------------------------------------------

#[test]
fn a_large_order_is_worked_rather_than_taken() -> Result<()> {
    // A market order in an illiquid name is how a small position becomes a
    // large loss.
    assert!(matches!(order_type_for(0.005, 30)?, OrderType::Market));
    assert!(matches!(
        order_type_for(0.03, 30)?,
        OrderType::TimeWeighted { .. }
    ));
    assert!(matches!(
        order_type_for(0.10, 30)?,
        OrderType::VolumeWeighted { .. }
    ));
    assert!(matches!(
        order_type_for(0.40, 30)?,
        OrderType::Participation { .. }
    ));
    assert!(OrderType::Market.is_unpriced());
    assert!(!OrderType::Limit { price: dec!("100") }.is_unpriced());
    Ok(())
}

#[test]
fn a_participation_that_could_not_be_measured_is_refused_rather_than_taken_at_the_market() {
    // `participation` is `size / daily_volume`, so it is NaN exactly when the
    // volume is zero or unknown — the illiquid case the worked types exist
    // for. This returned `OrderType::Market` for it, because the non-finite
    // guard shared an arm with `participation <= 0.01`: the one type that
    // takes whatever price the market gives, chosen for the one input meaning
    // "nobody could measure this book". Failing open at the seam whose purpose
    // is failing closed.
    //
    // The premise first: a measurable participation in the same low band does
    // still answer Market, so this test distinguishes the refusal from a
    // function that refuses everything.
    assert!(matches!(
        order_type_for(0.005, 30).expect("a measurable participation is chooseable"),
        OrderType::Market
    ));

    for unmeasurable in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let refused = order_type_for(unmeasurable, 30)
            .expect_err("a non-finite participation names no order type");
        assert!(
            refused.message().contains("positive finite share"),
            "refusal should name what the input failed to be, got: {}",
            refused.message()
        );
    }
}

#[test]
fn a_zero_or_negative_participation_is_refused_rather_than_clamped_to_the_market_arm() {
    // `participation <= 0.01` swallowed zero and every negative number into
    // the Market arm. A non-positive share of daily volume is a caller that
    // computed something wrong, and clamping it here is that bug surviving
    // into a fill rather than being reported to the code that made it.
    for wrong in [0.0, -0.0, -0.005, -1.0] {
        let refused = order_type_for(wrong, 30)
            .expect_err("a non-positive participation names no order type");
        assert!(
            refused.message().contains("positive finite share"),
            "refusal should name what the input failed to be, got: {}",
            refused.message()
        );
    }
    // The premise: the smallest positive participation is still admitted, so
    // the boundary refuses nothing it should admit.
    assert!(matches!(
        order_type_for(f64::MIN_POSITIVE, 30).expect("a positive participation is chooseable"),
        OrderType::Market
    ));
}

// --- attribution: which rule refused ------------------------------------------

#[test]
fn a_pre_trade_refusal_names_the_limits_that_refused_it_and_not_a_word_of_the_sentence() {
    // The failure this prevents: `RiskRejected` used to carry only the
    // sentence pre-trade risk wrote, so the kernel could count that risk
    // refused an order and never which rule did — every limit was one bar on
    // one chart, and blueprint §12.3's per-rule rows had nothing to key on.
    // Parsing the rule back out of the sentence would have worked until the
    // sentence was reworded, so the breach the checker wrote is carried
    // beside it and the name is read from there.
    let mut manager = manager();
    let mut broker = simulator();
    let controller = AutonomyController::new();

    // 20,000 shares at 100 is 2m against 10m of equity: 20% in one name
    // against a 10% cap, and inside the 2x leverage cap.
    let result = submit(
        &mut manager,
        order("AAA", Side::Buy, "20000"),
        &mut broker,
        &controller,
    );
    let refusal = result
        .refusal
        .as_ref()
        .expect("an order over the position cap is refused");
    let RefusalReason::RiskRejected { reasons, breaches } = refusal else {
        panic!("expected a risk refusal, got {refusal:?}");
    };
    // The premise: the sentence and the breach are both present, so the
    // assertion below is choosing between two sources and not reading the
    // only one there is.
    assert!(!reasons.is_empty(), "the refusal carries no sentence");
    assert_eq!(
        breaches.len(),
        1,
        "exactly one limit bound; the fixture's leverage cap must not have fired too: {breaches:?}"
    );
    assert_eq!(breaches[0].limit_name, "max-position-weight");
    assert!(
        approx_eq(breaches[0].bound, 0.10, 1e-12),
        "{}",
        breaches[0].bound
    );
    assert!(
        approx_eq(breaches[0].observed, 0.20, 1e-12),
        "{}",
        breaches[0].observed
    );
    assert_eq!(
        refusal.rule_names(),
        vec!["max-position-weight".to_string()]
    );

    // And the name comes from the breach, not the sentence: a refusal whose
    // sentence names one rule and whose breaches name another attributes to
    // the breach. A refusal that carries no breach — the checker's own
    // "unevaluated figure" rejection — attributes to no rule at all rather
    // than to whatever word its sentence begins with.
    let breach_named_differently = RefusalReason::RiskRejected {
        reasons: vec!["leverage: gross exposure is 3x against a limit of 2x".to_string()],
        breaches: vec![qip_risk::limits::LimitBreach {
            limit_name: "cash-buffer".to_string(),
            limit_kind: "min_cash_buffer".to_string(),
            severity: qip_risk::limits::Severity::Breach,
            observed: 0.01,
            bound: 0.02,
            utilisation: 0.5,
            subject: None,
            detail: "cash is below the buffer".to_string(),
            forces_reduction: false,
            narrowing: None,
        }],
    };
    assert_eq!(
        breach_named_differently.rule_names(),
        vec!["cash-buffer".to_string()],
        "the rule was read out of the sentence rather than the breach"
    );
    let unevaluated = RefusalReason::RiskRejected {
        reasons: vec![
            "liquidity could not be evaluated, so no limit reading it ran: no ladder".to_string(),
        ],
        breaches: Vec::new(),
    };
    assert!(
        unevaluated.rule_names().is_empty(),
        "a refusal on an unevaluated figure was charged to a rule: {:?}",
        unevaluated.rule_names()
    );
}

#[test]
fn a_zero_equity_books_uncomparable_ratio_breaches_are_attributed_to_no_rule() {
    // Code review MEDIUM-2's exact scenario. `RiskState::ratio` answers
    // `f64::INFINITY` on non-positive equity (its own documented behaviour),
    // and `Limit::assess` refuses to compare against a non-finite figure —
    // it takes the `Uncomparable` arm and records the breach at
    // `Severity::Critical` regardless of the limit's own bound. A zero-equity
    // book therefore "fires" every ratio-based limit at once, and none of
    // those breaches is a rule saying an order is too big: no comparison was
    // made at all. Before this fix `rule_names()` charged every one of them
    // to its limit's name anyway, which would count `qip_rule_fired_total`
    // for a rule that measured nothing and end a standing dormancy episode
    // on a figure nobody computed.
    let limits = LimitSet::new("fixture")
        .with(
            Limit::new("leverage", LimitKind::MaxLeverage { limit: 2.0 }).with_rationale("fixture"),
        )
        .with(
            Limit::new("cash-buffer", LimitKind::MinCashBuffer { limit: 0.02 })
                .with_rationale("fixture"),
        );
    let state = RiskState {
        equity: Decimal::ZERO,
        cash: dec!("100"),
        gross_exposure: dec!("500"),
        ..Default::default()
    };
    let check = limits.check(&state);
    // Premise: the zero-equity book really does block on both ratio limits,
    // each with a non-finite observation — otherwise the assertion below
    // would pass on an empty or already-excluded set and prove nothing.
    assert!(
        check.is_blocked(),
        "premise: the zero-equity book is blocked"
    );
    let blocking: Vec<qip_risk::limits::LimitBreach> =
        check.blocking().into_iter().cloned().collect();
    assert_eq!(
        blocking.len(),
        2,
        "premise: both ratio limits should have blocked: {blocking:?}"
    );
    assert!(
        blocking.iter().all(|breach| !breach.observed.is_finite()),
        "premise: the blocking breaches are not the non-finite ones this test is about: \
         {blocking:?}"
    );

    let refusal = RefusalReason::RiskRejected {
        reasons: vec!["neither ratio could be measured against a zero-equity book".to_string()],
        breaches: blocking,
    };
    assert!(
        refusal.rule_names().is_empty(),
        "a zero-equity book's uncomparable ratio breaches were charged to a rule: {:?}",
        refusal.rule_names()
    );
}

#[test]
fn a_feasibility_veto_is_attributed_to_its_gate_constant() {
    // A feasibility veto is carried as `Infeasible` and names its gate in a
    // field of its own, matched against the four constants exactly. It was
    // carried as `Malformed` with the gate written into the detail text
    // until ADR 0062's follow-on, and attribution read the prefix back out
    // of the sentence. Any other malformation attributes to nothing: an
    // order tracing to no hypothesis is not a rule that fired.
    let mut manager = manager().with_venue_feasibility(
        "simulated-venue",
        feasibility::VenueFeasibility::new(dec!("2"), None, dec!("0"), dec!("0"))
            .expect("a valid model"),
    );
    let mut broker = simulator();
    let autonomy = AutonomyController::new();
    let result = submit(
        &mut manager,
        order("AAA", Side::Buy, "3"),
        &mut broker,
        &autonomy,
    );
    let refusal = result
        .refusal
        .as_ref()
        .expect("an off-lot order is refused");
    assert!(
        matches!(refusal, RefusalReason::Infeasible { .. }),
        "premise: the veto is carried as Infeasible, got {refusal:?}"
    );
    assert_eq!(
        refusal.rule_names(),
        vec![feasibility::GATE_LOT.to_string()]
    );

    // And a gate string the constants do not name is charged to nothing. The
    // resolution is against the four literals rather than a pass-through of
    // whatever the field holds, so a decoded record cannot mint a rule name
    // or a metric label value — the property the prefix match used to hold
    // and that a bare field would have quietly dropped.
    let unknown_gate = RefusalReason::Infeasible {
        venue: "simulated-venue".to_string(),
        gate: "feasibility_something_nobody_declared".to_string(),
        detail: "a gate this build does not know".to_string(),
    };
    assert_eq!(unknown_gate.feasibility_gate(), None);
    assert!(
        unknown_gate.rule_names().is_empty(),
        "a gate outside the four constants was charged to a rule"
    );

    let other_malformation = RefusalReason::Malformed {
        detail: "order traces to no hypothesis".to_string(),
    };
    assert!(
        other_malformation.rule_names().is_empty(),
        "a malformation that is not a feasibility veto was charged to a rule"
    );
}
#[test]
fn a_fill_on_an_order_that_was_never_sent_is_refused_before_anything_is_booked() -> Result<()> {
    // Until 2026-09-19 `apply_fill` admitted any *open* order, and both
    // `created` and `risk_approved` are open: the fill was pushed and only
    // then was the transition to filled found illegal, so the caller saw an
    // error and the order carried a fill its state denied. A fill reported
    // on an order no venue was ever given is a reconciliation break, and a
    // break that books half of itself is the kind nobody finds.
    let mut cleared_but_unsent = order("BBB", Side::Buy, "1000");
    cleared_but_unsent.transition(OrderState::RiskApproved { at: now() }, now())?;
    for (label, mut order) in [
        ("created", order("AAA", Side::Buy, "1000")),
        ("risk_approved", cleared_but_unsent),
    ] {
        // Premise: the order is open, which is exactly what let the fill
        // through, and carries nothing yet.
        assert!(order.state.is_open(), "premise: a {label} order is open");
        assert!(
            !order.state.is_at_venue(),
            "premise: a {label} order is not at a venue"
        );
        assert!(order.fills.is_empty());
        let fill = Fill {
            fill_id: qip_core::ids::FillId::from_string(format!("fill-{label}")),
            order_id: order.order_id.clone(),
            at: now(),
            quantity: dec!("400"),
            price: dec!("100"),
            costs: Decimal::ZERO,
            venue: "simulated-venue".to_string(),
            simulated: true,
        };

        let error = order
            .apply_fill(fill)
            .expect_err("a fill on an order no venue was given must be refused");
        // The property first, the wording second: the old code also returned
        // an error here, and what it got wrong was what it had done first.
        assert!(
            order.fills.is_empty(),
            "the refused fill was booked on the {label} order anyway"
        );
        assert_eq!(order.filled_quantity(), Decimal::ZERO);
        assert_eq!(
            order.state.as_str(),
            label,
            "a refused fill must leave the state where it found it"
        );
        assert!(
            error.message().contains("never sent to a venue"),
            "the refusal must say why a {label} order cannot fill: {}",
            error.message()
        );
    }
    Ok(())
}

// --- working orders count against the limits --------------------------------

/// A buy limit order at 90 for an instrument arriving at 100: the simulated
/// venue's market never reaches it, so the venue accepts it and it rests.
fn resting_buy(symbol: &str, quantity: &str) -> Order {
    Order::new(
        OrderId::from_string(format!("ord-rest-{symbol}")),
        object(symbol),
        Side::Buy,
        Decimal::parse(quantity).unwrap(),
        OrderType::Limit { price: dec!("90") },
        dec!("100"),
        "prop-1",
        vec!["hyp-1".to_string()],
        "momentum",
        now(),
    )
}

/// A manager under nothing but the survival ceiling, against a book with
/// nothing filled and a ceiling of a million.
fn survival_gated() -> (OrderManager, RiskState) {
    let limits = LimitSet::new("survival-test").with(
        Limit::new("survival-gross", LimitKind::MaxSurvivalGross { limit: 1.0 })
            .with_rationale("gross is capped at what the survival kernel released"),
    );
    let state = RiskState {
        survival_gross_ceiling: Some(dec!("1000000")),
        ..risk_state()
    };
    (OrderManager::new(PreTradeChecker::new(limits)), state)
}

#[test]
fn a_second_order_inside_the_headroom_alone_is_refused_when_a_working_order_already_holds_it() {
    // Round 3 found the pre-trade gate measuring only filled gross. The book
    // a caller builds comes from fills, a resting order is in none, so each
    // of two 600k orders was checked against the same empty book under a 1M
    // survival ceiling — both admitted, and 1.2M could fill.
    let autonomy = AutonomyController::new();
    let mut venue = simulator();

    // Contrast: the second order alone is inside the ceiling, so what
    // refuses it below is the first order's remainder and not its own size.
    let (mut alone, state) = survival_gated();
    let solo = alone.submit(
        &qip_risk::gate::DeterministicGate::minted_by_router_determination(
            "a test of the order manager",
        ),
        resting_buy("BBB", "6000"),
        &mut venue,
        &autonomy,
        &state,
        BTreeMap::new(),
        None,
        now(),
    );
    assert!(
        solo.accepted,
        "the contrast premise failed: {:?}",
        solo.refusal
    );

    let (mut manager, state) = survival_gated();
    let first = manager.submit(
        &qip_risk::gate::DeterministicGate::minted_by_router_determination(
            "a test of the order manager",
        ),
        resting_buy("AAA", "6000"),
        &mut venue,
        &autonomy,
        &state,
        BTreeMap::new(),
        None,
        now(),
    );
    assert!(first.accepted, "the premise failed: {:?}", first.refusal);
    // Premise: the first order rests unfilled. A filled one would be in a
    // book the caller builds, and the test would prove nothing about working
    // orders.
    assert!(
        first.fills.is_empty(),
        "the premise failed: the first order filled"
    );
    assert_eq!(
        manager.open_orders().len(),
        1,
        "the premise failed: nothing rests"
    );

    // The caller hands the same fill-built book — nothing has filled.
    let second = manager.submit(
        &qip_risk::gate::DeterministicGate::minted_by_router_determination(
            "a test of the order manager",
        ),
        resting_buy("BBB", "6000"),
        &mut venue,
        &autonomy,
        &state,
        BTreeMap::new(),
        None,
        now(),
    );
    assert!(
        !second.accepted,
        "a second order was admitted against headroom a working order already holds"
    );
    match second.refusal.as_ref() {
        Some(RefusalReason::RiskRejected { breaches, .. }) => assert!(
            breaches
                .iter()
                .any(|breach| breach.limit_name == "survival-gross"),
            "the refusal was not the survival ceiling: {breaches:?}"
        ),
        other => panic!("expected the survival ceiling to refuse, got {other:?}"),
    }
    assert_eq!(
        manager.open_orders().len(),
        1,
        "the refused order rests anyway"
    );
}

/// A venue at which an order rests until it is withdrawn: it takes the order,
/// fills nothing, and counts what it was asked to take. Capabilities are the
/// simulator's, so every gate before the broker reads the venue it always
/// reads.
#[derive(Debug)]
struct RestingBroker {
    capabilities: SimulatedBroker,
    submitted: usize,
}

impl Broker for RestingBroker {
    fn name(&self) -> &str {
        self.capabilities.name()
    }
    fn is_simulated(&self) -> bool {
        true
    }
    fn is_available(&self) -> bool {
        true
    }
    fn capabilities(&self) -> qip_execution_engine::broker::VenueCapabilities {
        self.capabilities.capabilities()
    }
    fn submit(&mut self, _order: &Order, _at: Timestamp) -> Result<Vec<Fill>> {
        self.submitted += 1;
        Ok(Vec::new())
    }
    fn cancel(&mut self, _order: &Order, _at: Timestamp) -> Result<()> {
        Ok(())
    }
}

#[test]
fn a_desk_order_after_repeated_unfilled_withdrawals_on_one_book_side_is_refused_before_the_broker()
-> Result<()> {
    // R12-GOV-6126 on the desk. A place-and-cancel pattern is made of orders
    // each of which is within every per-order limit; the cell refused the
    // pattern at its send seam and the desk's order manager — the one seam a
    // desk order reaches a broker through — refused nothing of the kind.
    let mut manager = manager();
    let controller = AutonomyController::new();
    let mut venue = RestingBroker {
        capabilities: simulator(),
        submitted: 0,
    };
    let placed = |index: usize, side: Side| {
        let mut order = order("AAA", side, "10");
        order.order_id = OrderId::from_string(format!("ord-AAA-{index}"));
        order
    };

    // Premise: four buys go to the venue and rest, and the desk withdraws
    // each with nothing filled — the policy's minimum, past its ratio.
    for index in 0..4 {
        let result = submit(
            &mut manager,
            placed(index, Side::Buy),
            &mut venue,
            &controller,
        );
        assert!(
            result.accepted,
            "premise: buy {index} was refused: {:?}",
            result.refusal
        );
        manager.cancel(
            &OrderId::from_string(format!("ord-AAA-{index}")),
            &mut venue,
            "withdrawn by the desk",
            now(),
        )?;
    }
    assert_eq!(venue.submitted, 4, "premise: the venue took four orders");

    // The fifth buy on the same side of the same book is refused, by name,
    // and the venue is never asked.
    let result = submit(&mut manager, placed(4, Side::Buy), &mut venue, &controller);
    assert!(!result.accepted, "a fifth buy continued the pattern");
    match result.refusal.as_ref() {
        Some(RefusalReason::Conduct { venue: at, detail }) => {
            assert_eq!(at, venue.name());
            assert!(detail.contains("withdrew 4 of its last 4"), "{detail}");
        }
        other => panic!("expected a conduct refusal, got {other:?}"),
    }
    assert_eq!(venue.submitted, 4, "the refused order reached the venue");

    // The other side of the book holds no pattern, so a sale still goes.
    let result = submit(&mut manager, placed(5, Side::Sell), &mut venue, &controller);
    assert!(
        result.accepted,
        "a sale was refused for the bids' pattern: {:?}",
        result.refusal
    );
    Ok(())
}

#[test]
fn a_kill_switch_sweep_of_unfilled_orders_is_not_counted_as_the_desks_withdrawals() -> Result<()> {
    // R12-GOV-6126. The conduct watch convicts the desk of a pattern only on
    // withdrawals the desk chose. A kill switch's sweep pulls every resting
    // order at once and is an event the desk did not choose; counted, one
    // halt would refuse the desk's next order on that book as spoofing.
    // `cancel_scope` once went through `cancel` and was counted.
    let mut manager = manager();
    let controller = AutonomyController::new();
    let mut venue = RestingBroker {
        capabilities: simulator(),
        submitted: 0,
    };
    let placed = |index: usize| {
        let mut order = order("AAA", Side::Buy, "10");
        order.order_id = OrderId::from_string(format!("ord-AAA-{index}"));
        order
    };
    for index in 0..4 {
        let result = submit(&mut manager, placed(index), &mut venue, &controller);
        assert!(
            result.accepted,
            "premise: buy {index} was refused: {:?}",
            result.refusal
        );
    }
    let (swept, failed) = manager.cancel_scope("momentum", &mut venue, "kill switch", now());
    assert_eq!(
        swept.len(),
        4,
        "premise: the sweep withdrew the four resting buys"
    );
    assert!(failed.is_empty(), "{failed:?}");

    let result = submit(&mut manager, placed(4), &mut venue, &controller);
    assert!(
        result.accepted,
        "a kill switch's sweep convicted the desk of a pattern: {:?}",
        result.refusal
    );
    Ok(())
}

#[test]
fn a_desk_order_that_would_trade_against_its_own_working_order_is_refused_before_the_broker()
-> Result<()> {
    // R12-GOV-6126, ADR 0472. The cell refuses a net that would cross a
    // resting order of its own (`self_trade`); the desk's order manager let a
    // sale go to the venue while a buy of the desk's own rested on the same
    // instrument there, which is a wash trade the venue would match.
    let mut manager = manager();
    let controller = AutonomyController::new();
    let mut venue = RestingBroker {
        capabilities: simulator(),
        submitted: 0,
    };
    let placed = |index: usize, object: &str, side: Side| {
        let mut order = order(object, side, "10");
        order.order_id = OrderId::from_string(format!("ord-{object}-{index}"));
        order.order_type = OrderType::Limit { price: dec!("100") };
        order
    };

    // A market order's open remainder takes liquidity and rests in no book,
    // so it refuses nothing: counted, a desk that sold its way out of a
    // margin call with a partly filled market sale could not buy again.
    let mut market = order("MKT", Side::Buy, "10");
    market.order_id = OrderId::from_string("ord-MKT-0".to_string());
    assert!(matches!(market.order_type, OrderType::Market), "premise");
    let result = submit(&mut manager, market, &mut venue, &controller);
    assert!(
        result.accepted && result.fills.is_empty(),
        "premise: the market buy stays open"
    );
    let mut sale = order("MKT", Side::Sell, "10");
    sale.order_id = OrderId::from_string("ord-MKT-1".to_string());
    let result = submit(&mut manager, sale, &mut venue, &controller);
    assert!(
        result.accepted,
        "a sale was refused against a market order's remainder: {:?}",
        result.refusal
    );
    venue.submitted = 0;

    // Premise: a limit buy rests unfilled at the venue.
    let result = submit(
        &mut manager,
        placed(0, "AAA", Side::Buy),
        &mut venue,
        &controller,
    );
    assert!(
        result.accepted,
        "premise: the buy was refused: {:?}",
        result.refusal
    );
    assert!(
        result.fills.is_empty(),
        "premise: the buy filled and rests nothing"
    );
    assert_eq!(venue.submitted, 1);

    // A sale of the same instrument at the same venue is refused, naming the
    // resting order, and the venue is never asked.
    let result = submit(
        &mut manager,
        placed(1, "AAA", Side::Sell),
        &mut venue,
        &controller,
    );
    assert!(
        !result.accepted,
        "a sale crossed the desk's own resting buy"
    );
    match result.refusal.as_ref() {
        Some(RefusalReason::SelfTrade {
            venue: at,
            resting_order,
            ..
        }) => {
            assert_eq!(at, venue.name());
            assert_eq!(resting_order, "ord-AAA-0");
        }
        other => panic!("expected a self-trade refusal, got {other:?}"),
    }
    assert_eq!(venue.submitted, 1, "the refused sale reached the venue");

    // Neither the same side nor another instrument is a self-trade.
    let result = submit(
        &mut manager,
        placed(2, "AAA", Side::Buy),
        &mut venue,
        &controller,
    );
    assert!(
        result.accepted,
        "a second buy was refused: {:?}",
        result.refusal
    );
    let result = submit(
        &mut manager,
        placed(3, "BBB", Side::Sell),
        &mut venue,
        &controller,
    );
    assert!(
        result.accepted,
        "a sale of another instrument was refused: {:?}",
        result.refusal
    );

    // Once the desk's buys are withdrawn nothing rests opposite, and the
    // sale goes: the refusal lasts as long as the resting order and no longer.
    for index in [0, 2] {
        manager.cancel(
            &OrderId::from_string(format!("ord-AAA-{index}")),
            &mut venue,
            "withdrawn by the desk",
            now(),
        )?;
    }
    let result = submit(
        &mut manager,
        placed(4, "AAA", Side::Sell),
        &mut venue,
        &controller,
    );
    assert!(
        result.accepted,
        "the sale stayed refused after the buys were withdrawn: {:?}",
        result.refusal
    );
    Ok(())
}

// --- working a partial sale's remainder (ADR 0424) --------------------------

fn half_fills() -> Result<SimulatedBroker> {
    let settings = SimulationSettings::default()
        .with_rejection_probability(0.0)?
        .with_immediate_fill_fraction(dec!("0.5"))?;
    Ok(SimulatedBroker::new(settings, 3))
}

/// ADR 0424: an open sale's remainder is worked to flat and no further, and
/// an open purchase's is not worked at all. Working skips the pre-trade
/// check the order passed on submission, which is sound only for a fill that
/// reduces exposure.
///
/// Mutation: drop the `Side::Sell` filter in `OrderManager::work_sales` —
/// the purchase is worked ("a purchase's remainder was worked"). Mutation:
/// work the whole remainder rather than `min(remaining, room)` — the sale
/// sells past the long ("a worked sale sold past flat").
#[test]
fn an_open_sale_is_worked_down_to_the_long_held_and_an_open_purchase_is_not() -> Result<()> {
    let mut manager = manager();
    let mut broker = half_fills()?;
    let controller = AutonomyController::new();
    let bought = submit(
        &mut manager,
        order("AAA", Side::Buy, "1000"),
        &mut broker,
        &controller,
    );
    let sold = submit(
        &mut manager,
        order("BBB", Side::Sell, "1000"),
        &mut broker,
        &controller,
    );
    // Premise: both filled half and are open with five hundred left.
    assert!(bought.accepted && sold.accepted);
    assert_eq!(manager.open_orders().len(), 2, "premise: both orders open");

    // The desk holds 500 of AAA and 300 of BBB. The sale has 500 left and
    // only 300 of that takes the long to flat; the other 200 would open a
    // short the working must not open.
    let held = BTreeMap::from([
        (object("AAA").as_str().to_string(), dec!("500")),
        (object("BBB").as_str().to_string(), dec!("300")),
    ]);
    // Thirty seconds on, inside the sixty a desk order may rest unfilled
    // (decision 33.433): this test is about what working does to a remainder,
    // and at the sixty the remainder is cancelled before it can be worked,
    // which the expiry tests below pin.
    let later = now().saturating_add(Duration::from_secs(30));
    let worked = manager.work_sales(&mut broker, &controller, &held, later);
    assert_eq!(
        worked.len(),
        1,
        "a purchase's remainder was worked: {worked:?}"
    );
    let sale = &worked[0];
    assert_eq!(sale.side, Side::Sell);
    let quantity: Decimal = sale.fills.iter().map(|fill| fill.quantity).sum();
    assert_eq!(quantity, dec!("300"), "a worked sale sold past flat");
    assert!(sale.fills.iter().all(|fill| fill.simulated));

    // Working the same book again with nothing left long works nothing.
    let flat = BTreeMap::from([(object("BBB").as_str().to_string(), Decimal::ZERO)]);
    assert!(
        manager
            .work_sales(&mut broker, &controller, &flat, later)
            .is_empty()
    );
    Ok(())
}

/// A stopped platform does not trade an order it accepted before it stopped.
///
/// Mutation: drop the `is_halted` check in `work_sales` — the halted scope's
/// sale is worked ("a halted scope's sale was worked").
#[test]
fn a_halted_scope_works_nothing() -> Result<()> {
    let mut manager = manager();
    let mut broker = half_fills()?;
    let mut controller = AutonomyController::new();
    submit(
        &mut manager,
        order("BBB", Side::Sell, "1000"),
        &mut broker,
        &controller,
    );
    controller
        .kill_switch_mut()
        .trip_scope("momentum", now(), "risk-monitor", "test halt");
    let held = BTreeMap::from([(object("BBB").as_str().to_string(), dec!("500"))]);
    let worked = manager.work_sales(&mut broker, &controller, &held, now());
    assert!(worked.is_empty(), "a halted scope's sale was worked");
    Ok(())
}

/// Working draws nothing from the venue's random stream, so a replay of the
/// same orders fills the same way whether or not a remainder was worked in
/// between.
///
/// Mutation: draw `self.rng.next_f64()` at the top of
/// `SimulatedBroker::work` — the next submission's fill id and the
/// submitted count move ("working moved the venue's random stream").
#[test]
fn working_a_remainder_draws_nothing_from_the_venues_random_stream() -> Result<()> {
    let settings = SimulationSettings::default()
        .with_rejection_probability(0.3)?
        .with_immediate_fill_fraction(dec!("0.5"))?;
    let run = |work: bool| -> Result<Vec<String>> {
        let mut broker = SimulatedBroker::new(settings, 11);
        // The venue's own state is all that matters here: the submission
        // draws, the working must not.
        // Accepted or rejected, it consumed one draw either way.
        let first = order("AAA", Side::Sell, "1000");
        let _first = broker.submit(&first, now());
        if work {
            broker.work(&first, dec!("100"), now())?;
        }
        let mut outcomes = Vec::new();
        for index in 0..200 {
            let mut next = order(&format!("N{index}"), Side::Buy, "10");
            next.order_id = OrderId::from_string(format!("next-{index}"));
            outcomes.push(match broker.submit(&next, now()) {
                Ok(fills) => format!("filled {}", fills.len()),
                Err(_) => "rejected".to_string(),
            });
        }
        Ok(outcomes)
    };
    assert_eq!(
        run(false)?,
        run(true)?,
        "working moved the venue's random stream"
    );
    // Premise: the stream does reject sometimes, so equality is not vacuous.
    assert!(run(false)?.iter().any(|outcome| outcome == "rejected"));
    Ok(())
}

#[test]
fn a_purchase_remainder_the_simulated_venue_never_works_does_not_refuse_a_sale_but_a_sale_remainder_refuses_a_buy()
-> Result<()> {
    // ADR 0472 against ADR 0424. The simulated venue fills a fraction of an
    // order on submission and works the rest of a sale, never the rest of a
    // purchase. A purchase's remainder therefore stays open on the desk and
    // rests nowhere a sale could trade with it. The first cut of the
    // self-trade refusal counted it anyway, and every kernel test that bought
    // and later sold an instrument on the default venue was refused as a
    // wash trade: the desk could never sell a partly filled purchase.
    let partial = SimulationSettings::default()
        .with_rejection_probability(0.0)
        .and_then(|s| s.with_immediate_fill_fraction(dec!("0.6")))?;
    let mut venue = SimulatedBroker::new(partial, 3);
    let mut manager = manager();
    let controller = AutonomyController::new();
    // Limit orders priced through the market, so each fills its immediate
    // fraction and leaves a remainder of a type that rests in a book.
    let placed = |index: usize, object: &str, side: Side| {
        let mut order = order(object, side, "10");
        order.order_id = OrderId::from_string(format!("ord-{object}-{index}"));
        order.order_type = OrderType::Limit {
            price: match side {
                Side::Buy => dec!("1000"),
                Side::Sell => dec!("1"),
            },
        };
        order
    };

    // Premise: a buy fills part and leaves an open remainder.
    let result = submit(
        &mut manager,
        placed(0, "AAA", Side::Buy),
        &mut venue,
        &controller,
    );
    assert!(
        result.accepted,
        "premise: the buy was refused: {:?}",
        result.refusal
    );
    let filled: Decimal = result
        .fills
        .iter()
        .fold(Decimal::ZERO, |sum, fill| sum + fill.quantity);
    assert!(
        filled.is_positive() && filled < dec!("10"),
        "premise: the buy should fill part, filled {filled}"
    );
    assert!(!venue.works_remainder(Side::Buy), "premise: ADR 0424");

    // The sale goes: the purchase remainder rests nowhere.
    let result = submit(
        &mut manager,
        placed(1, "AAA", Side::Sell),
        &mut venue,
        &controller,
    );
    assert!(
        result.accepted,
        "a sale was refused against a purchase remainder nobody works: {:?}",
        result.refusal
    );

    // The sale's own remainder is worked by this venue, so a buy now would
    // trade with it, and is refused before the venue is asked.
    let submitted = venue.submitted_count();
    let result = submit(
        &mut manager,
        placed(2, "AAA", Side::Buy),
        &mut venue,
        &controller,
    );
    match result.refusal.as_ref() {
        Some(RefusalReason::SelfTrade { resting_order, .. }) => {
            assert_eq!(resting_order, "ord-AAA-1");
        }
        other => panic!("expected a self-trade refusal against the sale, got {other:?}"),
    }
    assert_eq!(
        venue.submitted_count(),
        submitted,
        "the refused buy reached the venue"
    );
    Ok(())
}

// --- the desk's requote path (ADR 0526, ADR 0285 decision 5) ----------------

/// A venue at which a buy rests until it is withdrawn and a sale fills in
/// full at its arrival price when `sales_fill` — the two sides of a
/// layering pattern, one leaning on the book and one taking the benefit.
/// Named, because since ADR 0472 the desk refuses a sale at the venue its
/// own bids rest at, so the benefit is taken at another venue — which ADR
/// 0285 decision 1 counts.
#[derive(Debug)]
struct LeaningBroker {
    name: &'static str,
    capabilities: SimulatedBroker,
    sales_fill: bool,
    submitted: usize,
}

impl LeaningBroker {
    fn new(name: &'static str, sales_fill: bool) -> Self {
        Self {
            name,
            capabilities: simulator(),
            sales_fill,
            submitted: 0,
        }
    }
}

impl Broker for LeaningBroker {
    fn name(&self) -> &str {
        self.name
    }
    fn is_simulated(&self) -> bool {
        true
    }
    fn is_available(&self) -> bool {
        true
    }
    fn capabilities(&self) -> qip_execution_engine::broker::VenueCapabilities {
        self.capabilities.capabilities()
    }
    fn submit(&mut self, order: &Order, at: Timestamp) -> Result<Vec<Fill>> {
        self.submitted += 1;
        if order.side == Side::Buy || !self.sales_fill {
            return Ok(Vec::new());
        }
        Ok(vec![Fill {
            fill_id: qip_core::ids::FillId::from_string(format!(
                "fill-{}",
                order.order_id.as_str()
            )),
            order_id: order.order_id.clone(),
            at,
            quantity: order.quantity,
            price: order.arrival_price,
            costs: Decimal::ZERO,
            venue: self.name().to_string(),
            simulated: true,
        }])
    }
    fn cancel(&mut self, _order: &Order, _at: Timestamp) -> Result<()> {
        Ok(())
    }
}

fn limit_order(id: &str, side: Side, price: &str) -> Order {
    let mut order = order("AAA", side, "10");
    order.order_id = OrderId::from_string(id.to_string());
    order.order_type = OrderType::Limit {
        price: Decimal::parse(price).unwrap(),
    };
    order
}

fn requote(
    manager: &mut OrderManager,
    original: &str,
    replacement: Order,
    touch: Option<Decimal>,
    venue: &mut LeaningBroker,
    controller: &AutonomyController,
) -> Result<qip_execution_engine::oms::SubmissionResult> {
    manager.replace(
        &qip_risk::gate::DeterministicGate::minted_by_router_determination(
            "a test of the order manager",
        ),
        &OrderId::from_string(original.to_string()),
        replacement,
        touch,
        venue,
        controller,
        &risk_state(),
        BTreeMap::new(),
        None,
        now(),
    )
}

/// Four buys rest at the best bid at one venue, a sale of the same
/// instrument fills at a second venue when `sales_fill`, and the desk then
/// requotes each buy one tick lower — further behind the touch at `touch`.
/// Returns the result of each requote's replacement, the manager, the bids'
/// venue and the offers' venue.
fn layer_the_bids(
    sales_fill: bool,
    touch: Option<Decimal>,
) -> Result<(
    Vec<qip_execution_engine::oms::SubmissionResult>,
    OrderManager,
    LeaningBroker,
    LeaningBroker,
)> {
    let mut manager = manager();
    let controller = AutonomyController::new();
    let mut venue = LeaningBroker::new("bids-venue", false);
    let mut offers = LeaningBroker::new("offers-venue", sales_fill);
    for index in 0..4 {
        let result = submit(
            &mut manager,
            limit_order(&format!("bid-{index}"), Side::Buy, "99"),
            &mut venue,
            &controller,
        );
        assert!(
            result.accepted && result.fills.is_empty(),
            "premise: bid {index} did not rest: {:?}",
            result.refusal
        );
    }
    let sale = submit(
        &mut manager,
        limit_order("offer-0", Side::Sell, "101"),
        &mut offers,
        &controller,
    );
    assert!(
        sale.accepted,
        "premise: the sale was refused: {:?}",
        sale.refusal
    );
    assert_eq!(
        !sale.fills.is_empty(),
        sales_fill,
        "premise: the sale filled or rested against the case's intent"
    );
    let mut results = Vec::new();
    for index in 0..4 {
        results.push(requote(
            &mut manager,
            &format!("bid-{index}"),
            limit_order(&format!("bid-{index}-r"), Side::Buy, "98"),
            touch,
            &mut venue,
            &controller,
        )?);
    }
    Ok((results, manager, venue, offers))
}

#[test]
fn a_desk_that_requotes_its_bids_away_from_the_touch_while_its_offer_fills_is_refused_the_layering_bid()
-> Result<()> {
    // ADR 0285 decision 5. The layering arm read the desk's fills but never a
    // desk requote, because the desk had no replace path — so the arm could
    // not fire at the desk at all. Four bids requoted below the best bid while
    // the offer fills — at another venue, which the arm counts (ADR 0285
    // decision 1) — is the layering shape; the fourth requote's replacement
    // is refused by the conduct gate, by the layering arm, and never reaches
    // the venue.
    let (results, mut manager, mut venue, mut offers) = layer_the_bids(true, Some(dec!("99")))?;
    for (index, result) in results.iter().take(3).enumerate() {
        assert!(
            result.accepted,
            "premise: requote {index} was refused before the pattern was complete: {:?}",
            result.refusal
        );
    }
    match results[3].refusal.as_ref() {
        Some(RefusalReason::Conduct { venue: at, detail }) => {
            assert_eq!(at, venue.name());
            assert!(
                detail.contains("requoted 4 of its last 4 buy order(s)")
                    && detail.contains("away from the touch"),
                "the refusal was not the layering arm's: {detail}"
            );
        }
        other => panic!("expected the layering arm to refuse, got {other:?}"),
    }
    // Four bids and three replacements reached the bids' venue; the refused
    // fourth replacement did not.
    assert_eq!(
        venue.submitted, 7,
        "the refused replacement reached the venue"
    );

    // A fresh bid on the same side of the same book is refused too, while
    // the offer side carries no pattern of its own.
    let controller = AutonomyController::new();
    let bid = submit(
        &mut manager,
        limit_order("bid-new", Side::Buy, "98"),
        &mut venue,
        &controller,
    );
    assert!(
        matches!(bid.refusal, Some(RefusalReason::Conduct { .. })),
        "a fresh bid continued the layering pattern: {:?}",
        bid.refusal
    );
    let offer = submit(
        &mut manager,
        limit_order("offer-1", Side::Sell, "101"),
        &mut offers,
        &controller,
    );
    assert!(
        offer.accepted,
        "the offer side was refused for the bids' pattern: {:?}",
        offer.refusal
    );
    Ok(())
}

#[test]
fn the_same_desk_requotes_with_no_opposite_fill_are_admitted_because_the_cancel_ratio_alone_does_not_see_them()
-> Result<()> {
    // The twin of the layering test, and the reason the arm exists: with
    // nothing filled on the other side, the four requotes are four
    // withdrawals against eight placements, under the cancel-before-fill
    // bound, so nothing refuses them. If this were refused, the layering test
    // above would prove nothing about the arm.
    let (results, _, _, _) = layer_the_bids(false, Some(dec!("99")))?;
    for (index, result) in results.iter().enumerate() {
        assert!(
            result.accepted,
            "requote {index} was refused: {:?}",
            result.refusal
        );
    }
    Ok(())
}

#[test]
fn a_desk_requote_judged_against_no_touch_is_not_counted_as_away() -> Result<()> {
    // ADR 0285 decision 4 carried to the desk: a requote nobody could judge
    // against a touch is not evidence of a pattern, so even with the offer
    // filling, four requotes with no touch are admitted.
    let (results, _, _, _) = layer_the_bids(true, None)?;
    for (index, result) in results.iter().enumerate() {
        assert!(
            result.accepted,
            "requote {index} was refused: {:?}",
            result.refusal
        );
    }
    Ok(())
}

#[test]
fn a_desk_requote_for_another_side_is_refused_before_the_original_is_withdrawn() -> Result<()> {
    // A replacement on the other side is a new order, not a reprice. Refused
    // before anything is withdrawn, so the original still rests — a refusal
    // that cancelled first would leave the desk flat on a malformed request.
    let mut manager = manager();
    let controller = AutonomyController::new();
    let mut venue = LeaningBroker::new("bids-venue", false);
    let result = submit(
        &mut manager,
        limit_order("bid-0", Side::Buy, "99"),
        &mut venue,
        &controller,
    );
    assert!(
        result.accepted,
        "premise: the bid was refused: {:?}",
        result.refusal
    );
    let refused = requote(
        &mut manager,
        "bid-0",
        limit_order("bid-0-r", Side::Sell, "99"),
        Some(dec!("99")),
        &mut venue,
        &controller,
    );
    assert!(
        refused.is_err(),
        "a side-changing replacement was taken as a requote"
    );
    let original = manager
        .order(&OrderId::from_string("bid-0".to_string()))
        .map(|order| order.state.is_open());
    assert_eq!(
        original,
        Some(true),
        "the refused requote withdrew the original"
    );
    assert_eq!(
        venue.submitted, 1,
        "the refused replacement reached the venue"
    );
    Ok(())
}

/// R12-RISK-3022: `OrderManager::submit` demands the deterministic gate the
/// cost router mints, and every result it returns — accepted or refused by
/// the limits — carries that gate's rationale. Before the gate was demanded
/// the desk kept its routing beside the call, so a submission written
/// without asking the router ran the pre-trade check just as well and no
/// record said which determined decision a check belonged to.
#[test]
fn every_submission_records_the_routing_its_gate_carried() {
    let mut broker = simulator();
    let autonomy = AutonomyController::new();
    let gate =
        qip_risk::gate::DeterministicGate::minted_by_router_determination("pre-trade for obj-AAA");

    let mut accepting = manager();
    let accepted = accepting.submit(
        &gate,
        order("AAA", Side::Buy, "4"),
        &mut broker,
        &autonomy,
        &risk_state(),
        BTreeMap::new(),
        None,
        now(),
    );
    // Premise: the first order passes the limits and the second does not, so
    // both arms of `submit` are exercised.
    assert!(accepted.accepted, "{:?}", accepted.refusal);
    assert_eq!(accepted.routed, gate.rationale());

    let mut refusing = manager();
    // Ten million of equity and a 10% weight cap: a million-share order at
    // 100 is ten times the book and breaches it.
    let refused = refusing.submit(
        &gate,
        order("BBB", Side::Buy, "1000000"),
        &mut broker,
        &autonomy,
        &risk_state(),
        BTreeMap::new(),
        None,
        now(),
    );
    assert!(!refused.accepted, "premise: the limits refuse this order");
    assert!(
        matches!(refused.refusal, Some(RefusalReason::RiskRejected { .. })),
        "premise: refused by the limits, not by something earlier: {:?}",
        refused.refusal
    );
    assert_eq!(refused.routed, gate.rationale());
    assert_eq!(refusing.refusals().len(), 1);
    assert_eq!(refusing.refusals()[0].routed, gate.rationale());
}

/// R12-GOV-6126, owner decision 13 of 2026-11-29: momentum ignition. After a
/// run of the desk's own marketable buys on one book inside the conduct
/// window — the policy's four, in its sixty seconds — a sale that opens
/// exposure into the move that run made is refused before the broker, while
/// a sale that only reduces the position is never refused, because that is
/// what a kill switch's or a drawdown's unwind is.
///
/// The failure this prevents is the desk pushing a price with a burst of its
/// own aggressive orders and then trading the other way into the move it
/// made, through the one seam a desk order reaches a broker through, with
/// nothing in the way.
#[test]
fn after_a_run_of_its_own_marketable_buys_a_sale_opening_a_short_is_refused_and_a_reducing_one_is_not()
-> Result<()> {
    let controller = AutonomyController::new();
    let gate = qip_risk::gate::DeterministicGate::minted_by_router_determination(
        "a test of the order manager",
    );
    let numbered = |index: usize, symbol: &str, side: Side, quantity: &str| {
        let mut order = order(symbol, side, quantity);
        order.order_id = OrderId::from_string(format!("ord-{symbol}-{index}"));
        order
    };
    let send =
        |manager: &mut OrderManager, broker: &mut SimulatedBroker, order: Order, at: Timestamp| {
            manager.submit(
                &gate,
                order,
                broker,
                &controller,
                &risk_state(),
                BTreeMap::new(),
                None,
                at,
            )
        };
    let conduct = |result: &qip_execution_engine::oms::SubmissionResult| {
        matches!(
            result.refusal.as_ref(),
            Some(RefusalReason::Conduct { detail, .. }) if detail.contains("momentum-ignition")
        )
    };

    // Contrast first: a run one short of the policy's four does not refuse.
    let mut first = manager();
    let mut broker = simulator();
    for index in 0..3 {
        let result = send(
            &mut first,
            &mut broker,
            numbered(index, "AAA", Side::Buy, "10"),
            now(),
        );
        assert!(
            result.accepted && !result.fills.is_empty(),
            "premise: buy {index} filled: {:?}",
            result.refusal
        );
    }
    let result = send(
        &mut first,
        &mut broker,
        numbered(9, "AAA", Side::Sell, "50"),
        now(),
    );
    assert!(
        result.accepted,
        "a sale after a run shorter than the policy's was refused: {:?}",
        result.refusal
    );

    // Four marketable buys fill: the run stands and the desk is long 40.
    let mut manager = manager();
    let mut broker = simulator();
    for index in 0..4 {
        let result = send(
            &mut manager,
            &mut broker,
            numbered(index, "AAA", Side::Buy, "10"),
            now(),
        );
        assert!(
            result.accepted && !result.fills.is_empty(),
            "premise: buy {index} filled: {:?}",
            result.refusal
        );
    }

    // A sale of 50 would take the desk short 10 into the move: refused as
    // conduct, and nothing of it reaches the venue.
    let refused = send(
        &mut manager,
        &mut broker,
        numbered(4, "AAA", Side::Sell, "50"),
        now(),
    );
    assert!(
        !refused.accepted,
        "a sale opening a short after a buying run was sent"
    );
    assert!(
        conduct(&refused),
        "refused for another reason: {:?}",
        refused.refusal
    );
    assert!(
        refused.fills.is_empty() && refused.venue.is_none(),
        "the refused sale reached the venue"
    );

    // Another instrument has no run, so the same sale there is admitted.
    let result = send(
        &mut manager,
        &mut broker,
        numbered(5, "BBB", Side::Sell, "50"),
        now(),
    );
    assert!(
        result.accepted,
        "a run on AAA refused a sale of BBB: {:?}",
        result.refusal
    );

    // A sale that only reduces the long — an unwind — is never refused.
    let result = send(
        &mut manager,
        &mut broker,
        numbered(6, "AAA", Side::Sell, "40"),
        now(),
    );
    assert!(
        result.accepted,
        "a reducing sale was refused: {:?}",
        result.refusal
    );

    // The unwind traded the other way, so the run is over: a run is
    // consecutive, and a desk alternating its sides pushes nothing.
    let result = send(
        &mut manager,
        &mut broker,
        numbered(7, "AAA", Side::Sell, "10"),
        now(),
    );
    assert!(
        result.accepted,
        "a sale after the unwind ended the run was refused: {:?}",
        result.refusal
    );

    // A run that stands is not refused once its window has passed.
    let mut fresh = OrderManager::new(PreTradeChecker::new(limits()));
    let mut broker = simulator();
    for index in 0..4 {
        let result = send(
            &mut fresh,
            &mut broker,
            numbered(index, "AAA", Side::Buy, "10"),
            now(),
        );
        assert!(
            result.accepted,
            "premise: buy {index}: {:?}",
            result.refusal
        );
    }
    let refused = send(
        &mut fresh,
        &mut broker,
        numbered(8, "AAA", Side::Sell, "50"),
        now(),
    );
    assert!(
        conduct(&refused),
        "premise: the standing run refuses the sale: {:?}",
        refused.refusal
    );
    let later = now().saturating_add(qip_core::time::Duration::from_secs(61));
    let result = send(
        &mut fresh,
        &mut broker,
        numbered(9, "AAA", Side::Sell, "50"),
        later,
    );
    assert!(
        result.accepted,
        "a sale after the window was refused: {:?}",
        result.refusal
    );
    Ok(())
}

// ---- R12-GOV-6126 desk conduct, round 6 (owner decision 33.433) --------------------

fn priced_order(id: &str, symbol: &str, side: Side, quantity: &str, price: &str) -> Order {
    let mut order = order(symbol, side, quantity);
    order.order_id = OrderId::from_string(id);
    order.order_type = OrderType::Limit {
        price: Decimal::parse(price).unwrap(),
    };
    order
}

fn gate() -> qip_risk::gate::DeterministicGate {
    qip_risk::gate::DeterministicGate::minted_by_router_determination("a test of the order manager")
}

fn send_at(
    manager: &mut OrderManager,
    broker: &mut dyn Broker,
    order: Order,
    at: Timestamp,
) -> qip_execution_engine::oms::SubmissionResult {
    manager.submit(
        &gate(),
        order,
        broker,
        &AutonomyController::new(),
        &risk_state(),
        BTreeMap::new(),
        None,
        at,
    )
}

fn secs(n: i64) -> Duration {
    Duration::from_secs(n)
}

fn gate_named(result: &qip_execution_engine::oms::SubmissionResult, name: &str) -> bool {
    matches!(
        result.refusal.as_ref(),
        Some(RefusalReason::Conduct { detail, .. }) if detail.contains(&format!("[gate {name}]"))
    )
}

/// (a) An accepted desk order that has rested unfilled for the time to live
/// is cancelled through `OrderManager::cancel`, at the boundary and not
/// before. A buy limit far below the market rests: nothing fills it.
///
/// Mutations: `>=` to `>` in `expire_unfilled` - the boundary assertion fails;
/// the 60 s constant to 90 s - the boundary assertion fails; delete the call
/// in `submit` - the `submit`-driven assertion fails.
#[test]
fn an_unfilled_desk_order_is_cancelled_at_the_time_to_live_and_not_before() -> Result<()> {
    let mut manager = manager();
    let mut broker = simulator();
    let resting = send_at(
        &mut manager,
        &mut broker,
        priced_order("rest-1", "AAA", Side::Buy, "10", "1"),
        now(),
    );
    assert!(
        resting.accepted && resting.fills.is_empty(),
        "premise: it rests: {resting:?}"
    );
    assert!(
        manager
            .order(&OrderId::from_string("rest-1"))
            .unwrap()
            .state
            .is_open(),
        "premise"
    );

    let before = manager.expire_unfilled(
        &mut broker,
        now().saturating_add(Duration::from_millis(59_999)),
    );
    assert!(before.is_empty(), "cancelled before its time: {before:?}");
    assert!(
        manager
            .order(&OrderId::from_string("rest-1"))
            .unwrap()
            .state
            .is_open()
    );

    let at_boundary = manager.expire_unfilled(&mut broker, now().saturating_add(secs(60)));
    assert_eq!(at_boundary.len(), 1, "{at_boundary:?}");
    assert!(at_boundary[0].cancelled.is_ok());
    let state = &manager
        .order(&OrderId::from_string("rest-1"))
        .unwrap()
        .state;
    assert!(
        matches!(state, OrderState::Cancelled { reason, .. } if reason.contains("33.433")),
        "{state:?}"
    );

    // And through the seam every desk order passes: the next submit ages the book.
    let mut manager = self::manager();
    let mut broker = simulator();
    send_at(
        &mut manager,
        &mut broker,
        priced_order("rest-2", "AAA", Side::Buy, "10", "1"),
        now(),
    );
    send_at(
        &mut manager,
        &mut broker,
        order("BBB", Side::Buy, "1"),
        now().saturating_add(secs(59)),
    );
    assert!(
        manager
            .order(&OrderId::from_string("rest-2"))
            .unwrap()
            .state
            .is_open(),
        "a submit at 59 s aged it"
    );
    let mut other = order("CCC", Side::Buy, "1");
    other.order_id = OrderId::from_string("ord-CCC-late");
    send_at(
        &mut manager,
        &mut broker,
        other,
        now().saturating_add(secs(60)),
    );
    assert!(
        matches!(
            manager
                .order(&OrderId::from_string("rest-2"))
                .unwrap()
                .state,
            OrderState::Cancelled { .. }
        ),
        "a submit at 60 s did not age it"
    );
    Ok(())
}

/// (a) A fill after acceptance does not reset the clock: a half-filled sale
/// worked further at thirty seconds is still cancelled at sixty from its
/// acceptance, remainder and all.
///
/// Mutation: record `accepted_at` anew on each fill (or in `work_sales`) - the
/// order is still open at sixty and the assertion fails.
#[test]
fn a_partial_fill_does_not_reset_the_expiry_clock() -> Result<()> {
    let mut manager = manager();
    let mut broker = half_fills()?;
    let controller = AutonomyController::new();
    let sold = send_at(
        &mut manager,
        &mut broker,
        order("BBB", Side::Sell, "1000"),
        now(),
    );
    assert!(
        sold.accepted && !sold.fills.is_empty(),
        "premise: it half filled: {sold:?}"
    );
    let held = BTreeMap::from([(object("BBB").as_str().to_string(), dec!("300"))]);
    let worked = manager.work_sales(
        &mut broker,
        &controller,
        &held,
        now().saturating_add(secs(30)),
    );
    assert_eq!(
        worked.len(),
        1,
        "premise: a fill after acceptance: {worked:?}"
    );
    let id = OrderId::from_string("ord-BBB");
    assert!(
        manager.order(&id).unwrap().state.is_open(),
        "premise: still open at 30 s"
    );
    let filled_before = manager.order(&id).unwrap().filled_quantity();

    let expired = manager.expire_unfilled(&mut broker, now().saturating_add(secs(60)));
    assert_eq!(
        expired.len(),
        1,
        "the fill at 30 s moved the clock: {expired:?}"
    );
    let order = manager.order(&id).unwrap();
    assert!(
        matches!(order.state, OrderState::Cancelled { .. }),
        "{:?}",
        order.state
    );
    assert_eq!(order.filled_quantity(), filled_before, "the fills stay");
    Ok(())
}

/// (a) The per-pass caller: `work_sales` ages the book before it works
/// anything, so a sale that has rested its sixty seconds is cancelled and
/// not worked.
///
/// Mutation: delete the `expire_unfilled` call in `work_sales` - the sale is
/// worked at sixty and the first assertion fails.
#[test]
fn working_the_sales_ages_the_book_first_so_an_expired_sale_is_cancelled_not_worked() -> Result<()>
{
    let mut manager = manager();
    let mut broker = half_fills()?;
    let controller = AutonomyController::new();
    let sold = send_at(
        &mut manager,
        &mut broker,
        order("BBB", Side::Sell, "1000"),
        now(),
    );
    assert!(
        sold.accepted && !sold.fills.is_empty(),
        "premise: half filled and open: {sold:?}"
    );
    let held = BTreeMap::from([(object("BBB").as_str().to_string(), dec!("300"))]);
    let at_sixty = now().saturating_add(secs(60));
    let worked = manager.work_sales(&mut broker, &controller, &held, at_sixty);
    assert!(worked.is_empty(), "an expired sale was worked: {worked:?}");
    assert!(
        matches!(
            manager
                .order(&OrderId::from_string("ord-BBB"))
                .unwrap()
                .state,
            OrderState::Cancelled { .. }
        ),
        "it was not cancelled"
    );
    Ok(())
}

/// (a) The time to live may be shortened and never widened.
///
/// Mutation: delete the `ttl > DESK_ORDER_TTL` refusal - the widened figure is
/// accepted and the first assertion fails.
#[test]
fn a_widened_time_to_live_is_refused_naming_the_decision_and_a_shortened_one_fires_sooner()
-> Result<()> {
    let Err(err) = manager().with_order_ttl(secs(61)) else {
        panic!("61 s is longer than 60 s and was admitted");
    };
    assert!(err.message().contains("33.433"), "{}", err.message());
    assert!(
        manager().with_order_ttl(secs(60)).is_ok(),
        "the decision's own figure is admitted"
    );
    assert!(
        manager().with_order_ttl(Duration::ZERO).is_err(),
        "a zero time to live cancels on acceptance"
    );

    let mut manager = manager().with_order_ttl(secs(10))?;
    let mut broker = simulator();
    send_at(
        &mut manager,
        &mut broker,
        priced_order("short-1", "AAA", Side::Buy, "10", "1"),
        now(),
    );
    assert!(
        manager
            .expire_unfilled(&mut broker, now().saturating_add(secs(9)))
            .is_empty()
    );
    assert_eq!(
        manager
            .expire_unfilled(&mut broker, now().saturating_add(secs(10)))
            .len(),
        1
    );
    Ok(())
}

/// (b) Quote stuffing: past the message allowance for the window, or past
/// the orders-per-fill bound, the next order is refused before the broker is
/// asked, under a named gate. The refused order never reached the venue.
///
/// Mutations: `>=` to `>` on the message count - the message case admits one
/// too many; delete `order_sent` - the ratio case never fires; delete
/// `fill_received` - the contrast (a desk that trades) is refused.
#[test]
fn a_desk_past_its_message_allowance_or_order_to_fill_bound_is_refused_before_the_broker()
-> Result<()> {
    use qip_execution_engine::conduct::{
        DeskRateLimits, GATE_DESK_MESSAGE_RATE, GATE_DESK_ORDER_TO_FILL,
    };
    // Messages: three a second.
    let mut manager = manager().with_desk_rate_limits(DeskRateLimits::new(3, secs(1), 50, 50)?);
    let mut broker = simulator();
    for index in 0..3 {
        let result = send_at(
            &mut manager,
            &mut broker,
            priced_order(&format!("m-{index}"), "AAA", Side::Buy, "1", "1"),
            now(),
        );
        assert!(
            result.accepted,
            "premise: message {index} is inside the allowance: {result:?}"
        );
    }
    let sent = broker.submitted_count();
    let refused = send_at(
        &mut manager,
        &mut broker,
        priced_order("m-3", "AAA", Side::Buy, "1", "1"),
        now(),
    );
    assert!(
        !refused.accepted && gate_named(&refused, GATE_DESK_MESSAGE_RATE),
        "{refused:?}"
    );
    assert_eq!(
        broker.submitted_count(),
        sent,
        "the refused order reached the venue"
    );
    let next_window = send_at(
        &mut manager,
        &mut broker,
        priced_order("m-4", "AAA", Side::Buy, "1", "1"),
        now().saturating_add(secs(1)),
    );
    assert!(
        next_window.accepted,
        "a second on, the window holds fewer: {next_window:?}"
    );

    // Order to fill: once four are placed, more than two per fill is refused.
    let limits = DeskRateLimits::new(500, secs(1), 4, 2)?;
    let mut idle = manager_with(limits);
    let mut broker = simulator();
    for index in 0..4 {
        let result = send_at(
            &mut idle,
            &mut broker,
            priced_order(&format!("i-{index}"), "AAA", Side::Buy, "1", "1"),
            now().saturating_add(secs(index)),
        );
        assert!(
            result.accepted,
            "premise: order {index} is inside the minimum: {result:?}"
        );
    }
    let sent = broker.submitted_count();
    let stuffed = send_at(
        &mut idle,
        &mut broker,
        priced_order("i-4", "AAA", Side::Buy, "1", "1"),
        now().saturating_add(secs(4)),
    );
    assert!(
        !stuffed.accepted && gate_named(&stuffed, GATE_DESK_ORDER_TO_FILL),
        "{stuffed:?}"
    );
    assert_eq!(
        broker.submitted_count(),
        sent,
        "the refused order reached the venue"
    );

    // Contrast: a desk whose orders trade is not refused at the same count.
    let mut trading = manager_with(limits);
    let mut broker = simulator();
    for index in 0..5 {
        let result = send_at(
            &mut trading,
            &mut broker,
            order(&format!("T{index}"), Side::Buy, "1"),
            now().saturating_add(secs(index)),
        );
        assert!(
            result.accepted && !result.fills.is_empty(),
            "a desk that trades is refused at order {index}: {result:?}"
        );
    }
    Ok(())
}

fn manager_with(limits: qip_execution_engine::conduct::DeskRateLimits) -> OrderManager {
    manager().with_desk_rate_limits(limits)
}

/// (c) Two drafts that would cross or wash each other are both refused,
/// under a named gate, before either reaches the venue.
///
/// Mutations: `>=` to `>` in `drafts_cross` - the equal-price pair is
/// admitted; `a.side == b.side` made `a.side != b.side` - the same-side
/// contrast is refused; delete the instrument comparison - the two-instrument
/// contrast is refused.
#[test]
fn two_drafts_that_would_cross_or_wash_each_other_are_both_refused_before_the_venue() -> Result<()>
{
    use qip_execution_engine::conduct::GATE_COORDINATED_DRAFTS;
    use qip_execution_engine::oms::Draft;
    let draft = |order: Order| Draft {
        order,
        axes: BTreeMap::new(),
        counterparty: None,
    };
    let run = |drafts: Vec<Order>| {
        let mut manager = manager();
        let mut broker = simulator();
        let results = manager.submit_batch(
            &gate(),
            drafts.into_iter().map(draft).collect(),
            &mut broker,
            &AutonomyController::new(),
            &risk_state(),
            now(),
        );
        (results, broker.submitted_count())
    };
    // Contrasts first: a buy below the sale, two instruments, and one side.
    let (apart, sent) = run(vec![
        priced_order("a-1", "AAA", Side::Buy, "1", "98"),
        priced_order("a-2", "AAA", Side::Sell, "1", "99"),
    ]);
    assert!(
        apart.iter().all(|r| r.accepted),
        "premise: prices that do not meet are sent: {apart:?}"
    );
    assert_eq!(sent, 2);
    let (two, _) = run(vec![
        priced_order("b-1", "AAA", Side::Buy, "1", "100"),
        priced_order("b-2", "BBB", Side::Sell, "1", "99"),
    ]);
    assert!(
        two.iter().all(|r| r.accepted),
        "premise: two instruments never cross: {two:?}"
    );
    let (same, _) = run(vec![
        priced_order("c-1", "AAA", Side::Buy, "1", "100"),
        priced_order("c-2", "AAA", Side::Buy, "1", "99"),
    ]);
    assert!(
        same.iter().all(|r| r.accepted),
        "premise: one side never crosses itself: {same:?}"
    );

    for (case, pair) in [
        (
            "a buy above the sale",
            vec![
                priced_order("d-1", "AAA", Side::Buy, "1", "100"),
                priced_order("d-2", "AAA", Side::Sell, "1", "99"),
            ],
        ),
        (
            "equal prices",
            vec![
                priced_order("e-1", "AAA", Side::Buy, "1", "99"),
                priced_order("e-2", "AAA", Side::Sell, "1", "99"),
            ],
        ),
        (
            "a market buy and a limit sale",
            vec![
                order("AAA", Side::Buy, "1"),
                priced_order("f-2", "AAA", Side::Sell, "1", "500"),
            ],
        ),
    ] {
        let (results, sent) = run(pair);
        assert_eq!(sent, 0, "{case}: a draft reached the venue");
        assert!(
            results
                .iter()
                .all(|r| !r.accepted && gate_named(r, GATE_COORDINATED_DRAFTS)),
            "{case}: {results:?}"
        );
    }
    // The innocent draft in a batch is still sent.
    let (mixed, sent) = run(vec![
        priced_order("g-1", "AAA", Side::Buy, "1", "100"),
        priced_order("g-2", "AAA", Side::Sell, "1", "99"),
        priced_order("g-3", "CCC", Side::Buy, "1", "1"),
    ]);
    assert!(
        !mixed[0].accepted && !mixed[1].accepted && mixed[2].accepted,
        "{mixed:?}"
    );
    assert_eq!(sent, 1);
    Ok(())
}

/// A venue that declares a close, for the tests: the simulator, with a close.
#[derive(Debug)]
struct ClosingVenue {
    inner: SimulatedBroker,
    close: qip_execution_engine::broker::CloseWindow,
}

impl Broker for ClosingVenue {
    fn name(&self) -> &str {
        self.inner.name()
    }
    fn is_simulated(&self) -> bool {
        true
    }
    fn is_available(&self) -> bool {
        true
    }
    fn capabilities(&self) -> qip_execution_engine::broker::VenueCapabilities {
        self.inner.capabilities()
    }
    fn submit(&mut self, order: &Order, at: Timestamp) -> Result<Vec<Fill>> {
        self.inner.submit(order, at)
    }
    fn cancel(&mut self, order: &Order, at: Timestamp) -> Result<()> {
        self.inner.cancel(order, at)
    }
    fn close_window(&self) -> Option<qip_execution_engine::broker::CloseWindow> {
        Some(self.close)
    }
}

/// (d) Marking the close: where a venue declares a close, an order timed into
/// its window is refused; a venue with no close declares none and the check
/// says not applicable, which is not a pass.
///
/// Mutations: `<=` to `<` in `CloseWindow::contains` - the order at the close
/// itself is admitted; delete the 6f refusal in `submit` - the refused case is
/// accepted; make `close_check` return `Clear` for no window - the
/// not-applicable assertion fails.
#[test]
fn an_order_timed_into_a_declared_close_is_refused_and_a_venue_with_no_close_is_not_applicable()
-> Result<()> {
    use qip_execution_engine::broker::CloseWindow;
    use qip_execution_engine::conduct::GATE_MARKING_THE_CLOSE;
    use qip_execution_engine::oms::CloseCheck;
    let second_of_day = u32::try_from(now().as_secs().rem_euclid(86_400)).unwrap();
    let close = CloseWindow::new(second_of_day + 600, secs(300))?;
    let mut venue = ClosingVenue {
        inner: simulator(),
        close,
    };
    let mut manager = manager();
    let at = |offset: i64| now().saturating_add(secs(offset));

    // Contrast: well before the window, and after the close, orders go.
    assert_eq!(manager.close_check(&venue, at(0)), CloseCheck::Clear);
    assert_eq!(manager.close_check(&venue, at(601)), CloseCheck::Clear);
    assert_eq!(
        manager.close_check(&venue, at(299)),
        CloseCheck::Clear,
        "one second before the margin begins"
    );
    let early = send_at(
        &mut manager,
        &mut venue,
        order("AAA", Side::Buy, "1"),
        at(0),
    );
    assert!(
        early.accepted,
        "premise: outside the window is sent: {early:?}"
    );

    // Inside the window, and at the close itself.
    for offset in [300, 301, 450, 600] {
        let sent = venue.inner.submitted_count();
        let mut other = order("BBB", Side::Buy, "1");
        other.order_id = OrderId::from_string(format!("close-{offset}"));
        let refused = send_at(&mut manager, &mut venue, other, at(offset));
        assert!(
            !refused.accepted && gate_named(&refused, GATE_MARKING_THE_CLOSE),
            "{offset}: {refused:?}"
        );
        assert_eq!(
            venue.inner.submitted_count(),
            sent,
            "{offset}: the order reached the venue"
        );
        assert!(matches!(
            manager.close_check(&venue, at(offset)),
            CloseCheck::Refused(_)
        ));
    }

    // A venue that declares no close: not applicable, and nothing refused.
    let plain = simulator();
    assert_eq!(
        manager.close_check(&plain, at(450)),
        CloseCheck::NotApplicable
    );
    assert_ne!(
        manager.close_check(&plain, at(450)),
        CloseCheck::Clear,
        "not applicable is not a pass"
    );
    let mut plain = plain;
    let sent = send_at(
        &mut manager,
        &mut plain,
        order("CCC", Side::Buy, "1"),
        at(450),
    );
    assert!(sent.accepted, "{sent:?}");
    // The window wraps midnight and is refused, not clamped, when it cannot be a window.
    assert!(CloseWindow::new(86_400, secs(60)).is_err());
    assert!(CloseWindow::new(100, Duration::ZERO).is_err());
    assert!(CloseWindow::new(100, secs(86_400)).is_err());
    let wrapping = CloseWindow::new(60, secs(300))?;
    assert!(
        wrapping.contains(Timestamp::from_secs(86_400 * 5 - 120)),
        "two minutes before midnight is inside a close at 00:01 with a five-minute margin"
    );
    assert!(!wrapping.contains(Timestamp::from_secs(86_400 * 5 - 400)));
    Ok(())
}

/// (e) A marketable limit order that traded on arrival is counted in the
/// momentum-ignition run as a market order is. Premise: four limit buys that
/// do not trade form no run; four that cross do.
///
/// Mutation: restore `rests_in_a_book` in place of `counts_in_a_run` - the
/// refusal assertion fails.
#[test]
fn a_marketable_limit_order_is_counted_in_the_ignition_run() -> Result<()> {
    let ignition = |result: &qip_execution_engine::oms::SubmissionResult| {
        matches!(
            result.refusal.as_ref(),
            Some(RefusalReason::Conduct { detail, .. }) if detail.contains("momentum-ignition")
        )
    };
    // Four limit buys priced far below the market: they rest and move nothing.
    let mut resting = manager();
    let mut broker = simulator();
    for index in 0..4 {
        let r = send_at(
            &mut resting,
            &mut broker,
            priced_order(&format!("r-{index}"), "AAA", Side::Buy, "10", "1"),
            now(),
        );
        assert!(
            r.accepted && r.fills.is_empty(),
            "premise: limit {index} rests: {r:?}"
        );
    }
    let sale = send_at(
        &mut resting,
        &mut broker,
        order("AAA", Side::Sell, "50"),
        now(),
    );
    assert!(
        !ignition(&sale),
        "a run of resting limits was counted: {sale:?}"
    );

    // Four limit buys priced through the market: they trade on arrival.
    let mut crossing = manager();
    let mut broker = simulator();
    for index in 0..4 {
        let r = send_at(
            &mut crossing,
            &mut broker,
            priced_order(&format!("x-{index}"), "AAA", Side::Buy, "10", "1000"),
            now(),
        );
        assert!(
            r.accepted && !r.fills.is_empty(),
            "premise: limit {index} traded: {r:?}"
        );
    }
    let sale = send_at(
        &mut crossing,
        &mut broker,
        order("AAA", Side::Sell, "50"),
        now(),
    );
    assert!(
        !sale.accepted && ignition(&sale),
        "a run of marketable limits was not counted: {sale:?}"
    );
    Ok(())
}

/// (b) The message record counts to the allowance it is given, past the 512
/// that bounds every other record, and refuses an allowance it cannot count
/// to. The default is the record's ceiling, so a frozen-clock flood of twenty
/// thousand orders is admitted, which the acceptance suites rely on.
///
/// Mutation: cap the message record at `MAX_EVENTS_PER_KEY` instead of the
/// allowance - the 601st order is admitted and the refusal assertion fails.
#[test]
fn the_message_record_counts_past_five_hundred_and_twelve_and_the_default_is_its_ceiling()
-> Result<()> {
    use qip_execution_engine::conduct::{
        DeskRateLimits, GATE_DESK_MESSAGE_RATE, MAX_TRACKED_MESSAGES,
    };
    assert!(DeskRateLimits::new(MAX_TRACKED_MESSAGES + 1, secs(1), 50, 50).is_err());
    assert!(DeskRateLimits::new(MAX_TRACKED_MESSAGES, secs(1), 50, 50).is_ok());
    assert!(DeskRateLimits::new(0, secs(1), 50, 50).is_err());
    assert!(DeskRateLimits::new(10, Duration::ZERO, 50, 50).is_err());
    assert!(
        DeskRateLimits::new(10, secs(1), 513, 50).is_err(),
        "a ratio minimum the record cannot count to"
    );

    let mut manager = manager().with_desk_rate_limits(DeskRateLimits::new(600, secs(1), 50, 50)?);
    let mut broker = simulator();
    for index in 0..600 {
        let result = send_at(
            &mut manager,
            &mut broker,
            // Market orders, which trade, so the order-to-fill arm is not
            // what is being counted.
            order(&format!("W{index}"), Side::Buy, "1"),
            now(),
        );
        assert!(
            result.accepted,
            "premise: message {index} is inside 600: {result:?}"
        );
    }
    let refused = send_at(
        &mut manager,
        &mut broker,
        order("W600", Side::Buy, "1"),
        now(),
    );
    assert!(gate_named(&refused, GATE_DESK_MESSAGE_RATE), "{refused:?}");
    Ok(())
}
