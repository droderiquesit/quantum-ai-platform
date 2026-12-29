//! Tests for the predictive capital fabric.
//!
//! The properties here are the ones that go wrong quietly and expensively: a
//! budget exceeded by a rounding step, a transfer justified on an optimistic
//! reading of both sides of its own inequality, a wide forecast acted on as
//! though it were a narrow one, a Friday instruction believed to be a Friday
//! balance, and a symmetric penalty that under-positions every lane by the same
//! invisible amount. Each is asserted over a swept range rather than at a single
//! point, because every one of them passes a spot check.

// The workspace denies `panic_in_result_fn` for production code, where an
// assertion that aborts a `Result`-returning function is a bug. In a test the
// assertion is the deliverable, and `?` is what keeps the setup readable.
#![allow(clippy::panic_in_result_fn)]

use qip_capital::allocation::{
    AllocationLimits, AllocationPlan, CapitalAllocator, DrawdownSchedule, StrategyProposal,
};
use qip_capital::capacity::CapacityModel;
use qip_capital_fabric::evaluate::{RealisedDemand, evaluate};
use qip_capital_fabric::forecast::{
    DemandForecast, DemandForecaster, DemandKind, DemandObservation, Interval,
};
use qip_capital_fabric::location::{CapitalLocation, Region};
use qip_capital_fabric::plan::{
    LocationBalance, PrePositioningPlan, PrePositioningPlanner, PrePositioningRequest,
    RefusalReason,
};
use qip_capital_fabric::settlement::{
    DeadlineVerdict, SettlementBook, SettlementCalendar, SettlementConvention, UndecidableReason,
};
use qip_capital_fabric::transfer::{FundingCurve, FxRates, ShortfallAsymmetry, TransferCostModel};
use qip_contracts::signal::StrategyId;
use qip_contracts::venue::VenueId;
use qip_core::error::Result;
use qip_core::rng::{Rng, Xoshiro256};
use qip_core::{Currency, Decimal, Duration, Timestamp, dec};
use qip_financial::costs::{LiquidityProfile, TransactionCostModel};

// --- fixtures ---------------------------------------------------------------

/// Thursday 7 March 2024, 09:00 UTC — a settlement day, inside every cut-off.
fn thursday() -> Timestamp {
    Timestamp::from_civil(2024, 3, 7).saturating_add(Duration::from_hours(9))
}

/// Friday 8 March 2024, 18:00 UTC — a settlement day, past every cut-off.
fn friday_evening() -> Timestamp {
    Timestamp::from_civil(2024, 3, 8).saturating_add(Duration::from_hours(18))
}

/// Friday 8 March 2024, 15:00 UTC — a settlement day, inside every cut-off.
fn friday_afternoon() -> Timestamp {
    Timestamp::from_civil(2024, 3, 8).saturating_add(Duration::from_hours(15))
}

/// Saturday 9 March 2024, 12:00 UTC — nothing settles.
fn saturday_noon() -> Timestamp {
    Timestamp::from_civil(2024, 3, 9).saturating_add(Duration::from_hours(12))
}

/// Monday 11 March 2024, 09:00 UTC.
fn monday_morning() -> Timestamp {
    Timestamp::from_civil(2024, 3, 11).saturating_add(Duration::from_hours(9))
}

fn treasury() -> CapitalLocation {
    CapitalLocation::new(Region::new("namr"), Currency::USD, VenueId::new("TREASURY"))
}

fn at_venue(venue: &str) -> CapitalLocation {
    CapitalLocation::new(Region::new("emea"), Currency::USD, VenueId::new(venue))
}

fn cost_model(wire_fee: Decimal) -> Result<TransferCostModel> {
    TransferCostModel::new(
        TransactionCostModel::listed(1.0),
        LiquidityProfile::listed(Decimal::from_int(5_000_000_000), 1.0),
        FundingCurve::flat(400.0)?,
        wire_fee,
        300.0,
    )
}

/// The jurisdiction every `at_venue` location is keyed on.
fn emea() -> Region {
    Region::new("emea")
}

/// A book with one jurisdiction, `emea`, on `convention`, and every venue
/// this suite forecasts at assigned to it.
fn settlement_book(convention: SettlementConvention) -> Result<SettlementBook> {
    let mut book = SettlementBook::new();
    book.declare_jurisdiction(emea(), SettlementCalendar::weekday(convention)?)?;
    for venue in [
        "XLON",
        "XTKS",
        "XETR",
        "EURO-DESK",
        "VENUE-0",
        "VENUE-1",
        "VENUE-2",
    ] {
        book.assign_venue(VenueId::new(venue), emea())?;
    }
    Ok(book)
}

fn planner_with(
    total: Decimal,
    per_venue: Decimal,
    wire_fee: Decimal,
    convention: SettlementConvention,
) -> Result<PrePositioningPlanner> {
    Ok(PrePositioningPlanner::new(
        AllocationLimits::new(total, total, total, per_venue)?,
        cost_model(wire_fee)?,
        settlement_book(convention)?,
    ))
}

fn planner() -> Result<PrePositioningPlanner> {
    planner_with(
        dec!("100000000"),
        dec!("100000000"),
        dec!("25"),
        SettlementConvention::T1,
    )
}

/// The capital brain's allocator over the planner's own limits, on the
/// shipped drawdown schedule. Since ADR 0385 the planner holds the limits
/// and not the allocator, so the live plan a test bounds it by is produced
/// here, the way the kernel produces it, and handed in.
fn allocator(planner: &PrePositioningPlanner) -> CapitalAllocator {
    CapitalAllocator::new(planner.limits().clone(), DrawdownSchedule::default())
}

/// A live allocation with nothing yet committed.
fn idle_allocation(planner: &PrePositioningPlanner, at: Timestamp) -> Result<AllocationPlan> {
    allocator(planner).allocate(&[], 0.0, at)
}

/// A real `qip-capital` proposal, so a live plan actually consumes venue
/// headroom rather than being hand-written.
fn proposal(name: &str, venue: &str, sharpe: f64, daily_volume: i64) -> Result<StrategyProposal> {
    Ok(StrategyProposal {
        strategy: StrategyId::new(name),
        cell: "cell-lon-1".to_string(),
        venue: VenueId::new(venue),
        expected_sharpe: sharpe,
        sharpe_standard_error: 0.1,
        capacity: CapacityModel::new(
            LiquidityProfile::listed(Decimal::from_int(daily_volume), 5.0),
            TransactionCostModel::listed(5.0),
            60.0,
            dec!("100"),
            0.4,
        )?,
        capacity_uncertainty: 0.05,
    })
}

fn margin_forecast(
    location: &CapitalLocation,
    lower: Decimal,
    point: Decimal,
    upper: Decimal,
    at: Timestamp,
    horizon: Duration,
) -> Result<DemandForecast> {
    DemandForecast::new(
        location.clone(),
        DemandKind::Margin,
        at,
        horizon,
        Interval::new(lower, point, upper, 0.80)?,
        60,
    )
}

/// Pull a figure back out of a refusal message, so the assertion is about the
/// number the operator will read rather than about a field nobody sees.
fn figure_after(text: &str, marker: &str) -> Option<Decimal> {
    let rest = text.split_once(marker)?.1;
    let token: String = rest
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
        .collect();
    Decimal::parse(&token)
}

// --- the budget invariant ---------------------------------------------------

#[test]
fn a_plan_never_commits_more_than_the_budget_it_was_given() -> Result<()> {
    // Swept over randomly generated books rather than asserted once: the failure
    // this guards against is a fractional overshoot that only shows up when the
    // amounts do not divide evenly, which a hand-written fixture will not
    // produce. The counters below assert the sweep actually reached both the
    // budget and the venue limit, since a property test where a limit is never
    // hit proves nothing about that limit.
    let mut rng = Xoshiro256::seeded(0x0CA9_17A1);
    let planner = planner_with(
        dec!("40000000"),
        dec!("9000000"),
        dec!("25"),
        SettlementConvention::T1,
    )?;
    let now = thursday();
    let live = idle_allocation(&planner, now)?;

    let mut budget_refusals = 0usize;
    let mut venue_refusals = 0usize;
    let mut plans_with_moves = 0usize;

    for case in 0..200u64 {
        let mobile = Decimal::from_int(1_000_000 + (rng.next_u64() % 60_000_000) as i64);
        let mut request =
            PrePositioningRequest::new(treasury(), mobile, FxRates::new(Currency::USD))?;
        let lanes = 1 + (rng.next_u64() % 6) as usize;
        for lane in 0..lanes {
            let location = at_venue(&format!("VENUE-{}", lane % 3));
            let point = Decimal::from_int(1_000_000 + (rng.next_u64() % 20_000_000) as i64);
            let half = Decimal::from_int((rng.next_u64() % 8_000_000) as i64);
            let interval =
                Interval::new((point - half).max(Decimal::ZERO), point, point + half, 0.80)?;
            let kinds = [
                DemandKind::Cash,
                DemandKind::Collateral,
                DemandKind::Margin,
                DemandKind::Inventory,
            ];
            request = request.with_forecast(DemandForecast::new(
                location.clone(),
                kinds[(rng.next_u64() % 4) as usize],
                now,
                Duration::from_hours(24 + (rng.next_u64() % 120) as i64),
                interval,
                40,
            )?);
            if rng.bernoulli(0.4) {
                request = request.with_balance(LocationBalance::new(
                    location,
                    DemandKind::Margin,
                    Decimal::from_int((rng.next_u64() % 4_000_000) as i64),
                )?);
            }
        }

        let plan = planner.plan(&request, &live, now)?;

        assert!(
            plan.is_within_budget(),
            "case {case}: committed {} against a {} budget",
            plan.committed(),
            plan.budget
        );
        assert!(
            plan.committed() <= planner.limits().total_budget,
            "case {case}: committed above the allocator's total budget"
        );
        // Exact, not approximate. The sum of the moves plus what was left must
        // reconstruct the budget to the last unit of the ninth decimal place.
        assert_eq!(
            plan.committed() + plan.unspent(),
            plan.budget,
            "case {case}: the budget did not reconstruct exactly"
        );
        for lane in 0..3 {
            let venue = VenueId::new(format!("VENUE-{lane}"));
            assert!(
                plan.for_venue(&venue) <= planner.limits().venue_limit(&venue),
                "case {case}: venue {lane} exceeded its allocation limit"
            );
        }

        if !plan.moves.is_empty() {
            plans_with_moves += 1;
        }
        budget_refusals += plan
            .refusals_because(RefusalReason::BudgetExhausted)
            .count();
        venue_refusals += plan.refusals_because(RefusalReason::VenueLimit).count();
    }

    assert!(plans_with_moves > 0, "the sweep never produced a transfer");
    assert!(budget_refusals > 0, "the sweep never exhausted a budget");
    assert!(venue_refusals > 0, "the sweep never reached a venue limit");
    Ok(())
}

// --- the hurdle, and what a refusal has to say ------------------------------

#[test]
fn a_transfer_costing_more_than_its_lower_bound_benefit_is_refused_naming_both_figures()
-> Result<()> {
    // A wire fee large enough to swamp a modest lane. Nothing else about the
    // lane is unusual, which is the point: this is the ordinary case where the
    // arithmetic simply does not work.
    let planner = planner_with(
        dec!("100000000"),
        dec!("100000000"),
        dec!("400000"),
        SettlementConvention::T1,
    )?;
    let now = thursday();
    let live = idle_allocation(&planner, now)?;
    let venue = at_venue("XLON");

    let request =
        PrePositioningRequest::new(treasury(), dec!("50000000"), FxRates::new(Currency::USD))?
            .with_forecast(margin_forecast(
                &venue,
                dec!("900000"),
                dec!("1000000"),
                dec!("1100000"),
                now,
                Duration::from_days(4),
            )?);

    let plan = planner.plan(&request, &live, now)?;
    assert!(plan.moves.is_empty(), "an unprofitable transfer was made");

    let refusal = plan
        .refusals_because(RefusalReason::CostExceedsBenefit)
        .next()
        .ok_or_else(|| qip_core::error::Error::not_found("no cost refusal was recorded"))?;

    let benefit = figure_after(&refusal.detail, "a benefit of ")
        .ok_or_else(|| qip_core::error::Error::schema("the refusal did not name the benefit"))?;
    let transfer = figure_after(&refusal.detail, "a transfer cost of ")
        .ok_or_else(|| qip_core::error::Error::schema("the refusal did not name the cost"))?;
    let funding = figure_after(&refusal.detail, "a funding cost of ")
        .ok_or_else(|| qip_core::error::Error::schema("the refusal did not name the funding"))?;

    // Independently recomputed: the benefit is the shortfall penalty over the
    // lag reactive funding would have left, on the confident gap alone.
    let calendar = SettlementCalendar::weekday(SettlementConvention::T1)?;
    let needed_by = now.saturating_add(Duration::from_days(4));
    let reactive_lag = calendar.quote(needed_by)?.available_at.since(needed_by);
    let expected = ShortfallAsymmetry::for_kind(DemandKind::Margin)?
        .shortfall_penalty(dec!("900000"), reactive_lag)?;
    assert_eq!(
        benefit, expected,
        "the refusal named a benefit the planner did not compute"
    );
    assert!(
        benefit <= transfer + funding,
        "the refusal claims a benefit of {benefit} that already exceeds its {transfer} \
         transfer and {funding} funding cost"
    );
    assert!(
        refusal.detail.contains("lower bound"),
        "the refusal does not say which bound the benefit came from"
    );
    Ok(())
}

#[test]
fn the_benefit_is_taken_at_the_lower_bound_and_the_cost_at_the_upper() -> Result<()> {
    // The same lane, priced by two models differing only in how much they widen
    // the uncertain cost components. The one that widens more must charge more,
    // and the move it produces must be worth strictly less.
    let now = thursday();
    let venue = at_venue("XLON");
    let request =
        PrePositioningRequest::new(treasury(), dec!("50000000"), FxRates::new(Currency::USD))?
            .with_forecast(margin_forecast(
                &venue,
                dec!("9000000"),
                dec!("10000000"),
                dec!("11000000"),
                now,
                Duration::from_days(4),
            )?);

    let mut net_values = Vec::new();
    for uncertainty in [0.0_f64, 0.5, 2.0] {
        let planner = PrePositioningPlanner::new(
            AllocationLimits::new(
                dec!("100000000"),
                dec!("100000000"),
                dec!("100000000"),
                dec!("100000000"),
            )?,
            cost_model(dec!("25"))?.with_cost_uncertainty(uncertainty)?,
            settlement_book(SettlementConvention::T1)?,
        );
        let live = idle_allocation(&planner, now)?;
        let plan = planner.plan(&request, &live, now)?;
        let move_ = plan
            .moves
            .first()
            .ok_or_else(|| qip_core::error::Error::not_found("no transfer at all"))?;
        // The benefit never moves: it is anchored to the interval's lower bound,
        // not to the cost model.
        assert!(move_.benefit_lower_bound.is_positive());
        assert!(move_.cost_upper_bound >= move_.cost.total);
        net_values.push(move_.net_value);
    }

    assert!(
        net_values.windows(2).all(|w| w[0] > w[1]),
        "widening the cost band did not reduce the net value: {net_values:?}"
    );
    Ok(())
}

// --- uncertainty must reduce conviction -------------------------------------

#[test]
fn a_wider_forecast_interval_pre_positions_less_than_a_narrow_one() -> Result<()> {
    let planner = planner()?;
    let now = thursday();
    let live = idle_allocation(&planner, now)?;
    let venue = at_venue("XLON");
    let point = dec!("10000000");

    // The point estimate is identical in every case; only the band widens.
    let mut positioned = Vec::new();
    for half in [
        dec!("1000000"),
        dec!("3000000"),
        dec!("6000000"),
        dec!("9000000"),
        dec!("10000000"),
    ] {
        let request =
            PrePositioningRequest::new(treasury(), dec!("50000000"), FxRates::new(Currency::USD))?
                .with_forecast(margin_forecast(
                    &venue,
                    point - half,
                    point,
                    point + half,
                    now,
                    Duration::from_days(4),
                )?);
        let plan = planner.plan(&request, &live, now)?;
        positioned.push(plan.moved_into(&venue, DemandKind::Margin));
    }

    assert!(
        positioned.windows(2).all(|w| w[0] > w[1]),
        "widening the interval did not reduce pre-positioning: {positioned:?}"
    );
    assert!(
        positioned.first().is_some_and(|first| first.is_positive()),
        "the narrowest interval did not produce a transfer, so the sweep proves nothing"
    );
    assert!(
        positioned.last().is_some_and(|last| last.is_zero()),
        "an interval reaching down to zero still pre-positioned"
    );
    Ok(())
}

#[test]
fn a_forecast_reaching_further_ahead_carries_a_wider_interval() -> Result<()> {
    // The leverage term: predicting past the end of the sample costs certainty,
    // and the further past it the more. The dispersion floor is switched off so
    // the sweep measures the fitted band rather than the floor, and the sample
    // carries noise so there is a residual for the leverage to multiply.
    let forecaster = DemandForecaster::new().with_dispersion_floor(0.0)?;
    let mut rng = Xoshiro256::seeded(0x11_5701);
    let start = thursday();
    let history: Vec<DemandObservation> = (0..12)
        .map(|day| {
            let noise = (rng.next_f64() - 0.5) * 160_000.0;
            DemandObservation::new(
                start.saturating_add(Duration::from_days(day)),
                Decimal::from_int(1_000_000 + day * 20_000 + noise as i64),
            )
        })
        .collect();
    let as_of = start.saturating_add(Duration::from_days(11));

    let mut widths = Vec::new();
    for days in [1_i64, 5, 15, 40] {
        let forecast = forecaster.forecast(
            at_venue("XLON"),
            DemandKind::Cash,
            &history,
            as_of,
            Duration::from_days(days),
        )?;
        assert!(forecast.interval().width().is_positive());
        widths.push(forecast.interval().width());
    }
    assert!(
        widths.windows(2).all(|w| w[0] < w[1]),
        "reaching further ahead did not widen the interval: {widths:?}"
    );
    Ok(())
}

#[test]
fn a_history_with_no_variation_still_produces_a_band_rather_than_a_point() -> Result<()> {
    // The exact-fit trap. Four identical readings regress with zero residual,
    // and a forecaster that reported that band honestly would hand the planner a
    // point estimate wearing an interval's clothes.
    let forecaster = DemandForecaster::new();
    let start = thursday();
    let history: Vec<DemandObservation> = (0..8)
        .map(|day| {
            DemandObservation::new(
                start.saturating_add(Duration::from_days(day)),
                dec!("5000000"),
            )
        })
        .collect();
    let forecast = forecaster.forecast(
        at_venue("XLON"),
        DemandKind::Cash,
        &history,
        start.saturating_add(Duration::from_days(7)),
        Duration::from_days(2),
    )?;
    assert!(
        forecast.interval().width().is_positive(),
        "a flat history produced a zero-width interval"
    );
    assert!(forecast.interval().lower() < forecast.interval().point());
    Ok(())
}

#[test]
fn an_interval_refuses_to_be_built_out_of_order_or_without_coverage() -> Result<()> {
    assert!(Interval::new(dec!("10"), dec!("5"), dec!("20"), 0.8).is_err());
    assert!(Interval::new(dec!("1"), dec!("5"), dec!("2"), 0.8).is_err());
    assert!(Interval::new(dec!("1"), dec!("5"), dec!("20"), 1.0).is_err());
    assert!(Interval::new(dec!("1"), dec!("5"), dec!("20"), 0.0).is_err());
    assert!(Interval::new(dec!("1"), dec!("5"), dec!("20"), 0.8).is_ok());
    Ok(())
}

// --- settlement -------------------------------------------------------------

#[test]
fn each_lane_is_quoted_on_its_own_venues_jurisdiction_calendar_not_one_shared_calendar()
-> Result<()> {
    // The failure this guards: the planner held one calendar for every lane,
    // so a venue settling T+0 and a venue settling T+2 were quoted on the
    // same convention, and whichever one the calendar was not built for was
    // wrong on every Friday. Two lanes, two jurisdictions, one deadline the
    // T+0 venue makes and the T+2 venue misses: the plan has to move capital
    // to one and refuse the other as settling too late, in the same call.
    let mut book = SettlementBook::new();
    book.declare_jurisdiction(
        Region::new("same-day"),
        SettlementCalendar::weekday(SettlementConvention::T0)?,
    )?;
    book.declare_jurisdiction(
        Region::new("two-day"),
        SettlementCalendar::weekday(SettlementConvention::T2)?,
    )?;
    book.assign_venue(VenueId::new("XFAST"), Region::new("same-day"))?;
    book.assign_venue(VenueId::new("XSLOW"), Region::new("two-day"))?;
    let planner = PrePositioningPlanner::new(
        AllocationLimits::new(
            dec!("100000000"),
            dec!("100000000"),
            dec!("100000000"),
            dec!("100000000"),
        )?,
        cost_model(dec!("25"))?,
        book,
    );
    let fast = CapitalLocation::new(
        Region::new("same-day"),
        Currency::USD,
        VenueId::new("XFAST"),
    );
    let slow = CapitalLocation::new(Region::new("two-day"), Currency::USD, VenueId::new("XSLOW"));

    // Thursday morning, needed Friday morning: T+0 lands Thursday evening,
    // T+2 lands Monday.
    let now = thursday();
    let needed_by = now.saturating_add(Duration::from_days(1));
    let mut request =
        PrePositioningRequest::new(treasury(), dec!("50000000"), FxRates::new(Currency::USD))?;
    for location in [&fast, &slow] {
        request = request.with_forecast(margin_forecast(
            location,
            dec!("9000000"),
            dec!("10000000"),
            dec!("11000000"),
            now,
            needed_by.since(now),
        )?);
    }
    let plan = planner.plan(&request, &idle_allocation(&planner, now)?, now)?;

    let moved: Vec<&str> = plan.moves.iter().map(|m| m.to.venue.as_str()).collect();
    assert_eq!(moved, vec!["XFAST"], "{}", plan.describe());
    let refused = plan
        .refusals
        .iter()
        .find(|r| r.location.venue.as_str() == "XSLOW")
        .unwrap_or_else(|| {
            panic!(
                "the T+2 lane was neither moved nor refused: {}",
                plan.describe()
            )
        });
    assert_eq!(
        refused.reason,
        RefusalReason::SettlesTooLate,
        "{}",
        refused.describe()
    );
    assert!(refused.detail.contains("T+2"), "{}", refused.describe());
    Ok(())
}

#[test]
fn a_lane_at_a_venue_with_no_declared_jurisdiction_is_refused_by_name_and_the_declared_lane_still_planned()
-> Result<()> {
    // Refuse, never default. Before the book existed an undeclared venue
    // was simply quoted on the one calendar; now the lane is refused with
    // the venue named and the act that clears it, and the refusal is per
    // lane so the declared venue beside it is still funded.
    let planner = planner()?;
    let now = thursday();
    let declared = at_venue("XLON");
    let undeclared = at_venue("XNAS");
    let mut request =
        PrePositioningRequest::new(treasury(), dec!("50000000"), FxRates::new(Currency::USD))?;
    for location in [&declared, &undeclared] {
        request = request.with_forecast(margin_forecast(
            location,
            dec!("9000000"),
            dec!("10000000"),
            dec!("11000000"),
            now,
            Duration::from_days(4),
        )?);
    }
    let plan = planner.plan(&request, &idle_allocation(&planner, now)?, now)?;

    let moved: Vec<&str> = plan.moves.iter().map(|m| m.to.venue.as_str()).collect();
    assert_eq!(moved, vec!["XLON"], "{}", plan.describe());
    let refused = plan
        .refusals
        .iter()
        .find(|r| r.location.venue.as_str() == "XNAS")
        .unwrap_or_else(|| panic!("the undeclared lane was not refused: {}", plan.describe()));
    assert_eq!(
        refused.reason,
        RefusalReason::Unpriceable,
        "{}",
        refused.describe()
    );
    assert!(
        refused.detail.contains("XNAS") && refused.detail.contains("assign_venue"),
        "{}",
        refused.describe()
    );
    // And the lane is still on the record, so scoring after the fact sees
    // that the forecaster looked and the planner declined.
    assert_eq!(plan.lanes.len(), 2, "{}", plan.describe());
    Ok(())
}

#[test]
fn a_lane_keyed_on_a_jurisdiction_its_venue_does_not_settle_in_is_refused() -> Result<()> {
    // A location carries its own region, and the book carries the venue's.
    // When they disagree one of them is wrong, and quoting the lane on the
    // venue's real calendar would make the plan right for the wrong reason.
    let planner = planner()?;
    let now = thursday();
    let mislabelled =
        CapitalLocation::new(Region::new("apac"), Currency::USD, VenueId::new("XLON"));
    let request =
        PrePositioningRequest::new(treasury(), dec!("50000000"), FxRates::new(Currency::USD))?
            .with_forecast(margin_forecast(
                &mislabelled,
                dec!("9000000"),
                dec!("10000000"),
                dec!("11000000"),
                now,
                Duration::from_days(4),
            )?);
    let plan = planner.plan(&request, &idle_allocation(&planner, now)?, now)?;
    assert!(plan.moves.is_empty(), "{}", plan.describe());
    let refused = plan
        .refusals
        .first()
        .unwrap_or_else(|| panic!("nothing was refused: {}", plan.describe()));
    assert_eq!(
        refused.reason,
        RefusalReason::Unpriceable,
        "{}",
        refused.describe()
    );
    assert!(
        refused.detail.contains("emea") && refused.detail.contains("apac"),
        "{}",
        refused.describe()
    );
    Ok(())
}

#[test]
fn the_book_refuses_a_venue_in_an_undeclared_jurisdiction_and_a_second_calendar_for_one()
-> Result<()> {
    let mut book = SettlementBook::new();
    let error = book
        .assign_venue(VenueId::new("XLON"), emea())
        .expect_err("a venue cannot settle in a jurisdiction with no calendar");
    assert!(
        error.message().contains("declare_jurisdiction"),
        "{}",
        error.message()
    );

    book.declare_jurisdiction(
        emea(),
        SettlementCalendar::weekday(SettlementConvention::T1)?,
    )?;
    let error = book
        .declare_jurisdiction(
            emea(),
            SettlementCalendar::weekday(SettlementConvention::T2)?,
        )
        .expect_err("two calendars for one jurisdiction is two settlement days");
    assert!(error.message().contains("already"), "{}", error.message());

    book.assign_venue(VenueId::new("XLON"), emea())?;
    let error = book
        .assign_venue(VenueId::new("XLON"), emea())
        .expect_err("a venue settles in one jurisdiction");
    assert!(
        error.message().contains("already settles"),
        "{}",
        error.message()
    );
    assert_eq!(book.jurisdiction_of(&VenueId::new("XLON")), Some(&emea()));
    assert_eq!(
        book.calendar_for(&VenueId::new("XLON"), &emea())?
            .convention(),
        SettlementConvention::T1
    );
    Ok(())
}

#[test]
fn a_weekend_plan_that_assumes_same_day_availability_is_refused() -> Result<()> {
    // A collateral requirement with Saturday value, at a venue that margins
    // through the weekend against settlement rails that do not. The two
    // instructions below are three hours apart on the same Friday, and that is
    // the whole difference between the capital being there and not.
    let planner = planner_with(
        dec!("100000000"),
        dec!("100000000"),
        dec!("25"),
        SettlementConvention::T0,
    )?;
    let venue = at_venue("XLON");
    let needed_by = saturday_noon();

    let request_at = |now: Timestamp| -> Result<PrePositioningRequest> {
        Ok(
            PrePositioningRequest::new(treasury(), dec!("50000000"), FxRates::new(Currency::USD))?
                .with_forecast(margin_forecast(
                    &venue,
                    dec!("9000000"),
                    dec!("10000000"),
                    dec!("11000000"),
                    now,
                    needed_by.since(now),
                )?),
        )
    };

    // Even a same-day calendar does not deliver same day across a weekend.
    let late = friday_evening();
    let quote = planner
        .settlement()
        .calendar_for(&venue.venue, &venue.region)?
        .quote(late)?;
    assert!(!quote.made_cutoff, "{}", quote.describe());
    assert_eq!(quote.available_at.weekday(), 0, "{}", quote.describe());
    assert!(quote.days_in_flight_stat > 2.0, "{}", quote.describe());
    assert!(!quote.arrives_by(needed_by));

    let refused = planner.plan(&request_at(late)?, &idle_allocation(&planner, late)?, late)?;
    assert!(
        refused.moves.is_empty(),
        "capital was committed across a weekend it could not cross"
    );
    let refusal = refused
        .refusals_because(RefusalReason::SettlesTooLate)
        .next()
        .ok_or_else(|| qip_core::error::Error::not_found("no settlement refusal"))?;
    assert!(refusal.detail.contains("after"), "{}", refusal.detail);
    assert!(
        refusal.detail.contains("day(s) after it is needed"),
        "the refusal does not say how late the capital would be: {}",
        refusal.detail
    );

    // The same lane instructed three hours earlier, inside the cut-off, settles
    // on Friday and is there for the weekend.
    let early = friday_afternoon();
    let accepted = planner.plan(
        &request_at(early)?,
        &idle_allocation(&planner, early)?,
        early,
    )?;
    assert_eq!(
        accepted.moves.len(),
        1,
        "an instruction inside the cut-off was refused too, so the refusal is not about \
         settlement: {:?}",
        accepted.refusals
    );
    let move_ = accepted
        .moves
        .first()
        .ok_or_else(|| qip_core::error::Error::not_found("no move"))?;
    assert!(move_.settlement.made_cutoff);
    assert!(move_.settlement.arrives_by(needed_by));
    Ok(())
}

#[test]
fn settlement_counts_settlement_days_and_skips_the_ones_that_do_not_settle() -> Result<()> {
    let t2 = SettlementCalendar::weekday(SettlementConvention::T2)?;
    // Thursday T+2 is Monday, not Saturday.
    let quote = t2.quote(thursday())?;
    assert!(quote.made_cutoff);
    assert_eq!(quote.available_at.weekday(), 0, "{}", quote.describe());
    assert!(quote.days_in_flight_stat > 3.0);

    // Friday evening on a T+1 calendar rolls to a Monday value date and settles
    // on Tuesday: two boundaries in one instruction.
    let t1 = SettlementCalendar::weekday(SettlementConvention::T1)?;
    let late = t1.quote(friday_evening())?;
    assert!(!late.made_cutoff);
    assert_eq!(late.value_date.weekday(), 0);
    assert_eq!(late.available_at.weekday(), 1);

    // A holiday on the Monday pushes both a day further.
    let with_holiday = t1.clone().with_holiday(monday_morning());
    let over_holiday = with_holiday.quote(friday_evening())?;
    assert_eq!(over_holiday.value_date.weekday(), 1);
    assert_eq!(over_holiday.available_at.weekday(), 2);

    // Saturdays do not settle, and neither does the holiday.
    assert!(!t1.is_settlement_day(Timestamp::from_civil(2024, 3, 9)));
    assert!(t1.is_settlement_day(monday_morning()));
    assert!(!with_holiday.is_settlement_day(monday_morning()));
    Ok(())
}

#[test]
fn a_settlement_calendar_that_pays_out_before_its_own_cut_off_is_refused() -> Result<()> {
    let weekdays = qip_financial::calendar::MarketHours::weekday_session("SETTLEMENT", 0, 1440);
    assert!(
        SettlementCalendar::new(weekdays.clone(), SettlementConvention::T0, 16 * 60, 9 * 60)
            .is_err(),
        "a calendar settling before it accepts instructions was allowed"
    );
    assert!(SettlementCalendar::new(weekdays, SettlementConvention::T0, 16 * 60, 17 * 60).is_ok());
    Ok(())
}

// --- the asymmetry ----------------------------------------------------------

#[test]
fn a_shortfall_is_penalised_harder_than_an_equivalent_surplus() -> Result<()> {
    let mut rng = Xoshiro256::seeded(0x000A_55E7);
    for kind in [
        DemandKind::Cash,
        DemandKind::Collateral,
        DemandKind::FxFunding,
        DemandKind::Hedge,
        DemandKind::Inventory,
        DemandKind::Margin,
    ] {
        let asymmetry = ShortfallAsymmetry::for_kind(kind)?;
        assert!(asymmetry.multiple() > 1.0);
        assert!(asymmetry.critical_fractile() > 0.5);
        for _ in 0..200 {
            let gap = Decimal::from_int(1 + (rng.next_u64() % 50_000_000) as i64);
            let over = Duration::from_hours(1 + (rng.next_u64() % 400) as i64);
            let short = asymmetry.shortfall_penalty(gap, over)?;
            let long = asymmetry.surplus_penalty(gap, over)?;
            assert!(
                short > long,
                "{}: a {gap} shortfall cost {short} against {long} for the same surplus",
                kind.as_str()
            );
            assert_eq!(asymmetry.penalty(-gap, over)?, short);
            assert_eq!(asymmetry.penalty(gap, over)?, long);
        }
        // Contractual demands are penalised harder still, because a shortfall
        // there is somebody else choosing what to sell.
        if kind.is_contractual() {
            assert!(
                asymmetry.multiple() >= ShortfallAsymmetry::for_kind(DemandKind::Cash)?.multiple()
            );
        }
    }
    Ok(())
}

#[test]
fn a_symmetric_penalty_cannot_be_configured() -> Result<()> {
    assert!(ShortfallAsymmetry::new(400.0, 400.0).is_err());
    assert!(ShortfallAsymmetry::new(300.0, 400.0).is_err());
    assert!(ShortfallAsymmetry::new(400.0, -1.0).is_err());
    let error = ShortfallAsymmetry::new(400.0, 400.0)
        .err()
        .map(|e| e.message().to_string())
        .unwrap_or_default();
    assert!(
        error.contains("under-positions"),
        "the refusal does not say why symmetry is wrong: {error}"
    );
    assert!(ShortfallAsymmetry::new(1200.0, 400.0).is_ok());
    Ok(())
}

#[test]
fn hedge_is_not_a_contractual_demand() -> Result<()> {
    assert!(!DemandKind::Hedge.is_contractual());
    let asymmetry = ShortfallAsymmetry::for_kind(DemandKind::Hedge)?;
    let cash_asymmetry = ShortfallAsymmetry::for_kind(DemandKind::Cash)?;
    // Bit-identical, not approximately equal: the hedge arm must take the
    // cash arm's constant, and `to_bits` keeps the exact comparison without
    // tripping `clippy::float_cmp`.
    assert_eq!(
        asymmetry.multiple().to_bits(),
        cash_asymmetry.multiple().to_bits(),
        "hedge should apply the same asymmetry as cash (non-contractual demand)"
    );
    let margin_asymmetry = ShortfallAsymmetry::for_kind(DemandKind::Margin)?;
    assert!(
        asymmetry.multiple() < margin_asymmetry.multiple(),
        "hedge asymmetry should be weaker than margin (contractual demand)"
    );
    Ok(())
}

#[test]
fn the_asymmetry_positions_above_the_demand_it_is_confident_about() -> Result<()> {
    let planner = planner()?;
    let now = thursday();
    let live = idle_allocation(&planner, now)?;
    let venue = at_venue("XLON");
    let request =
        PrePositioningRequest::new(treasury(), dec!("50000000"), FxRates::new(Currency::USD))?
            .with_forecast(margin_forecast(
                &venue,
                dec!("9000000"),
                dec!("10000000"),
                dec!("11000000"),
                now,
                Duration::from_days(4),
            )?);
    let plan = planner.plan(&request, &live, now)?;
    let positioned = plan.moved_into(&venue, DemandKind::Margin);
    assert!(
        positioned > dec!("9000000"),
        "the buffer the asymmetry buys was not applied: {positioned}"
    );
    // But never so far as the upper bound, which is the part of the forecast the
    // planner does not trust.
    assert!(
        positioned < dec!("11000000"),
        "the planner reached into the wide part of the interval: {positioned}"
    );
    Ok(())
}

// --- composing qip-capital's limits -----------------------------------------

#[test]
fn a_transfer_breaching_the_allocators_venue_limit_is_refused_not_clipped() -> Result<()> {
    // The venue already carries a live strategy allocation from `qip-capital`;
    // the fabric must fit inside what is left, and where it cannot, it must
    // decline rather than send a smaller wire nobody decided on.
    let planner = planner_with(
        dec!("100000000"),
        dec!("20000000"),
        dec!("25"),
        SettlementConvention::T1,
    )?;
    let now = thursday();
    let live = allocator(&planner).allocate(
        &[proposal("momentum-v3", "XLON", 2.4, 4_000_000)?],
        0.0,
        now,
    )?;
    let venue = at_venue("XLON");
    let already = live.for_venue(&VenueId::new("XLON"));
    assert!(
        already.is_positive(),
        "the live allocation did not commit anything at the venue, so the test is vacuous"
    );

    let headroom = planner.limits().venue_limit(&VenueId::new("XLON")) - already;
    // Ask for more than the headroom, comfortably.
    let ask = headroom + dec!("5000000");
    let request =
        PrePositioningRequest::new(treasury(), dec!("90000000"), FxRates::new(Currency::USD))?
            .with_forecast(margin_forecast(
                &venue,
                ask,
                ask + dec!("1000000"),
                ask + dec!("2000000"),
                now,
                Duration::from_days(4),
            )?);

    let plan = planner.plan(&request, &live, now)?;
    assert!(
        plan.moved_into(&venue, DemandKind::Margin).is_zero(),
        "the transfer was silently clipped to fit rather than refused"
    );
    let refusal = plan
        .refusals_because(RefusalReason::VenueLimit)
        .next()
        .ok_or_else(|| qip_core::error::Error::not_found("no venue-limit refusal"))?;
    assert!(
        refusal.detail.contains(&already.to_string()),
        "the refusal does not name what the venue already carries: {}",
        refusal.detail
    );
    assert!(
        refusal.detail.contains(
            &planner
                .limits()
                .venue_limit(&VenueId::new("XLON"))
                .to_string()
        ),
        "the refusal does not name the limit: {}",
        refusal.detail
    );
    Ok(())
}

#[test]
fn the_drawdown_response_shuts_the_fabric_down_with_the_rest_of_the_book() -> Result<()> {
    // The fabric spends the allocator's headroom, so a drawdown deep enough to
    // take the budget to zero stops pre-positioning too. A layer that kept
    // moving capital around a book being taken off would be routing around the
    // risk response.
    let planner = planner()?;
    let now = thursday();
    let venue = at_venue("XLON");
    let request =
        PrePositioningRequest::new(treasury(), dec!("50000000"), FxRates::new(Currency::USD))?
            .with_forecast(margin_forecast(
                &venue,
                dec!("9000000"),
                dec!("10000000"),
                dec!("11000000"),
                now,
                Duration::from_days(4),
            )?);

    let calm = planner.plan(
        &request,
        &allocator(&planner).allocate(&[], 0.02, now)?,
        now,
    )?;
    assert_eq!(calm.moves.len(), 1);

    let deep = allocator(&planner).allocate(&[], 0.30, now)?;
    assert!(deep.budget.is_zero(), "the fixture drawdown did not bite");
    let stopped = planner.plan(&request, &deep, now)?;
    assert!(stopped.moves.is_empty());
    assert!(stopped.budget.is_zero());
    assert!(stopped.is_within_budget());
    Ok(())
}

// --- scoring after the fact -------------------------------------------------

/// Two lanes: one that really needs capital, one whose forecast is wrong.
fn scoring_request(
    ghost_lower: Decimal,
    ghost_point: Decimal,
    at: Timestamp,
) -> Result<PrePositioningRequest> {
    Ok(
        PrePositioningRequest::new(treasury(), dec!("50000000"), FxRates::new(Currency::USD))?
            .with_forecast(margin_forecast(
                &at_venue("XLON"),
                dec!("9000000"),
                dec!("10000000"),
                dec!("11000000"),
                at,
                Duration::from_days(4),
            )?)
            .with_forecast(margin_forecast(
                &at_venue("XETR"),
                ghost_lower,
                ghost_point,
                ghost_point + dec!("1000000"),
                at,
                Duration::from_days(4),
            )?),
    )
}

#[test]
fn evaluate_scores_a_good_plan_above_a_bad_one_on_the_same_realised_demand() -> Result<()> {
    let planner = planner()?;
    let now = thursday();
    let live = idle_allocation(&planner, now)?;

    // What actually happened: London needed what was forecast, Frankfurt needed
    // nothing at all.
    let realised = RealisedDemand::new()
        .with(at_venue("XLON"), DemandKind::Margin, dec!("10000000"))
        .with(at_venue("XETR"), DemandKind::Margin, Decimal::ZERO);

    // The good plan declined the Frankfurt lane: its lower bound was zero.
    let good = planner.plan(
        &scoring_request(Decimal::ZERO, dec!("500000"), now)?,
        &live,
        now,
    )?;
    // The bad plan believed a confident Frankfurt demand that never arrived.
    let bad = planner.plan(
        &scoring_request(dec!("8000000"), dec!("9000000"), now)?,
        &live,
        now,
    )?;

    assert_eq!(
        good.moves.len(),
        1,
        "the good plan moved the wrong number of times"
    );
    assert_eq!(
        bad.moves.len(),
        2,
        "the bad plan did not take the ghost lane"
    );

    let good_score = evaluate(&good, &realised)?;
    let bad_score = evaluate(&bad, &realised)?;

    assert!(
        good_score.net_value > bad_score.net_value,
        "the bad plan scored at least as well: {} against {}",
        good_score.net_value,
        bad_score.net_value
    );
    assert!(
        good_score.net_value.is_positive(),
        "{}",
        good_score.describe()
    );
    assert!(bad_score.idle_surplus > good_score.idle_surplus);
    assert!(good_score.coverage_ratio_stat >= bad_score.coverage_ratio_stat);
    // The interval calibration check: Frankfurt's realised demand fell outside
    // the band the bad plan believed, and the score says so.
    assert!(bad_score.interval_hit_rate_stat < 1.0);
    Ok(())
}

#[test]
fn a_plan_that_pre_positioned_nothing_is_scored_rather_than_skipped() -> Result<()> {
    let planner = planner()?;
    let now = thursday();
    let live = idle_allocation(&planner, now)?;
    // No mobile capital at all, so every lane is refused for want of headroom.
    let request =
        PrePositioningRequest::new(treasury(), Decimal::ZERO, FxRates::new(Currency::USD))?
            .with_forecast(margin_forecast(
                &at_venue("XLON"),
                dec!("9000000"),
                dec!("10000000"),
                dec!("11000000"),
                now,
                Duration::from_days(4),
            )?);

    let plan = planner.plan(&request, &live, now)?;
    assert!(plan.moves.is_empty());
    assert_eq!(plan.lanes.len(), 1, "the lane was not recorded");

    let realised =
        RealisedDemand::new().with(at_venue("XLON"), DemandKind::Margin, dec!("10000000"));
    let score = evaluate(&plan, &realised)?;

    assert_eq!(
        score.lanes.len(),
        1,
        "the empty plan produced no lane outcome"
    );
    assert!(
        score.shortfall.is_positive(),
        "the shortfall went unrecorded"
    );
    assert!(score.positioned.is_zero());
    // Doing nothing scores exactly zero: it is the baseline, neither punished
    // nor credited, and it is a number rather than an absence.
    assert_eq!(score.net_value, Decimal::ZERO);
    assert!(!score.beat_doing_nothing());
    assert!(score.coverage_ratio_stat < 1.0);
    Ok(())
}

#[test]
fn scoring_reports_the_forecast_error_a_forecaster_could_be_improved_on() -> Result<()> {
    let planner = planner()?;
    let now = thursday();
    let live = idle_allocation(&planner, now)?;
    let venue = at_venue("XLON");
    let request =
        PrePositioningRequest::new(treasury(), dec!("50000000"), FxRates::new(Currency::USD))?
            .with_forecast(margin_forecast(
                &venue,
                dec!("9000000"),
                dec!("10000000"),
                dec!("11000000"),
                now,
                Duration::from_days(4),
            )?);
    let plan = planner.plan(&request, &live, now)?;

    // Demand came in above the point estimate: the forecaster ran low.
    let under = RealisedDemand::new().with(venue.clone(), DemandKind::Margin, dec!("10500000"));
    let under_score = evaluate(&plan, &under)?;
    assert!(
        under_score.bias_stat > 0.0,
        "an under-forecast read as unbiased"
    );

    // And above it: the bias flips sign rather than being reported as magnitude.
    let over = RealisedDemand::new().with(venue, DemandKind::Margin, dec!("9500000"));
    let over_score = evaluate(&plan, &over)?;
    assert!(over_score.bias_stat < 0.0);
    assert!(under_score.mean_absolute_error_stat > 0.0);
    assert!(over_score.mean_absolute_error_stat > 0.0);
    Ok(())
}

// --- determinism ------------------------------------------------------------

#[test]
fn the_same_inputs_and_seed_reproduce_the_same_plan_and_the_same_score() -> Result<()> {
    let planner = planner()?;
    let now = thursday();
    let live = idle_allocation(&planner, now)?;

    let build = |order_reversed: bool| -> Result<PrePositioningPlan> {
        let mut forecasts = vec![
            margin_forecast(
                &at_venue("XLON"),
                dec!("9000000"),
                dec!("10000000"),
                dec!("11000000"),
                now,
                Duration::from_days(4),
            )?,
            margin_forecast(
                &at_venue("XETR"),
                dec!("4000000"),
                dec!("5000000"),
                dec!("6000000"),
                now,
                Duration::from_days(4),
            )?,
            margin_forecast(
                &at_venue("XPAR"),
                dec!("2000000"),
                dec!("3000000"),
                dec!("4000000"),
                now,
                Duration::from_days(4),
            )?,
        ];
        if order_reversed {
            forecasts.reverse();
        }
        let mut request =
            PrePositioningRequest::new(treasury(), dec!("50000000"), FxRates::new(Currency::USD))?;
        for forecast in forecasts {
            request = request.with_forecast(forecast);
        }
        planner.plan(&request, &live, now)
    };

    let first = build(false)?;
    let second = build(false)?;
    assert_eq!(first, second, "two identical runs produced different plans");
    // And the order the forecasts arrived in does not change the answer, which
    // is what makes a plan diffable against the previous one.
    assert_eq!(first, build(true)?, "input order changed the plan");

    // The one stochastic operation in the crate: same seed, same world.
    let forecasts: Vec<DemandForecast> = vec![
        margin_forecast(
            &at_venue("XLON"),
            dec!("9000000"),
            dec!("10000000"),
            dec!("11000000"),
            now,
            Duration::from_days(4),
        )?,
        margin_forecast(
            &at_venue("XETR"),
            dec!("4000000"),
            dec!("5000000"),
            dec!("6000000"),
            now,
            Duration::from_days(4),
        )?,
    ];
    let mut rng_a = Xoshiro256::seeded(0xFEED_BEEF);
    let mut rng_b = Xoshiro256::seeded(0xFEED_BEEF);
    let mut rng_c = Xoshiro256::seeded(0x0BAD_C0DE);
    let world_a = RealisedDemand::sample(&forecasts, &mut rng_a);
    let world_b = RealisedDemand::sample(&forecasts, &mut rng_b);
    let world_c = RealisedDemand::sample(&forecasts, &mut rng_c);
    assert_eq!(
        world_a, world_b,
        "a fixed seed produced two different worlds"
    );
    assert_ne!(world_a, world_c, "two seeds produced the same world");

    assert_eq!(evaluate(&first, &world_a)?, evaluate(&second, &world_b)?);
    Ok(())
}

#[test]
fn a_backtest_over_many_sampled_worlds_reproduces_exactly() -> Result<()> {
    // The shape a backtest actually takes: plan once, score against many drawn
    // worlds, average. Two runs of the whole loop must agree to the last unit,
    // or nothing measured across two versions of the forecaster is comparable.
    let planner = planner()?;
    let now = thursday();
    let live = idle_allocation(&planner, now)?;
    let forecasts: Vec<DemandForecast> = ["XLON", "XETR", "XPAR"]
        .iter()
        .map(|venue| {
            margin_forecast(
                &at_venue(venue),
                dec!("6000000"),
                dec!("8000000"),
                dec!("10000000"),
                now,
                Duration::from_days(4),
            )
        })
        .collect::<Result<Vec<_>>>()?;
    let mut request =
        PrePositioningRequest::new(treasury(), dec!("50000000"), FxRates::new(Currency::USD))?;
    for forecast in forecasts.clone() {
        request = request.with_forecast(forecast);
    }
    let plan = planner.plan(&request, &live, now)?;
    assert!(!plan.moves.is_empty());

    let run = |seed: u64| -> Result<Decimal> {
        let mut rng = Xoshiro256::seeded(seed);
        let mut total = Decimal::ZERO;
        for _ in 0..64 {
            let world = RealisedDemand::sample(&forecasts, &mut rng);
            total += evaluate(&plan, &world)?.net_value;
        }
        Ok(total)
    };
    assert_eq!(run(0x51EED)?, run(0x51EED)?);
    assert_ne!(run(0x51EED)?, run(0x51EEE)?);
    Ok(())
}

// --- the optimisation report ------------------------------------------------

#[test]
fn the_greedy_allocation_is_reported_against_its_own_relaxation_bound() -> Result<()> {
    // The bound is an upper bound on what any plan could have achieved against
    // the same budget and the same venue limits, so the plan can never beat it.
    let planner = planner_with(
        dec!("100000000"),
        dec!("100000000"),
        dec!("25"),
        SettlementConvention::T1,
    )?;
    let now = thursday();
    let live = idle_allocation(&planner, now)?;
    let mut request =
        PrePositioningRequest::new(treasury(), dec!("12000000"), FxRates::new(Currency::USD))?;
    for (index, venue) in ["XLON", "XETR", "XPAR", "XAMS"].iter().enumerate() {
        let point = Decimal::from_int(4_000_000 + index as i64 * 1_500_000);
        request = request.with_forecast(margin_forecast(
            &at_venue(venue),
            point - dec!("500000"),
            point,
            point + dec!("500000"),
            now,
            Duration::from_days(4 + index as i64),
        )?);
    }
    let plan = planner.plan(&request, &live, now)?;
    let bound = plan
        .relaxation_bound_stat
        .ok_or_else(|| qip_core::error::Error::not_found("no relaxation bound was reported"))?;
    assert!(
        plan.expected_net_value().to_f64() <= bound + 1e-6,
        "the plan claims {} against an upper bound of {bound}",
        plan.expected_net_value()
    );
    assert!(bound > 0.0);
    assert!(!plan.describe().is_empty());
    Ok(())
}

// --- currency ---------------------------------------------------------------

#[test]
fn an_unpriced_currency_is_refused_rather_than_assumed_to_be_at_parity() -> Result<()> {
    let rates = FxRates::new(Currency::USD).with_rate(Currency::JPY, dec!("0.0067"))?;
    assert_eq!(rates.to_base(dec!("100"), Currency::USD)?, dec!("100"));
    assert_eq!(rates.to_base(dec!("100"), Currency::JPY)?, dec!("0.67"));
    assert!(rates.to_base(dec!("100"), Currency::GBP).is_err());
    assert!(
        rates
            .convert(dec!("100"), Currency::USD, Currency::GBP)
            .is_err()
    );
    assert!(rates.with_rate(Currency::GBP, Decimal::ZERO).is_err());
    Ok(())
}

#[test]
fn a_cross_currency_transfer_pays_the_impact_of_being_a_large_one() -> Result<()> {
    // Square-root impact, reused from `qip-financial`: doubling the size more
    // than doubles the conversion cost, so a transfer that is a meaningful share
    // of a thin market pays for being one.
    let model = cost_model(dec!("25"))?;
    let calendar = SettlementCalendar::weekday(SettlementConvention::T1)?;
    let quote = calendar.quote(thursday())?;
    let from = treasury();
    let to = CapitalLocation::new(Region::new("apac"), Currency::JPY, VenueId::new("XTKS"));

    let small = model.price(
        dec!("100000000"),
        &from,
        &to,
        &quote,
        Duration::from_days(2),
    )?;
    let large = model.price(
        dec!("400000000"),
        &from,
        &to,
        &quote,
        Duration::from_days(2),
    )?;
    assert!(large.fx_conversion > small.fx_conversion * dec!("4"));
    assert!(large.upper > large.total);
    assert!(!large.describe().is_empty());

    // Within a currency there is no conversion leg at all.
    let domestic = model.price(
        dec!("100000000"),
        &from,
        &at_venue("XLON"),
        &quote,
        Duration::from_days(2),
    )?;
    assert!(domestic.fx_conversion.is_zero());
    assert!(
        model
            .price(dec!("-1"), &from, &to, &quote, Duration::ZERO)
            .is_err()
    );
    Ok(())
}

#[test]
fn a_lane_already_covered_by_what_is_on_hand_is_not_topped_up_on_a_point_estimate() -> Result<()> {
    let planner = planner()?;
    let now = thursday();
    let live = idle_allocation(&planner, now)?;
    let venue = at_venue("XLON");
    // On hand covers the lower bound but not the point estimate. Moving on the
    // difference would be pre-positioning on a number the forecaster cannot
    // defend.
    let request =
        PrePositioningRequest::new(treasury(), dec!("50000000"), FxRates::new(Currency::USD))?
            .with_balance(LocationBalance::new(
                venue.clone(),
                DemandKind::Margin,
                dec!("9500000"),
            )?)
            .with_forecast(margin_forecast(
                &venue,
                dec!("9000000"),
                dec!("10000000"),
                dec!("11000000"),
                now,
                Duration::from_days(4),
            )?);

    let plan = planner.plan(&request, &live, now)?;
    assert!(plan.moves.is_empty());
    let refusal = plan
        .refusals_because(RefusalReason::NoConfidentDemand)
        .next()
        .ok_or_else(|| qip_core::error::Error::not_found("no confidence refusal"))?;
    assert!(
        refusal.detail.contains("point estimate"),
        "{}",
        refusal.detail
    );
    assert!(!refusal.describe().is_empty());
    Ok(())
}

#[test]
fn a_forecaster_with_no_history_refuses_rather_than_defaulting() -> Result<()> {
    let forecaster = DemandForecaster::new();
    assert!(
        forecaster
            .forecast(
                at_venue("XLON"),
                DemandKind::Cash,
                &[],
                thursday(),
                Duration::from_days(2),
            )
            .is_err()
    );
    // And a forecast that reaches nowhere is not a forecast.
    let history = [DemandObservation::new(thursday(), dec!("1000"))];
    assert!(
        forecaster
            .forecast(
                at_venue("XLON"),
                DemandKind::Cash,
                &history,
                thursday(),
                Duration::ZERO,
            )
            .is_err()
    );
    assert!(forecaster.with_confidence(1.5).is_err());
    assert!(forecaster.with_confidence(0.95).is_ok());
    Ok(())
}

#[test]
fn a_forecaster_refuses_history_that_reaches_past_its_own_as_of_instant() -> Result<()> {
    // Point-in-time leakage: fitting a forecast made "as of" some instant on an
    // observation dated after that instant is how a backtest built from a
    // full-run history reports a forecaster that "knew" a shortfall was coming
    // for a lane, when the production loop — which only ever appends an
    // observation once a fill has actually happened — never has one to leak.
    let forecaster = DemandForecaster::new();
    let as_of = thursday();
    let past = vec![
        DemandObservation::new(
            as_of.saturating_sub(Duration::from_days(2)),
            dec!("1000000"),
        ),
        DemandObservation::new(
            as_of.saturating_sub(Duration::from_days(1)),
            dec!("1100000"),
        ),
        DemandObservation::new(as_of, dec!("1200000")),
    ];

    // Assert the premise first: a history entirely at or before `as_of` fits
    // cleanly, so the refusal below is caused by the future-dated entry added
    // to it and not by something else about the shape of the history.
    assert!(
        forecaster
            .forecast(
                at_venue("XLON"),
                DemandKind::Cash,
                &past,
                as_of,
                Duration::from_days(3),
            )
            .is_ok(),
        "a history entirely at or before as_of was refused for the wrong reason"
    );

    let mut leaking = past;
    leaking.push(DemandObservation::new(
        as_of.saturating_add(Duration::from_days(1)),
        dec!("5000000"),
    ));

    let err = forecaster
        .forecast(
            at_venue("XLON"),
            DemandKind::Cash,
            &leaking,
            as_of,
            Duration::from_days(3),
        )
        .expect_err(
            "a forecast fitted on an observation from after its own as-of instant was accepted",
        );
    assert!(
        err.to_string()
            .contains("after the forecast's as-of instant"),
        "the refusal did not name the leakage as the reason: {err}"
    );
    Ok(())
}

// --- rates that cannot be applied to money ----------------------------------

#[test]
fn a_penalty_rate_that_cannot_charge_a_gap_is_refused_by_side_while_a_stated_one_still_charges()
-> Result<()> {
    // `ShortfallAsymmetry::new` proves both rates finite and the shortfall
    // rate the larger, and a rate whose product with the gap is not
    // representable satisfies both. The penalty is the entire benefit side of
    // the planner's inequality, so a penalty silently answered as zero says
    // "being short this capital costs nothing" and refuses every transfer that
    // would have covered it — a control that reads as a decision.
    let over = Duration::from_days(30);
    let gap = dec!("1000000");

    // The admitting half first, so the refusal below is about the rate.
    let stated = ShortfallAsymmetry::new(1_200.0, 400.0)?;
    let charged = stated.shortfall_penalty(gap, over)?;
    assert!(
        charged > Decimal::ZERO,
        "a stated rate still charges for a shortfall, and charged {charged}"
    );
    assert!(
        stated.surplus_penalty(gap, over)? < charged,
        "and still charges a surplus less than a shortfall"
    );

    let unchargeable = ShortfallAsymmetry::new(1e308, 400.0)?;
    let refusal = unchargeable
        .shortfall_penalty(gap, over)
        .expect_err("a rate whose product with the gap is unrepresentable cannot be charged");
    assert!(
        matches!(refusal, qip_core::error::Error::Numeric(_)),
        "an unchargeable rate is a numeric refusal, not an invalid input: {refusal:?}"
    );
    let message = refusal.message();
    assert!(
        message.contains("shortfall") && !message.contains("surplus of"),
        "the refusal must name which side could not be charged: {message}"
    );
    assert!(
        message.contains("ShortfallAsymmetry::new"),
        "and must say what to do instead of sizing against an unpriced tail: {message}"
    );
    // The surplus rate on the same asymmetry is stated, so it still charges:
    // one poisoned rate does not take the whole model out of service.
    assert!(unchargeable.surplus_penalty(gap, over)? > Decimal::ZERO);
    Ok(())
}

#[test]
fn a_funding_rate_that_cannot_price_a_transfer_is_refused_by_currency_and_a_stated_one_prices()
-> Result<()> {
    // The capital path, where a wrongly-priced move is worse than a
    // wrongly-priced route: a funding differential and an in-flight
    // opportunity cost of zero make a transfer look like it costs only its
    // wire fee, and the planner then moves capital on the strength of it.
    let calendar = SettlementCalendar::weekday(SettlementConvention::T1)?;
    let quote = calendar.quote(thursday())?;
    let holding = Duration::from_days(3);
    let amount = dec!("1000000");
    let euro_venue = CapitalLocation::new(
        Region::new("emea"),
        Currency::EUR,
        VenueId::new("EURO-DESK"),
    );

    // The admitting half: the shipped curve prices this cross.
    let priced =
        cost_model(dec!("25"))?.price(amount, &treasury(), &euro_venue, &quote, holding)?;
    assert!(
        priced.in_flight_opportunity > Decimal::ZERO,
        "a stated opportunity rate charges for capital in transit, and charged {}",
        priced.in_flight_opportunity
    );
    assert!(priced.total > priced.wire_fee, "and costs more than a wire");

    let poisoned_funding = TransferCostModel::new(
        TransactionCostModel::listed(1.0),
        LiquidityProfile::listed(Decimal::from_int(5_000_000_000), 1.0),
        FundingCurve::flat(400.0)?.with_rate(Currency::USD, 1e308)?,
        dec!("25"),
        300.0,
    )?;
    let refusal = poisoned_funding
        .price(amount, &treasury(), &euro_venue, &quote, holding)
        .expect_err("a differential that cannot be charged cannot price the transfer");
    let message = refusal.message();
    assert!(
        message.contains("USD") && message.contains("EUR"),
        "the refusal must name the pair whose carry could not be priced: {message}"
    );
    assert!(
        message.contains("FundingCurve::with_rate"),
        "and must say what to correct rather than moving capital for a wire fee: {message}"
    );

    let poisoned_opportunity = TransferCostModel::new(
        TransactionCostModel::listed(1.0),
        LiquidityProfile::listed(Decimal::from_int(5_000_000_000), 1.0),
        FundingCurve::flat(400.0)?,
        dec!("25"),
        1e308,
    )?;
    let refusal = poisoned_opportunity
        .price(amount, &treasury(), &euro_venue, &quote, holding)
        .expect_err("an opportunity rate that cannot be charged cannot price the transfer");
    assert!(
        refusal.message().contains("opportunity cost"),
        "the refusal must name the component that failed: {}",
        refusal.message()
    );
    Ok(())
}

#[test]
fn a_transfer_whose_conversion_cannot_be_represented_is_refused_rather_than_aborting() -> Result<()>
{
    // `TransferCostModel::price` priced the conversion through
    // `TransactionCostModel::estimate`, which panicked on the refusal
    // `checked_estimate` returns. The release profile is `panic = "abort"`, so
    // one transfer too large to price ended the process that could have
    // refused it — from inside a function that returns a `Result`.
    //
    // The fx model is a sound one: every rate is under the per-trade ceiling
    // `checked` enforces, so this is the notional failing, not the record.
    let fx = TransactionCostModel {
        impact_coefficient_bps: 9_000.0,
        ..TransactionCostModel::default()
    };
    assert!(
        fx.clone().checked().is_ok(),
        "the premise is a valid fx model, and this one was refused"
    );
    // Premise: at a participation past the square-root cap of 4 the impact
    // term is 9,000bp x 2 = 18,000bp, which on the largest representable
    // amount has no representable product.
    let amount = Decimal::MAX;
    assert!(
        amount.checked_apply_bps(18_000.0).is_none(),
        "the premise is a conversion cost too large to represent"
    );

    let model = TransferCostModel::new(
        fx,
        LiquidityProfile::listed(Decimal::from_int(5_000_000_000), 1.0),
        FundingCurve::flat(400.0)?,
        dec!("25"),
        300.0,
    )?;
    let quote = SettlementCalendar::weekday(SettlementConvention::T1)?.quote(thursday())?;
    let euro_venue = CapitalLocation::new(
        Region::new("emea"),
        Currency::EUR,
        VenueId::new("EURO-DESK"),
    );
    let refusal = model
        .price(
            amount,
            &treasury(),
            &euro_venue,
            &quote,
            Duration::from_days(3),
        )
        .expect_err("a conversion cost that cannot be represented prices no transfer");
    assert_eq!(refusal.code(), "numeric", "got {refusal}");
    let message = refusal.message();
    assert!(
        message.contains("bp of impact_coefficient_bps at this participation:"),
        "the refusal must name the term that could not be priced: {message}"
    );
    assert!(
        message.contains("the USD -> EUR conversion"),
        "and the corridor it was pricing: {message}"
    );
    Ok(())
}

#[test]
fn a_transfer_model_built_on_an_fx_model_with_a_non_finite_spread_is_refused_at_construction()
-> Result<()> {
    // The fx model's fields are public, and `TransferCostModel::new` checked
    // the wire fee and the opportunity rate but not the model every
    // conversion is priced on. A spread that is not a number was admitted at
    // construction and found only on the first cross-currency transfer,
    // which is the latest and least attributable moment to find it.
    let liquidity = || LiquidityProfile::listed(Decimal::from_int(5_000_000_000), 1.0);

    // The admitting half: a finite spread builds.
    let sound = TransactionCostModel {
        half_spread_bps: 2.5,
        ..TransactionCostModel::default()
    };
    TransferCostModel::new(
        sound,
        liquidity(),
        FundingCurve::flat(400.0)?,
        dec!("25"),
        300.0,
    )?;

    for spread in [f64::INFINITY, f64::NAN] {
        let poisoned = TransactionCostModel {
            half_spread_bps: spread,
            ..TransactionCostModel::default()
        };
        let refusal = TransferCostModel::new(
            poisoned,
            liquidity(),
            FundingCurve::flat(400.0)?,
            dec!("25"),
            300.0,
        )
        .err()
        .ok_or_else(|| {
            qip_core::error::Error::invalid(format!(
                "a transfer model on a {spread}bp spread was built; it must be refused"
            ))
        })?;
        assert_eq!(refusal.code(), "invalid", "got {refusal}");
        assert!(
            refusal.message().contains("half_spread_bps is "),
            "the refusal must name the field to correct: {refusal}"
        );
    }
    Ok(())
}

#[test]
fn a_deadline_is_judged_met_missed_or_undecidable_under_the_calendar_the_venue_settles_on()
-> Result<()> {
    let mut book = SettlementBook::new();
    book.declare_jurisdiction(
        emea(),
        SettlementCalendar::weekday(SettlementConvention::T2)?,
    )?;
    book.assign_venue(VenueId::new("XLON"), emea())?;
    let venue = VenueId::new("XLON");
    let tuesday_noon = Timestamp::from_civil(2024, 3, 12).saturating_add(Duration::from_hours(12));
    let friday_next = Timestamp::from_civil(2024, 3, 15);

    // Hand-computed: Thursday 09:00 on T+2 over a weekend is due Monday 11 March.
    let verdict = book.judge_deadline(&venue, &emea(), thursday(), tuesday_noon, friday_next);
    let DeadlineVerdict::Met { calendar, due } = verdict else {
        panic!("expected Met, got {verdict:?}");
    };
    assert_eq!(due.to_date_string(), "2024-03-11");
    assert!(
        calendar.contains("T+2") && calendar.contains("emea"),
        "{calendar}"
    );

    // The same obligation against a deadline the weekend overruns is Missed,
    // and it is known before the deadline arrives.
    let wednesday = Timestamp::from_civil(2024, 3, 6);
    let before = Timestamp::from_civil(2024, 3, 8);
    let verdict = book.judge_deadline(&venue, &emea(), thursday(), before, wednesday);
    assert!(
        matches!(&verdict, DeadlineVerdict::Missed { lateness, .. } if *lateness > Duration::ZERO),
        "{verdict:?}"
    );

    // On time but not yet due: "met" would be premature.
    let verdict = book.judge_deadline(
        &venue,
        &emea(),
        thursday(),
        tuesday_noon,
        friday_afternoon(),
    );
    assert!(
        matches!(
            verdict,
            DeadlineVerdict::Undecidable(UndecidableReason::NotYetDue { .. })
        ),
        "{verdict:?}"
    );

    // A holiday on the Monday moves the due date a day; a Monday-evening deadline is missed.
    let mut holiday = SettlementBook::new();
    holiday.declare_jurisdiction(
        emea(),
        SettlementCalendar::weekday(SettlementConvention::T2)?.with_holiday(monday_morning()),
    )?;
    holiday.assign_venue(venue.clone(), emea())?;
    let monday_end = Timestamp::from_civil(2024, 3, 11).saturating_add(Duration::from_hours(23));
    let verdict = holiday.judge_deadline(&venue, &emea(), thursday(), monday_end, friday_next);
    let DeadlineVerdict::Missed { due, .. } = verdict else {
        panic!("expected Missed over the holiday, got {verdict:?}");
    };
    assert_eq!(due.to_date_string(), "2024-03-12");

    // No calendar for the venue: undecidable, never a default date.
    let stranger = VenueId::new("XNYS");
    let verdict = book.judge_deadline(&stranger, &emea(), thursday(), tuesday_noon, friday_next);
    assert!(
        matches!(&verdict, DeadlineVerdict::Undecidable(UndecidableReason::NoCalendar(m)) if m.contains("assign_venue")),
        "{verdict:?}"
    );
    Ok(())
}

// --- the forecast contract (ADR 0159 decisions 21 and 22) --------------------

/// Twelve noisy daily readings of a rising demand, and an `as_of` at the last.
fn noisy_history() -> (Vec<DemandObservation>, Timestamp) {
    let mut rng = Xoshiro256::seeded(0x11_5701);
    let start = thursday();
    let history = (0..12)
        .map(|day| {
            let noise = (rng.next_f64() - 0.5) * 160_000.0;
            DemandObservation::new(
                start.saturating_add(Duration::from_days(day)),
                Decimal::from_int(1_000_000 + day * 20_000 + noise as i64),
            )
        })
        .collect();
    (history, start.saturating_add(Duration::from_days(11)))
}

fn relative_gap(a: Decimal, b: f64) -> f64 {
    ((a.to_f64() - b) / b).abs()
}

#[test]
fn a_demand_forecast_states_a_measured_uncertainty_split_that_sums_to_its_prediction_variance_and_marks_regime_and_impact_unmeasurable()
-> Result<()> {
    use qip_contracts::forecast::Stated;

    let (history, as_of) = noisy_history();
    // The floor is off so the band is the fitted one; the floor case follows.
    let forecast = DemandForecaster::new()
        .with_dispersion_floor(0.0)?
        .forecast(
            at_venue("XLON"),
            DemandKind::Cash,
            &history,
            as_of,
            Duration::from_days(5),
        )?;
    // Premise: the interval is not truncated at zero and has width, so the
    // variance it encodes is a number to compare the split to.
    assert!(forecast.interval().lower().is_positive());
    assert!(forecast.interval().width().is_positive());
    let encoded = forecast.interval().dispersion_stat().powi(2);

    let contract = forecast.to_forecast()?;
    let split = &contract.uncertainty;
    assert!(
        split.aleatoric.is_positive() && split.epistemic.is_positive(),
        "{split:?}"
    );
    // The pair sums to the prediction variance the interval already encodes.
    assert!(
        relative_gap(split.total()?, encoded) < 1e-6,
        "{} against {encoded}",
        split.total()?
    );
    // And the aleatoric half is the residual alone: more of the horizon
    // widens the epistemic part and leaves it where it was.
    let further = DemandForecaster::new()
        .with_dispersion_floor(0.0)?
        .forecast(
            at_venue("XLON"),
            DemandKind::Cash,
            &history,
            as_of,
            Duration::from_days(40),
        )?;
    let further = further.to_forecast()?;
    assert_eq!(further.uncertainty.aleatoric, split.aleatoric);
    assert!(further.uncertainty.epistemic > split.epistemic);

    // The tail is the interval's own: (1 - 0.8) / 2 = 10% below its lower bound.
    assert_eq!(contract.tail.probability_bp, 1_000);
    assert_eq!(contract.tail.threshold, forecast.interval().lower());
    // One model, and one model does not disagree with itself.
    assert_eq!(contract.models_consulted, 1);
    assert_eq!(contract.model_disagreement, Decimal::ZERO);
    // A demand forecast has no regime and no profit and loss: stated, with a
    // reason, not written as zero.
    assert!(
        matches!(&contract.regime_confidence_bp, Stated::Unmeasurable { unmeasurable } if !unmeasurable.is_empty())
    );
    assert!(
        matches!(&contract.expected_impact, Stated::Unmeasurable { unmeasurable } if !unmeasurable.is_empty())
    );
    // A consumer that wants the compact state is refused, naming the field.
    let refusal = contract.state().unwrap_err().to_string();
    assert!(refusal.contains("regime_confidence_bp"), "{refusal}");
    // It reads at the horizon and not after it.
    assert!(contract.read_at(as_of).is_ok());
    assert!(contract.read_at(forecast.needed_by()).is_err());
    // And survives the wire as it was written.
    let bytes = contract.encode()?;
    assert_eq!(qip_contracts::forecast::Forecast::decode(&bytes)?, contract);
    Ok(())
}

#[test]
fn the_floor_a_tidy_history_earned_is_stated_as_what_more_history_would_remove() -> Result<()> {
    // Identical readings fit with zero residual, so the band is the floor's.
    // The lane's own randomness measured zero; everything the floor added is
    // the forecaster's humility about a sample too tidy to trust, which more
    // history would remove.
    let start = thursday();
    let history: Vec<DemandObservation> = (0..6)
        .map(|day| {
            DemandObservation::new(
                start.saturating_add(Duration::from_days(day)),
                Decimal::from_int(1_000_000),
            )
        })
        .collect();
    let forecast = DemandForecaster::new().forecast(
        at_venue("XLON"),
        DemandKind::Cash,
        &history,
        start.saturating_add(Duration::from_days(5)),
        Duration::from_days(2),
    )?;
    let contract = forecast.to_forecast()?;
    assert_eq!(contract.uncertainty.aleatoric, Decimal::ZERO);
    assert!(contract.uncertainty.epistemic.is_positive());
    let encoded = forecast.interval().dispersion_stat().powi(2);
    assert!(relative_gap(contract.uncertainty.total()?, encoded) < 1e-6);
    Ok(())
}

#[test]
fn a_demand_forecast_that_cannot_state_its_split_or_its_tail_produces_no_forecast() -> Result<()> {
    let (history, as_of) = noisy_history();
    // One reading supports no dispersion estimate, so there is nothing to split.
    let single = DemandForecaster::new().forecast(
        at_venue("XLON"),
        DemandKind::Cash,
        &history[..1],
        history[0].at,
        Duration::from_days(1),
    )?;
    assert!(single.variance_split().is_none());
    let refusal = single.to_forecast().unwrap_err().to_string();
    assert!(
        refusal.contains("no measured uncertainty split"),
        "{refusal}"
    );

    // A band somebody else produced carries no split either.
    let asserted = DemandForecast::new(
        at_venue("XLON"),
        DemandKind::Cash,
        as_of,
        Duration::from_days(1),
        Interval::new(dec!("90"), dec!("100"), dec!("110"), 0.8)?,
        5,
    )?;
    assert!(asserted.to_forecast().is_err());

    // A wide band on a small, noisy lane is cut off at zero, and the mass below
    // its lower bound is then not the tail its coverage claims.
    let small: Vec<DemandObservation> = [10_i64, 400, 20, 500, 5, 450]
        .iter()
        .enumerate()
        .map(|(day, amount)| {
            DemandObservation::new(
                thursday().saturating_add(Duration::from_days(day as i64)),
                Decimal::from_int(*amount),
            )
        })
        .collect();
    let truncated = DemandForecaster::new().forecast(
        at_venue("XLON"),
        DemandKind::Cash,
        &small,
        thursday().saturating_add(Duration::from_days(5)),
        Duration::from_days(1),
    )?;
    assert_eq!(
        truncated.interval().lower(),
        Decimal::ZERO,
        "premise: the band is cut at zero"
    );
    assert!(
        truncated
            .to_forecast()
            .unwrap_err()
            .to_string()
            .contains("truncated at zero")
    );
    Ok(())
}

#[test]
fn a_demand_forecast_written_before_the_split_existed_still_decodes_without_one() -> Result<()> {
    let (history, as_of) = noisy_history();
    let forecast = DemandForecaster::new().forecast(
        at_venue("XLON"),
        DemandKind::Cash,
        &history,
        as_of,
        Duration::from_days(1),
    )?;
    let mut value = serde_json::to_value(&forecast).expect("encodes");
    assert!(
        value
            .as_object_mut()
            .expect("an object")
            .remove("split")
            .is_some()
    );
    let old: DemandForecast = serde_json::from_value(value).expect("an older record decodes");
    assert!(old.variance_split().is_none());
    assert_eq!(old.interval(), forecast.interval());
    Ok(())
}

/// R12-REASON-3055: a settlement instant walks settlement days, not calendar
/// days. The failure this guards: a T+2 trade formed on a Thursday read as
/// settling on Saturday, so a claim due on Sunday was admitted as resolving
/// after its trade settled when nothing settles before Monday. The holiday
/// arm proves a declared closure moves it a further day, and the Saturday arm
/// that an instant on a closed day starts from the next settlement day.
/// Mutation: advance `day` by one calendar day per settlement day in
/// `SettlementCalendar::after_settlement_days` and the Thursday arm reads
/// Saturday.
#[test]
fn a_thursday_t_plus_two_settles_on_monday_and_a_declared_holiday_moves_it_a_day_further()
-> Result<()> {
    let calendar = SettlementCalendar::weekday(SettlementConvention::T2)?;
    // Premise: calendar days alone would land on Saturday.
    assert!(!calendar.is_settlement_day(thursday().saturating_add(Duration::from_days(2))));
    assert_eq!(
        calendar.after_settlement_days(thursday(), 2)?,
        monday_morning(),
        "a Thursday T+2 settles on the Monday, at the instant's own time of day"
    );
    let closed = calendar.clone().with_holiday(monday_morning());
    assert_eq!(
        closed.after_settlement_days(thursday(), 2)?,
        monday_morning().saturating_add(Duration::from_days(1)),
        "a declared Monday holiday moves the settlement to Tuesday"
    );
    assert_eq!(
        calendar.after_settlement_days(saturday_noon(), 0)?,
        Timestamp::from_civil(2024, 3, 11),
        "an instant on a day nothing settles starts from the next settlement day"
    );
    assert_eq!(calendar.after_settlement_days(thursday(), 0)?, thursday());
    Ok(())
}

/// R12-REASON-3055, owner ruling 2026-11-29: a day settles only when both
/// the home calendar and the subject venue's calendar are open. No holiday
/// dates are committed; this declares a venue holiday only in the fixture.
///
/// Mutation: ignore the venue calendar in `after_settlement_days_with` (use
/// `settlement_day_at_or_after` alone) — the Friday venue holiday is skipped
/// and the settlement reads Friday instead of Monday.
#[test]
fn a_venue_holiday_holds_settlement_until_both_calendars_are_open() -> Result<()> {
    let home = SettlementCalendar::weekday(SettlementConvention::T1)?;
    let friday = thursday().saturating_add(Duration::from_days(1));
    let venue = SettlementCalendar::weekday(SettlementConvention::T1)?.with_holiday(friday);
    assert!(
        home.is_settlement_day(friday) && !venue.is_settlement_day(friday),
        "premise: the home calendar settles on Friday and the venue calendar does not"
    );
    assert_eq!(
        home.after_settlement_days(thursday(), 1)?,
        thursday().saturating_add(Duration::from_days(1)),
        "premise: the home calendar alone settles on Friday"
    );
    assert_eq!(
        home.after_settlement_days_with(&venue, thursday(), 1)?,
        monday_morning(),
        "a venue holiday on Friday moves T+1 settlement to Monday"
    );
    Ok(())
}
