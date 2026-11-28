//! What the LEARN stage now does on its own that nothing used to do for it.
//!
//! Two functions on the platform existed with no production caller:
//! `Platform::learn_from`, which computes the belief calibration the
//! blueprint calls its single most important metric, and
//! `Platform::evaluate_alternatives`, which prices the paths the platform
//! declined. Each test here drives a cycle through the event that should
//! reach one of them and asserts the series moved — so deleting the call
//! site fails a test rather than leaving a dashboard that is merely blank.

// The workspace denies `panic_in_result_fn` for production code, where an
// assertion that aborts a `Result`-returning function is a bug. In a test the
// assertion is the deliverable, and `?` is what keeps the setup readable.
#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_core::error::Result;
use qip_core::ids::OrderId;
use qip_core::time::{Duration, Timestamp};
use qip_core::{Context, Decimal, ObjectId, dec};
use qip_execution_engine::order::Side;
use qip_financial::asset_class::{InstrumentType, Sector};
use qip_financial::object::FinancialObject;
use qip_financial::quality::{DataQuality, Provenance};
use qip_financial::universe::Universe;
use qip_kernel::config::PlatformConfig;
use qip_kernel::cycle::Stage;
use qip_kernel::platform::Platform;
use qip_market::bar::{Bar, Interval};
use qip_market::corporate_action::{CorporateAction, CorporateActionKind};
use qip_market::quote::Tick;
use qip_market_ingestion::adapter::SensedRecord;
use qip_observability::Telemetry;
use qip_observability::metrics::{Snapshot, labels, names};
use qip_risk::limits::{Limit, LimitKind, LimitSet};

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

// --- failure clusters become research prompts (MODEL-046) -------------------

#[test]
fn a_cluster_of_failed_theses_raises_one_research_prompt_that_closes_onto_a_named_task()
-> Result<()> {
    // The failure this guards: the same hypothesis class was wrong again and
    // again and every miss was charged to a track record and forgotten, so
    // the research side was never asked why. `learn_from` is the call the
    // LEARN stage makes; the prompt must come out of it, not out of a helper
    // the stage never calls.
    use qip_learning_engine::{Outcome, ThesisClaim};
    let mut platform = platform()?;
    let claim = |id: &str, class: &str| ThesisClaim {
        hypothesis_id: id.to_string(),
        class: class.to_string(),
        subject: "AAA".to_string(),
        formed_at: start(),
        resolves_at: Timestamp::from_secs(1_760_000_000 + 60),
        direction: 1.0,
        expected_move_bps: 100.0,
        confidence: 0.8,
        falsifiers: vec![],
        contributors: vec![],
    };
    let outcome = |id: &str| Outcome {
        hypothesis_id: id.to_string(),
        observed_at: Timestamp::from_secs(1_760_000_000 + 61),
        realised_move_bps: -100.0,
        realised_pnl: -1.0,
        falsifiers_triggered: vec![],
        mechanism_confirmed: None,
    };
    let now = Timestamp::from_secs(1_760_000_000 + 120);

    // Premise: nothing has been prompted yet.
    assert_eq!(platform.research().prompts().count(), 0);

    // Two failures of one class, and one of another, are not a cluster.
    let claims = [
        claim("h1", "momentum"),
        claim("h2", "momentum"),
        claim("h9", "carry"),
    ];
    let outcomes = [outcome("h1"), outcome("h2"), outcome("h9")];
    platform.learn_from(&claims, &outcomes, now)?;
    assert_eq!(platform.research().prompts().count(), 0);

    // The third failure of the class completes the cluster.
    platform.learn_from(&[claim("h3", "momentum")], &[outcome("h3")], now)?;
    let prompts: Vec<_> = platform.research().prompts().cloned().collect();
    assert_eq!(prompts.len(), 1, "exactly one prompt for one cluster");
    assert_eq!(prompts[0].class, "momentum");
    assert_eq!(prompts[0].episodes, vec!["h1", "h2", "h3"]);
    assert!(prompts[0].is_open());

    platform.close_research_prompt(&prompts[0].id, "task-42", now)?;
    let closed = platform.research().prompt(&prompts[0].id).cloned().unwrap();
    assert_eq!(closed.answered_by.as_deref(), Some("task-42"));
    Ok(())
}

fn platform() -> Result<Platform> {
    let config = PlatformConfig::default();
    let (context, _clock) = Context::deterministic(start(), config.seed);
    Platform::new(config, context, Telemetry::silent(), universe(), limits())
}

/// A day bar opening at `at`.
fn bar(symbol: &str, at: Timestamp, open: f64, close: f64) -> SensedRecord {
    bar_over(symbol, at, Interval::Day, open, close)
}

/// An hour bar opening at `at`, so it closes — and becomes knowable — an hour
/// later.
///
/// R12-TICK-2077: the fixtures that feed bars an hour apart used to stamp
/// them `Interval::Day`, which describes twenty overlapping day buckets, the
/// last closing twenty-three hours after the horizon the claim is graded at.
/// While the as-of rule read a bar from its open time that mislabel was
/// invisible; a rule on the close time rightly leaves such a bar out. The
/// fixture is corrected to say what it always meant — hourly bars — rather
/// than the rule being loosened to admit a bar that had not closed.
fn hourly_bar(symbol: &str, at: Timestamp, open: f64, close: f64) -> SensedRecord {
    bar_over(symbol, at, Interval::Hour, open, close)
}

fn bar_over(
    symbol: &str,
    at: Timestamp,
    interval: Interval,
    open: f64,
    close: f64,
) -> SensedRecord {
    SensedRecord::Bar(Box::new(Bar {
        object_id: object(symbol),
        venue: "XNYS".to_string(),
        interval,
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

/// A price series with a jump partway through, so the detectors have something
/// real to find — the same shape the kernel's founding test feeds.
fn bars(symbol: &str, count: usize) -> Vec<SensedRecord> {
    let mut price = 100.0_f64;
    (0..count)
        .map(|i| {
            let noise = ((i as f64 * 0.7548776662) % 1.0 - 0.5) * 0.008;
            let jump = if i == count * 2 / 3 { 0.09 } else { 0.0 };
            let open = price;
            price *= 1.0 + noise + jump;
            let at = start().saturating_sub(Duration::from_days((count - i) as i64));
            bar(symbol, at, open, price)
        })
        .collect()
}

fn recorded(platform: &Platform) -> Snapshot {
    platform.telemetry().metrics.snapshot()
}

// --- belief calibration -----------------------------------------------------

#[test]
fn a_cycle_that_resolves_a_thesis_grades_it_and_moves_the_calibration_series() -> Result<()> {
    // The failure this guards: `learn_from` computed the calibration and
    // nothing called it, so the platform wrote a confidence beside every
    // hypothesis and never asked whether its seventy percents happened
    // seventy percent of the time. The LEARN stage now settles each claim
    // whose horizon has passed against the platform's own series and grades
    // it; this is the cycle that proves the seam is wired.
    let mut platform = platform()?;
    platform.observe(bars("AAA", 120));
    let first = platform.run_cycle(start());

    // Premise: the first cycle made a claim, and nothing has been graded.
    // Without this the assertions below could pass against a registry that
    // was never empty.
    assert!(
        !platform.predictions().is_empty(),
        "no claim was written, so there is nothing to resolve:\n{}",
        first.summarise()
    );
    let prediction = platform.predictions()[0].clone();
    assert!(prediction.is_open(), "a fresh claim must be open");
    let claim = prediction
        .claim
        .clone()
        .expect("a claim records the confidence it was made at, or it cannot be graded");
    assert!(
        (0.0..=1.0).contains(&claim.confidence),
        "confidence {} is not a probability",
        claim.confidence
    );
    let snapshot = recorded(&platform);
    assert_eq!(
        snapshot.counter_total(names::THESES_EVALUATED),
        0,
        "a claim was graded before its horizon passed"
    );
    assert!(
        snapshot
            .gauge(names::BELIEF_BRIER_SCORE, &labels([]))
            .is_none(),
        "a Brier score exists before anything resolved"
    );
    assert!(
        platform.calibration().is_none(),
        "the platform reports a calibration it has not computed"
    );

    // The world moves far enough past the reference that the verdict is
    // informative either way — a move inside the noise floor would grade as
    // inconclusive and calibrate nothing, which is the honest result for a
    // quiet tape and not the one under test. Twenty swinging bars move every
    // observable a claim here can name at once: the last close ends fifty
    // percent above where the series stood, and the realised volatility over
    // the detector's window is an order of magnitude larger than anything the
    // fixture's tape showed.
    let horizon = prediction.proposition.resolves_at;
    assert!(
        horizon > start(),
        "a claim resolving in the past is not a claim"
    );
    let metric = prediction
        .proposition
        .criteria
        .metrics()
        .first()
        .cloned()
        .expect("a threshold names its metric");
    assert!(
        metric.starts_with("close:") || metric.starts_with("volatility:"),
        "the claim is about {metric}; this test moves the close and the volatility"
    );
    let swings: Vec<SensedRecord> = (0..20)
        .map(|i| {
            let (open, close) = if i % 2 == 0 {
                (100.0, 150.0)
            } else {
                (150.0, 100.0)
            };
            let at = horizon.saturating_sub(Duration::from_mins((20 - i) * 60));
            hourly_bar("AAA", at, open, close)
        })
        .collect();
    platform.observe(swings);

    let second = platform.run_cycle(horizon.saturating_add(Duration::from_mins(1)));
    let learn = second.stage(Stage::Learn).expect("learn ran");
    assert!(
        learn.detail.contains("graded"),
        "LEARN did not report grading anything: {}",
        learn.detail
    );

    let snapshot = recorded(&platform);
    assert!(
        snapshot.counter_total(names::THESES_EVALUATED) >= 1,
        "the resolved claim was not counted as evaluated"
    );
    assert!(
        platform.predictions()[0].verdict.is_some(),
        "the claim was graded but not settled"
    );
    let evaluations = platform.evaluations();
    assert!(!evaluations.is_empty());
    assert!(
        evaluations.iter().any(|e| e.verdict.is_informative()),
        "an 80% move graded as inconclusive: {:?}",
        evaluations
            .iter()
            .map(|e| e.rationale.clone())
            .collect::<Vec<_>>()
    );
    let calibration = platform
        .calibration()
        .expect("an informative verdict produces a calibration");
    assert_eq!(
        snapshot.gauge(names::BELIEF_BRIER_SCORE, &labels([])),
        Some(calibration.brier_score),
        "the gauge must be the calibration's own Brier score"
    );
    assert_eq!(
        snapshot.gauge(names::BELIEF_CONFIDENCE_ADJUSTMENT, &labels([])),
        Some(calibration.confidence_adjustment)
    );
    assert_eq!(
        snapshot.gauge(names::BELIEF_EVALUATIONS, &labels([])),
        Some(calibration.evaluated as f64)
    );

    // And it is journaled on the cycle that computed it, and only on that
    // cycle: a replay of the durable log must find the figure where LEARN
    // produced it rather than restated on every entry after.
    let entries = platform.journal_entries()?;
    assert_eq!(entries.len(), 2);
    assert!(
        entries[0].calibration.is_none(),
        "the first cycle journaled a calibration it did not compute"
    );
    let journaled = entries[1]
        .calibration
        .as_ref()
        .expect("the cycle that graded a thesis journals the calibration");
    assert!(journaled.evaluated_this_cycle >= 1);
    assert!(
        (journaled.brier_score - calibration.brier_score).abs() < f64::EPSILON,
        "the journal carries {} and the platform {}",
        journaled.brier_score,
        calibration.brier_score
    );
    Ok(())
}

/// R12-MODEL-10123, on the default path: the cycle whose LEARN grades a
/// thesis journals each panel agent's hit rate beside the Brier score, the
/// figures `calibrate_resolved` computed and not a copy taken elsewhere.
///
/// The failure this prevents: the only test of the scores reaching the log
/// called `CalibrationJournal::of` directly, so the write in
/// `calibrate_resolved` could journal a calibration without them, with
/// every qip-kernel test green, and the one figure that tells an auditor
/// which agent was wrong would be absent from the record. Ten graded theses
/// argued by one analyst are seeded first, so the window holds a rate that
/// clears the feedback engine's sample. Mutation: journal
/// `CalibrationJournal { hit_rate_by_agent: BTreeMap::new(), ..CalibrationJournal::of(..) }`
/// in `calibrate_resolved` — the journaled map is empty and the last
/// assertion fails.
#[test]
fn the_cycle_that_grades_a_thesis_journals_each_agents_hit_rate() -> Result<()> {
    use qip_learning_engine::evaluation::{Outcome as ThesisOutcome, ThesisClaim};
    let mut platform = platform()?;
    platform.observe(bars("AAA", 120));
    let first = platform.run_cycle(start());

    // Premise: the first cycle made a claim, and nothing has been graded.
    // Without this the assertions below could pass against a registry that
    // was never empty.
    assert!(
        !platform.predictions().is_empty(),
        "no claim was written, so there is nothing to resolve:\n{}",
        first.summarise()
    );
    let prediction = platform.predictions()[0].clone();
    assert!(prediction.is_open(), "a fresh claim must be open");
    let claim = prediction
        .claim
        .clone()
        .expect("a claim records the confidence it was made at, or it cannot be graded");
    assert!(
        (0.0..=1.0).contains(&claim.confidence),
        "confidence {} is not a probability",
        claim.confidence
    );
    let snapshot = recorded(&platform);
    assert_eq!(
        snapshot.counter_total(names::THESES_EVALUATED),
        0,
        "a claim was graded before its horizon passed"
    );
    assert!(
        snapshot
            .gauge(names::BELIEF_BRIER_SCORE, &labels([]))
            .is_none(),
        "a Brier score exists before anything resolved"
    );
    assert!(
        platform.calibration().is_none(),
        "the platform reports a calibration it has not computed"
    );

    // The world moves far enough past the reference that the verdict is
    // informative either way — a move inside the noise floor would grade as
    // inconclusive and calibrate nothing, which is the honest result for a
    // quiet tape and not the one under test. Twenty swinging bars move every
    // observable a claim here can name at once: the last close ends fifty
    // percent above where the series stood, and the realised volatility over
    // the detector's window is an order of magnitude larger than anything the
    // fixture's tape showed.
    let horizon = prediction.proposition.resolves_at;
    assert!(
        horizon > start(),
        "a claim resolving in the past is not a claim"
    );
    let metric = prediction
        .proposition
        .criteria
        .metrics()
        .first()
        .cloned()
        .expect("a threshold names its metric");
    assert!(
        metric.starts_with("close:") || metric.starts_with("volatility:"),
        "the claim is about {metric}; this test moves the close and the volatility"
    );
    let swings: Vec<SensedRecord> = (0..20)
        .map(|i| {
            let (open, close) = if i % 2 == 0 {
                (100.0, 150.0)
            } else {
                (150.0, 100.0)
            };
            let at = horizon.saturating_sub(Duration::from_mins((20 - i) * 60));
            hourly_bar("AAA", at, open, close)
        })
        .collect();
    platform.observe(swings);

    // Ten misses argued by one analyst, graded before the cycle, so the
    // window the cycle's calibration covers holds a rate for it.
    let analyst = "macro-analyst";
    let seeded_at = start().saturating_add(Duration::from_mins(1));
    for n in 1..=10 {
        let id = format!("hyp-seeded-{n}");
        let claim = ThesisClaim {
            hypothesis_id: id.clone(),
            class: "price_dislocation".to_string(),
            subject: "obj-AAA".to_string(),
            formed_at: start(),
            resolves_at: seeded_at,
            direction: 1.0,
            expected_move_bps: 200.0,
            confidence: 0.7,
            falsifiers: vec!["it reverts".to_string()],
            contributors: vec![format!("run-{analyst}-{n}")],
        };
        let outcome = ThesisOutcome {
            hypothesis_id: id,
            observed_at: seeded_at,
            realised_move_bps: -180.0,
            realised_pnl: 0.0,
            falsifiers_triggered: Vec::new(),
            mechanism_confirmed: None,
        };
        platform.learn_from(&[claim], &[outcome], seeded_at)?;
    }

    let second = platform.run_cycle(horizon.saturating_add(Duration::from_mins(1)));
    let learn = second.stage(Stage::Learn).expect("learn ran");
    assert!(
        learn.detail.contains("graded"),
        "premise: LEARN graded the cycle's own claim: {}",
        learn.detail
    );
    let calibration = platform
        .calibration()
        .expect("premise: the cycle calibrated")
        .clone();
    assert!(
        calibration.hit_rate_by_agent.contains_key(analyst),
        "premise: the window scores {analyst}: {:?}",
        calibration.hit_rate_by_agent
    );
    let entries = platform.journal_entries()?;
    let journaled = entries
        .last()
        .and_then(|entry| entry.calibration.as_ref())
        .expect("the cycle that graded a thesis journals the calibration");
    assert_eq!(
        journaled.hit_rate_by_agent, calibration.hit_rate_by_agent,
        "the journal dropped the scores the calibration computed"
    );
    Ok(())
}

/// R12-FINOPS-10136 on the shipped path: a cycle that convenes the panel
/// bills the panel's rungs to the desk strategy that acts on what it
/// approves, and the cycle's journal entry — which `qip-deepbrain` reads back
/// — carries the bill cut by strategy, model, data source and region, each
/// summing to exactly the cycle's cost. Mutations: charge the REASON rungs
/// with `ledger.charge` instead of `charge_attributed` — the desk key is
/// absent; journal `cost_by: None` — the entry carries no report.
#[test]
fn a_convened_cycle_bills_the_panel_to_the_desk_and_journals_its_bill_per_dimension() -> Result<()>
{
    use qip_cost_router::IntelligenceTier;
    let mut platform = platform()?;
    platform.observe(bars("AAA", 120));
    platform.run_cycle(start());
    assert!(
        platform
            .reason_routing()
            .is_some_and(|routing| routing.dispatched),
        "premise: the panel convened"
    );
    let ledger = platform.cycle_ledger().expect("a cycle has run");
    let panel: Decimal = ledger
        .charges()
        .iter()
        .filter(|charge| charge.tier == IntelligenceTier::MultiAgentReasoning)
        .map(|charge| charge.cost)
        .fold(Decimal::ZERO, |sum, cost| sum + cost);
    assert!(
        panel.is_positive(),
        "premise: the panel convened and was billed: {}",
        ledger.basis()
    );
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
    let report = entry
        .cost_by
        .expect("the journal carries the bill per dimension");
    let total = |cut: &std::collections::BTreeMap<String, Decimal>| {
        cut.values().fold(Decimal::ZERO, |sum, cost| sum + *cost)
    };
    for cut in [
        &report.strategy,
        &report.model,
        &report.data_source,
        &report.region,
    ] {
        assert_eq!(total(cut), entry.compute_cost, "{report:?}");
    }
    assert_eq!(entry.compute_cost, platform.last_cycle_cost());
    let desk = report
        .strategy
        .get("central-desk")
        .copied()
        .expect("the panel's rungs are the desk's");
    assert!(desk >= panel, "{report:?}");
    assert!(
        report.strategy.contains_key(qip_cost_router::UNATTRIBUTED),
        "the cycle-wide rungs stay unattributed to a strategy: {report:?}"
    );
    assert_eq!(
        report.region.keys().collect::<Vec<_>>(),
        vec!["home"],
        "{report:?}"
    );
    Ok(())
}

/// R12-MODEL-10123, ADR 0391. Until this, a resolved thesis scored the
/// forecast and the agents that argued it and never the routing that bought
/// it: `qip_cost_router::ReputationBook` had no caller outside its own
/// crate's tests. The routing's judgement is minted at REASON and resolved
/// here, in the cell of the conditions the routing was made under.
#[test]
fn the_cycle_that_grades_a_thesis_scores_the_routing_that_bought_it_under_the_decisions_conditions()
-> Result<()> {
    use qip_learning_engine::evaluation::{Outcome as ThesisOutcome, ThesisClaim};
    let mut platform = platform()?;
    platform.observe(bars("AAA", 120));
    let first = platform.run_cycle(start());
    // R12-FINOPS-10139: what each cycle billed the panel's rung, read off
    // the ledger the cycle charged, to check the spend book against below.
    let panel = qip_cost_router::IntelligenceTier::MultiAgentReasoning;
    let mut panel_charges = platform.cycle_ledger().map_or(0, |l| l.count(panel));
    assert!(
        !platform.predictions().is_empty(),
        "premise: a claim was written:\n{}",
        first.summarise()
    );
    let prediction = platform.predictions()[0].clone();
    // Read in a borrow rather than cloned: a `ReasonRouting` holds a
    // `qip_cost_router::Routing`, which is not `Clone` because its
    // deterministic arm can mint a gate (R12-RISK-3022).
    let (judgement, placed_under) = {
        let routing = platform
            .reason_routing()
            .expect("premise: REASON routed the decision");
        assert!(routing.dispatched, "premise: the panel convened");
        let judgement = routing
            .judgement
            .clone()
            .expect("a convened routing carries the judgement minted at the decision");
        let placed_under = routing
            .routing
            .as_ref()
            .map(|placed| placed.conditions().clone());
        (judgement, placed_under)
    };
    assert_eq!(
        Some(judgement.conditions()),
        placed_under.as_ref(),
        "the judgement's conditions are not the routing's own"
    );
    let rung = judgement.model().to_string();
    assert!(
        rung.starts_with("multi_agent_reasoning@qip-kernel-"),
        "the judgement names {rung}, not the rung that ran under this build"
    );
    assert!(
        platform.routing_reputation().is_empty() && platform.routings_scored()?.is_empty(),
        "premise: nothing is scored before anything resolved"
    );

    // A thesis graded with no routing behind it scores no routing.
    let seeded_at = start().saturating_add(Duration::from_mins(1));
    platform.learn_from(
        &[ThesisClaim {
            hypothesis_id: "hyp-seeded".to_string(),
            class: "price_dislocation".to_string(),
            subject: "obj-AAA".to_string(),
            formed_at: start(),
            resolves_at: seeded_at,
            direction: 1.0,
            expected_move_bps: 200.0,
            confidence: 0.7,
            falsifiers: vec!["it reverts".to_string()],
            contributors: vec!["run-macro-analyst-1".to_string()],
        }],
        &[ThesisOutcome {
            hypothesis_id: "hyp-seeded".to_string(),
            observed_at: seeded_at,
            realised_move_bps: -180.0,
            realised_pnl: 0.0,
            falsifiers_triggered: Vec::new(),
            mechanism_confirmed: None,
        }],
        seeded_at,
    )?;
    assert!(platform.routing_reputation().is_empty());

    let horizon = prediction.proposition.resolves_at;
    let swings: Vec<SensedRecord> = (0..20)
        .map(|i| {
            let (open, close) = if i % 2 == 0 {
                (100.0, 150.0)
            } else {
                (150.0, 100.0)
            };
            let at = horizon.saturating_sub(Duration::from_mins((20 - i) * 60));
            hourly_bar("AAA", at, open, close)
        })
        .collect();
    platform.observe(swings);
    let second = platform.run_cycle(horizon.saturating_add(Duration::from_mins(1)));
    panel_charges += platform.cycle_ledger().map_or(0, |l| l.count(panel));
    let learn = second.stage(Stage::Learn).expect("learn ran");
    assert!(
        learn.detail.contains("graded"),
        "premise: LEARN graded the cycle's own claim: {}",
        learn.detail
    );
    let evaluation = platform
        .evaluations()
        .iter()
        .find(|evaluation| evaluation.hypothesis_id == prediction.hypothesis)
        .expect("premise: the routed thesis was graded")
        .clone();
    assert!(
        evaluation.verdict.is_informative(),
        "premise: the verdict is informative: {:?}",
        evaluation.verdict
    );

    let scored = platform.routings_scored()?;
    assert_eq!(scored.len(), 1, "{scored:?}");
    assert_eq!(scored[0].hypothesis_id, prediction.hypothesis);
    assert_eq!(scored[0].judgement, judgement);
    assert_eq!(scored[0].correct, evaluation.verdict.counts_as_correct());
    assert_eq!(scored[0].verdict, evaluation.verdict.as_str());
    let record = platform
        .routing_reputation()
        .reputation(&rung)
        .expect("the rung that ran has a record")
        .record(judgement.conditions());
    assert_eq!(record.observations, 1, "{record:?}");
    assert_eq!(
        record.correct,
        u32::from(evaluation.verdict.counts_as_correct()),
        "{record:?}"
    );
    assert!(
        learn.detail.contains("1 routing choice(s) scored"),
        "{}",
        learn.detail
    );

    // R12-FINOPS-10139. The failure this guards: the ledger knew what the
    // rung cost and the book how often it was right, and no figure divided
    // one by the other. The join is read back from the running platform.
    assert!(panel_charges > 0, "premise: the cycles billed the panel");
    let benefit = platform.model_benefit();
    let row = benefit
        .iter()
        .find(|b| b.model == panel.as_str())
        .expect("the panel's rung is reported");
    assert!(row.references.contains(&rung), "{row:?}");
    assert_eq!(row.spend.charges, panel_charges as u64, "{row:?}");
    assert_eq!(
        row.spend.cost,
        panel.cost() * Decimal::from_int(panel_charges as i64)
    );
    assert_eq!(
        (row.correct, row.observations),
        (u64::from(record.correct), u64::from(record.observations))
    );
    assert_eq!(
        row.cost_per_correct,
        (record.correct > 0).then_some(row.spend.cost),
        "one scored call: the cost per correct call is the whole bill or none"
    );

    Ok(())
}

/// R12-FINOPS-10139. The failure this guards: the benefit join was computed
/// in process memory, read by nothing outside it and lost on restart, so no
/// reader could set a rung's billed cost and latency against the calls it got
/// right. The cycle that bills a rung now records the join's figures on that
/// rung's gauges, equal to the report's own.
#[test]
fn a_rung_that_bought_a_correct_call_has_its_cost_and_latency_per_correct_call_recorded()
-> Result<()> {
    let mut platform = platform()?;
    platform.observe(bars("AAA", 120));
    platform.run_cycle(start());
    let panel = qip_cost_router::IntelligenceTier::MultiAgentReasoning;
    let prediction = platform
        .predictions()
        .first()
        .cloned()
        .expect("premise: a claim was written");
    let horizon = prediction.proposition.resolves_at;
    let calm: Vec<SensedRecord> = (0..40)
        .map(|i| {
            let at = horizon.saturating_sub(Duration::from_mins((40 - i) * 60));
            hourly_bar("AAA", at, 100.0, 100.0 + 0.01 * i as f64)
        })
        .collect();
    platform.observe(calm);
    platform.run_cycle(horizon.saturating_add(Duration::from_mins(1)));
    let row = platform
        .model_benefit()
        .into_iter()
        .find(|b| b.model == panel.as_str())
        .expect("premise: the panel's rung is reported");
    // Premises: the rung was billed, and LEARN graded its one call correct,
    // so both divisions have a figure.
    assert_eq!((row.correct, row.observations), (1, 1), "{row:?}");
    assert!(
        row.spend.charges > 0 && row.spend.cost > Decimal::ZERO,
        "{row:?}"
    );
    let cost = row.cost_per_correct.expect("a cost per correct call");
    let latency = row.latency_per_correct.expect("a latency per correct call");
    // One correct call: each figure is the rung's whole bill.
    assert_eq!(cost, row.spend.cost);
    assert_eq!(latency, row.spend.latency);

    let snapshot = recorded(&platform);
    let rung = labels([("model", panel.as_str())]);
    assert_eq!(
        snapshot.gauge(names::MODEL_COST_PER_CORRECT, &rung),
        Some(cost.to_f64()),
        "the rung's cost per correct call is not on its gauge"
    );
    assert_eq!(
        snapshot.gauge(names::MODEL_LATENCY_PER_CORRECT, &rung),
        Some(latency.as_secs_f64()),
        "the rung's latency per correct call is not on its gauge"
    );
    Ok(())
}

// --- counterfactual scoring of declined paths -------------------------------

/// Bars for `symbol`, one an hour, the last opening an hour before `until`,
/// closing at each of `closes` in turn.
fn hourly_bars_until(symbol: &str, until: Timestamp, closes: &[f64]) -> Vec<SensedRecord> {
    let count = closes.len() as i64;
    closes
        .iter()
        .enumerate()
        .map(|(i, close)| {
            let at = until.saturating_sub(Duration::from_mins((count - i as i64) * 60));
            hourly_bar(symbol, at, *close, *close)
        })
        .collect()
}

/// The volatility a claim is settled on: the standard deviation of the last
/// twenty log returns of `closes`, through the same `Decimal` the published
/// observation passes through.
fn claim_volatility(closes: &[f64]) -> f64 {
    let returns = qip_numerics::stats::log_returns(closes);
    assert!(returns.len() >= 20, "premise: a full volatility window");
    Decimal::from_f64(qip_numerics::stats::stddev(&returns[returns.len() - 20..]))
        .expect("a volatility")
        .to_f64()
}

#[test]
fn a_claim_rejected_on_review_is_graded_in_basis_points_on_the_tape_as_of_its_own_horizon_and_never_on_later_bars()
-> Result<()> {
    // R12-TICK-2077, ADR 0148 decision 1. A missed opportunity is a claim the
    // review rejected, graded on "the move the claim named, over the claim's
    // own horizon" — in basis points of the reference fixed when the claim was
    // written, never in money.
    //
    // The failure this guards: the grade read "the last value held" at
    // whichever cycle did the grading. LEARN running a day late — a gap in the
    // schedule, a restart — settled the claim on bars from after its horizon,
    // so a rejected thesis was marked by a move it never claimed. Here the
    // tape swings violently up to the horizon and lies dead flat afterwards,
    // and both are held when the grading cycle runs; only the first may be
    // read.
    use qip_prediction::resolution::ResolutionCriteria;

    let mut platform = platform()?;
    platform.observe(bars("AAA", 120));
    let first = platform.run_cycle(start());
    assert_eq!(
        platform.predictions().len(),
        1,
        "premise: the first cycle wrote exactly one claim:\n{}",
        first.summarise()
    );
    let prediction = platform.predictions()[0].clone();
    assert!(prediction.is_open(), "premise: the claim is open");
    let ResolutionCriteria::Threshold { metric, value, .. } =
        prediction.proposition.criteria.clone()
    else {
        panic!("premise: the claim is a threshold on a published series");
    };
    assert_eq!(
        metric, "volatility:obj-AAA",
        "premise: this tape's claim is about realised volatility, the series this test moves"
    );
    let reference = value.to_f64();
    assert!(
        reference > 0.0,
        "premise: the reference is a volatility, fixed at the decision ({reference})"
    );
    let horizon = prediction.proposition.resolves_at;
    assert!(
        horizon > start(),
        "premise: the claim resolves in the future"
    );
    assert!(
        platform.evaluations().is_empty(),
        "premise: nothing has been graded yet"
    );

    // Up to the horizon: twenty-four hourly bars swinging between 100 and 150.
    let swinging: Vec<f64> = (0..24)
        .map(|i| if i % 2 == 0 { 150.0 } else { 100.0 })
        .collect();
    // The last of them closes half an hour *before* the horizon, so the next
    // bar on the tape is the one that straddles it.
    let half_hour = Duration::from_mins(30);
    assert_eq!(
        platform.observe(hourly_bars_until(
            "AAA",
            horizon.saturating_sub(half_hour),
            &swinging
        )),
        24,
        "premise: the bars up to the horizon were absorbed"
    );
    let as_of_horizon = claim_volatility(&platform.price_history()["obj-AAA"]);

    // After it: twenty-four hourly bars at one price, so the window the last
    // value held describes has no movement in it at all.
    let flat = [100.0_f64; 24];
    //
    // The first of them is the bar the open-time rule leaked: it opens half an
    // hour before the horizon and closes half an hour after it. Its close is a
    // price nobody could have known at the horizon, so it is not in the view,
    // although its bucket had started. Until the rule moved to the close time
    // this bar was read, and the grade ran up to one bar interval past the
    // horizon the claim named.
    let mut later = hourly_bars_until(
        "AAA",
        horizon
            .saturating_add(Duration::from_mins(23 * 60))
            .saturating_add(half_hour),
        &flat,
    );
    for (index, record) in later.iter().enumerate() {
        let SensedRecord::Bar(bar) = record else {
            panic!("the fixture builds bars");
        };
        if index == 0 {
            assert!(
                bar.open_time < horizon && bar.close_time() > horizon,
                "premise: the first later bar opens before the horizon and closes after it"
            );
        } else {
            assert!(
                bar.open_time > horizon,
                "premise: every other later bar opens after the horizon"
            );
        }
    }
    let rest = later.split_off(1);
    assert_eq!(
        platform.observe(later),
        1,
        "premise: the straddling bar was absorbed"
    );
    let through_the_straddler = claim_volatility(&platform.price_history()["obj-AAA"]);
    assert!(
        (through_the_straddler - as_of_horizon).abs() > 1e-3 * as_of_horizon,
        "premise: reading the straddling bar changes the volatility the claim is settled on \
         ({through_the_straddler} against {as_of_horizon}), so a grade that read it is visible"
    );
    assert_eq!(
        platform.observe(rest),
        23,
        "premise: the bars after the horizon were absorbed too"
    );
    let newest_held = claim_volatility(&platform.price_history()["obj-AAA"]);
    // The two readings sit on opposite sides of the reference, so a grade
    // taken from the later tape has the opposite sign, not merely another
    // size.
    assert!(
        newest_held < reference && reference < as_of_horizon,
        "premise: the reference {reference} lies between the tape after the horizon \
         ({newest_held}) and the tape as of it ({as_of_horizon})"
    );

    // LEARN runs a day late.
    let graded_at = horizon.saturating_add(Duration::from_days(1));
    let second = platform.run_cycle(graded_at);
    let learn = second.stage(Stage::Learn).expect("learn ran");
    assert!(
        learn.detail.contains("graded"),
        "LEARN did not grade the due claim: {}",
        learn.detail
    );

    // It is a miss: the review rejected it, and the platform remembers it as
    // declined rather than as something it did.
    let remembered: Vec<_> = platform
        .remembered_episodes(graded_at.saturating_add(Duration::from_secs(1)))
        .filter(|episode| episode.decision == qip_ai::memory::DecisionTaken::RejectedOnReview)
        .collect();
    assert_eq!(
        remembered.len(),
        1,
        "premise: this tape's hypothesis is rejected on review, and its episode says so"
    );

    // Graded under the id it was decided under, in basis points of the
    // reference fixed at the decision, on the close as of the horizon.
    let graded: Vec<_> = platform
        .evaluations()
        .iter()
        .filter(|evaluation| evaluation.hypothesis_id == prediction.hypothesis)
        .collect();
    assert_eq!(graded.len(), 1, "the claim was not graded exactly once");
    let expected_bps = (as_of_horizon - reference) / reference.abs() * 10_000.0;
    let later_bps = (newest_held - reference) / reference.abs() * 10_000.0;
    let straddled_bps = (through_the_straddler - reference) / reference.abs() * 10_000.0;
    assert!(
        expected_bps > 0.0 && later_bps < 0.0,
        "premise: the two tapes grade the claim in opposite directions"
    );
    assert!(
        (graded[0].realised_move_bps - expected_bps).abs() < 1e-6 * expected_bps.abs(),
        "the miss was graded {} bps; the tape as of its horizon says {expected_bps} bps, the bar \
         straddling the horizon would make it {straddled_bps} bps, and the bars after the horizon \
         say {later_bps} bps",
        graded[0].realised_move_bps
    );

    // The reference did not move: the view the claim is measured from was
    // fixed when it was written.
    let settled = &platform.predictions()[0];
    assert_eq!(settled.hypothesis, prediction.hypothesis);
    assert_eq!(
        settled.proposition.criteria, prediction.proposition.criteria,
        "grading rewrote the claim it was grading"
    );
    assert!(settled.verdict.is_some(), "the claim was not settled");
    Ok(())
}

/// One top-of-book quote on `symbol`, `spread_bps` wide around 100, captured
/// the instant it was quoted.
fn quote(symbol: &str, at: Timestamp, spread_bps: f64) -> SensedRecord {
    let half = spread_bps / 2.0 / 10_000.0;
    SensedRecord::Quote(qip_market::quote::Quote {
        object_id: object(symbol),
        venue: "XNYS".to_string(),
        at,
        capture_time: at,
        sequence: None,
        bid: Decimal::from_f64(100.0 * (1.0 - half)).expect("a price"),
        ask: Decimal::from_f64(100.0 * (1.0 + half)).expect("a price"),
        bid_size: dec!("500"),
        ask_size: dec!("500"),
        quality: DataQuality::default(),
    })
}

/// How many opportunities were counted unpriced under `reason`.
fn unpriced(platform: &Platform, reason: &str) -> u64 {
    recorded(platform).counter(names::OPPORTUNITIES_UNPRICED, &labels([("reason", reason)]))
}

/// The kind of the anomaly REASON reads the claim from: the first one of the
/// single opportunity the cycle queued.
fn leading_anomaly(platform: &Platform) -> qip_opportunity_engine::detector::AnomalyKind {
    let queue = platform.queue();
    assert_eq!(
        queue.len(),
        1,
        "premise: exactly one opportunity was queued"
    );
    queue[0]
        .anomalies
        .first()
        .expect("premise: an opportunity carries the anomaly it was raised on")
        .kind
}

#[test]
fn a_spread_claim_rejected_on_review_is_graded_on_the_spread_quoted_as_of_its_horizon_and_never_on_a_later_quote()
-> Result<()> {
    // R12-TICK-2077. The spread series carried no time until its stamps were
    // kept, so a spread claim graded a cycle late was settled on whatever was
    // quoted last. That read was proven only by calling the view directly;
    // here the claim is written by a cycle, rejected on review, and graded by
    // a later cycle that holds a quote from each side of its horizon.
    use qip_opportunity_engine::detector::AnomalyKind;
    use qip_prediction::resolution::ResolutionCriteria;

    let mut platform = platform()?;
    platform.observe(bars("AAA", 120));
    // Sixty quotes a minute apart, two to three basis points wide, the last
    // one blown out to forty.
    let quotes: Vec<SensedRecord> = (0..60_i64)
        .map(|i| {
            let at = start().saturating_sub(Duration::from_mins(60 - i));
            let spread = if i == 59 {
                40.0
            } else {
                2.0 + 0.2 * (i % 5) as f64
            };
            quote("AAA", at, spread)
        })
        .collect();
    assert_eq!(platform.observe(quotes), 60, "premise: the quotes landed");
    let first = platform.run_cycle(start());
    assert_eq!(
        leading_anomaly(&platform),
        AnomalyKind::LiquidityDeterioration,
        "premise: the claim is read from the widened spread:\n{}",
        first.summarise()
    );
    assert_eq!(
        platform.predictions().len(),
        1,
        "premise: the first cycle wrote exactly one claim"
    );
    let prediction = platform.predictions()[0].clone();
    assert!(prediction.is_open(), "premise: the claim is open");
    let ResolutionCriteria::Threshold { metric, value, .. } =
        prediction.proposition.criteria.clone()
    else {
        panic!("premise: the claim is a threshold on a published series");
    };
    assert_eq!(
        metric, "spread:obj-AAA",
        "premise: the claim is about the quoted spread"
    );
    let reference = value.to_f64();
    assert!(
        (reference - 40.0).abs() < 1e-6,
        "premise: the reference is the spread quoted at the decision ({reference})"
    );
    let horizon = prediction.proposition.resolves_at;
    assert!(
        horizon > start(),
        "premise: the claim resolves in the future"
    );
    assert!(
        platform.evaluations().is_empty(),
        "premise: nothing has been graded yet"
    );

    // One quote a minute before the horizon, sixty basis points wide; one a
    // minute after it, ten wide. They sit on opposite sides of the reference.
    let minute = Duration::from_mins(1);
    assert_eq!(
        platform.observe(vec![
            quote("AAA", horizon.saturating_sub(minute), 60.0),
            quote("AAA", horizon.saturating_add(minute), 10.0),
        ]),
        2,
        "premise: both quotes were absorbed"
    );

    // LEARN runs a day late, holding both.
    let graded_at = horizon.saturating_add(Duration::from_days(1));
    let second = platform.run_cycle(graded_at);
    let learn = second.stage(Stage::Learn).expect("learn ran");
    assert!(
        learn.detail.contains("graded"),
        "LEARN did not grade the due claim: {}",
        learn.detail
    );
    let remembered = platform
        .remembered_episodes(graded_at.saturating_add(Duration::from_secs(1)))
        .filter(|episode| episode.decision == qip_ai::memory::DecisionTaken::RejectedOnReview)
        .count();
    assert_eq!(
        remembered, 1,
        "premise: this claim was rejected on review, so it is a miss and not a trade"
    );

    let graded: Vec<_> = platform
        .evaluations()
        .iter()
        .filter(|evaluation| evaluation.hypothesis_id == prediction.hypothesis)
        .collect();
    assert_eq!(graded.len(), 1, "the claim was not graded exactly once");
    // (60 - 40) / 40 and (10 - 40) / 40, in basis points of the reference.
    let expected_bps = 5_000.0;
    let later_bps = -7_500.0;
    assert!(
        (graded[0].realised_move_bps - expected_bps).abs() < 1e-3,
        "the spread claim was graded {} bps; the spread quoted as of its horizon says \
         {expected_bps} bps and the quote after the horizon says {later_bps} bps",
        graded[0].realised_move_bps
    );
    Ok(())
}

/// The jump-and-noise tape of [`bars`], with the jump on the bar `jump_at`.
fn bars_jumping_at(symbol: &str, count: usize, jump_at: usize) -> Vec<SensedRecord> {
    let mut price = 100.0_f64;
    (0..count)
        .map(|i| {
            let noise = ((i as f64 * 0.7548776662) % 1.0 - 0.5) * 0.008;
            let jump = if i == jump_at { 0.09 } else { 0.0 };
            let open = price;
            price *= 1.0 + noise + jump;
            let at = start().saturating_sub(Duration::from_days((count - i) as i64));
            bar(symbol, at, open, price)
        })
        .collect()
}

#[test]
fn an_opportunity_whose_anomaly_implies_no_mechanism_is_counted_unpriced_under_that_reason_and_writes_no_claim()
-> Result<()> {
    // R12-TICK-2077. An opportunity REASON declines to form a thesis on is
    // never graded, and the only record that it was seen and left unpriced is
    // `qip_opportunities_unpriced_total{reason="no_mechanism"}`. Nothing drove
    // that label through a cycle, so deleting the count left every test green
    // and a dashboard that read "nothing was missed".
    use qip_financial::intelligence::MacroObservation;
    use qip_opportunity_engine::detector::AnomalyKind;

    let mut platform = platform()?;
    // The jump is on the last bar, and a macro release on the *other* name
    // was knowable six hours before the cycle: the event stream was watched
    // and holds nothing that explains AAA's move.
    platform.observe(bars_jumping_at("AAA", 120, 119));
    let release = SensedRecord::Macro(Box::new(MacroObservation {
        series_id: object("BBB").as_str().to_string(),
        region: "US".to_string(),
        value: 3.4,
        unit: "percent".to_string(),
        reference_date: start().saturating_sub(Duration::from_days(1)),
        consensus: Some(3.1),
        previous: Some(3.0),
        is_revision: false,
        provenance: Provenance::new(
            "macro-desk",
            start().saturating_sub(Duration::from_days(1)),
            start().saturating_sub(Duration::from_mins(6 * 60)),
        ),
        quality: DataQuality::clean(),
        evidence_unretrievable: false,
    }));
    assert_eq!(platform.observe(vec![release]), 1, "premise: it landed");
    for reason in ["no_mechanism", "undirected_claim", "expired_unworked"] {
        assert_eq!(unpriced(&platform, reason), 0, "premise: {reason} is zero");
    }

    let report = platform.run_cycle(start());
    assert_eq!(
        leading_anomaly(&platform),
        AnomalyKind::UnexplainedMove,
        "premise: the opportunity leads with a move nothing knowable explains:\n{}",
        report.summarise()
    );
    assert!(
        platform.predictions().is_empty(),
        "a claim was written for an anomaly that implies no mechanism"
    );
    assert_eq!(
        unpriced(&platform, "no_mechanism"),
        1,
        "the opportunity REASON formed no thesis on was not counted as unpriced"
    );
    assert_eq!(
        unpriced(&platform, "undirected_claim"),
        0,
        "an opportunity with no thesis at all was filed as a thesis with no direction"
    );
    Ok(())
}

#[test]
fn a_thesis_with_no_direction_is_counted_unpriced_as_an_undirected_claim_and_writes_no_claim()
-> Result<()> {
    // R12-TICK-2077. A regime shift is a thesis with no side: there is no
    // move to grade it on (ADR 0148), so it is reasoned about, written as no
    // claim, and counted under `reason="undirected_claim"`. As with the label
    // above, no cycle-level test read it.
    use qip_opportunity_engine::detector::AnomalyKind;

    let mut platform = platform()?;
    // Two hundred day bars: a calm tape whose last six bars are three times
    // as wide, with no single bar large enough to lead as a price move.
    let count = 200usize;
    let mut price = 100.0_f64;
    let tape: Vec<SensedRecord> = (0..count)
        .map(|i| {
            let draw = (i as f64 * 0.7548776662) % 1.0 - 0.5;
            let width = if i >= count - 6 { 0.009 } else { 0.003 };
            let open = price;
            price *= 1.0 + draw * 2.0 * width;
            let at = start().saturating_sub(Duration::from_days((count - i) as i64));
            bar("AAA", at, open, price)
        })
        .collect();
    assert_eq!(platform.observe(tape), count, "premise: the tape landed");
    for reason in ["no_mechanism", "undirected_claim", "expired_unworked"] {
        assert_eq!(unpriced(&platform, reason), 0, "premise: {reason} is zero");
    }

    let report = platform.run_cycle(start());
    assert_eq!(
        leading_anomaly(&platform),
        AnomalyKind::RegimeChange,
        "premise: the opportunity leads with a regime change:\n{}",
        report.summarise()
    );
    let reason = report.stage(Stage::Reason).expect("REASON ran");
    assert!(
        reason.detail.contains("; hypothesis "),
        "premise: a thesis was formed, so this is not the no-mechanism path: {}",
        reason.detail
    );
    assert!(
        platform.predictions().is_empty(),
        "a claim with no direction was written down as gradeable"
    );
    assert_eq!(
        unpriced(&platform, "undirected_claim"),
        1,
        "the thesis with no direction was not counted as unpriced"
    );
    assert_eq!(
        unpriced(&platform, "no_mechanism"),
        0,
        "a thesis that was formed was filed as an anomaly with no mechanism"
    );
    Ok(())
}

/// Offer an order the controls refuse — it traces to no hypothesis — and hand
/// back its id. The refusal is the premise of every test below.
fn refuse_one(platform: &mut Platform, proposal: &str, at: Timestamp) -> Result<OrderId> {
    let order = platform.order_from(
        object("AAA"),
        Side::Buy,
        dec!("1000"),
        dec!("100"),
        proposal,
        Vec::new(),
        at,
    );
    let order_id = order.order_id.clone();
    assert!(
        platform.submit_order(order, at).is_err(),
        "an untraceable order was accepted; the fixture is not a refusal"
    );
    Ok(order_id)
}

/// Daily bars after the refusal, so the twin has somewhere to enter and a
/// close to mark the horizon at.
fn bars_after(symbol: &str, from: Timestamp, days: i64) -> Vec<SensedRecord> {
    (1..=days)
        .map(|day| {
            let at = from.saturating_add(Duration::from_days(day));
            let open = 100.0 + day as f64;
            bar(symbol, at, open, open + 0.5)
        })
        .collect()
}

/// A flat, near-silent tape at 100, for a test that needs to know its own
/// entry price rather than read one off a random walk. `bars`'s jump-and-noise
/// fixture is right for the tests above, which do not care what the price
/// is, only that something moved; a test that has to place the twin's
/// simulated entry on a known side of a known level cannot afford that
/// uncertainty.
fn quiet_bars(symbol: &str, count: usize) -> Vec<SensedRecord> {
    (0..count)
        .map(|i| {
            let wiggle = if i % 2 == 0 { 0.3 } else { -0.3 };
            let price = 100.0 + wiggle;
            let at = start().saturating_sub(Duration::from_days((count - i) as i64));
            bar(symbol, at, price, price)
        })
        .collect()
}

/// A flat tape at `level`, every day after `from`.
///
/// [`qip_simulation_engine::clock::SimulationClock::fill_price`] marks the
/// twin's alternative at a bar's *open*, not its close, so what this needs to
/// fix is one number the twin will actually read — not a trajectory, which a
/// single day's move would already settle. Flat rather than a one-day spike
/// so the exact bar the horizon lands on cannot matter either.
fn flat_bars_after(symbol: &str, from: Timestamp, days: i64, level: f64) -> Vec<SensedRecord> {
    (1..=days)
        .map(|day| {
            let at = from.saturating_add(Duration::from_days(day));
            bar(symbol, at, level, level)
        })
        .collect()
}

#[test]
fn a_refused_order_is_priced_once_its_horizon_has_passed_and_charged_to_its_gate() -> Result<()> {
    // The failure this guards: `evaluate_alternatives` priced the paths not
    // taken and was called only by tests, so every veto the gates recorded
    // was a data point nothing scored — blueprint §12's "enormous signal
    // being discarded daily". LEARN now prices each refusal once the world
    // has said what would have happened, and charges the score to the rule
    // that refused.
    let mut platform = platform()?;
    platform.observe(bars("AAA", 90));
    let order_id = refuse_one(&mut platform, "prop-refused", start())?;

    // Premise: the refusal is on the chain, waiting, and nothing is priced.
    assert!(
        !platform.outcomes().refusals().is_empty(),
        "no refusal was captured; there is nothing to price"
    );
    assert_eq!(platform.declined_awaiting_score(), 1);
    assert_eq!(
        recorded(&platform).counter_total(names::COUNTERFACTUALS_SCORED),
        0
    );

    // Before the horizon has passed, nothing is priced: the twin marks the
    // alternative at the horizon, and a path scored on the part of the tape
    // that had happened to print would be a track record manufactured from
    // whatever suited it.
    let early = platform.run_cycle(start());
    assert_eq!(
        recorded(&platform).counter_total(names::COUNTERFACTUALS_SCORED),
        0,
        "a path was priced before its horizon passed:\n{}",
        early.summarise()
    );
    assert_eq!(platform.declined_awaiting_score(), 1);

    platform.observe(bars_after("AAA", start(), 5));
    let later = platform.run_cycle(start().saturating_add(Duration::from_days(3)));
    let learn = later.stage(Stage::Learn).expect("learn ran");
    assert!(
        learn.detail.contains("declined path(s) priced"),
        "LEARN did not report pricing anything: {}",
        learn.detail
    );

    let snapshot = recorded(&platform);
    // Charged to the gate, in the same vocabulary `qip_orders_refused_total`
    // uses, so the ratio §12.3 wants — vetoes that were profitable over
    // vetoes — can be read off two series with one label.
    assert_eq!(
        snapshot.counter(
            names::COUNTERFACTUALS_SCORED,
            &labels([("gate", "order-validation")])
        ),
        1,
        "the score is not charged to the gate that refused: {:?}",
        snapshot
            .series
            .iter()
            .filter(|s| s.name == names::COUNTERFACTUALS_SCORED)
            .map(|s| s.labels.clone())
            .collect::<Vec<_>>()
    );
    assert_eq!(
        platform.declined_awaiting_score(),
        0,
        "a priced path stays queued"
    );
    let scores = platform.declined_scores();
    assert_eq!(scores.len(), 1);
    assert_eq!(scores[0].order_id, order_id);
    assert_eq!(scores[0].gate, "order-validation");
    assert!(
        scores[0].alternatives > 1,
        "the twin priced only {} alternative(s)",
        scores[0].alternatives
    );
    // The regret bit and the counter agree, whichever way the tape went.
    let regrets = snapshot.counter(
        names::COUNTERFACTUAL_REGRETS,
        &labels([("gate", "order-validation")]),
    );
    assert_eq!(regrets, u64::from(scores[0].regret));
    // And nothing simulated reached the realised line.
    assert_eq!(platform.outcomes().realised_pnl(), Decimal::ZERO);

    let entries = platform.journal_entries()?;
    assert_eq!(entries.len(), 2);
    assert!(
        entries[0].counterfactuals.is_none(),
        "the first cycle journaled a pricing it did not do"
    );
    let journaled = entries[1]
        .counterfactuals
        .as_ref()
        .expect("the cycle that priced a path journals it");
    assert_eq!(journaled.scored, 1);
    assert_eq!(journaled.deferred, 0);
    Ok(())
}

#[test]
fn a_declined_buy_on_a_rising_tape_is_scored_as_the_long_it_was() -> Result<()> {
    // The failure this guards, and it was in the tree: `book_side` records a
    // buy against the ask — the side of the book a buy consumes, the
    // convention the cells' fill reports (`qip_contracts::wire`) and the
    // central plane's slippage sign share — and the twin's
    // `ActualTrade::direction` read `Bid` as long. Every refused buy the
    // kernel handed the twin was settled as a short, so on a tape that rose
    // after the refusal `would_have_earned` came back negative and the regret
    // bit §12.3 tallies per rule said the veto had saved money it had cost.
    // No test above asserts the sign, which is how it survived.
    let mut platform = platform()?;
    let before = quiet_bars("AAA", 90);
    let after = bars_after("AAA", start(), 5);

    // The premise, asserted rather than trusted: the twin marks its entry at
    // the open of the bar covering the refusal and its exit at the open of
    // the bar the horizon lands on, so what has to hold is that every price
    // after the refusal is above every price before it — then a long earns
    // the rise whichever two bars the twin reads, and a short pays it.
    let price_of = |record: &SensedRecord| match record {
        SensedRecord::Bar(bar) => vec![bar.open, bar.close],
        other => panic!("the fixture is bars, not {other:?}"),
    };
    let highest_before = before
        .iter()
        .flat_map(price_of)
        .max()
        .expect("the tape before the refusal has bars");
    let lowest_after = after
        .iter()
        .flat_map(price_of)
        .min()
        .expect("the tape after the refusal has bars");
    assert!(
        lowest_after > highest_before,
        "the premise failed: the tape after the refusal ({lowest_after} at its lowest) is not \
         above the tape before it ({highest_before} at its highest)"
    );

    platform.observe(before);
    let order_id = refuse_one(&mut platform, "prop-refused", start())?;
    platform.observe(after);
    platform.run_cycle(start().saturating_add(Duration::from_days(3)));

    let scores = platform.declined_scores();
    assert_eq!(scores.len(), 1, "no declined path was priced");
    assert_eq!(scores[0].order_id, order_id);
    assert!(
        scores[0].would_have_earned.is_positive(),
        "a refused buy on a rising tape was priced as the opposite trade: it would have earned {}",
        scores[0].would_have_earned
    );
    assert!(
        scores[0].regret,
        "a refused buy that would have earned {} is not charged to the rule as a regret",
        scores[0].would_have_earned
    );
    Ok(())
}

#[test]
fn a_declined_actions_counterfactual_record_names_the_method_that_estimated_it_and_never_joins_the_observed_outcomes()
-> Result<()> {
    // WORLD-039. The failure this guards: a declined path's score said it was
    // simulated (the `Simulated` type) and did not say by what. The pricer
    // was implicit in the code path, so a record read back later could not
    // be told from one a different pricer produced, and a regret series
    // mixing two methods would have looked like one.
    let mut platform = platform()?;
    platform.observe(bars("AAA", 90));
    let order_id = refuse_one(&mut platform, "prop-refused", start())?;
    platform.observe(bars_after("AAA", start(), 5));
    platform.run_cycle(start().saturating_add(Duration::from_days(3)));

    // Premise: the cycle priced exactly the action that was declined.
    let scores = platform.declined_scores();
    assert_eq!(scores.len(), 1, "no declined path was priced");
    assert_eq!(scores[0].order_id, order_id);
    assert!(
        scores[0].alternatives > 1,
        "the twin priced nothing, so there is no estimate to attribute"
    );

    // The record names its method, on the value and in the journalled form.
    assert_eq!(
        scores[0].method.as_str(),
        "bar_open_replay",
        "the counterfactual record does not name the method that priced it"
    );
    let journalled = serde_json::to_value(&scores[0]).expect("a score serialises");
    assert_eq!(journalled["method"], "bar_open_replay");

    // And it is an estimate that never joins what was observed: the declined
    // order has no taken outcome, and nothing reached the realised line.
    assert!(
        platform.outcomes().taken().is_empty(),
        "a declined action was counted among the observed outcomes"
    );
    assert_eq!(platform.outcomes().realised_pnl(), Decimal::ZERO);
    Ok(())
}

#[test]
fn declined_paths_past_the_per_cycle_cap_are_counted_as_deferred_and_priced_next_cycle()
-> Result<()> {
    // The cap is eight per cycle. Nine refusals due at once must produce
    // eight scores and one *counted* deferral — not nine scores, which would
    // mean the cap is decorative, and not eight with the ninth silently
    // gone, which is the truncation this test exists to refuse.
    let mut platform = platform()?;
    platform.observe(bars("AAA", 90));
    for n in 0..9 {
        refuse_one(&mut platform, &format!("prop-{n}"), start())?;
    }
    assert_eq!(
        platform.declined_awaiting_score(),
        9,
        "the premise is nine waiting"
    );

    platform.observe(bars_after("AAA", start(), 5));
    let first = platform.run_cycle(start().saturating_add(Duration::from_days(3)));
    let snapshot = recorded(&platform);
    assert_eq!(snapshot.counter_total(names::COUNTERFACTUALS_SCORED), 8);
    assert_eq!(
        snapshot.counter_total(names::COUNTERFACTUALS_DEFERRED),
        1,
        "the ninth path was not counted as deferred:\n{}",
        first.summarise()
    );
    assert_eq!(
        platform.declined_awaiting_score(),
        1,
        "the deferred path must still be waiting"
    );
    let journaled = platform.journal_entries()?[0]
        .counterfactuals
        .clone()
        .expect("journaled");
    assert_eq!((journaled.scored, journaled.deferred), (8, 1));

    // The next cycle prices what the cap left.
    platform.run_cycle(start().saturating_add(Duration::from_days(3)));
    let snapshot = recorded(&platform);
    assert_eq!(snapshot.counter_total(names::COUNTERFACTUALS_SCORED), 9);
    assert_eq!(snapshot.counter_total(names::COUNTERFACTUALS_DEFERRED), 1);
    assert_eq!(platform.declined_awaiting_score(), 0);
    assert_eq!(
        snapshot.counter_total(names::COUNTERFACTUALS_UNSCORED),
        0,
        "nothing was refused by the twin, so nothing may be counted as unscorable"
    );
    Ok(())
}

// --- counterfactual scoring of filled orders ---------------------------------

/// Offer a traceable buy the controls accept and the simulated venue fills,
/// and hand back its id. The fill is the premise of every test below.
///
/// 700 rather than the 1000 this was until round 3. The default simulated
/// venue fills 60% on acceptance and leaves the rest working, and the
/// pre-trade gate now charges a working remainder as exposure the book has
/// committed to. Ten 1000-lot buys of AAA at 100 commit just over the 10%
/// weight `limits()` sets, so the tenth was refused — the gate seeing what
/// the fixture had always built and never meant to. The tests below are
/// about how fills are learned from, not about sizing; thirteen of these
/// stay inside the limit, which is the most any of them sends.
fn fill_one(platform: &mut Platform, proposal: &str, at: Timestamp) -> Result<OrderId> {
    let fills_before = platform.orders().fills().len();
    let order = platform.order_from(
        object("AAA"),
        Side::Buy,
        dec!("700"),
        dec!("100"),
        proposal,
        vec![format!("hyp-{proposal}")],
        at,
    );
    let order_id = order.order_id.clone();
    platform.submit_order(order, at)?;
    assert!(
        platform.orders().fills().len() > fills_before,
        "the accepted order did not fill; the fixture is not a fill"
    );
    Ok(order_id)
}

#[test]
fn a_filled_order_whose_twin_refuses_to_price_it_is_counted_unscored_and_leaves_the_queue()
-> Result<()> {
    // The refusal case first. A fill on an instrument with one closed bar
    // of history is one the twin cannot estimate liquidity for, and it says
    // so. What must not happen is the path staying in the queue to be
    // refused again every cycle for ever: the twin's answer will not change,
    // and a queue that fills with permanently unpriceable fills is one
    // that, at `DECLINED_HISTORY`, stops taking the fills it could price.
    let mut platform = platform()?;
    platform.observe(quiet_bars("AAA", 1));
    fill_one(&mut platform, "prop-thin", start())?;
    assert_eq!(
        platform.filled_awaiting_score(),
        1,
        "the premise failed: the fill was not captured for the twin"
    );
    assert_eq!(
        recorded(&platform).counter(
            names::COUNTERFACTUALS_UNSCORED,
            &labels([("reason", "refused")])
        ),
        0
    );

    platform.observe(bars_after("AAA", start(), 5));
    let cycle = platform.run_cycle(start().saturating_add(Duration::from_days(3)));
    let learn = cycle.stage(Stage::Learn).expect("learn ran");
    assert!(
        learn
            .problems
            .iter()
            .any(|problem| problem.contains("could not be priced for its size")),
        "the refusal was not reported on the cycle: {:?}",
        learn.problems
    );
    assert_eq!(
        recorded(&platform).counter(
            names::COUNTERFACTUALS_UNSCORED,
            &labels([("reason", "refused")])
        ),
        1,
        "the twin's refusal was not counted"
    );
    assert_eq!(
        platform.filled_awaiting_score(),
        0,
        "a fill the twin refused to price stayed queued"
    );
    assert!(platform.fill_scores().is_empty());
    Ok(())
}

#[test]
fn a_filled_order_is_priced_once_its_horizon_has_passed_and_its_size_regrets_are_recorded()
-> Result<()> {
    // The failure this guards: blueprint §12.3's last row has two halves
    // and the platform read only one. `evaluate_alternatives` could price a
    // *placed* order — the twin's `smaller_size` and `larger_size` arms exist
    // for exactly that — and nothing in production called it for one, so
    // every fill was attributed and never asked whether its size was right.
    let mut platform = platform()?;
    // A tape flat at the same level before and after the fill, rather than
    // a jump to a different level. This is deliberate, not merely quiet: a
    // jump would make the `trade` arm's loss purely directional (a bigger
    // fill loses proportionally more simply because it was more exposed to
    // an adverse move that had nothing to do with its size), and that shape
    // is exactly the code-review finding this test now guards against —
    // `smaller_favoured` used to fire on *any* such loss, however small the
    // transaction cost, because a smaller loss is trivially closer to zero.
    // With the entry and exit price identical, the twin's gross
    // `(entry − exit) × quantity` is exactly zero for every size arm, so the
    // only thing separating `smaller_size`, `trade` and `larger_size` is the
    // commission, spread and tax each pays on its own notional — a genuine,
    // isolated cost-driven regret, which is what `smaller_favoured` must
    // still catch after the fix.
    platform.observe(flat_bars_after(
        "AAA",
        start().saturating_sub(Duration::from_days(91)),
        90,
        100.0,
    ));
    let order_id = fill_one(&mut platform, "prop-filled", start())?;

    // Premise: one fill waiting, nothing declined, nothing priced.
    assert_eq!(platform.filled_awaiting_score(), 1);
    assert_eq!(
        platform.declined_awaiting_score(),
        0,
        "the premise failed: an accepted order was captured as declined"
    );
    assert!(platform.fill_scores().is_empty());

    // Before the horizon, nothing: the twin marks at the horizon.
    platform.run_cycle(start());
    assert_eq!(platform.filled_awaiting_score(), 1);
    assert!(platform.fill_scores().is_empty());

    // The tape after the fill stays at the same level, so the fill's only
    // regret is the transaction cost paid on the size actually taken.
    platform.observe(flat_bars_after("AAA", start(), 5, 100.0));
    let later = platform.run_cycle(start().saturating_add(Duration::from_days(3)));
    let learn = later.stage(Stage::Learn).expect("learn ran");
    assert!(
        learn.detail.contains("filled path(s) priced for size"),
        "LEARN did not report pricing the fill: {}",
        learn.detail
    );
    assert_eq!(platform.filled_awaiting_score(), 0);
    let scores = platform.fill_scores();
    assert_eq!(scores.len(), 1);
    assert_eq!(scores[0].order_id, order_id);
    assert_eq!(scores[0].venue, "simulated-venue");
    assert!(
        scores[0].smaller_favoured,
        "a losing fill did not favour the smaller size"
    );
    assert!(
        !scores[0].larger_favoured,
        "a losing fill favoured the larger size"
    );
    // The declined record is untouched: the two halves are scored apart.
    assert!(platform.declined_scores().is_empty());
    // And nothing simulated reached the realised line.
    assert_eq!(platform.outcomes().realised_pnl(), Decimal::ZERO);

    let entries = platform.journal_entries()?;
    assert_eq!(entries.len(), 2);
    let journaled = entries[1]
        .counterfactuals
        .as_ref()
        .expect("the cycle that priced a fill journals it");
    assert_eq!((journaled.fills_scored, journaled.fills_deferred), (1, 0));
    assert_eq!(journaled.scored, 0, "no declined path existed to price");
    Ok(())
}

/// Every desk fill `DeskShipper` carries to the ledger stream is one the
/// in-process LEARN stage prices (R12-MODEL-7210, ADR 0448).
///
/// The gap this closes was a reading, not a missing path: the shipped P1
/// records were said to reach "no learner", and a consumer of the ledger
/// stream was proposed to feed them back. The shipped record and the
/// learner's queue are written from the same booked fill in the same
/// `Platform`, so a second consumer would score each desk fill twice. What
/// must hold instead is the join, and this pins it: the order id on the
/// pending outcome record is the order id LEARN scores.
///
/// Mutation: in `Platform::capture_submission`, replace the desk path's
/// `self.filled.push(FilledPath { .. })` with a `drop` — the record still
/// ships and no score names its order ("shipped and never learned from").
#[test]
fn every_desk_fill_shipped_to_the_ledger_is_one_the_learn_stage_prices() -> Result<()> {
    use qip_contracts::reflex::Decision;
    let mut platform = platform()?;
    platform.observe(flat_bars_after(
        "AAA",
        start().saturating_sub(Duration::from_days(91)),
        90,
        100.0,
    ));
    let order_id = fill_one(&mut platform, "prop-shipped", start())?;
    let shipped: Vec<String> = platform
        .pending_desk_outcomes()
        .iter()
        .filter_map(|outcome| match &outcome.record.entry.decision {
            Decision::Filled { order_id, .. } => Some(order_id.to_string()),
            _ => None,
        })
        .collect();
    // Premise: the fill became a record waiting to ship.
    assert!(
        shipped.iter().any(|id| id == order_id.as_str()),
        "the premise failed: no shipped record names {order_id}: {shipped:?}"
    );

    platform.observe(flat_bars_after("AAA", start(), 5, 100.0));
    platform.run_cycle(start().saturating_add(Duration::from_days(3)));
    let scored: Vec<&str> = platform
        .fill_scores()
        .iter()
        .map(|score| score.order_id.as_str())
        .collect();
    for id in &shipped {
        assert!(
            scored.contains(&id.as_str()),
            "desk fill {id} was shipped and never learned from: scored {scored:?}"
        );
    }
    Ok(())
}

#[test]
fn a_partly_filled_order_is_scored_as_partial_with_the_quantity_the_venue_left() -> Result<()> {
    // The failure this guards (R12-MODEL-6004): the simulated venue fills 60%
    // of an order on acceptance and leaves the rest working, and the fill
    // score was the same record whether the order had filled whole or in
    // part, so a size finding priced on the quantity that traded read as
    // though the order had been the size that was asked for.
    let mut platform = platform()?;
    platform.observe(flat_bars_after(
        "AAA",
        start().saturating_sub(Duration::from_days(91)),
        90,
        100.0,
    ));
    let order_id = fill_one(&mut platform, "prop-partial", start())?;
    let left = platform
        .orders()
        .order(&order_id)
        .expect("the order the manager booked")
        .remaining_quantity();
    assert!(
        left.is_positive(),
        "premise: the venue left part of the order unfilled ({left})"
    );

    platform.observe(flat_bars_after("AAA", start(), 5, 100.0));
    platform.run_cycle(start().saturating_add(Duration::from_days(3)));
    let scores = platform.fill_scores();
    assert_eq!(scores.len(), 1, "premise: the fill was priced");
    assert_eq!(scores[0].order_id, order_id);
    assert_eq!(
        scores[0].unfilled, left,
        "the score does not carry what the venue left unfilled"
    );
    assert!(scores[0].is_partial());

    // A score written before the field existed reads as whole, the reading
    // those records were made under.
    let mut old = serde_json::to_value(&scores[0]).expect("a score serialises");
    old.as_object_mut()
        .expect("a score is an object")
        .remove("unfilled");
    let old: qip_kernel::platform::FillScore =
        serde_json::from_value(old).expect("an old score decodes");
    assert!(!old.is_partial());
    Ok(())
}

#[test]
fn a_fill_that_lost_purely_to_an_adverse_price_move_does_not_favour_the_smaller_size() -> Result<()>
{
    // The code-review finding this guards: comparing the smaller-size
    // alternative's simulated P&L against the trade's used to mark
    // `smaller_favoured` on *every* fill that lost money before costs at
    // all, regardless of whether the size itself was the problem — a
    // smaller loss is trivially closer to zero than a larger one of the
    // same shape. This is the shape of the fixture the test above used
    // before the fix: every order here is a buy, a buy is a long, and a drop
    // from ~100 to a flat 30 is a large *directional* loss with a
    // transaction cost that is a rounding error beside it — the desk's
    // default cost model charges a few basis points of round-trip
    // commission, spread and tax against a seventy-percent adverse move.
    // (Until 2026-10-31 this tape *rose* to 300 and the comment called that
    // adverse, because the twin's `ActualTrade::direction` read a buy as a
    // short; the fixture was bent to the inverted engine and passed for the
    // wrong reason.) Before the fix this shape is exactly what armed
    // `smaller_favoured` on pure direction; after it, this fixture is the
    // mutation the fix is for, made a premise instead of an accident. If the
    // fix regresses to comparing raw simulated P&L, this fill will (wrongly)
    // favour the smaller size, exactly like every other loss.
    let mut platform = platform()?;
    platform.observe(quiet_bars("AAA", 90));
    let order_id = fill_one(&mut platform, "prop-adverse", start())?;

    platform.observe(flat_bars_after("AAA", start(), 5, 30.0));
    let later = platform.run_cycle(start().saturating_add(Duration::from_days(3)));
    let learn = later.stage(Stage::Learn).expect("learn ran");
    assert!(
        learn.detail.contains("filled path(s) priced for size"),
        "LEARN did not report pricing the fill: {}",
        learn.detail
    );
    let scores = platform.fill_scores();
    assert_eq!(scores.len(), 1);
    assert_eq!(scores[0].order_id, order_id);
    assert!(
        !scores[0].smaller_favoured,
        "an adverse price move — not a mis-sized fill — armed the smaller-favoured bit, which \
         is the exact bug this fix closes"
    );
    assert!(
        !scores[0].larger_favoured,
        "an adverse price move favoured the larger size"
    );
    Ok(())
}

#[test]
fn declined_and_filled_paths_share_one_per_cycle_counterfactual_cap() -> Result<()> {
    // Eight declines and one fill due together. The cap is eight
    // evaluations per cycle for both passes — one number, not one each —
    // and the declined pass goes first, so the first cycle prices the eight
    // declines and counts the fill as deferred, and the second cycle prices
    // the fill. A second cap of eight for fills would price nine in cycle
    // one, and the stage's latency budget would be a claim about half of
    // what runs in it.
    let mut platform = platform()?;
    platform.observe(quiet_bars("AAA", 90));
    for n in 0..8 {
        refuse_one(&mut platform, &format!("prop-refused-{n}"), start())?;
    }
    fill_one(&mut platform, "prop-filled", start())?;
    assert_eq!(platform.declined_awaiting_score(), 8);
    assert_eq!(platform.filled_awaiting_score(), 1);

    platform.observe(flat_bars_after("AAA", start(), 5, 300.0));
    let first = platform.run_cycle(start().saturating_add(Duration::from_days(3)));
    let snapshot = recorded(&platform);
    assert_eq!(snapshot.counter_total(names::COUNTERFACTUALS_SCORED), 8);
    assert_eq!(
        platform.fill_scores().len(),
        0,
        "the fill was priced in the same cycle as eight declines:\n{}",
        first.summarise()
    );
    assert_eq!(
        snapshot.counter_total(names::COUNTERFACTUALS_DEFERRED),
        1,
        "the fill was not counted as deferred"
    );
    assert_eq!(platform.filled_awaiting_score(), 1);
    let journaled = platform.journal_entries()?[0]
        .counterfactuals
        .clone()
        .expect("journaled");
    assert_eq!(
        (
            journaled.scored,
            journaled.deferred,
            journaled.fills_scored,
            journaled.fills_deferred
        ),
        (8, 0, 0, 1)
    );

    platform.run_cycle(start().saturating_add(Duration::from_days(3)));
    assert_eq!(platform.fill_scores().len(), 1);
    assert_eq!(platform.filled_awaiting_score(), 0);
    assert_eq!(
        recorded(&platform).counter_total(names::COUNTERFACTUALS_DEFERRED),
        1
    );
    Ok(())
}

#[test]
fn the_twins_entry_price_error_against_the_actual_fill_is_recorded_per_venue() -> Result<()> {
    // Blueprint §12.4's "fill error", which `docs/DELIVERY-STATUS.md`
    // scored as untracked. The twin marks its entry at the open of the bar
    // covering the decision instant; the venue fills a buy at the arrival
    // price plus its modelled cost. The tape here opens its last bar before
    // the fill at 90 against an arrival of 100, so the twin enters ten
    // percent below where the venue actually filled — the flattering
    // direction, which the series must chart as negative.
    let mut platform = platform()?;
    let mut tape = quiet_bars("AAA", 90);
    let last = tape.pop().expect("ninety bars");
    let last_at = match &last {
        SensedRecord::Bar(bar) => bar.open_time,
        _ => unreachable!("quiet_bars produces bars"),
    };
    tape.push(bar("AAA", last_at, 90.0, 90.0));
    platform.observe(tape);
    fill_one(&mut platform, "prop-filled", start())?;
    let venue = labels([("venue", "simulated-venue")]);
    assert!(
        recorded(&platform)
            .histogram(names::VENUE_FILL_ERROR_BPS, &venue)
            .is_none(),
        "the premise failed: a fill error was recorded before anything was priced"
    );

    platform.observe(flat_bars_after("AAA", start(), 5, 100.0));
    platform.run_cycle(start().saturating_add(Duration::from_days(3)));
    let scores = platform.fill_scores();
    assert_eq!(scores.len(), 1, "the fill was not priced");
    let error = scores[0]
        .trade_error_bps
        .expect("a fill the twin priced carries its entry error");
    assert!(
        error < -500.0,
        "the twin entered ten percent below the venue's fill and the error reads {error} bps"
    );
    let snapshot = recorded(&platform);
    let histogram = snapshot
        .histogram(names::VENUE_FILL_ERROR_BPS, &venue)
        .expect("the fill error is charted by venue");
    assert_eq!(histogram.count, 1);
    assert!(
        (histogram.sum - error).abs() < 1e-9,
        "the histogram holds {} where the score says {error}",
        histogram.sum
    );
    Ok(())
}

/// R12-TICK-10103: the LEARN score compares the twin's predicted fill,
/// slippage and outcome with what happened. The tape opens its last bar
/// before the fill at 90 against an arrival of 100, so the twin predicts an
/// entry ten percent below the arrival while the venue fills a buy at the
/// arrival plus its cost; the bars after the fill print 100, which is the
/// price at the twin's exit instant.
///
/// The outcome is per unit and net of what each side paid to get in, both
/// marked at that printed exit: the twin's from its entry less its cost
/// model's entry charge, the venue's from its fill less the costs the venue
/// actually charged. An independent review found the first version of this
/// residual marked two gross returns at one close, which is the entry error
/// rescaled: it read zero whenever the twin's entry matched the fill,
/// whatever the costs did. So the realised figure is checked against the
/// order manager's own fills and costs, worked here by hand, and the
/// predicted figure must sit strictly under the twin's gross return.
///
/// Mutations, each fails here: record `outcome_error_bps` as `None`; drop
/// `paid / filled` from the realised outcome (the hand-worked figure
/// disagrees); drop the twin's entry costs from the predicted outcome (it
/// equals the gross return).
#[test]
fn a_filled_orders_learn_score_records_predicted_and_realised_slippage_and_the_outcome_residual()
-> Result<()> {
    let mut platform = platform()?;
    let mut tape = quiet_bars("AAA", 90);
    let last = tape.pop().expect("ninety bars");
    let last_at = match &last {
        SensedRecord::Bar(bar) => bar.open_time,
        _ => unreachable!("quiet_bars produces bars"),
    };
    tape.push(bar("AAA", last_at, 90.0, 90.0));
    platform.observe(tape);
    fill_one(&mut platform, "prop-residuals", start())?;
    platform.observe(flat_bars_after("AAA", start(), 5, 100.0));
    platform.run_cycle(start().saturating_add(Duration::from_days(3)));

    let scores = platform.fill_scores();
    assert_eq!(scores.len(), 1, "premise: the fill was priced");
    let score = &scores[0];
    let realised = score
        .realised_slippage_bps
        .expect("the desk's fill has an arrival price to slip against");
    assert!(
        realised >= 0.0,
        "a buy filled at the arrival plus cost slipped {realised} bps"
    );
    let predicted = score
        .predicted_slippage_bps
        .expect("the twin's entry has a slippage too");
    assert!(
        predicted < -500.0,
        "the twin predicted an entry ten percent under the arrival: {predicted} bps"
    );
    let fills: Vec<_> = platform
        .orders()
        .fills()
        .into_iter()
        .filter(|fill| fill.order_id == score.order_id)
        .collect();
    assert!(
        !fills.is_empty(),
        "premise: the order manager holds the fill"
    );
    let filled: f64 = fills.iter().map(|fill| fill.quantity.to_f64()).sum();
    let paid: f64 = fills.iter().map(|fill| fill.costs.to_f64()).sum();
    let fill_price = fills[0].price.to_f64();
    assert!(
        paid > 0.0,
        "premise: the venue charged costs, so leaving them out would move the figure"
    );
    let exit = 100.0;
    let realised_outcome = score
        .realised_outcome_bps
        .expect("the venue's fill has an outcome at the twin's exit");
    let worked = ((exit - fill_price) - paid / filled) / fill_price * 10_000.0;
    assert!(
        (realised_outcome - worked).abs() < 1e-6,
        "the realised outcome is the fill marked at {exit} net of the venue's costs: \
         {realised_outcome} against {worked} bps"
    );
    let arrival = platform
        .orders()
        .order(&score.order_id)
        .expect("the order manager holds the order")
        .arrival_price
        .to_f64();
    let twin_entry = arrival * (1.0 + predicted / 10_000.0);
    let twin_gross = (exit - twin_entry) / fill_price * 10_000.0;
    let predicted_outcome = score
        .predicted_outcome_bps
        .expect("the twin traded, so it predicted an outcome");
    assert!(
        predicted_outcome > 0.0 && predicted_outcome < twin_gross - 1e-6,
        "the twin's outcome from {twin_entry} to {exit} is net of its entry costs: \
         {predicted_outcome} against a gross {twin_gross} bps"
    );
    let residual = score
        .outcome_error_bps
        .expect("the horizon closed, so the outcome residual exists");
    assert!(
        (residual - (predicted_outcome - realised_outcome)).abs() < 1e-9,
        "the residual is predicted less realised: {residual}"
    );
    assert!(
        residual > 500.0,
        "the twin's outcome from 90 beats the realised one from the fill: {residual} bps"
    );
    Ok(())
}

/// R12-TICK-10103's episodes clause: the episode a claim resolves into
/// carries, for each fill on an order that expressed it, the twin's predicted
/// fill, slippage and outcome beside the venue's — the same figures LEARN
/// scored, not a second computation of them.
///
/// The failure it prevents: the comparison of the twin with reality lived
/// only in a per-cycle journal keyed by order, a residual no episode pointed
/// at, so recalling a precedent never recalled whether the twin that sized it
/// had been wrong about the fill. And before the order is priced the episode
/// must record no residual rather than a zero one, which would read as the
/// twin having been exactly right.
///
/// Mutation: build each `EpisodeFill` with `twin: None` in
/// `fills_expressing` — the second assertion finds no residual. Mutation:
/// copy `predicted_outcome_bps` into `outcome_error_bps` in
/// `fill_residual` — the equality with the score fails.
#[test]
fn a_resolving_episode_carries_the_twins_predicted_fill_beside_the_venues_once_learn_priced_it()
-> Result<()> {
    let mut platform = platform()?;
    let mut tape = quiet_bars("AAA", 90);
    let last = tape.pop().expect("ninety bars");
    let last_at = match &last {
        SensedRecord::Bar(bar) => bar.open_time,
        _ => unreachable!("quiet_bars produces bars"),
    };
    tape.push(bar("AAA", last_at, 90.0, 90.0));
    platform.observe(tape);
    let order = fill_one(&mut platform, "prop-episode", start())?;

    let before = platform.episode_fills("hyp-prop-episode");
    assert!(
        !before.is_empty() && before.iter().all(|fill| fill.order_id == order.as_str()),
        "premise: the order that expressed the claim filled and the episode finds it: {before:?}"
    );
    assert!(
        before.iter().all(|fill| fill.twin.is_none()),
        "nothing was priced yet, so the episode must carry no residual: {before:?}"
    );

    platform.observe(flat_bars_after("AAA", start(), 5, 100.0));
    platform.run_cycle(start().saturating_add(Duration::from_days(3)));
    let scores = platform.fill_scores();
    assert_eq!(scores.len(), 1, "premise: LEARN priced the fill");
    let score = &scores[0];
    assert!(
        score.outcome_error_bps.is_some() && score.trade_error_bps.is_some(),
        "premise: the score holds the residuals the episode should carry"
    );

    let after = platform.episode_fills("hyp-prop-episode");
    assert_eq!(after.len(), before.len(), "the same fills, now priced");
    for fill in &after {
        let twin = fill
            .twin
            .as_ref()
            .expect("LEARN priced the order, so the episode carries the twin's residual");
        assert_eq!(twin.scored_at, score.scored_at);
        assert_eq!(twin.trade_error_bps, score.trade_error_bps);
        assert_eq!(twin.predicted_slippage_bps, score.predicted_slippage_bps);
        assert_eq!(twin.realised_slippage_bps, score.realised_slippage_bps);
        assert_eq!(twin.predicted_outcome_bps, score.predicted_outcome_bps);
        assert_eq!(twin.realised_outcome_bps, score.realised_outcome_bps);
        assert_eq!(twin.outcome_error_bps, score.outcome_error_bps);
    }
    assert!(
        platform.episode_fills("hyp-nobody-claimed").is_empty(),
        "an episode on a claim no order expressed records no fill"
    );
    Ok(())
}

/// R12-TICK-2080, ADR 0450: the twin is recalibrated from what its cost
/// model charges for the venue's fill against what the venue actually cost —
/// not from the gap between the twin's mark and the fill.
///
/// The tape opens the bar the twin enters on at 90 against an arrival of
/// 100, so the twin's *mark* is ten percent off the fill. That is a price
/// error, and it is charted on `qip_venue_fill_error_bps`; it is not a cost
/// error, and a calibration that fitted it charged a thousand basis points of
/// spread the venue never took. The quiet tape has no volatility, so the
/// twin charges no impact and the error is the spread term alone: the base
/// model's commission and half-spread against the venue's slippage from its
/// arrival price and the fees it billed, worked here from the order
/// manager's own fills.
///
/// Mutation: feed `trade_error_bps` (mark against fill) to the calibration
/// instead of the cost error — the bias is two hundred basis points and the
/// hand-worked figure disagrees. Mutation: delete the `observe_cost` call in
/// `score_filled` — the venue holds no calibration.
#[test]
fn a_fill_the_twin_mispriced_moves_that_venues_calibrated_spread_toward_the_venues_cost()
-> Result<()> {
    let mut platform = platform()?;
    let mut tape = quiet_bars("AAA", 90);
    let last = tape.pop().expect("ninety bars");
    let last_at = match &last {
        SensedRecord::Bar(bar) => bar.open_time,
        _ => unreachable!("quiet_bars produces bars"),
    };
    tape.push(bar("AAA", last_at, 90.0, 90.0));
    platform.observe(tape);
    let order_id = fill_one(&mut platform, "prop-filled", start())?;
    assert!(
        platform
            .fill_calibration()
            .venue("simulated-venue")
            .is_none(),
        "the premise failed: the venue was calibrated before any fill was priced"
    );
    platform.observe(flat_bars_after("AAA", start(), 5, 100.0));
    platform.run_cycle(start().saturating_add(Duration::from_days(3)));
    let mark_error = platform.fill_scores()[0]
        .trade_error_bps
        .expect("the fill was priced");
    assert!(
        mark_error < -500.0,
        "premise: the twin's mark is far from the fill, {mark_error} bps"
    );

    let fills: Vec<_> = platform
        .orders()
        .fills()
        .into_iter()
        .filter(|fill| fill.order_id == order_id)
        .collect();
    assert!(
        !fills.is_empty(),
        "premise: the order manager holds the fill"
    );
    let notional: f64 = fills
        .iter()
        .map(|fill| fill.quantity.to_f64() * fill.price.to_f64())
        .sum();
    let paid: f64 = fills.iter().map(|fill| fill.costs.to_f64()).sum();
    let arrival = platform
        .orders()
        .order(&order_id)
        .expect("the order manager holds the order")
        .arrival_price
        .to_f64();
    let slippage = (fills[0].price.to_f64() - arrival) / arrival * 10_000.0;
    let reality = slippage + paid / notional * 10_000.0;
    let base = qip_simulation_engine::costs::CostModel::liquid_equity();
    let charged = base.commission_bps + base.half_spread_bps + base.tax_bps;
    let calibration = platform
        .fill_calibration()
        .venue("simulated-venue")
        .expect("the priced fill calibrated its venue");
    assert_eq!(calibration.observations, 1);
    assert!(
        (calibration.bias_bps - 0.2 * (charged - reality)).abs() < 1e-6,
        "one fifth of the way to the cost error {} (charged {charged}, venue {reality}): {}",
        charged - reality,
        calibration.bias_bps
    );
    let calibrated = platform
        .fill_calibration()
        .cost_model(&base, "simulated-venue");
    assert!(
        calibrated.half_spread_bps > base.half_spread_bps
            && calibrated.half_spread_bps < base.half_spread_bps + 1.0,
        "the venue costs slightly more than the twin charged, so the spread widens a little: {}",
        calibrated.half_spread_bps
    );
    Ok(())
}

#[test]
fn a_twin_that_is_wildly_wrong_about_fills_never_withdraws_a_venue() -> Result<()> {
    // The "diagnostic only" guarantee of ADR 0062. `qip_venue_fill_error_bps`
    // measures the twin against the venue; a venue is withdrawn on
    // feasibility evidence and on nothing else. Twelve fills the twin
    // misprices by a thousand basis points each — the tape opens its last
    // bar before the fills at 90 against an arrival of 100 — and after LEARN
    // has priced every one of them, no venue is withdrawn, no withdrawal is
    // on the record, and the feasibility window is empty because nothing
    // was infeasible. A review that read the fill error would fail here.
    let mut platform = platform()?;
    let mut tape = quiet_bars("AAA", 90);
    let last = tape.pop().expect("ninety bars");
    let last_at = match &last {
        SensedRecord::Bar(bar) => bar.open_time,
        _ => unreachable!("quiet_bars produces bars"),
    };
    tape.push(bar("AAA", last_at, 90.0, 90.0));
    platform.observe(tape);
    const FILLS: usize = 12;
    for n in 0..FILLS {
        fill_one(&mut platform, &format!("prop-filled-{n}"), start())?;
    }
    assert_eq!(platform.filled_awaiting_score(), FILLS);

    platform.observe(flat_bars_after("AAA", start(), 5, 100.0));
    let scoring_time = start().saturating_add(Duration::from_days(3));
    platform.run_cycle(scoring_time);
    platform.run_cycle(scoring_time);
    let scores = platform.fill_scores();
    assert_eq!(scores.len(), FILLS, "not every fill was priced");
    assert!(
        scores
            .iter()
            .all(|score| score.trade_error_bps.is_some_and(|bps| bps < -500.0)),
        "the premise failed: the twin was not wildly wrong on every fill: {:?}",
        scores
            .iter()
            .map(|score| score.trade_error_bps)
            .collect::<Vec<_>>()
    );

    assert!(
        platform.withdrawn_venues().is_empty(),
        "a venue was withdrawn on fill-error evidence: {:?}",
        platform.withdrawn_venues()
    );
    assert!(
        platform.feasibility_refusals().is_empty(),
        "a fill error reached the feasibility window"
    );
    let withdrawn = platform
        .replay_journal(&qip_events::EventFilter::new().topic(qip_events::Topic::VenueWithdrawn))?;
    assert!(withdrawn.is_empty(), "a withdrawal was journaled");
    // And the venue still fills.
    fill_one(&mut platform, "prop-filled-after", scoring_time)?;
    Ok(())
}

/// Withdraw the desk's venue the way LEARN does: ten off-lot buys on `AAA`
/// (a one-lot listing), every one refused by the lot gate at the desk's
/// one broker, then a cycle.
fn withdraw_the_desk_venue(platform: &mut Platform) -> Result<()> {
    for n in 0..10 {
        let order = platform.order_from(
            object("AAA"),
            Side::Buy,
            dec!("10.5"),
            dec!("100"),
            &format!("prop-off-lot-{n}"),
            vec![format!("hyp-off-lot-{n}")],
            start(),
        );
        let error = platform
            .submit_order(order, start())
            .expect_err("ten and a half shares of a one-lot listing reached the venue");
        assert!(
            error.message().contains("infeasible (feasibility_lot):"),
            "the premise failed: refused for another reason than the lot grid: {}",
            error.message()
        );
    }
    platform.run_cycle(start());
    assert_eq!(
        platform.withdrawn_venues().iter().collect::<Vec<_>>(),
        vec!["simulated-venue"],
        "the premise failed: ten lot refusals did not withdraw the desk venue"
    );
    Ok(())
}

fn operator(name: &str, at: Timestamp) -> qip_risk_engine::autonomy::OperatorIdentity {
    qip_risk_engine::autonomy::OperatorIdentity::verified(name, "hardware-token", at)
}

fn reinstatements(
    platform: &Platform,
) -> Result<Vec<qip_kernel::venue_review::VenueReinstatementEntry>> {
    platform
        .replay_journal(&qip_events::EventFilter::new().topic(qip_events::Topic::VenueReinstated))?
        .iter()
        .map(|envelope| {
            Ok(envelope
                .decode::<qip_kernel::venue_review::VenueReinstatementEntry>()?
                .body)
        })
        .collect()
}

#[test]
fn reinstatement_needs_two_different_fresh_operators_and_is_journaled_at_each_signature()
-> Result<()> {
    // Putting a venue the platform stopped using back into use is a person
    // widening what the platform may do, so it is held to the promotion's
    // discipline: a fresh credential, two distinct people, every signature
    // on the record before anything changes. The refusals come first — a
    // venue nothing withdrew, a stale credential, the same person twice —
    // and each leaves the venue withdrawn, which the next order proves.
    let mut platform = platform()?;
    platform.observe(quiet_bars("AAA", 30));
    let now = start();
    // Refusal first: nothing is withdrawn, so nothing can be reinstated.
    let not_withdrawn = platform
        .reinstate_venue(
            "simulated-venue",
            &operator("alice", now),
            "it is fine",
            now,
        )
        .expect_err("a venue nothing withdrew accepted a reinstatement signature");
    assert!(
        not_withdrawn.message().contains("is not withdrawn"),
        "{}",
        not_withdrawn.message()
    );

    withdraw_the_desk_venue(&mut platform)?;
    let refused_order = |platform: &mut Platform, n: usize| -> bool {
        let order = platform.order_from(
            object("AAA"),
            Side::Buy,
            dec!("1000"),
            dec!("100"),
            &format!("prop-probe-{n}"),
            vec![format!("hyp-probe-{n}")],
            now,
        );
        platform.submit_order(order, now).is_err_and(|error| {
            error
                .message()
                .contains("withdrawn on feasibility evidence")
        })
    };
    assert!(
        refused_order(&mut platform, 0),
        "the premise failed: the venue admits orders"
    );

    // A stale credential signs nothing.
    let stale = operator("alice", now.saturating_sub(Duration::from_mins(20)));
    let refused = platform
        .reinstate_venue("simulated-venue", &stale, "it is fine", now)
        .expect_err("a stale credential signed a reinstatement");
    assert!(
        refused.message().contains("re-authenticate"),
        "{}",
        refused.message()
    );
    assert!(
        reinstatements(&platform)?.is_empty(),
        "a refused signature was journaled"
    );
    assert!(refused_order(&mut platform, 1));

    // The first signature is journaled and changes nothing.
    let first = platform.reinstate_venue(
        "simulated-venue",
        &operator("alice", now),
        "the venue's grid was corrected in the catalogue",
        now,
    )?;
    assert_eq!(first.outcome, "awaiting_countersignature");
    assert_eq!(first.approver, "alice");
    assert_eq!(first.second_approver, None);
    assert!(
        refused_order(&mut platform, 2),
        "one signature reinstated the venue"
    );
    assert_eq!(reinstatements(&platform)?.len(), 1);

    // The same person again is not a second person.
    let same = platform
        .reinstate_venue(
            "simulated-venue",
            &operator("alice", now),
            "still fine",
            now,
        )
        .expect_err("one operator countersigned their own signature");
    assert!(
        same.message()
            .contains("a second session is not a second person"),
        "{}",
        same.message()
    );
    assert!(refused_order(&mut platform, 3));
    assert_eq!(
        reinstatements(&platform)?.len(),
        1,
        "a refused countersignature was journaled"
    );

    // A second, distinct, fresh person: the record first, then the venue.
    let second = platform.reinstate_venue(
        "simulated-venue",
        &operator("bram", now),
        "confirmed against the venue's own specification",
        now,
    )?;
    assert_eq!(second.outcome, "reinstated");
    assert_eq!(second.approver, "alice");
    assert_eq!(second.second_approver.as_deref(), Some("bram"));
    assert!(platform.withdrawn_venues().is_empty());
    let records = reinstatements(&platform)?;
    assert_eq!(records.len(), 2);
    assert_eq!(
        records
            .iter()
            .map(|record| record.outcome.as_str())
            .collect::<Vec<_>>(),
        vec!["awaiting_countersignature", "reinstated"]
    );
    let order = platform.order_from(
        object("AAA"),
        Side::Buy,
        dec!("1000"),
        dec!("100"),
        "prop-after-reinstatement",
        vec!["hyp-after".to_string()],
        now,
    );
    platform.submit_order(order, now)?;

    // And the reinstatement survives a LEARN pass.
    //
    // **This assertion was the opposite until 2026-09-14, and the old one
    // was wrong.** It read "a reinstated venue can be withdrawn again on
    // fresh evidence … the window still holds the ten, and nothing has
    // reinstated the *evidence*, so the next review withdraws it once more",
    // and asserted the venue was withdrawn after this cycle. Those ten
    // refusals are not fresh evidence — they are the *same* evidence the
    // withdrawal was made on, still sitting in the window the signatures did
    // not reach. So a reinstatement had never survived a single cycle in
    // this platform's history: two people signed, and the machine reverted
    // them before anybody could place a second order. A control the system
    // undoes by itself is the `MaxExpectedShortfall` shape this repository
    // names, and a test asserting the revert pinned the defect in place.
    //
    // What two signatures mean is that the accumulated evidence no longer
    // binds this venue (`venue_review::pardon`), so the venue must earn a
    // fresh cluster before it goes again — which the half below proves it
    // still can.
    platform.run_cycle(now);
    assert!(
        platform.withdrawn_venues().is_empty(),
        "the platform withdrew a venue two operators had just reinstated, on the very evidence \
         they signed away: {:?}",
        platform.withdrawn_venues()
    );
    assert_eq!(
        withdrawals_recorded(&platform)?,
        1,
        "a second withdrawal record was written for a venue that has refused nothing since"
    );

    // The admitting half, without which everything above passes against a
    // reinstatement that disables the control for ever. Ten *new* off-lot
    // refusals at the reinstated venue are evidence nobody signed away, and
    // they withdraw it again, with its own record on its own cluster.
    withdraw_the_desk_venue(&mut platform)?;
    assert_eq!(
        platform.withdrawn_venues().iter().collect::<Vec<_>>(),
        vec!["simulated-venue"],
        "a venue that was once reinstated could never be withdrawn again, whatever it refused"
    );
    assert_eq!(
        withdrawals_recorded(&platform)?,
        2,
        "the second withdrawal is not on the record as its own finding"
    );
    Ok(())
}

/// How many `venue.withdrawn` records the log holds.
fn withdrawals_recorded(platform: &Platform) -> Result<usize> {
    Ok(platform
        .replay_journal(&qip_events::EventFilter::new().topic(qip_events::Topic::VenueWithdrawn))?
        .len())
}

#[test]
fn the_two_reinstatement_signatures_are_held_to_one_rationale_floor() -> Result<()> {
    // The record of why a venue the platform stopped using was put back is
    // the *second* signer's text — `reinstate_venue` writes `rationale` into
    // the entry on the countersignature — and until 2026-09-14 only the first
    // signature was held to a floor. `Approval::new` refuses a rationale
    // under ten trimmed characters; `Approval::countersigned_by` checks
    // nothing, and the countersigning arm wrote the string straight onto the
    // entry. So the first signer had to state a reviewable reason and the
    // second could write "x", which is the one that survives on the record.
    let mut platform = platform()?;
    platform.observe(quiet_bars("AAA", 30));
    let now = start();
    withdraw_the_desk_venue(&mut platform)?;

    // The premise: the floor is real on the first signature, and it is ten
    // trimmed characters. Asserted against `Approval` itself rather than
    // assumed, because `COUNTERSIGNATURE_RATIONALE_FLOOR` is a constant
    // mirroring a number the contracts crate does not export — a mirror that
    // drifts would hold the two signers to different floors and nobody would
    // know.
    //
    // **The two strings below are the whole of that proof, and until
    // 2026-09-14 they were not.** This premise passed `"  fine  "` — four
    // trimmed characters, described in its own message as nine — and the
    // countersignature `"   x   "`, one. Both sit so far below either floor
    // that the kernel's constant was free to move: a review dropped it from
    // ten to five and all three tests that claim to hold it stayed green, so
    // the second signer could have been held to half the first signer's bar
    // with nothing catching it. Nine trimmed characters must be refused and
    // exactly ten admitted at *both* signatures, which pins each floor from
    // both sides and so pins them equal.
    const BELOW_FLOOR: &str = "  lot fixed  ";
    const AT_FLOOR: &str = "  grid fixed  ";
    assert_eq!(BELOW_FLOOR.trim().len(), 9);
    assert_eq!(AT_FLOOR.trim().len(), 10);

    let too_short = platform
        .reinstate_venue("simulated-venue", &operator("alice", now), BELOW_FLOOR, now)
        .expect_err("a rationale one character below the floor signed the first half");
    assert!(
        too_short
            .message()
            .contains("state a rationale somebody can review later"),
        "{}",
        too_short.message()
    );
    assert!(
        reinstatements(&platform)?.is_empty(),
        "a refused first signature was journaled"
    );

    // And admitted at exactly the floor, which pins `Approval::new`'s number
    // from above: a contracts-side floor of eleven fails here rather than
    // silently holding the first signer to a bar the second is not.
    let first =
        platform.reinstate_venue("simulated-venue", &operator("alice", now), AT_FLOOR, now)?;
    assert_eq!(first.outcome, "awaiting_countersignature");

    // The countersignature, one character short of the same floor. Trimmed,
    // so padding it with spaces does not buy a signer past the bar either.
    let thin = platform
        .reinstate_venue("simulated-venue", &operator("bram", now), BELOW_FLOOR, now)
        .expect_err("a countersignature below the floor reinstated a withdrawn venue");
    assert!(
        thin.message()
            .contains("must state a rationale somebody can review later"),
        "the countersignature was refused for some other reason: {}",
        thin.message()
    );
    assert!(
        thin.message().contains("reinstatement"),
        "the refusal does not name which signature is short: {}",
        thin.message()
    );
    assert_eq!(
        platform.withdrawn_venues().iter().collect::<Vec<_>>(),
        vec!["simulated-venue"],
        "a refused countersignature reinstated the venue anyway"
    );
    assert_eq!(
        reinstatements(&platform)?.len(),
        1,
        "a refused countersignature was journaled"
    );
    // And the first signature is still standing: a refusal on the floor is
    // not a refusal of the pair, so the second signer can restate their
    // reason rather than sending the first back to sign again.
    assert!(
        platform
            .pending_venue_reinstatement("simulated-venue")
            .is_some(),
        "a rationale too short discarded the first signature"
    );

    // The admitting half. Without it this test passes against a
    // `reinstate_venue` that refuses every countersignature, which is a floor
    // nobody can clear rather than a floor.
    let second =
        platform.reinstate_venue("simulated-venue", &operator("bram", now), AT_FLOOR, now)?;
    assert_eq!(second.outcome, "reinstated");
    assert_eq!(second.second_approver.as_deref(), Some("bram"));
    assert_eq!(
        second.rationale.trim().len(),
        AT_FLOOR.trim().len(),
        "the record does not carry the second signer's own text"
    );
    assert!(platform.withdrawn_venues().is_empty());
    Ok(())
}

#[test]
fn a_larger_size_pattern_journals_a_sizing_proposal_and_leaves_every_bound_where_it_was()
-> Result<()> {
    // ADR 0063's loosening direction. Ten filled buys before a tape that
    // triples: on the twin's tape every one profits on the `trade` arm and
    // profits more at twice the size, so `larger_size` wins on every fill.
    // (Until 2026-10-31 this tape *halved* and the comment said every buy
    // profited, because the twin's `ActualTrade::direction` read a buy as a
    // short.) §12.4 forbids acting on that automatically, and the only
    // consequence is a record: the proposal is journaled once, the cap on
    // the instrument stays at one, ADR 0055's number stays at one, and no
    // arming is on the record. A review that read the larger finding into
    // a bound — in either direction — fails here.
    let mut platform = platform()?;
    platform.observe(quiet_bars("AAA", 90));
    const SAMPLE: usize = 10;
    for n in 0..SAMPLE {
        fill_one(&mut platform, &format!("prop-filled-{n}"), start())?;
    }
    platform.observe(flat_bars_after("AAA", start(), 5, 300.0));
    let scoring_time = start().saturating_add(Duration::from_days(3));
    platform.run_cycle(scoring_time);
    platform.run_cycle(scoring_time);
    let fills = platform.fill_scores();
    assert_eq!(fills.len(), SAMPLE, "not every fill was priced");
    assert_eq!(
        fills.iter().filter(|score| score.larger_favoured).count(),
        SAMPLE,
        "the premise failed: a winning fill did not favour the larger size: {:?}",
        fills
            .iter()
            .map(|score| (score.smaller_favoured, score.larger_favoured))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        fills.iter().filter(|score| score.smaller_favoured).count(),
        0,
        "the premise failed: a winning fill favoured the smaller size too"
    );

    // Every bound where it was.
    assert_eq!(
        platform.sizing_cap_multiplier(object("AAA").as_str()),
        Decimal::ONE,
        "a larger-size pattern moved the weight-bound cap"
    );
    assert_eq!(
        platform.sizing_confidence(object("AAA").as_str(), scoring_time)?,
        Decimal::ONE,
        "a larger-size pattern moved sizing confidence"
    );

    // And the record: one proposal, no arming, journaled once.
    let reviewed = platform
        .replay_journal(&qip_events::EventFilter::new().topic(qip_events::Topic::SizingReviewed))?;
    assert_eq!(
        reviewed.len(),
        1,
        "the sizing review wrote {} record(s)",
        reviewed.len()
    );
    let proposal = reviewed[0]
        .decode::<qip_kernel::sizing_review::SizingProposal>()?
        .body;
    assert_eq!(proposal.object_id, "obj-AAA");
    assert_eq!(proposal.direction, "larger");
    assert_eq!(proposal.outcome, "proposed");
    assert_eq!(proposal.sample, SAMPLE);
    assert!((proposal.fraction - 1.0).abs() < f64::EPSILON);
    platform.run_cycle(scoring_time);
    let reviewed = platform
        .replay_journal(&qip_events::EventFilter::new().topic(qip_events::Topic::SizingReviewed))?;
    assert_eq!(reviewed.len(), 1, "a standing proposal was journaled again");
    Ok(())
}

// --- ADR 0055: the counterfactual record narrows sizing, never widens it ---

#[test]
fn a_persistent_pattern_of_unfavourable_declines_on_one_instrument_narrows_only_that_instruments_sizing()
-> Result<()> {
    // The failure this guards: blueprint §12.3 named it exactly —
    // "nothing consumes the findings… no sizing function is adjusted from a
    // counterfactual result." `score_declined` already prices every refused
    // path (the test above); this proves the LEARN stage's own findings now
    // reach the DECIDE stage's sizing at the seam
    // `docs/DELIVERY-STATUS.md` §11.2 already scores as production —
    // `Platform::sizing_confidence` — and reach only the instrument the
    // pattern is actually about.
    let mut platform = platform()?;
    platform.observe(quiet_bars("AAA", 90));

    // ADR 0055's `COUNTERFACTUAL_SIZING_MIN_SAMPLE`. Ten refusals on the same
    // instrument, all declined for lack of a hypothesis (`refuse_one`), which
    // says nothing yet about whether declining them was right.
    const SAMPLE: usize = 10;
    for n in 0..SAMPLE {
        refuse_one(&mut platform, &format!("prop-refused-{n}"), start())?;
    }
    assert_eq!(
        platform.declined_awaiting_score(),
        SAMPLE,
        "the premise failed: not every refusal was captured for the twin"
    );
    // Premise: before anything is scored, a fresh platform's counterfactual
    // record narrows nothing — the mechanism under test has not run yet.
    assert_eq!(
        platform.sizing_confidence(object("AAA").as_str(), start())?,
        Decimal::ONE,
        "the premise failed: sizing is already narrowed before any path is scored"
    );

    // Every refusal here is a buy, and `Platform::capture_submission` records
    // a buy against the ask (`book_side`'s own doc comment: "a buy lifts the
    // offer"), which `ActualTrade::direction` reads as the long it is
    // (`qip_twin::counterfactual`'s `Ask => 1, Bid => -1`), so the twin's
    // gross for the "trade" alternative is `(exit_price - entry_price) *
    // quantity`: a *fall* after the refusal is what makes declining the buy
    // right. The tape drops from the quiet ~100 entry to a flat 30
    // immediately after the refusal, so every one of these ten declined
    // buys should mark as correctly declined — unambiguously, because the
    // drop is seventy, not a trajectory nobody computed by hand. (Until
    // 2026-10-31 the twin read `Bid` as long, this comment documented that
    // as the convention, and the tape *rose* to 300 to match it.)
    platform.observe(flat_bars_after("AAA", start(), 5, 30.0));
    let scoring_time = start().saturating_add(Duration::from_days(3));
    // Two cycles: `COUNTERFACTUALS_PER_CYCLE` caps one LEARN pass at eight,
    // and ten declines need a second pass to drain — the same two-cycle
    // shape `declined_paths_past_the_per_cycle_cap_are_counted_as_deferred_and_priced_next_cycle`
    // above proves the cap by, reused here to reach a full sample.
    platform.run_cycle(scoring_time);
    platform.run_cycle(scoring_time);
    assert_eq!(
        platform.declined_awaiting_score(),
        0,
        "not every declined path was priced across two LEARN passes"
    );

    let scores = platform.declined_scores();
    assert_eq!(scores.len(), SAMPLE, "an unrelated path was captured too");
    let unfavourable = scores.iter().filter(|score| !score.regret).count();
    assert_eq!(
        unfavourable,
        SAMPLE,
        "the premise failed: a falling price after a declined buy did not score every path as \
         unfavourable, so the pattern below proves nothing about the discipline — regrets: {:?}",
        scores.iter().map(|s| s.regret).collect::<Vec<_>>()
    );

    // The consequence: the instrument this pattern is about is narrowed to
    // exactly ADR 0055's stated discount, never further and never less.
    let narrowed = platform.sizing_confidence(object("AAA").as_str(), scoring_time)?;
    assert_eq!(
        narrowed,
        dec!("0.5"),
        "a clear, sufficient pattern of unfavourable declines did not narrow sizing confidence \
         to the ADR 0055 discount"
    );
    assert!(
        narrowed < Decimal::ONE,
        "the discount did not narrow sizing confidence at all"
    );

    // And the instrument beside it, with no counterfactual record of its
    // own, is untouched — the finding is about this name's own proposals,
    // not a global brake on every instrument's sizing.
    assert_eq!(
        platform.sizing_confidence(object("BBB").as_str(), scoring_time)?,
        Decimal::ONE,
        "an unrelated instrument's sizing was narrowed by another instrument's record"
    );

    // --- ADR 0063: the executed-order half, on disjoint evidence ---------
    // Premise: with no fill priced, the fill-record cap is one on both names,
    // so what moves below is the fills and only the fills.
    assert_eq!(
        platform.sizing_cap_multiplier(object("AAA").as_str()),
        Decimal::ONE
    );
    assert!(platform.fill_scores().is_empty());

    // Ten filled buys on `AAA`, submitted two days in — once the tape has
    // already settled onto the flat 30 plateau, not during the drop that
    // produced it. This is deliberate: a fill whose entry and exit both sit
    // on the plateau has an *identical* twin entry and exit price, so its
    // `trade` arm's gross is exactly zero and its only regret is the
    // transaction cost the size actually taken paid — a genuine, isolated
    // cost-driven case, not the pure-adverse-price-move shape that used to
    // make `smaller_favoured` fire on any loss regardless of size (the
    // code-review finding the fix above addresses). Scored on its own,
    // later cycle so its horizon — anchored to its own later decision
    // instant — has genuinely passed.
    let fill_time = start().saturating_add(Duration::from_days(2));
    let fill_scoring_time = start().saturating_add(Duration::from_days(4));
    for n in 0..SAMPLE {
        fill_one(&mut platform, &format!("prop-filled-{n}"), fill_time)?;
    }
    assert_eq!(platform.filled_awaiting_score(), SAMPLE);
    platform.run_cycle(fill_scoring_time);
    platform.run_cycle(fill_scoring_time);
    assert_eq!(
        platform.filled_awaiting_score(),
        0,
        "not every fill was priced"
    );
    let fills = platform.fill_scores();
    assert_eq!(fills.len(), SAMPLE);
    assert_eq!(
        fills.iter().filter(|score| score.smaller_favoured).count(),
        SAMPLE,
        "the premise failed: a cost-driven fill did not favour the smaller size: {:?}",
        fills
            .iter()
            .map(|score| (score.smaller_favoured, score.larger_favoured))
            .collect::<Vec<_>>()
    );

    // The consequence: the weight-bound cap on `AAA` is ADR 0063's stated
    // multiplier, while ADR 0055's number is exactly where it was — the two
    // read disjoint evidence, and a fill record folded into
    // `counterfactual_sizing_multiplier` would move this figure.
    assert_eq!(
        platform.sizing_cap_multiplier(object("AAA").as_str()),
        dec!("0.5"),
        "a clear, sufficient pattern of smaller-favoured fills did not arm the sizing cap"
    );
    assert_eq!(
        platform.sizing_confidence(object("AAA").as_str(), scoring_time)?,
        dec!("0.5"),
        "the fill record moved the declined-path narrowing, which reads disjoint evidence"
    );
    assert_eq!(
        platform.sizing_cap_multiplier(object("BBB").as_str()),
        Decimal::ONE
    );
    assert_eq!(
        platform.sizing_confidence(object("BBB").as_str(), scoring_time)?,
        Decimal::ONE
    );
    // And the arming is on the record, once.
    let armed = platform
        .replay_journal(&qip_events::EventFilter::new().topic(qip_events::Topic::SizingReviewed))?;
    assert_eq!(
        armed.len(),
        1,
        "the cap's arming is not on the record exactly once"
    );
    platform.run_cycle(scoring_time);
    let armed = platform
        .replay_journal(&qip_events::EventFilter::new().topic(qip_events::Topic::SizingReviewed))?;
    assert_eq!(armed.len(), 1, "a standing cap was journaled again");
    Ok(())
}

// --- meta-learning: which class of claim worked, and where -------------------

#[test]
fn a_resolved_claim_is_scored_against_the_regime_it_resolved_in() -> Result<()> {
    // `qip_evolution::scoring::Scoreboard` had no caller outside its own crate
    // — the platform graded every thesis and never asked which *kinds* of
    // thesis work in which regime, which is the whole of blueprint §15.1's
    // first capability. The board is written at the one instant that fact
    // becomes known: where a claim resolves.
    let mut platform = platform()?;
    platform.observe(bars("AAA", 120));
    let first = platform.run_cycle(start());

    // Premise, twice over. A claim must have been made, and the board must be
    // empty: asserting a non-empty board at the end proves nothing if it was
    // never empty.
    assert!(
        !platform.predictions().is_empty(),
        "no claim was written, so there is nothing to resolve:\n{}",
        first.summarise()
    );
    assert!(
        platform.claim_scores().is_empty(),
        "the board holds a score before anything resolved"
    );
    let prediction = platform.predictions()[0].clone();
    let claim = prediction
        .claim
        .clone()
        .expect("a claim records what it claimed, or it cannot be graded");
    assert!(
        claim.direction != 0.0,
        "a claim naming no direction cannot be right or wrong, and is \
         deliberately not scored — this fixture must produce a directional one"
    );

    // The same swinging tape the calibration test uses: the move has to be
    // large enough that the verdict is informative either way.
    let horizon = prediction.proposition.resolves_at;
    let swings: Vec<SensedRecord> = (0..20)
        .map(|i| {
            let (open, close) = if i % 2 == 0 {
                (100.0, 150.0)
            } else {
                (150.0, 100.0)
            };
            let at = horizon.saturating_sub(Duration::from_mins((20 - i) * 60));
            hourly_bar("AAA", at, open, close)
        })
        .collect();
    platform.observe(swings);

    let second = platform.run_cycle(horizon.saturating_add(Duration::from_mins(1)));
    let learn = second.stage(Stage::Learn).expect("learn ran");
    assert!(
        learn.detail.contains("scored by regime"),
        "LEARN graded a claim and did not score it by regime: {}",
        learn.detail
    );

    // Keyed on the claim's *class*, not its hypothesis id. A hypothesis
    // resolves once and never recurs, so a board keyed on it would hold one
    // observation per cell for ever and could never leave its prior — a
    // meta-learner that learns nothing. The class is what recurs.
    let scores = platform.claim_scores().scores_of(&claim.class);
    assert_eq!(
        scores.len(),
        1,
        "the resolved claim's class carries no score: subjects are {:?}",
        platform.claim_scores().subjects()
    );
    let score = &scores[0];
    // The context is the regime the claim resolved in, both axes together: a
    // claim that works in a calm trend and fails in a volatile one is exactly
    // the conditional fact the board exists to keep.
    assert!(
        score.context().contains('/'),
        "the context {:?} does not carry both regime axes",
        score.context()
    );
    // And one observation is not evidence. The band says so in words rather
    // than leaving a reader to notice the count.
    assert_eq!(
        score.band(),
        qip_evolution::scoring::ScoreBand::Unproven,
        "a single resolution produced a score above `Unproven`: {}",
        score.summarise()
    );
    Ok(())
}

#[test]
fn counterfactual_outcomes_are_journaled_for_reproducibility() -> Result<()> {
    // AMBIENT-012: Individual counterfactual outcomes (DeclinedScore and
    // FillScore records) are journaled so they can be reproduced from the
    // event log. The journal captures the outcomes known at each cycle,
    // bounded by a 256-entry history.
    //
    // Mutation verified: removing the line that populates fill_outcomes in the
    // journal causes this test to fail with the assertion that fill_outcomes is
    // not empty, confirming the implementation is necessary.
    let mut platform = platform()?;
    let tape = quiet_bars("AAA", 100);
    platform.observe(tape);

    // Set up a filled order so there are fill scores to journal
    const FILLS: usize = 3;
    for n in 0..FILLS {
        fill_one(&mut platform, &format!("prop-filled-{n}"), start())?;
    }
    assert_eq!(platform.filled_awaiting_score(), FILLS);

    // Run a cycle to score the fills and journal the outcomes
    let scoring_time = start().saturating_add(Duration::from_days(3));
    platform.observe(flat_bars_after("AAA", start(), 5, 100.0));
    platform.run_cycle(scoring_time);

    // Access the journal and verify that fill_outcomes are present
    let entries = platform.journal_entries()?;
    assert!(
        !entries.is_empty(),
        "at least one cycle should be journaled"
    );

    // The journal entry should contain fill_outcomes
    let journal = &entries.last().expect("last entry exists").counterfactuals;
    assert!(
        journal.is_some(),
        "the cycle with fill scores should journal counterfactual outcomes"
    );

    let counterfactual = journal.as_ref().expect("journal exists");
    assert!(
        !counterfactual.fill_outcomes.is_empty(),
        "fill_outcomes should be populated when fills are scored"
    );
    assert_eq!(
        counterfactual.fill_outcomes.len(),
        FILLS,
        "all fill scores should be journaled"
    );

    // Verify each fill outcome record has the expected structure
    for outcome in &counterfactual.fill_outcomes {
        assert!(
            !outcome.order_id.as_str().is_empty(),
            "each fill outcome must have an order_id"
        );
        assert!(
            !outcome.venue.is_empty(),
            "each fill outcome must have a venue"
        );
    }

    Ok(())
}

/// Per-horizon calibration metrics (Brier score and evaluation count) are
/// recorded with the horizon label for each resolved thesis.
///
/// This test prevents regression where per-horizon metrics are silently dropped
/// or recorded without the horizon discriminator, making per-horizon calibration
/// tracking invisible to operators.
#[test]
fn per_horizon_brier_scores_are_recorded_with_horizon_label() -> Result<()> {
    let mut platform = platform()?;
    platform.observe(bars("AAA", 120));
    let _first = platform.run_cycle(start());

    // Premise: the first cycle produces claims; collect them for verification.
    assert!(
        !platform.predictions().is_empty(),
        "no claims were generated"
    );

    // Get the claim that will be resolved, and track its horizon for verification.
    let prediction = platform.predictions()[0].clone();
    let claim = prediction
        .claim
        .clone()
        .expect("a claim records its resolution time");
    let horizon = prediction.proposition.resolves_at.since(claim.formed_at);

    // Move time past the horizon with significant price movement so the verdict is
    // informative (not inconclusive due to quiet tape).
    let horizon_resolution = prediction
        .proposition
        .resolves_at
        .saturating_add(Duration::from_mins(1));
    let swings: Vec<SensedRecord> = (0..20)
        .map(|i| {
            let (open, close) = if i % 2 == 0 {
                (100.0, 150.0)
            } else {
                (150.0, 100.0)
            };
            let at = horizon_resolution.saturating_sub(Duration::from_mins((20 - i) * 60));
            hourly_bar("AAA", at, open, close)
        })
        .collect();
    platform.observe(swings);

    // Run the cycle after the horizon passes, which should trigger grading.
    let _ = platform.run_cycle(horizon_resolution);

    // Verify per-horizon metrics are recorded with the horizon label.
    let snapshot = recorded(&platform);

    // The label is the horizon's fixed bucket, never the duration itself: a
    // label built from a runtime value minted one series per distinct
    // horizon (W0.8). The old form, `format!("{}s", secs)`, must no longer
    // be recorded at all.
    let horizon_label = qip_kernel::confidence::HorizonBucket::of(horizon)
        .as_str()
        .to_string();
    let unbounded = format!("{}s", horizon.as_secs_f64() as i64);
    assert!(
        snapshot
            .gauge(
                names::BELIEF_BRIER_SCORE_BY_HORIZON,
                &labels([("horizon", &unbounded)]),
            )
            .is_none(),
        "the per-horizon series is still labelled by a runtime duration ({unbounded})"
    );

    // Check that per-horizon Brier score is recorded.
    let brier = snapshot.gauge(
        names::BELIEF_BRIER_SCORE_BY_HORIZON,
        &labels([("horizon", &horizon_label)]),
    );
    assert!(
        brier.is_some(),
        "per-horizon Brier score not recorded for horizon label '{}'",
        horizon_label
    );

    // Check that per-horizon evaluation count is recorded.
    let eval_count = snapshot.gauge(
        names::BELIEF_EVALUATIONS_BY_HORIZON,
        &labels([("horizon", &horizon_label)]),
    );
    assert!(
        eval_count.is_some(),
        "per-horizon evaluation count not recorded for horizon label '{}'",
        horizon_label
    );

    Ok(())
}

// --- CAPITAL-036: shadow portfolios run counterfactual allocations -----------

#[test]
fn shadow_portfolios_hold_alternate_sizes_and_rejected_opportunities() -> Result<()> {
    use qip_contracts::action::{ShadowPortfolio, ShadowRecord};

    let mut portfolio = ShadowPortfolio::new("alloc-001".to_string());

    assert!(
        !portfolio.is_complete(),
        "a new portfolio with no shadows should not be complete"
    );
    assert_eq!(portfolio.size_alternatives.len(), 0);
    assert_eq!(portfolio.rejected_opportunities.len(), 0);

    portfolio.add_size_alternative(ShadowRecord::new(
        "opp-smaller".to_string(),
        "AAA".to_string(),
    ));

    assert!(
        !portfolio.is_complete(),
        "portfolio with only size alternatives should not be complete"
    );
    assert_eq!(portfolio.size_alternatives.len(), 1);

    portfolio.add_rejected_opportunity(ShadowRecord::new(
        "opp-declined".to_string(),
        "BBB".to_string(),
    ));

    assert!(
        portfolio.is_complete(),
        "portfolio with at least one of each shadow type should be complete"
    );
    assert_eq!(portfolio.size_alternatives.len(), 1);
    assert_eq!(portfolio.rejected_opportunities.len(), 1);

    Ok(())
}

#[test]
fn one_allocation_yields_at_least_one_alternate_size_and_one_rejected_opportunity_shadow()
-> Result<()> {
    use qip_contracts::action::{ShadowPortfolio, ShadowRecord};

    let mut platform = platform()?;
    // A quiet tape at 100 before the refusal and a rising one after it, so
    // the declined buy is a regret — the shadow this test needs. Until
    // 2026-10-31 the tape before was `bars`, which ends near 109 after its
    // jump, so the twin entered high and exited on the 101-105 that follows:
    // a fall, which only read as a regret because the twin settled a buy as
    // a short. The premise is asserted below rather than inherited.
    platform.observe(quiet_bars("AAA", 90));

    let order_id = refuse_one(&mut platform, "prop-test", start())?;

    platform.observe(bars_after("AAA", start(), 5));
    platform.run_cycle(start().saturating_add(Duration::from_days(3)));

    let declined_scores = platform.declined_scores();
    assert!(
        !declined_scores.is_empty(),
        "at least one order should have been declined and scored"
    );
    assert!(
        declined_scores.iter().any(|score| score.regret),
        "the premise failed: a declined buy on a rising tape scored as no regret: {declined_scores:?}"
    );

    for score in declined_scores {
        assert!(
            score.alternatives > 0,
            "each scored path should have generated alternatives"
        );
    }

    let mut portfolio = ShadowPortfolio::new(order_id.to_string());

    for score in declined_scores {
        if score.regret {
            portfolio.add_rejected_opportunity(ShadowRecord::new(
                score.order_id.to_string(),
                score.object_id.to_string(),
            ));
        }
        if score.alternatives > 1 {
            portfolio.add_size_alternative(ShadowRecord::new(
                score.order_id.to_string(),
                format!("alt-{}", score.object_id),
            ));
        }
    }

    assert!(
        portfolio.is_complete(),
        "a declined allocation should generate both size and opportunity shadows"
    );

    Ok(())
}

// --- admission: received before it happened (ADR 0132, R12-TICK-2053) -----

/// The centre holds every sensed record to the one admission rule by the
/// times the record carries: a tick captured before the instant it says it
/// happened was knowable before it was true, so it reaches no series and is
/// reported as a capture problem rather than absorbed. The same tick with
/// its capture at or after its instant is absorbed. Mutation: drop the
/// `Admission::check_order` arm in `Platform::absorb_records` and the
/// contaminated tick is absorbed, moving the close feature.
#[test]
fn a_tick_captured_before_it_happened_is_refused_at_admission_and_reported() -> Result<()> {
    let mut platform = platform()?;
    let at = start().saturating_add(Duration::from_secs(60));

    let absorbed = platform.observe(vec![late_tick("AAA", at, Duration::from_secs(-5), "123")]);
    assert_eq!(
        absorbed, 0,
        "a tick received before it happened was absorbed"
    );
    let report = platform.run_cycle(at);
    let problems: Vec<&String> = report
        .stages
        .iter()
        .flat_map(|stage| stage.problems.iter())
        .collect();
    assert!(
        problems
            .iter()
            .any(|problem| problem.contains("received before it happened")),
        "the refusal was not reported as a capture problem: {problems:?}"
    );

    // The same tick, captured five seconds after it happened: absorbed.
    let later = at.saturating_add(Duration::from_secs(120));
    let absorbed = platform.observe(vec![late_tick("AAA", later, Duration::from_secs(5), "123")]);
    assert_eq!(absorbed, 1, "an ordinary late tick was refused");
    let report = platform.run_cycle(later.saturating_add(Duration::from_secs(10)));
    assert!(
        !report
            .stages
            .iter()
            .flat_map(|stage| stage.problems.iter())
            .any(|problem| problem.contains("received before it happened")),
        "an ordinary tick was reported as received before it happened"
    );
    Ok(())
}

// --- publication delay and the decision-time read (R12-TICK-2087) ----------

fn late_tick(symbol: &str, at: Timestamp, late_by: Duration, price: &str) -> SensedRecord {
    SensedRecord::Tick(Tick {
        object_id: object(symbol),
        venue: "XNYS".to_string(),
        at,
        capture_time: at.saturating_add(late_by),
        sequence: None,
        price: Decimal::parse(price).expect("a price"),
        volume: dec!("100"),
        quality: DataQuality::clean(),
    })
}

/// R12-TICK-2087, first half. A tick is knowable here only once the feed
/// delivered it, and a read at a decision instant between the two must not
/// see it: that is the feed-arrival delay, and reading through it is
/// point-in-time leakage of exactly that length. The failure this guards
/// happened: `capture_time` was optional until 2026-10-11 and the kernel
/// filed a record with none as knowable the moment it happened.
///
/// Mutation: in `Platform::observe`'s `SensedRecord::Tick` arm use
/// `tick.at` as `known_at` — the read at the decision instant then returns
/// the tick and the second assertion fails.
#[test]
fn a_read_at_decision_time_returns_only_records_with_known_at_at_or_before_it() -> Result<()> {
    let mut platform = platform()?;
    let happened = start();
    let late_by = Duration::from_mins(2);
    let decided = happened.saturating_add(Duration::from_mins(1));
    let arrived = happened.saturating_add(late_by);
    assert_eq!(
        platform.observe(vec![late_tick("AAA", happened, late_by, "101.5")]),
        1,
        "the premise: the tick was absorbed"
    );
    let world = platform.world();
    let features = world.features();
    let once_arrived = features
        .value_as_of("close", object("AAA").as_str(), arrived, arrived)
        .expect("the premise: once the tick has arrived, a read sees it");
    assert!((once_arrived.value - 101.5).abs() < f64::EPSILON);

    // Decided after the tick happened and before it arrived: not visible.
    assert!(
        features
            .value_as_of("close", object("AAA").as_str(), decided, decided)
            .is_none(),
        "a read at the decision instant saw a tick the feed had not yet delivered"
    );
    Ok(())
}

/// R12-TICK-2087, second half. The delay each source shows is calibrated
/// from what it delivered, and the SIMULATE stage's capacity probe runs
/// behind the slowest one — reported off the simulator's own applied
/// conditions, not off the schedule that was asked for.
///
/// Mutation: drop the `with_conditions` call in `capacity_probe` — the probe
/// reports no `delayed_feed` condition and the last assertion fails.
/// Mutation: drop `observe_publication_delay` from the `Tick` arm — the
/// calibration premise fails.
#[test]
fn a_sources_publication_delay_is_calibrated_from_its_ticks_and_the_capacity_probe_runs_behind_it()
-> Result<()> {
    let mut platform = platform()?;
    assert!(platform.publication_delays().is_empty());
    assert_eq!(platform.calibrated_feed_delay(), Duration::ZERO);
    platform.observe(bars("AAA", 120));
    for (minutes_ago, late_by) in [(30, 1), (20, 3), (10, 2)] {
        let at = start().saturating_sub(Duration::from_mins(minutes_ago));
        platform.observe(vec![late_tick(
            "AAA",
            at,
            Duration::from_mins(late_by),
            "100",
        )]);
    }
    let delay = platform
        .publication_delays()
        .get("XNYS")
        .expect("the premise: the source was calibrated");
    assert_eq!(delay.observations(), 3);
    assert_eq!(delay.mean(), Duration::from_mins(2));
    assert_eq!(delay.max(), Duration::from_mins(3));
    assert_eq!(platform.calibrated_feed_delay(), Duration::from_mins(2));

    let report = platform.run_cycle(start());
    let simulate = report.stage(Stage::Simulate).expect("simulate ran");
    assert!(
        simulate.detail.contains("capacity probe"),
        "the premise: the probe ran: {}",
        simulate.detail
    );
    assert!(
        simulate
            .detail
            .contains("behind a 120.000s calibrated feed delay"),
        "the probe did not run behind the calibrated delay: {}",
        simulate.detail
    );
    assert!(
        simulate.detail.contains("delayed_feed"),
        "the simulator did not apply the feed delay to the probe's arrival: {}",
        simulate.detail
    );
    Ok(())
}

// --- R12-RES-7104: a persistently wrong twin narrows the venue's capital ---

/// A platform whose only limit is the shipped misfit-venue cap, on a book
/// small enough that three 70,000 fills sit under it (21%) and a fourth
/// would not (28%), whatever else the shipped set says.
fn platform_under_the_misfit_cap() -> Result<Platform> {
    let shipped = LimitSet::conservative_default()
        .limits
        .into_iter()
        .find(|limit| limit.name == "twin-misfit-venue-gross")
        .expect("the shipped set carries the misfit-venue cap");
    let config = PlatformConfig::default().with_initial_equity(dec!("1000000"));
    let (context, _clock) = Context::deterministic(start(), config.seed);
    Platform::new(
        config,
        context,
        Telemetry::silent(),
        universe(),
        LimitSet::new("misfit-only").with(shipped),
    )
}

const MISFIT_VENUE: &str = "simulated-venue";

fn teach_the_twin_it_is_wrong(platform: &mut Platform, observations: usize) {
    for _ in 0..observations {
        platform
            .fill_calibration_mut()
            .observe(MISFIT_VENUE, -300.0)
            .expect("a finite error is observed");
    }
}

fn fourth_buy(platform: &mut Platform) -> Result<()> {
    for n in 0..3 {
        fill_one(platform, &format!("prop-misfit-{n}"), start())?;
    }
    let order = platform.order_from(
        object("AAA"),
        Side::Buy,
        dec!("700"),
        dec!("100"),
        "prop-misfit-3",
        vec!["hyp-prop-misfit-3".to_string()],
        start(),
    );
    platform.submit_order(order, start()).map(|_| ())
}

/// Mutation: make `twin_misfit` always false, delete the axis insertion in
/// the submit path, or delete `with_twin_misfit` from `risk_state_from`.
#[test]
fn a_venue_whose_twin_is_persistently_wrong_is_narrowed_to_a_quarter_of_equity() -> Result<()> {
    let mut platform = platform_under_the_misfit_cap()?;
    teach_the_twin_it_is_wrong(&mut platform, 10);
    assert!(
        platform.twin_misfit(MISFIT_VENUE),
        "premise: the twin is wrong"
    );
    let error = fourth_buy(&mut platform)
        .expect_err("a fourth fill took a misfit venue past a quarter of equity");
    assert!(
        error.message().contains("twin-misfit-venue-gross"),
        "refused for another reason: {}",
        error.message()
    );
    // Narrowing is not withdrawal: the venue stays in service.
    assert!(platform.withdrawn_venues().is_empty());
    Ok(())
}

#[test]
fn the_same_book_at_a_venue_the_twin_has_not_mispriced_is_admitted() -> Result<()> {
    let mut platform = platform_under_the_misfit_cap()?;
    assert!(
        !platform.twin_misfit(MISFIT_VENUE),
        "premise: no error observed"
    );
    fourth_buy(&mut platform)?;
    // And too few observations are not a trend, however large the error.
    teach_the_twin_it_is_wrong(&mut platform, 7);
    assert!(!platform.twin_misfit(MISFIT_VENUE));
    fill_one(&mut platform, "prop-misfit-5", start())?;
    Ok(())
}

/// R12-RES-7104 read through R12-TICK-2080 (ADR 0450): a twin wrong only
/// about size — no spread error, every basis point of it in the impact
/// slope — is a misfit twin, and narrows the venue like one. Before ADR 0450
/// `twin_misfit` read `bias_bps` alone and this twin passed as right.
///
/// Mutation: make `twin_misfit` read `calibration.bias_bps.abs()` instead of
/// `correction_bps()` — the premise holds and the misfit assertion fails.
#[test]
fn a_twin_wrong_only_about_size_is_a_misfit_twin() -> Result<()> {
    let mut platform = platform_under_the_misfit_cap()?;
    let base = qip_simulation_engine::costs::CostModel::liquid_equity();
    let units = [0.5_f64, 1.0, 1.5, 2.0];
    for round in 0..12 {
        let unit = units[round % units.len()];
        platform.fill_calibration_mut().observe_cost(
            MISFIT_VENUE,
            &base,
            -100.0 * unit,
            Some(unit),
        )?;
    }
    let calibration = platform
        .fill_calibration()
        .venue(MISFIT_VENUE)
        .expect("calibrated")
        .clone();
    assert!(
        calibration.bias_bps.abs() < qip_kernel::platform::TWIN_MISFIT_BIAS_BPS,
        "premise: the spread alone does not read as misfit, {}",
        calibration.bias_bps
    );
    assert!(
        platform.twin_misfit(MISFIT_VENUE),
        "a twin wrong by {} bps at the venue's own size was not read as misfit",
        calibration.correction_bps()
    );
    Ok(())
}

// --- R12-RISK-4096: a short with no known borrow is refused ----------------

fn sell(platform: &mut Platform, quantity: Decimal, tag: &str, at: Timestamp) -> Result<()> {
    let order = platform.order_from(
        object("AAA"),
        Side::Sell,
        quantity,
        dec!("100"),
        tag,
        vec![format!("hyp-{tag}")],
        at,
    );
    platform.submit_order(order, at).map(|_| ())
}

/// Mutation: make `short_without_borrow` return `None` when no reading
/// exists, or compare `available` with `>` instead of `<`.
#[test]
fn a_short_nobody_has_said_is_borrowable_is_refused_and_a_covered_one_is_admitted() -> Result<()> {
    let mut platform = platform()?;
    // Premise: selling what the book holds is not a short and needs no
    // borrow, so the refusals below are the borrow rule's.
    fill_one(&mut platform, "prop-borrow-long", start())?;
    sell(&mut platform, dec!("100"), "prop-borrow-close", start())?;

    let error = sell(&mut platform, dec!("2000"), "prop-borrow-none", start())
        .expect_err("a short with no borrow reading was admitted");
    assert!(
        error.message().contains("no borrow availability"),
        "{}",
        error.message()
    );

    // A reading smaller than the shorted quantity is not enough.
    platform.observe_borrow("obj-AAA", dec!("99"), start(), start())?;
    let error = sell(&mut platform, dec!("2000"), "prop-borrow-small", start())
        .expect_err("a short beyond the available borrow was admitted");
    assert!(error.message().contains("only 99"), "{}", error.message());

    // A stale reading is no reading.
    let later = start().saturating_add(Duration::from_days(3));
    let error = sell(&mut platform, dec!("2000"), "prop-borrow-stale", later)
        .expect_err("a short against a stale reading was admitted");
    assert!(
        error.message().contains("older than"),
        "{}",
        error.message()
    );

    // A fresh reading that covers it admits.
    platform.observe_borrow("obj-AAA", dec!("10000"), later, later)?;
    sell(&mut platform, dec!("2000"), "prop-borrow-covered", later)?;
    Ok(())
}

#[test]
fn borrow_availability_that_is_negative_or_from_the_future_is_refused() -> Result<()> {
    let mut platform = platform()?;
    assert!(
        platform
            .observe_borrow("obj-AAA", dec!("-1"), start(), start())
            .is_err()
    );
    assert!(
        platform
            .observe_borrow(
                "obj-AAA",
                dec!("1"),
                start().saturating_add(Duration::from_days(1)),
                start()
            )
            .is_err()
    );
    Ok(())
}

/// R12-WORLD-1156, "hypothesis generation": on the default composition
/// (`Platform::new` with `PlatformConfig::default()`), a sensed tape whose
/// last bars jump leaves REASON with a hypothesis recorded as a falsifiable
/// claim. That is a hypothesis id, a proposition that resolves after the
/// cycle, and the confidence it was made at. A cycle with nothing sensed forms
/// none, which is the premise that the tape and not the composition made it.
///
/// Mutation: in `Platform::keep_prediction`, drop the push -- the sensed cycle
/// then records no hypothesis and the assertion fails.
#[test]
fn reason_forms_a_hypothesis_from_a_sensed_anomaly_on_the_default_composition() -> Result<()> {
    let mut quiet = platform()?;
    quiet.run_cycle(start());
    assert!(
        quiet.predictions().is_empty(),
        "premise: a cycle with nothing sensed formed a hypothesis"
    );

    let mut platform = platform()?;
    platform.observe(bars("AAA", 120));
    let report = platform.run_cycle(start());
    assert!(report.stage(Stage::Reason).is_some(), "REASON ran");
    let formed = platform.predictions();
    assert!(
        !formed.is_empty(),
        "REASON formed no hypothesis from a sensed anomaly:\n{}",
        report.summarise()
    );
    for prediction in formed {
        assert!(
            !prediction.hypothesis.trim().is_empty(),
            "an unnamed hypothesis"
        );
        assert!(
            prediction.proposition.resolves_at > start(),
            "a claim already resolved"
        );
        let claim = prediction
            .claim
            .as_ref()
            .expect("a hypothesis is recorded with the confidence it was made at");
        assert!((0.0..=1.0).contains(&claim.confidence));
    }
    Ok(())
}

/// R12-WORLD-1156, "uncertainty": a resolved prediction updates the
/// calibration report the platform measures its own confidence by. Before
/// anything resolves there is no report; once the claim's horizon passes on a
/// move large enough to grade it, the report exists, counts the evaluation,
/// and carries a Brier score in `[0, 1]`.
///
/// Mutation: in `Platform::learn_from`, which `calibrate_resolved` reaches,
/// never store the report (`last_calibration`) -- the platform then reports
/// none after the resolution.
#[test]
fn a_resolved_prediction_updates_the_calibration_report() -> Result<()> {
    let mut platform = platform()?;
    platform.observe(bars("AAA", 120));
    platform.run_cycle(start());
    let horizon = platform
        .predictions()
        .first()
        .map(|p| p.proposition.resolves_at)
        .expect("premise: the first cycle made a claim");
    assert!(
        platform.calibration().is_none(),
        "premise: nothing calibrated yet"
    );

    let swings: Vec<SensedRecord> = (0..20)
        .map(|i| {
            let (open, close) = if i % 2 == 0 {
                (100.0, 150.0)
            } else {
                (150.0, 100.0)
            };
            hourly_bar(
                "AAA",
                horizon.saturating_sub(Duration::from_mins((20 - i) * 60)),
                open,
                close,
            )
        })
        .collect();
    platform.observe(swings);
    platform.run_cycle(horizon.saturating_add(Duration::from_mins(1)));
    let calibration = platform
        .calibration()
        .expect("a resolved prediction updates the calibration report");
    assert!(calibration.evaluated >= 1, "{calibration:?}");
    assert!(
        (0.0..=1.0).contains(&calibration.brier_score),
        "{calibration:?}"
    );
    Ok(())
}

// --- the historical universe (R12-TICK-2090) --------------------------------

fn members_as_of(platform: &Platform, at: Timestamp) -> Vec<String> {
    platform
        .universe_history()
        .members_as_of(at)
        .iter()
        .map(|listing| listing.object_id.as_str().to_string())
        .collect()
}

/// R12-REASON-3013, ADR 0458: a corporate action the tape announces reaches
/// the slot the Company/Fundamental Brain reads at the next REASON, and a
/// platform no corporate-action feed has reached says so rather than
/// reporting an empty calendar.
///
/// Mutations: stop `stage_reason` calling `brief_the_desk_on_company` — the
/// slot stays unobserved after the cycle; drop the `corporate_actions_seen`
/// write in `queue_corporate_action` — the action is held but the slot reads
/// as having no source.
#[test]
fn an_announced_corporate_action_reaches_the_company_fundamental_brains_slot() -> Result<()> {
    let mut platform = platform()?;
    let report = platform.run_cycle(start());
    assert!(report.traversed_every_stage(), "{}", report.summarise());
    {
        let view = platform.desk_company_view();
        assert!(
            !view.corporate_actions_observed,
            "no feed has delivered a corporate action, so the slot has no source"
        );
        assert!(view.corporate_actions.is_empty());
    }
    let absorbed = platform.observe(vec![SensedRecord::CorporateAction(Box::new(
        CorporateAction {
            object_id: object("AAA"),
            ex_date: start().saturating_add(Duration::from_days(30)),
            record_date: None,
            payment_date: None,
            kind: CorporateActionKind::CashDividend {
                amount: dec!("0.5"),
            },
            announced_at: start(),
        },
    ))]);
    assert_eq!(absorbed, 1, "premise: the action was absorbed");
    let report = platform.run_cycle(start().saturating_add(Duration::from_secs(60)));
    assert!(report.traversed_every_stage(), "{}", report.summarise());
    let view = platform.desk_company_view();
    assert!(
        view.corporate_actions_observed,
        "REASON did not brief the desk on the company"
    );
    assert_eq!(
        view.corporate_actions.len(),
        1,
        "{:?}",
        view.corporate_actions
    );
    assert_eq!(view.corporate_actions[0].object_id, object("AAA"));
    Ok(())
}

/// R12-TICK-2090: the platform keeps the universe that existed. A delisting
/// announced on the tape ends the name's membership at its ex-date and not
/// before, so a backtest as of a date before the ex-date still holds it; a
/// renaming opens a new symbol era at its ex-date; and a venue the platform
/// withdraws on feasibility evidence is an outage in the history from the
/// withdrawal on, which is what a backtest across that window reports.
///
/// Mutations: drop the `delist` call in `queue_corporate_action` and the
/// membership after the ex-date still names BBB; drop the `open_outage` call
/// in `withdraw_venue` and the outage query comes back empty.
#[test]
fn a_delisting_on_the_tape_ends_membership_at_its_ex_date_and_a_withdrawn_venue_is_an_outage()
-> Result<()> {
    let mut platform = platform()?;
    let ex = start().saturating_add(Duration::from_days(3));
    assert_eq!(
        members_as_of(&platform, start()),
        vec!["obj-AAA".to_string(), "obj-BBB".to_string()],
        "the premise: every assembled instrument is listed from the assembly instant"
    );

    let absorbed = platform.observe(vec![
        SensedRecord::CorporateAction(Box::new(CorporateAction {
            object_id: object("BBB"),
            ex_date: ex,
            record_date: None,
            payment_date: None,
            kind: CorporateActionKind::Delisting {
                reason: "the product failed".to_string(),
            },
            announced_at: start(),
        })),
        SensedRecord::CorporateAction(Box::new(CorporateAction {
            object_id: object("AAA"),
            ex_date: ex,
            record_date: None,
            payment_date: None,
            kind: CorporateActionKind::Renamed {
                new_symbol: "AAX".to_string(),
            },
            announced_at: start(),
        })),
    ]);
    assert_eq!(absorbed, 2, "the premise: both actions were absorbed");
    assert_eq!(
        members_as_of(&platform, ex.saturating_sub(Duration::from_secs(1))),
        vec!["obj-AAA".to_string(), "obj-BBB".to_string()],
        "a delisting announced early must not end membership before its ex-date"
    );
    assert_eq!(
        members_as_of(&platform, ex),
        vec!["obj-AAA".to_string()],
        "the delisted name is still a member at its ex-date"
    );
    assert_eq!(
        platform
            .universe_history()
            .resolve("AAX", ex)
            .map(|id| id.as_str().to_string()),
        Some("obj-AAA".to_string()),
        "the new symbol does not resolve from its ex-date"
    );
    assert!(
        platform
            .universe_history()
            .resolve("AAX", start())
            .is_none(),
        "the new symbol resolved before it existed"
    );

    // The venue outage: nothing is out until the desk venue is withdrawn.
    assert!(
        platform
            .universe_history()
            .outages_overlapping("simulated-venue", start(), Timestamp::MAX)
            .is_empty(),
        "the premise: no outage before the withdrawal"
    );
    withdraw_the_desk_venue(&mut platform)?;
    let outages = platform.universe_history().outages_overlapping(
        "simulated-venue",
        start(),
        start().saturating_add(Duration::from_secs(1)),
    );
    assert_eq!(
        outages.len(),
        1,
        "the withdrawal did not open an outage: {outages:?}"
    );
    assert_eq!(outages[0].from, start());
    assert_eq!(
        outages[0].until,
        Timestamp::MAX,
        "an outage nobody has reinstated is open"
    );
    assert!(
        outages[0].reason.contains("feasibility evidence"),
        "{}",
        outages[0].reason
    );
    Ok(())
}

/// R12-TICK-2090, ADR 0446: a failure on the tape ends the name's listing
/// *as a failure*, kept for the dates it traded, and a spinoff lists its
/// spun entity from the ex-date with the parent it left. Re-fed, neither is
/// recorded twice. Mutations: drop the `Failed` arm in
/// `queue_corporate_action` (the failure is filed as a plain delisting via
/// `is_terminal`, and `failed()` is empty); drop the `Spinoff` arm (the spun
/// entity is never listed).
#[test]
fn a_failure_on_the_tape_is_kept_as_a_failure_and_a_spinoff_lists_its_spun_entity() -> Result<()> {
    let mut platform = platform()?;
    let ex = start().saturating_add(Duration::from_days(3));
    let actions = || {
        vec![
            SensedRecord::CorporateAction(Box::new(CorporateAction {
                object_id: object("BBB"),
                ex_date: ex,
                record_date: None,
                payment_date: None,
                kind: CorporateActionKind::Failed {
                    reason: "the fund was wound up".to_string(),
                },
                announced_at: start(),
            })),
            SensedRecord::CorporateAction(Box::new(CorporateAction {
                object_id: object("AAA"),
                ex_date: ex,
                record_date: None,
                payment_date: None,
                kind: CorporateActionKind::Spinoff {
                    spun_entity: "obj-CCC".to_string(),
                    value_fraction: 0.2,
                },
                announced_at: start(),
            })),
        ]
    };
    assert!(
        platform.universe_history().failed().is_empty(),
        "the premise: nothing has failed"
    );
    assert_eq!(platform.observe(actions()), 2, "the premise: both absorbed");

    let failed = platform.universe_history().failed();
    assert_eq!(
        failed.len(),
        1,
        "the failure was not kept as one: {failed:?}"
    );
    assert_eq!(failed[0].object_id.as_str(), "obj-BBB");
    assert_eq!(failed[0].delisted_at, Some(ex));
    assert_eq!(
        members_as_of(&platform, ex.saturating_sub(Duration::from_secs(1))),
        vec!["obj-AAA".to_string(), "obj-BBB".to_string()],
        "a failed product is a member on the dates it traded, and the spun entity is not yet"
    );
    assert_eq!(
        members_as_of(&platform, ex),
        vec!["obj-AAA".to_string(), "obj-CCC".to_string()],
        "from the ex-date the failed name is gone and the spun entity is listed"
    );
    assert_eq!(
        platform
            .universe_history()
            .listing(&ObjectId::from_string("obj-CCC"))
            .and_then(|listing| listing.spun_off_from.clone())
            .map(|parent| parent.as_str().to_string()),
        Some("obj-AAA".to_string())
    );

    // Re-fed: the idempotency key drops both, and nothing is listed or
    // failed twice.
    let _ = platform.observe(actions());
    assert_eq!(platform.universe_history().failed().len(), 1);
    assert_eq!(members_as_of(&platform, ex).len(), 2);
    Ok(())
}

// --- the fill's participation reaches the twin's calibration (R12-TICK-2080)

/// A tape that moves: each day's bar opens at 100 and closes 1.26 percent
/// away, alternately up and down, on `volume` shares, so the twin's
/// liquidity estimate has a volatility near the cost model's reference and
/// a mean volume an order of a few hundred shares is a real share of.
fn volatile_bars(symbol: &str, count: usize, volume: Decimal) -> Vec<SensedRecord> {
    (0..count)
        .map(|i| {
            let step = if i % 2 == 0 { 1.0126 } else { 1.0 / 1.0126 };
            let at = start().saturating_sub(Duration::from_days((count - i) as i64));
            match bar(symbol, at, 100.0, 100.0 * step) {
                SensedRecord::Bar(mut bar) => {
                    bar.volume = volume;
                    SensedRecord::Bar(bar)
                }
                _ => unreachable!("bar produces a bar"),
            }
        })
        .collect()
}

/// R12-TICK-2080's bar, on the platform's own simulated venue: after fills
/// whose cost the twin gets systematically wrong, the twin's spread and
/// impact parameters converge on what the venue actually charges.
///
/// The desk's venue charges a three basis-point half-spread and one of
/// commission, and no impact at all — the kernel supplies it no liquidity
/// statistics, so its square-root term is zero (`SimulatedBroker::fill_price`).
/// The twin's base model charges a 2.5 bp half-spread, one of commission and
/// a 40 bp impact coefficient. Sixteen fills of four sizes on a tape with a
/// volatility near the reference must therefore move the twin to a 3 bp
/// half-spread and an impact coefficient near zero: the simulator's true
/// values, reached from the twin's own impact units.
///
/// Mutation: make `observe_cost` return before updating anything (freeze
/// the parameters) — the coefficient stays at 40 and the spread at 2.5.
/// Mutation: fit the slope on `sqrt(participation)` without the volatility
/// scale — at this tape's scale the fit still lands, so the guard on the
/// unit is `qip-simulation-engine`'s
/// `the_impact_unit_times_the_coefficient_is_the_impact_the_model_charges`.
#[test]
fn after_fills_with_systematic_cost_error_the_twins_spread_and_impact_converge_on_the_venues_true_values()
-> Result<()> {
    let mut platform = platform()?;
    let mut tape = volatile_bars("AAA", 90, dec!("10000"));
    platform.observe(std::mem::take(&mut tape));
    let sizes = [dec!("100"), dec!("300"), dec!("600"), dec!("1000")];
    let mut submitted = 0;
    for round in 0..4 {
        for (n, quantity) in sizes.iter().enumerate() {
            let fills_before = platform.orders().fills().len();
            let order = platform.order_from(
                object("AAA"),
                Side::Buy,
                *quantity,
                dec!("100"),
                &format!("prop-converge-{round}-{n}"),
                vec![format!("hyp-converge-{round}-{n}")],
                start(),
            );
            platform.submit_order(order, start())?;
            if platform.orders().fills().len() > fills_before {
                submitted += 1;
            }
        }
    }
    assert!(
        submitted >= 12,
        "premise: the venue filled the sizes, {submitted}"
    );
    platform.observe(flat_bars_after("AAA", start(), 5, 100.0));
    let scoring_time = start().saturating_add(Duration::from_days(3));
    for _ in 0..4 {
        platform.run_cycle(scoring_time);
    }
    let venue = platform.desk_venue().to_string();
    let calibration = platform
        .fill_calibration()
        .venue(&venue)
        .expect("the scored fills calibrated the venue")
        .clone();
    assert_eq!(
        calibration.participation_observations, calibration.observations,
        "every fill reached the calibration with its impact unit"
    );
    assert!(
        calibration.observations >= 12,
        "premise: the fills were scored, {}",
        calibration.observations
    );
    let base = qip_simulation_engine::costs::CostModel::liquid_equity();
    let calibrated = platform.fill_calibration().cost_model(&base, &venue);
    assert!(
        calibrated.impact_coefficient_bps < 2.0,
        "the impact coefficient did not converge on the venue's zero: {} -> {}",
        base.impact_coefficient_bps,
        calibrated.impact_coefficient_bps
    );
    assert!(
        (calibrated.half_spread_bps - 3.0).abs() < 0.2,
        "the half-spread did not converge on the venue's 3 bp: {} -> {}",
        base.half_spread_bps,
        calibrated.half_spread_bps
    );
    Ok(())
}

// --- measured decision latency reaches the capacity probe (R12-TICK-2074) --

/// The shortfall against the decision-time mark the SIMULATE stage's
/// capacity probe reported, in basis points, and the latency it arrived
/// after, in seconds, read off the stage detail.
fn probe_shortfall(detail: &str) -> (f64, f64) {
    let after = detail
        .split(", arriving ")
        .nth(1)
        .expect("the probe reported its arrival");
    let seconds = after
        .split("s after the decision at ")
        .next()
        .and_then(|figure| figure.trim().parse().ok())
        .expect("the latency is a number");
    let bps = after
        .split("s after the decision at ")
        .nth(1)
        .and_then(|rest| rest.split("bps").next())
        .and_then(|figure| figure.trim().parse().ok())
        .expect("the shortfall is a number");
    (seconds, bps)
}

/// R12-TICK-2074. The platform's own decision latency — SENSE through ACT,
/// measured every cycle — is a condition the SIMULATE stage's capacity
/// probe runs under, so a simulated execution arrives as late as this
/// platform's decisions do. Two platforms on the same tape and seed differ
/// only in the latency they have measured: the slow one's probe reports the
/// simulator applied a latency, and its execution costs more.
///
/// Mutation: in `capacity_probe`, calibrate from an empty sample set — no
/// latency condition is applied, the detail does not name one and the two
/// probes cost the same.
///
/// On a tape that moves against the order. A measured latency on a random
/// walk can as easily land on a better price as a worse one — the first
/// version of this test, on the noisy tape the other tests use, saw the
/// slow probe fill 22bps better — so the property is asserted where the
/// requirement states it: a later execution pays the move it waited through.
#[test]
fn a_measured_decision_latency_pushes_the_simulated_execution_later_and_worsens_its_fill()
-> Result<()> {
    let run = |latencies: &[Duration]| -> Result<String> {
        let mut platform = platform()?;
        // A tape rising one percent a bar and nothing else: the probe's
        // drift is the trend and its volatility the floor, so a buy that
        // arrives later pays the move it waited through and no draw of
        // noise can hand it a better price.
        let rising: Vec<SensedRecord> = (0..120)
            .map(|i| {
                let open = 100.0 * 1.01_f64.powi(i);
                let at = start().saturating_sub(Duration::from_days(120 - i64::from(i)));
                bar("AAA", at, open, open * 1.01)
            })
            .collect();
        platform.observe(rising);
        for latency in latencies {
            platform.observe_decision_latency(*latency);
        }
        let report = platform.run_cycle(start());
        let simulate = report.stage(Stage::Simulate).expect("simulate ran");
        assert!(
            simulate.detail.contains("capacity probe"),
            "the premise: the probe ran: {}",
            simulate.detail
        );
        Ok(simulate.detail.clone())
    };
    let prompt = run(&[])?;
    let slow = run(&[
        Duration::from_secs(60),
        Duration::from_secs(90),
        Duration::from_secs(120),
    ])?;
    assert!(
        !prompt.contains("latency"),
        "premise: a platform with no measured latency probes without one: {prompt}"
    );
    assert!(
        slow.contains("latency"),
        "the simulator did not apply the measured decision latency: {slow}"
    );
    let ((prompt_secs, prompt_bps), (slow_secs, slow_bps)) =
        (probe_shortfall(&prompt), probe_shortfall(&slow));
    assert!(
        prompt_secs < 1.0 && slow_secs >= 60.0,
        "the measured latency pushed the execution later: {prompt_secs}s against {slow_secs}s"
    );
    assert!(
        slow_bps > prompt_bps,
        "a slower decision did not worsen the fill: {slow_bps} bps against {prompt_bps} bps"
    );
    Ok(())
}

/// A clock that moves `stride` forward on every read, so a cycle's own
/// SENSE-to-ACT measurement on it is a real elapsed time that differs between
/// two platforms only by the stride. Stands in for the host clock, whose
/// milliseconds a test cannot choose.
#[derive(Debug)]
struct StridingClock {
    nanos: std::sync::atomic::AtomicI64,
    stride: Duration,
}

impl qip_core::time::Clock for StridingClock {
    fn now(&self) -> Timestamp {
        Timestamp::from_nanos(
            self.nanos
                .fetch_add(self.stride.as_nanos(), std::sync::atomic::Ordering::SeqCst),
        )
    }
}

/// R12-TICK-2074, the default path. The failure this guards: every cycle
/// measured its SENSE-to-ACT latency on the clock and the capacity probe ran
/// under it, but the probe stepped a fixed minute, so a latency of
/// milliseconds arrived inside the step it was decided on, met the same
/// price, and a slower platform's simulated fill cost exactly what a faster
/// one's did. Here no latency is injected: each platform's first
/// `run_cycle` measures its own, on a clock that moves a different stride
/// per read, and the second cycle's probe runs under that measurement. The
/// slower platform's execution must arrive later and pay more on a tape that
/// rises against the buy.
///
/// Mutation: in `capacity_probe`, build the market on
/// `UNCALIBRATED_PROBE_STEP` instead of the derived `step` — both arrivals
/// land inside the first minute, the shortfalls are equal and the last
/// assertion fails.
#[test]
fn run_cycles_own_measured_latency_moves_the_probes_arrival_and_its_shortfall() -> Result<()> {
    let run = |stride: Duration| -> Result<(Duration, String)> {
        let config = PlatformConfig::default();
        let clock = std::sync::Arc::new(StridingClock {
            nanos: std::sync::atomic::AtomicI64::new(start().as_nanos()),
            stride,
        });
        let context = Context::new(clock, config.seed);
        let mut platform =
            Platform::new(config, context, Telemetry::silent(), universe(), limits())?;
        let rising: Vec<SensedRecord> = (0..120)
            .map(|i| {
                let open = 100.0 * 1.01_f64.powi(i);
                let at = start().saturating_sub(Duration::from_days(120 - i64::from(i)));
                bar("AAA", at, open, open * 1.01)
            })
            .collect();
        platform.observe(rising);
        assert_eq!(
            platform.decision_latencies().count(),
            0,
            "the premise: nothing injected a latency"
        );
        platform.run_cycle(start());
        let measured: Vec<Duration> = platform.decision_latencies().copied().collect();
        assert_eq!(measured.len(), 1, "the first cycle measured itself once");
        let report = platform.run_cycle(start().saturating_add(Duration::from_secs(1)));
        let simulate = report.stage(Stage::Simulate).expect("simulate ran");
        assert!(
            simulate.detail.contains("capacity probe") && simulate.detail.contains("latency"),
            "the premise: the probe ran under the measured latency: {}",
            simulate.detail
        );
        Ok((measured[0], simulate.detail.clone()))
    };
    let (fast_latency, fast) = run(Duration::from_micros(10))?;
    let (slow_latency, slow) = run(Duration::from_micros(100))?;
    assert!(
        fast_latency > Duration::ZERO && slow_latency > fast_latency,
        "the premise: the two platforms measured different latencies: {fast_latency:?} and \
         {slow_latency:?}"
    );
    assert!(
        slow_latency < Duration::from_secs(1),
        "the premise: the latencies are sub-second, the case a one-minute step swallowed: \
         {slow_latency:?}"
    );
    let ((fast_secs, fast_bps), (slow_secs, slow_bps)) =
        (probe_shortfall(&fast), probe_shortfall(&slow));
    assert!(
        (fast_secs - fast_latency.as_secs_f64()).abs() < 1e-6
            && (slow_secs - slow_latency.as_secs_f64()).abs() < 1e-6,
        "each execution arrived after the latency its own cycle measured: {fast_secs}s for \
         {fast_latency:?}, {slow_secs}s for {slow_latency:?}"
    );
    assert!(
        slow_secs > fast_secs,
        "the larger measured latency did not move the arrival later: {slow_secs}s against \
         {fast_secs}s"
    );
    assert!(
        slow_bps > fast_bps,
        "the larger measured latency did not worsen the fill: {slow_bps}bps against \
         {fast_bps}bps\n{fast}\n{slow}"
    );
    Ok(())
}

/// How long after the mark it decided on the capacity probe's order reached
/// the venue, in seconds, read off the SIMULATE stage detail.
fn probe_information_age(detail: &str) -> f64 {
    detail
        .split(", reaching the venue ")
        .nth(1)
        .and_then(|rest| rest.split("s after the mark it decided on was true").next())
        .and_then(|figure| figure.trim().parse().ok())
        .unwrap_or_else(|| panic!("the probe reported no information age: {detail}"))
}

/// Run the default synthetic feed for two hours into a default platform,
/// optionally restamping every record as learned the instant it was true,
/// and run one cycle after the last record is knowable.
fn default_feed_cycle(restamp_instant: bool) -> Result<(Platform, String)> {
    use qip_market_ingestion::synthetic::{EnvironmentConfig, SyntheticEnvironment};
    let mut platform = platform()?;
    let mut environment = SyntheticEnvironment::demo(start(), EnvironmentConfig::default());
    let mut records = environment.run_until(start().saturating_add(Duration::from_hours(2)));
    if restamp_instant {
        for record in &mut records {
            match record {
                SensedRecord::Tick(tick) => tick.capture_time = tick.at,
                SensedRecord::Quote(quote) => quote.capture_time = quote.at,
                SensedRecord::Trade(trade) => trade.capture_time = trade.at,
                _ => {}
            }
        }
    }
    platform.observe(records);
    let report = platform.run_cycle(environment.cursor().saturating_add(Duration::from_secs(1)));
    let detail = report
        .stage(Stage::Simulate)
        .map(|stage| stage.detail.clone())
        .unwrap_or_default();
    Ok((platform, detail))
}

/// R12-TICK-2074, the delayed-feed clause on the feed a shipped binary
/// reads. The failure this guards: the default synthetic feed stamped
/// `capture_time = at`, so `calibrated_feed_delay` read zero, the probe ran
/// with no `DelayedFeed` condition and the clause was vacuous on committed
/// configuration. Owner decision 8 stamps one fast-brain cadence; here the
/// platform calibrates exactly that from the feed's own records through
/// `run_cycle`, the probe runs behind it, and its order reaches the venue
/// exactly that much later after the mark it decided on than the same feed's
/// does when restamped as instant.
///
/// Mutation: build the probe's simulator with `MarketSimulator::synthetic`
/// (no lead) — the delayed probe finds no mark before its walk began and
/// reports no information age, so the parse fails.
/// Mutation: drop the publication delay from the synthetic ticks and trades
/// — the calibrated delay is zero and the premise fails.
#[test]
fn the_default_synthetic_feeds_measured_delay_drives_the_probe_and_moves_its_arrival() -> Result<()>
{
    let (delayed, delayed_detail) = default_feed_cycle(false)?;
    assert_eq!(
        delayed.calibrated_feed_delay(),
        Duration::from_millis(100),
        "the premise: the platform measured the feed's one-cadence delay"
    );
    assert!(
        delayed
            .publication_delays()
            .values()
            .all(|delay| delay.observations() > 0 && delay.mean() == Duration::from_millis(100)),
        "every source the feed published showed the same measured delay: {:?}",
        delayed.publication_delays()
    );
    let (instant, instant_detail) = default_feed_cycle(true)?;
    assert_eq!(
        instant.calibrated_feed_delay(),
        Duration::ZERO,
        "the premise: the restamped control measured no delay"
    );
    assert!(
        delayed_detail.contains("behind a 0.100s calibrated feed delay")
            && delayed_detail.contains("[delayed_feed"),
        "the probe did not run behind the measured delay: {delayed_detail}"
    );
    assert!(
        !instant_detail.contains("delayed_feed"),
        "the control's probe applied a delay nobody measured: {instant_detail}"
    );
    let ((_, delayed_bps), (_, instant_bps)) = (
        probe_shortfall(&delayed_detail),
        probe_shortfall(&instant_detail),
    );
    assert!(
        delayed_bps.is_finite() && instant_bps.is_finite(),
        "the premise: both probes decided on a priced mark and filled"
    );
    let (delayed_age, instant_age) = (
        probe_information_age(&delayed_detail),
        probe_information_age(&instant_detail),
    );
    assert!(
        (delayed_age - instant_age - 0.1).abs() < 1e-9,
        "the measured delay did not push the execution later after the mark it decided on: \
         {delayed_age}s against {instant_age}s\n{delayed_detail}\n{instant_detail}"
    );
    Ok(())
}

/// R12-TICK-2074, the delayed-feed clause's "worsen fills". On a tape rising
/// against the buy, the same ticks learned a cadence late make the probe
/// decide on a mark the market has since left, so its fill costs more over
/// that mark than when they are learned the instant they are true.
///
/// Mutation: build the probe's simulator with `MarketSimulator::synthetic`
/// (no lead) — the delayed probe has no decision mark and reports no
/// shortfall, so the parse fails.
#[test]
fn a_measured_feed_delay_worsens_the_probes_fill_on_a_tape_rising_against_it() -> Result<()> {
    let run = |late_by: Duration| -> Result<(Duration, String)> {
        let mut platform = platform()?;
        let rising: Vec<SensedRecord> = (0..120)
            .map(|i| {
                let open = 100.0 * 1.01_f64.powi(i);
                let at = start().saturating_sub(Duration::from_days(120 - i64::from(i)));
                bar("AAA", at, open, open * 1.01)
            })
            .collect();
        platform.observe(rising);
        platform.observe(vec![late_tick(
            "AAA",
            start().saturating_sub(Duration::from_secs(10)),
            late_by,
            "330",
        )]);
        let report = platform.run_cycle(start());
        let simulate = report.stage(Stage::Simulate).expect("simulate ran");
        Ok((platform.calibrated_feed_delay(), simulate.detail.clone()))
    };
    let (late_delay, late) = run(Duration::from_millis(100))?;
    let (prompt_delay, prompt) = run(Duration::ZERO)?;
    assert_eq!(
        late_delay,
        Duration::from_millis(100),
        "the premise: {late}"
    );
    assert_eq!(prompt_delay, Duration::ZERO, "the premise: {prompt}");
    assert!(
        late.contains("[delayed_feed") && !prompt.contains("delayed_feed"),
        "the premise: only the late feed's probe ran delayed\n{late}\n{prompt}"
    );
    let ((_, late_bps), (_, prompt_bps)) = (probe_shortfall(&late), probe_shortfall(&prompt));
    assert!(
        late_bps > prompt_bps,
        "the measured feed delay did not worsen the fill: {late_bps}bps against \
         {prompt_bps}bps\n{late}\n{prompt}"
    );
    assert!(
        (probe_information_age(&late) - probe_information_age(&prompt) - 0.1).abs() < 1e-9,
        "the delay did not push the execution later after its mark\n{late}\n{prompt}"
    );
    Ok(())
}

/// A report from a cell that refused one two-leg cycle on `AAA` whole.
fn report_refusing_a_cycle(cell: &str, at: Timestamp) -> qip_kernel::central::CellReport {
    report_refusing_a_cycle_on(cell, "AAA", at)
}

/// The same, on `symbol`.
fn report_refusing_a_cycle_on(
    cell: &str,
    symbol: &str,
    at: Timestamp,
) -> qip_kernel::central::CellReport {
    use qip_contracts::message::BookSide;
    use qip_contracts::venue::VenueId;
    use qip_contracts::wire::RefusedLeg;
    let leg = |side| RefusedLeg {
        object_id: object(symbol),
        venue: VenueId::new("XNYS"),
        side,
        quantity: dec!("10"),
        reference_price: dec!("100"),
    };
    qip_kernel::central::CellReport::new(cell, at).with_refusals(vec![
        // A refusal with no legs: counted at the cell, nothing to price.
        qip_mesh::delta::DeltaRefusal {
            gate: "arbitrage_cap".to_string(),
            reason: "past the per-pass cap".to_string(),
            venue: None,
            legs: Vec::new(),
        },
        qip_mesh::delta::DeltaRefusal {
            gate: "arbitrage_cycle".to_string(),
            reason: "cycle c-1 is refused whole: its leg is not admitted".to_string(),
            venue: None,
            legs: vec![leg(BookSide::Ask), leg(BookSide::Bid)],
        },
    ])
}

#[test]
fn a_cells_refused_cycle_is_priced_against_later_prices_and_charged_to_its_gate() -> Result<()> {
    // The failure this guards (R12-MESH-5068, blueprint §17.2): a cell's
    // refusal reached the centre as a gate and a sentence, so a declined
    // cycle was counted and never priced, and nothing could say whether the
    // coordination rule that refused it was too conservative.
    let mut platform = platform()?;
    // Flat at 100 before the refusal and rising to 105 after it, so the
    // direction of the move is known and the sign of each leg is checkable.
    platform.observe(quiet_bars("AAA", 90));
    platform.ingest_cell_report(report_refusing_a_cycle("cell-a", start()), start())?;
    // Premise: a replay of the same report queues nothing twice, and nothing
    // is priced before the horizon has passed.
    platform.ingest_cell_report(report_refusing_a_cycle("cell-a", start()), start())?;
    assert_eq!(
        platform.cell_declined_awaiting_score(),
        2,
        "one queued path per leg of the refused cycle, and none for the replay"
    );
    // A cycle on an instrument the centre holds no bars for could never fall
    // due and would hold its window slots for good: counted, not queued.
    platform.ingest_cell_report(
        report_refusing_a_cycle_on("cell-b", "ZZZ", start()),
        start(),
    )?;
    assert_eq!(platform.cell_declined_awaiting_score(), 2);
    assert_eq!(
        recorded(&platform).counter(
            names::COUNTERFACTUALS_UNSCORED,
            &labels([("reason", "unobserved_instrument")])
        ),
        2
    );
    platform.run_cycle(start());
    assert!(
        platform.cell_declined_scores().is_empty(),
        "a refused leg was priced before its horizon passed"
    );

    platform.observe(bars_after("AAA", start(), 5));
    let later = platform.run_cycle(start().saturating_add(Duration::from_days(3)));
    let learn = later.stage(Stage::Learn).expect("learn ran");
    assert!(
        learn
            .detail
            .contains("leg(s) of cells' refused cycles priced"),
        "LEARN did not report pricing a cell's refusal ({} still waiting): {}",
        platform.cell_declined_awaiting_score(),
        learn.detail
    );
    let scores = platform.cell_declined_scores();
    assert_eq!(scores.len(), 2, "one score per leg, once each: {scores:?}");
    assert!(scores.iter().all(|score| score.gate == "arbitrage_cycle"
        && score.cell == "cell-a"
        && score.object_id == object("AAA")));
    assert_eq!(
        recorded(&platform).counter(
            names::COUNTERFACTUALS_SCORED,
            &labels([("gate", "cell_cycle")])
        ),
        2,
        "the scores are not counted under the one central label"
    );
    // The cell's gate string is kept on the score and never minted into a
    // label: it arrives on a wire that authenticates nobody.
    assert_eq!(
        recorded(&platform).counter(
            names::COUNTERFACTUALS_SCORED,
            &labels([("gate", "arbitrage_cycle")])
        ),
        0
    );
    // The direction is the leg's own. The tape sat at 100 and rose to 105
    // after the refusal, so the leg that would have bought earns more than the leg that
    // would have sold — and earns something. The wire says `Ask` for a buy
    // and the twin reads `Bid` as long; a seam that passed the side through
    // unchanged scored every leg in the direction it did not propose.
    let earned = |side: &str| {
        scores
            .iter()
            .find(|score| score.order_id.as_str().ends_with(side))
            .map(|score| score.would_have_earned)
            .expect("a score for the leg")
    };
    let (bought, sold) = (earned("leg-0"), earned("leg-1"));
    assert!(
        bought.is_positive() && (bought - sold).is_positive(),
        "the buy leg earned {bought} and the sell leg {sold} on a rising tape"
    );
    // One score for the whole cycle, the legs' earnings summed (R12-MESH-5068).
    // Mutation: `cell_cycle_scores` returning the per-leg count fails the
    // length assertion.
    let cycles = platform.cell_cycle_scores();
    assert_eq!(
        cycles.len(),
        1,
        "two legs of one refusal are one cycle: {cycles:?}"
    );
    assert_eq!(cycles[0].legs_scored, 2);
    assert_eq!(cycles[0].would_have_earned, bought + sold);
    // And kept out of the desk's own declined sample, which sizes the desk.
    assert!(platform.declined_scores().is_empty());
    Ok(())
}

// --- venue session facts reach the centre typed (R12-TICK-2053) -------------

fn book(symbol: &str, at: Timestamp) -> SensedRecord {
    use qip_market::book::{BookLevel, OrderBook};
    let level = |price: &str| BookLevel {
        price: Decimal::parse(price).unwrap_or_default(),
        size: dec!("500"),
        order_count: 2,
    };
    SensedRecord::Book(Box::new(OrderBook {
        object_id: object(symbol),
        venue: "XNYS".to_string(),
        at,
        bids: vec![level("99.99")],
        asks: vec![level("100.01")],
        sequence: 7,
    }))
}

/// A venue's halt reaches the centre as a typed status record, and the next
/// book from that venue is taken as depth at a halted venue rather than as
/// continuous trading. Before the status record existed every central book
/// was filed under `VenueStatus::Open`, a halt included.
///
/// Mutation: read `VenueStatus::Open` for the book again in
/// `Platform::absorb_records` — the halted venue counts as usable
/// ("a halted venue's book was read as tradable depth").
#[test]
fn a_venue_halt_reaches_the_centre_typed_and_the_next_book_is_read_under_it() -> Result<()> {
    use qip_contracts::venue::VenueStatus;
    use qip_market_ingestion::session::VenueStatusUpdate;
    let mut platform = platform()?;
    let at = start().saturating_add(Duration::from_secs(60));

    // Premise: an ordinary book is usable depth.
    assert_eq!(platform.observe(vec![book("AAA", at)]), 1);
    let map = platform
        .liquidity()
        .current_map(&object("AAA"), at)
        .expect("premise: the book is mapped");
    assert_eq!(
        map.usable_venue_count(),
        1,
        "premise: an open venue is usable"
    );

    let halted_at = at.saturating_add(Duration::from_secs(1));
    let halt = SensedRecord::Status(Box::new(VenueStatusUpdate {
        object_id: object("AAA"),
        venue: "XNYS".to_string(),
        at: halted_at,
        capture_time: halted_at,
        sequence: Some(8),
        status: VenueStatus::Halted,
    }));
    let next = halted_at.saturating_add(Duration::from_secs(1));
    assert_eq!(platform.observe(vec![halt, book("AAA", next)]), 2);
    let map = platform
        .liquidity()
        .current_map(&object("AAA"), next)
        .expect("the book is mapped");
    assert_eq!(map.venue_count(), 1);
    assert_eq!(
        map.usable_venue_count(),
        0,
        "a halted venue's book was read as tradable depth"
    );
    Ok(())
}

/// R12-TICK-2053: a record taken in under its admission header is refused
/// when its entitlement has lapsed by the time the platform absorbs it. The
/// header is checked once, when it is built; a licence keeps expiring.
///
/// Mutation: delete the `is_granted(now)` refusal in
/// `Platform::observe_admitted`: the late batch is absorbed and the first
/// assertion fails.
#[test]
fn an_admitted_record_whose_entitlement_lapsed_before_absorption_is_refused_and_reported()
-> Result<()> {
    use qip_contracts::admission::Admitted;
    use qip_contracts::governance::{Entitlement, Usage};
    use qip_market_ingestion::admit::{admit, record_digest};

    let mut platform = platform()?;
    let at = start().saturating_add(Duration::from_secs(60));
    let admitted = |price: &str, until: Timestamp| -> Result<Admitted<SensedRecord>> {
        let record = late_tick("AAA", at, Duration::from_secs(5), price);
        let hash = record_digest(&record)?;
        admit(
            record,
            hash,
            Entitlement::Granted {
                dataset: "xnys-ticks".to_string(),
                usage: Usage::Derive,
                expires_at: until,
            },
            Duration::ZERO,
        )
    };
    let expiry = at.saturating_add(Duration::from_secs(3600));

    // Premise: inside the licence the same path absorbs the record.
    let inside = at.saturating_add(Duration::from_secs(600));
    assert_eq!(
        platform.observe_admitted(vec![admitted("123", expiry)?], inside),
        1,
        "premise: a licensed admitted record was refused"
    );

    let after = expiry.saturating_add(Duration::from_secs(1));
    assert_eq!(
        platform.observe_admitted(vec![admitted("124", expiry)?], after),
        0,
        "a record whose licence had lapsed was absorbed"
    );
    let report = platform.run_cycle(after);
    let problems: Vec<&String> = report
        .stages
        .iter()
        .flat_map(|stage| stage.problems.iter())
        .collect();
    assert!(
        problems
            .iter()
            .any(|problem| problem.contains("no longer granted")),
        "the refusal was not reported as a capture problem: {problems:?}"
    );
    Ok(())
}

/// R12-MODEL-6002 (ADR 0683): the declined path and the fill a cycle priced
/// are both in the one training export, read back from the event log, each
/// under its own kind and naming its own order. The export is what a replay
/// of the journal produces, so a record that is in the log and not in the
/// export, or the reverse, fails here.
///
/// Mutation: not run (nothing was compiled). Dropping the `declined_outcomes`
/// arm of `TrainingExport::from_counterfactuals` fails the Declined count;
/// dropping the `fill_outcomes` arm fails the fill count.
#[test]
fn the_training_export_holds_the_declined_path_and_the_fill_one_cycle_priced() -> Result<()> {
    use qip_kernel::training_export::PathKind;

    let mut platform = platform()?;
    platform.observe(quiet_bars("AAA", 90));
    let declined = refuse_one(&mut platform, "prop-refused", start())?;
    let filled = fill_one(&mut platform, "prop-filled", start())?;
    assert_eq!(
        platform.declined_awaiting_score(),
        1,
        "premise: one refusal"
    );
    assert_eq!(platform.filled_awaiting_score(), 1, "premise: one fill");
    assert!(
        platform.training_export()?.records.is_empty(),
        "premise: nothing is priced, so nothing is exported"
    );

    platform.observe(flat_bars_after("AAA", start(), 5, 300.0));
    platform.run_cycle(start().saturating_add(Duration::from_days(3)));
    let journaled = platform.journal_entries()?[0]
        .counterfactuals
        .clone()
        .expect("the cycle journaled what it priced");
    assert_eq!(
        (journaled.scored, journaled.fills_scored),
        (1, 1),
        "premise: both paths were priced in the one cycle"
    );

    let export = platform.training_export()?;
    assert_eq!(export.count(PathKind::Declined), 1);
    assert_eq!(
        export.count(PathKind::Filled) + export.count(PathKind::PartiallyFilled),
        1
    );
    let declined_record = export
        .records
        .iter()
        .find(|record| record.path == PathKind::Declined)
        .expect("the declined path is exported");
    assert_eq!(declined_record.order_id, declined.as_str());
    assert!(declined_record.would_have_earned.is_some());
    let fill_record = export
        .records
        .iter()
        .find(|record| record.path != PathKind::Declined)
        .expect("the fill is exported");
    assert_eq!(fill_record.order_id, filled.as_str());
    assert_eq!(
        export.to_json_lines()?.len(),
        export.records.len(),
        "one line per record"
    );
    Ok(())
}

// --- counterfactual scores keyed by model (R12-MODEL-4025) ------------------

/// Submit one order on `symbol` expressing `hypothesis`, returning its id and
/// whether it was accepted.
fn submit_expressing(
    platform: &mut Platform,
    symbol: &str,
    quantity: Decimal,
    proposal: &str,
    hypothesis: &str,
    at: Timestamp,
) -> (OrderId, bool) {
    let order = platform.order_from(
        object(symbol),
        Side::Buy,
        quantity,
        dec!("100"),
        proposal,
        vec![hypothesis.to_string()],
        at,
    );
    let order_id = order.order_id.clone();
    let accepted = platform.submit_order(order, at).is_ok();
    (order_id, accepted)
}

#[test]
fn a_fill_and_a_refusal_a_model_shaped_are_scored_with_that_model_and_read_back_keyed_by_it()
-> Result<()> {
    // The failure this guards (R12-MODEL-4025, ADR 0148 decision 4): a
    // FillScore carried order, venue and instrument and no model, so no
    // counterfactual score could be charged to the model whose output shaped
    // the trade, and nothing a model hold could ever read existed. The chain
    // is hypothesis lineage -> the order's release stamp -> the score, and
    // each link is checked here through `run_cycle`'s LEARN stage on the
    // committed default configuration. Only `model:` forecasters are copied;
    // an order whose hypothesis has no lineage scores `None` (unknown), never
    // an empty or guessed set.
    use qip_kernel::attribution::HypothesisLineage;

    let mut platform = platform()?;
    for symbol in ["AAA", "BBB"] {
        platform.observe(flat_bars_after(
            symbol,
            start().saturating_sub(Duration::from_days(91)),
            90,
            100.0,
        ));
    }
    let lineage = |forecasters: &[&str]| HypothesisLineage {
        forecasters: forecasters.iter().map(|f| f.to_string()).collect(),
        evidence_sources: vec!["market.bar".to_string()],
    };
    platform.attribution_lineage_mut().note_lineage(
        "hyp-modelled",
        lineage(&["analyst:skeptic", "detector:momentum", "model:ridge@3"]),
    );
    platform.attribution_lineage_mut().note_lineage(
        "hyp-plain",
        lineage(&["analyst:skeptic", "detector:momentum"]),
    );

    let (modelled, ok) = submit_expressing(
        &mut platform,
        "AAA",
        dec!("100"),
        "prop-modelled",
        "hyp-modelled",
        start(),
    );
    assert!(ok, "the premise failed: the modelled order was refused");
    let (plain, ok) = submit_expressing(
        &mut platform,
        "BBB",
        dec!("100"),
        "prop-plain",
        "hyp-plain",
        start(),
    );
    assert!(ok, "the premise failed: the plain order was refused");
    let (unknown, ok) = submit_expressing(
        &mut platform,
        "AAA",
        dec!("100"),
        "prop-unknown",
        "hyp-never-formed",
        start(),
    );
    assert!(
        ok,
        "the premise failed: the unknown-lineage order was refused"
    );
    // Far past the position-weight limit, so it is refused by a rule.
    let (refused, ok) = submit_expressing(
        &mut platform,
        "BBB",
        dec!("1000000"),
        "prop-refused-modelled",
        "hyp-modelled",
        start(),
    );
    assert!(!ok, "the premise failed: the oversized order was accepted");
    let (refused_unknown, ok) = submit_expressing(
        &mut platform,
        "AAA",
        dec!("1000000"),
        "prop-refused-unknown",
        "hyp-never-formed",
        start(),
    );
    assert!(
        !ok,
        "the premise failed: the second oversized order was accepted"
    );

    // Premise: three fills and two refusals wait, nothing is priced yet.
    assert_eq!(platform.filled_awaiting_score(), 3);
    assert_eq!(platform.declined_awaiting_score(), 2);
    assert!(platform.fill_scores().is_empty());
    assert!(platform.declined_scores().is_empty());
    assert!(platform.counterfactual_by_model().is_empty());

    for symbol in ["AAA", "BBB"] {
        platform.observe(flat_bars_after(symbol, start(), 5, 100.0));
    }
    platform.run_cycle(start().saturating_add(Duration::from_days(3)));

    let fill = |id: &OrderId| {
        platform
            .fill_scores()
            .iter()
            .find(|score| &score.order_id == id)
            .cloned()
            .expect("the fill was priced")
    };
    let modelled_score = fill(&modelled);
    assert_eq!(
        modelled_score.models,
        Some(vec!["ridge@3".to_string()]),
        "the modelled fill is not scored with exactly its model"
    );
    assert_eq!(
        fill(&plain).models,
        Some(Vec::new()),
        "a fill no model shaped must read as known-and-none"
    );
    assert_eq!(
        fill(&unknown).models,
        None,
        "a fill whose hypothesis had no lineage must read as unknown"
    );
    let declined = platform
        .declined_scores()
        .iter()
        .find(|score| score.order_id == refused)
        .cloned()
        .expect("the refusal was priced");
    assert_eq!(declined.models, Some(vec!["ridge@3".to_string()]));
    let declined_unknown = platform
        .declined_scores()
        .iter()
        .find(|score| score.order_id == refused_unknown)
        .cloned()
        .expect("the second refusal was priced");
    assert_eq!(
        declined_unknown.models, None,
        "a refusal whose hypothesis had no lineage must read as unknown"
    );

    // Keyed by model: only `ridge@3`, carrying exactly the one fill and the
    // one refusal it shaped, and no detector or analyst key.
    let by_model = platform.counterfactual_by_model();
    assert_eq!(
        by_model.keys().cloned().collect::<Vec<_>>(),
        vec!["ridge@3".to_string()]
    );
    let ridge = by_model["ridge@3"];
    assert_eq!((ridge.fills_scored, ridge.declined_scored), (1, 1));
    assert_eq!(
        ridge.fills_smaller_favoured,
        usize::from(modelled_score.smaller_favoured)
    );
    assert_eq!(ridge.declined_regrets, usize::from(declined.regret));

    // Journaled so it replays: the cycle's sealed counterfactual record
    // carries the same model reference on the same fill.
    let entries = platform.journal_entries()?;
    let journaled = entries
        .last()
        .and_then(|entry| entry.counterfactuals.as_ref())
        .expect("the pricing cycle journals its counterfactuals");
    let sealed = journaled
        .fill_outcomes
        .iter()
        .find(|score| score.order_id == modelled)
        .expect("the modelled fill is in the sealed record");
    assert_eq!(sealed.models, Some(vec!["ridge@3".to_string()]));
    let sealed_declined = journaled
        .declined_outcomes
        .iter()
        .find(|score| score.order_id == refused)
        .expect("the refusal is in the sealed record");
    assert_eq!(sealed_declined.models, Some(vec!["ridge@3".to_string()]));
    Ok(())
}
