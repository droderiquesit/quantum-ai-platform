//! LEARN's keyed attribution, the Model Tournament and the verifier society,
//! driven through the platform the binaries run (R12-MODEL-6003, -6021,
//! -7198, -7201; R12-REASON-3108).
//!
//! Each test drives `Platform::run_cycle`, `Platform::submit_order` or
//! `Platform::promote_model` — the calls `qip-api`, `qip-deepbrain` and the
//! CLI make — and asserts what the platform and its log hold afterwards, so
//! deleting a call site fails a test rather than leaving a library nobody
//! calls.

// The workspace denies `panic_in_result_fn` for production code, where an
// assertion that aborts a `Result`-returning function is a bug. In a test the
// assertion is the deliverable, and `?` is what keeps the setup readable.
#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_ai::registry::{ModelRegistry, ModelStage};
use qip_core::error::{Error, Result};
use qip_core::time::{Duration, Timestamp};
use qip_core::{Context, Decimal, ObjectId, dec};
use qip_events::{EventBody, Topic};
use qip_execution_engine::order::Side;
use qip_financial::asset_class::{InstrumentType, Sector};
use qip_financial::object::FinancialObject;
use qip_financial::quality::{DataQuality, Provenance};
use qip_financial::universe::Universe;
use qip_kernel::attribution::{ATTRIBUTION_ORIGIN, AttributionRecorded};
use qip_kernel::central::models::register_fit;
use qip_kernel::config::PlatformConfig;
use qip_kernel::model_tournament::{
    ModelVerified, TOURNAMENT_ORIGIN, TournamentReview, VERIFIER_ORIGIN,
};
use qip_kernel::platform::Platform;
use qip_learning_engine::keyed_attribution::{Dimension, UNATTRIBUTED};
use qip_learning_engine::verifier::{CriticKind, SocietyVerdict};
use qip_market::bar::{Bar, Interval};
use qip_market_ingestion::adapter::SensedRecord;
use qip_observability::Telemetry;
use qip_risk::limits::{Limit, LimitKind, LimitSet};
use qip_streaming::envelope::StreamEnvelope;
use qip_training::dataset::TrainingDataset;
use qip_training::job::TrainingSpec;
use qip_training::local::{LocalTrainer, ModelFamily, SkillPolicy, TrainedTeacher};
use qip_training::serve::InTreeProvider;
use serde::de::DeserializeOwned;
use std::collections::BTreeSet;

/// R12-MODEL-4021: a promotion that names a distilled student to the cells
/// is refused unless its clearance names that student, and a clearance names
/// one only after the adversarial suite ran on the student's own outputs.
/// These tests are about what follows such a promotion, so they run the
/// promotion tests with the student on a window the teacher scores, through
/// the provider the platform serves by, and assert the student held.
fn clear_student(
    registry: &mut qip_ai::registry::ModelRegistry,
    artifact: &qip_ai::serving::ModelArtifact,
    student: &qip_strategy::model::DistilledModel,
    now: qip_core::Timestamp,
) -> qip_core::error::Result<()> {
    use qip_ai::serving::ModelProvider as _;
    let features = registry
        .get(&artifact.reference)
        .ok_or_else(|| qip_core::error::Error::not_found("the card to clear"))?
        .features
        .clone();
    let served = qip_training::serve::InTreeProvider.serve(artifact)?;
    let (mut rows, mut targets, mut times) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..64_usize {
        let row: Vec<f64> = (0..features.len())
            .map(|j| ((i * (j + 3)) as f64 * 0.37).sin())
            .collect();
        targets.push(served.score(&row)?);
        rows.push(row);
        times.push(now.saturating_add(qip_core::Duration::from_mins(i as i64)));
    }
    let recorded = qip_training::dataset::TrainingDataset::new(
        "student-window",
        features,
        rows,
        targets,
        times,
    )?;
    let tests = qip_kernel::central::models::run_promotion_tests_with_student(
        &qip_training::serve::InTreeProvider,
        registry,
        artifact,
        &recorded,
        Some(student),
        now,
    )?;
    assert_eq!(
        tests.gap(&artifact.digest),
        None,
        "premise: the teacher passed its promotion tests on the student's window"
    );
    assert!(
        tests
            .results
            .get(qip_ai::registry::DISTILLED_ADVERSARIAL_TEST)
            .is_some_and(|test| test.passed),
        "premise: the student held under attack: {:?}",
        tests
            .results
            .get(qip_ai::registry::DISTILLED_ADVERSARIAL_TEST)
    );
    Ok(())
}

// --- fixtures ---------------------------------------------------------------

fn start() -> Timestamp {
    Timestamp::from_secs(1_760_000_000)
}

/// ADR 0392: run the four promotion tests on `teacher`'s artifact over a
/// recorded window of the two features every fixture here is fitted on —
/// sixty later rows of the same process — and assert the premise that it
/// passed them, so a refusal further on is about the promotion.
fn tested(
    registry: &mut qip_ai::registry::ModelRegistry,
    teacher: &qip_training::local::TrainedTeacher,
) -> qip_core::error::Result<()> {
    use qip_training::serve::InTreeProvider;
    let mut rows = Vec::new();
    let mut targets = Vec::new();
    let mut times = Vec::new();
    for i in 200..260usize {
        let a = (i as f64 * 0.37).sin();
        let b = (i as f64 * 0.11).cos();
        let residual = ((i * 7919) % 13) as f64 / 13.0 * 0.02 - 0.01;
        rows.push(vec![a, b]);
        targets.push(0.5 * a - 0.25 * b + 0.1 + residual);
        times.push(start().saturating_add(qip_core::Duration::from_mins(i as i64)));
    }
    let recorded = qip_training::dataset::TrainingDataset::new(
        format!("{}-recorded", teacher.name()),
        teacher.feature_names().to_vec(),
        rows,
        targets,
        times,
    )?;
    let artifact = InTreeProvider::pack(teacher)?;
    let tests = qip_kernel::central::models::run_promotion_tests(
        &InTreeProvider,
        registry,
        &artifact,
        &recorded,
        start(),
    )?;
    assert_eq!(
        tests.gap(&artifact.digest),
        None,
        "premise: the fit passed its four promotion tests"
    );
    // ADR 0436 (R12-MODEL-4022): a training-pipeline candidate is promoted
    // only out of a completed simulation or paper trial, dated before every
    // promotion these tests make, so a refusal further on is not about it.
    if registry
        .get(&artifact.reference)
        .is_some_and(|card| card.trial.is_none())
    {
        for round in 1..=i64::from(qip_ai::registry::MIN_TRIAL_ROUNDS) {
            registry.record_trial_round(
                &artifact.reference,
                qip_ai::registry::TrialVenue::Paper,
                "staged by the test",
                start().saturating_sub(qip_core::Duration::from_secs(
                    i64::from(qip_ai::registry::MIN_TRIAL_ROUNDS) + 1 - round,
                )),
            )?;
        }
    }
    Ok(())
}

fn object(symbol: &str) -> ObjectId {
    ObjectId::from_string(format!("obj-{symbol}"))
}

/// A liquid listed name on five million units a day, quoted at three basis
/// points — stated, because nothing states it for a fixture any more.
fn fixture_liquidity() -> qip_financial::costs::LiquidityProfile {
    qip_financial::costs::LiquidityProfile::listed(Decimal::from_int(5_000_000), 3.0)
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

/// The kernel's founding shape: noise with a jump two thirds of the way in,
/// so the detectors find something and REASON forms a hypothesis.
fn bars(symbol: &str, count: usize) -> Vec<SensedRecord> {
    let mut price = 100.0_f64;
    (0..count)
        .map(|i| {
            let noise = ((i as f64 * 0.754_877_666_2) % 1.0 - 0.5) * 0.008;
            let jump = if i == count * 2 / 3 { 0.09 } else { 0.0 };
            let open = price;
            price *= 1.0 + noise + jump;
            let at = start().saturating_sub(Duration::from_days((count - i) as i64));
            bar(symbol, at, open, price)
        })
        .collect()
}

/// A near-silent tape at 100, so the fill's own price is predictable.
fn quiet_bars(symbol: &str, count: usize) -> Vec<SensedRecord> {
    (0..count)
        .map(|i| {
            let price = if i % 2 == 0 { 100.3 } else { 99.7 };
            let at = start().saturating_sub(Duration::from_days((count - i) as i64));
            bar(symbol, at, price, price)
        })
        .collect()
}

/// A flat tape at `level`, every day after `from`.
fn flat_bars_after(symbol: &str, from: Timestamp, days: i64, level: f64) -> Vec<SensedRecord> {
    (1..=days)
        .map(|day| {
            bar(
                symbol,
                from.saturating_add(Duration::from_days(day)),
                level,
                level,
            )
        })
        .collect()
}

/// Every record on `topic` written by `producer`, decoded.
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

// --- W2.6: attribution with real P&L, keyed seven ways ----------------------

/// R12-MODEL-6003's audit finding was that attribution charged commissions
/// and nothing else: every position opened and closed at its own fill price.
/// This buys at the simulated venue, moves the tape to 110, and asserts the
/// fill is credited its marked move — and that it carries all seven keys,
/// stamped at acceptance.
///
/// Mutations that must fail it: restoring `closing_price = fill.price` in
/// `crate::attribution::periods` (the total becomes `-commission`); deleting
/// the `note_release` call in `Platform::submit_order` (the position is
/// unstamped and every key reads `unattributed`); dropping a dimension from
/// `AttributionKeys::values` (the seven-key loop fails).
#[test]
fn a_filled_order_is_attributed_its_marked_pnl_under_all_seven_keys() -> Result<()> {
    let mut platform = platform()?;
    platform.observe(quiet_bars("AAA", 30));
    let order = platform.order_from(
        object("AAA"),
        Side::Buy,
        dec!("1000"),
        dec!("100"),
        "prop-attributed",
        vec!["hyp-attributed".to_string()],
        start(),
    );
    let order_id = order.order_id.clone();
    platform.submit_order(order, start())?;
    let fill = platform
        .orders()
        .fills()
        .into_iter()
        .find(|fill| fill.order_id == order_id)
        .cloned()
        .ok_or_else(|| Error::not_found("premise: the accepted order did not fill"))?;

    platform.observe(flat_bars_after("AAA", start(), 3, 110.0));
    platform.run_cycle(start().saturating_add(Duration::from_days(5)));

    let pass = platform
        .last_attribution()
        .ok_or_else(|| Error::not_found("LEARN attributed nothing"))?;
    let position = pass
        .attribution
        .positions
        .iter()
        .find(|p| p.object_id == order_id.as_str())
        .ok_or_else(|| Error::not_found("the fill is missing from the attribution"))?;
    let expected = fill.quantity * (dec!("110") - fill.price) - fill.costs;
    assert_ne!(
        position.total, -fill.costs,
        "the attribution is commission-only again"
    );
    assert_eq!(position.total, expected, "the fill was not marked to 110");

    let keyed = pass
        .keyed
        .positions
        .iter()
        .find(|p| p.object_id == order_id.as_str())
        .ok_or_else(|| Error::not_found("the fill is missing from the keyed attribution"))?;
    assert!(
        keyed.stamped,
        "the accepted order was not stamped at release"
    );
    for dimension in Dimension::ALL {
        assert!(
            !keyed.keys.values(dimension).is_empty(),
            "{} carries no key",
            dimension.as_str()
        );
    }
    assert_eq!(
        keyed.keys.values(Dimension::Strategy),
        vec!["desk:platform"]
    );
    assert_eq!(keyed.keys.values(Dimension::Belief), vec!["hyp-attributed"]);
    assert_eq!(keyed.keys.values(Dimension::RiskRule), vec!["kernel-test"]);
    let path = keyed.keys.values(Dimension::ExecutionPath);
    assert!(
        path.len() == 1 && path[0].starts_with("desk/") && path[0].ends_with("/simulated/market"),
        "execution path {path:?}"
    );
    assert!(
        keyed.keys.values(Dimension::CapitalPolicy)[0].starts_with("survival(hedge="),
        "capital policy {:?}",
        keyed.keys.values(Dimension::CapitalPolicy)
    );
    // A hypothesis REASON never formed has no remembered forecasters: the
    // model and source keys say so rather than dropping the position.
    assert_eq!(keyed.keys.values(Dimension::Model), vec![UNATTRIBUTED]);

    let journaled = records::<AttributionRecorded>(&platform, ATTRIBUTION_ORIGIN)?;
    let last = journaled
        .last()
        .ok_or_else(|| Error::not_found("the keyed attribution was not journaled"))?;
    assert_eq!(
        last.by_dimension.len(),
        7,
        "a dimension is missing from the record"
    );
    assert_eq!(last.total_pnl, pass.attribution.total_pnl);
    Ok(())
}

/// A cycle forms a hypothesis, an order citing it fills, and LEARN attributes
/// it once the instrument has been marked up. Returns the platform, the order
/// id and the hypothesis id the order cites.
fn a_filled_order_citing_a_formed_hypothesis() -> Result<(Platform, String, String)> {
    let mut platform = platform()?;
    platform.observe(bars("AAA", 120));
    let first = platform.run_cycle(start());
    let question = platform
        .model_tournament()
        .open_questions()
        .next()
        .cloned()
        .ok_or_else(|| Error::not_found(format!("no hypothesis formed:\n{}", first.summarise())))?;
    let hypothesis = question
        .spec()
        .id
        .strip_prefix("q-")
        .ok_or_else(|| Error::not_found("premise: the question id no longer names its hypothesis"))?
        .to_string();

    let order = platform.order_from(
        object("AAA"),
        Side::Buy,
        dec!("10"),
        dec!("100"),
        "prop-formed",
        vec![hypothesis.clone()],
        start(),
    );
    let order_id = order.order_id.clone();
    platform.submit_order(order, start())?;
    assert!(
        platform
            .orders()
            .fills()
            .into_iter()
            .any(|fill| fill.order_id == order_id),
        "premise: the accepted order did not fill"
    );
    platform.observe(flat_bars_after("AAA", start(), 3, 110.0));
    platform.run_cycle(start().saturating_add(Duration::from_days(5)));
    Ok((platform, order_id.to_string(), hypothesis))
}

/// R12-MODEL-6003: the model and evidence-source keys populate from a
/// hypothesis REASON actually formed. The seven-key test above uses an order
/// citing a hypothesis no cycle formed and so proves only that these two keys
/// degrade to `unattributed`; a lineage that was never written would pass it.
/// Here a cycle forms the hypothesis, an order citing it fills, and the
/// attribution must name the detector that raised it and the origin of the
/// evidence it stood on. Mutations that must fail it: deleting the
/// `note_hypothesis` call in `observe_hypothesis` (both keys read
/// `unattributed`); emptying `forecasters` in `note_hypothesis` (no
/// `detector:` model key).
#[test]
fn an_order_citing_a_hypothesis_a_cycle_formed_is_attributed_its_model_and_evidence_source()
-> Result<()> {
    let (platform, order_id, hypothesis) = a_filled_order_citing_a_formed_hypothesis()?;

    let pass = platform
        .last_attribution()
        .ok_or_else(|| Error::not_found("LEARN attributed nothing"))?;
    let keyed = pass
        .keyed
        .positions
        .iter()
        .find(|p| p.object_id == order_id.as_str())
        .ok_or_else(|| Error::not_found("the fill is missing from the keyed attribution"))?;
    assert!(
        keyed.stamped,
        "the accepted order was not stamped at release"
    );
    assert_eq!(
        keyed.keys.values(Dimension::Belief),
        vec![hypothesis.as_str()]
    );
    let models = keyed.keys.values(Dimension::Model);
    assert!(
        !models.is_empty() && models.iter().all(|m| *m != UNATTRIBUTED),
        "model keys {models:?}"
    );
    assert!(
        models.iter().any(|m| m.starts_with("detector:")),
        "the detector that raised the hypothesis is not credited: {models:?}"
    );
    let sources = keyed.keys.values(Dimension::EvidenceSource);
    assert!(
        !sources.is_empty() && sources.iter().all(|s| *s != UNATTRIBUTED),
        "evidence-source keys {sources:?}"
    );
    Ok(())
}

/// R12-MODEL-6021: the P&L attributed to each forecaster, shown in a cycle,
/// is the position's marked P&L split over the forecasters that informed it,
/// and the forecasters' figures sum to the positions they informed. The fill
/// is marked up from about 100 to 110 so the position's P&L is positive and a
/// forecaster credited nothing is visible. Mutations: have `by_forecaster`
/// read `Dimension::Belief` (the keys are the hypothesis id, not forecasters);
/// drop the `note_hypothesis` call in `observe_hypothesis` (the one key is
/// `unattributed`, not the detector).
#[test]
fn each_forecaster_a_cycle_credited_is_attributed_a_share_of_the_marked_pnl_that_sums_to_the_position()
-> Result<()> {
    let (platform, order_id, _hypothesis) = a_filled_order_citing_a_formed_hypothesis()?;
    let pass = platform
        .last_attribution()
        .ok_or_else(|| Error::not_found("LEARN attributed nothing"))?;
    let position = pass
        .attribution
        .positions
        .iter()
        .find(|p| p.object_id == order_id.as_str())
        .ok_or_else(|| Error::not_found("the fill is missing from the attribution"))?;
    assert!(
        position.total.is_positive(),
        "premise: the marked-up position made money, so a zero share is visible"
    );

    let credited = qip_kernel::attribution::by_forecaster(pass)?;
    assert!(
        credited.keys().any(|k| k.starts_with("detector:")),
        "the detector that raised the hypothesis is not among the credited: {credited:?}"
    );
    assert!(
        !credited.contains_key(UNATTRIBUTED),
        "premise: every forecaster resolves: {credited:?}"
    );
    assert!(
        credited.values().all(|share| share.is_positive()),
        "a forecaster that informed a winning position was credited nothing: {credited:?}"
    );
    let sum = credited
        .values()
        .fold(Decimal::ZERO, |sum, share| sum + *share);
    let drift = (sum - position.total).abs();
    assert!(
        drift <= dec!("0.000001"),
        "the forecasters' shares sum to {sum}, the position made {}",
        position.total
    );
    Ok(())
}

/// R12-MODEL-6021: the capital each forecaster's forecasts informed is
/// attributed beside its P&L share. Each order's deployed notional is split
/// across the same forecasters, in the same equal shares, the shares sum to
/// the notional the pass deployed, and the attribution record LEARN journals
/// carries the split. Mutations: key the split by `Dimension::Belief` in
/// `capital_by_forecaster` — the keys are hypothesis ids, not the credited
/// forecasters, and the key-set assertion fails; sum the quantity alone
/// into `AttributionPass::deployed` — the notional assertion fails.
#[test]
fn each_forecaster_is_attributed_the_capital_its_orders_deployed_and_the_shares_sum_to_the_book_notional()
-> Result<()> {
    let (platform, order_id, _hypothesis) = a_filled_order_citing_a_formed_hypothesis()?;
    let pass = platform
        .last_attribution()
        .ok_or_else(|| Error::not_found("LEARN attributed nothing"))?;
    let deployed = pass
        .deployed
        .get(&order_id)
        .copied()
        .ok_or_else(|| Error::not_found("the order deployed nothing"))?;
    assert!(
        deployed.is_positive(),
        "premise: the order deployed capital"
    );
    // Against an independent account of the same fills: the outcome
    // capture's record of what filled, which the attribution never reads.
    // Mutation: sum the quantity alone into `deployed` — the figure is
    // still positive and still splits and sums against itself, and only
    // this equality catches it.
    let traded: Decimal = platform
        .outcomes()
        .entries()
        .iter()
        .filter_map(|entry| match &entry.decision.action {
            qip_twin::capture::Action::Filled {
                order_id: filled,
                quantity,
                price,
                ..
            } if filled.as_str() == order_id => Some((*quantity * *price).abs()),
            _ => None,
        })
        .sum();
    assert_eq!(
        deployed, traded,
        "the order's deployed notional is not its fills' quantity times price"
    );

    let credited = qip_kernel::attribution::by_forecaster(pass)?;
    let capital = qip_kernel::attribution::capital_by_forecaster(pass)?;
    assert_eq!(
        capital.keys().collect::<Vec<_>>(),
        credited.keys().collect::<Vec<_>>(),
        "the capital is not attributed to the forecasters the P&L was: {capital:?}"
    );
    assert!(
        capital.values().all(|share| share.is_positive()),
        "a forecaster that informed an order was attributed no capital: {capital:?}"
    );
    let total: Decimal = pass.deployed.values().copied().sum();
    let sum = capital
        .values()
        .fold(Decimal::ZERO, |sum, share| sum + *share);
    assert_eq!(
        sum, total,
        "the capital shares do not sum to the notional deployed"
    );

    let journaled = platform
        .event_log()
        .records()
        .iter()
        .filter_map(|record| {
            qip_streaming::envelope::StreamEnvelope::from_frame(&record.event)
                .ok()?
                .decode::<qip_kernel::attribution::AttributionRecorded>()
                .ok()
        })
        .next_back()
        .ok_or_else(|| Error::not_found("no attribution record on the log"))?;
    assert_eq!(
        journaled.body.capital_by_forecaster, capital,
        "the journaled record does not carry the capital split"
    );
    Ok(())
}

// --- W3.3: the tournament through the cycle --------------------------------

/// R12-MODEL-7198 from a composition root's call: a cycle that forms a
/// hypothesis opens a question the detector and every informative analyst
/// answer independently, and a later cycle past the horizon resolves it and
/// scores every forecast. Mutation: deleting the `observe_hypothesis` call in
/// REASON opens no question; deleting the `tournament.learn` call in LEARN
/// leaves it open and journals no resolution.
#[test]
fn a_hypothesis_opens_a_question_many_forecasters_answer_and_a_later_cycle_scores_each()
-> Result<()> {
    let mut platform = platform()?;
    platform.observe(bars("AAA", 120));
    let first = platform.run_cycle(start());
    let question = platform
        .model_tournament()
        .open_questions()
        .next()
        .cloned()
        .ok_or_else(|| Error::not_found(format!("no question opened:\n{}", first.summarise())))?;
    let forecasters: Vec<String> = question.forecasts().keys().cloned().collect();
    assert!(
        forecasters.iter().any(|f| f.starts_with("detector:")),
        "the detector did not forecast: {forecasters:?}"
    );
    assert!(
        forecasters.len() >= 2,
        "one forecaster is not a tournament: {forecasters:?}"
    );
    let id = question.spec().id.clone();
    let resolves_at = question.spec().resolves_at;

    // A bar that closes past the horizon, ten percent above anything seen.
    platform.observe(vec![bar("AAA", resolves_at, 150.0, 165.0)]);
    platform.run_cycle(resolves_at.saturating_add(Duration::from_days(2)));

    assert!(
        platform.model_tournament().question(&id).is_none(),
        "the question is still open past its horizon"
    );
    let reviews = records::<TournamentReview>(&platform, TOURNAMENT_ORIGIN)?;
    let resolved = reviews
        .iter()
        .flat_map(|review| review.resolved.iter())
        .find(|resolved| resolved.question == id)
        .ok_or_else(|| Error::not_found("the resolution was not journaled"))?;
    assert_eq!(resolved.outcome, "up");
    assert_eq!(
        resolved.scores.len(),
        forecasters.len(),
        "a forecast went unscored"
    );
    for forecaster in &forecasters {
        assert!(
            !platform
                .model_tournament()
                .scorecards(forecaster)
                .is_empty(),
            "{forecaster} has no scorecard"
        );
    }
    Ok(())
}

/// R12-MODEL-3090 (ADR 0149 decision 13): the journaled score never records
/// the detector as a free, instant entrant. Its cost is the counted work it
/// did, the evidence items it examined, on the step meter rather than as
/// money; it has no wall-clock latency, because the hypothesis is formed at
/// the pass instant, and since owner decision 29 of 2026-10-31 (read by
/// decision 11 of 2026-11-29) its latency is that same step count, which
/// replays. Until 2026-11-07 the detector's cost was unmetered too, and this
/// test asserted `None`; it now asserts the step count, which is the meter
/// the same decision names. Until 2026-11-29 this test was named for an
/// unmetered latency. Mutations: stamping the detector entrant
/// `cost: Some(0.0)`, or metering it `CostMeter::Spend`, or setting its
/// `latency_steps: None`, in `TournamentStage::observe_reasoning` fails the
/// assertions below.
#[test]
fn the_detectors_journaled_score_records_its_work_and_its_latency_in_steps() -> Result<()> {
    let mut platform = platform()?;
    platform.observe(bars("AAA", 120));
    platform.run_cycle(start());
    let question = platform
        .model_tournament()
        .open_questions()
        .next()
        .cloned()
        .ok_or_else(|| Error::not_found("no question opened"))?;
    let id = question.spec().id.clone();
    let resolves_at = question.spec().resolves_at;
    platform.observe(vec![bar("AAA", resolves_at, 150.0, 165.0)]);
    platform.run_cycle(resolves_at.saturating_add(Duration::from_days(2)));

    let reviews = records::<TournamentReview>(&platform, TOURNAMENT_ORIGIN)?;
    let resolved = reviews
        .iter()
        .flat_map(|review| review.resolved.iter())
        .find(|resolved| resolved.question == id)
        .ok_or_else(|| Error::not_found("the resolution was not journaled"))?;
    let detector = resolved
        .scores
        .iter()
        .find(|score| score.forecaster.starts_with("detector:"))
        .ok_or_else(|| Error::not_found("the detector's score was not journaled"))?;
    assert!(
        detector.cost.is_some_and(|steps| steps > 0.0),
        "a detector is metered by the evidence it examined, not free: {:?}",
        detector.cost
    );
    assert_eq!(
        detector.cost_meter,
        qip_learning_engine::tournament::CostMeter::Steps,
        "a detector's work is steps, never money"
    );
    assert_eq!(detector.latency_ms, None, "nor instant");
    // Owner decision 29 of 2026-10-31: the detector's latency is the
    // replayable evidence-examined step count, the very count its cost
    // carries, journaled through the cycle. Mutation: set the detector's
    // `latency_steps: None` in `observe_reasoning` and this fails.
    assert_eq!(
        detector.latency_steps, detector.cost,
        "a detector's latency is its evidence-examined step count, the count its cost carries"
    );
    // Premise: an analyst that ran under a metered run record keeps a
    // reading, so the absence above is the detector's and not a blanket one.
    assert!(
        resolved
            .scores
            .iter()
            .filter(|score| score.forecaster.starts_with("analyst:"))
            .all(|score| score.cost.is_some() && score.latency_ms.is_some()),
        "analysts with a run record are metered: {:?}",
        resolved.scores
    );
    Ok(())
}

/// R12-MODEL-6018: every forecaster on a question states quantiles over the
/// realised move, so the scorecard a later cycle writes measures each one's
/// quantile accuracy, not only its direction. Until 2026-10-18 the stage
/// submitted `quantiles: None` for the detector and every analyst alike, and
/// `Scorecard::quantile_loss` read "no forecast here stated quantiles" for
/// every forecaster the platform had ever scored.
///
/// Mutation: submit `quantiles: None` for the detector in
/// `TournamentStage::observe_reasoning` — the detector's quantile loss reads
/// unmeasured and the assertion naming it fails.
#[test]
fn every_forecaster_a_cycle_scored_has_its_quantile_loss_measured() -> Result<()> {
    let mut platform = platform()?;
    platform.observe(bars("AAA", 120));
    let first = platform.run_cycle(start());
    let question = platform
        .model_tournament()
        .open_questions()
        .next()
        .cloned()
        .ok_or_else(|| Error::not_found(format!("no question opened:\n{}", first.summarise())))?;
    let forecasters: Vec<String> = question.forecasts().keys().cloned().collect();
    assert!(
        forecasters.iter().any(|f| f.starts_with("detector:"))
            && forecasters.iter().any(|f| f.starts_with("analyst:")),
        "premise: a detector and an analyst both forecast: {forecasters:?}"
    );
    let resolves_at = question.spec().resolves_at;
    platform.observe(vec![bar("AAA", resolves_at, 150.0, 165.0)]);
    platform.run_cycle(resolves_at.saturating_add(Duration::from_days(2)));

    for forecaster in &forecasters {
        let cards = platform.model_tournament().scorecards(forecaster);
        assert!(!cards.is_empty(), "premise: {forecaster} was scored");
        for card in cards {
            let loss = card.quantile_loss.value().unwrap_or_else(|| {
                panic!(
                    "{forecaster}'s quantile accuracy was not tracked: {:?}",
                    card.quantile_loss
                )
            });
            assert!(
                loss.is_finite() && loss >= 0.0,
                "{forecaster}'s pinball loss is {loss}"
            );
        }
    }
    Ok(())
}

// --- W3.6: the society blocks a promotion ------------------------------------

const DESK: &str = "tournament-tests/model-desk";

fn platform_serving() -> Result<Platform> {
    let config = PlatformConfig::default();
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let mut platform = Platform::new_serving(
        config,
        context,
        Telemetry::silent(),
        Universe::new(),
        LimitSet::conservative_default(),
        Box::new(InTreeProvider),
    )?;
    platform.name_model_desk(DESK)?;
    Ok(platform)
}

/// `y = 0.5 a − 0.25 b + c` with a small residual: a fit that clears the
/// skill bar honestly, so a refusal is about the promotion.
fn teacher(name: &str) -> Result<TrainedTeacher> {
    let mut rows = Vec::new();
    let mut targets = Vec::new();
    let mut times = Vec::new();
    for i in 0..200usize {
        let a = (i as f64 * 0.37).sin();
        let b = (i as f64 * 0.11).cos();
        let residual = ((i * 7919) % 13) as f64 / 13.0 * 0.02 - 0.01;
        rows.push(vec![a, b]);
        targets.push(0.5 * a - 0.25 * b + 0.1 + residual);
        times.push(start().saturating_add(Duration::from_mins(i as i64)));
    }
    let data = TrainingDataset::new(
        format!("{name}-data"),
        vec!["a".to_string(), "b".to_string()],
        rows,
        targets,
        times,
    )?;
    let spec = TrainingSpec::new(
        name,
        "0.1.0",
        "tournament-tests",
        data.name(),
        ModelFamily::Linear { ridge: 1e-6 },
    )
    .with_holdout(0.25);
    LocalTrainer::new().fit(&spec, &data, start())
}

/// R12-CONTRACT-6112: once a forecaster has been scored, every question it
/// answers afterwards journals one §24.9 `ModelVote` for it — model and
/// version, the probability it stated, the regime, its score history and
/// what the vote cost — and a forecaster with no history yet casts none.
/// `ModelVoteFields` appeared nowhere outside `qip-contracts` until
/// 2026-10-18: the contract existed and nothing in any binary built one.
///
/// Mutation: stop recording resolved scores in `TournamentStage::learn` —
/// no entrant ever has standing, the third cycle journals no vote, and the
/// assertion naming the forecasters fails.
#[test]
fn a_scored_forecaster_journals_a_model_vote_on_every_question_it_answers_after() -> Result<()> {
    let mut platform = platform()?;
    platform.observe(bars("AAA", 120));
    platform.run_cycle(start());
    let question = platform
        .model_tournament()
        .open_questions()
        .next()
        .cloned()
        .ok_or_else(|| Error::not_found("premise: a question opened"))?;
    let forecasters: BTreeSet<String> = question.forecasts().keys().cloned().collect();
    let resolves_at = question.spec().resolves_at;
    let first = records::<TournamentReview>(&platform, TOURNAMENT_ORIGIN)?;
    assert!(
        first.iter().all(|review| review.votes.is_empty()),
        "premise: nobody has standing before anything resolved"
    );
    assert!(
        first.iter().flat_map(|r| r.voteless.iter()).count() >= forecasters.len(),
        "premise: every unscored entrant is named voteless"
    );

    // Resolve, then let a later cycle open a fresh question.
    platform.observe(vec![bar("AAA", resolves_at, 150.0, 165.0)]);
    let resolved_at = resolves_at.saturating_add(Duration::from_days(2));
    platform.run_cycle(resolved_at);
    let later = resolved_at.saturating_add(Duration::from_days(1));
    platform.observe(vec![bar("AAA", later, 165.0, 160.0)]);
    platform.run_cycle(later.saturating_add(Duration::from_hours(1)));

    let votes: Vec<qip_contracts::control::ModelVote> =
        records::<TournamentReview>(&platform, TOURNAMENT_ORIGIN)?
            .into_iter()
            .flat_map(|review| review.votes)
            .collect();
    let voters: BTreeSet<String> = votes.iter().map(|vote| vote.model.clone()).collect();
    assert!(
        forecasters.iter().any(|f| voters.contains(f)),
        "no forecaster scored in cycle two voted afterwards: scored {forecasters:?}, voted {voters:?}"
    );
    for vote in &votes {
        assert!(
            forecasters.contains(&vote.model),
            "{} voted without ever having been scored",
            vote.model
        );
        assert!(!vote.score_history.is_empty());
        assert!(
            vote.score_history
                .iter()
                .all(|point| point.at <= vote.cast_at)
        );
        let round_trip: qip_contracts::control::ModelVote = serde_json::from_str(
            &serde_json::to_string(vote).map_err(|e| Error::invalid(e.to_string()))?,
        )
        .map_err(|e| Error::invalid(e.to_string()))?;
        assert_eq!(
            &round_trip, vote,
            "the journaled vote does not decode as the contract"
        );
    }
    Ok(())
}

/// R12-MODEL-9031: each question the tournament opens journals a
/// `ForecastConsensus` beside the votes, with the share every forecaster held
/// in it; before anyone has earned standing the shares are equal and the
/// record says so, and once review promotes a forecaster the consensus is
/// stated as reputation-weighted. That the earned shares are not an equal
/// split is proven where they are computed, in `qip-learning-engine`'s
/// `an_earned_aggregate_is_not_the_equal_weight_mean_of_its_forecasts`.
///
/// Mutation: journal every consensus as unearned in
/// `TournamentStage::observe_reasoning` — no reputation-weighted consensus
/// appears after the promotion and the final assertion fails.
#[test]
fn a_consensus_is_journaled_for_every_question_and_turns_earned_once_a_forecaster_is_promoted()
-> Result<()> {
    let mut platform = platform()?;
    platform.observe(bars("AAA", 120));
    platform.run_cycle(start());
    let first = records::<TournamentReview>(&platform, TOURNAMENT_ORIGIN)?;
    let unearned = first
        .iter()
        .flat_map(|review| review.consensus.iter())
        .next()
        .ok_or_else(|| Error::not_found("the first question formed no consensus"))?;
    assert!(
        !unearned.reputation_weighted,
        "nobody had earned a share before anything resolved: {unearned:?}"
    );

    // Resolve question after question on a falling tape until review has the
    // resolved sample a promotion needs.
    let mut close = 150.0;
    for _ in 0..24 {
        let Some(due) = platform
            .model_tournament()
            .open_questions()
            .map(|q| q.spec().resolves_at)
            .max()
        else {
            break;
        };
        let next = close * 0.98;
        platform.observe(vec![bar("AAA", due, close, next)]);
        close = next;
        platform.run_cycle(due.saturating_add(Duration::from_days(2)));
    }
    let reviews = records::<TournamentReview>(&platform, TOURNAMENT_ORIGIN)?;
    let promoted_in = reviews
        .iter()
        .find(|review| review.promotions.iter().any(|p| p.promoted))
        .map(|review| review.cycle)
        .ok_or_else(|| Error::not_found("premise: review promoted a forecaster"))?;
    for review in &reviews {
        assert_eq!(
            review.consensus.len(),
            review.opened.len(),
            "cycle {} opened a question that formed no consensus: {:?}",
            review.cycle,
            review.refused
        );
    }
    assert!(
        reviews
            .iter()
            .filter(|review| review.cycle > promoted_in)
            .flat_map(|review| review.consensus.iter())
            .any(|consensus| consensus.reputation_weighted),
        "no consensus after the promotion in cycle {promoted_in} was weighted by reputation"
    );
    Ok(())
}

/// R12-TICK-2091: a distillate whose card was trained on licensed data is
/// named in the `trained_models` slot only for a location its licence
/// permits. `ModelCard::authorise_location` was called for the opportunity
/// map alone, so a promoted model trained under a London-only licence was
/// named to every cell the centre served. The licence now rides on the
/// journaled promotion, read off the card, and the manifest withholds it
/// elsewhere — including from a cell whose location was never declared.
///
/// Mutation: drop the licence check in `Platform::model_manifest_for` — the
/// manifest for `us-east4` names the distillate and the refusal assertion
/// fails.
#[test]
fn a_manifest_for_a_region_the_card_does_not_permit_is_refused() -> Result<()> {
    use std::collections::BTreeSet;
    let teacher = teacher("bar-linear-licensed")?;
    let artifact = InTreeProvider::pack(&teacher)?;
    let student =
        qip_strategy::model::DistilledModel::linear("bar-linear-licensed", 0.1, vec![0.5, -0.25])?;
    let mut platform = platform_serving()?;
    let mut registry = ModelRegistry::new();
    let registration = register_fit(
        &mut registry,
        &teacher,
        &SkillPolicy::default(),
        "tournament-tests",
        start(),
    )?;
    tested(&mut registry, &teacher)?;
    assert!(
        registration.passed,
        "premise: the fit cleared the skill bar"
    );
    registry.amend(&registration.reference, |card| {
        *card = card.clone().with_data_entitlements(
            BTreeSet::from(["vendor-ticks-uk".to_string()]),
            BTreeSet::from(["europe-west2".to_string()]),
        )?;
        Ok(())
    })?;
    clear_student(&mut registry, &artifact, &student, start())?;
    platform.promote_model(&mut registry, &artifact, Some(&student), &[], start())?;
    let promotion = platform
        .model_promotions()
        .values()
        .next()
        .cloned()
        .ok_or_else(|| Error::not_found("premise: the promotion was recorded"))?;
    assert_eq!(
        promotion.permitted_locations,
        Some(BTreeSet::from(["europe-west2".to_string()])),
        "the licence was not carried onto the journaled promotion"
    );

    let permitted = platform.model_manifest_for(Some("europe-west2"))?;
    assert!(
        permitted
            .manifest()
            .models
            .contains_key("bar-linear-licensed"),
        "premise: the permitted location is told about the distillate: {}",
        permitted.describe()
    );
    let refused = platform
        .model_manifest_for(Some("us-east4"))
        .expect_err("a manifest for a location the licence refuses named the distillate");
    assert!(
        matches!(refused, Error::Denied(_)),
        "refused for another reason: {refused:?}"
    );
    platform
        .model_manifest()
        .expect_err("a cell with no declared location was named a licensed distillate");
    Ok(())
}

/// R12-MODEL-7201: a model whose only evaluation has lapsed passes the
/// registry (which asks for a passing evaluation, not a fresh one) and is
/// refused by the society's model-risk critic, with the verdict journaled;
/// the same model promoted while its evaluation is fresh goes through.
/// Mutation: deleting the society gate in `promote_model_from` promotes the
/// stale model; making the model-risk critic ignore the validity window does
/// too.
#[test]
fn a_model_whose_evaluation_has_lapsed_is_refused_by_the_verifier_society_and_the_verdict_is_journaled()
-> Result<()> {
    let teacher = teacher("bar-linear-stale")?;
    let artifact = InTreeProvider::pack(&teacher)?;

    // Premise: fresh, the promotion goes through and the verdict is on the log.
    let mut fresh = platform_serving()?;
    let mut registry = ModelRegistry::new();
    let registration = register_fit(
        &mut registry,
        &teacher,
        &SkillPolicy::default(),
        "tournament-tests",
        start(),
    )?;
    tested(&mut registry, &teacher)?;
    assert!(
        registration.passed,
        "premise: the fit cleared the skill bar"
    );
    fresh.promote_model(&mut registry, &artifact, None, &[], start())?;
    let verdicts = records::<ModelVerified>(&fresh, VERIFIER_ORIGIN)?;
    assert_eq!(verdicts.len(), 1, "the society's verdict was not journaled");
    assert!(!verdicts[0].verification.verdict.is_refuted());

    // Lapsed: past the card's own validity window.
    let mut stale = platform_serving()?;
    let mut registry = ModelRegistry::new();
    let registration = register_fit(
        &mut registry,
        &teacher,
        &SkillPolicy::default(),
        "tournament-tests",
        start(),
    )?;
    tested(&mut registry, &teacher)?;
    let card = registry
        .get(&registration.reference)
        .ok_or_else(|| Error::not_found("the card"))?;
    let late = start()
        .saturating_add(card.evaluation_validity)
        .saturating_add(Duration::from_days(1));
    let error = stale
        .promote_model(&mut registry, &artifact, None, &[], late)
        .expect_err("a model with a lapsed evaluation was promoted");
    assert!(
        error.message().contains("model_risk"),
        "refused for another reason: {}",
        error.message()
    );
    assert_eq!(
        registry.get(&registration.reference).map(|card| card.stage),
        Some(ModelStage::Development),
        "the registry moved although the promotion was refused"
    );
    assert!(stale.model_promotions().is_empty());
    let verdicts = records::<ModelVerified>(&stale, VERIFIER_ORIGIN)?;
    assert_eq!(verdicts.len(), 1);
    match &verdicts[0].verification.verdict {
        SocietyVerdict::Refuted { by, .. } => assert!(by.contains(&CriticKind::ModelRisk)),
        other => panic!("the journaled verdict is {other:?}"),
    }
    Ok(())
}

/// The record types are on the topics their readers filter on.
#[test]
fn the_tournament_and_verifier_records_sit_on_their_own_topics() {
    assert_eq!(TournamentReview::TOPIC, Topic::HypothesisScored);
    assert_eq!(ModelVerified::TOPIC, Topic::HypothesisChallenged);
    assert_eq!(AttributionRecorded::TOPIC, Topic::OutcomeObserved);
}

/// R12-MODEL-6016: the tournament's market aggregate is an ensemble, and it
/// is scored after its question resolves under a self-model component of its
/// own, apart from the forecasters it combined. Before this the aggregate was
/// journaled on the resolution and charged to nothing, so an ensemble worse
/// than its best member had no record to show it. Mutation: deleting the
/// aggregate charge loop in `Platform`'s LEARN stage leaves the ensemble's
/// component absent and the estimate assertion fails.
#[test]
fn a_resolved_tournament_question_charges_its_market_aggregate_to_the_ensembles_own_component()
-> Result<()> {
    use qip_kernel::platform::TOURNAMENT_ENSEMBLE;
    use qip_learning_engine::self_model::{ComponentKey, ComponentKind};

    let mut platform = platform()?;
    platform.observe(bars("AAA", 120));
    platform.run_cycle(start());
    let question = platform
        .model_tournament()
        .open_questions()
        .next()
        .cloned()
        .ok_or_else(|| Error::not_found("no question opened"))?;
    let id = question.spec().id.clone();
    let resolves_at = question.spec().resolves_at;
    let key = ComponentKey::new(ComponentKind::Ensemble, TOURNAMENT_ENSEMBLE)?;
    assert!(
        platform.self_model().get(&key).is_none(),
        "premise: nothing is charged before the question resolves"
    );

    platform.observe(vec![bar("AAA", resolves_at, 150.0, 165.0)]);
    platform.run_cycle(resolves_at.saturating_add(Duration::from_days(2)));

    let reviews = records::<TournamentReview>(&platform, TOURNAMENT_ORIGIN)?;
    let aggregates: Vec<f64> = reviews
        .iter()
        .flat_map(|review| review.resolved.iter())
        .filter_map(|resolved| resolved.aggregate)
        .filter(|aggregate| aggregate.total_cmp(&0.5).is_ne())
        .collect();
    // The aggregate is the probability the market held for the outcome that
    // happened, so it called the question exactly when it exceeded one half.
    let called = aggregates.iter().filter(|a| **a > 0.5).count();
    assert!(
        reviews
            .iter()
            .flat_map(|review| review.resolved.iter())
            .any(|resolved| resolved.question == id && resolved.aggregate.is_some()),
        "premise: the question resolved with a market aggregate"
    );
    let estimate = platform
        .self_model()
        .get(&key)
        .ok_or_else(|| Error::not_found("the ensemble holds no estimate"))?;
    assert_eq!(
        estimate.sample_count(),
        aggregates.len(),
        "every resolved aggregate that took a side is charged once"
    );
    assert_eq!(
        estimate.hits(),
        called,
        "graded against the outcome: {aggregates:?}"
    );
    Ok(())
}
