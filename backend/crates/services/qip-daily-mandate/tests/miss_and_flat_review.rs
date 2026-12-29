//! R13-CAPITAL-11061: missed and flat-day review, streaks and independent review.
#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

mod common;

use common::d;
use qip_core::error::Error;
use qip_daily_mandate::centre::TradingDay;
use qip_daily_mandate::review::{DayReview, DayStatus, ReviewBook, ReviewTrigger, classify_day};

fn day(y: i32, m: u32, d: u32) -> TradingDay {
    TradingDay::from_civil(y, m, d).expect("valid fixture day")
}

fn review(day: TradingDay, status: DayStatus, untested: bool) -> DayReview {
    DayReview {
        day,
        status,
        root_cause: "the scheduled edge fell below fees and latency".to_string(),
        missed_opportunities: vec!["index rebalance flow was not tested in time".to_string()],
        owner: "owner-alpha".to_string(),
        next_day_experiments: vec!["test the rebalance closing auction edge".to_string()],
        untested_lawful_path: untested,
    }
}

#[test]
fn classify_day_maps_realised_profit_against_target_to_hit_missed_flat_or_loss() {
    let target = d("10");
    assert_eq!(
        classify_day(d("-1"), target).expect("loss"),
        DayStatus::Loss
    );
    assert_eq!(classify_day(d("0"), target).expect("flat"), DayStatus::Flat);
    assert_eq!(
        classify_day(d("5"), target).expect("missed"),
        DayStatus::Missed
    );
    assert_eq!(classify_day(d("10"), target).expect("hit"), DayStatus::Hit);
    assert_eq!(classify_day(d("20"), target).expect("hit"), DayStatus::Hit);
    assert!(
        classify_day(d("5"), d("-1")).is_err(),
        "a negative target cannot classify a day"
    );
}

#[test]
fn every_missed_loss_or_flat_day_requires_a_root_cause_missed_opportunities_an_owner_and_a_next_day_experiment()
 {
    let base_day = day(2026, 12, 23);
    let mut book = ReviewBook::new();

    let mut no_cause = review(base_day, DayStatus::Missed, false);
    no_cause.root_cause = "  ".to_string();
    assert!(
        book.record_day(no_cause).is_err(),
        "a miss needs a root cause"
    );

    let mut no_opportunities = review(base_day, DayStatus::Missed, false);
    no_opportunities.missed_opportunities = Vec::new();
    assert!(
        book.record_day(no_opportunities).is_err(),
        "a miss must record the missed opportunities"
    );

    let mut no_owner = review(base_day, DayStatus::Flat, false);
    no_owner.owner = " ".to_string();
    assert!(
        book.record_day(no_owner).is_err(),
        "a flat day needs an owner"
    );

    let mut no_experiment = review(base_day, DayStatus::Missed, false);
    no_experiment.next_day_experiments = vec![" ".to_string()];
    assert!(
        book.record_day(no_experiment).is_err(),
        "a miss must name a next-day experiment"
    );

    for status in [DayStatus::Missed, DayStatus::Flat, DayStatus::Loss] {
        let valid = review(base_day, status, false);
        book.record_day(valid)
            .expect("a complete review is recorded");
        assert_eq!(
            book.review_for(base_day).map(|stored| stored.status),
            Some(status)
        );
        let duplicate = review(base_day, status, false);
        assert!(
            book.record_day(duplicate).is_err(),
            "a second review for the same day is refused"
        );
        // Move the day on so each loop iteration records a fresh day.
        book = ReviewBook::new();
    }
}

#[test]
fn three_consecutive_missed_days_trigger_a_mandatory_independent_strategy_review_and_the_owner_cannot_review_it()
 {
    let mut book = ReviewBook::new();
    let first = day(2026, 12, 21);
    let second = day(2026, 12, 22);
    let third = day(2026, 12, 23);

    assert_eq!(
        book.record_day(review(first, DayStatus::Missed, false))
            .expect("first miss recorded"),
        None,
        "one miss does not trigger a review"
    );
    assert_eq!(
        book.record_day(review(second, DayStatus::Loss, false))
            .expect("loss counts against the same rule"),
        None,
        "two days do not trigger a review"
    );
    let opened = book
        .record_day(review(third, DayStatus::Missed, false))
        .expect("third day recorded")
        .expect("three consecutive missed days trigger a mandatory review");
    assert_eq!(opened.triggered_on, third);
    assert_eq!(opened.trigger, ReviewTrigger::ThreeConsecutiveMissedDays);
    assert!(opened.reviewer.is_none());
    assert_eq!(book.mandatory_reviews().len(), 1);

    let same = book
        .assign_reviewer(third, "owner-alpha", "owner-alpha")
        .expect_err("the owner cannot be the independent reviewer");
    assert!(matches!(same, Error::Denied(_)), "{same:?}");
    assert!(same.to_string().contains("independent"), "{same}");
    assert!(
        book.assign_reviewer(third, " ", "owner-alpha").is_err(),
        "an empty reviewer is refused"
    );
    assert!(
        book.assign_reviewer(first, "reviewer-b", "owner-alpha")
            .is_err(),
        "a day that triggered no review cannot take a reviewer"
    );

    let assigned = book
        .assign_reviewer(third, "reviewer-b", "owner-alpha")
        .expect("an independent reviewer is recorded");
    let reviewer = assigned.reviewer.as_ref().expect("reviewer stored");
    assert_eq!(reviewer.name, "reviewer-b");
    assert_eq!(reviewer.owner, "owner-alpha");
    assert!(
        book.assign_reviewer(third, "reviewer-c", "owner-alpha")
            .is_err(),
        "the review already has its reviewer"
    );

    // A four-day streak does not open a second review for the same record.
    let mut short = ReviewBook::new();
    assert!(
        short
            .record_day(review(first, DayStatus::Hit, false))
            .expect("hit recorded")
            .is_none()
    );
    assert!(
        short
            .record_day(review(second, DayStatus::Missed, false))
            .expect("miss recorded")
            .is_none()
    );
    assert_eq!(
        short
            .record_day(review(third, DayStatus::Missed, false))
            .expect("second miss recorded"),
        None,
        "two missed days do not trigger the three-day streak"
    );
}

#[test]
fn two_consecutive_flat_days_with_an_untested_lawful_path_trigger_the_review_and_flat_days_without_it_do_not()
 {
    let first = day(2026, 12, 22);
    let second = day(2026, 12, 23);
    let mut book = ReviewBook::new();
    assert_eq!(
        book.record_day(review(first, DayStatus::Flat, true))
            .expect("first flat day recorded"),
        None
    );
    let opened = book
        .record_day(review(second, DayStatus::Flat, true))
        .expect("second flat day recorded")
        .expect("two flat days with an untested lawful path trigger a review");
    assert_eq!(
        opened.trigger,
        ReviewTrigger::TwoConsecutiveFlatDaysWithUntestedPath
    );
    assert_eq!(opened.triggered_on, second);

    let mut without_path = ReviewBook::new();
    assert_eq!(
        without_path
            .record_day(review(first, DayStatus::Flat, true))
            .expect("first flat day recorded"),
        None
    );
    assert_eq!(
        without_path
            .record_day(review(second, DayStatus::Flat, false))
            .expect("second flat day with no untested lawful path recorded"),
        None,
        "flat days without an untested lawful path do not trigger the review"
    );
    assert!(without_path.mandatory_reviews().is_empty());

    // A hit between two flat days breaks the consecutive streak.
    let third = day(2026, 12, 24);
    let mut broken = ReviewBook::new();
    assert!(
        broken
            .record_day(review(first, DayStatus::Flat, true))
            .expect("flat recorded")
            .is_none()
    );
    assert!(
        broken
            .record_day(review(second, DayStatus::Hit, false))
            .expect("hit recorded")
            .is_none()
    );
    assert_eq!(
        broken
            .record_day(review(third, DayStatus::Flat, true))
            .expect("flat recorded"),
        None,
        "the streak is broken by the hit day"
    );
}
