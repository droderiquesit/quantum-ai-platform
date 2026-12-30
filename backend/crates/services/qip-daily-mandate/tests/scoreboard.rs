//! R13-OBS-11062: the daily and rolling profit scoreboard.
#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

mod common;

use common::{d, day};
use qip_core::Decimal;
use qip_daily_mandate::centre::{ProfitCentre, TradingDay};
use qip_daily_mandate::ledger::Ledger;
use qip_daily_mandate::scoreboard::{DailyScoreboard, ScoreboardBoard, ScoreboardWindow};

fn fixture_day() -> TradingDay {
    day()
}

fn fixture_ledger() -> Ledger {
    let today = fixture_day();
    let six_days_ago = today.offset(-6).expect("six days earlier");
    let two_days_ago = today.offset(-2).expect("two days earlier");
    let mut ledger = Ledger::new();
    ledger
        .record_fill(
            six_days_ago,
            ProfitCentre::SystematicAlpha,
            "momentum-v1",
            d("100"),
            d("5"),
            d("5"),
            d("200"),
            "winning day six days ago",
        )
        .expect("balanced fill");
    ledger
        .record_fill(
            two_days_ago,
            ProfitCentre::SystematicAlpha,
            "momentum-v1",
            d("50"),
            d("5"),
            d("5"),
            d("300"),
            "winning day two days ago",
        )
        .expect("balanced fill");
    ledger
        .record_fill(
            today,
            ProfitCentre::SystematicAlpha,
            "momentum-v1",
            d("-30"),
            d("2"),
            d("3"),
            d("100"),
            "losing day",
        )
        .expect("balanced fill");
    ledger
        .record_lawful_revenue(
            today,
            ProfitCentre::MarketMaking,
            "spread-v1",
            "simulated rebate",
            d("20"),
        )
        .expect("balanced lawful revenue");
    ledger
}

fn ratio(numerator: &str, denominator: &str) -> Decimal {
    d(numerator)
        .checked_div(d(denominator))
        .expect("fixture ratio")
}

#[test]
fn the_daily_and_rolling_scoreboard_matches_the_ledger_for_a_fixture_day() {
    let ledger = fixture_ledger();
    let board = DailyScoreboard::compute(&ledger, fixture_day()).expect("scoreboard computes");
    assert_eq!(board.day, fixture_day());
    assert_eq!(board.ledger_digest, ledger.digest());
    assert_eq!(board.daily.days, 1);
    assert_eq!(board.rolling_seven_day.days, 7);
    assert_eq!(board.rolling_thirty_day.days, 30);
    for window in [
        &board.daily,
        &board.rolling_seven_day,
        &board.rolling_thirty_day,
    ] {
        assert_eq!(
            window.centres.len(),
            ProfitCentre::ALL.len(),
            "every centre must have a scoreboard row"
        );
    }

    let daily_alpha = &board.daily.centres[&ProfitCentre::SystematicAlpha];
    assert_eq!(daily_alpha.net_profit, d("-35"));
    assert_eq!(
        daily_alpha.hit_rate,
        Decimal::ZERO,
        "the only active day lost"
    );
    assert_eq!(
        daily_alpha.cost_ratio,
        d("1"),
        "costs with no income read 1.00"
    );
    assert_eq!(daily_alpha.capacity, d("100"));
    assert_eq!(daily_alpha.drawdown, d("35"));

    let daily_mm = &board.daily.centres[&ProfitCentre::MarketMaking];
    assert_eq!(daily_mm.net_profit, d("20"));
    assert_eq!(daily_mm.hit_rate, d("1"));
    assert_eq!(daily_mm.cost_ratio, Decimal::ZERO);
    assert_eq!(daily_mm.capacity, Decimal::ZERO);
    assert_eq!(daily_mm.drawdown, Decimal::ZERO);

    let daily_firm = &board.daily.firm;
    assert_eq!(
        daily_firm.net_profit,
        d("-15"),
        "the firm lost 35 and earned 20, net -15"
    );
    assert_eq!(daily_firm.hit_rate, Decimal::ZERO);
    assert_eq!(daily_firm.cost_ratio, d("1"));
    assert_eq!(daily_firm.capacity, d("100"));
    assert_eq!(daily_firm.drawdown, d("15"));

    for rolling in [&board.rolling_seven_day, &board.rolling_thirty_day] {
        let alpha = &rolling.centres[&ProfitCentre::SystematicAlpha];
        assert_eq!(alpha.net_profit, d("95"), "90 + 40 - 35 = 95");
        assert_eq!(alpha.hit_rate, ratio("2", "3"));
        assert_eq!(alpha.cost_ratio, ratio("25", "120"));
        assert_eq!(alpha.capacity, d("300"));
        assert_eq!(alpha.drawdown, d("35"), "peak 130 falls to 95");

        let mm = &rolling.centres[&ProfitCentre::MarketMaking];
        assert_eq!(mm.net_profit, d("20"));
        assert_eq!(mm.hit_rate, d("1"));
        assert_eq!(mm.cost_ratio, Decimal::ZERO);

        let commerce = &rolling.centres[&ProfitCentre::Commerce];
        assert_eq!(commerce.net_profit, Decimal::ZERO);
        assert_eq!(commerce.hit_rate, Decimal::ZERO);
        assert_eq!(commerce.cost_ratio, Decimal::ZERO);
        assert_eq!(commerce.capacity, Decimal::ZERO);
        assert_eq!(commerce.drawdown, Decimal::ZERO);

        let firm = &rolling.firm;
        assert_eq!(firm.net_profit, d("115"), "95 + 20 = 115");
        assert_eq!(firm.hit_rate, ratio("2", "3"));
        assert_eq!(firm.cost_ratio, ratio("25", "140"));
        assert_eq!(firm.capacity, d("300"));
        assert_eq!(firm.drawdown, d("15"), "peak 130 falls to 115");
    }

    let single = ScoreboardWindow::compute(&ledger, fixture_day(), 1).expect("one-day window");
    assert_eq!(
        single, board.daily,
        "the daily window is the one-day window"
    );
}

#[test]
fn a_hand_edited_or_missing_centre_scoreboard_is_refused_against_the_ledger() {
    let ledger = fixture_ledger();
    let board = DailyScoreboard::compute(&ledger, fixture_day()).expect("scoreboard computes");
    board
        .verify_against_ledger(&ledger)
        .expect("an unedited scoreboard verifies");

    let mut edited = board.clone();
    edited
        .rolling_seven_day
        .centres
        .get_mut(&ProfitCentre::SystematicAlpha)
        .expect("centre row")
        .net_profit = d("96");
    let err = edited
        .verify_against_ledger(&ledger)
        .expect_err("a hand-edited scoreboard value must be refused");
    assert!(err.to_string().contains("differs from the ledger"), "{err}");

    let mut missing = board.clone();
    missing.daily.centres.remove(&ProfitCentre::Commerce);
    assert!(
        missing.verify_against_ledger(&ledger).is_err(),
        "a scoreboard missing a centre must be refused"
    );

    let mut edited_hit_rate = board.clone();
    edited_hit_rate.daily.firm.hit_rate = d("1");
    assert!(
        edited_hit_rate.verify_against_ledger(&ledger).is_err(),
        "an edited hit rate must be refused"
    );

    let mut edited_drawdown = board.clone();
    edited_drawdown.rolling_thirty_day.firm.drawdown = Decimal::ZERO;
    assert!(
        edited_drawdown.verify_against_ledger(&ledger).is_err(),
        "an edited drawdown must be refused"
    );
}

#[test]
fn a_posted_scoreboard_is_computed_from_the_ledger_and_refuses_a_second_post_for_the_day() {
    let ledger = fixture_ledger();
    let mut board = ScoreboardBoard::new();
    let posted = board
        .post(&ledger, fixture_day())
        .expect("the scoreboard is computed and posted")
        .clone();
    assert_eq!(
        posted,
        DailyScoreboard::compute(&ledger, fixture_day()).expect("expected")
    );
    assert_eq!(board.posted().len(), 1);
    assert_eq!(board.posted_for(fixture_day()), Some(&posted));
    posted
        .verify_against_ledger(&ledger)
        .expect("the posted board matches the ledger");

    assert!(
        board.post(&ledger, fixture_day()).is_err(),
        "a second post for the same day is refused"
    );
    assert_eq!(board.posted().len(), 1);
}

#[test]
fn a_day_the_desk_only_thought_costs_money_and_is_not_a_day_it_traded_and_lost() {
    let today = fixture_day();
    let yesterday = today.offset(-1).expect("the day before");
    let mut ledger = Ledger::new();
    ledger
        .record_fill(
            yesterday,
            ProfitCentre::SystematicAlpha,
            "momentum-v1",
            d("100"),
            d("5"),
            d("0"),
            d("200"),
            "a winning day",
        )
        .expect("balanced fill");
    ledger
        .record_cost(
            today,
            ProfitCentre::SystematicAlpha,
            "momentum-v1",
            d("3"),
            "a cycle's compute",
        )
        .expect("balanced cost");
    let board = DailyScoreboard::compute(&ledger, today).expect("a scoreboard");
    let week = &board.rolling_seven_day.firm;
    assert_eq!(week.net_profit, d("92"), "the cost is charged");
    assert_eq!(week.hit_rate, Decimal::ONE, "one traded day, and it won");
    assert_eq!(ledger.simulated_fill_count(today), 0);
    assert!(
        ledger
            .record_cost(
                today,
                ProfitCentre::SystematicAlpha,
                "x",
                d("-1"),
                "a credit"
            )
            .is_err(),
        "a negative cost would be income nobody earned"
    );
}
