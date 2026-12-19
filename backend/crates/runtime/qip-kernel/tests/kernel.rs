//! Tests for the composition root.
//!
//! The first is the platform's founding milestone: a single market observation
//! traversing all eight stages of the loop in one pass. The rest are about the
//! safety properties surviving assembly — a control that works in isolation and
//! not once wired up is not a control.

// The workspace denies `panic_in_result_fn` for production code, where an
// assertion that aborts a `Result`-returning function is a bug. In a test the
// assertion is the deliverable, and `?` is what keeps the setup readable.
#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_core::error::Result;
use qip_core::time::{Duration, Timestamp};
use qip_core::{Context, Decimal, ObjectId, dec};
use qip_execution_engine::order::Side;
use qip_financial::asset_class::{InstrumentType, Sector};
use qip_financial::intelligence::MacroObservation;
use qip_financial::object::FinancialObject;
use qip_financial::quality::{DataQuality, Provenance};
use qip_financial::universe::Universe;
use qip_kernel::config::PlatformConfig;
use qip_kernel::cycle::Stage;
use qip_kernel::platform::Platform;
use qip_market::bar::{Bar, Interval};
use qip_market_ingestion::adapter::SensedRecord;
use qip_observability::Telemetry;
use qip_observability::metrics::{Snapshot, labels, names};
use qip_opportunity_engine::AnomalyKind;
use qip_risk::limits::{Limit, LimitKind, LimitSet};
use qip_risk_engine::autonomy::{AutonomyLevel, Identification, OperatorIdentity};

fn start() -> Timestamp {
    Timestamp::from_secs(1_760_000_000)
}

fn object(symbol: &str) -> ObjectId {
    ObjectId::from_string(format!("obj-{symbol}"))
}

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

fn platform(config: PlatformConfig) -> Result<Platform> {
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let mut platform = Platform::new(config, context, Telemetry::silent(), universe(), limits())?;
    Ok(platform)
}

/// The platform of [`platform`] with every listed instrument's catalogue price
/// observed as a close (R12-RISK-4096: an order on an instrument nothing has
/// priced is refused). Kept apart because the blind-platform tests need none.
fn priced_platform(config: PlatformConfig) -> Result<Platform> {
    let mut platform = platform(config)?;
    platform.observe_listed_closes(start());
    Ok(platform)
}

/// A price series with a jump partway through, so the detectors have something
/// real to find.
fn bars(symbol: &str, count: usize) -> Vec<SensedRecord> {
    let mut price = 100.0_f64;
    (0..count)
        .map(|i| {
            // Deterministic pseudo-noise plus a jump two thirds of the way in.
            let noise = ((i as f64 * 0.7548776662) % 1.0 - 0.5) * 0.008;
            let jump = if i == count * 2 / 3 { 0.09 } else { 0.0 };
            let open = price;
            price *= 1.0 + noise + jump;
            let at = start().saturating_sub(Duration::from_days((count - i) as i64));
            SensedRecord::Bar(Box::new(Bar {
                object_id: object(symbol),
                venue: "XNYS".to_string(),
                interval: Interval::Day,
                open_time: at,
                open: Decimal::from_f64(open).unwrap(),
                high: Decimal::from_f64(open.max(price) * 1.002).unwrap(),
                low: Decimal::from_f64(open.min(price) * 0.998).unwrap(),
                close: Decimal::from_f64(price).unwrap(),
                volume: dec!("1000000"),
                trade_count: 5_000,
                vwap: Decimal::from_f64((open + price) / 2.0),
                quality: DataQuality::default(),
            }))
        })
        .collect()
}

// --- the founding milestone -------------------------------------------------

#[test]
fn one_observation_traverses_all_eight_stages() -> Result<()> {
    let mut platform = platform(PlatformConfig::default())?;
    let absorbed = platform.observe(bars("AAA", 90));
    assert_eq!(absorbed, 90);

    let report = platform.run_cycle(start());

    assert!(
        report.traversed_every_stage(),
        "a stage did not run:\n{}",
        report.summarise()
    );
    assert_eq!(report.stages.len(), 8);
    for stage in Stage::all() {
        let outcome = report.stage(stage).expect("every stage reports");
        assert!(
            !outcome.detail.trim().is_empty(),
            "{} said nothing; 'nothing happened' and 'nothing was attempted' are different",
            stage.as_str()
        );
    }
    Ok(())
}

#[test]
fn every_stage_of_a_cycle_shares_one_correlation_id() -> Result<()> {
    // The property the whole audit trail rests on: one key reconstructs the
    // entire cycle from the event log.
    let mut platform = platform(PlatformConfig::default())?;
    platform.observe(bars("AAA", 90));

    let first = platform.run_cycle(start());
    let second = platform.run_cycle(start().saturating_add(Duration::from_mins(5)));

    assert_ne!(
        first.correlation_id, second.correlation_id,
        "each cycle needs its own key"
    );
    assert_eq!(first.cycle, 1);
    assert_eq!(second.cycle, 2);
    Ok(())
}

#[test]
fn a_cycle_with_no_data_still_runs_every_stage_and_says_why_each_was_quiet() -> Result<()> {
    // A blind platform is a normal state at start-up, and must be legible
    // rather than merely silent.
    let mut platform = platform(PlatformConfig::default())?;
    let report = platform.run_cycle(start());

    assert!(report.traversed_every_stage());
    assert!(
        report
            .stage(Stage::Sense)
            .unwrap()
            .detail
            .contains("running blind")
    );
    assert!(
        report
            .stage(Stage::Reason)
            .unwrap()
            .detail
            .contains("nothing in the queue")
    );
    Ok(())
}

/// Three reference rates in the shape the ECB connector releases them, which
/// is the shape that exposed the defect below: a macro observation reaches the
/// world model and the catalyst path and never touches the price series.
fn rates() -> Vec<SensedRecord> {
    let reference = start().saturating_sub(Duration::from_days(2));
    ["USD", "GBP", "JPY"]
        .into_iter()
        .enumerate()
        .map(|(index, quote)| {
            SensedRecord::Macro(Box::new(MacroObservation {
                series_id: format!("FX.EUR.{quote}"),
                region: "EA".to_string(),
                value: 1.0 + index as f64,
                unit: format!("{quote} per EUR"),
                reference_date: reference,
                consensus: None,
                previous: None,
                is_revision: false,
                provenance: Provenance::new(
                    "reference-rates",
                    reference,
                    reference.saturating_add(Duration::from_hours(16)),
                ),
                quality: DataQuality::clean(),
                evidence_unretrievable: false,
            }))
        })
        .collect()
}

#[test]
fn a_cycle_that_absorbed_reference_rates_reports_them_rather_than_calling_itself_blind()
-> Result<()> {
    // Not hypothetical: driven against the real ECB endpoint on 2026-09-06
    // (`docs/ops/live-source-frankfurter-2026-09-06.md`) the cycle response
    // carried `"released":3,"observed":3` and the SENSE stage on the same
    // cycle carried `"produced":0` with "no observations have been fed in;
    // the platform is running blind". The stage measured the price series
    // alone and drew a conclusion about every record kind, so an operator
    // reading the stage table would have called a working source dead.
    let mut platform = platform(PlatformConfig::default())?;
    let observed = platform.observe(rates());
    assert_eq!(
        observed, 3,
        "premise: the platform took all three rates in, so a zero below is the stage's \
         and not the feed's"
    );

    let report = platform.run_cycle(start());
    let sense = report.stage(Stage::Sense).expect("sense ran");
    assert_eq!(
        sense.produced, observed,
        "the stage table and the feed's own count are two readings of one fact and they \
         disagree: {}",
        sense.detail
    );
    assert!(
        !sense.detail.contains("running blind"),
        "a platform holding three observations described itself as blind: {}",
        sense.detail
    );
    assert!(
        sense.detail.contains("3 observation(s) held"),
        "the stage did not say what it holds: {}",
        sense.detail
    );
    Ok(())
}

#[test]
fn the_discover_stage_finds_something_in_a_series_with_a_jump() -> Result<()> {
    let mut platform = platform(PlatformConfig::default())?;
    platform.observe(bars("AAA", 120));
    let report = platform.run_cycle(start());

    let discover = report.stage(Stage::Discover).unwrap();
    assert!(
        discover.produced > 0,
        "a 9% jump in a 0.8% series should be noticed: {}",
        discover.detail
    );
    assert!(
        !platform.queue().is_empty(),
        "and it should reach the queue"
    );
    Ok(())
}

#[test]
fn the_reason_stage_forms_a_reviewed_hypothesis_when_a_mechanism_is_implied() -> Result<()> {
    let mut platform = platform(PlatformConfig::default())?;
    platform.observe(bars("AAA", 120));
    let report = platform.run_cycle(start());

    let reason = report.stage(Stage::Reason).unwrap();
    assert!(reason.ran);
    // Either a hypothesis was formed and reviewed, or the anomaly implied no
    // mechanism and the stage said so. Both are honest; inventing a mechanism
    // would not be.
    assert!(
        reason.detail.contains("hypothesis")
            || reason.detail.contains("no mechanism")
            || reason.detail.contains("nothing in the queue"),
        "{}",
        reason.detail
    );
    Ok(())
}

#[test]
fn a_cycle_summary_is_readable_at_three_in_the_morning() -> Result<()> {
    let mut platform = platform(PlatformConfig::default())?;
    platform.observe(bars("AAA", 90));
    let summary = platform.run_cycle(start()).summarise();

    for stage in Stage::all() {
        assert!(
            summary.contains(stage.as_str()),
            "{} is missing from the summary",
            stage.as_str()
        );
    }
    Ok(())
}

// --- the safety properties, after assembly ----------------------------------

#[test]
fn a_default_platform_is_in_paper_trading_and_cannot_go_live() -> Result<()> {
    // The single most important assertion about the assembled system.
    let mut platform = platform(PlatformConfig::default())?;
    assert_eq!(platform.autonomy().level(), AutonomyLevel::PaperTrading);
    assert!(!platform.is_live_capable());
    assert!(!platform.config().permits_live_trading());

    let two_operators = OperatorIdentity::verified("alice@example.com", "hardware-token", start())
        .with_second_approver("bob@example.com");
    let error = platform
        .autonomy_mut()
        .request_change(
            AutonomyLevel::SupervisedLive,
            &two_operators,
            "attempting to enable live trading",
            Some(Identification::Identified),
            start(),
        )
        .unwrap_err();
    assert!(error.message().contains("ceiling"), "{}", error.message());
    assert!(!platform.autonomy().is_live());
    Ok(())
}

#[test]
fn a_platform_configured_for_live_trading_says_so_and_still_needs_two_operators() -> Result<()> {
    let config = PlatformConfig::default().with_live_ceiling(AutonomyLevel::SupervisedLive);
    let mut platform = platform(config)?;
    assert!(platform.is_live_capable());
    // Being capable is not being live.
    assert!(!platform.autonomy().is_live());

    let one = OperatorIdentity::verified("alice@example.com", "hardware-token", start());
    assert!(
        platform
            .autonomy_mut()
            .request_change(
                AutonomyLevel::SupervisedLive,
                &one,
                "enabling live trading for the pilot",
                Some(Identification::Identified),
                start()
            )
            .is_err()
    );
    Ok(())
}

#[test]
fn an_order_that_traces_to_no_hypothesis_is_refused_by_the_assembled_platform() -> Result<()> {
    let mut platform = priced_platform(PlatformConfig::default())?;
    let order = platform.order_from(
        object("AAA"),
        Side::Buy,
        dec!("1000"),
        dec!("100"),
        "prop-1",
        Vec::new(),
        start(),
    );
    let error = platform.submit_order(order, start()).unwrap_err();
    assert!(
        error.message().contains("nobody can explain"),
        "{}",
        error.message()
    );
    Ok(())
}

#[test]
fn a_traceable_order_within_the_limits_reaches_the_simulated_venue() -> Result<()> {
    let mut platform = priced_platform(PlatformConfig::default())?;
    let order = platform.order_from(
        object("AAA"),
        Side::Buy,
        dec!("1000"),
        dec!("100"),
        "prop-1",
        vec!["hyp-1".to_string()],
        start(),
    );
    platform.submit_order(order, start())?;

    assert!(!platform.orders().fills().is_empty());
    assert!(
        !platform.orders().has_live_fills(),
        "a paper platform must produce no live fills"
    );
    Ok(())
}

#[test]
fn an_order_that_would_breach_a_limit_is_refused_by_the_assembled_platform() -> Result<()> {
    let mut platform = priced_platform(PlatformConfig::default())?;
    // 20,000 at 100 is 2m against 10m of equity: 20% in one name against a
    // 10% cap.
    let order = platform.order_from(
        object("AAA"),
        Side::Buy,
        dec!("20000"),
        dec!("100"),
        "prop-1",
        vec!["hyp-1".to_string()],
        start(),
    );
    let error = platform.submit_order(order, start()).unwrap_err();
    assert!(
        error.message().contains("risk refused"),
        "{}",
        error.message()
    );
    Ok(())
}

#[test]
fn a_tripped_kill_switch_stops_the_assembled_platform() -> Result<()> {
    let mut platform = priced_platform(PlatformConfig::default())?;
    platform.autonomy_mut().kill_switch_mut().trip_global(
        start(),
        "operator",
        "manual halt during the incident",
    );

    let order = platform.order_from(
        object("AAA"),
        Side::Buy,
        dec!("1000"),
        dec!("100"),
        "prop-1",
        vec!["hyp-1".to_string()],
        start(),
    );
    let error = platform.submit_order(order, start()).unwrap_err();
    assert!(error.message().contains("halted"), "{}", error.message());

    // And a cycle run while halted reports it.
    let report = platform.run_cycle(start());
    assert!(report.halted);
    Ok(())
}

#[test]
fn the_agent_roster_validates_at_assembly() -> Result<()> {
    // A platform whose governance does not hold should fail to assemble, not
    // fail on the first decision it makes.
    let platform = platform(PlatformConfig::default())?;
    // The organisation the platform assembles is the standard one, counted
    // from the list that builds it rather than from a literal that went
    // stale every time a specialist was added.
    // The panel, since ADR 0466 the arbiters that run after it, and since
    // R12-REASON-3026 the late agents that run after the kernel's derivation.
    let desk = std::sync::Arc::new(qip_investment_agents::Desk::empty(start()));
    let standard =
        qip_investment_agents::chief::standard_agents(desk.clone(), start(), Vec::new(), false);
    let arbiters = qip_investment_agents::chief::standard_arbiters(desk.clone(), start());
    let late = qip_investment_agents::chief::standard_late_agents(desk, start());
    assert!(!late.is_empty(), "premise: a late phase exists");
    assert_eq!(
        platform.organisation().len(),
        standard.len() + arbiters.len() + late.len()
    );
    let findings = platform.review_governance(start());
    let errors: Vec<_> = findings
        .iter()
        .filter(|f| f.severity == qip_agents::governance::Severity::Error)
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    Ok(())
}

#[test]
fn the_roster_expires_and_the_platform_can_see_that_it_has() {
    // Manifests are reviewed as of assembly, so a long-running platform will
    // eventually be operating on lapsed authorisations. The governance review
    // is what surfaces it, and an operator is expected to run it.
    let platform = platform(PlatformConfig::default()).expect("assembles");
    let much_later = start().saturating_add(Duration::from_days(200));

    let fresh = platform.review_governance(start());
    assert!(
        !fresh.iter().any(|f| f.rule == "authorisation-current"),
        "authorisations are current at assembly"
    );

    let lapsed = platform.review_governance(much_later);
    assert!(
        lapsed.iter().any(|f| f.rule == "authorisation-current"
            && f.severity == qip_agents::governance::Severity::Error),
        "a two-hundred-day-old authorisation must show as expired: {lapsed:?}"
    );
}

// --- determinism ------------------------------------------------------------

#[test]
fn the_same_inputs_produce_the_same_cycle() -> Result<()> {
    // Replayability is the property the whole audit trail rests on.
    let run = || -> Result<Vec<(String, usize, String)>> {
        let mut platform = platform(PlatformConfig::default())?;
        platform.observe(bars("AAA", 120));
        Ok(platform
            .run_cycle(start())
            .stages
            .into_iter()
            .map(|outcome| {
                (
                    outcome.stage.as_str().to_string(),
                    outcome.produced,
                    outcome.detail,
                )
            })
            .collect())
    };
    assert_eq!(run()?, run()?);
    Ok(())
}

#[test]
fn a_different_seed_does_not_change_a_deterministic_conclusion() -> Result<()> {
    // Nothing in the loop should depend on the random stream for what it
    // concludes, only for how it explores. The stage detail is a conclusion.
    let detail_for = |seed: u64| -> Result<String> {
        let mut platform = platform(PlatformConfig::default().with_seed(seed))?;
        platform.observe(bars("AAA", 120));
        Ok(platform
            .run_cycle(start())
            .stage(Stage::Discover)
            .unwrap()
            .detail
            .clone())
    };
    assert_eq!(detail_for(1)?, detail_for(999)?);
    Ok(())
}

// --- where the event log goes -----------------------------------------------

fn log_directory(label: &str) -> std::path::PathBuf {
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let unique = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "qip-kernel-log-{label}-{}-{unique}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[test]
fn a_platform_nobody_configured_a_destination_for_keeps_its_log_in_memory() -> Result<()> {
    // The compatibility promise: every call site that assembled a platform
    // before the field existed behaves exactly as it did.
    let mut platform = platform(PlatformConfig::default())?;
    platform.observe(bars("AAA", 30));
    platform.run_cycle(start());
    assert!(
        !platform.event_log().records().is_empty(),
        "the premise: a cycle appends to the log"
    );
    assert!(
        platform.config().event_log.path().is_none(),
        "an unconfigured platform chose a file to write to"
    );
    Ok(())
}

#[test]
fn a_platform_given_a_path_writes_its_event_log_there_rather_than_only_into_memory() -> Result<()> {
    let directory = log_directory("written");
    let path = directory.join("events.jsonl");
    // The parent does not exist yet on purpose: a deployment names a path
    // under a fresh volume, and a kernel that refused it would be refusing the
    // ordinary case.
    assert!(!directory.exists(), "the premise: nothing is there yet");

    let mut platform = platform(PlatformConfig::default().with_event_log_file(&path))?;
    platform.observe(bars("AAA", 30));
    platform.run_cycle(start());
    let appended = platform.event_log().records().len();
    assert!(appended > 0, "the premise: the cycle appended something");

    let written = std::fs::read_to_string(&path).expect("the log file exists");
    assert_eq!(
        written
            .lines()
            .filter(|line| !line.trim().is_empty())
            .count(),
        appended,
        "the file holds a different number of records than the log says it appended"
    );

    let _ = std::fs::remove_dir_all(&directory);
    Ok(())
}

#[test]
fn a_second_platform_over_the_same_file_continues_the_chain_instead_of_starting_a_new_one()
-> Result<()> {
    // This is the whole point of the injection point. A process that restarts
    // used to begin at sequence one with a genesis link, which is why the
    // record of a run could be overwritten by the run that followed it.
    let directory = log_directory("restart");
    let path = directory.join("events.jsonl");

    let (first_count, first_tail) = {
        let mut platform = platform(PlatformConfig::default().with_event_log_file(&path))?;
        platform.observe(bars("AAA", 30));
        platform.run_cycle(start());
        let records = platform.event_log().records();
        let tail = records.last().expect("the first run appended something");
        (records.len(), tail.record_hash.clone())
    };
    assert!(first_count > 0, "the premise: the first run wrote records");

    let mut second = platform(PlatformConfig::default().with_event_log_file(&path))?;
    // Everything the first run wrote, plus the one record assembly itself
    // writes — which universe this process saw — chained onto the first
    // run's tail rather than onto genesis.
    assert_eq!(
        second.event_log().records().len(),
        first_count + 1,
        "the second platform did not read back what the first one wrote"
    );

    second.observe(bars("BBB", 30));
    second.run_cycle(start());
    let records = second.event_log().records();
    assert!(
        records.len() > first_count,
        "the second run appended nothing, so there is nothing to have chained"
    );

    let carried_on = &records[first_count];
    assert_eq!(
        carried_on.sequence,
        first_count as u64 + 1,
        "the second run restarted the sequence rather than continuing it"
    );
    assert_eq!(
        carried_on.previous_hash, first_tail,
        "the second run's first record chains onto genesis rather than onto the first run's tail"
    );

    let _ = std::fs::remove_dir_all(&directory);
    Ok(())
}

#[test]
fn a_log_destination_that_cannot_be_opened_fails_assembly_rather_than_the_first_append()
-> Result<()> {
    // A corrupt line is a deployment fault, and finding it at the first append
    // means the platform is already running and already believed.
    let directory = log_directory("corrupt");
    std::fs::create_dir_all(&directory).expect("the fixture directory is creatable");
    let path = directory.join("events.jsonl");
    std::fs::write(&path, "this is not a log record\n").expect("the fixture is writable");

    let refusal = platform(PlatformConfig::default().with_event_log_file(&path))
        .expect_err("a platform must not assemble over a log it cannot read");
    assert!(
        refusal.message().contains("corrupt log record"),
        "the refusal does not say what is wrong with the log: {}",
        refusal.message()
    );

    let _ = std::fs::remove_dir_all(&directory);
    Ok(())
}

// --- what the loop records about itself -------------------------------------
//
// Until these existed, nothing in the platform wrote to `Telemetry` at all.
// Every process constructed one, every process handed it to the kernel, and
// the kernel never called it — so `/metrics` served an empty surface and the
// four Cloud Monitoring alert policies were gated off behind
// `workload_metrics_exist = false` because no descriptor by their names had
// ever been ingested. These tests are what keeps that from happening again
// quietly: each asserts a specific fact reached a specific series, so deleting
// an emission fails a test rather than leaving a dashboard that is merely
// blank, which reads as a quiet platform rather than a blind one.

fn recorded(platform: &Platform) -> Snapshot {
    platform.telemetry().metrics.snapshot()
}

#[test]
fn a_cycle_records_one_run_and_one_timed_outcome_for_every_stage_it_ran() -> Result<()> {
    let mut platform = platform(PlatformConfig::default())?;

    // The premise: the surface is empty before a cycle runs. Without this the
    // assertions below would pass against a registry pre-loaded by assembly,
    // and would be asserting that `Platform::new` records rather than that the
    // cycle does.
    assert_eq!(
        recorded(&platform).counter_total(names::CYCLES_RUN),
        0,
        "the registry is not empty before the first cycle; these assertions would not be \
         about the cycle"
    );

    let report = platform.run_cycle(start());
    assert!(
        report.traversed_every_stage(),
        "every stage must have run, or the per-stage counts below prove nothing:\n{}",
        report.summarise()
    );

    let snapshot = recorded(&platform);
    assert_eq!(snapshot.counter_total(names::CYCLES_RUN), 1);
    assert_eq!(
        snapshot.counter_total(names::STAGE_RUNS),
        8,
        "one outcome per stage, labelled; a total of eight is what says the loop reported \
         each stage rather than the cycle once"
    );

    for stage in Stage::all() {
        let by_stage = labels([("stage", stage.as_str())]);
        assert_eq!(
            snapshot.counter(
                names::STAGE_RUNS,
                &labels([("ran", "true"), ("stage", stage.as_str())])
            ),
            1,
            "{} ran but was not counted as having run",
            stage.as_str()
        );
        // The duration is asserted as an observation having been made, not as a
        // value: the clock these tests inject is manual and does not advance,
        // so every stage genuinely took zero. A count of one per stage is the
        // fact under test — `StageOutcome::with_elapsed` existed and was never
        // called, so every stage claimed zero because nothing timed it rather
        // than because nothing elapsed.
        let histogram = snapshot
            .histogram(names::STAGE_DURATION_MS, &by_stage)
            .unwrap_or_else(|| panic!("{} recorded no duration at all", stage.as_str()));
        assert_eq!(
            histogram.count,
            1,
            "{} was timed twice or not at all",
            stage.as_str()
        );
    }

    assert_eq!(
        snapshot
            .histogram(names::CYCLE_DURATION_MS, &labels([]))
            .map(|h| h.count),
        Some(1)
    );
    Ok(())
}

#[test]
fn the_length_of_the_event_log_and_the_journal_write_are_recorded_as_the_cycle_seals_itself()
-> Result<()> {
    let mut platform = platform(PlatformConfig::default())?;
    let report = platform.run_cycle(start());

    // The premise: the cycle really did journal itself, so the counter below is
    // counting a write that happened rather than agreeing with an absence.
    assert!(
        report.events_logged > 0,
        "the cycle logged nothing; there is no journal write to count"
    );

    let snapshot = recorded(&platform);
    assert_eq!(
        snapshot.gauge(names::EVENT_LOG_ENTRIES, &labels([])),
        Some(report.events_logged as f64),
        "the gauge must be the log's own length, not a number computed beside it"
    );
    assert_eq!(
        snapshot.counter(names::EVENTS_PUBLISHED, &labels([("topic", "cycle")])),
        1
    );
    assert_eq!(
        snapshot.counter_total(names::JOURNAL_FAILURES),
        0,
        "nothing failed to journal, so the failure counter must not have been touched"
    );

    // A second cycle moves the gauge, which is what distinguishes a gauge that
    // is set from one that was written once at assembly.
    let second = platform.run_cycle(start().saturating_add(Duration::from_mins(5)));
    assert!(second.events_logged > report.events_logged);
    assert_eq!(
        recorded(&platform).gauge(names::EVENT_LOG_ENTRIES, &labels([])),
        Some(second.events_logged as f64)
    );
    Ok(())
}

#[test]
fn an_order_refused_by_a_control_is_counted_against_that_control_and_not_another() -> Result<()> {
    // Two orders refused by two different gates. One counter with a `control`
    // label is only useful if the label distinguishes them; a single
    // `orders_refused` total would say the controls fired twice and leave an
    // operator to guess which.
    let mut platform = priced_platform(PlatformConfig::default())?;

    let untraceable = platform.order_from(
        object("AAA"),
        Side::Buy,
        dec!("1000"),
        dec!("100"),
        "prop-1",
        Vec::new(),
        start(),
    );
    let error = platform
        .submit_order(untraceable, start())
        .expect_err("an order tracing to no hypothesis must be refused");
    assert!(
        error.message().contains("nobody can explain"),
        "{}",
        error.message()
    );

    // 20,000 at 100 is 2m against 10m of equity: 20% in one name against a 10%
    // cap, so this one is refused by the pre-trade risk check rather than by
    // validation.
    let oversized = platform.order_from(
        object("AAA"),
        Side::Buy,
        dec!("20000"),
        dec!("100"),
        "prop-2",
        vec!["hyp-1".to_string()],
        start(),
    );
    let error = platform
        .submit_order(oversized, start())
        .expect_err("an order breaching a limit must be refused");
    assert!(
        error.message().contains("risk refused"),
        "{}",
        error.message()
    );

    let snapshot = recorded(&platform);
    assert_eq!(
        snapshot.counter(
            names::ORDERS_REFUSED,
            &labels([("control", "order-validation")])
        ),
        1
    );
    assert_eq!(
        snapshot.counter(
            names::ORDERS_REFUSED,
            &labels([("control", "pre-trade-risk")])
        ),
        1
    );
    assert_eq!(
        snapshot.counter_total(names::ORDERS_SUBMITTED),
        0,
        "nothing reached a venue, so nothing may be counted as submitted"
    );
    Ok(())
}

#[test]
fn an_accepted_order_is_counted_where_it_reached_a_venue_and_its_fills_are_not_live() -> Result<()>
{
    let mut platform = priced_platform(PlatformConfig::default())?;
    let order = platform.order_from(
        object("AAA"),
        Side::Buy,
        dec!("1000"),
        dec!("100"),
        "prop-1",
        vec!["hyp-1".to_string()],
        start(),
    );
    platform.submit_order(order, start())?;

    // The premise: a fill really happened. An assertion that the live-fill
    // counter is zero proves nothing on a platform that filled nothing at all,
    // which is exactly the shape of test this rule exists to forbid.
    assert!(
        !platform.orders().fills().is_empty(),
        "no fill occurred; the live-fill assertion below would hold vacuously"
    );

    let snapshot = recorded(&platform);
    assert_eq!(snapshot.counter_total(names::ORDERS_SUBMITTED), 1);
    assert_eq!(
        snapshot.counter_total(names::ORDERS_FILLED),
        platform.orders().fills().len() as u64
    );
    assert_eq!(
        snapshot.counter_total(names::LIVE_FILLS),
        0,
        "a paper platform filled against a simulated venue and must record no live fill"
    );
    Ok(())
}

#[test]
fn the_reason_stage_names_the_evidence_posture_so_a_small_size_can_be_told_from_an_absent_one()
-> Result<()> {
    // §11.2. Confidence reaches size, and a small size used to be
    // unattributable: a belief left sitting on its prior reads identically
    // whether nothing bore on the question or whether what bore on it
    // cancelled. The sizing arithmetic now separates the two
    // (`Hypothesis::confidence_for_sizing`), and this asserts the separation
    // is *reported* rather than only computed — a narrowing an operator
    // cannot see the reason for is a number they cannot act on.
    let mut platform = platform(PlatformConfig::default())?;
    platform.observe(bars("AAA", 120));
    let report = platform.run_cycle(start());

    let reason = report.stage(Stage::Reason).expect("REASON reports");
    // Premise: the stage actually reasoned. On an empty queue it returns
    // before a hypothesis exists and there is no posture to name, so the
    // assertion below would be about a sentence that was never built.
    assert!(
        !reason.detail.contains("nothing in the queue"),
        "the queue was empty, so no hypothesis was formed: {}",
        reason.detail
    );
    assert!(
        reason.detail.contains("at confidence "),
        "premise: REASON did not report a confidence, so there is no sizing \
         number for a posture to qualify: {}",
        reason.detail
    );

    // Matched as the whole delimited phrase, one arm at a time. A bare
    // `contains("absent")` would be satisfied by any sentence anywhere in the
    // detail that happened to use the word, which is the failure mode the
    // testing rules name.
    let named: Vec<&str> = ["absent", "unopposed", "conflicted"]
        .into_iter()
        .filter(|posture| reason.detail.contains(&format!(" on {posture} evidence")))
        .collect();
    assert_eq!(
        named.len(),
        1,
        "REASON must name exactly one evidence posture beside the confidence \
         it reported, named {named:?} in: {}",
        reason.detail
    );
    Ok(())
}
#[test]
fn the_reason_stage_records_where_the_router_put_the_decision_and_whether_the_panel_convened()
-> Result<()> {
    let mut platform = platform(PlatformConfig::default())?;
    platform.observe(bars("AAA", 120));
    let report = platform.run_cycle(start());

    // The premise: there was something to reason about. On an empty queue
    // REASON returns before it routes anything, and the assertions below would
    // be about a stage that never ran.
    let reason = report.stage(Stage::Reason).expect("REASON reports");
    assert!(
        !reason.detail.contains("nothing in the queue"),
        "the queue was empty, so no routing decision was made: {}",
        reason.detail
    );

    let snapshot = recorded(&platform);
    assert_eq!(
        snapshot.counter_total(names::REASON_ROUTINGS),
        1,
        "exactly one routing decision per cycle that reasoned"
    );

    // And it agrees with what the stage itself said happened. These are two
    // independently produced accounts of one decision — a sentence for an
    // operator and a counter for a dashboard — and a counter that disagreed
    // with the report beside it would be the more believed of the two because
    // it is the one on a screen.
    let expected = if reason.detail.contains("the panel was not convened") {
        "declined"
    } else {
        "convened"
    };
    let outcomes: Vec<&str> = snapshot
        .series
        .iter()
        .filter(|series| series.name == names::REASON_ROUTINGS)
        .filter_map(|series| series.labels.get("outcome").map(String::as_str))
        .collect();
    assert_eq!(
        outcomes,
        vec![expected],
        "the counter and the stage report disagree about the same decision: {}",
        reason.detail
    );

    // And the rung is labelled with a name from the ladder rather than left
    // off. A routing counter that cannot say where the decision was placed
    // records that a decision happened, which nobody was in doubt about.
    let tiers: Vec<&str> = snapshot
        .series
        .iter()
        .filter(|series| series.name == names::REASON_ROUTINGS)
        .filter_map(|series| series.labels.get("tier").map(String::as_str))
        .collect();
    assert_eq!(tiers.len(), 1, "the routing series carries no tier label");
    assert_ne!(
        tiers[0], "none",
        "the router placed the decision somewhere, but the label says it did not"
    );
    Ok(())
}

#[test]
fn the_compute_a_cycle_was_charged_is_read_off_the_ledger_rather_than_recomputed() -> Result<()> {
    let mut platform = platform(PlatformConfig::default())?;
    platform.observe(bars("AAA", 120));
    platform.run_cycle(start());

    // The premise: the cycle was charged something. A gauge asserted equal to a
    // ledger total that is itself zero would pass however the gauge was set.
    let charged = platform.last_cycle_cost();
    assert!(
        charged.is_positive(),
        "the cycle was charged nothing; there is no bill to check the gauge against"
    );

    let snapshot = recorded(&platform);
    assert!(
        qip_core::testing::approx_eq(
            snapshot
                .gauge(names::CYCLE_COMPUTE_COST, &labels([]))
                .expect("the cycle cost was recorded"),
            charged.to_f64(),
            1e-9,
        ),
        "the gauge is not the ledger's own total"
    );
    assert!(
        qip_core::testing::approx_eq(
            snapshot
                .gauge(names::COMPUTE_SPEND, &labels([]))
                .expect("the running total was recorded"),
            platform.compute_spend().to_f64(),
            1e-9,
        ),
        "the running total on the gauge is not the platform's own"
    );

    // A second cycle must move the running total past one cycle's charge, or
    // the gauge is the per-cycle number under a second name.
    platform.run_cycle(start().saturating_add(Duration::from_mins(5)));
    let after = recorded(&platform)
        .gauge(names::COMPUTE_SPEND, &labels([]))
        .expect("the running total is still recorded");
    assert!(
        after > charged.to_f64(),
        "the running total did not accumulate across cycles: {after} against {charged}"
    );
    Ok(())
}

#[test]
fn the_kill_switch_gauge_the_alert_policy_queries_falls_back_when_the_halt_is_cleared() -> Result<()>
{
    // `qip_kill_switch_tripped` is queried by a Cloud Monitoring policy as
    // `max(...) > 0`. A gauge only written when something is wrong stays lit
    // after the halt clears, so both directions are the property under test.
    let mut platform = platform(PlatformConfig::default())?;
    platform.run_cycle(start());
    assert_eq!(
        recorded(&platform).gauge(names::KILL_SWITCH_TRIPPED, &labels([])),
        Some(0.0),
        "a platform that is not halted must report zero, not report nothing"
    );

    platform.autonomy_mut().kill_switch_mut().trip_global(
        start(),
        "operator",
        "a halt raised so the gauge has something to report".to_string(),
    );
    // The premise: the switch really is tripped, or the gauge below could read
    // one for any reason at all.
    assert!(
        platform.autonomy().kill_switch().is_globally_tripped(),
        "the kill switch did not trip"
    );
    platform.run_cycle(start().saturating_add(Duration::from_mins(5)));
    assert_eq!(
        recorded(&platform).gauge(names::KILL_SWITCH_TRIPPED, &labels([])),
        Some(1.0)
    );

    let cleared_at = start().saturating_add(Duration::from_mins(10));
    platform.autonomy_mut().kill_switch_mut().clear_global(
        &OperatorIdentity::verified("operator-a", "desk", cleared_at),
        cleared_at,
    )?;
    assert!(
        !platform.autonomy().kill_switch().is_globally_tripped(),
        "the halt did not clear"
    );
    platform.run_cycle(start().saturating_add(Duration::from_mins(15)));
    assert_eq!(
        recorded(&platform).gauge(names::KILL_SWITCH_TRIPPED, &labels([])),
        Some(0.0),
        "the gauge stayed lit after the halt cleared; the alert would never resolve"
    );
    Ok(())
}

#[test]
fn every_pass_of_the_risk_monitor_is_recorded_with_the_breach_count_it_saw() -> Result<()> {
    // The monitor runs whether or not there is anything to trade, and
    // `qip_limit_breaches` is queried by a Cloud Monitoring policy as
    // `max(...) > 0`. Both halves matter: a pass that is not counted makes a
    // silent monitor indistinguishable from a busy one, and a gauge written
    // only when something is wrong never falls back, so the alert stays lit
    // after the breach clears.
    let mut platform = platform(PlatformConfig::default())?;
    platform.run_cycle(start());

    let snapshot = recorded(&platform);
    assert_eq!(
        snapshot.counter_total(names::RISK_EVALUATIONS),
        1,
        "the ACT stage ran, so the monitor observed the book exactly once"
    );
    assert_eq!(
        snapshot.gauge(names::LIMIT_BREACHES, &labels([])),
        Some(0.0),
        "a book inside its limits must report zero breaches, not report nothing; \
         `max() > 0` over a series that stopped reporting sees no halt rather than a halt"
    );

    // A second cycle is a second pass. Without this the counter could be set
    // once at assembly and every assertion above would still hold.
    platform.run_cycle(start().saturating_add(Duration::from_mins(5)));
    assert_eq!(
        recorded(&platform).counter_total(names::RISK_EVALUATIONS),
        2
    );
    Ok(())
}

#[test]
fn the_panel_records_the_agents_that_ran_and_records_no_denial_it_did_not_have() -> Result<()> {
    // `qip_permission_denials_total` is the second of the four names the alert
    // policies query. Asserting it is zero is only worth anything if agents
    // actually ran — a panel that never convened has no permission to violate,
    // and a test that could not tell those apart would pass forever.
    let mut platform = platform(PlatformConfig::default())?;
    platform.observe(bars("AAA", 120));
    let report = platform.run_cycle(start());

    let reason = report.stage(Stage::Reason).expect("REASON reports");
    assert!(
        !reason.detail.contains("nothing in the queue"),
        "the panel did not convene, so no agent ran and the denial count is vacuous: {}",
        reason.detail
    );

    let snapshot = recorded(&platform);
    assert!(
        snapshot.counter_total(names::AGENT_RUNS) > 0,
        "the panel convened but no agent run was recorded"
    );
    assert_eq!(
        snapshot.counter_total(names::PERMISSION_DENIALS),
        0,
        "an agent on the shipped roster reached past its manifest, or a run was miscounted \
         as a denial"
    );

    // The problems the stage reported reach the counter too, and they must
    // agree: the sentence an operator reads and the number on a dashboard are
    // two accounts of the same cycle, and the number is the more believed.
    let problems: usize = report
        .stages
        .iter()
        .map(|outcome| outcome.problems.len())
        .sum();
    assert_eq!(
        snapshot.counter_total(names::STAGE_PROBLEMS),
        problems as u64,
        "the problem counter and the cycle report disagree about the same cycle"
    );
    Ok(())
}

/// R12-OBS-9164, owner decision 13 of 2026-11-29: every access record of
/// every agent run REASON journals is one agent tool call, counted on
/// `qip_agent_tool_calls_total` by outcome, and the agent tool-failure
/// objective reads that series. On the default configuration the panel
/// convenes, so the series moves, the objective reads measured, and the
/// count equals the access records on the log, outcome by outcome.
///
/// Mutation: delete the `AGENT_TOOL_CALLS` recording loop in REASON and the
/// objective reads unmeasured, so the `is_observed` assertion fires.
#[test]
fn every_journaled_agent_access_is_counted_as_a_tool_call_and_the_tool_failure_objective_reads_measured()
-> Result<()> {
    use qip_events::{EventFilter, Topic};
    use qip_kernel::agent_journal::AgentRunJournal;
    use qip_observability::critical_paths::evaluate_ai;
    use std::collections::BTreeMap;

    let mut platform = platform(PlatformConfig::default())?;
    platform.observe(bars("AAA", 120));
    platform.run_cycle(start());

    let runs: Vec<AgentRunJournal> = platform
        .replay_journal(&EventFilter::new().topic(Topic::AgentRunCompleted))?
        .into_iter()
        .filter_map(|e| e.decode::<AgentRunJournal>().ok().map(|d| d.body))
        .collect();
    let mut journaled: BTreeMap<&str, u64> = BTreeMap::new();
    for run in &runs {
        for access in &run.record.accesses {
            *journaled.entry(access.outcome()).or_default() += 1;
        }
    }
    // Premise: agents ran and reached for something, so the counts below are
    // not two zeros agreeing.
    assert!(
        journaled.values().sum::<u64>() > 0,
        "premise: no journaled run recorded an access: {} run(s)",
        runs.len()
    );

    let snapshot = recorded(&platform);
    // The objective first: with the recording site deleted it reads
    // unmeasured, which is the assertion the requirement names.
    let statuses = evaluate_ai(&snapshot);
    let failure = statuses
        .iter()
        .find(|status| status.slo.name == "agent-tool-failure")
        .expect("the agent tool-failure objective is declared");
    assert!(
        failure.is_observed(),
        "the agent tool-failure objective reads unmeasured after a cycle whose agents made \
         tool calls"
    );
    for outcome in ["granted", "denied", "budget_refused"] {
        assert_eq!(
            snapshot.counter(names::AGENT_TOOL_CALLS, &labels([("outcome", outcome)])),
            journaled.get(outcome).copied().unwrap_or(0),
            "the {outcome} tool calls counted disagree with the journaled access records"
        );
    }
    assert_eq!(failure.observations, journaled.values().sum::<u64>());
    Ok(())
}

/// R12-OBS-9164, owner decision 13 of 2026-11-29: a denied call and a call
/// the run's budget refused are each counted under their own outcome, with
/// the labels written here as literals rather than read from
/// `AccessRecord::outcome`, the code under test. The shipped roster journals
/// only granted calls, so a site that wrote "granted" for every access would
/// pass the cycle test above; this one drives `record_tool_calls`, the site
/// REASON calls for each journaled run, with a run journaled by a real cycle
/// whose accesses are one of each kind.
///
/// Mutation: write `labels([("outcome", "granted")])` in
/// `Platform::record_tool_calls` and the denied and budget_refused counts
/// read zero.
#[test]
fn a_denied_and_a_budget_refused_tool_call_are_each_counted_under_their_own_outcome() -> Result<()>
{
    use qip_agents::runtime::AccessRecord;
    use qip_events::{EventFilter, Topic};
    use qip_kernel::agent_journal::AgentRunJournal;

    let mut platform = platform(PlatformConfig::default())?;
    platform.observe(bars("AAA", 120));
    platform.run_cycle(start());
    let mut run = platform
        .replay_journal(&EventFilter::new().topic(Topic::AgentRunCompleted))?
        .into_iter()
        .filter_map(|e| e.decode::<AgentRunJournal>().ok().map(|d| d.body))
        .find(|journal| !journal.record.accesses.is_empty())
        .expect("premise: the cycle journaled a run that reached for something")
        .record;
    let template = run.accesses[0].clone();
    let access = |granted: bool, budget_refused: bool| AccessRecord {
        granted,
        budget_refused,
        ..template.clone()
    };
    run.accesses = vec![
        access(true, false),
        access(false, false),
        access(true, true),
    ];

    let before = |outcome: &str| {
        recorded(&platform).counter(names::AGENT_TOOL_CALLS, &labels([("outcome", outcome)]))
    };
    let (granted, denied, refused) = (
        before("granted"),
        before("denied"),
        before("budget_refused"),
    );
    platform.record_tool_calls(&run);
    let snapshot = recorded(&platform);
    let after =
        |outcome: &str| snapshot.counter(names::AGENT_TOOL_CALLS, &labels([("outcome", outcome)]));
    assert_eq!(after("granted"), granted + 1);
    assert_eq!(
        after("denied"),
        denied + 1,
        "a denied call was not counted as denied"
    );
    assert_eq!(
        after("budget_refused"),
        refused + 1,
        "a budget-refused call was not counted as budget_refused"
    );
    Ok(())
}

#[test]
fn a_lapsed_roster_is_recorded_as_an_unauthorised_organisation_and_not_as_eighteen_failures()
-> Result<()> {
    // The failure: every manifest is reviewed at assembly and expires after
    // its ninety-day review interval, whereupon `AgentHost::run` refuses each
    // agent and the cycle reports one `failed` line per agent — the same
    // line a bug in the analyst produces. Nothing halted, nothing paged, and
    // no series carried the fact. This proves the fact now has a number and
    // a sentence, and that neither is produced by a fresh roster.

    // The premise on a fresh roster: the panel convenes, nothing is refused,
    // and the gauge reads zero. Without this the assertions below could be
    // passing against a roster that is always reported unauthorised.
    let mut fresh = platform(PlatformConfig::default())?;
    let roster = fresh.organisation().roster().len();
    assert!(
        roster > 1,
        "the roster is empty; there is nothing to expire"
    );
    fresh.observe(bars("AAA", 120));
    let report = fresh.run_cycle(start());
    let reason = report.stage(Stage::Reason).expect("REASON reports");
    assert!(
        !reason.detail.contains("nothing in the queue"),
        "the panel did not convene on a fresh roster: {}",
        reason.detail
    );
    assert!(
        !reason.problems.iter().any(|p| p.contains("unauthorised")),
        "a fresh roster was reported unauthorised: {:?}",
        reason.problems
    );
    assert!(
        !reason.problems.iter().any(|p| p.contains("refused to run")),
        "a fresh roster had a run refused: {:?}",
        reason.problems
    );
    assert_eq!(
        recorded(&fresh).gauge(names::AGENT_MANIFESTS_EXPIRED, &labels([])),
        Some(0.0),
        "the expiry gauge was not recorded as zero on a fresh roster"
    );

    // The same assembly, first cycle one day past the review interval.
    let mut lapsed = platform(PlatformConfig::default())?;
    lapsed.observe(bars("AAA", 120));
    let later = start().saturating_add(Duration::from_days(91));
    let report = lapsed.run_cycle(later);
    let reason = report.stage(Stage::Reason).expect("REASON reports");
    assert!(
        !reason.detail.contains("nothing in the queue"),
        "the panel did not convene, so no run could be refused: {}",
        reason.detail
    );

    // The number: every manifest on the roster.
    assert_eq!(
        recorded(&lapsed).gauge(names::AGENT_MANIFESTS_EXPIRED, &labels([])),
        Some(roster as f64),
        "the expiry gauge does not count the whole lapsed roster"
    );
    // The sentence: one cycle-level line naming the organisation, not the
    // agents one by one as failures.
    let unauthorised: Vec<&String> = reason
        .problems
        .iter()
        .filter(|p| p.starts_with("the organisation is unauthorised"))
        .collect();
    assert_eq!(
        unauthorised.len(),
        1,
        "expected exactly one organisation-level line, got {:?}",
        reason.problems
    );
    assert!(
        unauthorised[0].contains(&format!("{roster} of {roster} agent manifest(s)")),
        "the line does not count the roster: {}",
        unauthorised[0]
    );
    assert!(
        unauthorised[0].contains("nothing here renews one"),
        "the line does not say a manifest is not auto-renewed: {}",
        unauthorised[0]
    );
    // And each refused run says it was refused, with the host's reason,
    // rather than reading as a failed analysis.
    let refused = reason
        .problems
        .iter()
        .filter(|p| p.contains("refused to run: ") && p.contains("expired"))
        .count();
    assert!(
        refused >= 1,
        "no run was reported as refused for an expired manifest: {:?}",
        reason.problems
    );
    assert!(
        !reason.problems.iter().any(|p| p.ends_with(" failed")),
        "a refused run still reads as a failure: {:?}",
        reason.problems
    );
    Ok(())
}

/// Where the router put the one decision a cycle made, and whether the panel
/// convened, read off the counter `place_reason_routing` writes.
///
/// The counter rather than the record because `Platform::reason_routing` is
/// private, and the counter is the surface an operator actually reads.
fn routing_placement(platform: &Platform) -> Vec<(String, String)> {
    recorded(platform)
        .series
        .iter()
        .filter(|series| series.name == names::REASON_ROUTINGS)
        .filter_map(|series| {
            Some((
                series.labels.get("tier")?.clone(),
                series.labels.get("outcome")?.clone(),
            ))
        })
        .collect()
}

/// Run one cycle over the same tape and return the REASON stage's detail beside
/// where the router placed the decision.
fn reason_over_the_same_tape(config: PlatformConfig) -> Result<(String, Vec<(String, String)>)> {
    let mut platform = platform(config)?;
    platform.observe(bars("AAA", 120));
    let report = platform.run_cycle(start());
    let reason = report
        .stage(Stage::Reason)
        .expect("REASON reports")
        .detail
        .clone();
    Ok((reason, routing_placement(&platform)))
}

#[test]
fn lowering_the_reasoning_confidence_bar_places_the_same_decision_on_a_cheaper_rung() -> Result<()>
{
    // `PlatformConfig::reasoning_confidence_bar` shipped as a documented
    // control that nothing consulted. The field, its default and its builder
    // existed; `Platform::reason_decision_context` handed the router
    // `opportunity.rank.confidence` instead, under a call-site comment arguing
    // for that — two contradictory arguments in the tree about one number, and
    // the one an operator could set was the one nothing read. That is the
    // `MaxExpectedShortfall` shape `.claude/rules/domains/risk-and-execution.md`
    // names by example, moved from a limit to a routing control.
    //
    // This test is what stops it coming back. It fails if the field is not
    // read, and it fails if the cap is applied anywhere other than the routing
    // requirement, because the only thing it looks at is where the router put
    // the decision.
    //
    // Two platforms, identical but for the bar, over one deterministic tape.
    // The requirement is the opportunity's own `rank.importance` capped by the
    // bar. This tape's head-of-queue opportunity carries an importance just
    // under 0.90, so at the shipped bar the cheapest rung that reaches it is
    // `multi_agent_reasoning` (resolving power 0.90) — the cap does not bind.
    // At 0.55 the cap binds and the cheapest rung that reaches 0.55 is
    // `statistical_model` (0.60), which is exactly the deliberate statement the
    // field's own documentation describes: a deployment that lowers it is
    // saying one agent's answer is good enough, and the router will then place
    // below the panel.
    let (shipped_detail, shipped) = reason_over_the_same_tape(PlatformConfig::default())?;
    let (lowered_detail, lowered) =
        reason_over_the_same_tape(PlatformConfig::default().with_reasoning_confidence_bar(0.55))?;

    // Premise: both cycles had something to reason about and both routed it.
    // On an empty queue REASON returns before it routes anything and the
    // labels below would be about a stage that never ran.
    for (label, detail, placement) in [
        ("shipped", &shipped_detail, &shipped),
        ("lowered", &lowered_detail, &lowered),
    ] {
        assert!(
            !detail.contains("nothing in the queue"),
            "the premise failed: the {label} cycle had an empty queue: {detail}"
        );
        assert_eq!(
            placement.len(),
            1,
            "the premise failed: the {label} cycle recorded {} routing decisions, not one",
            placement.len()
        );
    }

    assert_eq!(
        shipped[0],
        ("multi_agent_reasoning".to_string(), "convened".to_string()),
        "at the shipped 0.90 bar the router did not place this decision on the panel's own rung; \
         the requirement it was given is not the opportunity's importance — {shipped_detail}"
    );
    assert_eq!(
        lowered[0],
        ("statistical_model".to_string(), "convened".to_string()),
        "lowering the bar to 0.55 did not move where the router placed the decision, so the \
         configured bar is not reaching `DecisionContext::required_confidence_f64` — {lowered_detail}"
    );
    Ok(())
}

#[test]
fn a_reasoning_confidence_bar_that_is_not_a_probability_stops_the_decision_and_names_the_field()
-> Result<()> {
    // Refused rather than clamped, and refused where an operator will see it.
    // The requirement handed to the router is
    // `importance.min(reasoning_confidence_bar)` and importance is at most one,
    // so a bar above one would never bind: `DecisionContext::validate` would
    // pass, the routing would look ordinary, and a nonsense setting would live
    // in the deployment unremarked. That is the failure this refusal exists to
    // prevent, and it is why the check is the kernel's own rather than left to
    // the router's.
    let (detail, placement) =
        reason_over_the_same_tape(PlatformConfig::default().with_reasoning_confidence_bar(1.5))?;

    // Premise: there was a decision to refuse. An empty queue would produce
    // "nothing in the queue to reason about" and no routing record at all.
    assert!(
        !detail.contains("nothing in the queue"),
        "the premise failed: the queue was empty, so nothing was refused: {detail}"
    );
    assert!(
        detail.contains("the panel was not convened")
            && detail.contains("reasoning_confidence_bar")
            && detail.contains("(0, 1]"),
        "the stage does not say that the configured bar is what stopped it, or does not say what \
         to set instead: {detail}"
    );
    assert_eq!(
        placement,
        vec![("none".to_string(), "declined".to_string())],
        "a decision the platform refused to price was still recorded as placed somewhere: {detail}"
    );
    Ok(())
}

// --- point-in-time: the catalyst path's coverage claim -----------------------

/// A price series whose *last* return is the large one.
///
/// [`bars`] puts its jump two thirds of the way in, which is what the
/// statistical detectors want. The catalyst detector reasons about the latest
/// return against the distribution behind it, so a move it could be asked to
/// explain has to be the most recent one.
fn bars_with_a_final_jump(symbol: &str, count: usize) -> Vec<SensedRecord> {
    let mut price = 100.0_f64;
    (0..count)
        .map(|i| {
            let noise = ((i as f64 * 0.7548776662) % 1.0 - 0.5) * 0.004;
            let jump = if i + 1 == count { 0.18 } else { 0.0 };
            let open = price;
            price *= 1.0 + noise + jump;
            let at = start().saturating_sub(Duration::from_days((count - i) as i64));
            SensedRecord::Bar(Box::new(Bar {
                object_id: object(symbol),
                venue: "XNYS".to_string(),
                interval: Interval::Day,
                open_time: at,
                open: Decimal::from_f64(open).unwrap(),
                high: Decimal::from_f64(open.max(price) * 1.002).unwrap(),
                low: Decimal::from_f64(open.min(price) * 0.998).unwrap(),
                close: Decimal::from_f64(price).unwrap(),
                volume: dec!("1000000"),
                trade_count: 5_000,
                vwap: Decimal::from_f64((open + price) / 2.0),
                quality: DataQuality::default(),
            }))
        })
        .collect()
}

/// One macro release on `series`, which the platform learned at `ingested_at`.
///
/// `ingested_at` is the whole point: it becomes the market event's known-time,
/// and a known-time after the cycle's instant is a fact the platform could not
/// have held when it reasoned.
fn macro_release(series: &str, ingested_at: Timestamp) -> SensedRecord {
    SensedRecord::Macro(Box::new(MacroObservation {
        series_id: series.to_string(),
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
            ingested_at,
        ),
        quality: DataQuality::clean(),
        evidence_unretrievable: false,
    }))
}

/// Run one cycle over the same tape, differing only in when the one held
/// market event became knowable. Returns whether any unexplained move was
/// raised, and the DISCOVER stage's own account of the pass.
fn discover_over_an_event_known_at(ingested_at: Timestamp) -> Result<(bool, String, Vec<String>)> {
    let mut platform = platform(PlatformConfig::default())?;
    platform.observe(bars_with_a_final_jump("AAA", 120));
    // The release lands on BBB, not on AAA. It is therefore coverage of the
    // event stream and never a candidate explanation for AAA's move, which is
    // what isolates the coverage claim from the explanation itself.
    platform.observe(vec![macro_release(object("BBB").as_str(), ingested_at)]);
    assert_eq!(
        platform.market_events().len(),
        1,
        "the premise failed: the platform is not holding the release at all, so this test would \
         pass whatever the coverage rule did"
    );

    let report = platform.run_cycle(start());
    let discover = report
        .stage(Stage::Discover)
        .cloned()
        .expect("DISCOVER ran");
    let unexplained = platform.queue().iter().any(|opportunity| {
        opportunity
            .anomalies
            .iter()
            .any(|anomaly| anomaly.kind == AnomalyKind::UnexplainedMove)
    });
    Ok((unexplained, discover.detail, discover.problems))
}

#[test]
fn a_move_is_called_unexplained_only_when_the_event_stream_was_watched_by_the_instant_it_ran()
-> Result<()> {
    // The failure this prevents, and it was live: `stage_discover` attached
    // the held events whenever the working set was non-empty, and
    // `DetectionContext::with_events` then dropped every one of them whose
    // known-time was after `now` and recorded coverage anyway. A working set
    // holding nothing the platform could yet know therefore produced an empty
    // event set *with* coverage — precisely the state the kernel's own comment
    // says must never be claimed, because it is what licenses the catalyst
    // detector to call a move `UnexplainedMove`. One vendor clock running fast
    // was enough to manufacture "information is leaking on this name" out of
    // nothing, and nothing anywhere would have said so, because the dropping
    // is silent.
    //
    // What the record then did with the named event is the subject of
    // `an_event_stamped_in_the_future_is_named_once_and_then_aged_out_of_the_working_set`
    // below; this test is about the coverage claim alone.

    // The premise, and it has to come first: with the release knowable, the
    // detector does raise an unexplained move on this tape. Without this the
    // subject below would pass on a tape that never produced one.
    let (watched, watched_detail, _) =
        discover_over_an_event_known_at(start().saturating_sub(Duration::from_hours(6)))?;
    assert!(
        watched,
        "the premise failed: with the event stream watched, this tape raises no unexplained move, \
         so the subject asserts nothing — {watched_detail}"
    );

    // The subject: the same tape, the same event, one day later on the wire.
    let (unwatched, unwatched_detail, problems) =
        discover_over_an_event_known_at(start().saturating_add(Duration::from_days(1)))?;
    assert!(
        !unwatched,
        "a move was called unexplained on the strength of an event stream whose every record was \
         still in the future; \"no catalyst found\" is then a statement about our inputs and not \
         about the world — {unwatched_detail}"
    );

    // And it is said out loud, naming the record. A leak withheld in silence
    // leaves an operator reading a coverage line that quietly means nothing.
    let named: Vec<&String> = problems
        .iter()
        .filter(|problem| problem.contains("could not yet know"))
        .collect();
    assert_eq!(
        named.len(),
        1,
        "DISCOVER did not report the withheld record; its problems were {problems:?}"
    );
    assert!(
        named[0].contains(object("BBB").as_str()),
        "the refusal does not name the input, so nobody can take it back to the publisher: {}",
        named[0]
    );
    assert!(
        named[0].contains("no catalyst coverage was claimed"),
        "the refusal does not say that coverage was withheld, which is the consequence an \
         operator has to know about: {}",
        named[0]
    );
    Ok(())
}

/// Hold one macro release known at `ingested_at`, then run `cycles` cycles an
/// hour apart from `start()`, returning each cycle's DISCOVER problems and how
/// many market events the platform still holds at the end.
///
/// The cycles are spaced rather than repeated at one instant because the
/// platform refuses a cycle asked for as of an instant it has already reasoned
/// past, and a helper that tripped that refusal would report an empty problem
/// list for the wrong reason.
fn discover_problems_over_cycles(
    ingested_at: Timestamp,
    cycles: usize,
) -> Result<(Vec<Vec<String>>, usize)> {
    let mut platform = platform(PlatformConfig::default())?;
    platform.observe(bars_with_a_final_jump("AAA", 120));
    platform.observe(vec![macro_release(object("BBB").as_str(), ingested_at)]);
    let mut problems = Vec::new();
    for cycle in 0..cycles {
        let at = start().saturating_add(Duration::from_hours(cycle as i64));
        let report = platform.run_cycle(at);
        problems.push(
            report
                .stage(Stage::Discover)
                .cloned()
                .expect("DISCOVER ran")
                .problems,
        );
    }
    Ok((problems, platform.market_events().len()))
}

#[test]
fn an_event_stamped_in_the_future_is_named_once_and_then_aged_out_of_the_working_set() -> Result<()>
{
    // The defect, and it was live: `stage_discover`'s retention line reads
    // `now.since(event.known_at()) <= MARKET_EVENT_RETENTION`, and
    // `Timestamp::since` saturates at zero. Every event stamped in the future
    // therefore measured zero seconds old, zero is inside every window, and
    // the working set could not expire one however far out it was stamped.
    // Once the leakage detector was wired into this stage the consequence
    // became loud rather than silent: one mis-stamped vendor record produced
    // the same DISCOVER problem on every cycle for the life of the process —
    // a finding an operator can neither clear nor act on, which is how a real
    // finding gets tuned out.
    //
    // Ten years out, so no plausible retention window could reach it by
    // ageing alone.
    let (problems, held) =
        discover_problems_over_cycles(start().saturating_add(Duration::from_days(3_650)), 2)?;

    // Premise: the first cycle really did find it and say so. Without this
    // the second assertion passes on a platform that never held the event.
    let first: Vec<&String> = problems[0]
        .iter()
        .filter(|problem| problem.contains("could not yet know"))
        .collect();
    assert_eq!(
        first.len(),
        1,
        "the premise failed: the first cycle named no unknowable event, so the silence on the \
         second cycle proves nothing — {:?}",
        problems[0]
    );
    assert!(
        first[0].contains("dropped"),
        "the problem does not say the record left the working set, so an operator reading it \
         would wait for it to ripen instead of going back to the publisher: {}",
        first[0]
    );

    // The property: it is said once, not once per cycle for ever.
    let second: Vec<&String> = problems[1]
        .iter()
        .filter(|problem| problem.contains("could not yet know"))
        .collect();
    assert!(
        second.is_empty(),
        "a future-stamped event is still in the working set a cycle later, so the DISCOVER \
         problem repeats for the life of the process: {:?}",
        problems[1]
    );
    assert_eq!(
        held, 0,
        "the platform still holds {held} market event(s) it could not know, so the working set \
         grows with every mis-stamped record a feed sends"
    );
    Ok(())
}

#[test]
fn an_event_the_platform_could_already_know_is_kept_by_the_same_retention_pass() -> Result<()> {
    // The half that makes the ageing above a control rather than an outage.
    // A retention pass that dropped everything would satisfy the test above
    // exactly as well as the correct one does, and it would silently empty
    // the catalyst path on every cycle — a platform that explains no move,
    // which reads on a dashboard as a quiet market.
    //
    // Same tape, same release, knowable six hours before the first cycle.
    let (problems, held) =
        discover_problems_over_cycles(start().saturating_sub(Duration::from_hours(6)), 2)?;

    assert_eq!(
        held, 1,
        "a knowable event was aged out of the working set with the unknowable ones"
    );
    for (cycle, problems) in problems.iter().enumerate() {
        assert!(
            !problems.iter().any(|p| p.contains("could not yet know")),
            "cycle {cycle} called a knowable event unknowable: {problems:?}"
        );
    }
    Ok(())
}

// --- the DISCOVER-to-REASON funnel, as a series ------------------------------

#[test]
fn the_funnel_from_opportunity_to_reviewed_hypothesis_is_recorded_and_not_only_narrated()
-> Result<()> {
    // Five names in `qip_observability::metrics::names` were declared and
    // recorded by nothing: `qip_opportunities_detected_total`,
    // `qip_hypotheses_{created,approved,rejected}_total` and
    // `qip_hypothesis_confidence`. A name in that module reads as a series the
    // platform publishes, and a dashboard built on one of them would have
    // charted an empty descriptor for ever.
    //
    // What the funnel buys, beyond tidiness: a platform that has stopped
    // finding anything and a platform whose review refuses everything both
    // submit zero orders, and the order count cannot tell them apart. These
    // can.
    let mut platform = platform(PlatformConfig::default())?;

    // The premise: nothing is recorded before a cycle runs, so every number
    // below is this cycle's rather than an assembly-time constant.
    let before = recorded(&platform);
    assert_eq!(before.counter_total(names::OPPORTUNITIES_DETECTED), 0);
    assert_eq!(before.counter_total(names::HYPOTHESES_CREATED), 0);

    platform.observe(bars("AAA", 120));
    let report = platform.run_cycle(start());

    let discover = report.stage(Stage::Discover).expect("DISCOVER reports");
    let snapshot = recorded(&platform);
    // The stage's own count of what it found and the counter are two accounts
    // of one cycle. Two independent claims about the same fact will disagree,
    // and the louder one — the number on a chart — will be wrong.
    assert_eq!(
        snapshot.counter_total(names::OPPORTUNITIES_DETECTED),
        discover.produced as u64,
        "the opportunity counter and the DISCOVER stage disagree about the same pass: {}",
        discover.detail
    );
    assert!(
        discover.produced > 0,
        "the premise failed: this tape raised no opportunity, so the counter asserts nothing — {}",
        discover.detail
    );

    let reason = report.stage(Stage::Reason).expect("REASON reports");
    assert!(
        !reason.detail.contains("nothing in the queue"),
        "the premise failed: REASON never convened, so no hypothesis could be counted: {}",
        reason.detail
    );

    let created = snapshot.counter_total(names::HYPOTHESES_CREATED);
    let approved = snapshot.counter_total(names::HYPOTHESES_APPROVED);
    let rejected = snapshot.counter_total(names::HYPOTHESES_REJECTED);
    assert_eq!(
        created, 1,
        "REASON synthesised a hypothesis and did not count it: {}",
        reason.detail
    );
    // The invariant that makes the two verdict counters readable together: a
    // hypothesis is either actionable or it is not, and every one created is
    // counted exactly once on one side. A recording site that counted only
    // approvals would leave a review stage refusing everything looking
    // identical to a detector that had gone quiet.
    assert_eq!(
        approved + rejected,
        created,
        "a synthesised hypothesis was counted neither approved nor rejected, so the two verdict \
         series cannot be read against the denominator: {}",
        reason.detail
    );
    // And the side it landed on is the side REASON itself reported. The sum
    // above survives the two counters being swapped; this does not, and a
    // dashboard reading rejections as approvals is the reading that would send
    // an operator looking for the wrong problem entirely.
    let stage_said_rejected = reason
        .problems
        .iter()
        .any(|problem| problem.starts_with("rejected on review"));
    assert_eq!(
        (approved, rejected),
        if stage_said_rejected { (0, 1) } else { (1, 0) },
        "the verdict counters and the REASON stage disagree about the same hypothesis; the stage \
         said {} — {} / {:?}",
        if stage_said_rejected {
            "rejected"
        } else {
            "actionable"
        },
        reason.detail,
        reason.problems
    );

    // And the confidence review actually produced, as a distribution rather
    // than as whichever cycle happened to be last before a scrape.
    let confidence = snapshot
        .histogram(names::HYPOTHESIS_CONFIDENCE, &labels([]))
        .expect("the hypothesis confidence histogram was never observed into");
    assert_eq!(
        confidence.count, created,
        "one observation per hypothesis created is the whole contract of this histogram"
    );
    assert!(
        confidence.mean() > 0.0 && confidence.mean() <= 1.0,
        "a confidence outside (0, 1] is not a probability: {}",
        confidence.mean()
    );
    Ok(())
}

// --- the configured agent review interval ------------------------------------

#[test]
fn a_deployment_whose_agent_review_interval_the_roster_does_not_honour_refuses_to_assemble()
-> Result<()> {
    // `PlatformConfig::agent_review_interval` shipped documented — "how long
    // an agent authorisation is valid before review" — defaulted to ninety
    // days, and read by nothing at all. The interval that actually expires a
    // manifest was a literal in `qip_investment_agents::manifests`. Two claims
    // about one fact, and the one an operator could edit governed nothing:
    // exactly the shape `.claude/rules/domains/risk-and-execution.md` names by
    // example, and the one `PlatformConfig`'s own comment on
    // `reasoning_confidence_bar` forbids — "say where a number is read, or
    // delete it".
    //
    // The premise, first, because a gate that refuses everything is not a
    // gate: the shipped pair agrees, so the default assembles.
    let shipped = PlatformConfig::default();
    assert_eq!(
        shipped.agent_review_interval,
        Duration::from_days(90),
        "the shipped default moved; this test's arithmetic below assumes ninety days"
    );
    platform(shipped)?;

    // And the subject: a deployment that states a different term is stopped,
    // rather than started with two answers to how long an agent may act.
    let error = platform(PlatformConfig {
        agent_review_interval: Duration::from_days(60),
        ..PlatformConfig::default()
    })
    .expect_err("a configuration disagreeing with every manifest still assembled");
    let message = error.message();
    assert!(
        message.contains("agent_review_interval"),
        "the refusal does not name the field an operator has to change: {message}"
    );
    assert!(
        message.contains("60 day(s)") && message.contains("90"),
        "the refusal does not put both numbers in front of the reader, so it does not say which \
         of the two is wrong: {message}"
    );
    assert!(
        message.contains("manifests"),
        "the refusal does not say where the authoritative interval lives, which is the one thing \
         the operator needs next: {message}"
    );
    Ok(())
}

// --- lineage completeness (R12-OBS-7129) --------------------------------------

/// The `data-provenance-lineage-completeness` objective was declared, given a
/// gauge, and fed by nothing: every binary evaluated it unmeasured, so a deep
/// brain absorbing connector records with no lineage at all read the same as
/// one that logged every record under its ingestion correlation id. The
/// platform now counts each received record by whether its lineage reached
/// the event log, at the two doors a record comes in by.
#[test]
fn lineage_completeness_counts_records_logged_under_a_lineage_against_records_handed_in_bare()
-> Result<()> {
    use qip_observability::critical_paths::critical_path_slos;
    let path = critical_path_slos()
        .into_iter()
        .find(|path| path.slo.name == "data-provenance-lineage-completeness")
        .expect("the catalogue carries the lineage objective");
    let mut platform = platform(PlatformConfig::default())?;
    // The premise: nothing is measured before a record arrives, so the counts
    // below are this test's records and not a fixture's.
    assert_eq!(path.counts(&recorded(&platform)), (0, 0));

    let linked = bars("AAA", 30);
    let received = linked.len() as u64;
    platform.observe_fresh(linked, "test-feed", start());
    let snapshot = recorded(&platform);
    assert_eq!(
        path.counts(&snapshot),
        (received, received),
        "records observed under a lineage the log accepted are all linked"
    );
    let status = path.evaluate(received, received);
    assert!(status.is_observed() && status.is_met);

    let bare = bars("AAA", 10);
    let unlinked = bare.len() as u64;
    platform.observe(bare);
    let snapshot = recorded(&platform);
    assert_eq!(
        path.counts(&snapshot),
        (received, received + unlinked),
        "records handed in with no lineage are counted, and counted bad"
    );
    let (good, total) = path.counts(&snapshot);
    assert!(
        !path.evaluate(good, total).is_met,
        "a quarter of the records unlinked cannot meet a 99.9% objective"
    );
    assert_eq!(
        snapshot.gauge(names::DATA_LINEAGE_COMPLETENESS, &labels([])),
        Some(received as f64 / (received + unlinked) as f64)
    );
    Ok(())
}

/// R12-GOV-6127: an order naming only blank hypotheses traces to nothing —
/// the shape of an order justified by nothing but the trade — and is
/// refused like one naming none. Mutation: in `Order::validate`, test
/// `is_empty()` alone again and the blank order is admitted.
#[test]
fn an_order_naming_only_blank_hypotheses_is_refused_like_one_naming_none() -> Result<()> {
    let mut platform = priced_platform(PlatformConfig::default())?;
    let blank = platform.order_from(
        object("AAA"),
        Side::Buy,
        dec!("1000"),
        dec!("100"),
        "prop-1",
        vec!["  ".to_string(), String::new()],
        start(),
    );
    let error = platform.submit_order(blank, start()).unwrap_err();
    assert!(
        error.message().contains("traces to no hypothesis"),
        "{}",
        error.message()
    );
    Ok(())
}

/// R12-WORLD-3036: the self-model holds the platform's operational health and
/// its capability boundary, fed by the kernel, beside its record of graded
/// forecasts. A halted kernel and a degraded table (on a fresh platform the
/// self-model row reads unavailable, since nothing has been graded) appear in
/// the health reading after the cycle. The reading clears once the halt does.
/// The boundary is the classes the admitted universe holds an instrument in.
/// The shipped registry registers every class, so "unregistered" here means
/// outside what the platform can act on: a class this universe holds nothing
/// in, and a name that is no class at all, both read outside, and the
/// universe's own classes read inside.
///
/// Mutations: skip `observe_own_health` in `run_cycle` -- there is no
/// reading after the cycle; read `halted` as `false` -- the halted cycle
/// reads healthy on that count; declare every `AssetClass` as the boundary,
/// as a registry-derived one would -- no class reads outside it.
#[test]
fn a_halted_kernel_and_a_stale_area_appear_in_the_self_models_health_and_an_unregistered_class_lies_outside_its_boundary()
-> Result<()> {
    use qip_contracts::degradation::{Capability, Freshness};
    use qip_financial::asset_class::AssetClass;
    use qip_learning_engine::self_model::BoundaryReading;

    let mut platform = platform(PlatformConfig::default())?;
    let readings: Vec<(AssetClass, BoundaryReading)> = AssetClass::ALL
        .into_iter()
        .map(|class| (class, platform.self_model().boundary_of(class.as_str())))
        .collect();
    assert!(
        readings
            .iter()
            .all(|(_, r)| *r != BoundaryReading::Undeclared),
        "the kernel declared no boundary: {readings:?}"
    );
    assert!(
        readings.iter().any(|(_, r)| *r == BoundaryReading::Inside),
        "no registered class reads inside the boundary: {readings:?}"
    );
    assert!(
        readings.iter().any(|(_, r)| *r == BoundaryReading::Outside),
        "every class reads inside the boundary, so it bounds nothing: {readings:?}"
    );
    assert_eq!(
        platform.self_model().boundary_of("not-an-asset-class"),
        BoundaryReading::Outside
    );
    assert!(
        platform.self_model().health().is_none(),
        "premise: no reading before the first cycle"
    );

    platform.autonomy_mut().kill_switch_mut().trip_global(
        start(),
        "operator",
        "a halt the self-model must see".to_string(),
    );
    assert!(
        platform.autonomy().kill_switch().is_globally_tripped(),
        "premise"
    );
    let halted_at = start().saturating_add(Duration::from_mins(5));
    platform.run_cycle(halted_at);
    let health = platform
        .self_model()
        .health()
        .expect("a cycle leaves a health reading")
        .clone();
    assert_eq!(health.observed_at, halted_at);
    assert!(health.halted, "the halted kernel is not in the self-model");
    assert_eq!(
        health.degraded.get(&Capability::SelfModel),
        Some(&Freshness::Unavailable),
        "a self-model with nothing graded is a stale area the reading must name: {:?}",
        health.degraded
    );
    assert!(!health.is_healthy());

    let cleared_at = start().saturating_add(Duration::from_mins(10));
    platform.autonomy_mut().kill_switch_mut().clear_global(
        &OperatorIdentity::verified("operator-a", "desk", cleared_at),
        cleared_at,
    )?;
    platform.run_cycle(start().saturating_add(Duration::from_mins(15)));
    let after = platform.self_model().health().expect("a reading");
    assert!(!after.halted, "the reading kept a halt that has cleared");
    Ok(())
}

/// R12-AGENCY-10063 on the default cycle: when the agent runtime refuses
/// every run — here a roster past its review interval, the outage an
/// in-process runtime can actually have — the panel degrades to the
/// organisation's bounded backlog, the cycle runs all eight stages, and an
/// order the platform holds is still accepted and worked. Nothing in ACT
/// waits on the organisation. Cycles under a lapse that lasts hold one
/// backlog entry per agent, never one per cycle, and never more than the
/// backlog's capacity.
///
/// Mutation: delete the `self.backlog.defer(..)` arm for `RunStatus::Refused`
/// in `Organisation::dispatch` — the backlog stays empty and the per-agent
/// assertion fails. Verified and restored.
#[test]
fn a_lapsed_panel_is_deferred_to_a_bounded_backlog_and_the_cycle_still_acts() -> Result<()> {
    let mut platform = platform(PlatformConfig::default())?;
    let roster = platform.organisation().roster().len();
    assert!(roster > 1, "nothing to defer");
    assert!(
        platform.organisation().backlog().is_empty(),
        "premise: nothing deferred at assembly"
    );
    platform.observe(bars("AAA", 120));
    let later = start().saturating_add(Duration::from_days(91));

    let report = platform.run_cycle(later);
    let reason = report.stage(Stage::Reason).expect("REASON reports");
    assert!(
        !reason.detail.contains("nothing in the queue"),
        "premise: the panel did not convene, so no run could be refused: {}",
        reason.detail
    );
    assert!(!report.halted, "a refused panel halted the platform");
    assert_eq!(
        report.stages.len(),
        8,
        "a stage did not run: {:?}",
        report.stages
    );
    assert!(report.stage(Stage::Act).is_some(), "ACT did not run");

    // Every run the host refused is on the backlog, once. Counted from the
    // audit trail rather than the roster: an agent that declines the brief
    // as out of scope is never handed to the host and so is never refused.
    let refused: std::collections::BTreeSet<&str> = platform
        .organisation()
        .audit()
        .records()
        .iter()
        .filter(|run| matches!(run.status, qip_agents::runtime::RunStatus::Refused { .. }))
        .map(|run| run.agent_id.as_str())
        .collect();
    assert!(
        refused.len() >= roster / 2,
        "premise: the lapsed roster was not refused: {} of {roster}",
        refused.len()
    );
    let backlog = platform.organisation().backlog();
    assert_eq!(
        backlog.len(),
        refused.len(),
        "one deferred run per refused agent"
    );
    for agent in &refused {
        let pending = backlog
            .pending(agent)
            .unwrap_or_else(|| panic!("{agent} is not on the backlog"));
        assert_eq!(pending.attempts, 1, "{agent}");
    }
    assert!(backlog.len() <= backlog.capacity());

    // Execution is unaffected: an order is accepted while the panel is down.
    let order = platform.order_from(
        object("AAA"),
        Side::Buy,
        dec!("10"),
        dec!("100"),
        "prop-backlog",
        vec!["hyp-backlog".to_string()],
        later,
    );
    platform.submit_order(order, later).map_err(|error| {
        qip_core::error::Error::invalid(format!(
            "an order was refused while the panel was deferred: {}",
            error.message()
        ))
    })?;

    // A lapse that lasts does not grow the backlog past its bound.
    let capacity = platform.organisation().backlog().capacity();
    for day in 1..=6 {
        platform.observe(bars("AAA", 120 + day));
        let report = platform.run_cycle(later.saturating_add(Duration::from_days(day as i64)));
        assert!(!report.halted);
        assert!(platform.organisation().backlog().len() <= capacity);
    }
    Ok(())
}

/// R12-REASON-3023 on the default cycle: the self-exploitation probe reads
/// the platform's own fills, and the kernel is what puts them there —
/// `brief_the_desk_on_executions`, before every REASON. An order filled on
/// one cycle is on the desk when the next panel convenes, and the probe's
/// finding counts it. Without the feed the probe would report nothing
/// examined on every cycle of every deployment while the organisation test
/// above, on a hand-built desk, kept passing.
///
/// Mutation: delete `self.brief_the_desk_on_executions();` from
/// `stage_reason` — the probe reports no data on every cycle and the
/// `fills_scanned` assertion fails. Verified and restored.
#[test]
fn a_fill_the_platform_made_is_on_the_desk_for_the_self_exploitation_probe_next_cycle() -> Result<()>
{
    use qip_investment_agents::ids;
    let mut platform = platform(PlatformConfig::default())?;
    platform.observe(bars("AAA", 120));
    let first = platform.run_cycle(start());
    assert!(
        !first
            .stage(Stage::Reason)
            .expect("REASON reports")
            .detail
            .contains("nothing in the queue"),
        "premise: the panel convenes on this fixture"
    );
    let probe_findings = |platform: &Platform| -> Vec<f64> {
        platform
            .organisation()
            .audit()
            .for_agent(ids::SELF_EXPLOITATION)
            .iter()
            .filter_map(|run| run.finding.as_ref())
            .filter_map(|finding| {
                finding
                    .facts
                    .iter()
                    .find(|fact| fact.label == "fills_scanned")
                    .map(|fact| fact.value)
            })
            .collect()
    };
    // Premise: before any fill the probe examined nothing.
    assert!(
        probe_findings(&platform).is_empty(),
        "the probe counted fills before the platform made any: {:?}",
        probe_findings(&platform)
    );

    let later = start().saturating_add(Duration::from_days(1));
    let order = platform.order_from(
        object("AAA"),
        Side::Buy,
        dec!("10"),
        dec!("100"),
        "prop-probe",
        vec!["hyp-probe".to_string()],
        later,
    );
    platform
        .submit_order(order, later)
        .map_err(|error| qip_core::error::Error::invalid(error.message().to_string()))?;
    let mut counted = Vec::new();
    for day in 1..=4i64 {
        platform.observe(bars("AAA", 120 + day as usize));
        platform.run_cycle(start().saturating_add(Duration::from_days(day)));
        counted = probe_findings(&platform);
        if counted.iter().any(|fills| *fills >= 1.0) {
            break;
        }
    }
    assert!(
        !platform.orders().fills().is_empty(),
        "premise: the order filled, so there is an execution to show the probe"
    );
    assert!(
        counted.iter().any(|fills| *fills >= 1.0),
        "the probe never saw the platform's own fill: {counted:?}"
    );
    Ok(())
}

/// R12-REASON-3023 on the default cycle: the model-failure probe reads the
/// forecasters the tournament holds a question from, and the kernel is what
/// puts them on the desk — `brief_the_desk_on_models`, before every REASON.
/// The first cycle's hypothesis opens a question many forecasters answer;
/// on the next convened panel the probe examines them. Without the feed the
/// probe would report nothing examined on every cycle of every deployment
/// while the organisation test, on a hand-built desk, kept passing.
///
/// Mutation: delete `self.brief_the_desk_on_models();` from `stage_reason`
/// — the probe reports no data on every cycle and the assertion fails.
/// Verified and restored.
#[test]
fn the_tournaments_forecasters_are_on_the_desk_for_the_model_failure_probe_next_cycle() -> Result<()>
{
    use qip_investment_agents::ids;
    let mut platform = platform(PlatformConfig::default())?;
    platform.observe(bars("AAA", 120));
    let first = platform.run_cycle(start());
    assert!(
        !first
            .stage(Stage::Reason)
            .expect("REASON reports")
            .detail
            .contains("nothing in the queue"),
        "premise: the panel convenes on this fixture"
    );
    assert!(
        platform
            .model_tournament()
            .open_questions()
            .next()
            .is_some(),
        "premise: the first cycle opened a question the forecasters answered"
    );
    let examined = |platform: &Platform| -> Vec<f64> {
        platform
            .organisation()
            .audit()
            .for_agent(ids::MODEL_FAILURE)
            .iter()
            .filter_map(|run| run.finding.as_ref())
            .filter_map(|finding| {
                finding
                    .facts
                    .iter()
                    .find(|fact| fact.label == "models_examined")
                    .map(|fact| fact.value)
            })
            .collect()
    };
    let mut counted = Vec::new();
    for day in 1..=4i64 {
        platform.observe(bars("AAA", 120 + day as usize));
        platform.run_cycle(start().saturating_add(Duration::from_days(day)));
        counted = examined(&platform);
        if counted.iter().any(|models| *models >= 1.0) {
            break;
        }
    }
    assert!(
        counted.iter().any(|models| *models >= 1.0),
        "the probe never saw the tournament's forecasters: {counted:?}"
    );
    Ok(())
}

/// R12-REASON-3023 on the default cycle: the manipulation probe examines the
/// tape the platform has sensed, not only a hand-built desk's. The kernel's
/// fixture has bars and no book, so the tape arm is what counts the
/// instrument.
#[test]
fn the_sensed_tape_is_examined_by_the_manipulation_probe_on_the_cycle() -> Result<()> {
    use qip_investment_agents::ids;
    let mut platform = platform(PlatformConfig::default())?;
    platform.observe(bars("AAA", 120));
    let report = platform.run_cycle(start());
    assert!(
        !report
            .stage(Stage::Reason)
            .expect("REASON reports")
            .detail
            .contains("nothing in the queue"),
        "premise: the panel convenes on this fixture"
    );
    let examined: Vec<f64> = platform
        .organisation()
        .audit()
        .for_agent(ids::MANIPULATION)
        .iter()
        .filter_map(|run| run.finding.as_ref())
        .filter_map(|finding| {
            finding
                .facts
                .iter()
                .find(|fact| fact.label == "instruments_examined")
                .map(|fact| fact.value)
        })
        .collect();
    assert!(
        examined.iter().any(|count| *count >= 1.0),
        "the probe examined nothing on the cycle: {examined:?}"
    );
    Ok(())
}
