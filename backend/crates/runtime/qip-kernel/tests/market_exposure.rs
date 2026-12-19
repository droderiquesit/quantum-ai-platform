//! The book's basis and gap exposure are measured and recorded every cycle
//! (R12-RISK-4095, ADR 0690).
//!
//! The row names price, volatility, gap, basis, Greeks, factor and
//! causal-driver exposure. Basis and gap had a per-candidate input and a
//! stress world and no figure on the cycle a reader holds; these tests drive
//! a whole `Platform::run_cycle` and read `CycleReport::risk_discovery`, the
//! same surface the journal seals, so a figure that exists only in a helper
//! no cycle calls cannot satisfy them.

#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::float_cmp)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_core::error::Result;
use qip_core::time::{Duration, Timestamp};
use qip_core::{Context, Decimal, ObjectId, dec};
use qip_execution_engine::order::Side;
use qip_financial::universe::Universe;
use qip_kernel::config::{PlatformConfig, paper_hedge_candidates};
use qip_kernel::hedge::HOLDING_DAYS;
use qip_kernel::platform::Platform;
use qip_kernel::survival::SurvivalPolicy;
use qip_market::bar::{Bar, Interval};
use qip_market::quote::{Trade, TradeCondition};
use qip_market_ingestion::adapter::SensedRecord;
use qip_observability::Telemetry;
use qip_reasoning_engine::redteam::ReviewPolicy;
use qip_risk::hedge_search::BASIS_QUANTILE;
use qip_risk::limits::{Limit, LimitKind, LimitSet};

const COMMITTED: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../../data/datasets/universe.json"
);
const EXPOSED: &str = "OBJ00000000000000000NWSC";
const SUBJECT: &str = "OBJ00000000000000000VNTG";

fn start() -> Timestamp {
    Timestamp::from_civil(2026, 10, 1)
}

fn catalogue() -> Universe {
    let text = std::fs::read_to_string(COMMITTED).expect("the committed catalogue is readable");
    qip_financial::catalogue::load(&text, start())
        .expect("the committed catalogue loads")
        .universe
}

fn leverage_only() -> LimitSet {
    LimitSet::new("hedge-candidates-test").with(
        Limit::new("max-leverage", LimitKind::MaxLeverage { limit: 3.0 })
            .with_rationale("gross exposure is capped at 3x equity"),
    )
}

fn platform(universe: Universe) -> Result<Platform> {
    let candidates = paper_hedge_candidates(&universe);
    let config = PlatformConfig {
        initial_equity: dec!("1000000"),
        review: ReviewPolicy {
            minimum_surviving_confidence: 0.10,
            ..ReviewPolicy::default()
        },
        ..PlatformConfig::default()
    }
    .with_hedge_candidates(candidates);
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let mut platform = Platform::new(
        config,
        context,
        Telemetry::silent(),
        universe,
        leverage_only(),
    )?;
    platform.set_survival_policy(SurvivalPolicy::shipped());
    Ok(platform)
}

fn bar(object: &str, at: Timestamp, open: f64, close: f64) -> SensedRecord {
    SensedRecord::Bar(Box::new(Bar {
        object_id: ObjectId::from_string(object),
        venue: "XNYS".to_string(),
        interval: Interval::Day,
        open_time: at,
        open: Decimal::from_f64(open).expect("a price"),
        high: Decimal::from_f64(open.max(close) * 1.002).expect("a price"),
        low: Decimal::from_f64(open.min(close) * 0.998).expect("a price"),
        close: Decimal::from_f64(close).expect("a price"),
        volume: dec!("1000000"),
        trade_count: 5_000,
        vwap: Decimal::from_f64((open + close) / 2.0),
        quality: Default::default(),
    }))
}

/// A quiet series ending in `drop` on its last bar.
fn tape(object: &str, phase: f64, drop: f64) -> Vec<SensedRecord> {
    let mut price = 100.0_f64;
    (0..120)
        .map(|i| {
            let noise = ((i as f64 * 0.7548776662 + phase) % 1.0 - 0.5) * 0.008;
            let last = if i == 119 { drop } else { 0.0 };
            let open = price;
            price *= 1.0 + noise + last;
            let at = start().saturating_sub(Duration::from_days(120 - i));
            bar(object, at, open, price)
        })
        .collect()
}

/// A print in every catalogue name, which is the only thing that gives a
/// candidate a reference price to be sized against.
fn print_every_name(platform: &mut Platform, universe: &Universe, at: Timestamp) {
    let prints: Vec<SensedRecord> = universe
        .iter()
        .map(|record| {
            SensedRecord::Trade(Trade {
                object_id: record.object_id.clone(),
                venue: record.venue.clone(),
                at,
                capture_time: at,
                sequence: None,
                price: dec!("100"),
                size: Decimal::from_int(100),
                aggressor: None,
                condition: TradeCondition::Regular,
                trade_id: None,
                quality: Default::default(),
            })
        })
        .collect();
    let count = prints.len();
    assert_eq!(
        platform.observe(prints),
        count,
        "every print must reach the snapshot"
    );
}

fn finding<'a>(
    report: &'a qip_kernel::cycle::CycleReport,
    exposure: &str,
) -> &'a qip_kernel::cycle::ExposureFinding {
    report
        .risk_discovery
        .market_exposure
        .iter()
        .find(|found| found.exposure == exposure)
        .unwrap_or_else(|| panic!("the cycle reported no {exposure} finding"))
}

fn book_with_a_short_leg() -> Result<(Platform, Universe)> {
    let universe = catalogue();
    let mut platform = platform(catalogue())?;
    platform.observe(tape(EXPOSED, 0.0, -0.09));
    platform.observe(tape(SUBJECT, 0.0, -0.09));
    // Long 720,000 of one name and short 100,000 of another: the short is a
    // held leg carried against a net-long book, which is what the basis
    // figure prices.
    // A short needs a stated borrow; shorting is refused without one.
    platform.observe_borrow(SUBJECT, dec!("100000"), start(), start())?;
    for (object, side, quantity, id) in [
        (EXPOSED, Side::Buy, dec!("7200"), "prop-long"),
        (SUBJECT, Side::Sell, dec!("1000"), "prop-short"),
    ] {
        let order = platform.order_from(
            ObjectId::from_string(object),
            side,
            quantity,
            dec!("100"),
            id,
            vec![format!("hyp-{id}")],
            start(),
        );
        platform.submit_order(order, start())?;
    }
    print_every_name(&mut platform, &universe, start());
    Ok((platform, universe))
}

#[test]
fn a_cycle_reports_the_basis_of_the_hedge_leg_the_book_holds_and_no_bound_decides_it() -> Result<()>
{
    let (mut platform, universe) = book_with_a_short_leg()?;
    let declared = paper_hedge_candidates(&universe);
    let basis_volatility = declared
        .iter()
        .find(|candidate| candidate.instrument.as_str() == SUBJECT)
        .expect("premise: the short name is a declared hedge candidate")
        .basis_volatility;

    let report = platform.run_cycle(start().saturating_add(Duration::from_days(1)));
    let basis = finding(&report, "basis");

    // Premise first: a figure was measured, not skipped.
    let figure = basis
        .figure
        .unwrap_or_else(|| panic!("basis was not measured: {}", basis.detail));
    // The held leg's notional is whatever the book holds in the short name,
    // read back from the platform rather than assumed from the order.
    let held = platform
        .positions_at_cost()
        .get(SUBJECT)
        .map(|(quantity, price)| (*quantity * *price).abs().to_f64())
        .expect("premise: the book holds the short name");
    assert!(held > 0.0, "premise: a short leg is held");
    let expected = held * basis_volatility * HOLDING_DAYS.sqrt() * BASIS_QUANTILE;
    assert!(
        (figure - expected).abs() <= expected * 1e-9,
        "basis {figure} against {expected} for a {held} leg"
    );
    // No owner has stated a bound, so the finding says so rather than
    // passing.
    assert_eq!(basis.verdict, "unbounded");
    assert_eq!(basis.bound, None);
    Ok(())
}

#[test]
fn a_book_holding_no_leg_against_itself_measures_a_zero_basis_not_an_absent_one() -> Result<()> {
    let universe = catalogue();
    let mut platform = platform(catalogue())?;
    platform.observe(tape(EXPOSED, 0.0, -0.09));
    let order = platform.order_from(
        ObjectId::from_string(EXPOSED),
        Side::Buy,
        dec!("7200"),
        dec!("100"),
        "prop-long-only",
        vec!["hyp-long-only".to_string()],
        start(),
    );
    platform.submit_order(order, start())?;
    print_every_name(&mut platform, &universe, start());

    let report = platform.run_cycle(start().saturating_add(Duration::from_days(1)));
    let basis = finding(&report, "basis");
    assert_eq!(basis.figure, Some(0.0), "{}", basis.detail);
    assert_eq!(basis.verdict, "unbounded");
    Ok(())
}

/// R12-RISK-4095: book gamma and vega reach the cycle's record as findings,
/// not only the two convexity limits no shipped limits file names. A book of
/// linear names measures zero for both — a measurement, which is the point:
/// before this, a book nobody had bounded for convexity said nothing about
/// it at all, and "flat" and "never asked" read the same.
///
/// Mutation: drop the gamma and vega rows from `market_exposure_findings`
/// (each `finding` call fails here as absent).
#[test]
fn a_cycle_records_the_books_gamma_and_vega_as_findings_measured_on_a_linear_book() -> Result<()> {
    let (mut platform, _universe) = book_with_a_short_leg()?;
    let report = platform.run_cycle(start().saturating_add(Duration::from_days(1)));
    assert!(
        !platform.positions_at_cost().is_empty(),
        "premise: the book holds positions"
    );
    for greek in ["gamma", "vega"] {
        let found = finding(&report, greek);
        assert_eq!(found.figure, Some(0.0), "{greek}: {}", found.detail);
        assert_eq!(found.verdict, "unbounded", "{greek}");
        assert_eq!(found.bound, None, "{greek}");
    }
    Ok(())
}

#[test]
fn a_cycle_reports_the_gap_of_the_worst_tail_world_as_a_loss_on_the_books_equity() -> Result<()> {
    let (mut platform, _universe) = book_with_a_short_leg()?;
    let report = platform.run_cycle(start().saturating_add(Duration::from_days(1)));
    let gap = finding(&report, "gap");

    let stress = platform
        .stress_report()
        .expect("premise: the cycle's SIMULATE stage produced a stress report");
    let worst = stress
        .tail_worlds
        .iter()
        .map(|world| world.loss_fraction)
        .fold(f64::NEG_INFINITY, f64::max);
    assert!(
        !stress.tail_worlds.is_empty() && worst > 0.0,
        "premise: a tail world took something from the book"
    );
    let figure = gap
        .figure
        .unwrap_or_else(|| panic!("gap was not measured: {}", gap.detail));
    let expected = worst * platform.equity().to_f64();
    assert!(
        (figure - expected).abs() <= expected * 1e-9,
        "gap {figure} against {expected}"
    );
    assert_eq!(gap.verdict, "unbounded");
    Ok(())
}

#[test]
fn the_exposure_findings_are_sealed_on_the_journal_entry_the_cycle_replays_from() -> Result<()> {
    let (mut platform, _universe) = book_with_a_short_leg()?;
    let report = platform.run_cycle(start().saturating_add(Duration::from_days(1)));
    assert_eq!(
        report.risk_discovery.market_exposure.len(),
        4,
        "premise: basis, gap, gamma and vega were all reported"
    );
    let entries = platform.journal_entries()?;
    let entry = entries.last().expect("the cycle sealed a journal entry");
    assert_eq!(
        entry.risk_discovery.as_ref().map(|d| &d.market_exposure),
        Some(&report.risk_discovery.market_exposure)
    );
    Ok(())
}

/// R12-RISK-4095, the Greeks through a whole cycle (reader round 80). A book
/// holding one long option and one short option, each with catalogue Greeks
/// that are not zero and not equal, runs `Platform::run_cycle`. The gamma and
/// vega findings on the report must equal what the gamma and vega *limits*
/// read: the sum over the **gross** marked notionals, so a short leg adds its
/// sensitivity and never nets against the long one. That is the restrictive
/// reading (by the triangle inequality the gross figure is never below the
/// netted one), and it is what `risk_state_from` hands both the limits and
/// `market_exposure_findings`, so the figure a limit refused on and the one
/// the desk was shown cannot differ. The linear test above measures zero for
/// both, and so cannot tell a gross sum from a netted one, nor a vega taken
/// over equity from a raw one.
///
/// Until this lane the finding's detail called the figure "signed" and the
/// qip-risk test called it "net of its short leg", both true only of a
/// caller that hands in signed notionals, which the kernel does not.
/// Netting the short leg would ease a control and is proposed as a decision,
/// not done.
///
/// Mutations, each failing here: feed `signed_position_notionals` into
/// `book_convexity` in `discover_risk` (the short nets: gamma and vega read
/// low); drop the division by equity from the vega finding in
/// `market_exposure_findings`; `record_convexity` returning `None` for an
/// option (the findings go `unmeasured` and carry no figure).
#[test]
fn a_cycle_measures_the_gross_gamma_and_vega_of_a_held_option_and_a_short_one() -> Result<()> {
    use qip_financial::asset_class::{InstrumentType, Sector};
    use qip_financial::extensions::{
        ExerciseStyle, Extension, OptionDetails, OptionType, SettlementStyle,
    };
    use qip_financial::object::FinancialObject;
    use qip_financial::quality::Provenance;
    use qip_financial::risk_profile::Greeks;

    const LONG: &str = "obj-AAA-C";
    const SHORT: &str = "obj-AAA-D";
    let liquidity =
        || qip_financial::costs::LiquidityProfile::listed(Decimal::from_int(50_000_000), 3.0);
    let option = |id: &str, gamma: f64, vega: f64| {
        FinancialObject::builder(
            ObjectId::from_string(id),
            id,
            InstrumentType::Option,
            liquidity(),
        )
        .venue("XNYS")
        .sector(Sector::InformationTechnology)
        .underlying(ObjectId::from_string("obj-AAA"))
        .price(dec!("5"))
        .contract_multiplier(Decimal::from_int(100))
        .extension(Extension::Option(OptionDetails {
            underlying_object_id: "obj-AAA".into(),
            strike: dec!("100"),
            expiry: Timestamp::from_civil(2027, 1, 15),
            option_type: OptionType::Call,
            exercise_style: ExerciseStyle::European,
            contract_multiplier: Decimal::from_int(100),
            settlement: SettlementStyle::Cash,
            implied_volatility: 0.25,
            greeks: Greeks {
                delta: 0.5,
                gamma,
                vega,
                ..Greeks::default()
            },
            open_interest: 10_000,
        }))
        .provenance(Provenance::synthetic("test", start()))
        .build(start())
        .expect("valid option")
    };
    // Gamma and vega differ between the legs, so the sum, the difference and
    // the gross all read differently.
    let (long_gamma, long_vega, short_gamma, short_vega) = (0.02, 0.30, 0.05, 0.10);
    let mut universe = Universe::new();
    universe
        .insert(
            FinancialObject::builder(
                ObjectId::from_string("obj-AAA"),
                "AAA",
                InstrumentType::CommonStock,
                liquidity(),
            )
            .venue("XNYS")
            .sector(Sector::InformationTechnology)
            .price(dec!("100"))
            .provenance(Provenance::synthetic("test", start()))
            .build(start())
            .expect("valid stock"),
        )
        .expect("insertable");
    universe
        .insert(option(LONG, long_gamma, long_vega))
        .expect("insertable");
    universe
        .insert(option(SHORT, short_gamma, short_vega))
        .expect("insertable");

    let limits = LimitSet::new("greeks-cycle").with(
        Limit::new(
            "order-notional",
            LimitKind::MaxOrderNotional {
                limit: Decimal::from_int(100_000_000),
            },
        )
        .with_rationale("wide enough that nothing here is refused"),
    );
    let config = PlatformConfig::default();
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let mut platform = Platform::new(config, context, Telemetry::silent(), universe, limits)?;
    let mut bars = Vec::new();
    for id in ["obj-AAA", LONG, SHORT] {
        let price = if id == "obj-AAA" {
            dec!("100")
        } else {
            dec!("5")
        };
        for i in 0..30 {
            bars.push(SensedRecord::Bar(Box::new(Bar {
                object_id: ObjectId::from_string(id),
                venue: "XNYS".to_string(),
                interval: Interval::Day,
                open_time: start().saturating_sub(Duration::from_days(30 - i)),
                open: price,
                high: price,
                low: price,
                close: price,
                volume: dec!("1000000"),
                trade_count: 5_000,
                vwap: Some(price),
                quality: Default::default(),
            })));
        }
    }
    platform.observe(bars);
    platform.observe_borrow(SHORT, dec!("1000"), start(), start())?;
    for (id, side, quantity, name) in [
        (LONG, Side::Buy, dec!("1000"), "prop-long-option"),
        (SHORT, Side::Sell, dec!("600"), "prop-short-option"),
    ] {
        let order = platform.order_from(
            ObjectId::from_string(id),
            side,
            quantity,
            dec!("5"),
            name,
            vec![format!("hyp-{name}")],
            start(),
        );
        platform.submit_order(order, start())?;
    }
    let report = platform.run_cycle(start().saturating_add(Duration::from_days(1)));

    let state = platform.risk_state_from(platform.risk_figures());
    let lots = platform.positions_at_cost();
    let per_notional = |greek: f64| greek * 100.0 / 5.0;
    let signed = |id: &str, gamma: f64, vega: f64| {
        let gross = state
            .position_notionals
            .get(id)
            .copied()
            .unwrap_or(Decimal::ZERO)
            .to_f64();
        let sign = match lots.get(id) {
            Some((quantity, _)) if quantity.is_negative() => -1.0,
            Some((quantity, _)) if quantity.is_positive() => 1.0,
            _ => 0.0,
        };
        (
            gross,
            sign * gross * per_notional(gamma),
            sign * gross * per_notional(vega),
        )
    };
    let (long_gross, long_g, long_v) = signed(LONG, long_gamma, long_vega);
    let (short_gross, short_g, short_v) = signed(SHORT, short_gamma, short_vega);
    assert!(
        long_gross > 0.0 && short_gross > 0.0,
        "premise: the book holds both legs ({long_gross}, {short_gross})"
    );
    assert!(
        lots.get(SHORT)
            .is_some_and(|(quantity, _)| quantity.is_negative()),
        "premise: the second option is held short"
    );
    let expected_gamma = long_g.abs() + short_g.abs();
    let netted_gamma = (long_g + short_g).abs();
    let expected_vega = (long_v.abs() + short_v.abs()) / state.equity.to_f64();
    assert!(
        netted_gamma > 0.0 && (expected_gamma - netted_gamma).abs() > 1e-6,
        "premise: the gross and the netted gamma differ, so a netting change is visible"
    );

    let gamma = finding(&report, "gamma");
    let vega = finding(&report, "vega");
    let close = |observed: Option<f64>, expected: f64| {
        observed.is_some_and(|value| (value - expected).abs() <= 1e-9 * expected.max(1.0))
    };
    assert!(
        close(gamma.figure, expected_gamma),
        "gamma finding {:?} is not the gross sum {expected_gamma}: {}",
        gamma.figure,
        gamma.detail
    );
    assert!(
        close(vega.figure, expected_vega),
        "vega finding {:?} is not gross vega / equity {expected_vega}: {}",
        vega.figure,
        vega.detail
    );
    assert_eq!(gamma.verdict, "unbounded");
    assert_eq!(vega.verdict, "unbounded");
    Ok(())
}
