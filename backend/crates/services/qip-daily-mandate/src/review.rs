//! Missed days, flat days, streaks and the mandatory independent review.
//!
//! Every missed daily target or flat day records its root cause, missed
//! opportunities, an owner and at least one next-day experiment. Three
//! consecutive missed days, or two consecutive flat days with an untested
//! lawful path, trigger a mandatory strategy review by a reviewer who is not
//! the owner. Loss days count against the same rule.

use crate::centre::TradingDay;
use qip_core::Decimal;
use qip_core::error::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The result classification of one UTC day against its recorded target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DayStatus {
    /// Realised net profit met or exceeded the daily target.
    Hit,
    /// Realised net profit was positive but below the daily target.
    Missed,
    /// Realised net profit was zero.
    Flat,
    /// Realised net profit was negative.
    Loss,
}

/// Classify a day from its realised ledger profit and recorded daily target.
pub fn classify_day(realised: Decimal, daily_target: Decimal) -> Result<DayStatus> {
    if daily_target.is_negative() {
        return Err(Error::invalid(
            "a daily target cannot be negative; refusing to classify the day against it",
        ));
    }
    if realised.is_negative() {
        return Ok(DayStatus::Loss);
    }
    if realised.is_zero() {
        return Ok(DayStatus::Flat);
    }
    if realised < daily_target {
        return Ok(DayStatus::Missed);
    }
    Ok(DayStatus::Hit)
}

/// The recorded review of one day.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DayReview {
    pub day: TradingDay,
    pub status: DayStatus,
    pub root_cause: String,
    pub missed_opportunities: Vec<String>,
    pub owner: String,
    pub next_day_experiments: Vec<String>,
    /// True when the day was flat and a lawful path was left untested.
    pub untested_lawful_path: bool,
}

impl DayReview {
    /// Validate the record. Every missed day, loss day or flat day must name
    /// a root cause, missed opportunities, an owner and a next-day experiment.
    pub fn validate(&self) -> Result<()> {
        if self.status == DayStatus::Hit {
            return Ok(());
        }
        if self.root_cause.trim().is_empty() {
            return Err(Error::invalid(format!(
                "{} day {} records no root cause; a miss without a cause repeats tomorrow",
                status_label(self.status),
                self.day.to_date_string()
            )));
        }
        if self.missed_opportunities.is_empty()
            || self
                .missed_opportunities
                .iter()
                .any(|item| item.trim().is_empty())
        {
            return Err(Error::invalid(format!(
                "{} day {} records no missed opportunities; the missed edges must be named",
                status_label(self.status),
                self.day.to_date_string()
            )));
        }
        if self.owner.trim().is_empty() {
            return Err(Error::invalid(format!(
                "{} day {} records no owner; every miss has someone to answer for it",
                status_label(self.status),
                self.day.to_date_string()
            )));
        }
        if self.next_day_experiments.is_empty()
            || self
                .next_day_experiments
                .iter()
                .any(|item| item.trim().is_empty())
        {
            return Err(Error::invalid(format!(
                "{} day {} names no next-day experiment; a miss without a next experiment is \
                 paid for twice",
                status_label(self.status),
                self.day.to_date_string()
            )));
        }
        Ok(())
    }
}

fn status_label(status: DayStatus) -> &'static str {
    match status {
        DayStatus::Hit => "hit",
        DayStatus::Missed => "missed",
        DayStatus::Flat => "flat",
        DayStatus::Loss => "loss",
    }
}

/// Why a mandatory strategy review was triggered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReviewTrigger {
    ThreeConsecutiveMissedDays,
    TwoConsecutiveFlatDaysWithUntestedPath,
}

/// The independent reviewer assigned to a mandatory review.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndependentReviewer {
    pub name: String,
    pub owner: String,
}

/// A mandatory strategy review opened by a streak.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MandatoryReview {
    pub triggered_on: TradingDay,
    pub trigger: ReviewTrigger,
    pub reviewer: Option<IndependentReviewer>,
}

/// The review book for all recorded days.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewBook {
    reviews: BTreeMap<TradingDay, DayReview>,
    mandatory: Vec<MandatoryReview>,
}

impl ReviewBook {
    pub fn new() -> Self {
        Self::default()
    }

    /// Record one day's review. Returns the mandatory review opened by this
    /// record, if the day completed a streak.
    pub fn record_day(&mut self, review: DayReview) -> Result<Option<MandatoryReview>> {
        review.validate()?;
        if self.reviews.contains_key(&review.day) {
            return Err(Error::invalid(format!(
                "a review for {} is already recorded",
                review.day.to_date_string()
            )));
        }
        self.reviews.insert(review.day, review.clone());
        let missed = self.trailing_missed(review.day);
        let flat = self.trailing_flat_with_untested(review.day);
        let trigger = if missed >= 3 {
            Some(ReviewTrigger::ThreeConsecutiveMissedDays)
        } else if flat >= 2 {
            Some(ReviewTrigger::TwoConsecutiveFlatDaysWithUntestedPath)
        } else {
            None
        };
        let Some(trigger) = trigger else {
            return Ok(None);
        };
        if self
            .mandatory
            .iter()
            .any(|open| open.triggered_on == review.day)
        {
            return Ok(None);
        }
        let opened = MandatoryReview {
            triggered_on: review.day,
            trigger,
            reviewer: None,
        };
        self.mandatory.push(opened.clone());
        Ok(Some(opened))
    }

    fn trailing_missed(&self, day: TradingDay) -> u32 {
        let mut count = 0;
        let mut cursor = day;
        loop {
            match self.reviews.get(&cursor) {
                Some(review) if matches!(review.status, DayStatus::Missed | DayStatus::Loss) => {
                    count += 1;
                }
                _ => break,
            }
            if count >= 3 {
                break;
            }
            let Ok(previous) = cursor.previous() else {
                break;
            };
            cursor = previous;
        }
        count
    }

    fn trailing_flat_with_untested(&self, day: TradingDay) -> u32 {
        let mut count = 0;
        let mut cursor = day;
        loop {
            match self.reviews.get(&cursor) {
                Some(review) if review.status == DayStatus::Flat && review.untested_lawful_path => {
                    count += 1;
                }
                _ => break,
            }
            if count >= 2 {
                break;
            }
            let Ok(previous) = cursor.previous() else {
                break;
            };
            cursor = previous;
        }
        count
    }

    /// The review recorded for a day.
    pub fn review_for(&self, day: TradingDay) -> Option<&DayReview> {
        self.reviews.get(&day)
    }

    /// Every mandatory strategy review opened so far.
    pub fn mandatory_reviews(&self) -> &[MandatoryReview] {
        &self.mandatory
    }

    /// Assign an independent reviewer to the mandatory review opened on a
    /// day. Refuses an empty reviewer and a reviewer who is the owner.
    pub fn assign_reviewer(
        &mut self,
        triggered_on: TradingDay,
        reviewer: &str,
        owner: &str,
    ) -> Result<&MandatoryReview> {
        let reviewer = reviewer.trim();
        let owner = owner.trim();
        if reviewer.is_empty() {
            return Err(Error::invalid(
                "a mandatory strategy review must name its independent reviewer",
            ));
        }
        if owner.is_empty() {
            return Err(Error::invalid(
                "a mandatory strategy review must name the owner it reviews",
            ));
        }
        if reviewer.eq_ignore_ascii_case(owner) {
            return Err(Error::denied(format!(
                "reviewer {reviewer} is the owner of the missed streak; the mandatory strategy \
                 review must be independent"
            )));
        }
        let Some(review) = self
            .mandatory
            .iter_mut()
            .find(|review| review.triggered_on == triggered_on)
        else {
            return Err(Error::not_found(format!(
                "no mandatory strategy review was triggered on {}",
                triggered_on.to_date_string()
            )));
        };
        if review.reviewer.is_some() {
            return Err(Error::invalid(format!(
                "the mandatory strategy review for {} already has a reviewer",
                triggered_on.to_date_string()
            )));
        }
        review.reviewer = Some(IndependentReviewer {
            name: reviewer.to_string(),
            owner: owner.to_string(),
        });
        self.mandatory
            .iter()
            .find(|review| review.triggered_on == triggered_on)
            .ok_or_else(|| Error::not_found("mandatory review disappeared after assignment"))
    }
}
