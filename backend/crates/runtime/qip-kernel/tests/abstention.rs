//! R12-WORLD-1181, the abstention, through `Platform::run_cycle` (owner
//! decision 1 of 2026-11-28): when two world models reading the present
//! assert opposite outcomes for an instrument's next close, REASON abstains
//! -- the thesis on that instrument is withheld for the pass, at any
//! confidence, and the information request naming both views is journaled.
//!
//! The round-85 version held such a thesis to a confidence of 0.5 and then
//! approved it, so a thesis two models contradicted still reached DECIDE.
//! A thesis held to even odds and approved has not abstained.
//!
//! The premise is a twin, so the withholding is the contradiction's doing
//! and nothing else's: the same tape, the same instrument and the same
//! thesis, in a universe where 32 flat instruments sort ahead of it. The
//! federation arbitrates a deterministic prefix of `FEDERATION_MAX_SUBJECTS`
//! = 32 instruments in identifier order, so in the twin the instrument is
//! not arbitrated, no contradiction is recorded on it, and the same thesis
//! is approved and sized. The flat instruments are unreadable to every
//! member (named in the review) and form no opportunity of their own.
//!
//! The review floor is lowered to 0.10 here, as `tests/valuation_seam.rs`
//! does, because on this tape review rejects the thesis at the shipped 0.50
//! and a twin that is rejected either way could not show the contradiction
//! withholding anything. The abstention arm itself comes before review and
//! holds for any verdict; that it fires on the shipped floor, on the feed a
//! deployed fast brain reads, is `qip-fastbrain/tests/contradiction.rs`.
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report
use qip_core::ids::ObjectId;
use qip_core::time::{Duration, Timestamp};
use qip_core::{Context, Decimal, dec};
use qip_financial::asset_class::{InstrumentType, Sector};
use qip_financial::costs::LiquidityProfile;
use qip_financial::object::FinancialObject;
use qip_financial::quality::{DataQuality, Provenance};
use qip_financial::universe::Universe;
use qip_kernel::config::PlatformConfig;
use qip_kernel::cycle::Stage;
use qip_kernel::federation_stage;
use qip_kernel::platform::Platform;
use qip_market::bar::{Bar, Interval};
use qip_market_ingestion::adapter::SensedRecord;
use qip_observability::Telemetry;
use qip_risk::limits::{Limit, LimitKind, LimitSet};

fn start() -> Timestamp {
    Timestamp::from_secs(1_760_000_000)
}

/// The tape `tests/valuation_seam.rs` drives: quiet, then a nine percent
/// drop on the last bar. After the drop the momentum member reads the next
/// close down and the reversion member reads it up, both readings of the
/// present.
fn tape() -> Vec<SensedRecord> {
    const TAPE: usize = 120;
    let mut price = 100.0_f64;
    (0..TAPE)
        .map(|i| {
            let noise = ((i as f64 * 0.754_877_666_2) % 1.0 - 0.5) * 0.008;
            let d = if i == TAPE - 1 { -0.09 } else { 0.0 };
            let open = price;
            price *= 1.0 + noise + d;
            let at = start().saturating_sub(Duration::from_days((TAPE - i) as i64));
            SensedRecord::Bar(Box::new(Bar {
                object_id: ObjectId::from_string("obj-AAA"),
                venue: "XNYS".to_string(),
                interval: Interval::Day,
                open_time: at,
                open: Decimal::from_f64(open).expect("a price"),
                high: Decimal::from_f64(open.max(price) * 1.002).expect("a price"),
                low: Decimal::from_f64(open.min(price) * 0.998).expect("a price"),
                close: Decimal::from_f64(price).expect("a price"),
                volume: Decimal::from_int(1_000_000),
                trade_count: 5_000,
                vwap: Decimal::from_f64((open + price) / 2.0),
                quality: DataQuality::default(),
            }))
        })
        .collect()
}

/// A one-instrument universe, plus `fillers` flat instruments whose ids sort
/// ahead of `obj-AAA`.
fn platform(fillers: usize) -> Platform {
    let mut config = PlatformConfig {
        initial_equity: Decimal::from_int(1_000_000),
        ..PlatformConfig::default()
    };
    config.review.minimum_surviving_confidence = 0.10;
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let mut universe = Universe::new();
    universe
        .insert(
            FinancialObject::builder(
                ObjectId::from_string("obj-AAA"),
                "AAA",
                InstrumentType::CommonStock,
                LiquidityProfile::listed(Decimal::from_int(5_000_000), 3.0),
            )
            .venue("XNYS")
            .geography("US")
            .sector(Sector::InformationTechnology)
            .price(Decimal::from_int(100))
            .provenance(Provenance::synthetic("test", start()))
            .build(start())
            .expect("valid object"),
        )
        .expect("insertable");
    for i in 0..fillers {
        universe
            .insert(
                FinancialObject::builder(
                    ObjectId::from_string(format!("obj-A{i:02}")),
                    format!("A{i:02}"),
                    InstrumentType::CommonStock,
                    LiquidityProfile::listed(Decimal::from_int(5_000_000), 3.0),
                )
                .venue("XNYS")
                .geography("US")
                .sector(Sector::InformationTechnology)
                .price(Decimal::from_int(100))
                .provenance(Provenance::synthetic("test", start()))
                .build(start())
                .expect("valid object"),
            )
            .expect("insertable");
    }
    let limits = LimitSet::new("kernel-test").with(
        Limit::new("max-leverage", LimitKind::MaxLeverage { limit: 2.0 })
            .with_rationale("gross exposure is capped at 2x equity"),
    );
    Platform::new(config, context, Telemetry::silent(), universe, limits).expect("assembles")
}

/// 120 flat daily bars: a series no member can read, so it takes one of the
/// federation's 32 slots and gives no view.
fn flat(symbol: &str) -> Vec<SensedRecord> {
    (0..120)
        .map(|i| {
            let at = start().saturating_sub(Duration::from_days(120 - i));
            SensedRecord::Bar(Box::new(Bar {
                object_id: ObjectId::from_string(format!("obj-{symbol}")),
                venue: "XNYS".to_string(),
                interval: Interval::Day,
                open_time: at,
                open: dec!("100"),
                high: dec!("100"),
                low: dec!("100"),
                close: dec!("100"),
                volume: Decimal::from_int(1_000_000),
                trade_count: 5_000,
                vwap: Some(dec!("100")),
                quality: DataQuality::default(),
            }))
        })
        .collect()
}

/// The number printed after `marker` in `text`, if the marker is there.
fn number_after(text: &str, marker: &str) -> Option<f64> {
    text.split(marker)
        .nth(1)?
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect::<String>()
        .parse()
        .ok()
}

/// One cycle on the tape, with `fillers` flat instruments ahead of AAA.
fn cycle(fillers: usize) -> (Platform, qip_kernel::cycle::CycleReport) {
    let mut platform = platform(fillers);
    let mut records = tape();
    for i in 0..fillers {
        records.extend(flat(&format!("A{i:02}")));
    }
    platform.observe(records);
    let report = platform.run_cycle(start());
    (platform, report)
}

/// The abstention, and its twin.
///
/// Mutation: delete the abstention arm in `stage_reason` and its demotion
/// beside the veto -- the contradicted thesis is approved and sized like its
/// twin's, and the "rejected at confidence" assertion fails. Mutation:
/// delete only the arm -- the demoted thesis falls through to "rejected on
/// review" and the exact abstention problem is missing. Mutation: delete
/// only the demotion -- the thesis reads as approved and the same assertion
/// fails.
#[test]
fn a_thesis_two_present_readings_contradict_is_withheld_and_its_uncontradicted_twin_is_admitted() {
    let proposition = federation_stage::instrument_proposition("obj-AAA", 1);

    // The twin: AAA is past the federation's 32-subject prefix.
    let (twin, twin_report) = cycle(32);
    let twin_review = federation_stage::replay(&twin)
        .expect("the twin's review replays")
        .remove(0);
    assert_eq!(
        twin_review.unreadable.len(),
        32,
        "premise: the 32 flat instruments take the federation's slots"
    );
    assert!(
        twin_review
            .arbitrations
            .iter()
            .all(|a| a.proposition != proposition)
            && twin_review.contradictions.is_empty()
            && twin.federation_contradicted().is_empty(),
        "premise: nothing contradicts AAA in the twin: {:?}",
        twin_review.contradictions
    );
    let twin_reason = twin_report.stage(Stage::Reason).expect("REASON ran");
    let admitted = number_after(&twin_reason.detail, "hypothesis approved at confidence ")
        .unwrap_or_else(|| {
            panic!(
                "premise: without the contradiction the thesis is approved: {}",
                twin_reason.detail
            )
        });
    assert!(
        twin_reason.detail.contains("; sized on conviction "),
        "premise: without the contradiction the thesis is queued and sized: {}",
        twin_reason.detail
    );
    assert!(
        twin.proposals().iter().any(|p| !p.legs.is_empty()),
        "premise: without the contradiction DECIDE proposes a leg"
    );

    // The contradicted run: the same tape and thesis, AAA arbitrated.
    let (platform, report) = cycle(0);
    let review = federation_stage::replay(&platform)
        .expect("the review replays")
        .remove(0);
    let (index, contradiction) = review
        .contradictions
        .iter()
        .enumerate()
        .find(|(_, c)| c.proposition == proposition)
        .unwrap_or_else(|| {
            panic!(
                "premise: AAA's next close is contradicted: {:?}",
                review.contradictions
            )
        });
    for model in [&contradiction.for_model, &contradiction.against_model] {
        assert_eq!(
            federation_stage::state_claim(model),
            Some(federation_stage::StateClaim::Present),
            "premise: {model} reads the present"
        );
    }
    assert_eq!(
        review.contradiction_requests[index].models,
        vec![
            contradiction.for_model.clone(),
            contradiction.against_model.clone()
        ],
        "the request naming both views is journaled"
    );
    assert_eq!(
        platform.federation_contradicted().get("obj-AAA"),
        Some(contradiction),
        "UNDERSTAND hands REASON the contradicted instrument"
    );
    let reason = report.stage(Stage::Reason).expect("REASON ran");
    let withheld = number_after(&reason.detail, "hypothesis rejected at confidence ")
        .unwrap_or_else(|| panic!("the thesis is not approved: {}", reason.detail));
    assert!(
        (withheld - admitted).abs() < 1e-9,
        "premise: the same thesis, at the same confidence, in both runs ({withheld} vs {admitted})"
    );
    let abstention = format!(
        "abstained: world models contradict on {proposition}: {} at {:.3} against {} at {:.3}; \
         the thesis is withheld for this pass and the question asked",
        contradiction.for_model,
        contradiction.for_probability,
        contradiction.against_model,
        contradiction.against_probability
    );
    assert_eq!(
        reason.problems,
        vec![abstention],
        "REASON abstains, under its own words and no other"
    );
    assert!(
        !reason.detail.contains("; sized on conviction"),
        "a withheld thesis was sized: {}",
        reason.detail
    );
    assert!(
        platform.proposals().iter().all(|p| p.legs.is_empty()),
        "a withheld thesis reached DECIDE as a leg"
    );
}
