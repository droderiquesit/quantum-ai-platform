//! The venue seam, exercised in the deployable that ships it.
//!
//! Every test here drives the same types `main.rs` assembles: a [`Cell`] built
//! the way the node builds one, placing through the [`SimulatedGateway`] the
//! node constructs, with fills coming back on the drop-copy channel the node
//! drains. The suite in `qip-brokers` proves the matching engine; this file
//! proves the *composition* — that an order leaving the cell reaches that
//! engine and that what the venue says happened is what reconciliation hears.

#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_contracts::message::{BookSide, MarketMessage, MessageBody};
use qip_contracts::signal::{SignalKind, StrategyId};
use qip_contracts::venue::{Origin, VenueId, VenueStatus};
use qip_core::error::Result;
use qip_core::ids::ObjectId;
use qip_core::time::{Duration, Timestamp};
use qip_core::{Decimal, dec};
use qip_edge::cell::{Cell, CellConfig, Placer, PricingPolicy};
use qip_edge::envelope::{VerifiedEnvelope, sign_payload};
use qip_edge::journal::Decision;
use qip_edge_node::gateway::{
    DEFAULT_RELEASE_TOLERANCE, SimulatedGateway, assumptions_of, widen_config_digest,
};
use qip_execution_engine::creation::{
    CreationAction, CreationAdmission, CreationAuthority, CreationPermissions, CreationRequest,
};
use qip_execution_engine::order::Side;
use qip_feature_dag::engine::FeatureEngine;
use qip_feature_dag::features::BookPressure;
use qip_feature_dag::state::MarketState;
use qip_financial::costs::LiquidityProfile;
use qip_financial::quality::LicensingClass;
use qip_strategy::catalogue::FeatureCatalogue;
use qip_strategy::compile::{CompiledStrategy, StrategyCompiler};
use qip_strategy::ir::{Expr, Rule, StrategySpec, Type};
use qip_strategy::program::Program;

const CELL: &str = "london-1";
const ENVELOPE_KEY: &[u8] = b"gateway-test-envelope-key";
const STRATEGY: &str = "gateway-book-pressure";

fn start() -> Timestamp {
    Timestamp::from_secs(1_760_000_000)
}

fn t(offset: i64) -> Timestamp {
    start().saturating_add(Duration::from_secs(offset))
}

fn object(symbol: &str) -> ObjectId {
    ObjectId::from_string(format!("obj-{symbol}"))
}

fn venue(name: &str) -> VenueId {
    VenueId::new(name)
}

/// A liquidity profile this test states, because `list_synthetic` will not
/// invent one.
///
/// Deliberately not the node's own `invented_listing_liquidity`: a fixture
/// that reuses the value under test cannot tell whether the listing carried
/// the caller's figures or the callee's.
fn stated_liquidity() -> LiquidityProfile {
    LiquidityProfile {
        average_daily_volume: dec!("400000"),
        typical_spread_bps: 12.0,
        top_of_book_depth: dec!("900"),
        days_to_liquidate: 2.0,
        max_participation_rate: 0.08,
        is_negotiated: false,
    }
}

fn level(
    symbol: &str,
    at: VenueId,
    sequence: u64,
    side: BookSide,
    price: &str,
    size: &str,
    when: Timestamp,
) -> MarketMessage {
    MarketMessage::new(
        object(symbol),
        Origin::new(at, "feed-a", 0, sequence),
        MessageBody::LevelSet {
            side,
            price: Decimal::parse(price).expect("a decimal literal"),
            quantity: Decimal::parse(size).expect("a decimal literal"),
            order_count: None,
        },
        when,
        when,
    )
}

fn book_at(venue_name: &str, symbol: &str) -> qip_orderbook::venue::VenueState {
    let id = venue(venue_name);
    let mut state =
        qip_orderbook::venue::VenueState::aggregated(object(symbol), id.clone(), VenueStatus::Open);
    for (index, (side, price, size)) in
        [(BookSide::Bid, "99", "900"), (BookSide::Ask, "101", "300")]
            .iter()
            .enumerate()
    {
        state
            .apply(&level(
                symbol,
                id.clone(),
                index as u64,
                *side,
                price,
                size,
                t(index as i64),
            ))
            .expect("a well-formed level");
    }
    state
}

/// A feature engine fed the same one-sided book, so the strategy fires on a
/// number the market produced.
fn fed_features(symbol: &str) -> Result<FeatureEngine> {
    let subject = object(symbol);
    let mut features = FeatureEngine::new(MarketState::default(), Duration::from_secs(30));
    features.register(Box::new(BookPressure::new(subject, 5)))?;
    for (index, (side, price, size)) in
        [(BookSide::Bid, "99", "900"), (BookSide::Ask, "101", "300")]
            .iter()
            .enumerate()
    {
        features.ingest(&level(
            symbol,
            venue("XLON"),
            index as u64,
            *side,
            price,
            size,
            t(20),
        ))?;
    }
    Ok(features)
}

fn compiled_strategy() -> Result<(CompiledStrategy, Program)> {
    let subject = object("ACME");
    let pressure =
        qip_contracts::FeatureKey::new("book_pressure", subject.clone()).with("levels", 5);
    let mut catalogue = FeatureCatalogue::new();
    catalogue.declare(pressure.clone(), Type::Statistic)?;
    let spec = StrategySpec::new(
        StrategyId::new(STRATEGY),
        subject,
        Duration::from_millis(250),
    )
    .with_rule(Rule::new(
        "enter",
        SignalKind::Enter,
        Expr::feature(pressure).greater_than(Expr::Statistic(0.4)),
        Expr::Exact(dec!("100")),
        Expr::Statistic(0.62),
        500,
    ));
    let mut compiler = StrategyCompiler::new(catalogue);
    let compiled = compiler.compile(&spec)?;
    Ok((compiled, compiler.into_program()))
}

fn grant() -> Result<VerifiedEnvelope> {
    let build = |signature: &str| {
        qip_contracts::capital::CapitalEnvelope::new(
            StrategyId::new(STRATEGY),
            CELL,
            dec!("1000000"),
            dec!("100000"),
            dec!("50000"),
            vec![venue("XLON")],
            start(),
            t(3600),
            "alice@example.com",
            signature,
        )
    };
    let unsigned = build("unsigned")?;
    let signed = build(&sign_payload(ENVELOPE_KEY, &unsigned.signing_payload()))?;
    VerifiedEnvelope::verify(signed, ENVELOPE_KEY, CELL, t(10))
}

/// A cell assembled the way `main.rs` assembles one, with the strategy live.
fn armed_cell() -> Result<Cell> {
    let mut config = CellConfig::new(CELL, "europe-west2");
    config = config.with_venue(venue("XLON"));
    let mut cell = Cell::new(config, fed_features("ACME")?)?;
    cell.track(book_at("XLON", "ACME"));
    let (strategy, program) = compiled_strategy()?;
    cell.deploy_with_pricing(strategy, program, grant()?, PricingPolicy::Marketable)?;
    Ok(cell)
}

/// One pass, the way `run_pass` drives one: the gateway is moved to the pass
/// instant before the cell works it. Since ADR 0084 an order placed for an
/// instant past the pass the simulated gateway is on is held, not sent, so a
/// test that worked the cell without moving the gateway would be asserting
/// on orders the venue had not yet been given.
fn pass(
    cell: &mut Cell,
    gateway: &mut SimulatedGateway,
    at: Timestamp,
) -> Result<qip_edge::cell::WorkReport> {
    gateway.advance_to(at)?;
    cell.work(at, gateway)
}

// --- the seam, end to end ----------------------------------------------------

#[test]
fn a_cell_order_reaches_the_matching_engine_and_reconciles_through_drop_copy() -> Result<()> {
    let mut cell = armed_cell()?;
    let mut gateway = permitting_to_seed(
        SimulatedGateway::new(venue("XLON"), 7, start())?,
        &[&object("ACME")],
    )?;

    // Contra liquidity at the price the cell's book implies (mid = 100), so
    // the buy the strategy raises has something real to cross.
    gateway.seed_touch(&object("ACME"), Side::Sell, dec!("100"), dec!("100"), t(15))?;

    let report = pass(&mut cell, &mut gateway, t(20))?;
    assert!(
        report.refusals.is_empty(),
        "a fully-equipped cell refused: {:?}",
        report.refusals
    );
    let order = report
        .orders
        .first()
        .expect("the strategy fired and an order was sent");
    assert!(
        order.simulated,
        "the gateway's own answer sets this, and it is a paper venue"
    );
    assert_eq!(
        gateway.submitted_count(),
        1,
        "the venue saw a different count"
    );

    // The order-entry channel's answer was confirmed on the pass, and the
    // venue's account of the same trade arrives on the independent channel.
    assert_eq!(
        report.fills.len(),
        1,
        "the acknowledged fill was not confirmed"
    );
    assert_eq!(report.fills[0].quantity, order.quantity);
    assert_eq!(
        cell.position(&venue("XLON"), &object("ACME")),
        order.quantity,
        "the position is not the confirmed fill"
    );
    let copies = gateway.drain_drop_copies();
    assert!(
        !copies.is_empty(),
        "the venue filled nothing against a crossing touch"
    );
    let venue_filled: Decimal = copies.iter().map(|fill| fill.quantity).sum();
    assert_eq!(
        venue_filled, order.quantity,
        "the venue filled a different size than it was asked"
    );
    for copy in copies {
        cell.observe_drop_copy(copy);
    }

    // Full fill, both channels agree: reconciliation is clean.
    let breaks = cell.reconcile(t(30));
    assert!(
        breaks.is_empty(),
        "a fully-filled order broke reconciliation: {breaks:?}"
    );
    Ok(())
}

#[test]
fn a_partial_fill_at_the_venue_is_booked_for_what_traded_and_the_rest_rests_without_a_break()
-> Result<()> {
    let mut cell = armed_cell()?;
    let mut gateway = permitting_to_seed(
        SimulatedGateway::new(venue("XLON"), 7, start())?,
        &[&object("ACME")],
    )?;

    // Less than the order's size rests on the contra side, so the venue can
    // honestly fill only part of it. What the cell may hold is exactly the
    // part the venue reported: the position is the fill, the remainder is an
    // open order at the venue, and the two channels agree — so no break. A
    // reconciler that assumed the rest invented a position nobody held, and
    // a cell that recorded the whole order on acceptance halted here instead.
    //
    // The contra is 20 against a desired 100 because a cell with no policy
    // payload sizes at its conservative floor (the degradation table's 0.375),
    // so the order that reaches the venue is 37.5 — and the fixture's premise
    // below asserts the fill really was partial, which is what caught this
    // number when the floor landed.
    gateway.seed_touch(&object("ACME"), Side::Sell, dec!("100"), dec!("20"), t(15))?;

    let report = pass(&mut cell, &mut gateway, t(20))?;
    let order = report.orders.first().expect("an order was sent");
    assert_eq!(
        report.fills.len(),
        1,
        "the venue's partial fill was not confirmed on the pass"
    );
    let confirmed = report.fills[0].quantity;
    assert!(
        confirmed < order.quantity,
        "the fixture must produce a partial fill"
    );
    assert_eq!(
        confirmed,
        dec!("20"),
        "the confirmed fill is not what rested contra"
    );
    assert_eq!(
        cell.position(&venue("XLON"), &object("ACME")),
        dec!("20"),
        "the position is not the part that traded"
    );
    let open = cell.open_orders();
    assert_eq!(open.len(), 1, "the remainder is not held open");
    assert_eq!(open[0].remaining(), order.quantity - dec!("20"));
    assert_eq!(open[0].closed, None, "a partially filled order was closed");
    assert_eq!(
        gateway.resting_count(),
        1,
        "the remainder is not resting at the venue: the seeded touch was consumed and the \
         cell's residual should be the one order in the book"
    );

    let copies = gateway.drain_drop_copies();
    let venue_filled: Decimal = copies.iter().map(|fill| fill.quantity).sum();
    assert_eq!(
        venue_filled, confirmed,
        "the venue's own account differs from what it acknowledged"
    );
    for copy in copies {
        cell.observe_drop_copy(copy);
    }

    let breaks = cell.reconcile(t(30));
    assert!(
        breaks.is_empty(),
        "a partial fill both channels agree on reconciled as a break: {breaks:?}"
    );
    assert!(!cell.is_halted(), "a partial fill halted the cell");
    Ok(())
}

// --- the gateway's own honesty ------------------------------------------------

#[test]
fn the_gateway_is_simulated_because_the_venue_says_so() -> Result<()> {
    let gateway = SimulatedGateway::new(venue("XLON"), 1, start())?;
    assert!(gateway.is_simulated());
    assert_eq!(gateway.class(), "simulated");
    // Nothing this binary can construct answers otherwise: `AdapterClass` has
    // no live variant, which `qip-brokers` proves with compile_fail doctests.
    Ok(())
}

/// R12-EXEC-5071 (EXEC-012): the venue's native post-only order type is
/// reached from the deployable through the common contract's declared door,
/// and keeps its native meaning there.
///
/// The failure this prevents is the lowest common denominator arriving by
/// the back door: an order the node means only to rest — the requoter's
/// replacement — sent as a plain limit, so that a book which moved under it
/// lets it take on arrival and trade what nobody decided to trade. The
/// contrast is the proof: the same order at the same price is refused
/// through `place_resting` with nothing traded, and takes through the plain
/// `place`. Remove the venue's declared extension and the first premise
/// below fails, because `submit_native` refuses an undeclared name.
#[test]
fn an_order_the_node_means_only_to_rest_reaches_the_venue_through_its_native_post_only_door()
-> Result<()> {
    let acme = object("ACME");
    let xlon = venue("XLON");
    let mut gateway =
        permitting_to_seed(SimulatedGateway::new(xlon.clone(), 7, start())?, &[&acme])?;
    gateway.seed_touch(&acme, Side::Sell, dec!("101"), dec!("50"), t(1))?;
    gateway.seed_touch(&acme, Side::Buy, dec!("99"), dec!("50"), t(1))?;
    gateway.advance_to(t(2))?;

    // Premise: a buy behind the ask rests, and the venue took it through the
    // native door rather than the plain one.
    gateway.place_resting(
        "rest-behind",
        &acme,
        &xlon,
        BookSide::Ask,
        dec!("10"),
        dec!("100"),
        t(2),
    )?;
    assert_eq!(
        gateway.rests_only("rest-behind"),
        Some(true),
        "a resting-only order was not taken through the venue's post_only extension"
    );
    assert!(
        gateway.venue_holds_open("rest-behind"),
        "the venue does not hold the post-only order open"
    );
    assert!(
        gateway.execution_reports().is_empty(),
        "a post-only order priced behind the touch traded"
    );

    // The native meaning: at the ask it would take, so the venue rejects it
    // and nothing trades or rests.
    let refused = gateway
        .place_resting(
            "rest-at-ask",
            &acme,
            &xlon,
            BookSide::Ask,
            dec!("10"),
            dec!("101"),
            t(2),
        )
        .expect_err("a post-only order that would take on arrival was accepted");
    assert!(
        refused
            .message()
            .contains("would take liquidity on arrival"),
        "refused for some reason other than the native post-only rule: {}",
        refused.message()
    );
    assert!(!gateway.venue_holds_open("rest-at-ask"));
    assert_eq!(gateway.rests_only("rest-at-ask"), None);
    assert!(
        gateway.execution_reports().is_empty(),
        "a refused post-only order traded"
    );

    // The same order through the common contract's plain door takes the ask
    // the post-only one left untouched.
    gateway.place(
        "plain-at-ask",
        &acme,
        &xlon,
        BookSide::Ask,
        dec!("10"),
        dec!("101"),
        t(2),
    )?;
    let reports = gateway.execution_reports();
    let plain: Vec<_> = reports
        .iter()
        .filter(|report| report.order_id == "plain-at-ask")
        .collect();
    assert_eq!(plain.len(), 1, "the plain order did not take: {reports:?}");
    assert_eq!(plain[0].quantity, dec!("10"));
    assert_eq!(plain[0].price, dec!("101"));
    assert_eq!(
        gateway.rests_only("plain-at-ask"),
        None,
        "a filled plain order is still followed"
    );
    Ok(())
}

#[test]
fn an_unlisted_instrument_is_listed_synthetically_and_stamped_as_such() -> Result<()> {
    let subject = object("NEWNAME");
    // The venue lists an instrument it does not know once permitted to, and
    // only then (R12-COVERAGE-5107): the permission is for this instrument
    // alone, and the refusal without it is
    // `an_instrument_nobody_permitted_is_never_listed_whether_placed_against_or_seeded`.
    let mut gateway = permitting_to_seed(
        SimulatedGateway::new(venue("XLON"), 1, start())?,
        &[&subject],
    )?;
    gateway.seed_touch(&subject, Side::Sell, dec!("42"), dec!("10"), start())?;

    let mut probe = gateway;
    // Place against it to prove the listing admits real orders. The gateway
    // is moved to the placement instant first: since ADR 0084 an instant
    // past the pass the gateway is on is a hold, not a send.
    probe.advance_to(t(1))?;
    probe.place(
        "order-1",
        &subject,
        &venue("XLON"),
        BookSide::Ask,
        dec!("10"),
        dec!("42"),
        t(1),
    )?;
    let copies = probe.drain_drop_copies();
    assert_eq!(copies.len(), 1, "the synthetic listing did not trade");
    Ok(())
}

#[test]
fn the_same_seed_replays_the_same_session_exactly() -> Result<()> {
    // The gateway is deterministic from its seed, which is what makes a
    // session replayable from its journal. Proved on a venue that *has*
    // something to randomise: `orderly()` sets the rejection probability to
    // zero and zero jitter, so under it every seed behaves identically and
    // this test would pass while proving nothing about seeding at all.
    let run = |seed: u64, rejection: f64| -> Result<Vec<(String, String)>> {
        let mut gateway = permitting_to_seed(
            SimulatedGateway::with_rejection_probability(venue("XLON"), seed, rejection, start())?,
            &[&object("ACME")],
        )?;
        let subject = object("ACME");
        gateway.seed_touch(&subject, Side::Sell, dec!("100"), dec!("10000"), start())?;
        let mut fills = Vec::new();
        for index in 0..40 {
            // Some of these the venue refuses from its own draw; determinism
            // means the same ones, in the same order, every run. Each
            // placement is on the pass it is placed at, so none is held.
            gateway.advance_to(t(index))?;
            let _ = gateway.place(
                &format!("order-{index}"),
                &subject,
                &venue("XLON"),
                BookSide::Ask,
                dec!("25"),
                dec!("100"),
                t(index),
            );
            for copy in gateway.drain_drop_copies() {
                fills.push((copy.order_id, format!("{}@{}", copy.quantity, copy.price)));
            }
        }
        Ok(fills)
    };

    let first = run(11, 0.25)?;
    assert_eq!(
        first,
        run(11, 0.25)?,
        "the same seed produced a different session"
    );
    assert!(
        !first.is_empty(),
        "the fixture traded nothing, so this proves nothing"
    );
    assert!(
        first.len() < 40,
        "the venue refused nothing at a quarter rejection rate, so the draw is not \
         being exercised and determinism across it is untested"
    );

    // A different seed draws differently. This is the half that fails if the
    // seed is ignored — which is exactly what an orderly venue would hide.
    assert_ne!(
        first,
        run(12, 0.25)?,
        "two seeds produced identical sessions; the rejection draw is not seeded"
    );
    Ok(())
}

// --- the listing helper's own refusals ---------------------------------------

#[test]
fn a_synthetic_listing_refuses_nonsense_and_records_its_provenance() -> Result<()> {
    use qip_brokers::exchange::{ExchangeSettings, SimulatedExchange};
    let mut exchange =
        SimulatedExchange::new(venue("XLON"), ExchangeSettings::orderly(), 1, start());
    assert!(
        exchange
            .list_synthetic(
                object("X"),
                "X",
                dec!("0"),
                dec!("1"),
                dec!("1"),
                stated_liquidity(),
                start(),
                &creation_admission("XLON", &object("X"))?,
                &listing_admission("XLON", &object("X"))?,
            )
            .is_err(),
        "a zero-price listing was accepted"
    );
    exchange.list_synthetic(
        object("X"),
        "X",
        dec!("10"),
        dec!("1"),
        dec!("0.01"),
        stated_liquidity(),
        start(),
        &creation_admission("XLON", &object("X"))?,
        &listing_admission("XLON", &object("X"))?,
    )?;
    let listing = exchange.listing(&object("X")).expect("just listed");
    assert_eq!(
        listing.provenance.licensing,
        LicensingClass::Synthetic,
        "a listing the simulator invented is not licensed as synthetic, so it could \
         be mistaken for vendor market data"
    );
    assert!(
        listing.provenance.source.contains("simulated venue"),
        "the provenance does not name what invented it: {}",
        listing.provenance.source
    );
    // The venue carries the caller's liquidity and does not substitute one.
    // It used to have no parameter for it at all, so every synthetic listing
    // arrived carrying `LiquidityProfile::default()`.
    assert_eq!(
        listing.liquidity,
        stated_liquidity(),
        "the venue rewrote the liquidity its caller stated"
    );
    Ok(())
}

/// A listing this node invents can only ever tighten a control, never loosen
/// one.
///
/// The gap this closes: `ensure_listed` invents a `FinancialObject` at trade
/// time for an instrument nothing in this process has measured, and until the
/// liquidity parameter existed that object asserted a ten-basis-point quote
/// and a one-session exit. `MinLiquidity` and `MaxDaysToLiquidate` read those
/// two fields and exist to veto; a figure nobody measured, in the direction
/// that permits trading, is a control that reads as protection and is not.
///
/// The four assertions are the committed catalogue's own rule for a record no
/// tape backs — quoted no tighter, exiting no faster, participated no harder,
/// and claiming no volume — applied to the record this binary writes.
#[test]
fn a_listing_this_node_invents_states_a_liquidity_that_cannot_loosen_a_control() -> Result<()> {
    // Permitted to list this instrument and nothing else, because since
    // R12-COVERAGE-5107 a venue lists an instrument it does not know only
    // once permitted to.
    let mut gateway = permitting(
        SimulatedGateway::new(venue("XLON"), 7, start())?,
        &[&object("UNSEEN")],
    )?;
    // The premise: the venue does not list this instrument, so the placement
    // below, once permitted, is what invents the record rather than finding
    // one.
    assert!(
        gateway.listing(&object("UNSEEN")).is_none(),
        "the venue already lists the instrument, so nothing below invents a listing"
    );
    gateway.place(
        "order-1",
        &object("UNSEEN"),
        &venue("XLON"),
        BookSide::Ask,
        dec!("10"),
        dec!("100"),
        start(),
    )?;
    let listing = gateway
        .listing(&object("UNSEEN"))
        .expect("placing against an unlisted instrument lists it once permitted");
    let liquidity = &listing.liquidity;

    // The figures the deleted `LiquidityProfile::default()` asserted. Named as
    // a whole profile rather than compared field by field, because
    // `days_to_liquidate` is a substring of `days_to_liquidation` and a
    // text-shaped assertion here would pass on the wrong field.
    let deleted_default = LiquidityProfile {
        average_daily_volume: Decimal::ZERO,
        typical_spread_bps: 10.0,
        top_of_book_depth: Decimal::ZERO,
        days_to_liquidate: 1.0,
        max_participation_rate: 0.1,
        is_negotiated: false,
    };
    assert_ne!(
        *liquidity, deleted_default,
        "an invented listing carries the six figures the deleted default asserted"
    );
    assert!(
        liquidity.typical_spread_bps > deleted_default.typical_spread_bps,
        "an instrument this process has never measured is quoted at {}bps, no wider than the \
         {}bps the deleted default invented",
        liquidity.typical_spread_bps,
        deleted_default.typical_spread_bps
    );
    assert!(
        liquidity.days_to_liquidate > deleted_default.days_to_liquidate,
        "an instrument this process has never measured claims to exit in {} sessions, no \
         slower than the {} the deleted default invented",
        liquidity.days_to_liquidate,
        deleted_default.days_to_liquidate
    );
    assert!(
        liquidity.max_participation_rate < deleted_default.max_participation_rate,
        "an instrument this process has never measured would be {} of a session's volume, no \
         less than the {} the deleted default invented",
        liquidity.max_participation_rate,
        deleted_default.max_participation_rate
    );
    assert!(
        !liquidity.average_daily_volume.is_positive(),
        "an invented listing claims {} units a day; nothing in this process observed it trading",
        liquidity.average_daily_volume
    );
    // And so it offers no volume-based exit estimate at all, rather than a
    // fast one: `days_to_liquidate` is the only guide anything has.
    assert!(
        liquidity.days_to_exit(dec!("1000")).is_none(),
        "an invented listing offers a volume-based exit estimate off a volume nobody measured"
    );
    Ok(())
}

// --- the twelve-item payload, consumed where it changes behaviour ------------

use qip_contracts::degradation::StrategyClass;
use qip_contracts::policy::{BeliefPriors, CausalDigest, EpisodicDigest, PolicyPayload, Slot};
use qip_edge::VerifiedPolicy;

/// A signed, verified payload for this cell. `fresh` fills the three
/// capability slots at `now`, so the cell narrows nothing; otherwise every
/// slot is unproduced and the cell sits at its conservative floor.
fn verified_policy(sequence: u64, halted: bool, fresh: bool, now: Timestamp) -> VerifiedPolicy {
    let mut payload = PolicyPayload::unproduced(sequence, CELL, now);
    payload.halted = halted;
    if fresh {
        payload.belief_priors = Slot::produced(
            BeliefPriors {
                priors: std::collections::BTreeMap::from([("ACME".to_string(), 0.8)]),
            },
            now,
        );
        payload.causal_digest = Slot::produced(
            CausalDigest {
                active_edges: vec!["rates->ACME".to_string()],
            },
            now,
        );
        payload.episodic_digest = Slot::produced(
            EpisodicDigest {
                digest: "abc".to_string(),
                episodes: 3,
            },
            now,
        );
    }
    let signed = payload
        .signed(ENVELOPE_KEY)
        .expect("the test key is not empty");
    VerifiedPolicy::verify(signed, ENVELOPE_KEY, CELL, now).expect("signed for this cell")
}

#[test]
fn a_cell_with_no_policy_sizes_at_the_conservative_floor_and_a_fresh_payload_restores_it()
-> Result<()> {
    // §6.2 through its real consumer. A cell nobody ever shipped policy to has
    // no belief priors and no causal digest, so it must size as if both are
    // stale — 0.75 × 0.5 of the ask — because full-confidence sizing without a
    // belief state was an overclaim, not a default.
    let mut cell = armed_cell()?;
    let mut gateway = permitting_to_seed(
        SimulatedGateway::new(venue("XLON"), 7, start())?,
        &[&object("ACME")],
    )?;
    gateway.seed_touch(&object("ACME"), Side::Sell, dec!("100"), dec!("100"), t(15))?;

    let report = pass(&mut cell, &mut gateway, t(20))?;
    let order = report.orders.first().expect("an order was sent");
    // The strategy asks for 100 (the harness's compiled strategy); the floor
    // multiplier is 0.375.
    assert_eq!(
        order.quantity,
        dec!("37.5"),
        "a policy-less cell did not size at the conservative floor"
    );

    // A fresh payload restores full-confidence sizing.
    let mut fresh_cell = armed_cell()?;
    fresh_cell.apply_policy(verified_policy(1, false, true, t(18)), t(18))?;
    let mut fresh_gateway = permitting_to_seed(
        SimulatedGateway::new(venue("XLON"), 7, start())?,
        &[&object("ACME")],
    )?;
    fresh_gateway.seed_touch(&object("ACME"), Side::Sell, dec!("100"), dec!("100"), t(15))?;
    let fresh_report = pass(&mut fresh_cell, &mut fresh_gateway, t(20))?;
    let fresh_order = fresh_report.orders.first().expect("an order was sent");
    assert_eq!(
        fresh_order.quantity,
        dec!("100"),
        "a cell with fresh belief and causal policy still narrowed"
    );
    Ok(())
}

#[test]
fn a_central_policy_halt_stops_the_cell_and_only_a_newer_payload_releases_it() -> Result<()> {
    // The flow-6 gap, closed at the cell: the centre can now stop a region.
    // Release is deliberately harder than engage — a halted cell resumes only
    // from a *newer* signed payload that says so, never from a replay of the
    // one before the halt.
    let mut cell = armed_cell()?;
    let mut gateway = permitting_to_seed(
        SimulatedGateway::new(venue("XLON"), 7, start())?,
        &[&object("ACME")],
    )?;
    gateway.seed_touch(&object("ACME"), Side::Sell, dec!("100"), dec!("100"), t(15))?;

    // Premise: the cell trades before the halt.
    let before = pass(&mut cell, &mut gateway, t(16))?;
    assert!(
        !before.orders.is_empty(),
        "the cell did not trade before the halt, so the halt below stops nothing"
    );

    cell.apply_policy(verified_policy(2, true, true, t(17)), t(17))?;
    assert!(cell.is_halted(), "a policy halt did not halt the cell");
    let halted = pass(&mut cell, &mut gateway, t(18))?;
    assert!(halted.orders.is_empty(), "a halted cell placed an order");
    assert!(
        halted
            .refusals
            .iter()
            .any(|(gate, _)| gate == "policy_halt"),
        "the refusal does not name the policy halt, so an operator cannot \
         tell which release discipline applies: {:?}",
        halted.refusals
    );

    // A replay of the pre-halt payload must not release it.
    let replay = verified_policy(2, false, true, t(17));
    assert!(
        cell.apply_policy(replay, t(19)).is_err(),
        "a payload at the halted sequence was accepted, so a replay can \
         un-halt a cell the centre stopped"
    );
    assert!(cell.is_halted());

    // A genuinely newer payload releases it.
    cell.apply_policy(verified_policy(3, false, true, t(20)), t(20))?;
    assert!(
        !cell.is_halted(),
        "a newer releasing payload did not release"
    );
    let after = pass(&mut cell, &mut gateway, t(21))?;
    assert!(
        !after.orders.is_empty(),
        "the released cell did not resume trading"
    );
    Ok(())
}

#[test]
fn a_strategy_that_recognises_situations_pauses_when_episodic_memory_goes_stale() -> Result<()> {
    // §6.2 row 3 through the pause gate, with the premise asserted both ways:
    // the same cell, same market, trades when the strategy is price-only and
    // refuses when it is reclassified — so the pause is the classification's
    // doing, not the fixture's.
    let mut cell = armed_cell()?;
    let mut gateway = permitting_to_seed(
        SimulatedGateway::new(venue("XLON"), 7, start())?,
        &[&object("ACME")],
    )?;
    gateway.seed_touch(&object("ACME"), Side::Sell, dec!("100"), dec!("100"), t(15))?;
    // No policy has ever arrived, so episodic memory reads unavailable — and a
    // price-only strategy must trade through that regardless.
    let priced = pass(&mut cell, &mut gateway, t(16))?;
    assert!(
        !priced.orders.is_empty(),
        "a price-only strategy paused on an episodic loss it does not depend on"
    );

    cell.classify(STRATEGY, StrategyClass::SituationalRecognition)?;
    let paused = pass(&mut cell, &mut gateway, t(17))?;
    assert!(
        paused.orders.is_empty(),
        "a situational-recognition strategy traded without episodic memory"
    );
    assert!(
        paused
            .refusals
            .iter()
            .any(|(gate, _)| gate == "degradation_pause"),
        "the pause is not journaled under its own gate: {:?}",
        paused.refusals
    );
    Ok(())
}

use qip_contracts::policy::HaltCommand;
use qip_edge::VerifiedHalt;

fn verified_halt(issued_at: Timestamp, reason: &str) -> VerifiedHalt {
    let signed = HaltCommand::new(CELL, issued_at, reason)
        .signed(ENVELOPE_KEY)
        .expect("the test key is not empty");
    VerifiedHalt::verify(signed, ENVELOPE_KEY, CELL, issued_at).expect("signed for this cell")
}

#[test]
fn a_halt_command_stops_the_cell_and_a_payload_racing_it_cannot_release_it() -> Result<()> {
    // The in-flight race the release barrier exists for. A releasing payload
    // issued *before* the halt was decided is a decision made in ignorance of
    // it, and applying it would let ordinary delivery jitter un-halt a cell
    // the centre just stopped. Only a payload issued after the halt releases.
    let mut cell = armed_cell()?;
    let mut gateway = permitting_to_seed(
        SimulatedGateway::new(venue("XLON"), 7, start())?,
        &[&object("ACME")],
    )?;
    gateway.seed_touch(&object("ACME"), Side::Sell, dec!("100"), dec!("100"), t(15))?;

    // Premise: trading before the halt.
    assert!(!pass(&mut cell, &mut gateway, t(16))?.orders.is_empty());

    cell.apply_halt(
        verified_halt(t(17), "drop-copy disagreement at the centre"),
        t(17),
    );
    assert!(
        cell.is_halted(),
        "a verified halt command did not halt the cell"
    );
    // Idempotent: the same halt again is one halt, not an error.
    cell.apply_halt(
        verified_halt(t(17), "drop-copy disagreement at the centre"),
        t(17),
    );
    assert!(cell.is_halted());

    // A releasing payload issued at the barrier instant does not release; the
    // payload's other content still applies. The sequence is fresh, so only
    // the barrier can be what refuses the release.
    cell.apply_policy(verified_policy(10, false, true, t(17)), t(18))?;
    assert!(
        cell.is_halted(),
        "a payload issued at the halt instant released it, so delivery \
         jitter can un-halt a cell"
    );
    assert_eq!(
        cell.policy_sequence(),
        Some(10),
        "the racing payload's policy content was discarded along with its \
         release, which conflates the two"
    );

    // A payload issued after the halt releases it.
    cell.apply_policy(verified_policy(11, false, true, t(19)), t(19))?;
    assert!(
        !cell.is_halted(),
        "a post-halt releasing payload did not release"
    );
    Ok(())
}

#[test]
fn a_halt_command_verifies_only_with_the_right_key_and_cell() {
    // The forged-halt trade-off, tested from the refusing side: an
    // unauthenticated stop-lever on a polled inbox would let anyone who can
    // inject frames stop a region at will.
    let signed = HaltCommand::new(CELL, t(5), "reason")
        .signed(ENVELOPE_KEY)
        .expect("signable");
    assert!(VerifiedHalt::verify(signed.clone(), b"other-key", CELL, t(5)).is_err());
    assert!(VerifiedHalt::verify(signed.clone(), ENVELOPE_KEY, "other-cell", t(5)).is_err());

    // Re-dating a signed halt would move the release barrier; the signature
    // covers the instant, so the edit must refuse.
    let mut redated = signed;
    redated.issued_at = t(50);
    assert!(
        VerifiedHalt::verify(redated, ENVELOPE_KEY, CELL, t(50)).is_err(),
        "a halt re-dated after signing still verified, so the release \
         barrier can be moved by anyone on the path"
    );
}

#[test]
fn a_replayed_halt_cannot_re_halt_a_released_cell_and_a_fresh_one_still_can() -> Result<()> {
    // The bounded denial of service the review named: a captured signed halt,
    // re-delivered after a legitimate release, re-halted the cell in the gaps
    // between publishes. Both halves of the fix are asserted, because the
    // guard must refuse exactly the replay and nothing else — a guard that
    // also slowed a fresh halt would trade a nuisance for a safety property.
    let mut cell = armed_cell()?;

    // Halt, then legitimately release with a newer payload.
    let original = verified_halt(t(17), "drop-copy disagreement");
    cell.apply_halt(original.clone(), t(17));
    assert!(
        cell.is_halted(),
        "the premise failed: the halt did not engage"
    );
    cell.apply_policy(verified_policy(2, false, true, t(19)), t(19))?;
    assert!(
        !cell.is_halted(),
        "the premise failed: the release did not release"
    );

    // The captured frame comes back. It is genuinely signed and genuinely
    // verified — the transport bought it nothing, and neither does replay.
    cell.apply_halt(original, t(25));
    assert!(
        !cell.is_halted(),
        "a replayed halt at the resolved barrier re-halted a released cell"
    );

    // A fresh halt — issued after the barrier — engages unconditionally.
    cell.apply_halt(verified_halt(t(26), "a new decision"), t(26));
    assert!(
        cell.is_halted(),
        "the replay guard also refused a fresh halt, which trades a nuisance \
         for the safety property"
    );

    // And an engaged cell is never released by this path: an old halt
    // arriving while halted changes nothing.
    cell.apply_halt(verified_halt(t(18), "stale duplicate"), t(27));
    assert!(cell.is_halted());
    Ok(())
}

// --- intent netting: the self-trade the cell used to permit -------------------

/// A second strategy over the same instrument, entering on the same feature.
///
/// Deliberately identical in everything but its id: two strategies that agree
/// are the netting case, and two that disagree are built from this by giving
/// one an opposite rule.
fn second_strategy(id: &str, kind: SignalKind, size: &str) -> Result<(CompiledStrategy, Program)> {
    let subject = object("ACME");
    let pressure =
        qip_contracts::FeatureKey::new("book_pressure", subject.clone()).with("levels", 5);
    let mut catalogue = FeatureCatalogue::new();
    catalogue.declare(pressure.clone(), Type::Statistic)?;
    let spec = StrategySpec::new(StrategyId::new(id), subject, Duration::from_millis(250))
        .with_rule(Rule::new(
            "enter",
            kind,
            Expr::feature(pressure).greater_than(Expr::Statistic(0.4)),
            Expr::Exact(Decimal::parse(size).expect("a decimal literal")),
            Expr::Statistic(0.62),
            500,
        ));
    let mut compiler = StrategyCompiler::new(catalogue);
    let compiled = compiler.compile(&spec)?;
    Ok((compiled, compiler.into_program()))
}

fn grant_for(strategy: &str) -> Result<VerifiedEnvelope> {
    grant_over(strategy, vec![venue("XLON")])
}

fn grant_over(strategy: &str, venues: Vec<VenueId>) -> Result<VerifiedEnvelope> {
    let build = |signature: &str| {
        qip_contracts::capital::CapitalEnvelope::new(
            StrategyId::new(strategy),
            CELL,
            dec!("1000000"),
            dec!("100000"),
            dec!("50000"),
            venues.clone(),
            start(),
            t(3600),
            "alice@example.com",
            signature,
        )
    };
    let unsigned = build("unsigned")?;
    let signed = build(&sign_payload(ENVELOPE_KEY, &unsigned.signing_payload()))?;
    VerifiedEnvelope::verify(signed, ENVELOPE_KEY, CELL, t(10))
}

/// The armed cell, plus a second strategy trading the same instrument.
fn cell_with_two_strategies(kind: SignalKind, size: &str) -> Result<Cell> {
    let mut cell = armed_cell()?;
    let (compiled, program) = second_strategy("book-pressure-two", kind, size)?;
    cell.deploy_with_pricing(
        compiled,
        program,
        grant_for("book-pressure-two")?,
        PricingPolicy::Marketable,
    )?;
    Ok(cell)
}

/// The same pair, but the second strategy's envelope does not cover the venue
/// the cell trades — so its per-strategy gate refuses before netting sees it.
fn cell_with_a_barred_second_strategy(kind: SignalKind, size: &str) -> Result<Cell> {
    let mut cell = armed_cell()?;
    let (compiled, program) = second_strategy("book-pressure-two", kind, size)?;
    let elsewhere = grant_over("book-pressure-two", vec![venue("XPAR")])?;
    cell.deploy_with_pricing(compiled, program, elsewhere, PricingPolicy::Marketable)?;
    Ok(cell)
}

#[test]
fn two_strategies_agreeing_send_one_order_carrying_both_contributors() -> Result<()> {
    // Blueprint §27's first row. Before netting, each deployed strategy placed
    // its own order: two agreeing strategies sent two orders, paid the spread
    // twice, and showed the venue two prints where the platform meant one.
    let mut cell = cell_with_two_strategies(SignalKind::Enter, "100")?;
    let mut gateway = permitting_to_seed(
        SimulatedGateway::new(venue("XLON"), 7, start())?,
        &[&object("ACME")],
    )?;
    gateway.seed_touch(&object("ACME"), Side::Sell, dec!("100"), dec!("500"), t(15))?;

    let report = pass(&mut cell, &mut gateway, t(20))?;
    // The premise: both strategies really did fire. A netting assertion over
    // one signal would pass while proving that the second never ran.
    assert_eq!(
        report.signals.len(),
        2,
        "the fixture needs two firing strategies, got {}",
        report.signals.len()
    );
    assert_eq!(
        report.orders.len(),
        1,
        "two agreeing strategies sent {} orders; netting did not collapse them",
        report.orders.len()
    );
    let order = &report.orders[0];
    assert_eq!(
        order.contributors.len(),
        2,
        "the order carries {} contributor(s), so a fill cannot be traced back \
         to both strategies that caused it",
        order.contributors.len()
    );
    // Contributor sizes sum to what was actually sent.
    let summed: Decimal = order
        .contributors
        .iter()
        .map(|contributor| contributor.signed_size)
        .fold(Decimal::ZERO, |a, b| a + b);
    assert_eq!(summed.abs(), order.quantity);
    assert_eq!(
        gateway.submitted_count(),
        1,
        "the venue saw more than one order"
    );
    Ok(())
}

#[test]
fn two_strategies_disagreeing_cross_internally_and_the_venue_sees_nothing() -> Result<()> {
    // The self-trade. Before netting, one strategy's buy and another's sell
    // both reached the venue and could match each other — a regulatory
    // problem and a pure loss at once, and the defect this slice exists to
    // remove. Now they cancel internally and neither order is sent.
    let mut cell = cell_with_two_strategies(SignalKind::Exit, "100")?;
    let mut gateway = permitting_to_seed(
        SimulatedGateway::new(venue("XLON"), 7, start())?,
        &[&object("ACME")],
    )?;
    gateway.seed_touch(&object("ACME"), Side::Sell, dec!("100"), dec!("500"), t(15))?;
    gateway.seed_touch(&object("ACME"), Side::Buy, dec!("100"), dec!("500"), t(15))?;

    let report = pass(&mut cell, &mut gateway, t(20))?;
    // Premise first, and it is the whole test: both strategies fired, in
    // opposite directions. Without this the assertions below would pass on a
    // cell that simply did nothing.
    assert_eq!(
        report.signals.len(),
        2,
        "the fixture needs two firing strategies"
    );
    assert!(
        report.signals.iter().any(|s| s.kind == SignalKind::Enter)
            && report.signals.iter().any(|s| s.kind == SignalKind::Exit),
        "the two strategies did not disagree, so nothing could cross"
    );

    assert!(
        report.orders.is_empty(),
        "opposing intents reached the venue as {} order(s) — this is the \
         self-trade netting exists to prevent",
        report.orders.len()
    );
    assert_eq!(
        gateway.submitted_count(),
        0,
        "the venue saw an order from two intents that cancelled"
    );
    assert_eq!(
        report.cancelled.len(),
        1,
        "the cancellation was not recorded, so the cell cannot explain why it \
         was quiet"
    );
    let cancelled = &report.cancelled[0];
    assert_eq!(cancelled.contributors.len(), 2);
    assert!(cancelled.is_cancelled());
    // Gross survives: something was intended even though nothing was sent.
    assert!(cancelled.gross_size.is_positive());
    Ok(())
}

#[test]
fn the_netting_ratio_reports_what_the_strategy_set_actually_cost() -> Result<()> {
    // §27 calls the ratio the single best summary of strategy-set diversity.
    // The case is chosen so the number is not one: a 100 buy against a 40
    // sell partially offsets, so gross and net genuinely differ and a ratio
    // hard-coded to 1.0 — or computed from the net alone — cannot pass. Two
    // agreeing strategies would give exactly one and prove nothing.
    let mut cell = cell_with_two_strategies(SignalKind::Exit, "40")?;
    let mut gateway = permitting_to_seed(
        SimulatedGateway::new(venue("XLON"), 7, start())?,
        &[&object("ACME")],
    )?;
    gateway.seed_touch(&object("ACME"), Side::Sell, dec!("100"), dec!("500"), t(15))?;
    gateway.seed_touch(&object("ACME"), Side::Buy, dec!("100"), dec!("500"), t(15))?;

    let report = pass(&mut cell, &mut gateway, t(20))?;
    // Premise: both fired, in opposite directions, and something survived the
    // offset. Without all three the ratio below would describe a different
    // situation than the one the test claims to cover.
    assert_eq!(
        report.signals.len(),
        2,
        "the fixture needs two firing strategies"
    );
    assert_eq!(
        report.orders.len(),
        1,
        "a partial offset must still send the surviving remainder"
    );
    let order = &report.orders[0];
    assert_eq!(order.contributors.len(), 2);

    // Gross and net are read off the order the cell actually sent, so the
    // expectation is not a constant copied from the implementation.
    let gross = order
        .contributors
        .iter()
        .map(|contributor| contributor.signed_size.abs())
        .fold(Decimal::ZERO, |a, b| a + b);
    assert!(
        gross > order.quantity,
        "the premise failed: nothing offset, so gross {gross} equals net {}",
        order.quantity
    );
    let expected = gross.to_f64() / order.quantity.to_f64();
    assert!(
        expected > 1.1,
        "the offset was too small to distinguish a real ratio from one"
    );

    let ratio = report
        .netting_ratio
        .expect("an order was sent, so the ratio is defined");
    assert!(
        (ratio - expected).abs() < 1e-9,
        "the cell reported a netting ratio of {ratio}, but the order it sent \
         implies {expected}"
    );
    Ok(())
}

#[test]
fn a_strategy_its_own_envelope_refuses_never_reaches_the_netting_set() -> Result<()> {
    // §28's ordering, and the reason it is an ordering rather than a
    // preference: the per-strategy gates run *before* netting, "because a
    // strategy that has exhausted its budget must not contribute to a net
    // intent at all". Run the other way round, a refused strategy's phantom
    // sell would still cancel a permitted strategy's buy, and the cell would
    // sit out a trade it was entitled to make on the strength of an order
    // nobody was allowed to send.
    let mut cell = cell_with_a_barred_second_strategy(SignalKind::Exit, "100")?;
    let mut gateway = permitting_to_seed(
        SimulatedGateway::new(venue("XLON"), 7, start())?,
        &[&object("ACME")],
    )?;
    gateway.seed_touch(&object("ACME"), Side::Sell, dec!("100"), dec!("500"), t(15))?;
    gateway.seed_touch(&object("ACME"), Side::Buy, dec!("100"), dec!("500"), t(15))?;

    let report = pass(&mut cell, &mut gateway, t(20))?;
    // Premise, in three parts: both strategies fired, they disagreed, and the
    // second was genuinely refused by its own envelope. Drop any one and the
    // assertion below describes a different situation.
    assert_eq!(
        report.signals.len(),
        2,
        "the fixture needs two firing strategies"
    );
    assert!(
        report.signals.iter().any(|s| s.kind == SignalKind::Enter)
            && report.signals.iter().any(|s| s.kind == SignalKind::Exit),
        "the two strategies did not disagree, so the ordering would not matter"
    );
    assert!(
        report.refusals.iter().any(|(gate, _)| gate == "capital"),
        "the second strategy was not refused by its envelope: {:?}",
        report.refusals
    );

    assert_eq!(
        report.orders.len(),
        1,
        "the permitted strategy's order was cancelled by a strategy that was \
         never allowed to trade"
    );
    let order = &report.orders[0];
    assert_eq!(
        order.contributors.len(),
        1,
        "a refused strategy is carried as a contributor to a live order"
    );
    assert_eq!(order.contributors[0].strategy.as_str(), STRATEGY);
    assert_eq!(order.side, BookSide::Ask);
    assert!(
        report.cancelled.is_empty(),
        "a refused strategy still cancelled something"
    );
    Ok(())
}

#[test]
fn the_delta_the_centre_receives_names_every_strategy_behind_a_netted_order() -> Result<()> {
    // Attribution is a central-plane job and netting is an edge-plane fact, so
    // the contributor vector has to cross the uplink or the centre attributes
    // a netted fill to `strategy` alone — the largest contributor — and credits
    // one strategy with another's trade.
    let mut cell = cell_with_two_strategies(SignalKind::Enter, "100")?;
    let mut gateway = permitting_to_seed(
        SimulatedGateway::new(venue("XLON"), 7, start())?,
        &[&object("ACME")],
    )?;
    gateway.seed_touch(&object("ACME"), Side::Sell, dec!("100"), dec!("500"), t(15))?;

    let report = pass(&mut cell, &mut gateway, t(20))?;
    assert_eq!(
        report.signals.len(),
        2,
        "the premise needs two firing strategies"
    );
    assert_eq!(report.orders.len(), 1, "the premise needs one netted order");

    let delta = cell.state_delta(&report, t(20));
    assert_eq!(delta.orders.len(), 1);
    let sent = &delta.orders[0];
    assert_eq!(
        sent.contributors.len(),
        2,
        "the delta named {} contributor(s) for an order two strategies caused",
        sent.contributors.len()
    );
    // The signed shares sum to what the order actually was, so the centre can
    // check the decomposition rather than trust it.
    let summed: Decimal = sent
        .contributors
        .iter()
        .map(|contributor| contributor.signed_size)
        .fold(Decimal::ZERO, |a, b| a + b);
    assert_eq!(summed.abs(), sent.quantity);
    // And each contributor carries the revisions its own strategy read. The
    // strategies here share a feature, so the assertion is that the list is
    // populated at all — an empty one would make the field unattributable.
    for contributor in &sent.contributors {
        assert!(
            !contributor.inputs.is_empty(),
            "{} contributed with no feature revisions, so its share of a fill \
             cannot be traced to the values that caused it",
            contributor.strategy.as_str()
        );
    }
    Ok(())
}

#[test]
fn a_partial_offset_is_crossed_internally_at_the_mid_and_booked_to_both_sides() -> Result<()> {
    // §27.1. Where two strategies partly disagree, the overlapping part is a
    // trade between them: it never needs a venue, and the blueprint calls the
    // record of it a ledger entry and a regulatory expectation rather than an
    // optimisation detail. A cross nobody can point at afterwards is the thing
    // an examiner asks about.
    let mut cell = cell_with_two_strategies(SignalKind::Exit, "40")?;
    let mut gateway = permitting_to_seed(
        SimulatedGateway::new(venue("XLON"), 7, start())?,
        &[&object("ACME")],
    )?;
    gateway.seed_touch(&object("ACME"), Side::Sell, dec!("100"), dec!("500"), t(15))?;
    gateway.seed_touch(&object("ACME"), Side::Buy, dec!("100"), dec!("500"), t(15))?;

    let report = pass(&mut cell, &mut gateway, t(20))?;
    // Premise: they fired, they disagreed, and a remainder survived — so the
    // cross below is a genuine partial offset rather than a total one.
    assert_eq!(
        report.signals.len(),
        2,
        "the fixture needs two firing strategies"
    );
    assert_eq!(
        report.orders.len(),
        1,
        "the premise needs a surviving remainder"
    );

    assert_eq!(
        report.crosses.len(),
        1,
        "the offsetting part was not booked as a cross, so a trade between two \
         of the platform's own strategies happened with no ledger entry"
    );
    let cross = &report.crosses[0];
    // Both sides named. One-sided is not a cross anybody can check.
    assert_eq!(cross.bought.len(), 1, "the buying side was not named");
    assert_eq!(cross.sold.len(), 1, "the selling side was not named");
    assert_ne!(
        cross.bought[0].as_str(),
        cross.sold[0].as_str(),
        "a strategy was recorded as crossing with itself"
    );

    // The matched size is what never needed a venue: gross intent less what
    // was actually sent, halved. Read off the order rather than restated.
    let order = &report.orders[0];
    let gross: Decimal = order
        .contributors
        .iter()
        .map(|contributor| contributor.signed_size.abs())
        .fold(Decimal::ZERO, |a, b| a + b);
    assert!(gross > order.quantity, "the premise failed: nothing offset");
    assert_eq!(
        cross.quantity + cross.quantity + order.quantity,
        gross,
        "the cross and the order do not account for the gross intent"
    );

    // The price is the book's mid, which is a price neither side chose. The
    // book is seeded symmetrically at 100, so the mid is 100.
    //
    // This literal is weaker than it looks, and knowingly so: every intent in a
    // pass is priced off the same mid, so here the mid and
    // `NetIntent::reference_price` are the same number and this assertion
    // cannot tell them apart. A mutation pricing crosses from the reference
    // price — the thing §27.1 forbids by name — passes this whole file. What
    // actually holds the rule is
    // `qip_edge::cell::crossing_tests::a_cross_is_priced_at_the_book_mid_and_not_at_a_price_either_side_chose`,
    // which drives the private seam with a reference price nothing in the book
    // could produce. Do not delete that test on the strength of this one.
    assert_eq!(
        cross.price,
        dec!("100"),
        "the cross was not priced at the mid"
    );

    // And it is in the hash-chained journal, which is the ledger the blueprint
    // means, naming both sides and the price.
    let entry = cell
        .journal()
        .entries()
        .iter()
        .find(|entry| entry.decision.kind() == "crossed_internally")
        .expect("the cross was reported but never journaled, so it is not auditable");
    match &entry.decision {
        Decision::CrossedInternally {
            bought,
            sold,
            price,
            ..
        } => {
            assert_eq!(bought.len(), 1);
            assert_eq!(sold.len(), 1);
            assert_eq!(price, "100");
        }
        other => panic!("the journal recorded {other:?} rather than a cross"),
    }
    Ok(())
}

#[test]
fn a_cross_above_the_forty_percent_cap_is_refused_whole_rather_than_trimmed() -> Result<()> {
    // Two strategies in exact opposition cross one hundred percent of one
    // side and fifty percent of gross intent, which is over the cap. The
    // blueprint's objection is that a persistent internal market forms whose
    // marks drift from reality — and crossing the permitted forty percent and
    // abandoning the rest would build that market anyway, just more slowly.
    // So the cap refuses the whole cross rather than trimming to it.
    let mut cell = cell_with_two_strategies(SignalKind::Exit, "100")?;
    let mut gateway = permitting_to_seed(
        SimulatedGateway::new(venue("XLON"), 7, start())?,
        &[&object("ACME")],
    )?;
    gateway.seed_touch(&object("ACME"), Side::Sell, dec!("100"), dec!("500"), t(15))?;
    gateway.seed_touch(&object("ACME"), Side::Buy, dec!("100"), dec!("500"), t(15))?;

    let report = pass(&mut cell, &mut gateway, t(20))?;
    assert_eq!(
        report.signals.len(),
        2,
        "the fixture needs two firing strategies"
    );
    assert_eq!(
        report.cancelled.len(),
        1,
        "the premise needs a net that fully offset"
    );

    // Refused whole: no cross at any size. A clamp would leave one here.
    assert!(
        report.crosses.is_empty(),
        "the cross was trimmed to the cap rather than refused: {:?}",
        report.crosses
    );
    let refusal = report
        .refusals
        .iter()
        .find(|(gate, _)| gate == "internal_cross_cap")
        .expect("the cap refused nothing, so it is a control that cannot fire");
    assert!(
        refusal.1.contains("forty percent"),
        "the refusal does not name the cap it applied: {}",
        refusal.1
    );
    // Netting still holds: nothing opposing reached the venue either way.
    assert_eq!(gateway.submitted_count(), 0);
    Ok(())
}

#[test]
fn two_strategies_that_agree_are_not_crossed_against_each_other() -> Result<()> {
    // The vacuity guard for the two tests above. Crossing must fire only where
    // intents genuinely offset; a cell that booked a cross for every netted
    // order would pass an assertion that merely counts them.
    let mut cell = cell_with_two_strategies(SignalKind::Enter, "100")?;
    let mut gateway = permitting_to_seed(
        SimulatedGateway::new(venue("XLON"), 7, start())?,
        &[&object("ACME")],
    )?;
    gateway.seed_touch(&object("ACME"), Side::Sell, dec!("100"), dec!("500"), t(15))?;

    let report = pass(&mut cell, &mut gateway, t(20))?;
    assert_eq!(
        report.signals.len(),
        2,
        "the fixture needs two firing strategies"
    );
    assert_eq!(report.orders.len(), 1, "the premise needs one netted order");
    assert_eq!(
        report.orders[0].contributors.len(),
        2,
        "the premise needs both strategies in one net"
    );

    assert!(
        report.crosses.is_empty(),
        "two strategies that agree were crossed against each other, which \
         books a trade that did not happen"
    );
    assert!(
        !report
            .refusals
            .iter()
            .any(|(gate, _)| gate.starts_with("internal_cross")),
        "crossing refused something where there was nothing to cross"
    );
    Ok(())
}

#[test]
fn a_netted_order_spends_every_contributing_strategy_s_own_envelope() -> Result<()> {
    // Netting collapses two strategies into one order, and the capital that
    // order commits has to come out of both envelopes in proportion to what
    // each asked for. Charging it all to one strategy would let the other keep
    // spending capital it has already used, which is a limit that cannot fire.
    let mut cell = cell_with_two_strategies(SignalKind::Exit, "40")?;
    let mut gateway = permitting_to_seed(
        SimulatedGateway::new(venue("XLON"), 7, start())?,
        &[&object("ACME")],
    )?;
    gateway.seed_touch(&object("ACME"), Side::Sell, dec!("100"), dec!("500"), t(15))?;
    gateway.seed_touch(&object("ACME"), Side::Buy, dec!("100"), dec!("500"), t(15))?;

    let report = pass(&mut cell, &mut gateway, t(20))?;
    assert_eq!(report.orders.len(), 1, "the premise needs one netted order");
    let order = &report.orders[0];
    assert_eq!(
        order.contributors.len(),
        2,
        "the premise needs two contributors"
    );

    let delta = cell.state_delta(&report, t(20));
    let charge = |strategy: &str| -> Decimal {
        delta
            .utilisation
            .iter()
            .find(|entry| entry.strategy.as_str() == strategy)
            .map(|entry| entry.utilisation.gross_committed)
            .expect("both strategies are deployed, so both report utilisation")
    };
    let big = charge(STRATEGY);
    let small = charge("book-pressure-two");

    // Both spent something: an all-to-the-largest charge leaves the other at
    // zero and its envelope untouched.
    assert!(
        big.is_positive() && small.is_positive(),
        "one contributor was charged nothing: {big} and {small}"
    );
    // Together they were charged exactly what was sent — not what was asked.
    // Charging each its own unnetted ask would total the gross, which is
    // larger, and would overstate the capital actually at risk.
    assert_eq!(
        big + small,
        order.quantity * order.price,
        "the envelopes together were charged {} for an order worth {}",
        big + small,
        order.quantity * order.price
    );
    // And in the right direction: the strategy that asked for more paid more.
    assert!(
        big > small,
        "the larger contributor was charged {big} against the smaller's {small}"
    );
    Ok(())
}

// --- which way an order goes, proven at the matching engine -----------------

/// The armed book and features, with one strategy of the given kind and no
/// other, so the pass raises exactly one signal and the venue sees exactly
/// one order whose direction is the strategy's.
fn cell_firing_only(kind: SignalKind) -> Result<Cell> {
    let mut config = CellConfig::new(CELL, "europe-west2");
    config = config.with_venue(venue("XLON"));
    let mut cell = Cell::new(config, fed_features("ACME")?)?;
    cell.track(book_at("XLON", "ACME"));
    let (compiled, program) = second_strategy("direction-probe", kind, "100")?;
    cell.deploy_with_pricing(
        compiled,
        program,
        grant_for("direction-probe")?,
        PricingPolicy::Marketable,
    )?;
    Ok(cell)
}

/// One pass against a venue seeded on `resting` only, at the cell's mid.
///
/// Returns what the venue filled and how many *more* orders it holds open
/// after the pass than before it. The seeded touch is itself a resting order
/// and outsizes the cell's, so it rests before and after either way; the
/// difference is the cell's order alone. A limit order can only fill against
/// the opposite side, so an order that fills here took the side `resting`
/// sits on, and one that joins the book is on the same side as it.
fn pass_against(kind: SignalKind, resting: Side) -> Result<(Decimal, usize, BookSide, Decimal)> {
    let mut cell = cell_firing_only(kind)?;
    let mut gateway = permitting_to_seed(
        SimulatedGateway::new(venue("XLON"), 7, start())?,
        &[&object("ACME")],
    )?;
    gateway.seed_touch(&object("ACME"), resting, dec!("100"), dec!("500"), t(15))?;
    let resting_before = gateway.resting_count();
    assert_eq!(
        resting_before, 1,
        "the premise failed: the seeded touch did not rest"
    );

    let report = pass(&mut cell, &mut gateway, t(20))?;
    // Premise: the signal was the kind asked for and the venue accepted the
    // one order, so whatever happened next happened to that order.
    assert_eq!(report.signals.len(), 1, "the strategy did not fire once");
    assert_eq!(report.signals[0].kind, kind, "the signal was not {kind:?}");
    assert_eq!(
        report.orders.len(),
        1,
        "no order reached the venue: {:?}",
        report.refusals
    );
    assert_eq!(gateway.submitted_count(), 1);
    let filled = gateway
        .drain_drop_copies()
        .iter()
        .map(|fill| fill.quantity)
        .fold(Decimal::ZERO, |a, b| a + b);
    let order = &report.orders[0];
    assert!(order.quantity.is_positive(), "the order had no size");
    let joined = gateway.resting_count() - resting_before;
    Ok((filled, joined, order.side, order.quantity))
}

#[test]
fn an_enter_signal_is_a_buy_at_the_matching_engine_filling_against_offers_and_resting_against_bids()
-> Result<()> {
    // The property the whole edge exists to get right, and the one no test
    // asserted: the direction of an `Enter` where it is finally decided,
    // which is the venue's own matching. The cell's `BookSide` is read by the
    // gateway as the side taken, so `Ask` must mean buy *there* — and a buy
    // is the order that trades with resting offers and sits beside resting
    // bids. Both halves are asserted because either alone is satisfied by a
    // venue that fills everything or one that fills nothing.
    let (filled, joined, side, sent) = pass_against(SignalKind::Enter, Side::Sell)?;
    assert_eq!(side, BookSide::Ask, "an Enter did not take the ask");
    assert_eq!(
        filled, sent,
        "an Enter did not trade with the resting offer, so it was not a buy"
    );
    assert_eq!(joined, 0, "a buy that met an offer was left open");

    let (filled, joined, side, _) = pass_against(SignalKind::Enter, Side::Buy)?;
    assert_eq!(side, BookSide::Ask);
    assert_eq!(
        filled,
        Decimal::ZERO,
        "an Enter traded with a resting bid, which only a sell can do"
    );
    assert_eq!(
        joined, 1,
        "the buy did not rest beside the bid it could not trade with"
    );
    Ok(())
}

#[test]
fn an_exit_signal_is_a_sell_at_the_matching_engine_filling_against_bids_and_resting_against_offers()
-> Result<()> {
    // The mirror image, so the test above cannot pass on a venue that fills
    // every order against whatever is there.
    let (filled, joined, side, sent) = pass_against(SignalKind::Exit, Side::Buy)?;
    assert_eq!(side, BookSide::Bid, "an Exit did not hit the bid");
    assert_eq!(
        filled, sent,
        "an Exit did not trade with the resting bid, so it was not a sell"
    );
    assert_eq!(joined, 0, "a sell that met a bid was left open");

    let (filled, joined, side, _) = pass_against(SignalKind::Exit, Side::Sell)?;
    assert_eq!(side, BookSide::Bid);
    assert_eq!(
        filled,
        Decimal::ZERO,
        "an Exit traded with a resting offer, which only a buy can do"
    );
    assert_eq!(
        joined, 1,
        "the sell did not rest beside the offer it could not trade with"
    );
    Ok(())
}
// --- ADR 0084: the release instant, honoured by the pass ---------------------

#[test]
fn an_order_placed_for_a_later_instant_is_held_and_matched_on_the_first_pass_that_reaches_it_and_not_before()
-> Result<()> {
    // The failure this prevents: a gateway that reads `at` as "when it was
    // sent" and matches at once, so a leg the cell held back four
    // milliseconds to meet a slower venue arrives four milliseconds early —
    // and the schedule the cell computed changes nothing. The order must not
    // reach the venue before its instant, and must reach it on the first
    // pass at or after it, driven by the pass instant alone.
    let mut gateway = permitting_to_seed(
        SimulatedGateway::new(venue("XLON"), 7, start())?,
        &[&object("ACME")],
    )?;
    gateway.seed_touch(
        &object("ACME"),
        Side::Sell,
        dec!("100"),
        dec!("100"),
        start(),
    )?;
    let release = start().saturating_add(Duration::from_millis(4));

    gateway.place(
        "order-held",
        &object("ACME"),
        &venue("XLON"),
        BookSide::Ask,
        dec!("10"),
        dec!("100"),
        release,
    )?;
    assert_eq!(gateway.held_count(), 1, "the order was not held");
    assert_eq!(
        gateway.submitted_count(),
        0,
        "the order reached the venue before its release instant"
    );
    assert!(
        gateway.execution_reports().is_empty(),
        "a held order produced a fill"
    );

    gateway.advance_to(start().saturating_add(Duration::from_millis(3)))?;
    assert_eq!(
        gateway.held_count(),
        1,
        "a pass one millisecond short released it"
    );
    assert_eq!(gateway.submitted_count(), 0);

    gateway.advance_to(release)?;
    assert_eq!(
        gateway.held_count(),
        0,
        "the pass at the instant did not release it"
    );
    assert_eq!(
        gateway.submitted_count(),
        1,
        "the released order did not reach the venue"
    );
    let reports = gateway.execution_reports();
    assert_eq!(
        reports.len(),
        1,
        "the released order did not fill against the seeded touch"
    );
    assert_eq!(reports[0].order_id, "order-held");
    // The exchange stamps its fill its own matching latency after the
    // submission, so the exact instant is the venue's; what must hold is
    // that nothing filled before the order was released.
    assert!(
        reports[0].at >= release,
        "the fill at {} predates the release instant {}",
        reports[0].at.to_rfc3339(),
        release.to_rfc3339()
    );
    assert!(
        gateway.unreleased().is_empty(),
        "an order released within tolerance was reported withdrawn"
    );
    Ok(())
}

#[test]
fn a_held_order_whose_instant_a_pass_finds_past_the_tolerance_is_withdrawn_not_sent_late()
-> Result<()> {
    // ADR 0084 §4: refusing rather than guessing. A leg that arrives outside
    // the window its cycle was admitted on is the exposure the schedule was
    // computed to prevent, so a gateway that sent it late would be spending
    // the mechanism's whole benefit to look busy.
    let mut gateway = permitting_to_seed(
        SimulatedGateway::new(venue("XLON"), 7, start())?,
        &[&object("ACME")],
    )?;
    gateway.seed_touch(
        &object("ACME"),
        Side::Sell,
        dec!("100"),
        dec!("100"),
        start(),
    )?;
    let release = start().saturating_add(Duration::from_millis(4));
    gateway.place(
        "order-late",
        &object("ACME"),
        &venue("XLON"),
        BookSide::Ask,
        dec!("10"),
        dec!("100"),
        release,
    )?;
    assert_eq!(
        gateway.held_count(),
        1,
        "the premise failed: the order was not held"
    );

    let late = t(10);
    assert!(
        late.since(release) > DEFAULT_RELEASE_TOLERANCE,
        "the premise failed: the pass is inside the tolerance"
    );
    gateway.advance_to(late)?;
    assert_eq!(
        gateway.submitted_count(),
        0,
        "an order ten seconds past its release instant was sent anyway"
    );
    assert_eq!(gateway.held_count(), 0, "the late order is still held");
    let withdrawn = gateway.unreleased();
    assert_eq!(withdrawn.len(), 1, "the withdrawal was not reported");
    assert_eq!(withdrawn[0].order_id, "order-late");
    assert_eq!(withdrawn[0].scheduled, release);
    assert_eq!(withdrawn[0].lag, late.since(release));
    assert_eq!(withdrawn[0].tolerance, DEFAULT_RELEASE_TOLERANCE);
    assert!(
        gateway.unreleased().is_empty(),
        "the withdrawal was reported twice"
    );
    assert_eq!(
        gateway.resting_count(),
        1,
        "the seeded touch was taken by an order never sent"
    );
    Ok(())
}

#[test]
fn a_pass_instant_earlier_than_the_last_is_refused_by_the_gateway() -> Result<()> {
    // Held orders are keyed on instants the cell computed from an earlier
    // pass; a pass that ran backwards would release them against a `now`
    // that predates the decision.
    let mut gateway = SimulatedGateway::new(venue("XLON"), 7, start())?;
    gateway.advance_to(t(5))?;
    let error = gateway
        .advance_to(t(4))
        .expect_err("a pass that ran backwards was accepted");
    assert_eq!(error.code(), "invalid", "{}", error.message());
    Ok(())
}

#[test]
fn an_order_naming_a_venue_this_gateway_does_not_reach_is_refused_on_the_send_path_as_it_is_on_the_cancel_path()
-> Result<()> {
    // `cancel` has refused a foreign venue since it was written and `place`
    // did not, which is an asymmetry an audit found rather than a failure:
    // the two read as a pair and were not one. Had it been reachable, an
    // order the cell decided for one venue would have been submitted to
    // another's exchange and then reported back under both names — two
    // records of one order, and the louder one wrong.
    let mut gateway = permitting_to_seed(
        SimulatedGateway::new(venue("XLON"), 7, start())?,
        &[&object("ACME")],
    )?;
    gateway.seed_touch(
        &object("ACME"),
        Side::Sell,
        dec!("100"),
        dec!("100"),
        start(),
    )?;

    // The premise first: this gateway does send an order that names its own
    // venue. Without this half the refusal below would also pass on a
    // gateway that refused everything.
    gateway.place(
        "order-home",
        &object("ACME"),
        &venue("XLON"),
        BookSide::Bid,
        dec!("10"),
        dec!("100"),
        start(),
    )?;
    assert_eq!(
        gateway.submitted_count(),
        1,
        "the premise failed: an order naming this gateway's own venue was not sent"
    );

    let error = gateway
        .place(
            "order-foreign",
            &object("ACME"),
            &venue("XNAS"),
            BookSide::Bid,
            dec!("10"),
            dec!("100"),
            start(),
        )
        .expect_err("an order naming a venue this gateway does not reach was sent");
    assert_eq!(error.code(), "denied", "{}", error.message());
    // Both names, because a refusal that gives only one of them leaves the
    // operator unable to tell which half of the pair is misconfigured.
    assert!(
        error.message().contains("XNAS") && error.message().contains("XLON"),
        "the refusal does not name both venues: {}",
        error.message()
    );
    assert!(
        error.message().contains("order-foreign"),
        "the refusal does not name the order it refused: {}",
        error.message()
    );
    assert_eq!(
        gateway.submitted_count(),
        1,
        "the refused order reached the venue anyway"
    );
    assert_eq!(
        gateway.held_count(),
        0,
        "the refused order was held rather than refused"
    );

    // The other half of the pair, asserted here because the defect was the
    // gap between them and a test of one alone cannot see a gap.
    let refused_cancel = gateway
        .cancel("order-home", &object("ACME"), &venue("XNAS"), t(1))
        .expect_err("a cancel naming a venue this gateway does not reach was accepted");
    assert_eq!(
        refused_cancel.code(),
        "denied",
        "{}",
        refused_cancel.message()
    );
    Ok(())
}

#[test]
fn a_replay_manifest_built_from_the_gateways_settings_names_them_and_a_gateway_with_other_settings_yields_other_assumptions_and_a_different_config_digest()
-> Result<()> {
    // The failure this prevents: a manifest whose assumptions were written as
    // prose, so a run under a venue that refuses a fifth of orders reproduced
    // under a text describing one that refuses none, and nobody could say the
    // fill model had changed.
    use qip_contracts::replay::{AppliedReadings, PassMarker, ReplayManifest};
    let at = start();
    let orderly = SimulatedGateway::new(venue("XLON"), 7, at)?;
    let refusing = SimulatedGateway::with_rejection_probability(venue("XLON"), 7, 0.2, at)?;
    // Premise: both gateways build and the production default is the one
    // `new` uses.
    assert_eq!(
        orderly.replay_assumptions(),
        assumptions_of(&SimulatedGateway::default_settings())
    );

    let a = orderly.replay_assumptions();
    let b = refusing.replay_assumptions();
    assert_ne!(a, b, "other settings must render other assumptions");
    assert!(
        a.fill.contains("no order is refused"),
        "the orderly gateway states that it refuses nothing: {}",
        a.fill
    );
    assert!(b.fill.contains("0.2"), "{}", b.fill);

    let marker = |digest: String| PassMarker {
        cell: "london-1".to_string(),
        session: "session".to_string(),
        pass: 1,
        now_ns: 1,
        tape_digest: "tape".to_string(),
        tape_from: 0,
        tape_to: 0,
        control: Vec::new(),
        readings: AppliedReadings::default(),
        config_digest: digest,
        plan_digest: "plan".to_string(),
        gateway_seed: 7,
        binary_version: "test".to_string(),
    };
    let digest_a = widen_config_digest("cell-config", &SimulatedGateway::default_settings());
    let digest_b = widen_config_digest(
        "cell-config",
        &qip_brokers::exchange::ExchangeSettings {
            rejection_probability: 0.2,
            ..SimulatedGateway::default_settings()
        },
    );
    assert_ne!(digest_a, digest_b, "other settings must change the digest");

    let versions = SimulatedGateway::replay_model_versions();
    let first = ReplayManifest::with_assumptions(marker(digest_a), a, versions.clone())?;
    let second = ReplayManifest::with_assumptions(marker(digest_b), b, versions)?;
    assert_ne!(
        first.reproducibility_hash(),
        second.reproducibility_hash(),
        "two runs under different fill models must not share a reproducibility hash"
    );
    Ok(())
}

/// A register recording, for each of `actions` on each of `objects` at
/// `venue` in `paper`, a venue, product and jurisdiction permission. A
/// fixture.
fn permissions_for(
    venue: &str,
    actions: &[CreationAction],
    objects: &[&ObjectId],
) -> Result<CreationPermissions> {
    let mut permissions = CreationPermissions::new();
    for object in objects {
        for action in actions {
            let request = CreationRequest::new(*action, venue, object.as_str(), "paper");
            for authority in CreationAuthority::ALL {
                permissions.record(authority, &request, "test fixture")?;
            }
        }
    }
    Ok(permissions)
}

/// The permissions a listing on demand of each of `objects` at `venue`
/// needs: a recorded venue, product and jurisdiction permission for each, to
/// create it and to list it, since listing on demand invents the instrument
/// (R12-COVERAGE-5107). A fixture.
fn listing_permissions(venue: &str, objects: &[&ObjectId]) -> Result<CreationPermissions> {
    permissions_for(
        venue,
        &[CreationAction::Create, CreationAction::List],
        objects,
    )
}

/// An admission to create `object` at `venue`, minted by a register holding
/// all three permissions.
fn creation_admission(venue: &str, object: &ObjectId) -> Result<CreationAdmission> {
    let request = CreationRequest::new(CreationAction::Create, venue, object.as_str(), "paper");
    listing_permissions(venue, &[object])?.admit(&request)
}

/// An admission to list `object` at `venue`, minted by a register holding
/// all three permissions.
fn listing_admission(venue: &str, object: &ObjectId) -> Result<CreationAdmission> {
    let request = CreationRequest::new(CreationAction::List, venue, object.as_str(), "paper");
    listing_permissions(venue, &[object])?.admit(&request)
}

/// `gateway`, permitted to list each of `objects` on demand: a recorded
/// venue, product and jurisdiction permission for each (R12-COVERAGE-5107).
/// A fixture; the refusal without one is proven by
/// `an_instrument_nobody_permitted_is_never_listed_whether_placed_against_or_seeded`.
fn permitting(gateway: SimulatedGateway, objects: &[&ObjectId]) -> Result<SimulatedGateway> {
    let permissions = listing_permissions(gateway.venue(), objects)?;
    gateway.with_listing_permissions(permissions, "paper")
}

/// `gateway`, permitted to list each of `objects` and to seed liquidity into
/// it: the `List` and the `Seed` permission, each from all three
/// authorities. For the tests here that seed a touch, because permission to
/// list is not permission to seed (R12-COVERAGE-5107); the refusal of a seed
/// under `List` alone is proven by
/// `permission_to_list_an_instrument_is_not_permission_to_seed_it_and_a_refused_seed_lists_and_rests_nothing`.
fn permitting_to_seed(
    gateway: SimulatedGateway,
    objects: &[&ObjectId],
) -> Result<SimulatedGateway> {
    let permissions = permissions_for(
        gateway.venue(),
        &[
            CreationAction::Create,
            CreationAction::List,
            CreationAction::Seed,
        ],
        objects,
    )?;
    gateway.with_listing_permissions(permissions, "paper")
}

// --- R12-COVERAGE-5107: a market nobody permitted is never created ----------

/// The failure this prevents: until 2026-10-24 the gateway listed any id
/// handed to `place` or `seed_touch`, so an instrument nobody had permitted —
/// no venue rulebook entry, no product approval, no legal opinion — came into
/// existence at the venue the moment the cell or a tape named it. An
/// independent skeptic found it (R12-COVERAGE-5107). Every listing path is
/// driven here against a register that does not admit the instrument — none
/// at all, one for another instrument, one for another jurisdiction — and the
/// last half lists the same instrument under a register that does, so the
/// refusals cannot be a gateway that refuses everything.
#[test]
fn an_instrument_nobody_permitted_is_never_listed_whether_placed_against_or_seeded() -> Result<()> {
    let unpermitted = object("NOBODY");
    let permitted_instead = object("SOMEBODY");
    let refusal = "no market may be created here";

    // A gateway as `SimulatedGateway::new` builds one, which nobody has handed
    // a permission to.
    let mut bare = SimulatedGateway::new(venue("XLON"), 7, start())?;
    assert!(
        bare.listing(&unpermitted).is_none(),
        "the premise failed: the venue already lists the instrument, so nothing below could \
         create it"
    );
    let placed = bare
        .place(
            "order-bare",
            &unpermitted,
            &venue("XLON"),
            BookSide::Ask,
            dec!("10"),
            dec!("100"),
            start(),
        )
        .expect_err("a gateway nobody permitted listed an instrument to place against it");
    assert!(
        placed.message().contains(refusal),
        "the placement was refused, but not as a market nobody permitted: {}",
        placed.message()
    );
    assert!(
        bare.listing(&unpermitted).is_none(),
        "the refused placement listed the instrument anyway"
    );
    assert_eq!(
        bare.submitted_count(),
        0,
        "the refused placement reached the venue"
    );
    // A held order is listed at placement too (ADR 0084), so the hold is no
    // way round the refusal.
    let held = bare
        .place(
            "order-held",
            &unpermitted,
            &venue("XLON"),
            BookSide::Ask,
            dec!("10"),
            dec!("100"),
            t(1),
        )
        .expect_err("a held order listed an instrument nobody permitted");
    assert!(
        held.message().contains(refusal),
        "the held placement was refused, but not as a market nobody permitted: {}",
        held.message()
    );
    assert_eq!(bare.held_count(), 0, "the refused order is held anyway");
    assert!(
        bare.listing(&unpermitted).is_none(),
        "the refused hold listed the instrument anyway"
    );
    let seeded = bare
        .seed_touch(&unpermitted, Side::Sell, dec!("100"), dec!("10"), start())
        .expect_err("a seeded touch listed an instrument nobody permitted");
    assert!(
        seeded.message().contains(refusal),
        "the seeded touch was refused, but not as a market nobody permitted: {}",
        seeded.message()
    );
    assert!(
        bare.listing(&unpermitted).is_none(),
        "the refused seed listed the instrument anyway"
    );
    assert_eq!(
        bare.resting_count(),
        0,
        "the refused seed rested liquidity anyway"
    );

    // Permitted to list a different instrument: a permission is for exactly
    // the product it names.
    let mut other = permitting(
        SimulatedGateway::new(venue("XLON"), 7, start())?,
        &[&permitted_instead],
    )?;
    let error = other
        .place(
            "order-other",
            &unpermitted,
            &venue("XLON"),
            BookSide::Ask,
            dec!("10"),
            dec!("100"),
            start(),
        )
        .expect_err("a permission for one instrument listed another");
    assert_eq!(error.code(), "denied", "{}", error.message());
    assert!(
        error.message().contains(refusal),
        "the placement was refused, but not as a market nobody permitted: {}",
        error.message()
    );
    assert!(
        other.listing(&unpermitted).is_none(),
        "a permission for one instrument listed another"
    );

    // Every permission this instrument needs, recorded for one jurisdiction,
    // and a gateway told it trades in another.
    let mut elsewhere = SimulatedGateway::new(venue("XLON"), 7, start())?
        .with_listing_permissions(listing_permissions("XLON", &[&unpermitted])?, "elsewhere")?;
    let error = elsewhere
        .place(
            "order-elsewhere",
            &unpermitted,
            &venue("XLON"),
            BookSide::Ask,
            dec!("10"),
            dec!("100"),
            start(),
        )
        .expect_err("a permission recorded in one jurisdiction listed in another");
    assert_eq!(error.code(), "denied", "{}", error.message());
    assert!(
        error.message().contains(refusal),
        "the placement was refused, but not as a market nobody permitted: {}",
        error.message()
    );
    assert!(
        elsewhere.listing(&unpermitted).is_none(),
        "a permission recorded in one jurisdiction listed in another"
    );

    // A register offered with no jurisdiction is refused rather than held:
    // a gateway that silently refused everything would read as configured.
    let blank = SimulatedGateway::new(venue("XLON"), 7, start())?
        .with_listing_permissions(listing_permissions("XLON", &[&unpermitted])?, "  ");
    assert!(
        blank.is_err(),
        "listing permissions offered with a blank jurisdiction were accepted"
    );

    // The same instrument, at the same venue, under a register permitting it
    // in the jurisdiction the gateway names: listed, and stamped synthetic.
    // Without this half every refusal above would also pass on a gateway
    // that refused everything.
    let mut admitted = permitting(
        SimulatedGateway::new(venue("XLON"), 7, start())?,
        &[&unpermitted],
    )?;
    assert!(
        admitted.listing(&unpermitted).is_none(),
        "the premise failed: the venue already lists the instrument"
    );
    admitted.place(
        "order-admitted",
        &unpermitted,
        &venue("XLON"),
        BookSide::Ask,
        dec!("10"),
        dec!("100"),
        start(),
    )?;
    let listing = admitted
        .listing(&unpermitted)
        .expect("placing against a permitted instrument did not list it");
    assert_eq!(
        listing.provenance.licensing,
        LicensingClass::Synthetic,
        "a listing the simulator invented is not licensed as synthetic"
    );
    assert_eq!(
        admitted.submitted_count(),
        1,
        "the permitted placement did not reach the venue"
    );
    Ok(())
}

/// The failure this prevents: until 2026-10-24 the gateway asked the register
/// for an admission once, when it listed an instrument, and returned early
/// for every instrument it already listed. Replacing the register with
/// `permit_listings` therefore changed nothing about anything listed under
/// the old one — it kept trading, kept taking seeded depth and kept taking
/// flow on the strength of a permission nobody held any more. An independent
/// skeptic found it (R12-COVERAGE-5107). Every way an order or depth reaches
/// a listed instrument is driven after the register is replaced — a
/// placement now, a placement held for later, a held order placed before
/// the lapse and released after it, a seeded touch and taking flow — and
/// none reaches the venue. The last half trades an instrument the new
/// register does permit, so the refusals cannot be a gateway refusing
/// everything.
#[test]
fn an_instrument_whose_permission_has_lapsed_is_refused_at_every_placement_and_seed_and_nothing_reaches_the_venue()
-> Result<()> {
    let lapsing = object("LAPSING");
    let kept = object("KEPT");
    let xlon = venue("XLON");
    let mut gateway = permitting_to_seed(
        SimulatedGateway::new(xlon.clone(), 7, start())?,
        &[&lapsing, &kept],
    )?;

    // Listed, seeded and traded under the first register, with one order
    // held for a later instant so the release path has something to release.
    gateway.seed_touch(&lapsing, Side::Sell, dec!("100"), dec!("10"), start())?;
    gateway.place(
        "order-before",
        &lapsing,
        &xlon,
        BookSide::Ask,
        dec!("1"),
        dec!("100"),
        start(),
    )?;
    gateway.place(
        "order-held-before",
        &lapsing,
        &xlon,
        BookSide::Ask,
        dec!("1"),
        dec!("100"),
        t(5),
    )?;
    assert!(
        gateway.listing(&lapsing).is_some(),
        "the premise failed: the instrument was never listed, so nothing below is a lapse"
    );
    assert_eq!(
        gateway.submitted_count(),
        1,
        "the premise failed: the permitted placement did not reach the venue"
    );
    assert_eq!(
        gateway.held_count(),
        1,
        "the premise failed: nothing is held for the release path to release"
    );
    let depth = gateway.quotes();
    assert!(
        depth
            .iter()
            .any(|book| book.object_id == lapsing && !book.asks.is_empty()),
        "the premise failed: the seeded touch rests nothing, so an unchanged book proves \
         nothing: {depth:?}"
    );

    // The register is replaced by one that still permits KEPT and no longer
    // permits LAPSING.
    gateway.permit_listings(
        permissions_for(
            "XLON",
            &[
                CreationAction::Create,
                CreationAction::List,
                CreationAction::Seed,
            ],
            &[&kept],
        )?,
        "paper",
    )?;
    let lapsed = "obj-LAPSING is listed at XLON, but a listing is not a standing permission";
    let to_list = "to list obj-LAPSING at XLON in paper needs";

    let now = gateway
        .place(
            "order-after",
            &lapsing,
            &xlon,
            BookSide::Ask,
            dec!("1"),
            dec!("100"),
            start(),
        )
        .expect_err("an instrument whose permission had lapsed was still traded");
    let later = gateway
        .place(
            "order-held-after",
            &lapsing,
            &xlon,
            BookSide::Ask,
            dec!("1"),
            dec!("100"),
            t(6),
        )
        .expect_err("an order against a lapsed instrument was held for later");
    let flow = gateway
        .seed_aggressor(&lapsing, Side::Buy, dec!("100"), dec!("1"), start())
        .expect_err("a lapsed instrument still took flow");
    for (path, refusal) in [("placement", &now), ("hold", &later), ("flow", &flow)] {
        assert_eq!(refusal.code(), "denied", "{path}: {}", refusal.message());
        assert!(
            refusal.message().contains(lapsed) && refusal.message().contains(to_list),
            "the {path} was refused, but not as a listing whose permission lapsed: {}",
            refusal.message()
        );
    }
    let seeded = gateway
        .seed_touch(&lapsing, Side::Sell, dec!("100"), dec!("10"), start())
        .expect_err("a lapsed instrument still took seeded depth");
    assert_eq!(seeded.code(), "denied", "{}", seeded.message());
    assert!(
        seeded.message().contains(lapsed)
            && seeded
                .message()
                .contains("to seed obj-LAPSING at XLON in paper needs"),
        "the seed was refused, but not as a listing whose permission lapsed: {}",
        seeded.message()
    );
    assert_eq!(gateway.held_count(), 1, "the refused order was held anyway");

    // The order held while the permission stood is admitted again at its
    // release, and refused: the pass that reaches it sends nothing, and the
    // refusal reaches the cell as a withdrawal carrying it.
    gateway.advance_to(t(5))?;
    let withdrawn = gateway.unreleased();
    assert_eq!(withdrawn.len(), 1, "{withdrawn:?}");
    let refusal = withdrawn[0]
        .refused
        .as_deref()
        .expect("the release was withdrawn as late, not as refused");
    assert!(
        refusal.contains(lapsed) && refusal.contains(to_list),
        "the release was refused, but not as a listing whose permission lapsed: {refusal}"
    );

    assert_eq!(
        gateway.submitted_count(),
        1,
        "an order against the lapsed instrument reached the venue"
    );
    assert_eq!(
        gateway.quotes(),
        depth,
        "depth was seeded into or taken from the lapsed instrument's book"
    );

    // The instrument the new register does permit lists, seeds and trades.
    gateway.seed_touch(&kept, Side::Sell, dec!("100"), dec!("10"), t(5))?;
    gateway.place(
        "order-kept",
        &kept,
        &xlon,
        BookSide::Ask,
        dec!("1"),
        dec!("100"),
        t(5),
    )?;
    assert_eq!(
        gateway.submitted_count(),
        2,
        "the instrument the new register permits did not reach the venue"
    );
    Ok(())
}

/// The failure this prevents: until 2026-10-24 `seed_touch` — and
/// `TapeDriver::seed` through it — listed an instrument and rested depth in
/// it under a `List` admission alone. EXEC-007 records `Seed` as its own
/// action because putting liquidity into a market is not listing it, and a
/// register that read one as the other had widened itself; an independent
/// skeptic found the gateway doing exactly that (R12-COVERAGE-5107). A
/// gateway permitted to list and not to seed is refused before and after the
/// instrument is listed, and leaves no listing and no depth behind; one
/// permitted to seed and not to list is refused too, because seeding lists
/// first; and one permitted both seeds, so the refusals are not a gateway
/// that refuses every seed.
/// One held order refused at release does not strand the orders held beside
/// it.
///
/// `advance_to` used to take a whole instant's orders out of the hold and
/// return on the first refusal, so the orders behind the refused one were
/// neither sent nor reported, and the cell went on believing them sent. A
/// lapsed listing permission made that reachable from an ordinary pass (found
/// by the R12-COVERAGE-5107 edge-gateway lane). Two orders are held for the
/// same instant, the first on an instrument whose permission then lapses:
/// the release names the refused order and still sends the second, on time.
///
/// Since 2026-10-24 the refused order is not error text: `advance_to`
/// succeeds and the refused order comes back through `Placer::unreleased`
/// carrying the gateway's refusal, which is the seam the cell closes,
/// journals and counts a withdrawn order on.
///
/// Mutations: return on the first refusal in `advance_to`, as it used to,
/// and the second order is neither held nor sent; drop the refused order
/// instead of pushing it onto `unreleased` and the cell is told nothing.
#[test]
fn a_held_order_refused_at_release_does_not_strand_the_orders_held_beside_it() -> Result<()> {
    let lapsing = object("LAPSING");
    let kept = object("KEPT");
    let xlon = venue("XLON");
    let mut gateway = permitting_to_seed(
        SimulatedGateway::new(xlon.clone(), 7, start())?,
        &[&lapsing, &kept],
    )?;
    gateway.seed_touch(&lapsing, Side::Sell, dec!("100"), dec!("10"), start())?;
    gateway.seed_touch(&kept, Side::Sell, dec!("100"), dec!("10"), start())?;
    for (order_id, instrument) in [("held-lapsing", &lapsing), ("held-kept", &kept)] {
        gateway.place(
            order_id,
            instrument,
            &xlon,
            BookSide::Ask,
            dec!("1"),
            dec!("100"),
            t(5),
        )?;
    }
    assert_eq!(
        (gateway.held_count(), gateway.submitted_count()),
        (2, 0),
        "the premise failed: the two orders are not both held and unsent"
    );
    gateway.permit_listings(
        permissions_for(
            "XLON",
            &[CreationAction::List, CreationAction::Seed],
            &[&kept],
        )?,
        "paper",
    )?;

    gateway.advance_to(t(5))?;
    assert_eq!(
        (gateway.held_count(), gateway.submitted_count()),
        (0, 1),
        "the order held beside the refused one was not sent at its instant"
    );
    let withdrawn = gateway.unreleased();
    assert_eq!(
        withdrawn
            .iter()
            .map(|order| (order.order_id.as_str(), order.refused.is_some()))
            .collect::<Vec<_>>(),
        vec![("held-lapsing", true)],
        "the refused order, and only it, is withdrawn carrying its refusal: {withdrawn:?}"
    );
    Ok(())
}

/// R12-COVERAGE-5107: listing on demand invents the instrument, so the
/// gateway asks its register for `create` as well as `list`. Until
/// 2026-10-24 it asked for `list` alone, and a register that permitted an
/// instrument to be listed had, without anybody recording it, permitted it
/// to be brought into existence. A gateway permitted to list and seed and
/// not to create is refused by a placement and by a seed, names the missing
/// creation permission, and leaves no listing, no order and no depth; one
/// permitted to create too lists it.
///
/// Mutation: in `ensure_listed`, ask for `CreationAction::List` in place of
/// `CreationAction::Create` and the refusal comes from the venue rather than
/// from the gateway's register, without naming the creation permission
/// missing.
#[test]
fn an_instrument_the_register_permits_to_list_but_not_to_create_is_never_invented() -> Result<()> {
    let subject = object("NOCREATE");
    let xlon = venue("XLON");
    let mut no_create = SimulatedGateway::new(xlon.clone(), 7, start())?.with_listing_permissions(
        permissions_for(
            "XLON",
            &[CreationAction::List, CreationAction::Seed],
            &[&subject],
        )?,
        "paper",
    )?;
    let to_create = "to create obj-NOCREATE at XLON in paper needs";
    let placed = no_create
        .place(
            "order-no-create",
            &subject,
            &xlon,
            BookSide::Ask,
            dec!("1"),
            dec!("100"),
            start(),
        )
        .expect_err("an instrument nobody permitted to be created was invented by a placement");
    let seeded = no_create
        .seed_touch(&subject, Side::Sell, dec!("100"), dec!("10"), start())
        .expect_err("an instrument nobody permitted to be created was invented by a seed");
    for (path, refusal) in [("placement", &placed), ("seed", &seeded)] {
        assert_eq!(refusal.code(), "denied", "{path}: {}", refusal.message());
        assert!(
            refusal.message().contains(to_create)
                && refusal
                    .message()
                    .contains("these are missing (venue, product, jurisdiction)"),
            "the {path} was refused, but not for want of a creation permission: {}",
            refusal.message()
        );
    }
    assert!(
        no_create.listing(&subject).is_none(),
        "the instrument was invented anyway"
    );
    assert_eq!(no_create.submitted_count(), 0, "an order reached the venue");
    assert_eq!(no_create.resting_count(), 0, "depth rested anyway");

    // Contrast: with `create` recorded too, the same placement lists it.
    let mut permitted = permitting(
        SimulatedGateway::new(xlon.clone(), 7, start())?,
        &[&subject],
    )?;
    permitted.place(
        "order-create",
        &subject,
        &xlon,
        BookSide::Ask,
        dec!("1"),
        dec!("100"),
        start(),
    )?;
    assert!(permitted.listing(&subject).is_some());
    Ok(())
}

#[test]
fn permission_to_list_an_instrument_is_not_permission_to_seed_it_and_a_refused_seed_lists_and_rests_nothing()
-> Result<()> {
    let subject = object("LISTONLY");
    let xlon = venue("XLON");
    let to_seed = "to seed obj-LISTONLY at XLON in paper needs";

    let mut list_only = permitting(
        SimulatedGateway::new(xlon.clone(), 7, start())?,
        &[&subject],
    )?;
    assert!(
        list_only.listing(&subject).is_none(),
        "the premise failed: the venue already lists the instrument"
    );
    let refused = list_only
        .seed_touch(&subject, Side::Sell, dec!("100"), dec!("10"), start())
        .expect_err("a permission to list an instrument seeded liquidity into it");
    assert_eq!(refused.code(), "denied", "{}", refused.message());
    assert!(
        refused.message().contains(to_seed)
            && refused
                .message()
                .contains("these are missing (venue, product, jurisdiction)"),
        "the seed was refused, but not for want of a seed permission: {}",
        refused.message()
    );
    assert!(
        list_only.listing(&subject).is_none(),
        "the refused seed listed the instrument anyway"
    );
    assert_eq!(
        list_only.resting_count(),
        0,
        "the refused seed rested liquidity anyway"
    );

    // Listed by a placement, which `List` does permit, and still not seeded.
    list_only.place(
        "order-list-only",
        &subject,
        &xlon,
        BookSide::Ask,
        dec!("1"),
        dec!("100"),
        start(),
    )?;
    assert!(
        list_only.listing(&subject).is_some(),
        "the premise failed: the permitted placement did not list the instrument"
    );
    let resting = list_only.resting_count();
    let depth = list_only.quotes();
    let refused = list_only
        .seed_touch(&subject, Side::Sell, dec!("101"), dec!("10"), start())
        .expect_err("a listed instrument took seeded depth under a permission to list");
    assert_eq!(refused.code(), "denied", "{}", refused.message());
    assert!(
        refused.message().contains(to_seed),
        "the seed was refused, but not for want of a seed permission: {}",
        refused.message()
    );
    assert_eq!(
        list_only.resting_count(),
        resting,
        "the refused seed rested liquidity anyway"
    );
    assert_eq!(
        list_only.quotes(),
        depth,
        "the refused seed changed the book"
    );

    // Permitted to seed and not to list: a seed lists first, so it is
    // refused there and leaves nothing behind.
    let mut seed_only = SimulatedGateway::new(xlon.clone(), 7, start())?.with_listing_permissions(
        permissions_for("XLON", &[CreationAction::Seed], &[&subject])?,
        "paper",
    )?;
    let refused = seed_only
        .seed_touch(&subject, Side::Sell, dec!("100"), dec!("10"), start())
        .expect_err("a permission to seed listed an instrument nobody permitted to be listed");
    assert!(
        refused
            .message()
            .contains("to list obj-LISTONLY at XLON in paper needs"),
        "the seed was refused, but not for want of a listing permission: {}",
        refused.message()
    );
    assert!(
        seed_only.listing(&subject).is_none(),
        "a seed under a permission to seed alone listed the instrument"
    );
    assert_eq!(
        seed_only.resting_count(),
        0,
        "a seed under a permission to seed alone rested liquidity"
    );

    // Permitted both: listed, and the depth rests.
    let mut both = permitting_to_seed(
        SimulatedGateway::new(xlon.clone(), 7, start())?,
        &[&subject],
    )?;
    both.seed_touch(&subject, Side::Sell, dec!("100"), dec!("10"), start())?;
    assert!(
        both.listing(&subject).is_some(),
        "a seed permitted to list and to seed did not list the instrument"
    );
    assert_eq!(
        both.resting_count(),
        1,
        "a seed permitted to list and to seed rested nothing"
    );
    Ok(())
}
