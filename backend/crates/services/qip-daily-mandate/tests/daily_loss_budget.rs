//! R13-RISK-11064: daily loss budgets stop a losing centre for the day.
#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

mod common;

use common::{centre_amounts, d, day};
use qip_core::error::Error;
use qip_daily_mandate::centre::ProfitCentre;
use qip_daily_mandate::ledger::Ledger;
use qip_daily_mandate::risk::{Actor, DailyRiskBook, DailyRiskLimits};

fn limits_for(
    day: qip_daily_mandate::centre::TradingDay,
    centre: &str,
    firm: &str,
) -> DailyRiskLimits {
    DailyRiskLimits::new(day, centre_amounts(d(centre)), d(firm)).expect("valid daily limits")
}

#[test]
fn a_centre_that_breaches_its_daily_loss_budget_is_stopped_for_the_rest_of_the_day() {
    let today = day();
    let mut ledger = Ledger::new();
    ledger
        .record_fill(
            today,
            ProfitCentre::SystematicAlpha,
            "momentum-v1",
            d("-120"),
            d("0"),
            d("0"),
            d("50"),
            "lost more than the daily budget",
        )
        .expect("balanced fill");
    ledger
        .record_fill(
            today,
            ProfitCentre::MarketMaking,
            "spread-v1",
            d("-50"),
            d("0"),
            d("0"),
            d("50"),
            "lost less than the daily budget",
        )
        .expect("balanced fill");

    let mut book = DailyRiskBook::new();
    book.set_limits(limits_for(today, "100", "1000"))
        .expect("limits recorded");
    let stops = book
        .evaluate_day(today, &ledger)
        .expect("the day evaluates against its budgets");
    assert_eq!(stops.len(), 1, "only the breaching centre is stopped");
    let stop = &stops[0];
    assert_eq!(stop.centre, ProfitCentre::SystematicAlpha);
    assert_eq!(stop.day, today);
    assert_eq!(stop.loss, d("-120"));
    assert_eq!(stop.budget, d("100"));
    assert!(stop.reason.contains("breached"), "{}", stop.reason);

    assert!(book.is_stopped(today, ProfitCentre::SystematicAlpha));
    assert_eq!(
        book.stop_for(today, ProfitCentre::SystematicAlpha),
        Some(stop)
    );
    assert!(!book.is_stopped(today, ProfitCentre::MarketMaking));
    assert!(!book.firm_stopped(today));
    assert!(book.firm_breach(today).is_none());

    let refused = book
        .authorise(today, ProfitCentre::SystematicAlpha)
        .expect_err("a stopped centre cannot trade for the rest of the day");
    assert!(matches!(refused, Error::Denied(_)), "{refused:?}");
    assert!(refused.to_string().contains("stopped"), "{refused}");
    book.authorise(today, ProfitCentre::MarketMaking)
        .expect("a centre below its budget keeps trading");

    // The stop is for the rest of the day only.
    let tomorrow = today.next().expect("next day");
    book.set_limits(limits_for(tomorrow, "100", "1000"))
        .expect("next day's limits recorded");
    let next_stops = book
        .evaluate_day(tomorrow, &ledger)
        .expect("next day evaluates");
    assert!(next_stops.is_empty());
    assert!(!book.is_stopped(tomorrow, ProfitCentre::SystematicAlpha));
    book.authorise(tomorrow, ProfitCentre::SystematicAlpha)
        .expect("the centre is allowed again on the next day");

    // A loss equal to the budget is a breach.
    let equality_day = tomorrow.next().expect("another day");
    let mut equal_book = DailyRiskBook::new();
    equal_book
        .set_limits(limits_for(equality_day, "100", "1000"))
        .expect("limits recorded");
    let mut equal_ledger = Ledger::new();
    equal_ledger
        .record_fill(
            equality_day,
            ProfitCentre::TreasuryYield,
            "carry-v1",
            d("-100"),
            d("0"),
            d("0"),
            d("50"),
            "loss equal to the budget",
        )
        .expect("balanced fill");
    let equal_stops = equal_book
        .evaluate_day(equality_day, &equal_ledger)
        .expect("evaluates");
    assert_eq!(equal_stops.len(), 1);
    assert!(equal_book.is_stopped(equality_day, ProfitCentre::TreasuryYield));
}

#[test]
fn a_firm_daily_loss_budget_breach_stops_every_centre_for_the_day() {
    let today = day();
    let mut ledger = Ledger::new();
    ledger
        .record_fill(
            today,
            ProfitCentre::SystematicAlpha,
            "momentum-v1",
            d("-30"),
            d("0"),
            d("0"),
            d("50"),
            "first firm loss",
        )
        .expect("balanced fill");
    ledger
        .record_fill(
            today,
            ProfitCentre::MarketMaking,
            "spread-v1",
            d("-30"),
            d("0"),
            d("0"),
            d("50"),
            "second firm loss",
        )
        .expect("balanced fill");

    let mut book = DailyRiskBook::new();
    book.set_limits(limits_for(today, "100", "50"))
        .expect("limits recorded");
    let stops = book.evaluate_day(today, &ledger).expect("evaluates");
    assert_eq!(stops.len(), ProfitCentre::ALL.len());
    assert!(book.firm_stopped(today));
    let breach = book.firm_breach(today).expect("firm breach recorded");
    assert_eq!(breach.day, today);
    assert_eq!(breach.loss, d("-60"));
    assert_eq!(breach.budget, d("50"));
    assert!(
        breach.reason.contains("firm daily loss budget"),
        "{}",
        breach.reason
    );
    for centre in ProfitCentre::ALL {
        assert!(
            book.is_stopped(today, centre),
            "{} must be stopped",
            centre.label()
        );
        let refused = book
            .authorise(today, centre)
            .expect_err("every centre is stopped on a firm breach");
        assert!(refused.to_string().contains("firm"), "{refused}");
    }
}

#[test]
fn no_model_agent_or_operator_script_can_widen_a_budget_raise_a_limit_or_clear_a_trip() {
    let today = day();
    let mut ledger = Ledger::new();
    ledger
        .record_fill(
            today,
            ProfitCentre::SystematicAlpha,
            "momentum-v1",
            d("-150"),
            d("0"),
            d("0"),
            d("50"),
            "loss beyond budget",
        )
        .expect("balanced fill");
    let limits = limits_for(today, "100", "1000");
    let snapshot = limits.clone();
    let mut book = DailyRiskBook::new();
    book.set_limits(limits).expect("limits recorded");
    book.evaluate_day(today, &ledger).expect("evaluates");
    let stop_before = book.stop_for(today, ProfitCentre::SystematicAlpha).cloned();
    assert!(stop_before.is_some());

    for actor in [
        Actor::Model,
        Actor::Agent,
        Actor::OperatorScript,
        Actor::HumanOperator,
    ] {
        let widened = book
            .widen_budget(actor, today, ProfitCentre::SystematicAlpha, d("1000"))
            .expect_err("widening a daily loss budget is always refused");
        assert!(matches!(widened, Error::Denied(_)), "{widened:?}");
        assert!(
            widened.to_string().contains(actor.label()),
            "refusal must name the actor: {widened}"
        );

        let raised = book
            .raise_limit(actor, today, ProfitCentre::SystematicAlpha, d("9999"))
            .expect_err("raising a limit is always refused");
        assert!(matches!(raised, Error::Denied(_)), "{raised:?}");
        assert!(raised.to_string().contains("raise"), "{raised}");

        let cleared = book
            .clear_trip(actor, today, ProfitCentre::SystematicAlpha)
            .expect_err("clearing a trip is always refused");
        assert!(matches!(cleared, Error::Denied(_)), "{cleared:?}");
        assert!(cleared.to_string().contains("stays stopped"), "{cleared}");

        assert_eq!(
            book.limits_for(today),
            Some(&snapshot),
            "a refused change leaves the limits untouched"
        );
        assert!(
            book.is_stopped(today, ProfitCentre::SystematicAlpha),
            "a refused clear leaves the centre stopped"
        );
        assert_eq!(
            book.stop_for(today, ProfitCentre::SystematicAlpha),
            stop_before.as_ref()
        );
        assert!(
            book.authorise(today, ProfitCentre::SystematicAlpha)
                .is_err()
        );
    }

    assert!(
        book.set_limits(limits_for(today, "100", "1000")).is_err(),
        "limits for a day are set once"
    );
    assert!(
        book.evaluate_day(today.next().expect("next day"), &ledger)
            .is_err(),
        "a day with no recorded loss budget cannot be evaluated"
    );

    let mut incomplete = centre_amounts(d("100"));
    incomplete.remove(&ProfitCentre::Commerce);
    assert!(
        DailyRiskLimits::new(today, incomplete, d("1000")).is_err(),
        "limits missing a centre are refused"
    );
    assert!(
        DailyRiskLimits::new(today, centre_amounts(d("100")), d("0")).is_err(),
        "a zero firm budget is refused"
    );
}
