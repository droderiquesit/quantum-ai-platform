//! The SIMULATE stage stresses the book it actually holds.
//!
//! Until 2026-09-08 the stage counted how many closes it had accumulated and
//! did nothing with them. `StressTester`, `standard_library`,
//! `ScenarioResult::breaches` and `RiskDecomposition::effective_bets` were
//! built, tested, and reached by nothing outside tests — machinery that
//! executed and measured nothing, which is the shape this repository names by
//! example in `MaxExpectedShortfall`.
//!
//! What is asserted here is the wire and the two honest limits on it: a
//! position the factor could not be measured for is *counted as unmodelled*
//! rather than dropped or treated as immune, and a scenario that would take
//! more than the tolerance out of the book is raised as a problem on the stage
//! rather than filed in a report nobody reads.

// The workspace denies `panic_in_result_fn` for production code, where an
// assertion that aborts a `Result`-returning function is a bug. In a test the
// assertion is the deliverable.
#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_core::error::Result;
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
use qip_market_ingestion::adapter::SensedRecord;
use qip_observability::Telemetry;
use qip_risk::limits::{Limit, LimitKind, LimitSet};

// --- fixtures ---------------------------------------------------------------

/// A liquid listed name, stated rather than inherited: `LiquidityProfile` has
/// no `Default`, because the controls that read it are the ones whose job is
/// to veto trading.
fn fixture_liquidity() -> qip_financial::costs::LiquidityProfile {
    qip_financial::costs::LiquidityProfile::listed(Decimal::from_int(5_000_000), 3.0)
}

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
    LimitSet::new("stress-test").with(
        Limit::new("max-leverage", LimitKind::MaxLeverage { limit: 2.0 })
            .with_rationale("gross exposure is capped at 2x equity"),
    )
}

fn platform() -> Result<Platform> {
    let config = PlatformConfig::default();
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let mut platform = Platform::new(config, context, Telemetry::silent(), universe(), limits())?;
    // R12-RISK-4096: an order on an instrument nothing has priced is refused,
    // so each listed instrument has observed its catalogue price as a close.
    platform.observe_listed_closes(start());
    Ok(platform)
}

/// Daily bars whose returns are not all the same.
///
/// The `phase` shifts the pseudo-random walk so two instruments do not share
/// one return series: a factor estimated from identical series has zero
/// variance, every beta is refused, and a test built on that would assert the
/// refusal path while claiming to assert the model.
fn bars(symbol: &str, count: i64, phase: f64) -> Vec<Bar> {
    bars_with_noise(symbol, count, phase, 0.02)
}

/// [`bars`] with the noise's full width given: `0.02` is `bars`' own tape,
/// and a wider one is a more volatile name with the same shape.
fn bars_with_noise(symbol: &str, count: i64, phase: f64, width: f64) -> Vec<Bar> {
    let mut price = 100.0_f64;
    (0..count)
        .map(|i| {
            let noise = ((i as f64 * 0.7548776662 + phase) % 1.0 - 0.5) * width;
            let open = price;
            price *= 1.0 + noise;
            let at = start().saturating_sub(Duration::from_days(count - i));
            Bar {
                object_id: object(symbol),
                venue: "XNYS".to_string(),
                interval: Interval::Day,
                open_time: at,
                open: Decimal::from_f64(open).expect("finite"),
                high: Decimal::from_f64(open.max(price) * 1.002).expect("finite"),
                low: Decimal::from_f64(open.min(price) * 0.998).expect("finite"),
                close: Decimal::from_f64(price).expect("finite"),
                volume: dec!("1000000"),
                trade_count: 5_000,
                vwap: Decimal::from_f64((open + price) / 2.0),
                quality: DataQuality::default(),
            }
        })
        .collect()
}

fn observations(symbol: &str, count: i64, phase: f64) -> Vec<SensedRecord> {
    bars(symbol, count, phase)
        .into_iter()
        .map(|bar| SensedRecord::Bar(Box::new(bar)))
        .collect()
}

/// Take a position in `symbol` through the control path, so the book holds it.
///
/// The quantity is a parameter because the loss a scenario produces is a
/// fraction of *equity*, so how much of the book is at risk is the premise of
/// any assertion about a tolerance being breached.
fn buy(platform: &mut Platform, symbol: &str, quantity: Decimal, at: Timestamp) -> Result<()> {
    let order = platform.order_from(
        object(symbol),
        Side::Buy,
        quantity,
        dec!("100"),
        "prop-stress",
        vec!["hyp-stress".to_string()],
        at,
    );
    platform.submit_order(order, at)
}

fn sell(platform: &mut Platform, symbol: &str, quantity: Decimal, at: Timestamp) -> Result<()> {
    let order = platform.order_from(
        object(symbol),
        Side::Sell,
        quantity,
        dec!("100"),
        "prop-stress",
        vec!["hyp-stress".to_string()],
        at,
    );
    platform.submit_order(order, at)
}

// --- the wire ---------------------------------------------------------------

#[test]
fn the_simulate_stage_stresses_the_open_book_against_the_standard_library() -> Result<()> {
    let mut platform = platform()?;
    // The premise first: with no history and no position the stage has nothing
    // to stress, and says so rather than reporting a book that survives
    // everything. A test that only asserted the populated case would pass
    // against an implementation that always reported a stress result.
    let quiet = platform.run_cycle(start());
    assert!(
        platform.stress_report().is_none(),
        "an empty book must produce no stress report, not an empty one"
    );
    let simulate = quiet
        .stage(Stage::Simulate)
        .expect("the cycle runs every stage");
    assert_eq!(
        simulate.produced, 0,
        "no scenario can have been applied: {}",
        simulate.detail
    );

    platform.observe(observations("AAA", 120, 0.0));
    platform.observe(observations("BBB", 120, 0.31));
    buy(&mut platform, "AAA", dec!("100"), start())?;

    let report = platform.run_cycle(start().saturating_add(Duration::from_days(1)));
    let simulate = report
        .stage(Stage::Simulate)
        .expect("the cycle runs every stage");

    let stress = platform
        .stress_report()
        .expect("a book with a position and history is stressed");
    let library = qip_simulation_engine::scenario::standard_library();
    for entry in &library {
        assert!(
            stress.scenarios.iter().any(|r| r.scenario == entry.name),
            "library scenario {} was not applied, only a subset",
            entry.name
        );
    }
    // The library plus the one composed event (R12-RISK-3103), nothing else.
    assert_eq!(stress.scenarios.len(), library.len() + 1);
    // The stage is billed for both halves of what it did. Counting only the
    // scenarios was a regression: a platform with a long tape and no position
    // then reported producing nothing, and a blind cycle cost the same as a
    // sighted one.
    assert!(
        simulate.produced > stress.scenarios.len(),
        "produced must count the history resampled as well as the scenarios \
         applied: {}",
        simulate.detail
    );
    assert_eq!(
        stress.modelled_positions, 1,
        "the held position carries a beta from the tape: {}",
        simulate.detail
    );

    // Worst first, and the ordering is what makes `worst()` meaningful.
    let worst = stress.worst().expect("scenarios were applied");
    assert!(
        stress
            .scenarios
            .iter()
            .all(|other| other.loss_fraction <= worst.loss_fraction),
        "the report is ordered worst loss first"
    );
    // The equity-style shocks reach the position rather than leaving it on the
    // `unmodelled` list — the whole point of the factor model behind this.
    assert!(
        worst.unmodelled.is_empty(),
        "a position with a beta is stressed, not listed unmodelled: {:?}",
        worst.unmodelled
    );
    assert!(
        worst.loss_fraction > 0.0,
        "an equity shock against a long position loses money: {}",
        worst.summarise()
    );

    // And the decomposition reports over real contributions rather than the
    // zero it returned while `factor_betas` was empty everywhere.
    let decomposition = stress
        .decomposition
        .as_ref()
        .expect("a modelled position gives the single-factor model a row");
    assert!(
        decomposition.effective_bets() > 0.0,
        "effective breadth over one real contribution is positive, not the \
         zero an empty contribution map returns"
    );
    Ok(())
}

#[test]
fn a_scenario_that_would_take_a_fifth_of_the_book_is_raised_as_a_problem() -> Result<()> {
    // `ScenarioResult::breaches` existed with no production caller: a stress
    // run could report a catastrophic loss and the stage would file it beside
    // a clean bill of health. The tolerance is not a limit — nothing is
    // refused — but a cycle in which the 2008 scenario halves the book must
    // not read like a quiet one.
    let mut platform = platform()?;
    platform.observe(observations("AAA", 120, 0.0));
    platform.observe(observations("BBB", 120, 0.31));
    // Forty thousand units of each at 100: eight million of gross against a
    // ten-million book, so the 2008 scenario's equity shock is worth about
    // a quarter of equity. A token position would lose a fraction of a
    // percent and the tolerance would never be reached — the premise of this
    // test is that the book is big enough to fail.
    buy(&mut platform, "AAA", dec!("40000"), start())?;
    buy(&mut platform, "BBB", dec!("40000"), start())?;

    let report = platform.run_cycle(start().saturating_add(Duration::from_days(1)));
    let simulate = report
        .stage(Stage::Simulate)
        .expect("the cycle runs every stage");
    let stress = platform.stress_report().expect("the book is stressed");

    // Assert the premise before the property: at least one scenario must
    // actually breach, or the absence of a problem would prove nothing.
    let breaching: Vec<&str> = stress
        .scenarios
        .iter()
        .filter(|result| result.breaches(0.20))
        .map(|result| result.scenario.as_str())
        .collect();
    assert!(
        !breaching.is_empty(),
        "the standard library must contain a scenario this book fails: {}",
        simulate.detail
    );
    for scenario in breaching {
        assert!(
            simulate
                .problems
                .iter()
                .any(|problem| problem.contains(scenario)),
            "scenario {scenario} breached and the stage said nothing: {:?}",
            simulate.problems
        );
    }
    Ok(())
}

#[test]
fn a_position_the_factor_cannot_measure_is_counted_unmodelled_and_not_dropped() -> Result<()> {
    // The failure this prevents: a book of two positions where one carries no
    // beta, reported as a loss over "the book". The loss is over one position
    // and the other was stressed by nothing, and only the count says so.
    //
    // BBB gets a tape too short to estimate a beta from — below
    // `MINIMUM_OVERLAP` — while AAA gets a long one. That is the real cause of
    // an unmodelled position in production: a newly listed name.
    let mut platform = platform()?;
    platform.observe(observations("AAA", 120, 0.0));
    platform.observe(observations("BBB", 6, 0.31));
    buy(&mut platform, "AAA", dec!("100"), start())?;
    buy(&mut platform, "BBB", dec!("100"), start())?;

    platform.run_cycle(start().saturating_add(Duration::from_days(1)));
    let stress = platform.stress_report().expect("the book is stressed");
    assert_eq!(
        stress.modelled_positions, 1,
        "only the instrument with enough overlap carries a beta"
    );
    assert_eq!(
        stress.unmodelled_positions, 1,
        "the short-history position is counted, not silently dropped"
    );
    let worst = stress.worst().expect("scenarios were applied");
    assert!(
        worst
            .unmodelled
            .iter()
            .any(|id| id.contains("BBB") || id.contains("bbb")),
        "the stress tester names the position it could not model: {:?}",
        worst.unmodelled
    );
    Ok(())
}

// --- through the graph --------------------------------------------------------

/// Bars for `symbol` whose log returns follow `returns` exactly, starting
/// from a price of 100 and stepping one day per observation, oldest first.
/// The same fixture `causal_precedence.rs` drives the UNDERSTAND writer with.
fn bars_from_returns(symbol: &str, returns: &[f64], count: usize) -> Vec<SensedRecord> {
    let mut price = 100.0_f64;
    (0..count)
        .map(|i| {
            let open = price;
            price *= returns[i].exp();
            let at = start().saturating_sub(Duration::from_days((count - i) as i64));
            SensedRecord::Bar(Box::new(Bar {
                object_id: object(symbol),
                venue: "XNYS".to_string(),
                interval: Interval::Day,
                open_time: at,
                open: Decimal::from_f64(open).expect("a price"),
                high: Decimal::from_f64(open.max(price) * 1.002).expect("a price"),
                low: Decimal::from_f64(open.min(price) * 0.998).expect("a price"),
                close: Decimal::from_f64(price).expect("a price"),
                volume: dec!("1000000"),
                trade_count: 5_000,
                vwap: Decimal::from_f64((open + price) / 2.0),
                quality: DataQuality::default(),
            }))
        })
        .collect()
}

/// A deterministic, bounded pseudo-random sequence in roughly `[-scale,
/// scale]`; deterministic means a failure reproduces byte-for-byte.
fn noise(seed: u64, count: usize, scale: f64) -> Vec<f64> {
    let mut state = seed;
    (0..count)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let unit = (state % 1_000_000) as f64 / 1_000_000.0;
            (unit - 0.5) * 2.0 * scale
        })
        .collect()
}

/// R12-RISK-3103: the composed scenario — two library entries' shocks joined
/// into a factor set the library holds nowhere — is applied to the book a
/// cycle stresses and lands in the report beside the library's own results.
///
/// Mutation: delete `applied.extend(crate::tail::composed_scenario(..))` in
/// `stress_the_book` and the lookup below finds no such scenario.
#[test]
fn the_composed_scenario_reaches_the_stress_report_a_cycle_produces() -> Result<()> {
    let mut platform = platform()?;
    platform.observe(observations("AAA", 120, 0.0));
    buy(&mut platform, "AAA", dec!("40000"), start())?;
    platform.run_cycle(start().saturating_add(Duration::from_days(1)));
    let stress = platform
        .stress_report()
        .expect("premise: an open book with history is stressed");
    let library = qip_simulation_engine::scenario::standard_library();
    assert!(
        stress
            .scenarios
            .iter()
            .any(|result| library.iter().any(|entry| entry.name == result.scenario)),
        "premise: the library's own scenarios were applied"
    );
    assert!(
        library
            .iter()
            .all(|entry| entry.name != qip_kernel::tail::COMPOSED_SCENARIO),
        "premise: the composed name is no library entry's"
    );
    assert!(
        stress
            .scenarios
            .iter()
            .any(|result| result.scenario == qip_kernel::tail::COMPOSED_SCENARIO),
        "the composed scenario never reached the report: {:?}",
        stress
            .scenarios
            .iter()
            .map(|r| &r.scenario)
            .collect::<Vec<_>>()
    );
    Ok(())
}

/// R12-RISK-4116..4120, 4123, 4124: the six survival worlds and the
/// generated ones reach the stress report a real cycle produces, priced
/// against the book. Their call in `stress_the_book` could be deleted until
/// 2026-10-11 without failing a test: the unit tests called
/// `tail::survival_worlds` directly, and the only cycle-level test looked for
/// the counterparty and model-failure worlds alone.
///
/// Mutation: delete the `tail_worlds.extend(crate::tail::survival_worlds(..))`
/// call — every name below is missing and the first assertion fails.
#[test]
fn the_survival_tail_worlds_reach_the_stress_report_a_cycle_produces() -> Result<()> {
    let mut platform = platform()?;
    platform.observe(observations("AAA", 120, 0.0));
    platform.observe(observations("BBB", 120, 0.31));
    buy(&mut platform, "AAA", dec!("40000"), start())?;
    buy(&mut platform, "BBB", dec!("40000"), start())?;
    platform.run_cycle(start().saturating_add(Duration::from_days(1)));
    let stress = platform
        .stress_report()
        .expect("premise: an open book with history is stressed");
    assert!(
        !stress.tail_worlds.is_empty(),
        "premise: the cycle applied tail worlds"
    );
    let mut expected = vec![
        qip_kernel::tail::LIQUIDITY_FREEZE_DEPTH,
        qip_kernel::tail::VENUE_OUTAGE,
        qip_kernel::tail::GAP_MOVE,
        qip_kernel::tail::CORRELATION_INVERSION,
        qip_kernel::tail::DATA_POISONING,
        qip_kernel::tail::MULTI_MARKET_SHOCK,
    ];
    expected.extend(qip_kernel::tail::SYNTHETIC_WORLDS);
    for name in expected {
        let world = stress
            .tail_worlds
            .iter()
            .find(|world| world.scenario == name)
            .unwrap_or_else(|| {
                panic!(
                    "the {name} world never reached the stress report: {:?}",
                    stress
                        .tail_worlds
                        .iter()
                        .map(|w| &w.scenario)
                        .collect::<Vec<_>>()
                )
            });
        assert!(
            world.loss_fraction.is_finite() && world.loss_fraction > 0.0,
            "{name} priced a two-position book at {}",
            world.loss_fraction
        );
    }
    Ok(())
}

/// R12-RISK-4116 (reader r112, "callers upheld, tests refuted"): the
/// generated worlds were proven on the long book through a real cycle and on
/// the short and hedged books only by the unit-level harness, so a cycle that
/// stopped generating, or stopped journaling, worlds for a book with a short
/// leg passed every test. This runs a real SIMULATE stage on each, through
/// `run_cycle`, and asserts the generated worlds are in the stage's stress
/// report (applied or advisory, priced above zero) and, separately, on the
/// event log as Monte Carlo episodes carrying the cycle's seed, which is what
/// lets a replay regenerate them.
///
/// Mutations, restored: delete the
/// `episodes.extend(generated_world_episodes(..))` call in `stress_the_book`
/// and the journal assertions fail for both books; delete the
/// `tail::survival_worlds` call and the report assertions fail.
#[test]
fn a_simulate_stage_over_a_short_and_a_hedged_book_reports_and_journals_the_generated_worlds()
-> Result<()> {
    use qip_kernel::platform::SyntheticEpisodeRecord;
    use qip_streaming::envelope::StreamEnvelope;

    let books: [(&str, Book); 2] = [
        ("single short", |p| {
            p.observe_borrow("obj-AAA", dec!("1000000"), start(), start())?;
            sell(p, "AAA", dec!("40000"), start())
        }),
        ("hedged long-short pair", |p| {
            p.observe_borrow("obj-BBB", dec!("1000000"), start(), start())?;
            buy(p, "AAA", dec!("40000"), start())?;
            sell(p, "BBB", dec!("40000"), start())
        }),
    ];
    for (label, build) in books {
        let mut platform = platform()?;
        platform.observe(observations("AAA", 120, 0.0));
        platform.observe(observations("BBB", 120, 0.31));
        build(&mut platform)?;
        let held: Vec<_> = platform
            .orders()
            .fills()
            .iter()
            .map(|f| f.quantity)
            .collect();
        assert!(!held.is_empty(), "{label}: premise: the book is open");
        let report = platform.run_cycle(start().saturating_add(Duration::from_days(1)));
        let simulate = report
            .stage(Stage::Simulate)
            .expect("the cycle ran its SIMULATE stage");
        assert!(
            simulate.produced > 0,
            "{label}: premise: SIMULATE produced something: {}",
            simulate.detail
        );
        let stress = platform
            .stress_report()
            .unwrap_or_else(|| panic!("{label}: an open book with history is stressed"));

        // The report: both seeded draws applied, and the joint world applied
        // or advisory, each priced above zero on this book.
        for name in qip_kernel::tail::SYNTHETIC_WORLDS {
            let world = stress
                .tail_worlds
                .iter()
                .find(|world| world.scenario == name)
                .unwrap_or_else(|| panic!("{label}: {name} missing from the stage's report"));
            assert!(
                world.loss_fraction.is_finite() && world.loss_fraction > 0.0,
                "{label}: {name} priced the book at {}",
                world.loss_fraction
            );
        }
        let joint = stress
            .tail_worlds
            .iter()
            .chain(&stress.advisory_worlds)
            .find(|world| world.scenario == qip_kernel::tail::SYNTHETIC_JOINT)
            .unwrap_or_else(|| panic!("{label}: the joint world is in neither list"));
        assert!(
            joint.loss_fraction > 0.0,
            "{label}: {}",
            joint.loss_fraction
        );

        // The journal: one Monte Carlo episode per generated world, naming
        // the cycle's seed.
        let records: Vec<SyntheticEpisodeRecord> = platform
            .event_log()
            .by_topic(qip_events::Topic::ScenarioEvaluated)
            .into_iter()
            .filter_map(|frame| {
                StreamEnvelope::from_frame(frame)
                    .and_then(|envelope| envelope.decode::<SyntheticEpisodeRecord>())
                    .ok()
                    .map(|envelope| envelope.body)
            })
            .collect();
        for name in qip_kernel::tail::SYNTHETIC_WORLDS
            .into_iter()
            .chain([qip_kernel::tail::SYNTHETIC_JOINT])
        {
            let found: Vec<_> = records
                .iter()
                .filter(|record| record.episode.scenario() == name)
                .collect();
            assert_eq!(
                found.len(),
                1,
                "{label}: {name} must be journaled once, found {}",
                found.len()
            );
            assert_eq!(
                found[0].episode.generator(),
                qip_contracts::expansion::SyntheticGenerator::MonteCarlo,
                "{label}: {name}"
            );
            assert!(
                found[0].episode.seed().is_some(),
                "{label}: {name} carries no seed, so a replay cannot draw it again"
            );
        }
    }
    Ok(())
}

#[test]
fn decayed_calibration_shrinks_allocation_through_the_gate() -> Result<()> {
    // RISK-036 / R12-RISK-4111, and R12-RISK-4117..4124's "failure to survive
    // changes capital". This test used to run two cycles, assert one
    // position, and end in a page of comments promising the mechanism
    // existed; it had no assertion that could fail. It now drives both
    // triggers into the survival kernel the DECIDE stage sizes through, from
    // a stress report the SIMULATE stage really produced, and asserts the
    // released budget and the gate's gross ceiling move down and only down.
    use qip_cost_router::MarketRegime;
    use qip_kernel::confidence::{CALIBRATION_FLOOR, ThesisView};
    use qip_kernel::survival::{LedgerFigures, SurvivalGovernor};

    // A book big enough to fail the library: eight million of gross on ten.
    let mut platform = platform()?;
    platform.observe(observations("AAA", 120, 0.0));
    platform.observe(observations("BBB", 120, 0.31));
    buy(&mut platform, "AAA", dec!("40000"), start())?;
    buy(&mut platform, "BBB", dec!("40000"), start())?;
    platform.run_cycle(start().saturating_add(Duration::from_days(1)));
    let stress = platform
        .stress_report()
        .expect("the book is stressed")
        .clone();
    let (worst, loss) =
        qip_kernel::survival::worst_world(&stress.worlds()).expect("the stress applied worlds");
    assert!(
        loss > 0.20,
        "premise: the book must fail a world at the 20% tolerance, or a reserve of zero proves \
         nothing; worst was {worst} at {loss}"
    );
    // Both generated tail worlds were applied beside the library.
    for name in [
        qip_kernel::tail::COUNTERPARTY_FAILURE,
        qip_kernel::tail::MODEL_FAILURE,
    ] {
        assert!(
            stress
                .tail_worlds
                .iter()
                .any(|world| world.scenario == name),
            "the {name} world was not applied: {:?}",
            stress.tail_worlds
        );
    }

    let figures = LedgerFigures {
        equity: dec!("10000000"),
        held: Decimal::ZERO,
        obligations: Decimal::ZERO,
        deployable: dec!("10000000"),
        gross: dec!("8000000"),
        ..LedgerFigures::default()
    };
    let views = [ThesisView {
        hypothesis_id: "hyp-stress".to_string(),
        object_id: "obj-AAA".to_string(),
        regime: MarketRegime::Trending,
        reliability: None,
    }];
    let at = start().saturating_add(Duration::from_days(1));

    // Removing the trigger leaves the size unchanged: with no stress the
    // whole deployable balance is released.
    let mut governor = SurvivalGovernor::default();
    let unstressed = governor.size(figures, None, 0.20, &views, at)?;
    assert_eq!(unstressed.released, figures.deployable);

    // The world the book fails withholds the excess as a reserve.
    let stressed = governor.size(figures, Some(&stress.worlds()), 0.20, &views, at)?;
    let tail = stressed
        .tail
        .as_ref()
        .expect("a stressed book has a tail response");
    assert!(!tail.survives());
    assert!(stressed.survival.stressed_liquidity_reserve.is_positive());
    assert!(
        stressed.released < unstressed.released,
        "a book that fails its worst world must size smaller: {} against {}",
        stressed.released,
        unstressed.released
    );
    assert!(stressed.gross_ceiling < unstressed.gross_ceiling);

    // Decayed calibration narrows it again, by exactly the schedule's floor.
    governor
        .signals_mut()
        .observe_calibration(0.45, 60, [MarketRegime::Trending]);
    let decayed = governor.size(figures, Some(&stress.worlds()), 0.20, &views, at)?;
    assert_eq!(
        decayed.released,
        stressed.released * CALIBRATION_FLOOR,
        "the calibration contraction compounds on the survival release"
    );
    // And nothing enlarges a size: every release is at most the ledger's.
    for budget in [&unstressed, &stressed, &decayed] {
        assert!(budget.released <= figures.deployable);
        assert!(budget.confidence.multiplier <= Decimal::ONE);
    }
    Ok(())
}

#[test]
fn all_eight_named_scenarios_are_enumerated_and_paper_capital_invariants_hold() -> Result<()> {
    // RISK-037: Eight named scenarios with capital invariants per scenario.
    //
    // The test asserts:
    // 1. Exactly eight scenarios are in the standard library
    // 2. Each scenario has a name and description (enumerated)
    // 3. For each scenario: paper book survives (loss < equity), no negative loss
    // 4. Survivability holds across all positions in the book
    let scenarios = qip_simulation_engine::scenario::standard_library();

    // Premise: eight scenarios exist
    assert_eq!(
        scenarios.len(),
        8,
        "standard library must enumerate eight named scenarios, not {}: {:?}",
        scenarios.len(),
        scenarios.iter().map(|s| &s.name).collect::<Vec<_>>()
    );

    // Validate each scenario has provenance
    for scenario in &scenarios {
        assert!(!scenario.name.trim().is_empty(), "scenario has no name");
        assert!(
            scenario.description.len() >= 20,
            "scenario {} lacks stated provenance (description too short)",
            scenario.name
        );
        scenario.validate().expect("scenario is valid");
    }

    // Run a paper book through each scenario and assert capital invariants
    let mut platform = platform()?;
    platform.observe(observations("AAA", 120, 0.0));
    platform.observe(observations("BBB", 120, 0.31));

    // Build a representative position
    buy(&mut platform, "AAA", dec!("10000"), start())?;
    buy(&mut platform, "BBB", dec!("5000"), start())?;

    platform.run_cycle(start().saturating_add(Duration::from_days(1)));
    let stress_report = platform
        .stress_report()
        .expect("paper book with position is stressed");

    // Premise: the cycle priced the book against the library. A loop over an
    // empty report asserts nothing, and would pass with stress deleted.
    assert!(
        stress_report.scenarios.len() >= scenarios.len(),
        "premise: every library scenario reached the report; got {} of {}",
        stress_report.scenarios.len(),
        scenarios.len()
    );

    // Each scenario: book equity must never go negative, loss must be bounded
    for result in &stress_report.scenarios {
        // The equity invariant: paper book capital cannot go negative
        assert!(
            result.equity_after >= 0.0,
            "scenario {} violated paper-trading invariant: equity went negative ({})",
            result.scenario,
            result.equity_after
        );

        // The loss fraction is the equity identity, not a number in a loose
        // band. This said `<= 1.5` — a scenario could report losing half as
        // much again as the book held and pass — and the equity assertion
        // above already bounds a real loss at one whole book.
        let identity =
            ((result.equity_before - result.equity_after) / result.equity_before).max(0.0);
        assert!(
            (result.loss_fraction - identity).abs() < 1e-9,
            "scenario {} reports a loss fraction of {} where its equity moved by {}",
            result.scenario,
            result.loss_fraction,
            identity
        );
        assert!(
            (0.0..=1.0).contains(&result.loss_fraction),
            "scenario {} loss fraction {} is outside a book that cannot go negative",
            result.scenario,
            result.loss_fraction
        );

        // Liquidation cost must be non-negative
        assert!(
            result.liquidation_cost >= 0.0,
            "scenario {} liquidation cost is negative",
            result.scenario
        );
    }

    // Survivability per scenario: at least in most scenarios, the book survives
    let surviving = stress_report
        .scenarios
        .iter()
        .filter(|r| r.loss_fraction < 0.5) // less than 50% loss
        .count();
    assert!(
        surviving >= 5,
        "paper book must survive at least 5 of 8 scenarios moderately (loss < 50%); only {} do",
        surviving
    );

    Ok(())
}

#[test]
fn a_driver_the_understand_stage_established_from_the_tape_is_stressed_through_the_graph()
-> Result<()> {
    // The whole wire, production writer to production reader: UNDERSTAND
    // establishes obj-AAA -> obj-BBB from a real lagged pair on the tape,
    // and SIMULATE, on the next cycle, walks that edge from its driver into
    // the held position. Nothing here seats an edge by hand — a stress path
    // proven only against a hand-claimed graph would say nothing about
    // whether the graph the platform actually builds ever reaches it.
    let count = 120;
    let cause_returns = noise(11, count, 0.02);
    let mut effect_returns = vec![0.0; count];
    let effect_noise = noise(22, count, 0.004);
    for t in 1..count {
        effect_returns[t] = 0.8 * cause_returns[t - 1] + effect_noise[t];
    }
    let mut platform = platform()?;
    platform.observe(bars_from_returns("AAA", &cause_returns, count));
    platform.observe(bars_from_returns("BBB", &effect_returns, count));
    buy(&mut platform, "BBB", dec!("100"), start())?;

    // First cycle: the writer runs. Premise, asserted rather than assumed:
    // the graph now holds the edge the stress will walk.
    platform.run_cycle(start());
    let edges = platform.world().causal().edges().to_vec();
    assert!(
        edges
            .iter()
            .any(|edge| edge.cause == "obj-AAA" && edge.effect == "obj-BBB"),
        "premise: UNDERSTAND did not establish obj-AAA -> obj-BBB: {edges:?}"
    );

    // Second cycle: the reader runs against the graph as it now stands.
    let report = platform.run_cycle(start().saturating_add(Duration::from_days(1)));
    let simulate = report
        .stage(Stage::Simulate)
        .expect("the cycle runs every stage");
    let stress = platform.stress_report().expect("the book is stressed");
    assert!(
        stress.causal_drivers >= 1,
        "no driver was walked from the graph the platform built: {}",
        simulate.detail
    );
    let through_aaa = stress
        .causal
        .iter()
        .find(|result| result.scenario == "causal:obj-AAA")
        .unwrap_or_else(|| {
            panic!(
                "the established driver was not stressed through the graph: {}",
                simulate.detail
            )
        });
    let hit = through_aaa
        .positions
        .iter()
        .find(|impact| impact.object_id == "obj-BBB")
        .expect("the walk from obj-AAA reached the held obj-BBB");
    assert!(
        hit.profit_and_loss < 0.0,
        "the worse of the two signs is kept, so the reached position loses: {hit:?}"
    );
    assert!(
        simulate.produced > stress.scenarios.len() + usize::from(stress.adversarial.is_some()),
        "the causal scenarios applied are billed on the stage: {}",
        simulate.detail
    );
    Ok(())
}

// --- each survival world the paper book fails, through the DECIDE governor --

/// R12-RISK-4117..4120, 4123, 4124: one survival world the paper book a real
/// cycle stressed fails, carried alone into the survival governor the DECIDE
/// stage sizes through, withholds a stressed-liquidity reserve named for that
/// world and releases less capital than the same book unstressed.
///
/// The cycle tests above prove the worlds reach the stress report and that the
/// worst one withholds; the per-world response was proven only on a hand-built
/// book (`survival.rs::tests`). This ties each world as the cycle priced it for
/// this book to its response, so a world dropped from
/// `tail::survival_worlds` fails the lookup rather than passing on a sibling's
/// reserve. The world is isolated because the governor withholds for the
/// worst world in the report: kept beside the others, a world that is not the
/// worst would change nothing this test could attribute to it.
fn a_paper_book_failing_one_world_withholds_a_reserve_named_for_it(name: &str) -> Result<()> {
    use qip_kernel::survival::{LedgerFigures, SurvivalGovernor};

    let mut platform = platform()?;
    platform.observe(observations("AAA", 120, 0.0));
    platform.observe(observations("BBB", 120, 0.31));
    buy(&mut platform, "AAA", dec!("40000"), start())?;
    buy(&mut platform, "BBB", dec!("40000"), start())?;
    let at = start().saturating_add(Duration::from_days(1));
    platform.run_cycle(at);
    let stress = platform
        .stress_report()
        .expect("premise: an open book with history is stressed")
        .clone();
    let world = stress
        .tail_worlds
        .iter()
        .find(|world| world.scenario == name)
        .unwrap_or_else(|| panic!("the paper book was never stressed in the {name} world"))
        .clone();
    // A tolerance below every world this book is priced in, so each one is a
    // failure to survive; a world the book survived would prove nothing.
    let tolerance = 0.002;
    assert!(
        world.loss_fraction.is_finite() && world.loss_fraction > tolerance,
        "premise: the paper book must fail {name} at {tolerance}; it lost {}",
        world.loss_fraction
    );
    let mut alone = stress.clone();
    alone.scenarios.clear();
    alone.adversarial = None;
    alone.causal.clear();
    alone.tail_worlds.retain(|world| world.scenario == name);
    assert_eq!(alone.tail_worlds.len(), 1, "premise: {name} is isolated");

    let figures = LedgerFigures {
        equity: dec!("10000000"),
        held: Decimal::ZERO,
        obligations: Decimal::ZERO,
        deployable: dec!("10000000"),
        gross: dec!("8000000"),
        ..LedgerFigures::default()
    };
    let mut governor = SurvivalGovernor::default();
    let unstressed = governor.size(figures, None, tolerance, &[], at)?;
    let stressed = governor.size(figures, Some(&alone.worlds()), tolerance, &[], at)?;
    let tail = stressed
        .tail
        .as_ref()
        .unwrap_or_else(|| panic!("{name} produced no tail response"));
    assert_eq!(tail.scenario, name, "the reserve is named for the world");
    assert!(!tail.survives(), "{name} withheld nothing");
    assert_eq!(
        stressed.survival.stressed_liquidity_reserve, tail.reserve,
        "the waterfall withholds the reserve {name} demanded"
    );
    assert!(
        stressed.released < unstressed.released,
        "failing {name} must release less capital: {} against {}",
        stressed.released,
        unstressed.released
    );
    assert!(stressed.gross_ceiling < unstressed.gross_ceiling);
    assert!(
        stressed
            .narrowing()
            .iter()
            .any(|line| line.contains(&format!(" in {name} against "))),
        "DECIDE's detail names {name}: {:?}",
        stressed.narrowing()
    );
    Ok(())
}

/// R12-RISK-4117. Mutation: delete the freeze `out.push(world(..))` in
/// `tail::survival_worlds` — the lookup panics.
#[test]
fn a_paper_book_failing_the_liquidity_freeze_world_withholds_a_reserve_named_for_it() -> Result<()>
{
    a_paper_book_failing_one_world_withholds_a_reserve_named_for_it(
        qip_kernel::tail::LIQUIDITY_FREEZE_DEPTH,
    )
}

/// R12-RISK-4118. Mutation: delete the venue-outage push.
#[test]
fn a_paper_book_failing_the_venue_outage_world_withholds_a_reserve_named_for_it() -> Result<()> {
    a_paper_book_failing_one_world_withholds_a_reserve_named_for_it(qip_kernel::tail::VENUE_OUTAGE)
}

/// R12-RISK-4119. Mutation: delete the gap-move push.
#[test]
fn a_paper_book_failing_the_gap_move_world_withholds_a_reserve_named_for_it() -> Result<()> {
    a_paper_book_failing_one_world_withholds_a_reserve_named_for_it(qip_kernel::tail::GAP_MOVE)
}

/// R12-RISK-4120. Mutation: delete `out.push(correlation_inversion(..))`.
#[test]
fn a_paper_book_failing_the_correlation_inversion_world_withholds_a_reserve_named_for_it()
-> Result<()> {
    a_paper_book_failing_one_world_withholds_a_reserve_named_for_it(
        qip_kernel::tail::CORRELATION_INVERSION,
    )
}

/// R12-RISK-4123. Mutation: delete the data-poisoning push.
#[test]
fn a_paper_book_failing_the_data_poisoning_world_withholds_a_reserve_named_for_it() -> Result<()> {
    a_paper_book_failing_one_world_withholds_a_reserve_named_for_it(
        qip_kernel::tail::DATA_POISONING,
    )
}

/// R12-RISK-4124. Mutation: delete the multi-market-shock push.
#[test]
fn a_paper_book_failing_the_multi_market_shock_world_withholds_a_reserve_named_for_it() -> Result<()>
{
    a_paper_book_failing_one_world_withholds_a_reserve_named_for_it(
        qip_kernel::tail::MULTI_MARKET_SHOCK,
    )
}

/// R12-RISK-4116. Mutation: delete the regime-flip push in `tail.rs`.
#[test]
fn a_paper_book_failing_the_regime_flip_world_withholds_a_reserve_named_for_it() -> Result<()> {
    a_paper_book_failing_one_world_withholds_a_reserve_named_for_it(qip_kernel::tail::REGIME_FLIP)
}

/// R12-RISK-4102. Mutation: delete the contagion-cascade push in `tail.rs`.
#[test]
fn a_paper_book_failing_the_contagion_world_withholds_a_reserve_named_for_it() -> Result<()> {
    a_paper_book_failing_one_world_withholds_a_reserve_named_for_it(
        qip_kernel::tail::CONTAGION_CASCADE,
    )
}

/// R12-RISK-4102, the region axis. Mutation: delete the region-contagion
/// push in `tail.rs`.
#[test]
fn a_paper_book_failing_the_region_contagion_world_withholds_a_reserve_named_for_it() -> Result<()>
{
    a_paper_book_failing_one_world_withholds_a_reserve_named_for_it(
        qip_kernel::tail::REGION_CONTAGION,
    )
}

/// R12-RISK-4102, the counterparty axis. Mutation: delete the
/// counterparty-contagion push in `tail.rs`.
#[test]
fn a_paper_book_failing_the_counterparty_contagion_world_withholds_a_reserve_named_for_it()
-> Result<()> {
    a_paper_book_failing_one_world_withholds_a_reserve_named_for_it(
        qip_kernel::tail::COUNTERPARTY_CONTAGION,
    )
}

/// R12-RISK-4102: the region and counterparty a position is shocked with
/// come from the platform, not the test. AAA listed in the US, BBB and CCC in
/// the EU: the cycle's region-contagion world names a region and charges no
/// position as unattributed, and the counterparty world names the desk's
/// broker. At the platform's own 20% stress tolerance the region world, on
/// its own, withholds a reserve named for it in the survival kernel DECIDE
/// sizes through — the deterministic check runs before any order exists.
///
/// Mutation: set `region: None` in `Platform::stress_the_book` — fails at
/// "the platform handed the region world no region"; set `counterparty:
/// None` — fails at "named no broker".
#[test]
fn the_contagion_worlds_read_each_positions_region_and_counterparty_from_the_platform() -> Result<()>
{
    use qip_kernel::survival::{LedgerFigures, SurvivalGovernor};

    let mut universe = Universe::new();
    // CCC has no history: its worst excursion is the unmeasured charge, and
    // that is what takes the region world past the tolerance — the shock the
    // platform has least evidence about is the one it must not call small.
    for (symbol, region) in [("AAA", "US"), ("BBB", "EU"), ("CCC", "EU")] {
        universe.insert(
            FinancialObject::builder(
                object(symbol),
                symbol,
                InstrumentType::CommonStock,
                fixture_liquidity(),
            )
            .venue("XNYS")
            .geography(region)
            .sector(Sector::InformationTechnology)
            .price(dec!("100"))
            .provenance(Provenance::synthetic("test", start()))
            .build(start())?,
        )?;
    }
    let config = PlatformConfig::default();
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let mut platform = Platform::new(config, context, Telemetry::silent(), universe, limits())?;
    platform.observe(observations("AAA", 120, 0.0));
    platform.observe(observations("BBB", 120, 0.31));
    // R12-RISK-4096: an order needs one observed price, and one close is a
    // price without a history: CCC's excursion stays unmeasured, which is the
    // premise above.
    platform.observe_close("obj-CCC", dec!("100"), start());
    buy(&mut platform, "AAA", dec!("30000"), start())?;
    buy(&mut platform, "BBB", dec!("30000"), start())?;
    buy(&mut platform, "CCC", dec!("30000"), start())?;
    let at = start().saturating_add(Duration::from_days(1));
    platform.run_cycle(at);
    let stress = platform
        .stress_report()
        .expect("premise: an open book with history is stressed")
        .clone();
    let named = |name: &str| {
        stress
            .tail_worlds
            .iter()
            .find(|world| world.scenario == name)
            .cloned()
            .unwrap_or_else(|| panic!("the {name} world was not applied"))
    };
    let region = named(qip_kernel::tail::REGION_CONTAGION);
    assert!(
        region.detail.contains("0 position(s) naming no region")
            && (region.detail.contains("in US ") || region.detail.contains("in EU ")),
        "the platform handed the region world no region: {}",
        region.detail
    );
    let counterparty = named(qip_kernel::tail::COUNTERPARTY_CONTAGION);
    let desk = platform.desk_venue().to_string();
    assert!(
        counterparty.detail.starts_with(&format!("{desk} fails"))
            && counterparty
                .detail
                .contains("0 position(s) naming no counterparty"),
        "the counterparty world named no broker: {}",
        counterparty.detail
    );

    // The platform's tolerance, and the region world alone against it.
    let tolerance = 0.20;
    assert!(
        region.loss_fraction > tolerance,
        "premise: the book fails the region world at {tolerance}; it lost {}",
        region.loss_fraction
    );
    let mut alone = stress.clone();
    alone.scenarios.clear();
    alone.adversarial = None;
    alone.causal.clear();
    alone
        .tail_worlds
        .retain(|world| world.scenario == qip_kernel::tail::REGION_CONTAGION);
    let figures = LedgerFigures {
        equity: dec!("10000000"),
        held: Decimal::ZERO,
        obligations: Decimal::ZERO,
        deployable: dec!("10000000"),
        gross: dec!("8000000"),
        ..LedgerFigures::default()
    };
    let mut governor = SurvivalGovernor::default();
    let unstressed = governor.size(figures, None, tolerance, &[], at)?;
    let stressed = governor.size(figures, Some(&alone.worlds()), tolerance, &[], at)?;
    let tail = stressed
        .tail
        .as_ref()
        .expect("the region world produced no tail response");
    assert_eq!(tail.scenario, qip_kernel::tail::REGION_CONTAGION);
    assert!(!tail.survives(), "the region world withheld nothing");
    assert!(
        stressed.released < unstressed.released,
        "failing the region world released as much capital: {} against {}",
        stressed.released,
        unstressed.released
    );
    Ok(())
}

// --- a distribution shift the cycle measured narrows the sizing budget -----

/// A platform that has run one cycle over 300 daily returns each: AAA calm
/// for half its history and wild for the other half, BBB one regime
/// throughout. The cycle's feature-statistics pass is what measures the shift.
fn a_cycle_over_a_shifted_and_a_calm_instrument() -> Result<(Platform, Timestamp)> {
    let count = 300;
    let mut shifted = noise(7, count / 2, 0.002);
    shifted.extend(noise(11, count / 2, 0.05));
    let calm = noise(13, count, 0.01);
    let mut platform = platform()?;
    platform.observe(bars_from_returns("AAA", &shifted, count));
    platform.observe(bars_from_returns("BBB", &calm, count));
    let at = start().saturating_add(Duration::from_days(1));
    platform.run_cycle(at);
    Ok((platform, at))
}

fn view(symbol: &str) -> qip_kernel::confidence::ThesisView {
    qip_kernel::confidence::ThesisView {
        hypothesis_id: format!("hyp-{symbol}"),
        object_id: object(symbol).to_string(),
        regime: qip_cost_router::MarketRegime::Trending,
        reliability: None,
    }
}

/// R12-RISK-4114: an instrument whose recent returns left the distribution its
/// own history set, observed through the cycle — `feature_statistics::measure`
/// over the platform's price history, handed to the confidence governor by
/// `observe_distribution` in SENSE's statistics pass — narrows the budget the
/// survival governor releases for a construction holding it, and leaves a
/// construction over a calm instrument untouched.
///
/// The grant half had a kernel test (`central.rs`) and the sizing half only a
/// unit test that wrote the score into the governor's map by hand, so the seam
/// from the cycle's measurement to a narrowed size was unproven.
///
/// Mutation: make the out-of-distribution arm in `ConfidenceSignals::decide`
/// unreachable — the shifted construction is released whole and the
/// narrowing assertion fails.
#[test]
fn a_distribution_shift_the_cycle_measured_narrows_the_sizing_budget() -> Result<()> {
    use qip_kernel::confidence::Trigger;
    use qip_kernel::survival::{LedgerFigures, SurvivalGovernor};

    let (platform, at) = a_cycle_over_a_shifted_and_a_calm_instrument()?;
    let signals = platform.confidence_signals().clone();
    let calm_decision = signals.decide(&[view("BBB")])?;
    assert_eq!(
        calm_decision.multiplier,
        Decimal::ONE,
        "premise: a construction over the calm instrument is not narrowed: {calm_decision:?}"
    );
    let shifted_decision = signals.decide(&[view("AAA")])?;
    assert!(
        shifted_decision
            .contractions
            .iter()
            .any(|c| c.trigger == Trigger::OutOfDistribution
                && c.subject.as_deref() == Some(object("AAA").as_str())),
        "the cycle measured no shift on AAA: {shifted_decision:?}"
    );

    let figures = LedgerFigures {
        equity: dec!("10000000"),
        held: Decimal::ZERO,
        obligations: Decimal::ZERO,
        deployable: dec!("10000000"),
        gross: Decimal::ZERO,
        ..LedgerFigures::default()
    };
    let mut governor = SurvivalGovernor::default();
    *governor.signals_mut() = signals;
    let calm_budget = governor.size(figures, None, 0.20, &[view("BBB")], at)?;
    let shifted_budget = governor.size(figures, None, 0.20, &[view("AAA")], at)?;
    assert_eq!(
        calm_budget.released, figures.deployable,
        "premise: nothing else narrows this construction"
    );
    assert!(
        shifted_budget.released < calm_budget.released,
        "a distribution shift must narrow the sizing budget: {} against {}",
        shifted_budget.released,
        calm_budget.released
    );
    assert_eq!(
        shifted_budget.released,
        figures.deployable * shifted_decision.multiplier,
        "the narrowing is the governor's out-of-distribution schedule and nothing else"
    );
    Ok(())
}

/// R12-RISK-4112: the dissent recorded for a thesis narrows the construction
/// that sizes it and is forgotten once it has, so a later construction over
/// the same hypothesis id is not narrowed by a panel from a cycle ago. The
/// grant reads what the last construction took (`last`), not the signal, so
/// nothing in the grant tests notices a signal that is never forgotten.
///
/// Mutation: make `ConfidenceSignals::forget_theses` forget nothing; the
/// second reading still narrows.
#[test]
fn dissent_narrows_the_construction_that_sizes_the_thesis_and_is_then_forgotten() -> Result<()> {
    use qip_kernel::confidence::Trigger;
    let mut platform = platform()?;
    let narrowed_by_dissent = |platform: &Platform| -> Result<bool> {
        Ok(platform
            .confidence_signals()
            .decide(&[view("AAA")])?
            .contractions
            .iter()
            .any(|c| c.trigger == Trigger::Disagreement))
    };
    assert!(
        !narrowed_by_dissent(&platform)?,
        "premise: an undisputed thesis is not narrowed"
    );
    platform
        .confidence_signals_mut()
        .observe_dissent(&view("AAA").hypothesis_id, 3, 4);
    assert!(
        narrowed_by_dissent(&platform)?,
        "premise: the recorded dissent narrows the thesis"
    );
    platform.construct_survival_for_grant(&[view("AAA")], start())?;
    assert!(
        !narrowed_by_dissent(&platform)?,
        "the dissent outlived the construction that sized the thesis"
    );
    Ok(())
}

// --- the confidence and risk lanes act without the forecast's consent ------

/// R12-RISK-10192: "Hedge and Confidence services can reduce or veto strategy
/// exposure independently of forecast/alpha services." A thesis its panel
/// approved unanimously — the most confidence the alpha side can express — is
/// still narrowed by the confidence governor when the cycle measured its
/// instrument out of distribution, and a book whose expected shortfall breaches
/// is still vetoed by the limit set the Risk Gate checks. Neither input can
/// carry the forecast's confidence: `ThesisView` names a hypothesis, an
/// instrument and a regime, and `RiskState` is the book's measurements.
///
/// Mutations: the OOD arm of `ConfidenceSignals::decide` made unreachable
/// fails the narrowing; the hedge capacity the survival budget withholds
/// forced to zero fails the hedge reduction; the `MaxExpectedShortfall` arm of
/// `LimitSet::check` made to record no breach fails the veto.
#[test]
fn a_unanimously_approved_thesis_is_still_narrowed_by_confidence_and_vetoed_by_risk() -> Result<()>
{
    use qip_kernel::confidence::Trigger;

    let (mut platform, _) = a_cycle_over_a_shifted_and_a_calm_instrument()?;
    // Five panellists, none dissenting, on both theses.
    for symbol in ["AAA", "BBB"] {
        platform
            .confidence_signals_mut()
            .observe_dissent(&view(symbol).hypothesis_id, 0, 5);
    }
    let signals = platform.confidence_signals();
    let calm = signals.decide(&[view("BBB")])?;
    assert_eq!(
        calm.multiplier,
        Decimal::ONE,
        "premise: unanimity on a calm instrument narrows nothing: {calm:?}"
    );
    let shifted = signals.decide(&[view("AAA")])?;
    assert!(
        shifted.multiplier < Decimal::ONE,
        "a unanimous panel overrode the confidence governor: {shifted:?}"
    );
    assert!(
        shifted
            .contractions
            .iter()
            .all(|c| c.trigger != Trigger::Disagreement),
        "premise: the panel's verdict contributed no contraction: {shifted:?}"
    );

    // The hedge lane reduces the same unanimous construction: the hedge
    // capacity the survival waterfall withholds for the Hedge Brain's plan
    // comes out of what the construction may deploy, whatever its panel said.
    {
        use qip_kernel::survival::{LedgerFigures, SurvivalGovernor, SurvivalPolicy};
        let figures = LedgerFigures {
            equity: dec!("10000000"),
            held: Decimal::ZERO,
            obligations: Decimal::ZERO,
            deployable: dec!("10000000"),
            gross: Decimal::ZERO,
            ..LedgerFigures::default()
        };
        let at = start().saturating_add(Duration::from_days(1));
        let mut unhedged = SurvivalGovernor::default();
        *unhedged.signals_mut() = signals.clone();
        let mut hedged = SurvivalGovernor::with_policy(
            SurvivalPolicy::with_hedge_capacity_fraction(dec!("0.10"))?,
        );
        *hedged.signals_mut() = signals.clone();
        let open = unhedged.size(figures, None, 0.20, &[view("BBB")], at)?;
        let reserved = hedged.size(figures, None, 0.20, &[view("BBB")], at)?;
        assert_eq!(
            open.released, figures.deployable,
            "premise: the unanimous calm construction is released whole without a hedge reserve"
        );
        assert!(reserved.survival.hedge_capacity.is_positive());
        assert!(
            reserved.released < open.released,
            "the hedge capacity did not reduce a unanimous construction: {} against {}",
            reserved.released,
            open.released
        );
    }

    // The veto: the shipped limit set reads the expected shortfall the kernel
    // derives (`RiskState::with_tail_risk`, the path `risk_state` takes) from
    // an equity path with a real left tail, and breaches; the same state on a
    // calm path does not. No forecast figure is an input to either.
    let returns =
        |path: &[f64]| -> Vec<f64> { path.windows(2).map(|w| w[1] / w[0] - 1.0).collect() };
    let tail = [
        100_000.0, 100_400.0, 100_900.0, 101_200.0, 101_500.0, 101_100.0, 101_600.0, 102_000.0,
        101_800.0, 102_300.0, 96_000.0, 90_500.0, 84_000.0,
    ];
    let quiet: Vec<f64> = (0..13).map(|i| 100_000.0 + 100.0 * f64::from(i)).collect();
    let limits = LimitSet::conservative_default();
    let state = |path: &[f64]| {
        qip_risk::limits::RiskState {
            equity: dec!("84000"),
            ..qip_risk::limits::RiskState::default()
        }
        .with_tail_risk(&limits, &returns(path))
    };
    let breaches_shortfall = |state: &qip_risk::limits::RiskState| {
        limits
            .check(state)
            .breaches
            .iter()
            .any(|breach| breach.limit_name == "expected-shortfall")
    };
    assert!(
        !breaches_shortfall(&state(&quiet)),
        "premise: a calm book does not breach expected shortfall"
    );
    assert!(
        breaches_shortfall(&state(&tail)),
        "a book with a sixteen percent left tail was not vetoed on expected shortfall"
    );
    Ok(())
}

/// R12-RISK-4116, pending the owner: on the shipped default, the generated
/// joint tail world is computed every cycle and reported with the reserve it
/// would demand, and the survival reserve actually applied is the one the
/// book demanded before that world existed. Applying it raises the capital
/// the survival governor withholds, which is a change to a financial risk
/// control the owner has not authorised.
///
/// The second platform, identical but with the reserve applied, is the
/// control: it shows that this book's joint world does raise the reserve, so
/// the default's unchanged figure is a world withheld and not a world that
/// cost nothing.
///
/// Mutation: default `apply_joint_tail_reserve` to `true` in `Platform::new`
/// and the default's applied reserve rises to the advisory one.
#[test]
fn a_default_cycle_reports_the_joint_tail_reserve_and_applies_the_one_it_applied_before()
-> Result<()> {
    let run = |applied: bool| -> Result<Platform> {
        let mut platform = platform()?;
        // The shipped default is the platform as built, never one set to
        // `false`: a test that set it would pass whatever the default is.
        if applied {
            platform.set_joint_tail_reserve_applied(true);
        }
        // A wider tape than `bars`' own: volatile enough that the joint world
        // passes the stress tolerance and outweighs the factor library, so
        // applying it would raise the reserve.
        for (symbol, phase) in [("AAA", 0.0), ("BBB", 0.31)] {
            platform.observe(
                bars_with_noise(symbol, 120, phase, 0.10)
                    .into_iter()
                    .map(|bar| SensedRecord::Bar(Box::new(bar)))
                    .collect(),
            );
        }
        buy(&mut platform, "AAA", dec!("40000"), start())?;
        buy(&mut platform, "BBB", dec!("40000"), start())?;
        platform.run_cycle(start().saturating_add(Duration::from_days(1)));
        Ok(platform)
    };
    let shipped = run(false)?;
    let control = run(true)?;
    let stress = shipped
        .stress_report()
        .expect("premise: the book is stressed");
    assert!(
        stress
            .advisory_worlds
            .iter()
            .any(|w| w.scenario == qip_kernel::tail::SYNTHETIC_JOINT),
        "the joint world was not reported: {:?}",
        stress.advisory_worlds
    );
    assert!(
        stress
            .tail_worlds
            .iter()
            .all(|w| w.scenario != qip_kernel::tail::SYNTHETIC_JOINT),
        "the joint world is applied on the shipped default"
    );
    let advisory = stress
        .advisory_reserve
        .expect("the would-be reserve is computed");
    let applied = shipped
        .applied_stress_reserve()?
        .expect("premise: a reserve is computed");
    let raised = control
        .applied_stress_reserve()?
        .expect("premise: a reserve is computed");
    assert!(
        advisory > applied,
        "premise: the joint world would raise this book's reserve ({advisory} against {applied})"
    );
    assert_eq!(
        raised, advisory,
        "the control applies exactly the reported would-be reserve"
    );
    assert!(
        applied < raised,
        "the shipped default applied the joint world's reserve ({applied}, raised {raised})"
    );
    Ok(())
}

/// R12-RISK-4116, reader r107: the hedge brain selects against the worlds the
/// platform *applied*. It reads the stress report's `tail_worlds` and nothing
/// else (`run_hedge_brain`), and the generated joint world is pushed into them
/// only where the root has set the switch, so a platform at the shipped
/// default hedges a book without having seen its worst generated world and one
/// with the switch on hedges against it.
///
/// Both books are the same, and each declares one hedge candidate the
/// catalogue does not list, so the brain journals its record every cycle
/// (an unresolved candidate is a finding) whatever else it finds. The record's
/// survey holds the loss in every world the brain read: the joint world is in
/// the applied platform's and not the default's.
///
/// Mutation: remove the `tail_worlds.push(joint)` arm in `stress_report`'s
/// construction and the applied platform's survey loses the world, so the
/// first assertion fails.
#[test]
fn a_platform_with_the_joint_tail_reserve_applied_selects_its_hedge_against_the_joint_world()
-> Result<()> {
    use qip_events::Topic;
    use qip_kernel::hedge::{HedgeCandidateDeclaration, HedgePlanned};
    use qip_risk::hedge_search::{Greeks, InstrumentClass};
    use qip_streaming::envelope::StreamEnvelope;
    let candidate = HedgeCandidateDeclaration {
        instrument: object("NOT-LISTED"),
        venue: "SIM-XNYS".to_string(),
        class: InstrumentClass::Future,
        greeks: Greeks::linear(),
        carry_bps_per_day: 0.5,
        spread_bps: 2.0,
        average_daily_volume: dec!("1000000"),
        counterparty_loss_rate: 0.0,
        basis_volatility: 0.004,
        factor_loadings: std::collections::BTreeMap::from([("equity".to_string(), 1.0)]),
    };
    let run = |applied: bool| -> Result<Platform> {
        let config = PlatformConfig::default().with_hedge_candidates(vec![candidate.clone()]);
        let (context, _clock) = Context::deterministic(start(), config.seed);
        let mut platform =
            Platform::new(config, context, Telemetry::silent(), universe(), limits())?;
        platform.observe_listed_closes(start());
        if applied {
            platform.set_joint_tail_reserve_applied(true);
        }
        for (symbol, phase) in [("AAA", 0.0), ("BBB", 0.31)] {
            platform.observe(
                bars_with_noise(symbol, 120, phase, 0.10)
                    .into_iter()
                    .map(|bar| SensedRecord::Bar(Box::new(bar)))
                    .collect(),
            );
        }
        buy(&mut platform, "AAA", dec!("40000"), start())?;
        buy(&mut platform, "BBB", dec!("40000"), start())?;
        platform.run_cycle(start().saturating_add(Duration::from_days(1)));
        Ok(platform)
    };
    let surveyed = |platform: &Platform| -> Result<Vec<String>> {
        let mut worlds = Vec::new();
        for event in platform.event_log().by_topic(Topic::RiskEvaluated) {
            if event.lineage.producer != "kernel/hedge-brain" {
                continue;
            }
            let record = StreamEnvelope::from_frame(event)?
                .decode::<HedgePlanned>()?
                .body;
            worlds = record.survey.tail.keys().cloned().collect();
        }
        Ok(worlds)
    };
    let applied = surveyed(&run(true)?)?;
    let shipped = surveyed(&run(false)?)?;
    assert!(
        !shipped.is_empty(),
        "premise: the brain read stressed worlds and journaled them on the default platform"
    );
    assert!(
        applied
            .iter()
            .any(|world| world == qip_survival::tail::SYNTHETIC_JOINT),
        "the hedge brain did not read the joint world on a platform that applies it: {applied:?}"
    );
    assert!(
        shipped
            .iter()
            .all(|world| world != qip_survival::tail::SYNTHETIC_JOINT),
        "the hedge brain read the joint world on the shipped default: {shipped:?}"
    );
    Ok(())
}

/// R12-RISK-4116, decision 33.451: the posture a cycle read is in the log, and a
/// replay of that log reproduces the reserve. The roots set the switch with
/// `true` and it only tightens, so no operator stands behind it; the record is
/// what lets a reader say which reserve the platform withheld and why, instead
/// of assuming the switch was on.
///
/// Platform A runs with the joint world applied and journals that. Platform B
/// is given the same book and tape and is left at the shipped default: its
/// reserve is the lower, advisory one (the premise). Setting B's switch from
/// the posture A's *log* says, and nothing else, makes its reserve A's exactly.
/// A platform that has run no such cycle has no posture to replay.
///
/// Mutations: drop the `journal_joint_tail_posture` call in `stage_simulate`
/// (replay finds nothing); journal `false` instead of the switch (B stays
/// advisory and its reserve is not A's).
#[test]
fn the_joint_tail_posture_a_cycle_read_is_journaled_and_a_replay_reproduces_the_reserve()
-> Result<()> {
    let run = |applied: bool| -> Result<Platform> {
        let mut platform = platform()?;
        if applied {
            platform.set_joint_tail_reserve_applied(true);
        }
        for (symbol, phase) in [("AAA", 0.0), ("BBB", 0.31)] {
            platform.observe(
                bars_with_noise(symbol, 120, phase, 0.10)
                    .into_iter()
                    .map(|bar| SensedRecord::Bar(Box::new(bar)))
                    .collect(),
            );
        }
        buy(&mut platform, "AAA", dec!("40000"), start())?;
        buy(&mut platform, "BBB", dec!("40000"), start())?;
        Ok(platform)
    };
    let at = start().saturating_add(Duration::from_days(1));

    let mut recorded = run(true)?;
    assert_eq!(
        recorded.replay_joint_tail_reserve_posture()?,
        None,
        "premise: no cycle has read the posture yet, so the log holds none"
    );
    recorded.run_cycle(at);
    let reserve = recorded
        .applied_stress_reserve()?
        .expect("premise: a reserve is computed");
    assert_eq!(
        recorded.replay_joint_tail_reserve_posture()?,
        Some(true),
        "the cycle that read the applied posture did not journal it"
    );

    // The same book at the shipped default: the lower, advisory reserve.
    let mut replayed = run(false)?;
    replayed.run_cycle(at);
    let advisory = replayed
        .applied_stress_reserve()?
        .expect("premise: a reserve is computed");
    assert!(
        advisory < reserve,
        "premise: the joint world raises this book's reserve ({advisory} against {reserve})"
    );
    assert_eq!(
        replayed.replay_joint_tail_reserve_posture()?,
        Some(false),
        "the advisory posture is journaled too, so a replay can tell the two apart"
    );

    // Replay: the posture A's log holds, applied to B, and nothing else.
    let posture = recorded
        .replay_joint_tail_reserve_posture()?
        .expect("the log holds a posture");
    let mut rebuilt = run(false)?;
    rebuilt.set_joint_tail_reserve_applied(posture);
    rebuilt.run_cycle(at);
    assert_eq!(
        rebuilt.applied_stress_reserve()?,
        Some(reserve),
        "the posture the log holds did not reproduce the reserve the platform withheld"
    );
    Ok(())
}

/// R12-RISK-4121. The counterparty-failure world, isolated: losing 20% of
/// custodied gross must by itself withhold a reserve named for it. The earlier
/// cycle test only asserted the world was present, so a reserve could have come
/// from another worst world. Mutation: delete the `COUNTERPARTY_FAILURE` push
/// in `tail::worlds` — the lookup panics.
#[test]
fn a_paper_book_failing_the_counterparty_failure_world_withholds_a_reserve_named_for_it()
-> Result<()> {
    a_paper_book_failing_one_world_withholds_a_reserve_named_for_it(
        qip_kernel::tail::COUNTERPARTY_FAILURE,
    )
}

/// R12-RISK-4122. A paper book that fails the model-failure world (every
/// position takes its own worst adverse excursion, no netting) withholds a
/// reserve named for that world. Mutation: delete the `MODEL_FAILURE` push in
/// `tail::worlds` — the lookup panics rather than passing on a sibling's
/// reserve.
#[test]
fn a_paper_book_failing_the_model_failure_world_withholds_a_reserve_named_for_it() -> Result<()> {
    a_paper_book_failing_one_world_withholds_a_reserve_named_for_it(qip_kernel::tail::MODEL_FAILURE)
}

// --- the two failure worlds, through the cycle's own DECIDE -----------------

/// `STRESS_LOSS_TOLERANCE` in `platform.rs`, which is private. Each test below
/// checks it against the tolerance DECIDE recorded on its own tail response,
/// so a platform that moved the figure fails here rather than being judged
/// against a stale copy.
const PLATFORM_STRESS_TOLERANCE: f64 = 0.20;

/// One real cycle that reaches DECIDE's construction over a book long BBB.
///
/// AAA is quiet until it drops nine percent on its last bar, which the panel
/// reads as a long worth proposing, so `stage_decide` has a thesis and
/// `construct_from` sizes it — the only path on which the survival governor is
/// handed SIMULATE's worlds. AAA is not held, so the stressed book is BBB
/// alone and `held` (BBB's daily log returns) decides which world is worst.
/// Returns the platform and DECIDE's recorded detail line.
fn a_cycle_that_sizes_a_thesis_beside_a_book_long_bbb(
    held: &[f64],
    quantity: Decimal,
) -> Result<(Platform, String)> {
    let count = held.len();
    let mut quiet: Vec<f64> = (0..count)
        .map(|i| ((i as f64 * 0.7548776662) % 1.0 - 0.5) * 0.008)
        .collect();
    quiet[count - 1] -= 0.09;
    // `capital.rs`'s review bar, so the red team lets the drop through to a
    // thesis. It governs REASON's review alone; no stress or survival figure
    // reads it.
    let config = PlatformConfig {
        review: qip_reasoning_engine::redteam::ReviewPolicy {
            minimum_surviving_confidence: 0.10,
            ..qip_reasoning_engine::redteam::ReviewPolicy::default()
        },
        ..PlatformConfig::default()
    };
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let mut platform = Platform::new(config, context, Telemetry::silent(), universe(), limits())?;
    // R12-RISK-4096: an order on an instrument nothing has priced is refused,
    // so each listed instrument has observed its catalogue price as a close.
    platform.observe_listed_closes(start());
    platform.observe(bars_from_returns("AAA", &quiet, count));
    platform.observe(bars_from_returns("BBB", held, count));
    buy(&mut platform, "BBB", quantity, start())?;
    let report = platform.run_cycle(start());
    let decide = report
        .stage(Stage::Decide)
        .expect("premise: the cycle reached DECIDE");
    assert!(
        decide.detail.contains("1 leg(s) proposed"),
        "premise: DECIDE sized a thesis this cycle: {}",
        decide.detail
    );
    Ok((platform, decide.detail.clone()))
}

/// BBB's tape for the two tests: a narrow daily noise, so every
/// volatility-priced world stays small beside the two under test.
fn narrow_returns(count: usize) -> Vec<f64> {
    (0..count)
        .map(|i| ((i as f64 * 0.7548776662 + 0.31) % 1.0 - 0.5) * 0.004)
        .collect()
}

/// R12-RISK-4121, at the cycle's own DECIDE and the platform's own tolerance.
/// The paper book survives the counterparty-failure world, and DECIDE's
/// recorded sizing judged that world by name to say so.
///
/// This is the surviving branch of the check, because the failing one cannot
/// be reached honestly: the world costs 20% of gross over equity, the
/// tolerance is 20% of equity, and the Risk Gate refuses an order that takes
/// gross above what the survival kernel released (the first assertion). So
/// the proof is that DECIDE read this world — the worst this book is priced
/// in — against its own tolerance and withheld nothing because the book
/// survives it. The helper above it isolates the world at a 0.002 tolerance
/// in a governor the test builds, which the production seam never touches.
///
/// Mutation: pass `None` for the stress worlds in `construct_from`'s
/// `self.governor.size(..)` — DECIDE records no tail response and the lookup
/// panics.
#[test]
fn a_cycle_sizing_beside_a_book_whose_worst_world_is_counterparty_failure_records_that_world_as_survived()
-> Result<()> {
    let name = qip_kernel::tail::COUNTERPARTY_FAILURE;
    {
        let mut levered = platform()?;
        levered.observe(bars_from_returns("BBB", &narrow_returns(120), 120));
        let refused = buy(&mut levered, "BBB", dec!("110000"), start())
            .expect_err("premise: gross above equity is refused, so this world cannot be failed");
        assert!(
            refused.message().contains("survival-gross"),
            "premise: the survival ceiling is what refuses the leverage: {}",
            refused.message()
        );
    }
    let (platform, detail) =
        a_cycle_that_sizes_a_thesis_beside_a_book_long_bbb(&narrow_returns(120), dec!("60000"))?;
    let stress = platform
        .stress_report()
        .expect("premise: an open book with history is stressed");
    let world = stress
        .tail_worlds
        .iter()
        .find(|world| world.scenario == name)
        .unwrap_or_else(|| panic!("the paper book was never stressed in the {name} world"));
    assert!(
        world.loss_fraction > 0.0 && world.loss_fraction <= PLATFORM_STRESS_TOLERANCE,
        "premise: the book loses something in {name} and survives it: {}",
        world.loss_fraction
    );
    let priced = stress.worlds();
    assert!(
        priced.worlds.len() > 1
            && priced
                .worlds
                .iter()
                .all(|other| other.loss_fraction <= world.loss_fraction),
        "premise: {name} is the worst world this book is priced in: {:?}",
        priced.worlds
    );

    let budget = platform
        .sizing_budget()
        .expect("premise: DECIDE constructed, so the governor holds its budget");
    let tail = budget
        .tail
        .as_ref()
        .expect("DECIDE sized without reading any stressed world");
    assert_eq!(tail.scenario, name, "DECIDE judged the book in this world");
    assert_eq!(
        tail.loss_fraction.to_bits(),
        world.loss_fraction.to_bits(),
        "at the loss SIMULATE priced"
    );
    assert_eq!(
        tail.tolerance.to_bits(),
        PLATFORM_STRESS_TOLERANCE.to_bits(),
        "DECIDE judged at the platform's tolerance"
    );
    assert!(
        tail.survives() && budget.survival.stressed_liquidity_reserve.is_zero(),
        "a book that survives {name} had capital withheld for it: {budget:?}"
    );
    assert!(
        !detail.contains("stressed-liquidity reserve"),
        "DECIDE recorded a reserve for a world the book survives: {detail}"
    );
    // Nothing failed, so the cycle's record lists no failed world and the
    // counterparty-failure world is absent from it: this is the surviving
    // branch, the only one a long paper book can reach (see above).
    assert!(
        tail.failed.is_empty() && !detail.contains("the book also fails"),
        "a surviving book recorded failed worlds: {:?} / {detail}",
        tail.failed
    );
    Ok(())
}

/// R12-RISK-4122, at the cycle's own DECIDE and the platform's own tolerance.
/// A paper book that fails the model-failure world has a stressed-liquidity
/// reserve withheld by the cycle that covers what that world alone demands,
/// and DECIDE's detail line records it.
///
/// The reserve line is named for the worst world, not for model-failure.
/// Since the governor began recording every world a book fails, a second
/// line names model-failure as covered by that reserve, and this test
/// asserts both.
/// The governor withholds for the worst world, and `synthetic-1` charges each
/// position the same worst excursion amplified by at least 1.25, so it
/// outranks model-failure for every book with a measured excursion (asserted
/// as a premise, so a change that lets model-failure rank worst fails here
/// and this test is rewritten to demand its name). What is proven is the
/// response: the reserve DECIDE withheld is sized on a loss no smaller than
/// model-failure's, at the same tolerance.
///
/// Mutation: pass `None` for the stress worlds in `construct_from`'s
/// `self.governor.size(..)` — DECIDE records no tail response and the lookup
/// panics.
#[test]
fn a_cycle_sizing_beside_a_book_that_fails_the_model_failure_world_withholds_a_reserve_covering_it()
-> Result<()> {
    let name = qip_kernel::tail::MODEL_FAILURE;
    // BBB once fell by more than half and came back: the worst excursion its
    // retained history holds, which the model-failure world charges in full.
    let mut held = narrow_returns(120);
    held[20] -= 0.9;
    held[21] += 0.9;
    let (platform, detail) =
        a_cycle_that_sizes_a_thesis_beside_a_book_long_bbb(&held, dec!("80000"))?;
    let stress = platform
        .stress_report()
        .expect("premise: an open book with history is stressed");
    let loss_in = |scenario: &str| {
        stress
            .tail_worlds
            .iter()
            .find(|world| world.scenario == scenario)
            .unwrap_or_else(|| panic!("the paper book was never stressed in the {scenario} world"))
            .loss_fraction
    };
    let loss = loss_in(name);
    assert!(
        loss.is_finite() && loss > PLATFORM_STRESS_TOLERANCE,
        "premise: the paper book fails {name} at the platform's tolerance; it lost {loss}"
    );
    assert!(
        loss_in(qip_kernel::tail::SYNTHETIC_WORLDS[0]) > loss,
        "premise: a generated world outranks {name}, so the reserve is named for that world"
    );

    let budget = platform
        .sizing_budget()
        .expect("premise: DECIDE constructed, so the governor holds its budget");
    let tail = budget
        .tail
        .as_ref()
        .expect("DECIDE sized without reading any stressed world");
    assert_eq!(
        tail.tolerance.to_bits(),
        PLATFORM_STRESS_TOLERANCE.to_bits(),
        "DECIDE judged at the platform's tolerance"
    );
    assert!(
        tail.loss_fraction >= loss,
        "the reserve is sized on {} in {}, less than {name}'s {loss}",
        tail.loss_fraction,
        tail.scenario
    );
    assert!(!tail.survives(), "failing {name} withheld nothing");
    assert_eq!(
        budget.survival.stressed_liquidity_reserve, tail.reserve,
        "the waterfall withholds the reserve the worst world demanded"
    );
    assert!(
        detail.contains(&format!(
            "so {} is withheld as stressed-liquidity reserve",
            tail.reserve
        )),
        "DECIDE's detail records the reserve: {detail}"
    );
    // The governor records every world the book fails, so the line names
    // model-failure although a generated world outranks it, and the reserve
    // is still the worst world's alone.
    assert!(
        tail.failed.iter().any(|failed| failed.scenario == name),
        "the governor did not record {name} as failed: {:?}",
        tail.failed
    );
    assert!(
        detail.contains(&format!("the book also fails {name}")),
        "DECIDE's detail never names {name}: {detail}"
    );
    let reserve_for_worst = (tail.loss_fraction - tail.tolerance)
        * platform.equity().to_string().parse::<f64>().unwrap();
    assert!(
        (tail.reserve.to_string().parse::<f64>().unwrap() - reserve_for_worst).abs() < 1.0,
        "the reserve is the worst world's excess alone: {} vs {reserve_for_worst}",
        tail.reserve
    );
    Ok(())
}

/// R12-RISK-4116 (ADR 0685). The joint tail reserve is applied only by an
/// authenticated, fresh operator intent: a stale credential is refused and the
/// reserve stays the advisory-only default; a fresh one applies exactly the
/// reported would-be reserve and the log holds the authorisation. Built, not
/// compiled. Mutation: not run (intended: drop the `is_fresh` check in
/// `Platform::authorise_joint_tail_reserve` and the stale refusal fails).
#[test]
fn only_a_fresh_operator_intent_applies_the_joint_tail_reserve() -> Result<()> {
    let tape = |platform: &mut Platform| -> Result<()> {
        for (symbol, phase) in [("AAA", 0.0), ("BBB", 0.31)] {
            platform.observe(
                bars_with_noise(symbol, 120, phase, 0.10)
                    .into_iter()
                    .map(|bar| SensedRecord::Bar(Box::new(bar)))
                    .collect(),
            );
        }
        buy(platform, "AAA", dec!("40000"), start())?;
        buy(platform, "BBB", dec!("40000"), start())?;
        Ok(())
    };
    let now = start();
    let cycle_at = now.saturating_add(Duration::from_days(1));

    // Stale: refused, nothing applied, nothing journalled.
    let mut refused = platform()?;
    tape(&mut refused)?;
    let stale = qip_risk_engine::autonomy::OperatorIdentity::verified(
        "ops-carol",
        "oidc",
        now.saturating_sub(Duration::from_mins(60)),
    );
    assert!(
        refused.authorise_joint_tail_reserve(&stale, now).is_err(),
        "a stale credential authorised the joint tail reserve"
    );
    assert!(!refused.replay_joint_tail_reserve_authorised()?);
    refused.run_cycle(cycle_at);

    // Fresh: applied from the next cycle, and the log says who.
    let mut armed = platform()?;
    tape(&mut armed)?;
    let fresh = qip_risk_engine::autonomy::OperatorIdentity::verified("ops-carol", "oidc", now);
    armed.authorise_joint_tail_reserve(&fresh, now)?;
    assert!(armed.replay_joint_tail_reserve_authorised()?);
    armed.run_cycle(cycle_at);

    let held = refused
        .applied_stress_reserve()?
        .expect("premise: a reserve is computed");
    let raised = armed
        .applied_stress_reserve()?
        .expect("premise: a reserve is computed");
    let advisory = refused
        .stress_report()
        .expect("premise: the book is stressed")
        .advisory_reserve
        .expect("the would-be reserve is computed");
    assert!(
        advisory > held,
        "premise: the joint world would raise this book's reserve ({advisory} against {held})"
    );
    assert_eq!(
        raised, advisory,
        "the authorised reserve is the reported one"
    );
    Ok(())
}

// --- R12-RISK-4116: generated worlds lie outside the factor library --------

/// How a test opens a book on a platform that holds its tapes.
type Book = fn(&mut Platform) -> Result<()>;

/// Run one SIMULATE over a book built by `build`, on the shipped default, and
/// return the stress it recorded.
fn stressed(
    build: impl FnOnce(&mut Platform) -> Result<()>,
) -> Result<qip_kernel::platform::StressReport> {
    stressed_with_equity(build).map(|(report, _, _)| report)
}

/// [`stressed`], also returning the platform's equity when the cycle ran, which
/// is what a loss fraction is a fraction of.
fn stressed_with_equity(
    build: impl FnOnce(&mut Platform) -> Result<()>,
) -> Result<(qip_kernel::platform::StressReport, f64, f64)> {
    let mut platform = platform()?;
    for (symbol, phase) in [("AAA", 0.0), ("BBB", 0.31)] {
        platform.observe(
            bars_with_noise(symbol, 120, phase, 0.10)
                .into_iter()
                .map(|bar| SensedRecord::Bar(Box::new(bar)))
                .collect(),
        );
    }
    build(&mut platform)?;
    platform.run_cycle(start().saturating_add(Duration::from_days(1)));
    let equity = platform.equity().to_f64();
    // What the book's fills paid, quantity times price: for a one-fill book
    // the notional the generated worlds charge.
    let notional = platform
        .orders()
        .fills()
        .iter()
        .map(|fill| (fill.quantity * fill.price).to_f64())
        .sum();
    Ok((
        platform
            .stress_report()
            .expect("premise: an open book with history is stressed")
            .clone(),
        equity,
        notional,
    ))
}

/// R12-RISK-4116, "outside the library's bounds", not only on a hedged pair:
/// for a single-position book and for a book of two longs, the generated
/// joint world loses more of equity than the worst scenario
/// `qip_simulation_engine::scenario::standard_library` produces on the same
/// book in the same cycle. A joint world inside the library's range would
/// duplicate it and stress nothing the library did not.
///
/// **Scope, stated because the first draft of this test claimed more.** It
/// held for every generated world (`synthetic-1`, `synthetic-2`, the joint
/// world) and failed: on these two books `synthetic-1` and `synthetic-2` lose
/// 0.089/0.075 and 0.175/0.188 of equity against the library's worst 0.121 and
/// 0.241, so they are inside it. Only the joint world is outside on both. The
/// row therefore stays partial on the two synthetic worlds; see the lane's
/// `decisions_proposed`.
///
/// Mutation: in `qip-survival`'s `synthetic_joint`, drop the pair terms
/// (`variance += 2.0 * magnitude * a * b`) -- the joint world falls to the
/// legs' own root-sum-square and the comparison fails.
#[test]
fn the_generated_joint_world_loses_more_than_the_worst_library_scenario_for_a_single_and_a_capped_long_book()
-> Result<()> {
    let books: [(&str, Book); 2] = [
        ("single position", |p| buy(p, "AAA", dec!("40000"), start())),
        ("capped long pair", |p| {
            buy(p, "AAA", dec!("40000"), start())?;
            buy(p, "BBB", dec!("40000"), start())
        }),
    ];
    let mut inside = Vec::new();
    for (label, build) in books {
        let stress = stressed(build)?;
        let library_worst = stress
            .scenarios
            .iter()
            .map(|result| result.loss_fraction)
            .fold(f64::NEG_INFINITY, f64::max);
        assert!(
            library_worst.is_finite() && library_worst > 0.0,
            "premise ({label}): the library priced the book: {:?}",
            stress.scenarios
        );
        let joint = stress
            .advisory_worlds
            .iter()
            .find(|world| world.scenario == qip_kernel::tail::SYNTHETIC_JOINT)
            .unwrap_or_else(|| panic!("premise ({label}): the joint world was not computed"));
        if joint.loss_fraction <= library_worst {
            inside.push(format!(
                "{label}: the joint world loses {:.4} of equity, inside the library's worst \
                 {library_worst:.4}",
                joint.loss_fraction
            ));
        }
    }
    assert!(inside.is_empty(), "{inside:#?}");
    Ok(())
}

/// The deepest peak-to-trough fall of `prices` as a fraction of the peak: what
/// a long loses at worst over the tape. Independent of `qip-survival`'s own.
fn worst_fall(prices: &[f64]) -> f64 {
    let mut worst = 0.0_f64;
    for (i, peak) in prices.iter().enumerate() {
        for trough in &prices[i + 1..] {
            worst = worst.max(1.0 - trough / peak);
        }
    }
    worst
}

/// The highest trough-to-peak rise of `prices` as a fraction of the trough:
/// what a short loses at worst over the tape, written here independently of
/// `qip-survival`'s own `adverse_excursion` so the test does not agree with the
/// code merely because it shares it.
fn worst_rise(prices: &[f64]) -> f64 {
    let mut worst = 0.0_f64;
    for (i, trough) in prices.iter().enumerate() {
        for peak in &prices[i + 1..] {
            worst = worst.max(peak / trough - 1.0);
        }
    }
    worst
}

/// R12-RISK-4116 (decision 33.361): every generated synthetic world loses more
/// of equity than the worst scenario the standard library produces on the same
/// book, on a single position and on a capped long pair. A generated world
/// inside the library's range duplicates a world already priced and stresses
/// nothing new.
///
/// Measured on the short and the hedged book as well (this test's two added
/// books, decision 33.505): the library's worst on a single short is 0.0000
/// because every library scenario is a down-shock and a short gains from each,
/// and the synthetic worlds lose 0.1633 and 0.1461 of equity on it; on a long
/// and a short of equal notional the library's worst is 0.0065 and the worlds
/// lose 0.2907 and 0.3043. So on the books where the library says nothing, the
/// generated worlds are the only ones saying anything.
///
/// The bar on the short is the library's worst on the mirror long (0.1226),
/// because "more than the library's worst" on a book the library cannot hurt
/// would be "more than zero". The hedged book's bar is the library's 0.0065,
/// so it guards almost nothing: lowering the bound to 1.25 leaves it passing,
/// and only the three other books fail. It is here because a long-short book is
/// the shape a desk holds, not because it constrains the bound.
///
/// Measured on the two long books (equity fractions, the shipped seed): at the
/// former lower bound 1.25 the worlds lost 0.0892, 0.0750 (single position,
/// library worst 0.1209) and 0.1747, 0.1879 (capped pair, 0.2414), inside on
/// all four; at 2.22 synthetic-2 on the single position lost 0.1207, still
/// inside; at 2.23, the value `tail.rs` carries, all four are outside. The
/// test fails with the table if a change to the bound, the seed or the draw
/// puts a world back inside.
///
/// Mutations, restored: `SYNTHETIC_AMPLIFICATION` set back to `(1.25, 2.0)`
/// fails with all four worlds inside; set to `(2.22, 2.97)` fails with
/// synthetic-2 on the single position inside (0.1207 against 0.1209).
///
/// R12-RISK-4116 (reader r112): the hedged long-short pair is held to the
/// library's worst on the all-long pair of the same gross exposure (0.2414),
/// not to the unconstrained library figure the book never suffers, so the
/// weaker amplification now fails the hedged rows too. The single short is
/// no longer held to a mirror of the long: its loss must sit inside
/// exposure x worst rise x amplification, computed here from the tape and
/// the fills and independent of qip-survival, and its per-unit loss must
/// stand to the long's on the same draw as the tape's rise stands to its
/// fall. Mutations on `qip-survival/src/tail.rs`, restored: flipping the
/// `position.notional > 0.0` side test in the synthetic loop fails the ratio
/// assertion ("charges the short 0.6209 per unit against the long's 0.6804",
/// where the tape's rise over fall is 1.0959); the band alone let that flip
/// survive, which is why the ratio exists. `SYNTHETIC_AMPLIFICATION` at
/// `(1.25, 2.0)` fails with all eight rows, both hedged ones included, inside
/// the bar.
#[test]
fn every_synthetic_world_loses_more_than_the_worst_library_scenario_on_both_books() -> Result<()> {
    let books: [(&str, Book); 4] = [
        ("single position", |p| buy(p, "AAA", dec!("40000"), start())),
        ("capped long pair", |p| {
            buy(p, "AAA", dec!("40000"), start())?;
            buy(p, "BBB", dec!("40000"), start())
        }),
        // A short, with the borrow the shipped platform refuses a short
        // without: a fresh reading that covers the sale.
        ("single short", |p| {
            p.observe_borrow("obj-AAA", dec!("1000000"), start(), start())?;
            sell(p, "AAA", dec!("40000"), start())
        }),
        // Long one name against short another, equal notionals: the book the
        // library's worst scenario is least able to hurt, so the bound the
        // generated worlds must clear is at its smallest.
        ("hedged long-short pair", |p| {
            p.observe_borrow("obj-BBB", dec!("1000000"), start(), start())?;
            buy(p, "AAA", dec!("40000"), start())?;
            sell(p, "BBB", dec!("40000"), start())
        }),
    ];
    let mut table = Vec::new();
    let mut inside = Vec::new();
    // The worst the library does to the single long, which is the bar a
    // generated world on the mirror short must clear: the library cannot hurt
    // a short, so "more than its worst" alone would be "more than nothing".
    let mut mirror_bar = None;
    let mut pair_bar = None;
    let mut long_unit_losses: std::collections::BTreeMap<&str, f64> = Default::default();
    for (label, build) in books {
        let (stress, equity, notional) = stressed_with_equity(build)?;
        let library_worst = stress
            .scenarios
            .iter()
            .map(|result| result.loss_fraction)
            .fold(f64::NEG_INFINITY, f64::max);
        // A pure short is the one book the library cannot hurt: its scenarios
        // are all down-shocks and a short gains from each, so its worst is
        // zero, and the premise is that fact rather than a positive loss.
        // The generated worlds below must still lose on it.
        assert!(
            library_worst.is_finite()
                && if label == "single short" {
                    library_worst == 0.0
                } else {
                    library_worst > 0.0
                },
            "premise ({label}): the library priced the book: {:?}",
            stress.scenarios
        );
        for name in qip_kernel::tail::SYNTHETIC_WORLDS {
            let world = stress
                .tail_worlds
                .iter()
                .chain(stress.advisory_worlds.iter())
                .find(|world| world.scenario == name)
                .unwrap_or_else(|| panic!("premise ({label}): {name} was not computed"));
            table.push(format!(
                "{label}: {name} {:.4} against the library's worst {library_worst:.4}",
                world.loss_fraction
            ));
            let bar = match label {
                "single short" => {
                    mirror_bar.expect("premise: the single long is measured before its mirror")
                }
                // The hedged book holds the capped pair's gross exposure in
                // the same two names, long one and short the other. The
                // library's worst is nearly nothing on it (a short gains from
                // every down-shock), so "more than the library's worst" would
                // be "more than 0.0065". The bar is the library's worst on the
                // all-long book of the same gross exposure: the generated
                // worlds must lose at least as much on the hedge as the
                // library's worst does on the same gross held long, which a
                // lowered amplification bound does not clear.
                "hedged long-short pair" => {
                    pair_bar.expect("premise: the capped pair is measured before its hedge")
                }
                _ => library_worst,
            };
            if world.loss_fraction <= bar {
                inside.push(format!("{label}: {name} is inside the bar {bar:.4}"));
            }
            // The short's loss, independently of the library and of the
            // mirror long: the world charges a short its worst retained
            // trough-to-peak RISE, amplified by a draw in the bound, on its
            // notional. So the loss as a fraction of equity must be the
            // exposure share times that rise times an amplification inside
            // the bound; a world that charged the short a fall (the sign flip
            // that makes a short gain) cannot land in this band.
            if label == "single short" {
                let (low, high) = qip_kernel::tail::SYNTHETIC_AMPLIFICATION;
                // The platform's tape for AAA: the catalogue price (100) the
                // fixture observes as a close first, then the 120 bars fed.
                let closes: Vec<f64> = std::iter::once(100.0)
                    .chain(
                        bars_with_noise("AAA", 120, 0.0, 0.10)
                            .iter()
                            .map(|bar| bar.close.to_f64()),
                    )
                    .collect();
                let rise = worst_rise(&closes);
                let exposure = notional / equity;
                // The sign, which a band cannot show: the tape's worst rise
                // (what a short loses) and worst fall (what a long loses)
                // differ, and on the same draw the short's loss per unit of
                // notional is the long's times rise over fall. A world that
                // charged each leg the other's excursion would land the ratio
                // at fall over rise instead.
                let fall = worst_fall(&closes);
                assert!(
                    (rise / fall - 1.0).abs() > 0.05,
                    "premise: the tape's rise {rise:.4} and fall {fall:.4} differ enough to \
                     tell the sign of a leg from the other"
                );
                let unit_loss = world.loss / notional;
                let long_unit_loss = long_unit_losses
                    .get(name)
                    .copied()
                    .expect("premise: the single long is measured before its mirror");
                assert!(
                    (unit_loss / long_unit_loss - rise / fall).abs() < 0.01 * rise / fall,
                    "{label}: {name} charges the short {unit_loss:.4} per unit against the \
                     long's {long_unit_loss:.4}; the tape's rise over fall is {:.4}, so the \
                     short and the long are not charged their own sides' excursions",
                    rise / fall
                );
                let (floor, ceiling) = (exposure * rise * low, exposure * rise * high);
                let tolerance = 0.02 * ceiling;
                assert!(
                    rise > 0.0
                        && world.loss_fraction >= floor - tolerance
                        && world.loss_fraction <= ceiling + tolerance,
                    "{label}: {name} loses {:.4} of equity; exposure {exposure:.4} times the \
                     tape's worst rise {rise:.4} times an amplification in [{low}, {high}] is \
                     [{floor:.4}, {ceiling:.4}]",
                    world.loss_fraction
                );
            }
        }
        if label == "single position" {
            mirror_bar = Some(library_worst);
            for name in qip_kernel::tail::SYNTHETIC_WORLDS {
                let world = stress
                    .tail_worlds
                    .iter()
                    .chain(stress.advisory_worlds.iter())
                    .find(|world| world.scenario == name)
                    .expect("premise: the single long's worlds were computed");
                long_unit_losses.insert(name, world.loss / notional);
            }
        }
        if label == "capped long pair" {
            pair_bar = Some(library_worst);
        }
    }
    eprintln!("{table:#?}");
    assert!(inside.is_empty(), "{inside:#?} in {table:#?}");
    Ok(())
}

// --- R12-RISK-4121: survivability under counterparty failure ---------------

/// R12-RISK-4121, the cycle's own record. DECIDE journals every tail world it
/// judged the book against with its loss and its verdict, survivors beside
/// failures, so "the book survives counterparty failure" is something the
/// log says and not something a test infers from an empty failure list.
///
/// Mutation: drop the `capped.extend(sizing.tail_verdicts())` line in
/// `construct_from` (`platform.rs`), or empty `TailResponse::priced` in
/// `qip-survival`'s `tail_response`: the detail line carries no verdict and
/// the first assertion fails.
#[test]
fn decide_journals_every_priced_tail_world_with_its_loss_and_verdict() -> Result<()> {
    let (platform, detail) =
        a_cycle_that_sizes_a_thesis_beside_a_book_long_bbb(&narrow_returns(120), dec!("60000"))?;
    let budget = platform
        .sizing_budget()
        .expect("premise: DECIDE constructed, so the governor holds its budget");
    let tail = budget.tail.as_ref().expect("premise: DECIDE read a tail");
    assert!(
        tail.priced.len() > 1,
        "premise: more than one world was priced: {:?}",
        tail.priced
    );
    assert!(
        tail.priced.iter().any(|world| world.loss_fraction > 0.0),
        "premise: a world with a positive loss was priced, so the loop below cannot pass empty: {:?}",
        tail.priced
    );
    assert!(
        detail.contains("tail worlds judged at the 20% tolerance:"),
        "DECIDE's detail names no tail verdicts: {detail}"
    );
    for world in &tail.priced {
        let verdict = if world.loss_fraction > tail.tolerance {
            "fails"
        } else {
            "survives"
        };
        let line = format!(
            "{} {:.1}% {verdict}",
            world.scenario,
            world.loss_fraction * 100.0
        );
        assert!(
            detail.contains(&line),
            "world {} has no `{line}` entry in DECIDE's detail: {detail}",
            world.scenario
        );
    }
    assert!(
        detail.contains(&format!(
            "{} {:.1}% survives",
            qip_kernel::tail::COUNTERPARTY_FAILURE,
            tail.priced
                .iter()
                .find(|world| world.scenario == qip_kernel::tail::COUNTERPARTY_FAILURE)
                .expect("premise: the counterparty-failure world was priced")
                .loss_fraction
                * 100.0
        )),
        "the surviving counterparty-failure verdict is not journaled: {detail}"
    );
    Ok(())
}

/// R12-RISK-4121, the failing verdict. The surviving branch of
/// `SizingBudget::tail_verdicts` had a test and the failing one had none, so
/// the line DECIDE journals for a world the book fails could have read
/// `survives` and nothing would have said so. The governor is handed one world
/// over the tolerance and one under it, with a tolerance of 20% of equity, and
/// the line it produces names the first as failing and the second as
/// surviving, in that order, and never says `survives` of the failing one.
///
/// A cycle cannot reach this honestly (the survival gate refuses the order
/// that would open a book failing a world, see the test below), which is why
/// the governor is driven directly: it is the code `construct_from` calls and
/// whose `tail_verdicts` line DECIDE journals.
///
/// Mutations, each restored: `world.loss_fraction > tail.tolerance` in
/// `SizingBudget::tail_verdicts` set to `false` (the failing world reads
/// `survives`); then to `>=` (the world exactly at the tolerance reads
/// `fails`).
#[test]
fn decide_journals_a_failing_tail_world_with_verdict_fails() -> Result<()> {
    use qip_kernel::survival::{LedgerFigures, StressedWorlds, SurvivalGovernor, WorldLoss};
    let figures = LedgerFigures {
        equity: dec!("10000000"),
        held: Decimal::ZERO,
        obligations: Decimal::ZERO,
        deployable: dec!("10000000"),
        gross: Decimal::ZERO,
        ..LedgerFigures::default()
    };
    let worlds = StressedWorlds {
        worlds: vec![
            WorldLoss {
                scenario: "over-the-line".to_string(),
                loss_fraction: 0.25,
            },
            WorldLoss {
                scenario: "exactly-on-the-line".to_string(),
                loss_fraction: 0.20,
            },
            WorldLoss {
                scenario: "under-the-line".to_string(),
                loss_fraction: 0.05,
            },
        ],
    };
    let mut governor = SurvivalGovernor::default();
    let budget = governor.size(figures, Some(&worlds), 0.20, &[], start())?;
    let tail = budget
        .tail
        .as_ref()
        .expect("premise: a stressed construction carries a tail response");
    assert!(
        !tail.priced.is_empty()
            && tail.priced.iter().any(|world| world.loss_fraction > 0.0)
            && tail
                .priced
                .iter()
                .any(|world| world.loss_fraction > tail.tolerance),
        "premise: the response priced a world over the tolerance: {:?}",
        tail.priced
    );
    let detail = budget
        .tail_verdicts()
        .expect("premise: priced worlds produce a verdict line");
    assert!(
        detail.contains("over-the-line 25.0% fails"),
        "the failing world is not journaled as failing: {detail}"
    );
    assert!(
        !detail.contains("over-the-line 25.0% survives"),
        "the failing world is journaled as surviving: {detail}"
    );
    assert!(
        detail.contains("exactly-on-the-line 20.0% survives")
            && detail.contains("under-the-line 5.0% survives"),
        "a world at or under the tolerance is not journaled as surviving: {detail}"
    );
    Ok(())
}

/// R12-RISK-4121, the failing branch's recorded capital response. A paper book
/// opened at 1.1x equity would lose 22% of equity when its counterparty fails
/// (20% of gross), over the platform's 20% tolerance; the survival gate
/// refuses the order that would open it, and the refusal sits on the outcome
/// chain naming the survival limit. That refusal is the capital response: the
/// book never reaches the failing world.
///
/// Mutation: make `install_survival_limit` (`qip-kernel/src/survival.rs`)
/// return the set unchanged — the 1.1x buy is admitted and the first
/// assertion fails.
#[test]
fn a_one_point_one_x_book_is_refused_by_the_survival_gate_and_the_refusal_is_the_recorded_response()
-> Result<()> {
    let mut platform = platform()?;
    platform.observe(bars_from_returns("BBB", &narrow_returns(120), 120));
    // Premise, as arithmetic: 1.1x gross at 20% loss-given-default is over the
    // tolerance DECIDE judges at, so admitting the order would fail the world.
    const {
        assert!(
            1.1 * qip_survival::tail::COUNTERPARTY_LOSS_GIVEN_DEFAULT > PLATFORM_STRESS_TOLERANCE,
            "premise: a 1.1x book fails the counterparty-failure world"
        );
    }
    let error = buy(&mut platform, "BBB", dec!("110000"), start())
        .expect_err("a book at 1.1x equity was admitted");
    assert!(
        error.message().contains("survival-gross"),
        "the survival gate did not refuse the levered order: {}",
        error.message()
    );
    let capture = platform.outcomes();
    capture.verify()?;
    assert!(
        capture.refusals().iter().any(|entry| matches!(
            &entry.decision.action,
            qip_twin::capture::Action::Rejected { reason, .. } if reason.contains("survival-gross")
        )),
        "the refusal is not on the outcome chain: {:?}",
        capture.tally()
    );
    assert!(
        platform.positions_at_cost().is_empty(),
        "a refused order left a position: {:?}",
        platform.positions_at_cost()
    );
    Ok(())
}

/// R12-RISK-4121, the short-book objection: the counterparty-failure world
/// charges custodied gross, so a short of the same size fails it exactly as
/// the long does. A book that netted its shorts against its longs would read
/// the hedged book as safe and the failure world as a smaller number.
///
/// Mutation: in `tail::worlds` charge `notional` rather than `notional.abs()`
/// to `gross` — the short book's loss is no longer equal to the long's.
#[test]
fn the_counterparty_failure_world_charges_a_short_book_as_it_charges_the_long() {
    let history = std::collections::BTreeMap::from([(
        "obj-BBB".to_string(),
        (0..60)
            .map(|i| 100.0 + f64::from(i % 7))
            .collect::<Vec<f64>>(),
    )]);
    let loss_of = |notional: f64| {
        qip_kernel::tail::worlds(
            &[("obj-BBB".to_string(), notional)],
            &history,
            100_000.0,
            start(),
        )
        .into_iter()
        .find(|world| world.scenario == qip_kernel::tail::COUNTERPARTY_FAILURE)
        .expect("premise: the counterparty-failure world was computed")
        .loss_fraction
    };
    let long = loss_of(60_000.0);
    let short = loss_of(-60_000.0);
    assert!(
        (long - 0.12).abs() < 1e-9,
        "premise: 60% gross loses 20% of it, 12% of equity: {long}"
    );
    assert!(
        (long - short).abs() < 1e-12,
        "a short book of equal gross loses {short}, the long {long}"
    );
}
