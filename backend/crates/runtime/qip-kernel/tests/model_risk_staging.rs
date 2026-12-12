//! R12-RISK-4099 at the platform's staging seam: `Platform::stage_card_forecasts_in`
//! files every model-risk refusal on the round's withheld line, and the
//! context-free `stage_card_forecasts` judges only the three classes a card
//! and its forecast carry on their own — drift, calibration, uncertainty —
//! and never the three that need the round's regime and live row.
//!
//! The seam's own arithmetic is `model_risk_seam`'s unit tests; this is the
//! wiring a reader found untested (2026-12-12): that the platform calls the
//! judge with the context it was given, and calls it with none when given
//! none.
//!
//! Mutations: pass `None` for `context` inside `stage_card_forecasts_in`
//! (the regime refusal vanishes); skip `judge` there (nothing is withheld as
//! model risk).

#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_ai::registry::{EvaluationRecord, ModelCard, ModelRegistry};
use qip_core::{Context, Duration, ModelId, Timestamp};
use qip_financial::universe::Universe;
use qip_kernel::config::PlatformConfig;
use qip_kernel::model_risk_seam::DecisionContext;
use qip_kernel::model_tournament::CardForecast;
use qip_kernel::platform::Platform;
use qip_observability::Telemetry;
use qip_risk::limits::LimitSet;
use std::collections::BTreeMap;

const SUBJECT: &str = "obj-AAA";

fn at() -> Timestamp {
    Timestamp::from_secs(1_800_000_000)
}

fn platform() -> Platform {
    let config = PlatformConfig::default();
    let (context, _clock) = Context::deterministic(at(), config.seed);
    Platform::new(
        config,
        context,
        Telemetry::silent(),
        Universe::new(),
        LimitSet::new("model-risk-staging"),
    )
    .expect("a platform")
}

/// A card every class admits in `calm` with `momentum` inside its range.
fn card(name: &str) -> ModelCard {
    let mut card = ModelCard::new(
        ModelId::from_string(format!("m-{name}")),
        name,
        "1",
        "risk",
        at(),
    )
    .with_validated_regime("calm")
    .with_features(vec!["momentum".to_string()])
    .with_training_bounds(BTreeMap::from([("momentum".to_string(), (-1.0, 1.0))]))
    .expect("bounds");
    card.parameters.insert(
        qip_kernel::central::models::MODEL_SUBJECT.to_string(),
        SUBJECT.to_string(),
    );
    card.evaluations.push(EvaluationRecord {
        evaluated_at: at(),
        dataset: "holdout".to_string(),
        metrics: BTreeMap::new(),
        passed: true,
    });
    card
}

fn forecast(card: &ModelCard, ups: u32, rows: u32) -> CardForecast {
    CardForecast {
        reference: card.reference(),
        subject: SUBJECT.to_string(),
        holdout_ups: ups,
        holdout_rows: rows,
        from_close: 100.0,
        from_close_time: at(),
        bar: Duration::from_secs(86_400),
    }
}

/// The three cards and their forecasts: one drifted, one whose forecast is a
/// coin, one healthy card validated only in `calm`.
fn offered() -> (ModelRegistry, Vec<CardForecast>) {
    let mut drifted = card("drifted");
    drifted.drift_score = 0.5;
    // Only `calm` makes a regime claim, so the crisis context's regime
    // refusal lands on it alone and the other two reach their own classes.
    drifted.validated_regimes.clear();
    let mut noisy = card("noisy");
    noisy.validated_regimes.clear();
    let calm = card("calm");
    let forecasts = vec![
        forecast(&drifted, 30, 40),
        forecast(&noisy, 20, 40),
        forecast(&calm, 30, 40),
    ];
    let mut registry = ModelRegistry::new();
    for card in [drifted, noisy, calm] {
        registry.register(card).expect("registers");
    }
    (registry, forecasts)
}

fn has(withheld: &[String], reference: &str, class: &str) -> bool {
    withheld
        .iter()
        .any(|line| line.starts_with(&format!("{reference}: model risk [{class}]")))
}

#[test]
fn staging_with_a_context_files_every_class_and_staging_without_one_judges_only_the_card_borne_three()
 {
    let crisis = DecisionContext {
        regime: "crisis/extreme".to_string(),
        inputs: BTreeMap::from([("momentum".to_string(), 0.2)]),
    };

    let (registry, forecasts) = offered();
    let mut judged = platform();
    let withheld =
        judged.stage_card_forecasts_in(&registry, SUBJECT, forecasts, Some(&crisis), at());
    assert!(has(&withheld, "drifted@1", "drift"), "{withheld:#?}");
    assert!(has(&withheld, "noisy@1", "uncertainty"), "{withheld:#?}");
    assert!(has(&withheld, "calm@1", "regime_mismatch"), "{withheld:#?}");

    let (registry, forecasts) = offered();
    let mut unjudged = platform();
    let withheld = unjudged.stage_card_forecasts(&registry, SUBJECT, forecasts, at());
    assert!(has(&withheld, "drifted@1", "drift"), "{withheld:#?}");
    assert!(has(&withheld, "noisy@1", "uncertainty"), "{withheld:#?}");
    for class in ["regime_mismatch", "feature_failure", "adversarial_input"] {
        assert!(
            !withheld
                .iter()
                .any(|line| line.contains(&format!("model risk [{class}]"))),
            "staging with no context judged {class}: {withheld:#?}"
        );
    }
}
