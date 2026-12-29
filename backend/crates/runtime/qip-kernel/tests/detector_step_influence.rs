//! R12-MODEL-3090: two Active detectors' weights in
//! `TournamentReview.influence` differ by the evidence step counts the
//! detectors examined, through a real `Platform::run_cycle` tape.
//!
//! The tape first resolves price_move questions correctly until
//! `detector:price_move` is promoted, then alternates large jumps until
//! `detector:structural_break` is promoted. Both appear in the final review's
//! influence for the `quiet/normal` regime with different mean step counts
//! (cost and latency factors alike) and different normalised weights.
//!
//! Mutations (each fails this test, restored by `cp` and `cmp`):
//! - `TournamentStage::observe_reasoning`: set the detector's
//!   `latency_steps: None` — both latency factors read neutral and are equal.
//! - `Tournament::influence_among`: delete `* w.latency` from the product —
//!   the reported weights no longer equal the normalised six-factor product.

#![allow(clippy::panic_in_result_fn, clippy::unwrap_used, clippy::expect_used)]

use qip_core::error::Result;
use qip_core::time::{Duration, Timestamp};
use qip_core::{Context, Decimal, ObjectId, dec};
use qip_events::EventBody;
use qip_financial::asset_class::{InstrumentType, Sector};
use qip_financial::object::FinancialObject;
use qip_financial::quality::{DataQuality, Provenance};
use qip_financial::universe::Universe;
use qip_kernel::config::PlatformConfig;
use qip_kernel::model_tournament::{TOURNAMENT_ORIGIN, TournamentReview};
use qip_kernel::platform::Platform;
use qip_learning_engine::tournament::InfluenceWeight;
use qip_market::bar::{Bar, Interval};
use qip_market_ingestion::adapter::SensedRecord;
use qip_observability::Telemetry;
use qip_risk::limits::{Limit, LimitKind, LimitSet};
use qip_streaming::envelope::StreamEnvelope;
use serde::de::DeserializeOwned;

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
                    qip_financial::costs::LiquidityProfile::listed(
                        Decimal::from_int(5_000_000),
                        3.0,
                    ),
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

fn platform() -> Result<Platform> {
    let config = PlatformConfig::default();
    let (context, _clock) = Context::deterministic(start(), config.seed);
    Platform::new(config, context, Telemetry::silent(), universe(), limits())
}

fn bar(symbol: &str, at: Timestamp, open: f64, close: f64) -> SensedRecord {
    SensedRecord::Bar(Box::new(Bar {
        object_id: object(symbol),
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
        quality: DataQuality::default(),
    }))
}

fn records<B: EventBody + DeserializeOwned>(platform: &Platform, producer: &str) -> Result<Vec<B>> {
    platform
        .event_log()
        .records()
        .iter()
        .filter(|record| {
            record.event.topic == B::TOPIC && record.event.lineage.producer == producer
        })
        .map(|record| {
            Ok(StreamEnvelope::from_frame(&record.event)?
                .decode::<B>()?
                .body)
        })
        .collect()
}

/// Every question on the tournament this cycle, with the p_up its detector
/// stated; `None` when no question is open.
fn detector_lean(platform: &Platform) -> Option<(Timestamp, Option<u32>, bool)> {
    let q = platform
        .model_tournament()
        .open_questions()
        .max_by_key(|q| q.spec().resolves_at)?
        .clone();
    let p_up = q.forecasts().iter().find_map(|(name, forecast)| {
        if name.starts_with("detector:") {
            forecast
                .probabilities_bp
                .as_ref()
                .and_then(|p| p.get("up").copied())
        } else {
            None
        }
    });
    let has_detector = q
        .forecasts()
        .keys()
        .any(|name| name.starts_with("detector:"));
    Some((q.spec().resolves_at, p_up, has_detector))
}

fn product(w: &InfluenceWeight) -> f64 {
    w.market_share * w.calibration * w.information * w.cost * w.latency * w.regime_survival
}

fn mean_steps(
    reviews: &[TournamentReview],
    forecaster: &str,
    field: fn(&qip_learning_engine::tournament::ScoredForecast) -> Option<f64>,
) -> Option<f64> {
    let values: Vec<f64> = reviews
        .iter()
        .flat_map(|review| review.resolved.iter())
        .flat_map(|resolved| resolved.scores.iter())
        .filter(|score| score.forecaster == forecaster)
        .filter_map(field)
        .collect();
    (!values.is_empty()).then(|| values.iter().sum::<f64>() / values.len() as f64)
}

#[test]
fn two_active_detectors_weights_move_with_their_evidence_step_counts_through_the_cycle()
-> Result<()> {
    let mut platform = platform()?;

    // Phase 1: a quiet tape ending in one +5% jump opens price_move questions;
    // each resolution moves 1% in the detector's lean, then 20 quiet bars let
    // the volatility window calm down before the next jump. Ten correct
    // resolutions promote detector:price_move.
    let mut history = Vec::new();
    for i in 0..119i64 {
        let px = if i % 2 == 0 { 100.3 } else { 99.7 };
        let at = start().saturating_sub(Duration::from_days(119 - i));
        history.push(bar("AAA", at, px, px));
    }
    let mut close = 105.0_f64;
    history.push(bar("AAA", start(), 100.0, close));
    platform.observe(history);
    let mut now = start();
    platform.run_cycle(now);
    for k in 0..11 {
        let Some((due, p_up, _)) = detector_lean(&platform) else {
            return Err(qip_core::error::Error::invalid(format!(
                "phase 1 iteration {k}: no open question"
            )));
        };
        let p_up = p_up.unwrap_or(5_000);
        let resolution = close * if p_up >= 5_000 { 1.01 } else { 0.99 };
        platform.observe(vec![bar("AAA", due, close, resolution)]);
        let mut at = due.saturating_add(Duration::from_days(1));
        let mut px = resolution;
        for j in 0..20i64 {
            px = resolution * if j % 2 == 0 { 1.003 } else { 0.997 };
            platform.observe(vec![bar("AAA", at, px, px)]);
            at = at.saturating_add(Duration::from_days(1));
        }
        let jump = if k % 2 == 0 { 1.05 } else { 0.95 };
        let next = px * jump;
        platform.observe(vec![bar("AAA", at, px, next)]);
        close = next;
        now = at.saturating_add(Duration::from_days(2));
        platform.run_cycle(now);
    }
    let after_phase_one = records::<TournamentReview>(&platform, TOURNAMENT_ORIGIN)?;
    assert!(
        after_phase_one
            .iter()
            .flat_map(|review| review.promotions.iter())
            .any(|promotion| promotion.forecaster == "detector:price_move" && promotion.promoted),
        "premise: the quiet-jump tape promoted detector:price_move"
    );

    // Phase 2: large alternating jumps; each question is resolved in its
    // detector's lean. The structural_break detector also reaches ten correct
    // resolutions and is promoted, so the next review weighs both Active
    // detectors in the same regime.
    let mut final_review = None;
    for k in 0..35 {
        let Some((due, p_up, has_detector)) = detector_lean(&platform) else {
            return Err(qip_core::error::Error::invalid(format!(
                "phase 2 iteration {k}: no open question"
            )));
        };
        assert!(
            has_detector,
            "every run_cycle question carries its detector"
        );
        let p_up = p_up.unwrap_or(5_000);
        let next = close * if p_up >= 5_000 { 1.2 } else { 0.8 };
        platform.observe(vec![bar("AAA", due, close, next)]);
        close = next;
        platform.run_cycle(due.saturating_add(Duration::from_days(2)));
        let reviews = records::<TournamentReview>(&platform, TOURNAMENT_ORIGIN)?;
        let last = reviews.last().expect("the cycle journaled a review");
        if last.influence.get("quiet/normal").is_some_and(|weights| {
            weights.contains_key("detector:price_move")
                && weights.contains_key("detector:structural_break")
        }) {
            final_review = Some(reviews);
            break;
        }
    }
    let reviews = final_review.ok_or_else(|| {
        qip_core::error::Error::not_found(
            "no cycle review weighed detector:price_move and detector:structural_break together",
        )
    })?;
    let last = reviews.last().expect("the final review");
    for name in ["detector:price_move", "detector:structural_break"] {
        assert!(
            reviews
                .iter()
                .flat_map(|review| review.promotions.iter())
                .any(|promotion| promotion.forecaster == name && promotion.promoted),
            "{name} was never promoted through the cycle"
        );
    }
    let influence = &last.influence["quiet/normal"];
    let price_move = &influence["detector:price_move"];
    let structural_break = &influence["detector:structural_break"];

    // The two detectors examined different mean step counts (their cost and
    // latency factors read the same steps; each score journals latency_steps
    // equal to its cost).
    let cost = |score: &qip_learning_engine::tournament::ScoredForecast| score.cost;
    let latency_steps =
        |score: &qip_learning_engine::tournament::ScoredForecast| score.latency_steps;
    let price_steps = mean_steps(&reviews, "detector:price_move", cost)
        .expect("price_move scored forecasts carry steps");
    let structural_steps = mean_steps(&reviews, "detector:structural_break", cost)
        .expect("structural_break scored forecasts carry steps");
    assert!(
        (price_steps - structural_steps).abs() > 1e-9,
        "the two Active detectors examined the same mean step count ({price_steps})"
    );
    assert!(
        (mean_steps(&reviews, "detector:price_move", latency_steps)
            .expect("price_move latency_steps")
            - price_steps)
            .abs()
            < 1e-12
            && (mean_steps(&reviews, "detector:structural_break", latency_steps)
                .expect("structural_break latency_steps")
                - structural_steps)
                .abs()
                < 1e-12,
        "a detector's latency_steps did not equal its cost step count"
    );
    assert!(
        price_move.cost < structural_break.cost,
        "the cost factors do not rank the step counts: {} against {}",
        price_move.cost,
        structural_break.cost
    );
    assert!(
        (price_move.cost - price_move.latency).abs() < 1e-12
            && (structural_break.cost - structural_break.latency).abs() < 1e-12,
        "a step-metered detector's latency factor did not equal its cost factor"
    );
    assert!(
        price_move.latency < structural_break.latency,
        "the latency factors do not follow the step counts: {} against {}",
        price_move.latency,
        structural_break.latency
    );

    // Their normalised weights differ, and every weight equals the normalised
    // six-factor product (a dropped `* w.latency` or `* w.cost` breaks this).
    let total: f64 = influence.values().map(product).sum();
    for (name, weight) in influence {
        assert!(
            (weight.weight - product(weight) / total).abs() < 1e-9,
            "{name}'s weight {} is not the normalised six-factor product {}",
            weight.weight,
            product(weight) / total
        );
    }
    assert!(
        (price_move.weight - structural_break.weight).abs() > 1e-3,
        "two Active detectors with different step counts carried the same weight: {}",
        price_move.weight
    );
    Ok(())
}
