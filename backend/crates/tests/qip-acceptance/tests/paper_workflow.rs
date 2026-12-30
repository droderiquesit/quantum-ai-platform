//! The whole paper workflow, from data in to a result a person can read, and
//! what must not change it.
//!
//! ```text
//! observe (macro releases, a declared catalyst, bars, ticks)
//!   -> run_cycle: state, detection, reasoning, sizing, risk, release, simulated fill
//!   -> the event log, the desk's book, the desk's ledger records
//!   -> qip-ledgerd's double-entry store      (reconciled against the book)
//!   -> LEARN's outcome rows
//!   -> GET /api/v1/pnl                       (reconciled against all three)
//! ```
//!
//! The other slices each hold one seam. None of them reached the last hop,
//! because until 2026-12-30 it did not exist: `GET /pnl` always answered an
//! absence, so the loop earned or lost and nobody could read which.
//!
//! The opening position is the cycle's own decision, on the fixture
//! `vertical_slice_decide.rs` explains at length. The exit is submitted through
//! `Platform::submit_order`, the function ACT calls: the cycle has no reason to
//! close a one-day-old thesis, and a profit is realised only by closing one.

#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_api::auth::{Authenticator, Credential, Role};
use qip_api::http::{Method, Request};
use qip_api::routes::Api;
use qip_api::{Handler, RateLimiter};
use qip_contracts::ledger::Account;
use qip_core::error::Result;
use qip_core::time::{Duration, Timestamp};
use qip_core::{Clock, Context, Decimal, ManualClock, ObjectId, dec, sha256_hex};
use qip_execution_engine::order::{Order, Side};
use qip_financial::asset_class::{InstrumentType, Sector};
use qip_financial::intelligence::MacroObservation;
use qip_financial::object::FinancialObject;
use qip_financial::quality::{DataQuality, LicensingClass, Provenance};
use qip_financial::universe::Universe;
use qip_kernel::desk_ledger::DESK_CELL;
use qip_kernel::{Platform, PlatformConfig};
use qip_ledgerd::store::{Delivery, Disposition, LedgerStore, P1Record};
use qip_ledgerd::telemetry::LedgerTelemetry;
use qip_market::bar::{Bar, Interval};
use qip_market::corporate_action::{CorporateAction, CorporateActionKind};
use qip_market::quote::Tick;
use qip_market_ingestion::adapter::SensedRecord;
use qip_observability::Telemetry;
use qip_observability::metrics::Metrics;
use qip_risk::limits::{Limit, LimitKind, LimitSet};
use qip_storage::EngineConfig;
use qip_world_model::vocabulary::MacroSeries;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const TAPE_BARS: usize = 400;

fn start() -> Timestamp {
    Timestamp::from_secs(1_760_000_000)
}

fn acme() -> ObjectId {
    ObjectId::from_string("obj-ACME")
}

fn universe() -> Universe {
    let mut universe = Universe::new();
    universe
        .insert(
            FinancialObject::builder(
                acme(),
                "ACME",
                InstrumentType::CommonStock,
                qip_financial::costs::LiquidityProfile::listed(Decimal::from_int(5_000_000), 3.0),
            )
            .venue("XNYS")
            .geography("US")
            .sector(Sector::InformationTechnology)
            .price(dec!("100"))
            .provenance(Provenance::synthetic("paper-workflow", start()))
            .build(start())
            .expect("valid instrument"),
        )
        .expect("insertable");
    universe
}

fn bar(at: Timestamp, open: f64, close: f64) -> SensedRecord {
    SensedRecord::Bar(Box::new(Bar {
        object_id: acme(),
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

/// A quiet daily tape that drops twelve percent on its final bar. The noise is
/// a fixed irrational rotation so the scenario reproduces exactly. The drop is
/// last on purpose: a drop earlier in the tape leaves a volatility-shift
/// anomaly at the head of the queue, whose claim is about the option and not
/// the underlying (`valuation_seam.rs` records the same trap).
fn tape() -> Vec<SensedRecord> {
    let mut price = 100.0_f64;
    (0..TAPE_BARS)
        .map(|i| {
            let noise = ((i as f64 * 0.7548776662) % 1.0 - 0.5) * 0.003;
            let drop = if i == TAPE_BARS - 1 { -0.12 } else { 0.0 };
            let open = price;
            price *= 1.0 + noise + drop;
            let at = start().saturating_sub(Duration::from_days((TAPE_BARS - i) as i64));
            bar(at, open, price)
        })
        .collect()
}

/// Forty prints of each of the four series the macro analyst reads, for the
/// instrument's economy, ending on a step that reads as supportive for risk
/// assets (policy rate, inflation and spreads down; growth up) by `steps`
/// noise-widths. Series are knowable on the day they refer to.
fn macro_calendar(steps: f64) -> Vec<SensedRecord> {
    const PRINTS: usize = 40;
    let mut records = Vec::new();
    // (series, level, noise amplitude, sign of a risk-supportive move)
    for (series, level, amplitude, supportive) in [
        (MacroSeries::PolicyRate, 4.0, 0.05, -1.0),
        (MacroSeries::InflationYoy, 3.0, 0.1, -1.0),
        (MacroSeries::GrowthYoy, 2.0, 0.2, 1.0),
        (MacroSeries::CreditSpreadBps, 120.0, 4.0, -1.0),
    ] {
        for i in 0..PRINTS {
            let noise = ((i as f64 * 0.7548776662 + 0.3) % 1.0 - 0.5) * 2.0 * amplitude;
            let step = if i == PRINTS - 1 {
                supportive * steps * amplitude
            } else {
                0.0
            };
            let at = start().saturating_sub(Duration::from_days((PRINTS - i) as i64 + 1));
            records.push(SensedRecord::Macro(Box::new(MacroObservation {
                series_id: series.series_id("US"),
                region: "US".to_string(),
                value: level + noise + step,
                unit: "pct".to_string(),
                reference_date: at,
                consensus: None,
                previous: None,
                is_revision: false,
                provenance: Provenance::synthetic("macro-fixture", at)
                    .with_licensing(LicensingClass::Synthetic),
                quality: DataQuality::default(),
                evidence_unretrievable: false,
            })));
        }
    }
    records
}

/// A dividend declaration three days before the drop: a knowable event that
/// precedes the move, which lets the catalyst detector link the two. Its
/// ex-date is a month out, so no adjustment of the tape is triggered.
fn declaration() -> Vec<SensedRecord> {
    vec![SensedRecord::CorporateAction(Box::new(CorporateAction {
        object_id: acme(),
        ex_date: start().saturating_add(Duration::from_days(30)),
        record_date: None,
        payment_date: None,
        kind: CorporateActionKind::CashDividend {
            amount: dec!("0.10"),
        },
        announced_at: start().saturating_sub(Duration::from_days(3)),
    }))]
}

/// A book at which the sized order's 60% first fill is a whole number of shares.
const BOOK: i64 = 10_006_000;

fn limits() -> LimitSet {
    LimitSet::new("paper-workflow")
        .with(Limit::new(
            "max-position-weight",
            LimitKind::MaxPositionWeight { limit: 0.10 },
        ))
        .with(Limit::new(
            "max-leverage",
            LimitKind::MaxLeverage { limit: 2.0 },
        ))
}

fn tick(at: Timestamp, sequence: u64, price: Decimal) -> SensedRecord {
    SensedRecord::Tick(Tick {
        object_id: acme(),
        venue: "XNYS".to_string(),
        at,
        capture_time: at.saturating_add(Duration::from_millis(40)),
        sequence: Some(sequence),
        price,
        volume: dec!("100"),
        quality: DataQuality::default(),
    })
}

/// The day after the cycle that opened the position.
fn next_day() -> Timestamp {
    start().saturating_add(Duration::from_days(1))
}

struct Scratch(PathBuf);

impl Scratch {
    fn new(label: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("qip-workflow-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a scratch directory");
        Self(dir)
    }

    fn log(&self) -> PathBuf {
        self.0.join("events.jsonl")
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn boot(log: &Path, at: Timestamp) -> Result<Platform> {
    let config = PlatformConfig::default()
        .with_initial_equity(Decimal::from_int(BOOK))
        .with_event_log_file(log);
    let (context, _clock) = Context::deterministic(at, config.seed);
    Platform::new(config, context, Telemetry::silent(), universe(), limits())
}

fn exit_order(platform: &mut Platform, quantity: Decimal, price: Decimal) -> Order {
    platform.order_from(
        acme(),
        Side::Sell,
        quantity,
        price,
        "prop-exit",
        vec!["hyp-exit".to_string()],
        next_day(),
    )
}

/// Data in, one cycle that opens a position by its own decision, a higher price
/// the next day, and part of the position sold into it.
fn traded(log: &Path) -> Result<(Platform, Order)> {
    let mut platform = boot(log, start())?;
    platform.observe(macro_calendar(6.0));
    platform.observe(tape());
    platform.observe(declaration());
    let report = platform.run_cycle(start());
    assert!(
        report.traversed_every_stage() && platform.orders().fills().len() == 1,
        "premise: the cycle's own decision filled once: {}",
        report.summarise()
    );
    platform.observe(vec![tick(next_day(), 1, dec!("96"))]);
    let exit = exit_order(&mut platform, dec!("500"), dec!("96"));
    platform.submit_order(exit.clone(), next_day())?;
    assert_eq!(
        platform.orders().fills().len(),
        2,
        "premise: the exit filled"
    );
    Ok((platform, exit))
}

/// `GET /api/v1/pnl` as a viewer would call it, against `platform`.
fn pnl(platform: Platform, at: Timestamp) -> (serde_json::Value, Arc<Mutex<Platform>>) {
    let clock = Arc::new(ManualClock::new(at));
    let platform = Arc::new(Mutex::new(platform));
    let api = Api::new(
        platform.clone(),
        Arc::new(Authenticator::new(vec![Credential::from_token(
            "reader",
            Role::Viewer,
            "reader-token".to_string(),
            at.saturating_sub(Duration::from_hours(1)),
            at.saturating_add(Duration::from_days(1)),
        )])),
        Arc::new(RateLimiter::new(Duration::from_secs(60), 1000)),
        clock,
    );
    let response = api.handle(&Request {
        method: Method::Get,
        path: "/api/v1/pnl".to_string(),
        query: BTreeMap::new(),
        headers: BTreeMap::from([(
            "authorization".to_string(),
            "Bearer reader-token".to_string(),
        )]),
        body: Vec::new(),
        peer: "127.0.0.1".to_string(),
    });
    assert_eq!(response.status, 200);
    let body = serde_json::from_slice(&response.body).expect("a JSON body");
    (body, platform)
}

fn money(value: &serde_json::Value) -> Decimal {
    let text = value
        .as_str()
        .unwrap_or_else(|| panic!("money is served as a string, not {value}"));
    Decimal::parse(text).expect("a decimal")
}

fn ledger(dir: &Path) -> LedgerStore {
    let clock: Arc<dyn Clock> = Arc::new(ManualClock::new(Timestamp::from_secs(1_790_000_000)));
    LedgerStore::open(
        dir,
        EngineConfig::new(clock),
        LedgerTelemetry::new(Arc::new(Metrics::new("qip-ledgerd"))),
    )
    .expect("the store opens")
}

fn trading() -> Account {
    Account::Trading {
        cell: DESK_CELL.to_string(),
        strategy: "central-desk".to_string(),
    }
}

/// Net profit worked out from the blotter alone: one buy, one partial sale of
/// it. Written here and not read from the platform, so a shared mistake in the
/// book and the report cannot agree with it.
fn net_from_the_blotter(platform: &Platform) -> Decimal {
    // In time order: `fills()` is ordered by order id.
    let mut fills = platform.orders().fills();
    fills.sort_by_key(|fill| fill.at);
    assert_eq!(fills.len(), 2, "premise: one entry and one exit");
    let (entry, exit) = (&fills[0], &fills[1]);
    assert!(
        exit.quantity < entry.quantity,
        "premise: part of the position is still open: {fills:?}"
    );
    (exit.price - entry.price) * exit.quantity - entry.costs - exit.costs
}

#[test]
fn data_in_becomes_a_decision_a_fill_a_ledger_entry_a_lesson_and_a_profit_a_person_can_read()
-> Result<()> {
    let scratch = Scratch::new("whole");
    let (mut platform, _) = traded(&scratch.log())?;
    let expected = net_from_the_blotter(&platform);
    assert!(
        !expected.is_zero(),
        "premise: a zero result would match a report that measured nothing"
    );

    // RECONCILIATION: the double-entry store, fed the desk's own records. Cash
    // plus the open position at cost is what was earned.
    let store = ledger(&scratch.0.join("ledger"));
    let records = platform.take_desk_outcomes();
    assert_eq!(records.len(), 2, "one ledger record per fill");
    for (offset, outcome) in records.iter().enumerate() {
        let record = P1Record::Outcome(Box::new(outcome.record.clone()));
        let delivery = Delivery {
            partition: "p0".to_string(),
            offset: offset as u64,
            record_hash: sha256_hex(&serde_json::to_vec(&record).expect("serialises")),
            record,
        };
        assert!(matches!(
            store.apply(&delivery).unwrap(),
            Disposition::Posted { .. }
        ));
        assert_eq!(
            store.apply(&delivery).unwrap(),
            Disposition::Duplicate,
            "a redelivered record posted twice"
        );
    }
    let (held, average) = platform.positions_at_cost()["obj-ACME"];
    assert_eq!(store.balance(&trading(), "obj-ACME").unwrap(), held);
    assert_eq!(
        store.balance(&trading(), "USD").unwrap() + held * average,
        expected
    );

    // LEARNING: both fills are outcome rows on an intact chain.
    let filled = platform
        .outcomes()
        .entries()
        .iter()
        .filter(|row| {
            matches!(
                row.decision.action,
                qip_twin::capture::Action::Filled { .. }
            )
        })
        .count();
    assert_eq!(filled, 2);
    platform.outcomes().verify()?;

    // WHAT A PERSON READS.
    let thinking = platform.compute_spend();
    let (body, _) = pnl(platform, next_day());
    assert_eq!(body["available"], true, "{body}");
    assert_eq!(body["posture"], "PAPER TRADING");
    assert_eq!(body["settlement"], "simulated");
    assert_eq!(body["fills"], 2);
    // The platform's own running bill, kept in memory, against the one the
    // report read back out of the log.
    assert!(
        thinking.is_positive(),
        "premise: the cycle that decided the trade was charged for"
    );
    assert_eq!(money(&body["total_compute"]), thinking);
    assert_eq!(
        money(&body["total_realised"]) - money(&body["total_fees"]),
        expected
    );
    let net = expected - thinking;
    assert_eq!(money(&body["total_net_profit"]), net);
    // The entry's fee belongs to the day it was paid.
    assert_eq!(body["day_fills"], 1);
    assert_ne!(money(&body["day_net_profit"]), net);
    let week = &body["windows"][1];
    assert_eq!(week["days"], 7);
    assert_eq!(week["rows"][0]["centre"], "firm");
    assert_eq!(money(&week["rows"][0]["net_profit"]), net);
    // Six centres have no book here, and unmeasured is not zero.
    assert_eq!(body["unmeasured_centres"].as_array().unwrap().len(), 6);
    assert_eq!(body["attribution"]["available"], false);
    Ok(())
}

#[test]
fn a_duplicate_event_a_stale_tick_a_replayed_order_and_a_restart_leave_the_result_unchanged()
-> Result<()> {
    let scratch = Scratch::new("adverse");
    let (platform, exit) = traded(&scratch.log())?;
    let (before, shared) = pnl(platform, next_day());
    assert_eq!(before["available"], true, "premise: {before}");
    let mut platform = Arc::into_inner(shared).unwrap().into_inner().unwrap();
    let book = (
        platform.cash(),
        platform.realised_pnl(),
        platform.trading_costs(),
        platform.positions_at_cost(),
    );

    // The same tick again, then one older than it at a price that would show.
    platform.observe(vec![tick(next_day(), 1, dec!("96"))]);
    platform.observe(vec![tick(
        start().saturating_sub(Duration::from_days(30)),
        0,
        dec!("1"),
    )]);
    // The same order again.
    assert!(
        platform.submit_order(exit, next_day()).is_err(),
        "a replayed order was accepted"
    );
    assert_eq!(
        (
            platform.cash(),
            platform.realised_pnl(),
            platform.trading_costs(),
            platform.positions_at_cost(),
        ),
        book,
        "a duplicate or stale input moved money"
    );
    let (after, shared) = pnl(platform, next_day());
    assert_eq!(after, before);
    drop(shared);

    // A new process over the same log, twice: a resume that wrote what it read
    // would show in the second.
    for restart in 1..=2 {
        let resumed = boot(&scratch.log(), next_day())?;
        assert_eq!(resumed.realised_pnl(), book.1, "restart {restart}");
        let (body, _) = pnl(resumed, next_day());
        assert_eq!(
            body, before,
            "restart {restart} reported a different result"
        );
    }
    Ok(())
}

#[test]
fn a_share_split_between_the_entry_and_the_exit_neither_makes_nor_hides_a_profit() -> Result<()> {
    // The report folds the log on its own. A fold that skipped the split would
    // cost the sold shares at the pre-split price: the live book disagrees, and
    // the desk would lose its report on the day of every split.
    let scratch = Scratch::new("split");
    let mut platform = boot(&scratch.log(), start())?;
    platform.observe(macro_calendar(6.0));
    platform.observe(tape());
    platform.observe(declaration());
    platform.run_cycle(start());
    let (before, cost) = platform.positions_at_cost()["obj-ACME"];
    platform.observe(vec![SensedRecord::CorporateAction(Box::new(
        CorporateAction {
            object_id: acme(),
            ex_date: next_day(),
            record_date: None,
            payment_date: None,
            kind: CorporateActionKind::Split { ratio: dec!("2") },
            announced_at: start(),
        },
    ))]);
    // A daily bar on the ex-date is what the tape crosses it with.
    platform.observe(vec![bar(next_day(), 44.0, 48.0)]);
    platform.run_cycle(next_day());
    let (after, split_cost) = platform.positions_at_cost()["obj-ACME"];
    assert_eq!(
        after,
        before * dec!("2"),
        "premise: the split reached the book and the cycle traded nothing else"
    );
    assert!(
        split_cost < cost,
        "premise: the split divided the cost basis"
    );

    let exit = exit_order(&mut platform, dec!("500"), dec!("48"));
    let id = exit.order_id.clone();
    platform.submit_order(exit, next_day())?;
    let sold = platform
        .orders()
        .fills()
        .into_iter()
        .find(|fill| fill.order_id == id)
        .expect("premise: the exit filled")
        .clone();
    let realised = (sold.price - split_cost) * sold.quantity;
    let (body, _) = pnl(platform, next_day());
    assert_eq!(body["available"], true, "{body}");
    assert_eq!(money(&body["total_realised"]), realised);
    Ok(())
}

#[test]
fn a_desk_that_has_not_traded_reports_no_result_rather_than_zero() -> Result<()> {
    let scratch = Scratch::new("idle");
    let platform = boot(&scratch.log(), start())?;
    assert!(platform.orders().fills().is_empty(), "premise");
    let (body, _) = pnl(platform, start());
    assert_eq!(body["available"], false, "{body}");
    assert!(body.get("total_net_profit").is_none(), "{body}");
    Ok(())
}
