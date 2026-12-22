//! What the platform did, what it declined, and what both cost it.
//!
//! Three composed capabilities are observed here, and each is observed through
//! an effect a public [`Platform`] call actually produced: the outcome capture
//! that records a refusal on the same hash chain as a fill, the demand
//! forecaster fitted from the fills the loop has seen, and the compute meter
//! that charges every cycle for having been run.

// The workspace denies `panic_in_result_fn` for production code, where an
// assertion that aborts a `Result`-returning function is a bug. In a test the
// assertion is the deliverable, and `?` is what keeps the setup readable.
#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_capital_fabric::plan::RefusalReason;
use qip_capital_fabric::{
    CapitalLocation, DemandKind, RealisedDemand, Region, SettlementConvention,
};
use qip_contracts::edge::DeductionKind;
use qip_contracts::signal::StrategyId;
use qip_contracts::venue::{VenueClass, VenueId};
use qip_core::error::Result;
use qip_core::time::{Duration, Timestamp};
use qip_core::{Context, Currency, Decimal, ObjectId, dec};
use qip_cost_router::IntelligenceTier;
use qip_execution_engine::order::Side;
use qip_financial::asset_class::{InstrumentType, Sector};
use qip_financial::object::FinancialObject;
use qip_financial::quality::{DataQuality, Provenance};
use qip_financial::universe::Universe;
use qip_kernel::central::{ArbitragePolicy, CentralConfig, WhitelistedMarket, WhitelistedVenue};
use qip_kernel::config::PlatformConfig;
use qip_kernel::cycle::Stage;
use qip_kernel::hedge_review::HedgePolicyDeclaration;
use qip_kernel::platform::Platform;
use qip_market::bar::{Bar, Interval};
use qip_market_ingestion::adapter::SensedRecord;
use qip_observability::Telemetry;
use qip_risk::hedge::HedgeAxis;
use qip_risk::limits::{Limit, LimitKind, LimitSet};
use qip_simulation_engine::costs::CostModel;
use qip_twin::asof::TwinMarket;
use qip_twin::capture::Action;

/// The liquidity every fixture in this file states, because nothing states it
/// for them any more.
///
/// [`qip_financial::costs::LiquidityProfile`] has no `Default`: the one it had
/// asserted a 10bp quote and a one-session exit for any instrument at all, and
/// `MinLiquidity` and `MaxDaysToLiquidate` — controls whose job is to veto
/// trading — read exactly those two figures. A fixture may state its own
/// premise; it may not inherit one nobody wrote down. A liquid listed name on
/// five million units a day, quoted at three basis points.
fn fixture_liquidity() -> qip_financial::costs::LiquidityProfile {
    qip_financial::costs::LiquidityProfile::listed(qip_core::Decimal::from_int(5_000_000), 3.0)
}

// --- fixtures ---------------------------------------------------------------

fn start() -> Timestamp {
    Timestamp::from_secs(1_760_000_000)
}

fn object(symbol: &str) -> ObjectId {
    ObjectId::from_string(format!("obj-{symbol}"))
}

fn universe() -> Universe {
    let mut universe = Universe::new();
    for symbol in ["AAA", "BBB"] {
        universe
            .insert(
                FinancialObject::builder(
                    object(symbol),
                    symbol,
                    InstrumentType::CommonStock,
                    fixture_liquidity(),
                )
                .venue("XNYS")
                .sector(Sector::InformationTechnology)
                .price(dec!("100"))
                .provenance(Provenance::synthetic("test", start()))
                .build(start())
                .expect("valid object"),
            )
            .expect("insertable");
    }
    universe
}

fn limits() -> LimitSet {
    LimitSet::new("kernel-test")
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

/// A limit the book cannot satisfy: twice equity held in cash.
///
/// Deliberately unsatisfiable, because the property under test is what the
/// platform records when a control rules against it, and a control that never
/// rules cannot be observed doing so.
fn unsatisfiable_limits() -> LimitSet {
    LimitSet::new("kernel-test-breaching").with(
        Limit::new("min-cash-buffer", LimitKind::MinCashBuffer { limit: 2.0 })
            .with_rationale("a floor no book of this size can be over"),
    )
}

fn platform_with(config: PlatformConfig, limits: LimitSet) -> Result<Platform> {
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let mut platform = Platform::new(config, context, Telemetry::silent(), universe(), limits)?;
    // R12-RISK-4096: an order on an instrument nothing has priced is refused,
    // so the instrument these fixtures trade has observed a close. BBB is
    // left unpriced on purpose: a test of a hedge with no history needs it so.
    platform.observe_close("obj-AAA", dec!("100"), start());
    Ok(platform)
}

fn platform(config: PlatformConfig) -> Result<Platform> {
    platform_with(config, limits())
}

/// Daily bars either side of the decision instant, so a counterfactual has
/// somewhere to enter and somewhere to exit.
fn twin_bars(symbol: &str, before: i64, after: i64) -> Vec<Bar> {
    let mut price = 100.0_f64;
    (0..(before + after))
        .map(|i| {
            let noise = ((i as f64 * 0.7548776662) % 1.0 - 0.5) * 0.008;
            let open = price;
            price *= 1.0 + noise;
            let at = start().saturating_sub(Duration::from_days(before - i));
            Bar {
                object_id: object(symbol),
                venue: "XNYS".to_string(),
                interval: Interval::Day,
                open_time: at,
                open: Decimal::from_f64(open).unwrap(),
                high: Decimal::from_f64(open.max(price) * 1.002).unwrap(),
                low: Decimal::from_f64(open.min(price) * 0.998).unwrap(),
                close: Decimal::from_f64(price).unwrap(),
                volume: dec!("1000000"),
                trade_count: 5_000,
                vwap: Decimal::from_f64((open + price) / 2.0),
                quality: DataQuality::default(),
            }
        })
        .collect()
}

fn observations(symbol: &str, count: usize) -> Vec<SensedRecord> {
    twin_bars(symbol, count as i64, 0)
        .into_iter()
        .map(|bar| SensedRecord::Bar(Box::new(bar)))
        .collect()
}

/// Send one order that the controls accept, and hand back its id.
fn fill_one(platform: &mut Platform, at: Timestamp) -> Result<qip_core::ids::OrderId> {
    let order = platform.order_from(
        object("AAA"),
        Side::Buy,
        dec!("1000"),
        dec!("100"),
        "prop-1",
        vec!["hyp-1".to_string()],
        at,
    );
    let order_id = order.order_id.clone();
    platform.submit_order(order, at)?;
    Ok(order_id)
}

// --- the outcome capture ----------------------------------------------------

#[test]
fn a_fill_and_a_refusal_land_on_the_same_chain() -> Result<()> {
    // The audit's finding: a platform that records only its trades can say what
    // it earned and not what it declined. Both go on one chain, counted by one
    // tally, or the second number does not exist.
    let mut platform = platform(PlatformConfig::default())?;
    assert!(platform.outcomes().is_empty());

    fill_one(&mut platform, start())?;

    // An order tracing to no hypothesis is refused by the control path.
    let untraceable = platform.order_from(
        object("AAA"),
        Side::Buy,
        dec!("1000"),
        dec!("100"),
        "prop-2",
        Vec::new(),
        start(),
    );
    assert!(platform.submit_order(untraceable, start()).is_err());

    let capture = platform.outcomes();
    capture.verify()?;
    assert!(
        !capture.taken().is_empty(),
        "the accepted order must be on the chain: {:?}",
        capture.tally()
    );
    assert!(
        !capture.refusals().is_empty(),
        "and so must the refused one: {:?}",
        capture.tally()
    );

    // The refusal names the control that produced it, so refusals can be
    // counted by cause rather than by however the message was worded.
    let refusal = capture
        .refusals()
        .into_iter()
        .find(|entry| matches!(entry.decision.action, Action::Rejected { .. }))
        .expect("a rejected order");
    let Action::Rejected { gate, .. } = &refusal.decision.action else {
        unreachable!("filtered above")
    };
    assert!(
        !gate.is_empty(),
        "a refusal with no named gate cannot be tallied"
    );

    // Nothing moved on a refusal, and the row exists anyway: a refusal with no
    // outcome row is indistinguishable from a decision nobody made.
    assert_eq!(refusal.outcome.realised_pnl(), Decimal::ZERO);
    assert_eq!(refusal.outcome.filled_quantity(), Decimal::ZERO);
    Ok(())
}

#[test]
fn the_capture_chain_verifies_across_every_kind_of_record() -> Result<()> {
    let mut platform = platform(PlatformConfig::default())?;
    platform.observe(observations("AAA", 120));
    for step in 0..3 {
        let at = start().saturating_add(Duration::from_mins(5 * step));
        fill_one(&mut platform, at)?;
        platform.run_cycle(at);
    }
    platform.outcomes().verify()?;
    assert!(
        platform.outcomes().len() >= 6,
        "{:?}",
        platform.outcomes().tally()
    );
    // Everything on the chain is traceable, which is what makes it
    // reconstructable after the fact.
    for entry in platform.outcomes().entries() {
        assert!(!entry.trace().as_str().is_empty());
        assert!(!entry.digest.is_empty());
    }
    Ok(())
}

#[test]
fn a_risk_control_that_rules_against_the_book_is_recorded_during_a_cycle() -> Result<()> {
    // The refusal path inside `run_cycle`. A control that ruled and left no
    // record is a refusal nobody can count.
    let mut platform = platform_with(PlatformConfig::default(), unsatisfiable_limits())?;
    let report = platform.run_cycle(start());

    let act = report.stage(Stage::Act).expect("act ran");
    assert!(
        !act.problems.is_empty(),
        "a blocked book must say so: {}",
        act.detail
    );
    let ruling = platform
        .outcomes()
        .refusals()
        .into_iter()
        .find(|entry| {
            matches!(
                entry.decision.action,
                Action::RiskDecision { allowed: false, .. }
            )
        })
        .map(|entry| entry.decision.clone());
    let ruling = ruling.expect("the monitor's ruling must be on the chain");
    assert_eq!(ruling.correlation, report.correlation_id);
    assert!(!ruling.rationale.is_empty());
    platform.outcomes().verify()?;
    Ok(())
}

#[test]
fn the_learn_stage_reports_what_was_captured() -> Result<()> {
    let mut platform = platform(PlatformConfig::default())?;
    let quiet = platform.run_cycle(start());
    assert!(
        !quiet
            .stage(Stage::Learn)
            .expect("learn ran")
            .detail
            .contains("captured"),
        "an empty capture is not worth a clause"
    );

    fill_one(&mut platform, start())?;
    let report = platform.run_cycle(start());
    let detail = &report.stage(Stage::Learn).expect("learn ran").detail;
    assert!(detail.contains("outcome(s) captured"), "{detail}");
    assert!(detail.contains("taken"), "{detail}");
    Ok(())
}

#[test]
fn the_alternatives_to_a_trade_are_priced_and_stay_simulated() -> Result<()> {
    // Everything a counterfactual produces is `Simulated`, and there is no
    // conversion out of it. The realised total is therefore unchanged by
    // evaluating any number of alternatives — which is the property that stops
    // a twin from becoming a machine for flattering the P&L.
    let mut platform = platform(PlatformConfig::default())?;
    let order_id = fill_one(&mut platform, start())?;
    let realised_before = platform.outcomes().realised_pnl();

    let mut market = TwinMarket::new(twin_bars("AAA", 90, 30), CostModel::liquid_equity(), 20)?;
    let set = platform.evaluate_alternatives(&order_id, &mut market)?;

    assert!(!set.is_empty(), "the menu produces alternatives");
    assert_eq!(set.decided_at, start());
    assert!(
        set.by_kind("do_not_trade").is_some(),
        "not trading is always an alternative"
    );
    assert_eq!(
        platform.outcomes().realised_pnl(),
        realised_before,
        "pricing an alternative cannot move realised P&L"
    );
    // The forgone total is carried in the type that cannot join the realised
    // line, and it is still nil here because nothing was recorded as missed.
    assert!(
        platform.outcomes().forgone().as_f64_for_statistics().abs() < f64::EPSILON,
        "nothing was recorded as declined, so nothing was forgone"
    );
    Ok(())
}

/// A deployment that has whitelisted a second venue and declared a hedge.
fn config_with_a_second_venue_and_a_hedge() -> PlatformConfig {
    let arbitrage = ArbitragePolicy {
        strategy: StrategyId::new("central-momentum"),
        funding_instrument: "USD".to_string(),
        venues: [(
            "XALT".to_string(),
            WhitelistedVenue {
                class: VenueClass::Exchange,
                taker_cost: dec!("0.0005"),
                simulated: true,
            },
        )]
        .into_iter()
        .collect(),
        markets: vec![WhitelistedMarket {
            venue: "XALT".to_string(),
            market: "AAA-USD@XALT".to_string(),
            base: "AAA".to_string(),
            quote: "USD".to_string(),
            costs: None,
            base_terms: None,
            quote_terms: None,
        }],
        start_sizes: [("AAA".to_string(), dec!("100"))].into_iter().collect(),
    };
    let hedge = HedgePolicyDeclaration::new(
        "technology-concentration",
        HedgeAxis::Sector,
        "InformationTechnology",
        object("BBB"),
        dec!("1"),
    );
    PlatformConfig::default()
        .with_central(CentralConfig {
            arbitrage: Some(arbitrage),
            ..CentralConfig::default()
        })
        .with_hedge_policies(vec![hedge])
}

#[test]
fn a_scored_decision_is_compared_against_a_different_venue_and_a_different_hedge() -> Result<()> {
    // R12-CAPITAL-4091. `AlternativeMenu::standard` names no venue and no
    // hedge, so until the platform widened it every scored decision carried
    // neither arm and "no regret on venue or hedge" was a question never
    // asked. The menu is read off the configuration at assembly, and the
    // production market the LEARN stage builds carries the hedge
    // instrument's bars, because the twin refuses to size a hedge it has no
    // history for and would otherwise refuse the whole set.
    let mut platform = platform(config_with_a_second_venue_and_a_hedge())?;
    let menu = platform.counterfactuals().menu();
    assert_eq!(
        menu.venue.as_ref().map(|option| option.venue.as_str()),
        Some("XALT"),
        "the premise: the menu names the whitelisted venue"
    );
    assert_eq!(
        menu.hedge
            .as_ref()
            .map(|(instrument, _)| instrument.clone()),
        Some(object("BBB")),
        "the premise: the menu names the declared hedge"
    );
    platform.observe(observations("AAA", 90));
    platform.observe(observations("BBB", 90));
    let order_id = fill_one(&mut platform, start())?;

    // Priced against a market the test holds: both arms are in the set.
    let mut bars = twin_bars("AAA", 90, 30);
    bars.extend(twin_bars("BBB", 90, 30));
    let mut market = TwinMarket::new(bars, CostModel::liquid_equity(), 20)?;
    let set = platform.evaluate_alternatives(&order_id, &mut market)?;
    assert!(
        set.by_kind("do_not_trade").is_some(),
        "the premise: the set was priced"
    );
    let venue = set
        .by_kind("different_venue")
        .expect("a scored decision carries the different-venue alternative");
    assert_eq!(
        venue.counterfactual_action,
        qip_twin::counterfactual::Alternative::DifferentVenue {
            venue: VenueId::new("XALT"),
        }
    );
    let hedge = set
        .by_kind("different_hedge")
        .expect("a scored decision carries the different-hedge alternative");
    assert_eq!(
        hedge.counterfactual_action,
        qip_twin::counterfactual::Alternative::DifferentHedge {
            hedge: object("BBB"),
            ratio: dec!("1"),
        }
    );

    // Priced on the production path: the LEARN stage's own market holds the
    // hedge instrument's bars, so the fill is scored rather than refused.
    assert_eq!(
        platform.filled_awaiting_score(),
        1,
        "the premise: one fill waits"
    );
    platform.observe(
        twin_bars("AAA", 0, 5)
            .into_iter()
            .chain(twin_bars("BBB", 0, 5))
            .map(|bar| SensedRecord::Bar(Box::new(bar)))
            .collect(),
    );
    let later = platform.run_cycle(start().saturating_add(Duration::from_days(3)));
    let learn = later.stage(Stage::Learn).expect("learn ran");
    assert!(
        !learn.detail.contains("unscored"),
        "the fill was refused rather than priced: {}",
        learn.detail
    );
    assert_eq!(platform.filled_awaiting_score(), 0);
    let scores = platform.fill_scores();
    assert_eq!(
        scores
            .iter()
            .filter(|score| score.order_id == order_id)
            .count(),
        1,
        "the fill was not priced: {:?}",
        learn.detail
    );
    Ok(())
}

/// R12-CAPITAL-4091, decision 17: the committed alternatives fail closed to
/// "no arm", never to "all sets refused". A declared hedge on an instrument
/// the platform holds no bars for drops that one arm, and the fill is still
/// scored with every other arm, the declared venue included. Before the
/// fallback the twin refused the whole set for the one hedge it could not
/// size, and every fill went unscored the moment a hedge was declared on an
/// instrument without history.
///
/// Mutation: remove the unpriceable-hedge fallback in
/// `Platform::evaluate_alternatives` and the fill goes unscored.
#[test]
fn a_declared_hedge_with_no_bars_drops_that_arm_and_the_fill_is_still_scored() -> Result<()> {
    use qip_kernel::counterfactual_alternatives::{CounterfactualAlternatives, HedgeArm, VenueArm};
    let declared = CounterfactualAlternatives {
        hedge: Some(HedgeArm {
            instrument: object("BBB"),
            ratio: dec!("1"),
        }),
        hedge_absent_reason: None,
        venue: Some(VenueArm {
            name: "XALT".to_string(),
            taker_cost: dec!("0.0005"),
        }),
        venue_absent_reason: None,
    };
    let mut platform =
        platform(PlatformConfig::default().with_counterfactual_alternatives(declared))?;
    let menu = platform.counterfactuals().menu();
    assert_eq!(
        menu.hedge
            .as_ref()
            .map(|(instrument, _)| instrument.clone()),
        Some(object("BBB")),
        "premise: the menu names the declared hedge"
    );
    assert!(
        menu.venue.is_some(),
        "premise: the menu names the declared venue"
    );
    // Bars for the traded instrument only: none is ever held for BBB.
    platform.observe(observations("AAA", 90));
    let order_id = fill_one(&mut platform, start())?;

    let mut market = TwinMarket::new(twin_bars("AAA", 90, 30), CostModel::liquid_equity(), 20)?;
    let set = platform.evaluate_alternatives(&order_id, &mut market)?;
    assert!(
        set.by_kind("different_hedge").is_none(),
        "a hedge with no history was priced"
    );
    assert!(
        set.by_kind("different_venue").is_some(),
        "the venue arm was dropped with the hedge"
    );

    assert_eq!(
        platform.filled_awaiting_score(),
        1,
        "premise: one fill waits"
    );
    platform.observe(
        twin_bars("AAA", 0, 5)
            .into_iter()
            .map(|bar| SensedRecord::Bar(Box::new(bar)))
            .collect(),
    );
    let later = platform.run_cycle(start().saturating_add(Duration::from_days(3)));
    let learn = later.stage(Stage::Learn).expect("learn ran");
    assert_eq!(
        platform.filled_awaiting_score(),
        0,
        "the fill was left unscored: {}",
        learn.detail
    );
    assert_eq!(
        platform
            .fill_scores()
            .iter()
            .filter(|score| score.order_id == order_id)
            .count(),
        1,
        "the fill was not priced: {}",
        learn.detail
    );
    Ok(())
}

#[test]
fn an_order_the_platform_never_sent_has_no_alternatives_to_price() -> Result<()> {
    let platform = platform(PlatformConfig::default())?;
    let mut market = TwinMarket::new(twin_bars("AAA", 90, 30), CostModel::liquid_equity(), 20)?;
    let error = platform
        .evaluate_alternatives(
            &qip_core::ids::OrderId::from_string("ord-never"),
            &mut market,
        )
        .unwrap_err();
    assert!(
        error.message().contains("nothing to counterfact"),
        "{error}"
    );
    Ok(())
}

// --- the capital fabric -----------------------------------------------------

#[test]
fn a_fill_is_the_demand_observation_the_forecaster_is_fitted_on() -> Result<()> {
    let mut platform = platform(PlatformConfig::default())?;
    assert!(platform.demand_lanes().is_empty());
    assert!(
        platform
            .forecast_capital_demand(start(), Duration::from_days(1))
            .is_empty(),
        "a lane the fabric has never observed gets no forecast rather than a default one"
    );

    fill_one(&mut platform, start())?;
    let lanes = platform.demand_lanes();
    assert_eq!(lanes.len(), 1, "{lanes:?}");
    assert_eq!(lanes[0].1, DemandKind::Cash);

    // Recorded at `fill.at`, not the order's submission instant: the
    // simulated broker's default latency (50ms) lands the fill after
    // `start()`. Forecasting from `start()` itself would be asking about an
    // instant before the observation existed — exactly the leakage
    // DemandForecaster::forecast now refuses — so this reads from a moment
    // that has actually seen the fill, the same guarantee the real DECIDE
    // stage has structurally: its own fills always land in ACT, later in the
    // same cycle whose `now` it already fixed.
    let after_the_fill = start().saturating_add(Duration::from_millis(50));
    let forecasts = platform.forecast_capital_demand(after_the_fill, Duration::from_days(1));
    assert_eq!(forecasts.len(), 1);
    let interval = forecasts[0].interval();
    assert!(
        interval.width().is_positive(),
        "a point forecast wearing an interval's clothes is the failure this floor prevents"
    );
    assert!(interval.lower() <= interval.point() && interval.point() <= interval.upper());
    assert!(forecasts[0].needed_by() > after_the_fill);
    Ok(())
}

#[test]
fn the_decide_stage_reports_where_capital_will_be_needed() -> Result<()> {
    let mut platform = platform(PlatformConfig::default())?;
    let quiet = platform.run_cycle(start());
    assert!(
        !quiet
            .stage(Stage::Decide)
            .expect("decide ran")
            .detail
            .contains("funding lane"),
        "an unobserved book forecasts nothing"
    );

    fill_one(&mut platform, start())?;
    // Same reasoning as the forecaster test above: the fill lands 50ms after
    // `start()` (the simulated broker's default latency), so the cycle that
    // is meant to see it in DECIDE has to run at or after that instant.
    let after_the_fill = start().saturating_add(Duration::from_millis(50));
    let report = platform.run_cycle(after_the_fill);
    let detail = &report.stage(Stage::Decide).expect("decide ran").detail;
    assert!(detail.contains("funding lane(s) forecast"), "{detail}");
    Ok(())
}

/// ADR 0159 decision 21 at the seam a cycle crosses: the lanes DECIDE forecasts
/// are offered to the `Forecast` contract, and only a lane with enough readings
/// to have measured its uncertainty split is taken. One reading cannot state a
/// split, so it is counted as not stated rather than converted with a made-up
/// figure; several readings can.
///
/// Mutation: make `DemandForecast::to_forecast` accept a forecast with no split
/// (fill it with zeros) and the one-reading cycle reports it stated.
#[test]
fn the_decide_stage_counts_the_forecast_lanes_the_contract_will_take_and_a_single_reading_is_not_one()
-> Result<()> {
    let stated = |detail: &str| -> usize {
        let marker = " of them stated as contract forecast(s)";
        let before = &detail[..detail.find(marker).expect("the DECIDE line reports it")];
        before
            .rsplit(' ')
            .next()
            .and_then(|count| count.parse().ok())
            .expect("a count precedes the marker")
    };

    // One fill, one reading: the lane is forecast and cannot be stated.
    let mut single = platform(PlatformConfig::default())?;
    fill_one(&mut single, start())?;
    let report = single.run_cycle(start().saturating_add(Duration::from_millis(50)));
    let detail = report
        .stage(Stage::Decide)
        .expect("decide ran")
        .detail
        .clone();
    assert!(
        detail.contains("1 funding lane(s) forecast"),
        "premise: {detail}"
    );
    assert_eq!(stated(&detail), 0, "{detail}");

    // Six fills of differing size on six days: enough to fit and split, and
    // spread over days so the day-ahead leverage does not cut the band off at
    // zero (six fills a minute apart reach a day ahead through a huge leverage
    // term, and the forecast is then, correctly, not a contract forecast).
    let mut several = platform(PlatformConfig::default())?;
    for day in 0..6_i64 {
        let at = start().saturating_add(Duration::from_days(day));
        let order = several.order_from(
            object("AAA"),
            Side::Buy,
            Decimal::from_int(1_000 + 20 * ((day * 7) % 5)),
            dec!("100"),
            "prop-1",
            vec!["hyp-1".to_string()],
            at,
        );
        several.submit_order(order, at)?;
    }
    let report = several.run_cycle(start().saturating_add(Duration::from_days(6)));
    let detail = report
        .stage(Stage::Decide)
        .expect("decide ran")
        .detail
        .clone();
    assert!(
        detail.contains("1 funding lane(s) forecast"),
        "premise: {detail}"
    );
    assert_eq!(stated(&detail), 1, "{detail}");
    Ok(())
}

#[test]
fn the_desk_venue_settles_on_its_jurisdictions_calendar_and_an_undeclared_venue_is_refused_by_name()
-> Result<()> {
    // §34.1's settlement provision: rules joined to the venue's jurisdiction.
    // The failure this guards: the kernel built one T+1 weekday calendar and
    // the planner quoted every lane on it, so a venue nobody had declared a
    // convention for was funded on the home jurisdiction's cut-off and
    // weekends. Now the book names the desk's venue under the home
    // jurisdiction and nothing else, and a lane at any other venue is
    // refused in the plan with the venue named — while the desk's lane
    // beside it is still quoted.
    let mut platform = platform(PlatformConfig::default())?;
    let home = Region::new("home");
    let declared: Vec<(String, String)> = platform
        .settlement_book()
        .venues()
        .map(|(venue, region)| (venue.as_str().to_string(), region.as_str().to_string()))
        .collect();
    assert_eq!(
        declared.len(),
        1,
        "one venue this process sends to: {declared:?}"
    );
    let (desk_venue, jurisdiction) = declared[0].clone();
    assert_eq!(jurisdiction, "home", "{declared:?}");
    assert_eq!(
        platform
            .settlement_book()
            .calendar_for(&VenueId::new(&desk_venue), &home)?
            .convention(),
        SettlementConvention::T1
    );
    let error = platform
        .settlement_book()
        .calendar_for(&VenueId::new("XTKS"), &home)
        .expect_err("an undeclared venue has no calendar to quote on");
    assert!(
        error.message().contains("XTKS") && error.message().contains("assign_venue"),
        "{}",
        error.message()
    );

    // Two fills give the forecaster a lane at the desk venue; demand recorded
    // by hand gives it one at a venue nobody declared.
    fill_one(&mut platform, start())?;
    fill_one(
        &mut platform,
        start().saturating_add(Duration::from_days(1)),
    )?;
    assert!(
        platform
            .demand_lanes()
            .iter()
            .any(|(location, _, _)| location.venue.as_str() == desk_venue),
        "premise: the venue the book declares is the venue the desk's fills land at"
    );
    let stranger = CapitalLocation::new(home.clone(), Currency::USD, VenueId::new("XTKS"));
    for day in 0..2 {
        platform.record_capital_demand(
            stranger.clone(),
            DemandKind::Cash,
            start().saturating_add(Duration::from_days(day)),
            dec!("100000"),
        );
    }
    let horizon = Duration::from_days(1);
    let at = start().saturating_add(Duration::from_days(2));
    let forecast_venues: Vec<String> = platform
        .forecast_capital_demand(at, horizon)
        .iter()
        .map(|forecast| forecast.location.venue.as_str().to_string())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    assert_eq!(
        forecast_venues,
        vec!["XTKS".to_string(), desk_venue.clone()],
        "premise: both lanes are forecast"
    );

    let plan = platform.pre_position(at, horizon)?;
    let refused = plan
        .refusals
        .iter()
        .find(|refusal| refusal.location.venue.as_str() == "XTKS")
        .unwrap_or_else(|| panic!("the undeclared venue was not refused: {}", plan.describe()));
    assert_eq!(
        refused.reason,
        RefusalReason::Unpriceable,
        "{}",
        refused.describe()
    );
    assert!(refused.detail.contains("XTKS"), "{}", refused.describe());
    assert!(
        !plan.refusals.iter().any(|refusal| {
            refusal.location.venue.as_str() == desk_venue
                && refusal.reason == RefusalReason::Unpriceable
        }),
        "the desk venue's lane is quoted on its own calendar: {}",
        plan.describe()
    );
    Ok(())
}

#[test]
fn a_pre_positioning_plan_is_scored_against_what_the_world_needed() -> Result<()> {
    let mut platform = platform(PlatformConfig::default())?;
    fill_one(&mut platform, start())?;
    fill_one(
        &mut platform,
        start().saturating_add(Duration::from_days(1)),
    )?;

    let horizon = Duration::from_days(1);
    let at = start().saturating_add(Duration::from_days(2));
    let plan = platform.pre_position(at, horizon)?;
    assert!(
        plan.is_within_budget(),
        "a plan is checked against the allocator's live limits: {}",
        plan.describe()
    );

    // Score it against a world where nothing was needed after all. A plan that
    // moved nothing scores exactly zero; one that moved capital nobody wanted
    // scores below it. Either is a real answer, and "unscored" is not.
    let score = platform.evaluate_pre_positioning(&RealisedDemand::new(), at, horizon)?;
    assert_eq!(score.at, at);
    assert_eq!(score.lanes.len(), plan.lanes.len());
    assert!(score.net_value <= Decimal::ZERO, "{}", score.describe());

    // And against a world that needed exactly what was forecast.
    let forecasts = platform.forecast_capital_demand(at, horizon);
    let mut realised = RealisedDemand::new();
    for forecast in &forecasts {
        realised = realised.with(
            forecast.location.clone(),
            forecast.kind,
            forecast.interval().point(),
        );
    }
    let scored = platform.evaluate_pre_positioning(&realised, at, horizon)?;
    assert!(
        scored.net_value >= score.net_value,
        "meeting the demand cannot score worse than missing it: {} against {}",
        scored.describe(),
        score.describe()
    );
    Ok(())
}

// --- what the platform charges itself ---------------------------------------

#[test]
fn a_cycle_charges_what_it_consumed_and_the_total_only_grows() -> Result<()> {
    // An opportunity that earns less than it cost to find is not an
    // opportunity. That statement is only checkable if somebody is metering.
    let mut platform = platform(PlatformConfig::default())?;
    assert_eq!(platform.compute_spend(), Decimal::ZERO);
    assert!(platform.cycle_ledger().is_none());
    assert!(platform.cost_deductions().is_err());

    platform.run_cycle(start());
    let first = platform.compute_spend();
    assert!(first.is_positive(), "eight stages are not free");
    assert_eq!(platform.last_cycle_cost(), first);

    let ledger = platform.cycle_ledger().expect("a cycle has run");
    assert_eq!(
        ledger.count(IntelligenceTier::DeterministicCode),
        8,
        "one deterministic pass per stage that ran: {}",
        ledger.basis()
    );

    platform.run_cycle(start().saturating_add(Duration::from_mins(5)));
    assert!(
        platform.compute_spend() > first,
        "the running total is monotone"
    );
    Ok(())
}

/// R12-FINOPS-10136 on the running path: the cycle's own bill carries its
/// cost keys, attributed to the platform's region and to no strategy or
/// source — a cycle's compute serves every strategy it looked at — and the
/// per-region report reads back exactly the cycle's cost.
#[test]
fn a_cycles_bill_is_attributed_to_its_region_and_reported_per_region() -> Result<()> {
    let mut platform = platform(PlatformConfig::default())?;
    platform.run_cycle(start());
    let ledger = platform.cycle_ledger().expect("a cycle has run");
    let entries = ledger.entries();
    // Premise: the cycle charged something, so the keys below are on real
    // entries and not vacuously true of none.
    assert!(!entries.is_empty(), "{}", ledger.basis());
    for entry in &entries {
        assert_eq!(entry.region, "home", "{entry:?}");
        assert_eq!(entry.strategy, qip_cost_router::UNATTRIBUTED, "{entry:?}");
        assert_eq!(
            entry.data_source,
            qip_cost_router::UNATTRIBUTED,
            "{entry:?}"
        );
    }
    let by_region = qip_cost_router::report_by([ledger], qip_cost_router::CostDimension::Region);
    assert_eq!(
        by_region.into_iter().collect::<Vec<_>>(),
        vec![("home".to_string(), platform.last_cycle_cost())]
    );
    Ok(())
}

#[test]
fn a_busier_cycle_costs_more_than_a_quiet_one() -> Result<()> {
    let quiet = {
        let mut platform = platform(PlatformConfig::default())?;
        platform.run_cycle(start());
        platform.last_cycle_cost()
    };
    let busy = {
        let mut platform = platform(PlatformConfig::default())?;
        platform.observe(observations("AAA", 120));
        platform.run_cycle(start());
        platform.last_cycle_cost()
    };
    assert!(
        busy > quiet,
        "a cycle that convened the organisation and resampled a path cost {busy}, \
         a blind one cost {quiet}"
    );
    Ok(())
}

#[test]
fn the_cycle_produces_the_two_deductions_the_platform_charges_itself() -> Result<()> {
    // Seven of a `NetEdge`'s nine deductions are charged by the market. These
    // two are charged by the platform to itself, and this is what fills them.
    let mut platform = platform(PlatformConfig::default())?;
    platform.run_cycle(start());

    let (compute, data) = platform.cost_deductions()?;
    assert_eq!(compute.kind, DeductionKind::ComputeCost);
    assert_eq!(data.kind, DeductionKind::DataCost);
    assert_eq!(compute.amount, platform.last_cycle_cost());
    assert!(
        !compute.basis.is_empty() && !data.basis.is_empty(),
        "a zero deduction with a basis is a claim somebody can argue with; \
         an absent one is indistinguishable from a cost nobody thought about"
    );
    assert!(compute.amount.is_positive());
    Ok(())
}

#[test]
fn the_journal_records_what_the_cycle_cost() -> Result<()> {
    let mut platform = platform(PlatformConfig::default())?;
    platform.run_cycle(start());
    platform.run_cycle(start().saturating_add(Duration::from_mins(5)));

    let entries = platform.journal_entries()?;
    let total: Decimal = entries
        .iter()
        .map(|entry| entry.compute_cost)
        .fold(Decimal::ZERO, |sum, cost| sum + cost);
    assert_eq!(
        total,
        platform.compute_spend(),
        "the journal and the running total must agree"
    );
    Ok(())
}

// --- blueprint §25.2's movement half, on the loop --------------------------

/// The plans DECIDE has retained, decoded off the log.
fn plans_retained(platform: &Platform) -> Vec<qip_kernel::pre_positioning::PrePositioningPlanned> {
    platform
        .event_log()
        .by_topic(qip_events::Topic::PortfolioProposed)
        .into_iter()
        .filter_map(|record| {
            qip_streaming::envelope::StreamEnvelope::from_frame(record)
                .ok()?
                .decode::<qip_kernel::pre_positioning::PrePositioningPlanned>()
                .ok()
                .map(|envelope| envelope.body)
        })
        .collect()
}

/// The scores LEARN has journaled, decoded off the log.
fn plans_scored(platform: &Platform) -> Vec<qip_kernel::pre_positioning::PrePositioningScored> {
    platform
        .event_log()
        .by_topic(qip_events::Topic::OutcomeObserved)
        .into_iter()
        .filter_map(|record| {
            qip_streaming::envelope::StreamEnvelope::from_frame(record)
                .ok()?
                .decode::<qip_kernel::pre_positioning::PrePositioningScored>()
                .ok()
                .map(|envelope| envelope.body)
        })
        .collect()
}

/// A platform whose forecaster has a lane to forecast: two fills a day apart.
fn platform_with_a_funding_lane() -> Result<(Platform, CapitalLocation)> {
    let mut platform = platform(PlatformConfig::default())?;
    fill_one(&mut platform, start())?;
    fill_one(
        &mut platform,
        start().saturating_add(Duration::from_days(1)),
    )?;
    let lane = platform
        .demand_lanes()
        .first()
        .map(|(location, _, _)| (*location).clone())
        .expect("premise: the two fills gave the forecaster a lane");
    Ok((platform, lane))
}

#[test]
fn decide_names_the_source_of_every_planned_move_and_says_why_no_financing_is_counted() -> Result<()>
{
    // ADR 0388. Until the kernel held the treasury, a plan said how much to
    // move and where and nothing said which source the capital came from; and
    // `qip-treasury` ran in no binary.
    let (mut platform, _) = platform_with_a_funding_lane()?;
    let at = start().saturating_add(Duration::from_days(2));
    let report = platform.run_cycle(at);
    let decide = report
        .stage(Stage::Decide)
        .expect("DECIDE ran")
        .detail
        .clone();
    let retained = plans_retained(&platform);
    assert_eq!(retained.len(), 1, "premise: one plan on the log");
    // This fixture's plan proposes no move (every lane is declined), and the
    // sentence must still carry the treasury's standing: a cycle that planned
    // nothing to fund is not a cycle the treasury was silent on. A plan with a
    // move is funded in `tests/treasury.rs`.
    let plan = &retained[0].plan;
    assert!(
        decide.contains(&format!(
            "; treasury: {} placement(s) sourced, 0 refused; no financing counted (no reserve \
             floor is declared",
            plan.moves.len()
        )),
        "DECIDE names the treasury's funding and its standing on financing: {decide}"
    );
    assert!(
        decide.contains("no leverage ceiling is decided for any strategy and region"),
        "{decide}"
    );
    assert!(
        decide.contains("no reserve floor applied to own capital, none being declared"),
        "an absent floor is stated, not read as zero: {decide}"
    );

    // The funding is derived from the journalled plan, so the log alone
    // reproduces what the sentence said. The undeclared treasury finances
    // nothing, so no leverage decision is routed; the gate is offered only
    // because the signature demands the means to route one.
    let routed = || {
        Ok(
            qip_risk::gate::DeterministicGate::minted_by_router_determination(
                "test: replaying the journalled plan's funding",
            ),
        )
    };
    let funding =
        platform
            .treasury()
            .fund_plan(&routed, plan, qip_kernel::platform::CENTRAL_TREASURY)?;
    assert_eq!(
        funding.leverage_routed, None,
        "premise: the replay made no leverage decision"
    );
    assert!(
        decide.contains(&funding.describe()),
        "the sentence is the funding of the journalled plan: {decide}"
    );
    Ok(())
}

#[test]
fn decide_plans_the_pre_positioning_on_its_forecasts_and_retains_one_plan_per_window() -> Result<()>
{
    // Until this was on the loop, `pre_position` had no caller outside tests:
    // every DECIDE said where capital would be needed and nothing ever said
    // how much to send or where.
    let (mut platform, _) = platform_with_a_funding_lane()?;
    let at = start().saturating_add(Duration::from_days(2));
    assert!(
        !platform
            .forecast_capital_demand(at, Duration::from_days(1))
            .is_empty(),
        "premise: a lane is forecast at the decision instant"
    );
    assert!(
        plans_retained(&platform).is_empty(),
        "premise: nothing planned yet"
    );

    let report = platform.run_cycle(at);
    let decide = report
        .stage(Stage::Decide)
        .expect("DECIDE ran")
        .detail
        .clone();
    assert!(
        decide.contains("; pre-positioning: ") && decide.contains("transfer(s) committing"),
        "DECIDE says how much it would move: {decide}"
    );
    assert!(
        decide.contains("; retained for scoring when its window closes"),
        "the first plan of a window is retained: {decide}"
    );
    let retained = plans_retained(&platform);
    assert_eq!(retained.len(), 1, "one plan on the log");
    assert_eq!(retained[0].plan.at, at);
    assert_eq!(retained[0].horizon, Duration::from_days(1));
    assert!(
        plans_scored(&platform).is_empty(),
        "nothing is scored the cycle it is planned"
    );

    // A second cycle inside the same window plans again — the sentence is
    // never silent — and retains nothing new, because the window is spoken
    // for.
    let later = at.saturating_add(Duration::from_hours(1));
    let report = platform.run_cycle(later);
    let decide = report
        .stage(Stage::Decide)
        .expect("DECIDE ran")
        .detail
        .clone();
    assert!(decide.contains("; pre-positioning: "), "{decide}");
    assert!(
        decide.contains("is retained for scoring when its window closes at"),
        "the pending plan is named rather than replaced: {decide}"
    );
    assert_eq!(
        plans_retained(&platform).len(),
        1,
        "still one plan on the log"
    );
    assert!(
        plans_scored(&platform).is_empty(),
        "the window has not closed"
    );
    Ok(())
}

#[test]
fn learn_scores_the_retained_plan_against_the_demand_inside_its_window_and_not_before() -> Result<()>
{
    // A plan scored before its window closes is scored against a world in
    // which nothing has been needed yet, and reads as one that over-moved.
    let (mut platform, lane) = platform_with_a_funding_lane()?;
    let at = start().saturating_add(Duration::from_days(2));
    platform.run_cycle(at);
    assert_eq!(
        plans_retained(&platform).len(),
        1,
        "premise: a plan is retained"
    );

    // Demand arises inside the window, on the lane the plan considered.
    let needed = dec!("250000");
    platform.record_capital_demand(
        lane.clone(),
        DemandKind::Cash,
        at.saturating_add(Duration::from_hours(2)),
        needed,
    );
    let inside = platform.run_cycle(at.saturating_add(Duration::from_hours(3)));
    let learn = inside
        .stage(Stage::Learn)
        .expect("LEARN ran")
        .detail
        .clone();
    assert!(
        !learn.contains("pre-positioning plan of"),
        "not scored while the window is open: {learn}"
    );
    assert!(plans_scored(&platform).is_empty());

    // The window closes; the plan is scored against what the lane needed.
    let closes = at.saturating_add(Duration::from_days(1));
    let report = platform.run_cycle(closes);
    let learn = report
        .stage(Stage::Learn)
        .expect("LEARN ran")
        .detail
        .clone();
    assert!(
        learn.contains("; pre-positioning plan of ") && learn.contains(" scored: "),
        "LEARN reports the score: {learn}"
    );
    let scored = plans_scored(&platform);
    assert_eq!(scored.len(), 1, "one score on the log");
    assert_eq!(scored[0].planned_at, at);
    assert_eq!(scored[0].scored_at, closes);
    let outcome = scored[0]
        .score
        .lanes
        .iter()
        .find(|outcome| outcome.location == lane && outcome.kind == DemandKind::Cash)
        .expect("the lane the plan considered is scored");
    assert_eq!(
        outcome.realised, needed,
        "the score reads the demand recorded inside the window, not the forecast"
    );
    // The cycle journal carries the same headline, and the plan is released so
    // the next cycle can retain another.
    let entry = platform
        .replay_journal(
            &qip_events::EventFilter::new().topic(qip_events::Topic::LearningCompleted),
        )?
        .iter()
        .filter_map(|event| {
            event
                .decode::<qip_kernel::platform::CycleJournalEntry>()
                .ok()
                .map(|envelope| envelope.body)
        })
        .next_back()
        .expect("the cycle was journaled");
    let journal = entry
        .pre_positioning
        .expect("the closing cycle's entry carries the score");
    assert_eq!(journal.planned_at, at);
    assert_eq!(journal.covered, scored[0].score.covered);
    let next = platform.run_cycle(closes.saturating_add(Duration::from_hours(1)));
    let decide = next
        .stage(Stage::Decide)
        .expect("DECIDE ran")
        .detail
        .clone();
    assert!(
        decide.contains("; retained for scoring when its window closes"),
        "a new window opens once the last was scored: {decide}"
    );
    assert_eq!(plans_retained(&platform).len(), 2);
    Ok(())
}

// --- every path reaches the evaluation input under an id (MODEL-013) --------

/// Daily bars ending at `start()` with a 9% jump two thirds of the way in, so
/// the detectors have something real to find on `symbol`.
fn jump_bars(symbol: &str, count: usize) -> Vec<SensedRecord> {
    let mut price = 100.0_f64;
    (0..count)
        .map(|i| {
            let noise = ((i as f64 * 0.7548776662) % 1.0 - 0.5) * 0.008;
            let jump = if i == count * 2 / 3 { 0.09 } else { 0.0 };
            let open = price;
            price *= 1.0 + noise + jump;
            let at = start().saturating_sub(Duration::from_days((count - i) as i64));
            SensedRecord::Bar(Box::new(Bar {
                object_id: object(symbol),
                venue: "XNYS".to_string(),
                interval: Interval::Day,
                open_time: at,
                open: Decimal::from_f64(open).unwrap(),
                high: Decimal::from_f64(open.max(price) * 1.002).unwrap(),
                low: Decimal::from_f64(open.min(price) * 0.998).unwrap(),
                close: Decimal::from_f64(price).unwrap(),
                volume: dec!("1000000"),
                trade_count: 5_000,
                vwap: Decimal::from_f64((open + price) / 2.0),
                quality: DataQuality::default(),
            }))
        })
        .collect()
}

#[test]
fn a_fill_a_refused_order_and_an_opportunity_that_lapsed_unworked_each_reach_the_evaluation_input_under_their_own_decision_id()
-> Result<()> {
    // The evaluation input held every fill and every refused order and
    // nothing for an opportunity the platform saw and never got to: the
    // queue's `retain` dropped it and the stage reported a count. REASON
    // works only the head of the queue, so that is the path most
    // opportunities take, and it was the one path with no record.
    use std::collections::BTreeSet;
    let mut platform = platform(PlatformConfig::default())?;
    platform.observe(jump_bars("AAA", 120));
    platform.observe(jump_bars("BBB", 120));

    let filled_order = fill_one(&mut platform, start())?;
    let untraceable = platform.order_from(
        object("AAA"),
        Side::Buy,
        dec!("1000"),
        dec!("100"),
        "prop-2",
        Vec::new(),
        start(),
    );
    let refused_order = untraceable.order_id.clone();
    assert!(platform.submit_order(untraceable, start()).is_err());

    platform.run_cycle(start());
    // Premise: DISCOVER queued more than REASON could take up in one pass,
    // so something is left waiting behind the head.
    let queued: Vec<_> = platform.queue().to_vec();
    assert!(
        queued.len() >= 2,
        "premise: at least two opportunities are queued, found {}",
        queued.len()
    );
    let head = queued[0].opportunity_id.clone();
    let waiting: BTreeSet<String> = queued[1..]
        .iter()
        .map(|opportunity| opportunity.opportunity_id.as_str().to_string())
        .collect();
    assert_eq!(waiting.len(), queued.len() - 1, "premise: distinct ids");
    let lapsed_in = |platform: &Platform| -> Vec<qip_twin::capture::CapturedOutcome> {
        platform
            .outcomes()
            .entries()
            .iter()
            .filter(|entry| matches!(entry.decision.action, Action::ExpiredOpportunity { .. }))
            .cloned()
            .collect()
    };
    assert!(
        lapsed_in(&platform).is_empty(),
        "premise: nothing has lapsed yet, so every lapse read below happened below"
    );

    // Six days on, past every queued opportunity's time to live.
    let later = start().saturating_add(Duration::from_days(6));
    assert!(
        queued.iter().all(|opportunity| !opportunity.is_live(later)),
        "premise: every queued opportunity has lapsed by the second cycle"
    );
    platform.run_cycle(later);
    platform.outcomes().verify()?;

    // One record for each opportunity that waited and none for the head
    // REASON took up, each naming the opportunity, when it was seen and how
    // long it waited, with nothing realised.
    let lapsed = lapsed_in(&platform);
    let mut named = BTreeSet::new();
    for entry in &lapsed {
        let Action::ExpiredOpportunity {
            opportunity,
            object_id,
            seen_at,
            age,
        } = &entry.decision.action
        else {
            unreachable!("filtered above")
        };
        assert!(
            named.insert(opportunity.as_str().to_string()),
            "{opportunity} was captured twice"
        );
        let source = queued
            .iter()
            .find(|queued| &queued.opportunity_id == opportunity)
            .expect("a lapse names an opportunity that was queued");
        assert_eq!(*seen_at, source.detected_at);
        assert_eq!(*age, later.since(source.detected_at));
        assert_eq!(
            Some(object_id),
            source.affected_objects.first(),
            "the record is about the instrument the opportunity named"
        );
        assert_eq!(&entry.decision.object_id, object_id);
        assert_eq!(entry.decision.at, later);
        assert_eq!(entry.outcome.realised_pnl(), Decimal::ZERO);
        assert_eq!(entry.outcome.filled_quantity(), Decimal::ZERO);
        assert!(
            entry.decision.action.is_refusal() && entry.decision.action.forgone().is_none(),
            "a lapse is declined, and is not priced"
        );
    }
    assert_eq!(
        named, waiting,
        "the lapses captured are not exactly the opportunities that waited unworked"
    );
    assert!(
        !named.contains(head.as_str()),
        "the opportunity REASON took up was filed as never looked at"
    );
    // Counted under a kind of its own, so the tally an operator reads does
    // not fold a lapse into a priced miss.
    assert_eq!(
        platform.outcomes().tally().get("expired_opportunity"),
        Some(&waiting.len())
    );
    assert_eq!(platform.outcomes().tally().get("missed_opportunity"), None);
    // ADR 0148 decision 2 (R12-TICK-2077): each lapse is also counted as
    // never graded, under its own reason, so an opportunity that was seen and
    // not priced is a number rather than a silence.
    assert_eq!(
        platform.telemetry().metrics.snapshot().counter(
            qip_observability::metrics::names::OPPORTUNITIES_UNPRICED,
            &qip_observability::metrics::labels([("reason", "expired_unworked")]),
        ),
        waiting.len() as u64,
        "the unpriced-opportunity counter does not match the lapses captured"
    );

    // The fill and the refusal are on the same chain, each under the order
    // the ledger booked it against.
    let capture = platform.outcomes();
    let placed = capture
        .entries()
        .iter()
        .find(|entry| {
            matches!(&entry.decision.action,
                Action::OrderPlaced { order_id, .. } if order_id == &filled_order)
        })
        .expect("the placement of the filled order");
    let fill = capture
        .entries()
        .iter()
        .find(|entry| {
            matches!(&entry.decision.action,
                Action::Filled { order_id, .. } if order_id == &filled_order)
        })
        .expect("the fill of the order the ledger booked");
    assert_eq!(
        fill.decision
            .caused_by
            .as_ref()
            .map(|cause| cause.0.as_str()),
        Some(placed.decision.decision_id.as_str()),
        "the fill does not trace to the decision that placed it"
    );
    assert!(fill.outcome.filled_quantity().is_positive());
    // And it is the fill the order manager booked — the same quantity at the
    // same price — rather than a second account of it.
    let booked = platform
        .orders()
        .fills()
        .into_iter()
        .find(|booked| booked.order_id == filled_order)
        .expect("the fill the order manager booked");
    let Action::Filled {
        quantity, price, ..
    } = &fill.decision.action
    else {
        unreachable!("filtered above")
    };
    assert_eq!(
        (quantity, price),
        (&booked.quantity, &booked.price),
        "the captured fill is not the fill the ledger booked"
    );
    assert!(
        capture.entries().iter().any(|entry| {
            matches!(&entry.decision.action,
                Action::Rejected { order_id, .. } if order_id == &refused_order)
        }),
        "the refused order is not on the chain: {:?}",
        capture.tally()
    );

    // No record reaches the input without a decision behind it: every entry
    // carries an id, and no two share one.
    let ids: BTreeSet<&str> = capture
        .entries()
        .iter()
        .map(|entry| entry.decision.decision_id.as_str())
        .collect();
    assert!(ids.iter().all(|id| !id.trim().is_empty()));
    assert_eq!(ids.len(), capture.len(), "two records share a decision id");
    Ok(())
}

// --- the part of an order that did not fill (MODEL-039) ---------------------

#[test]
fn an_order_the_venue_filled_in_part_leaves_a_record_of_what_did_not_fill_and_realises_nothing_twice()
-> Result<()> {
    // The desk's venue fills part of an order immediately and leaves the
    // rest. The slices that filled were captured; the remainder was captured
    // nowhere, so an order filled in part and one filled whole left the same
    // records and the shortfall never reached evaluation.
    let mut platform = platform(PlatformConfig::default())?;
    let order_id = fill_one(&mut platform, start())?;
    let (filled, remaining) = {
        let order = platform
            .orders()
            .order(&order_id)
            .expect("the order the manager booked");
        (order.filled_quantity(), order.remaining_quantity())
    };
    assert!(
        filled.is_positive() && remaining.is_positive(),
        "premise: the venue filled part of the order and left part, so there is a shortfall \
         to record ({filled} filled, {remaining} remaining)"
    );

    let capture = platform.outcomes();
    capture.verify()?;
    let of_this_order = |entry: &&qip_twin::capture::CapturedOutcome| match &entry.decision.action {
        Action::OrderPlaced { order_id: id, .. }
        | Action::Filled { order_id: id, .. }
        | Action::PartiallyFilled { order_id: id, .. } => id == &order_id,
        _ => false,
    };
    let records: Vec<_> = capture.entries().iter().filter(of_this_order).collect();
    let placed = records
        .iter()
        .find(|entry| matches!(entry.decision.action, Action::OrderPlaced { .. }))
        .expect("the placement");
    let partial: Vec<_> = records
        .iter()
        .filter(|entry| matches!(entry.decision.action, Action::PartiallyFilled { .. }))
        .collect();
    assert_eq!(
        partial.len(),
        1,
        "one record of the shortfall, found {}: {:?}",
        partial.len(),
        capture.tally()
    );
    let Action::PartiallyFilled {
        filled: recorded_filled,
        remaining: recorded_remaining,
        price,
        ..
    } = &partial[0].decision.action
    else {
        unreachable!("filtered above")
    };
    // The ledger's own two numbers, not a recomputation of them.
    assert_eq!(*recorded_filled, filled);
    assert_eq!(*recorded_remaining, remaining);
    let booked = platform
        .orders()
        .fills()
        .into_iter()
        .find(|booked| booked.order_id == order_id)
        .expect("the fill the order manager booked");
    assert_eq!(*price, booked.price);
    assert_eq!(
        partial[0]
            .decision
            .caused_by
            .as_ref()
            .map(|cause| cause.0.as_str()),
        Some(placed.decision.decision_id.as_str()),
        "the shortfall does not trace to the decision that placed the order"
    );

    // Nothing is realised twice: across every record of this order the
    // quantity and the cost are what the ledger booked, once.
    let quantity = records
        .iter()
        .map(|entry| entry.outcome.filled_quantity())
        .fold(Decimal::ZERO, |a, b| a + b);
    let costs = records
        .iter()
        .map(|entry| entry.outcome.costs())
        .fold(Decimal::ZERO, |a, b| a + b);
    assert_eq!(
        quantity, filled,
        "the filled quantity is on the chain twice"
    );
    assert_eq!(costs, booked.costs, "the fill's cost is on the chain twice");
    assert!(
        booked.costs.is_positive(),
        "premise: the fill cost something"
    );
    Ok(())
}

#[test]
fn one_cycle_records_a_placement_a_partial_fill_and_a_decline_on_one_verified_chain() -> Result<()>
{
    // MODEL-039 gap (2) asks for one cycle holding an action, a decline, a
    // partial fill and a failure. The other tests here each prove one of
    // those on its own; this one proves the first three land together on a
    // single chain that still verifies, so a change that splits them across
    // captures, or that breaks the chain when they interleave, is caught.
    // A venue failure cannot be forced through the platform's own simulated
    // broker, so the fourth kind is still the row's open gap.
    let mut platform = platform(PlatformConfig::default())?;
    platform.observe(jump_bars("AAA", 120));
    platform.observe(jump_bars("BBB", 120));

    // The default venue fills 60%, so one desk order is both a placement and
    // a partial fill.
    let _filled_order = fill_one(&mut platform, start())?;

    // A proposal with no hypotheses is declined before it becomes an order.
    let declined = platform.order_from(
        object("AAA"),
        Side::Buy,
        dec!("1000"),
        dec!("100"),
        "prop-invalid",
        Vec::new(),
        start(),
    );
    assert!(platform.submit_order(declined, start()).is_err());

    platform.run_cycle(start());

    let capture = platform.outcomes();
    capture.verify()?;

    let count = |pick: fn(&Action) -> bool| {
        capture
            .entries()
            .iter()
            .filter(|e| pick(&e.decision.action))
            .count()
    };
    assert!(
        count(|a| matches!(a, Action::OrderPlaced { .. })) > 0,
        "no OrderPlaced entry on the chain"
    );
    assert!(
        count(|a| matches!(a, Action::PartiallyFilled { .. })) > 0,
        "no PartiallyFilled entry on the chain"
    );
    assert!(
        count(|a| matches!(a, Action::Rejected { .. })) > 0,
        "no Rejected entry on the chain"
    );
    Ok(())
}

/// R12-CAPITAL-9047 at the stage, not only at the plane's setter: the funding
/// the treasury could not source for a cycle's pre-positioning plan is what
/// the platform hands the plane when it next issues region shares, so the
/// coordinator's funding claim is made on a figure the cycle measured and not
/// on one a test wrote. A weekday cycle before the cut-off plans a move
/// (instructed after the cut-off, T+1 settles too late and the plan is empty).
/// With no reserve floor declared the treasury sources the move whole and the
/// plane is told zero; with a floor that leaves the plan's budget no free
/// capital it refuses the move and the plane is told exactly that move's
/// amount.
///
/// Mutations, each restored: drop `self.unfunded_requirement = Some(..)` in the
/// pre-positioning stage (the plane is told nothing); drop the
/// `set_funding_requirement` call in `issue_region_shares` (the plane is never
/// told); count the sourced moves instead of the refused ones (the unfloored
/// case is told the move's amount and the second assertion fails).
#[test]
fn the_funding_a_cycles_pre_positioning_could_not_source_is_what_the_platform_hands_the_plane()
-> Result<()> {
    let membership = qip_kernel::central::RegionMembership::parse("europe-west2=1:london-1")?;
    let at = start().saturating_add(Duration::from_hours(170));
    let run = |floor: Option<Decimal>| -> Result<(Option<Decimal>, Decimal)> {
        let (mut platform, _) = platform_with_a_funding_lane()?;
        if let Some(floor) = floor {
            platform.declare_treasury(qip_kernel::treasury::TreasuryDeclaration {
                reserve_floor: Some(floor),
                ..qip_kernel::treasury::TreasuryDeclaration::default()
            })?;
        }
        assert_eq!(
            platform.central().funding_requirement(),
            None,
            "premise: the plane has been told no funding before a cycle"
        );
        platform.run_cycle(at);
        let retained = plans_retained(&platform);
        assert_eq!(retained.len(), 1, "premise: the cycle retained a plan");
        let moved: Decimal = retained[0]
            .plan
            .moves
            .iter()
            .fold(Decimal::ZERO, |sum, planned| sum + planned.amount_base);
        let _ = platform.issue_region_shares(["london-1"], &membership, at);
        Ok((platform.central().funding_requirement(), moved))
    };
    let (sourced, moved) = run(None)?;
    assert!(
        moved.is_positive(),
        "premise: the cycle planned a move to source ({moved})"
    );
    assert_eq!(
        sourced,
        Some(Decimal::ZERO),
        "the plane was told {sourced:?} for a move the treasury sourced whole; it is owed \
         exactly zero unfunded"
    );
    let (unfunded, moved) = run(Some(Decimal::from_int(5_000_000)))?;
    assert_eq!(
        unfunded,
        Some(moved),
        "the plane was not told the amount of the move the treasury could not source"
    );
    Ok(())
}
