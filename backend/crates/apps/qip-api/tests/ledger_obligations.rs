//! R12-CAPITAL-4086: `POST /cycle` reads `qip-ledgerd`'s obligations at the
//! cycle's instant and installs them before the cycle runs, so the survival
//! waterfall withholds what the ledger has pledged. The ledger is a stub
//! listener here answering the route's exact shape, `LedgerObligations` as
//! JSON, and recording what it was asked.

#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_api::auth::{Authenticator, Credential, RateLimiter, Role};
use qip_api::http::{Handler, Method, Request};
use qip_api::ledger_obligations::LedgerObligationsReader;
use qip_api::routes::Api;
use qip_contracts::ledger::{Account, LedgerObligations};
use qip_core::error::Result;
use qip_core::time::{Duration, Timestamp};
use qip_core::{Context, Decimal, ManualClock, ObjectId, dec};
use qip_financial::asset_class::{InstrumentType, Sector};
use qip_financial::costs::LiquidityProfile;
use qip_financial::extensions::{Extension, PrivateAssetDetails};
use qip_financial::object::FinancialObject;
use qip_financial::quality::{DataQuality, Provenance};
use qip_financial::universe::Universe;
use qip_kernel::config::PlatformConfig;
use qip_kernel::platform::Platform;
use qip_kernel::survival::SurvivalPolicy;
use qip_market::bar::{Bar, Interval};
use qip_market_ingestion::adapter::SensedRecord;
use qip_observability::Telemetry;
use qip_risk::limits::LimitSet;
use qip_risk::limits::{Limit, LimitKind};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

const ANALYST_TOKEN: &str = "analyst-token";

fn start() -> Timestamp {
    Timestamp::from_secs(1_760_000_000)
}

/// A ledger answering every request with `body`, and the request lines it
/// was sent.
fn stub_ledger(body: String) -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let asked = Arc::new(Mutex::new(Vec::new()));
    let seen = asked.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut buffer = [0u8; 4096];
            let read = stream.read(&mut buffer).unwrap_or(0);
            let text = String::from_utf8_lossy(&buffer[..read]).to_string();
            seen.lock()
                .unwrap()
                .push(text.lines().next().unwrap_or("").to_string());
            let answer = format!(
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\
                 connection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(answer.as_bytes());
        }
    });
    (format!("http://{address}"), asked)
}

fn api(reader: Option<LedgerObligationsReader>) -> Result<(Api, Arc<Mutex<Platform>>)> {
    let config = PlatformConfig::default();
    let clock = Arc::new(ManualClock::new(start()));
    let context = Context::new(clock.clone(), config.seed);
    let platform = Platform::new(
        config,
        context,
        Telemetry::silent(),
        Universe::new(),
        LimitSet::conservative_default(),
    )?;
    let platform = Arc::new(Mutex::new(platform));
    let authenticator = Arc::new(Authenticator::new(vec![Credential::from_token(
        "analyst@example.com",
        Role::Analyst,
        ANALYST_TOKEN.to_string(),
        start(),
        start().saturating_add(Duration::from_days(30)),
    )]));
    let rate_limiter = Arc::new(RateLimiter::new(Duration::from_secs(60), 1000));
    let mut api = Api::new(platform.clone(), authenticator, rate_limiter, clock);
    if let Some(reader) = reader {
        api = api.with_ledger_obligations(reader);
    }
    Ok((api, platform))
}

fn cycle(api: &Api) -> u16 {
    let mut headers = BTreeMap::new();
    headers.insert(
        "authorization".to_string(),
        format!("Bearer {ANALYST_TOKEN}"),
    );
    api.handle(&Request {
        method: Method::Post,
        path: "/api/v1/cycle".to_string(),
        query: BTreeMap::new(),
        headers,
        body: Vec::new(),
        peer: "127.0.0.1:1".to_string(),
    })
    .status
}

fn pledged_reading(at: Timestamp) -> Result<LedgerObligations> {
    let balances: BTreeMap<(Account, String), Decimal> = [
        (
            Account::Margin {
                venue: "XNYS".to_string(),
            },
            dec!("100000"),
        ),
        (
            Account::Collateral {
                counterparty: "prime-broker".to_string(),
            },
            dec!("300000"),
        ),
    ]
    .into_iter()
    .map(|(account, amount)| ((account, "USD".to_string()), amount))
    .collect();
    LedgerObligations::from_balances(&balances, "USD", at)
}

/// Mutation: remove the `observe_ledger_obligations` call from the cycle
/// route and the platform holds no reading after the cycle, so the ceiling
/// is not lowered and this fails.
#[test]
fn qip_apis_cycle_reads_qip_ledgerds_obligations_at_the_cycle_instant_and_a_ledger_pledge_lowers_the_ceiling_the_next_order_is_vetoed_against()
-> Result<()> {
    let (without, unread) = api(None)?;
    assert_eq!(cycle(&without), 202, "premise: a cycle runs with no reader");
    let open = unread
        .lock()
        .unwrap()
        .survival_gross_ceiling()
        .expect("premise: the ceiling is seeded");

    let reading = pledged_reading(start())?;
    let (url, asked) = stub_ledger(serde_json::to_string(&reading).unwrap());
    let (with, read) = api(Some(LedgerObligationsReader::new(Some(url))))?;
    assert_eq!(cycle(&with), 202, "the cycle ran");

    let requested = asked.lock().unwrap().clone();
    assert_eq!(
        requested,
        vec![format!(
            "GET /api/v1/ledger/obligations?unit=USD&as_of={} HTTP/1.1",
            start().as_secs()
        )],
        "the route was not asked once, at the cycle's instant, in the settlement currency"
    );
    let platform = read.lock().unwrap();
    assert_eq!(
        platform.ledger_obligations(),
        Some(&reading),
        "the reading was not installed"
    );
    let lowered = platform.survival_gross_ceiling().expect("re-seeded");
    assert!(
        lowered < open,
        "a ledger pledge did not lower the survival ceiling: {lowered} against {open}"
    );
    assert_eq!(
        open - lowered,
        dec!("300000"),
        "margin and the excess pledge are withheld, the covered part once"
    );
    Ok(())
}

/// A ledger that cannot be reached installs no reading, and the cycle still
/// runs and says why: a reading nobody took is not a reading of zero.
#[test]
fn an_unreachable_ledger_installs_no_reading_and_the_cycle_still_runs() -> Result<()> {
    // A port nothing listens on: bound, then dropped.
    let address = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let (with, read) = api(Some(LedgerObligationsReader::new(Some(format!(
        "http://{address}"
    )))))?;
    assert_eq!(cycle(&with), 202, "the cycle ran without the ledger");
    assert!(
        read.lock().unwrap().ledger_obligations().is_none(),
        "a reading was installed from a ledger that never answered"
    );
    Ok(())
}

// --- R12-CAPITAL-4087: the nine figures, in one cycle, from the ledger ------

fn object(symbol: &str) -> ObjectId {
    ObjectId::from_string(format!("obj-{symbol}"))
}

/// A listed name a cycle can size, and a private fund that is never traded
/// here and is in the universe for one reason: its 250,000 of undrawn
/// commitment is what the funding-maturity tier withholds, so that tier is
/// not asserted at a zero nothing could tell from an unread one.
fn sizing_universe() -> Result<Universe> {
    let mut universe = Universe::new();
    universe.insert(
        FinancialObject::builder(
            object("AAA"),
            "AAA",
            InstrumentType::CommonStock,
            LiquidityProfile::listed(Decimal::from_int(5_000_000), 3.0),
        )
        .venue("XNYS")
        .sector(Sector::InformationTechnology)
        .price(dec!("100"))
        .provenance(Provenance::synthetic("test", start()))
        .build(start())?,
    )?;
    universe.insert(
        FinancialObject::builder(
            object("PRIV"),
            "PRIV",
            InstrumentType::PrivateEquityFund,
            LiquidityProfile::illiquid(90.0, 250.0),
        )
        .venue("OTC")
        .geography("US")
        .price(dec!("100"))
        .extension(Extension::PrivateAsset(PrivateAssetDetails {
            vintage_year: 2024,
            committed_capital: dec!("400000"),
            called_capital: dec!("150000"),
            distributed_capital: Decimal::ZERO,
            residual_value: dec!("160000"),
            stage: "buyout".to_string(),
            lockup_years: 1.0,
            capital_call_notice_days: 10,
            call_schedule: None,
        }))
        .provenance(Provenance::synthetic("administrator", start()))
        .build(start())?,
    )?;
    Ok(universe)
}

/// 120 quiet daily bars ending on a nine per cent drop: the tape
/// `holdings.rs` sizes a thesis from.
fn tape(symbol: &str) -> Vec<SensedRecord> {
    const TAPE: usize = 120;
    let mut price = 100.0_f64;
    (0..TAPE)
        .map(|i| {
            let noise = ((i as f64 * 0.7548776662) % 1.0 - 0.5) * 0.008;
            let drop = if i == TAPE - 1 { -0.09 } else { 0.0 };
            let open = price;
            price *= 1.0 + noise + drop;
            SensedRecord::Bar(Box::new(Bar {
                object_id: object(symbol),
                venue: "XNYS".to_string(),
                interval: Interval::Day,
                open_time: start().saturating_sub(Duration::from_days((TAPE - i) as i64)),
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

/// [`api`] over a book a cycle sizes into: the universe above, the review
/// floor the kernel's own fixtures use, and a leverage cap alone.
fn sizing_api(reader: Option<LedgerObligationsReader>) -> Result<(Api, Arc<Mutex<Platform>>)> {
    let mut config = PlatformConfig::default();
    config.review.minimum_surviving_confidence = 0.10;
    let clock = Arc::new(ManualClock::new(start()));
    let context = Context::new(clock.clone(), config.seed);
    let platform = Platform::new(
        config,
        context,
        Telemetry::silent(),
        sizing_universe()?,
        LimitSet::new("survival-figures-test").with(
            Limit::new("max-leverage", LimitKind::MaxLeverage { limit: 2.0 })
                .with_rationale("gross exposure is capped at 2x equity"),
        ),
    )?;
    let platform = Arc::new(Mutex::new(platform));
    let authenticator = Arc::new(Authenticator::new(vec![Credential::from_token(
        "analyst@example.com",
        Role::Analyst,
        ANALYST_TOKEN.to_string(),
        start(),
        start().saturating_add(Duration::from_days(30)),
    )]));
    let rate_limiter = Arc::new(RateLimiter::new(Duration::from_secs(60), 1000));
    let mut api = Api::new(platform.clone(), authenticator, rate_limiter, clock);
    if let Some(reader) = reader {
        api = api.with_ledger_obligations(reader);
    }
    {
        let mut platform = platform.lock().unwrap();
        // The policy every shipped root installs when nothing is configured
        // (qip-api `main.rs` `apply_survival_policy`). `Platform::new` alone
        // runs the library's zero policy, under which the emergency reserve
        // is a zero nothing could tell from a tier that was never derived.
        platform.set_survival_policy(SurvivalPolicy::shipped());
        platform.observe(tape("AAA"));
    }
    Ok((api, platform))
}

/// A reading with all three obligations the ledger carries: 100,000 of
/// margin booked, 300,000 of collateral pledged, and 40,000 accrued and owed
/// (a credit balance on an accrual account).
fn full_reading(at: Timestamp) -> Result<LedgerObligations> {
    let balances: BTreeMap<(Account, String), Decimal> = [
        (
            Account::Margin {
                venue: "XNYS".to_string(),
            },
            dec!("100000"),
        ),
        (
            Account::Collateral {
                counterparty: "prime-broker".to_string(),
            },
            dec!("300000"),
        ),
        (
            Account::Accrual {
                accrual_type: "settlement".to_string(),
            },
            dec!("-40000"),
        ),
    ]
    .into_iter()
    .map(|(account, amount)| ((account, "USD".to_string()), amount))
    .collect();
    LedgerObligations::from_balances(&balances, "USD", at)
}

/// The platform's own ledgers as they stand before a cycle: tracked equity,
/// the reservation ledger's active holds, and the commitment book's unfunded
/// total.
fn ledgers_before(platform: &Arc<Mutex<Platform>>) -> Result<(Decimal, Decimal, Decimal)> {
    let platform = platform.lock().unwrap();
    Ok((
        platform.equity(),
        platform.reservations().reserved_total(),
        platform.commitments().unfunded_total(start())?,
    ))
}

/// R12-CAPITAL-4087: in one `POST /cycle`, the construction's survival
/// waterfall states all nine capital figures, and each is the figure the
/// ledger reading and the platform's own ledgers give, not one a caller
/// typed in: NAV, free cash, reserved cash, margin, collateral, settlement
/// obligations, funding maturity, the emergency reserve and deployable
/// capital.
///
/// The control is the same book cycled with no ledger read. Its margin,
/// collateral and settlement are zero and its deployable capital is higher
/// by exactly what the reading withholds, so the three ledger figures in the
/// read run came from the reading and from nowhere else.
///
/// Reserved cash is a true zero here: a paper cycle releases a proposal's
/// hold when its order fills, so no hold is active when the construction
/// runs. The assertion still compares the tier with the reservation ledger.
///
/// Mutations: in `CombinedObligations::settlement_due` (qip-survival) read
/// the ledger's owed accruals as zero — the settlement assertion fails; in
/// `SurvivalGovernor::budget` drop `.with_collateral_posted` — the waterfall
/// no longer reconciles with the ledger's deployable figure, the
/// construction is refused, and the premise that a budget was recorded
/// fails; remove the `observe_ledger_obligations` call from the cycle route
/// — the margin assertion fails.
#[test]
fn in_one_cycle_all_nine_survival_figures_derive_from_the_ledgerd_reading_and_the_platforms_own_ledgers()
-> Result<()> {
    let policy = SurvivalPolicy::shipped();
    assert!(
        policy.emergency_reserve_fraction().is_positive()
            && policy.hedge_capacity_fraction().is_positive(),
        "premise: the shipped policy withholds an emergency reserve and hedge capacity"
    );

    // The control: no ledger is read.
    let (without, unread) = sizing_api(None)?;
    let (equity, held, unfunded) = ledgers_before(&unread)?;
    assert_eq!(cycle(&without), 202, "premise: the control cycle ran");
    let control = unread
        .lock()
        .unwrap()
        .sizing_budget()
        .cloned()
        .expect("premise: the control cycle ran a construction");
    assert_eq!(control.at, start());
    assert_eq!(
        (
            control.survival.margin_required,
            control.survival.collateral_posted,
            control.survival.settlement_required,
        ),
        (Decimal::ZERO, Decimal::ZERO, Decimal::ZERO),
        "premise: a flat book with no ledger read withholds none of the three"
    );

    // The read run: the same book, and qip-ledgerd answers the cycle.
    let reading = full_reading(start())?;
    assert_eq!(
        (reading.margin(), reading.collateral(), reading.settlement()),
        (dec!("100000"), dec!("300000"), dec!("40000")),
        "premise: the reading carries all three obligations"
    );
    let (url, asked) = stub_ledger(serde_json::to_string(&reading).unwrap());
    let (with, read) = sizing_api(Some(LedgerObligationsReader::new(Some(url))))?;
    assert_eq!(
        ledgers_before(&read)?,
        (equity, held, unfunded),
        "premise: both runs start from the same ledgers"
    );
    assert_eq!(
        (equity, unfunded),
        (dec!("10000000"), dec!("250000")),
        "premise: the book's equity, and the fund's undrawn commitment"
    );
    assert_eq!(cycle(&with), 202, "the cycle ran");
    assert_eq!(
        asked.lock().unwrap().len(),
        1,
        "the ledger was read once, in this one cycle"
    );
    let platform = read.lock().unwrap();
    let budget = platform.sizing_budget().cloned().expect(
        "premise: the cycle ran a construction and recorded its budget; a waterfall that \
         disagrees with the ledger is refused and records none",
    );
    assert_eq!(budget.at, start(), "the budget is this cycle's");
    assert!(
        platform
            .proposals()
            .iter()
            .any(|proposal| !proposal.legs.is_empty()),
        "premise: the construction sized a leg against the budget"
    );
    let waterfall = &budget.survival;

    // 1. NAV: tracked equity.
    assert_eq!(waterfall.total_capital, equity);
    // 2. Free cash: equity less the active holds.
    assert_eq!(budget.free_cash, equity - held);
    // 3. Reserved cash: the reservation ledger's active holds.
    assert_eq!(waterfall.reserved_cash, held);
    // 4. Margin: the ledger's booked requirement (the review's is zero on a
    //    flat book, as the control shows).
    assert_eq!(waterfall.margin_required, dec!("100000"));
    // 5. Collateral: the pledge beyond the margin it covers, counted once.
    assert_eq!(waterfall.collateral_posted, dec!("200000"));
    // 6. Settlement obligations: the ledger's owed accruals.
    assert_eq!(waterfall.settlement_required, dec!("40000"));
    // 7. Funding maturity: the commitment book's unfunded total.
    assert_eq!(waterfall.funding_maturity_required, unfunded);
    // 8. Emergency reserve: the policy's fraction of equity (ADR 0159 D).
    let emergency = equity * policy.emergency_reserve_fraction();
    assert_eq!(emergency, dec!("500000"));
    assert_eq!(waterfall.nav_floor, emergency);
    // 9. Deployable capital: what the tiers above, the hedge capacity and
    //    the stressed reserve leave. Stated as a figure, and as the identity.
    let hedge = equity * policy.hedge_capacity_fraction();
    assert_eq!(waterfall.hedge_capacity, hedge);
    assert_eq!(waterfall.stressed_liquidity_reserve, Decimal::ZERO);
    assert_eq!(waterfall.opportunity_capital, dec!("8410000"));
    assert_eq!(
        waterfall.opportunity_capital,
        equity
            - held
            - unfunded
            - dec!("100000")
            - dec!("200000")
            - dec!("40000")
            - emergency
            - hedge
    );
    assert_eq!(budget.deployable, equity - held - unfunded);

    // Against the control: only the three ledger figures moved, and
    // deployable capital fell by exactly their sum.
    assert_eq!(waterfall.total_capital, control.survival.total_capital);
    assert_eq!(waterfall.nav_floor, control.survival.nav_floor);
    assert_eq!(
        waterfall.funding_maturity_required,
        control.survival.funding_maturity_required
    );
    assert_eq!(
        control.survival.opportunity_capital - waterfall.opportunity_capital,
        dec!("340000")
    );
    Ok(())
}

/// A ledger reading that pledges more than the book holds refuses the
/// cycle's sizing: no budget is recorded and nothing is sized, where the
/// same book with a reading it can cover sizes a leg.
///
/// The failure prevented: a waterfall whose tiers exceed the capital would
/// otherwise release a budget of zero or less and the cycle would read as
/// quiet rather than refused.
///
/// Mutation: remove the `observe_ledger_obligations` call from the cycle
/// route — the pledge never reaches the waterfall, the cycle sizes a leg and
/// the first assertion fails.
#[test]
fn a_ledger_reading_the_book_cannot_cover_refuses_the_cycles_sizing() -> Result<()> {
    let balances: BTreeMap<(Account, String), Decimal> = [(
        (
            Account::Collateral {
                counterparty: "prime-broker".to_string(),
            },
            "USD".to_string(),
        ),
        dec!("20000000"),
    )]
    .into_iter()
    .collect();
    let reading = LedgerObligations::from_balances(&balances, "USD", start())?;
    let (url, _asked) = stub_ledger(serde_json::to_string(&reading).unwrap());
    let (with, read) = sizing_api(Some(LedgerObligationsReader::new(Some(url))))?;
    let equity = read.lock().unwrap().equity();
    assert!(
        reading.collateral() > equity,
        "premise: the pledge exceeds the book's equity of {equity}"
    );
    assert_eq!(cycle(&with), 202, "the cycle ran");
    let platform = read.lock().unwrap();
    assert_eq!(
        platform.ledger_obligations(),
        Some(&reading),
        "premise: the reading was installed"
    );
    assert!(
        platform.sizing_budget().is_none(),
        "a budget was recorded against a pledge the book cannot cover: {:?}",
        platform.sizing_budget()
    );
    assert!(
        platform
            .proposals()
            .iter()
            .all(|proposal| proposal.legs.is_empty()),
        "a leg was sized against a pledge the book cannot cover"
    );
    // Premise for the two assertions above: the same book sizes a leg when
    // the ledger pledges what it can cover (the test above).
    Ok(())
}
