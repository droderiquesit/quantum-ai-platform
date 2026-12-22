//! `GET /portfolio/holdings` — each held position's valuation confidence,
//! investment horizon and expected liquidity (R12-ASSET-4067).
//!
//! The record existed in the kernel and nothing served it, so the desk could
//! not see why any position was held. The premise every test asserts first is
//! that the book holds a position, so an empty list below is a statement
//! about the route and not about a book that holds nothing.

// The workspace denies `panic_in_result_fn` for production code, where an
// assertion that aborts a `Result`-returning function is a bug. In a test the
// assertion is the deliverable, and `?` is what keeps the setup readable.
#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_api::auth::{Authenticator, Credential, RateLimiter, Role};
use qip_api::http::{Handler, Method, Request, Response};
use qip_api::routes::{Api, ROUTES};
use qip_core::error::{Error, Result};
use qip_core::time::{Duration, Timestamp};
use qip_core::{Context, Decimal, ManualClock, ObjectId, dec};
use qip_financial::asset_class::{InstrumentType, Sector};
use qip_financial::extensions::{Extension, PrivateAssetDetails};
use qip_financial::object::FinancialObject;
use qip_financial::quality::{DataQuality, Provenance};
use qip_financial::universe::Universe;
use qip_kernel::config::PlatformConfig;
use qip_kernel::platform::Platform;
use qip_market::bar::{Bar, Interval};
use qip_market_ingestion::adapter::SensedRecord;
use qip_observability::Telemetry;
use qip_risk::limits::{Limit, LimitKind, LimitSet};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

/// The liquidity every fixture here states, because nothing states it for
/// them. `LiquidityProfile` has no `Default` on purpose: `MinLiquidity` and
/// `MaxDaysToLiquidate` are controls whose job is to veto, and a fixture may
/// state its own premise but may not inherit one nobody wrote down.
fn fixture_liquidity() -> qip_financial::costs::LiquidityProfile {
    qip_financial::costs::LiquidityProfile::listed(Decimal::from_int(5_000_000), 3.0)
}

fn object(symbol: &str) -> ObjectId {
    ObjectId::from_string(format!("obj-{symbol}"))
}

fn universe() -> Result<Universe> {
    let mut universe = Universe::new();
    for symbol in ["AAA", "BBB", "ZZZ"] {
        universe.insert(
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
            .build(start())?,
        )?;
    }
    Ok(universe)
}

/// Limits wide enough that a thesis is sized rather than refused — the
/// kernel's own learning fixture's. A book that refused everything would
/// stage a proposal with no legs, and the leg assertions below would pass
/// vacuously.
fn limits() -> LimitSet {
    LimitSet::new("proposals-test")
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

const TAPE: usize = 120;
const DROP: f64 = -0.09;

/// The kernel's own valuation fixture's tape: quiet noise, then a sharp move
/// on the last bar.
///
/// The move has to be on the *last* bar rather than partway through. A jump
/// the tape has since recovered from is history; a jump the tape ends on is a
/// thesis, and only a thesis is sized into a leg.
fn tape(symbol: &str) -> Vec<SensedRecord> {
    let mut price = 100.0_f64;
    (0..TAPE)
        .map(|i| {
            let noise = ((i as f64 * 0.7548776662) % 1.0 - 0.5) * 0.008;
            let drop = if i == TAPE - 1 { DROP } else { 0.0 };
            let open = price;
            price *= 1.0 + noise + drop;
            let at = start().saturating_sub(Duration::from_days((TAPE - i) as i64));
            bar(symbol, at, open, price)
        })
        .collect()
}

const ANALYST_TOKEN: &str = "analyst-token";
const VIEWER_TOKEN: &str = "viewer-token";
const PATH: &str = "/portfolio/holdings";

fn start() -> Timestamp {
    Timestamp::from_secs(1_760_000_000)
}

struct Rig {
    api: Api,
    platform: Arc<Mutex<Platform>>,
    /// The clock the API and the platform both read, kept so a test can move
    /// time past a mark's review date and read the route again.
    clock: Arc<ManualClock>,
}

fn rig() -> Result<Rig> {
    rig_over(universe()?, limits())
}

/// [`rig`] over a stated universe and limit set, so a fixture that needs a
/// private fund beside a listed name states both rather than borrowing the
/// three listed names above.
fn rig_over(universe: Universe, limits: LimitSet) -> Result<Rig> {
    // The review floor the kernel's own fixtures use. `ReviewPolicy`'s
    // default floor is tuned for a platform with a history; over a 120-bar
    // synthetic tape nothing survives it, every cycle records "no thesis
    // cleared the action bar", and a route test would then assert against a
    // proposal with no legs — which is how the first draft of this file
    // passed while proving nothing.
    let config = {
        let mut config = PlatformConfig::default();
        // The field is set rather than the struct rebuilt because
        // `ReviewPolicy` is re-exported privately by the kernel's config
        // module, and naming it here would mean a dependency on
        // `qip-reasoning-engine` that this crate has no other reason to hold.
        config.review.minimum_surviving_confidence = 0.10;
        config
    };
    let clock = Arc::new(ManualClock::new(start()));
    let context = Context::new(clock.clone(), config.seed);
    let mut platform = Platform::new(config, context, Telemetry::silent(), universe, limits)?;
    // R12-RISK-4096: an order on an instrument nothing has priced is refused,
    // so each listed instrument has observed its catalogue price as a close.
    platform.observe_listed_closes(start());
    let platform = Arc::new(Mutex::new(platform));
    let authenticator = Arc::new(Authenticator::new(vec![
        Credential::from_token(
            "analyst@example.com",
            Role::Analyst,
            ANALYST_TOKEN.to_string(),
            start(),
            start().saturating_add(Duration::from_days(30)),
        ),
        Credential::from_token(
            "viewer@example.com",
            Role::Viewer,
            VIEWER_TOKEN.to_string(),
            start(),
            // Two years, so the viewer can still read the route after a
            // test moves the clock past a mark's annual review date.
            start().saturating_add(Duration::from_days(730)),
        ),
    ]));
    let rate_limiter = Arc::new(RateLimiter::new(Duration::from_secs(60), 1000));
    Ok(Rig {
        api: Api::new(platform.clone(), authenticator, rate_limiter, clock.clone()),
        platform,
        clock,
    })
}

impl Rig {
    fn call(&self, method: Method, path: &str, token: &str) -> Response {
        let mut headers = BTreeMap::new();
        headers.insert("authorization".to_string(), format!("Bearer {token}"));
        self.api.handle(&Request {
            method,
            path: format!("/api/v1{path}"),
            query: BTreeMap::new(),
            headers,
            body: Vec::new(),
            peer: "127.0.0.1:1".to_string(),
        })
    }
}

fn body_of(response: Response) -> serde_json::Value {
    assert_eq!(response.status, 200, "unexpected status");
    let text = String::from_utf8(response.body).expect("a UTF-8 body");
    serde_json::from_str(&text).unwrap_or_else(|error| panic!("{error}: {text}"))
}

#[test]
fn the_holdings_route_is_a_viewer_read() {
    let route = ROUTES
        .iter()
        .find(|route| route.method == Method::Get && route.pattern == PATH)
        .expect("the holdings route is in the table");
    assert_eq!(route.required_role, Role::Viewer);
}

/// The route serves, for each held position, the three figures the kernel's
/// own `position_holding` states, and serves them to a viewer.
///
/// Mutation: in `portfolio_holdings` (qip-api `routes.rs`) drop the
/// `horizon_secs` field — the field assertion fails; return an empty list —
/// the premise assertion fails.
#[test]
fn a_held_position_is_served_with_its_confidence_horizon_and_expected_liquidity() -> Result<()> {
    let rig = rig()?;
    rig.platform
        .lock()
        .map_err(|_| Error::invalid("the platform lock is poisoned"))?
        .observe(tape("AAA"));
    let mut served = Vec::new();
    for _ in 0..8 {
        let ran = rig.call(Method::Post, "/cycle", ANALYST_TOKEN);
        assert_eq!(ran.status, 202, "the cycle did not run: {ran:?}");
        let body = body_of(rig.call(Method::Get, PATH, VIEWER_TOKEN));
        served = body["holdings"].as_array().cloned().unwrap_or_default();
        if !served.is_empty() {
            break;
        }
    }
    assert!(
        !served.is_empty(),
        "premise: the book holds a position after the cycles, so an empty list proves nothing"
    );
    let platform = rig
        .platform
        .lock()
        .map_err(|_| Error::invalid("the platform lock is poisoned"))?;
    for holding in &served {
        let object = holding["object"].as_str().expect("an object id");
        assert_eq!(holding["stated"], true, "{holding}");
        // Money-like confidence crosses the wire exact, as a string.
        let kernel = platform.position_holding(object, start())?;
        assert_eq!(
            holding["valuation_confidence"].as_str(),
            Some(kernel.valuation_confidence().to_string().as_str()),
            "{holding}"
        );
        assert_eq!(
            holding["hypothesis"].as_str(),
            Some(approved_hypothesis(&platform, object).as_str()),
            "the served hypothesis is not the approved thesis's: {holding}"
        );
        assert_eq!(
            holding["horizon_secs"].as_i64(),
            Some(kernel.horizon().as_nanos() / 1_000_000_000),
            "{holding}"
        );
        // The listed fixture's own figures, stated and not read back from
        // the kernel: a listed name the plane holds no mark on is sized at
        // full confidence and exits in `LiquidityProfile::listed`'s one day.
        assert!(
            platform.illiquid_mark(object).is_none(),
            "premise: the valuation plane holds no view on a listed name"
        );
        assert_eq!(holding["valuation_confidence"].as_str(), Some("1"));
        assert_eq!(
            holding["expected_exit_days"].as_f64(),
            Some(LISTED_CATALOGUE_EXIT_DAYS),
            "{holding}"
        );
        let approved = approved_horizon_secs(&platform, object);
        assert!(approved > 0, "premise: the approved thesis has a horizon");
        assert_eq!(
            holding["horizon_secs"].as_i64(),
            Some(approved),
            "{holding}"
        );
    }
    Ok(())
}

#[test]
fn the_holdings_route_refuses_a_caller_with_no_credential() -> Result<()> {
    let rig = rig()?;
    let response = rig.call(Method::Get, PATH, "not-a-token");
    assert_eq!(response.status, 401, "{response:?}");
    Ok(())
}

// --- more than one position, and the arms that refuse -----------------------

const FUND: &str = "obj-PRIV";
const DESK_BOUGHT: &str = "obj-BBB";

/// The catalogue's days to exit for the fund fixture whose lockup has run
/// out. Stated here and asserted against the served figure, so the test
/// compares the wire with the record and not with the kernel's own answer.
const FUND_CATALOGUE_EXIT_DAYS: f64 = 90.0;

/// `LiquidityProfile::listed` states one day to liquidate for a listed name.
const LISTED_CATALOGUE_EXIT_DAYS: f64 = 1.0;

/// A private fund the valuation plane marks from its reported residual, with
/// a stated lockup in days from its 2024 vintage and a stated catalogue exit
/// time. The kernel's own `position_record.rs` fixture, with the two terms
/// the tests below vary made arguments.
fn private_fund(lockup_days: f64, catalogue_exit_days: f64) -> Result<FinancialObject> {
    FinancialObject::builder(
        object("PRIV"),
        "PRIV",
        InstrumentType::PrivateEquityFund,
        qip_financial::costs::LiquidityProfile::illiquid(catalogue_exit_days, 250.0),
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
        lockup_years: lockup_days / 365.0,
        capital_call_notice_days: 10,
        call_schedule: None,
    }))
    .provenance(Provenance::synthetic("administrator", start()))
    .build(start())
}

fn listed(symbol: &str) -> Result<FinancialObject> {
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
}

/// A leverage cap and nothing else, so neither position below is also being
/// judged by a concentration control that could drop one of the two.
fn leverage_only() -> LimitSet {
    LimitSet::new("holdings-test").with(
        Limit::new("max-leverage", LimitKind::MaxLeverage { limit: 2.0 })
            .with_rationale("gross exposure is capped at 2x equity"),
    )
}

/// A book of two positions: the fund, sized by a cycle on its own tape, and
/// a listed name the desk bought directly, which no construction sized. The
/// premise every caller rests on is asserted here: both are held, the fund's
/// record is stated and the desk-bought name's is not.
///
/// The second position is desk-bought rather than cycle-sized because the
/// review approves one thesis a cycle over these tapes: with two tapes
/// observed, the same subject is approved every cycle and the other is never
/// sized. A desk order is the other way a position enters the book, and it
/// is the one that exercises the refusing arm.
fn rig_holding_a_sized_fund_and_a_desk_bought_name(fund: FinancialObject) -> Result<Rig> {
    let mut universe = Universe::new();
    universe.insert(listed("BBB")?)?;
    universe.insert(fund)?;
    let rig = rig_over(universe, leverage_only())?;
    rig.platform
        .lock()
        .map_err(|_| Error::invalid("the platform lock is poisoned"))?
        .observe(tape("PRIV"));
    for _ in 0..8 {
        let ran = rig.call(Method::Post, "/cycle", ANALYST_TOKEN);
        assert_eq!(ran.status, 202, "the cycle did not run: {ran:?}");
        if holdings(&rig).contains_key(FUND) {
            break;
        }
    }
    desk_buy(&rig, "BBB")?;
    let served = holdings(&rig);
    assert_eq!(
        served.keys().map(String::as_str).collect::<Vec<_>>(),
        vec![DESK_BOUGHT, FUND],
        "premise: exactly the two held positions are served, in object order"
    );
    assert_eq!(
        served[FUND]["stated"], true,
        "premise: the cycle-sized fund's record is stated: {}",
        served[FUND]
    );
    Ok(rig)
}

/// Buy ten units of `symbol` through the desk control path, so the book
/// holds a position no construction sized; the premise is asserted.
fn desk_buy(rig: &Rig, symbol: &str) -> Result<()> {
    let mut platform = rig
        .platform
        .lock()
        .map_err(|_| Error::invalid("the platform lock is poisoned"))?;
    let order = platform.order_for(
        object(symbol),
        qip_execution_engine::order::Side::Buy,
        dec!("10"),
        dec!("100"),
        "prop-desk-buy",
        vec!["hyp-desk-buy".to_string()],
        start(),
    )?;
    platform.submit_order(order, start())?;
    assert!(
        platform
            .positions_at_cost()
            .get(object(symbol).as_str())
            .is_some_and(|(quantity, _)| !quantity.is_zero()),
        "premise: obj-{symbol} is held"
    );
    Ok(())
}

/// The served list keyed by object, refusing a list that names one object
/// twice: a map built from a duplicated list would hide the duplicate.
fn holdings(rig: &Rig) -> BTreeMap<String, serde_json::Value> {
    let body = body_of(rig.call(Method::Get, PATH, VIEWER_TOKEN));
    let list = body["holdings"]
        .as_array()
        .cloned()
        .expect("the body carries a holdings list");
    let mut keyed = BTreeMap::new();
    for holding in list {
        let object = holding["object"]
            .as_str()
            .expect("each holding names its object")
            .to_string();
        assert!(
            keyed.insert(object.clone(), holding).is_none(),
            "{object} is served twice"
        );
    }
    keyed
}

/// The horizon the approved thesis on `object` was dated over, read from the
/// platform's own prediction and not from the holding record under test.
fn approved_horizon_secs(platform: &Platform, object: &str) -> i64 {
    let claim = platform
        .predictions()
        .iter()
        .find_map(|prediction| {
            prediction
                .claim
                .as_ref()
                .filter(|claim| claim.subject == object)
                .cloned()
        })
        .unwrap_or_else(|| panic!("premise: an approved thesis on {object} recorded a prediction"));
    claim.resolves_at.since(claim.formed_at).as_nanos() / 1_000_000_000
}

/// The hypothesis the latest approved thesis on `object` was recorded under,
/// read from the platform's own prediction and not from the holding record
/// under test. The latest, because each cycle that sizes the position again
/// records a new thesis and the holding carries the one it was last sized on.
fn approved_hypothesis(platform: &Platform, object: &str) -> String {
    platform
        .predictions()
        .iter()
        .rev()
        .find(|prediction| {
            prediction
                .claim
                .as_ref()
                .is_some_and(|claim| claim.subject == object)
        })
        .map(|prediction| prediction.hypothesis.clone())
        .unwrap_or_else(|| panic!("premise: an approved thesis on {object} recorded a prediction"))
}

/// A book of two positions serves two records, each its own: the sized
/// fund's confidence is its decayed mark and below one, its horizon is its
/// approved thesis's and its expected exit is its catalogue's ninety days;
/// the desk-bought name beside it is served as refused, naming the horizon
/// nobody approved, with none of the three figures.
///
/// The failure prevented: the one-position test compared the wire only with
/// the kernel's answer and accepted any number for the exit time, so a route
/// serving the first position only, a constant exit time, a constant
/// confidence, or a refused record dressed as a stated one, passed it.
///
/// Mutations, each in `portfolio_holdings` (qip-api `routes.rs`): serve
/// `json::number(1.0)` for `expected_exit_days` — the fund's ninety days
/// fail; serve `json::string("1")` for `valuation_confidence` — the fund's
/// confidence fails; `.take(1)` on the holdings — the two-position premise
/// fails; render the `Err` arm with `"stated":true` — the desk-bought
/// name's refusal fails. And in `Platform::position_holding` (qip-kernel
/// `platform.rs`) replace the horizon refusal with a default of one day —
/// the desk-bought name is served stated and the same assertion fails; hand
/// `PositionHolding::new` some other hypothesis — the served hypothesis is
/// not the approved prediction's; and in `Platform::sizing_confidence` halve
/// the mark's confidence — the served figure is 0.2 against the mark's 0.4.
#[test]
fn a_book_of_two_positions_serves_the_sized_fund_its_own_three_figures_and_the_desk_bought_name_its_refusal()
-> Result<()> {
    // A lockup of one year from the 2024 vintage ran out before `start()`.
    let rig = rig_holding_a_sized_fund_and_a_desk_bought_name(private_fund(
        365.0,
        FUND_CATALOGUE_EXIT_DAYS,
    )?)?;
    let served = holdings(&rig);
    let platform = rig
        .platform
        .lock()
        .map_err(|_| Error::invalid("the platform lock is poisoned"))?;
    assert_eq!(
        platform.positions_at_cost().len(),
        2,
        "premise: the book holds two positions"
    );

    let fund = &served[FUND];
    let text = fund["valuation_confidence"]
        .as_str()
        .unwrap_or_else(|| panic!("the fund serves no confidence: {fund}"));
    let confidence = Decimal::parse(text)
        .unwrap_or_else(|| panic!("the fund's confidence {text} is not a decimal"));
    // Premise: the fund's mark is a reported residual in date, so its
    // confidence is a real fraction and not the trivial one of a listed name.
    let mark = platform
        .illiquid_mark(FUND)
        .expect("premise: the valuation plane marked the fund");
    assert!(
        !mark.is_stale(start()),
        "premise: the fund's mark is in date"
    );
    assert!(
        confidence > Decimal::ZERO && confidence < Decimal::ONE,
        "the fund's served confidence is not a fraction below one: {confidence}"
    );
    // The figure, stated from the fixture's own mark and not read back from
    // the function that serves it: the last-round mark struck on the
    // administrator's report dated `start()`, undecayed at `start()`, with no
    // counterfactual record to narrow it further. A served confidence that
    // was half or twice the mark's would pass a comparison with
    // `sizing_confidence`, which is the code under test.
    assert_eq!(
        mark.as_of(),
        start(),
        "premise: the mark is struck at the start"
    );
    let from_the_mark = Decimal::from_f64(mark.confidence_at(start())?)
        .expect("the mark's confidence is a decimal");
    assert_eq!(from_the_mark, dec!("0.4"), "premise: the fixture's mark");
    assert_eq!(
        confidence, from_the_mark,
        "the fund's served confidence is not its mark's confidence at the instant read"
    );
    let exit_days = fund["expected_exit_days"]
        .as_f64()
        .unwrap_or_else(|| panic!("the fund serves no exit days: {fund}"));
    assert!(
        (exit_days - FUND_CATALOGUE_EXIT_DAYS).abs() < 1e-9,
        "the fund is served {exit_days} day(s) to exit, not its catalogue's          {FUND_CATALOGUE_EXIT_DAYS}"
    );
    let approved = approved_horizon_secs(&platform, FUND);
    assert!(approved > 0, "premise: the approved thesis has a horizon");
    assert_eq!(
        fund["horizon_secs"].as_i64(),
        Some(approved),
        "the fund's served horizon is not its approved thesis's: {fund}"
    );
    // The hypothesis, from the approved prediction: a record carrying some
    // other thesis's name would agree with the kernel's own answer.
    let approved_as = approved_hypothesis(&platform, FUND);
    assert!(approved_as.contains(FUND), "premise: {approved_as}");
    assert_eq!(
        fund["hypothesis"].as_str(),
        Some(approved_as.as_str()),
        "the fund's served hypothesis is not the approved thesis's: {fund}"
    );

    // The desk-bought name: held, and refused for the horizon nobody approved.
    let bought = &served[DESK_BOUGHT];
    assert_eq!(
        bought["stated"], false,
        "a position no construction sized was stated: {bought}"
    );
    let refused = bought["refused"]
        .as_str()
        .expect("a refusal carries its reason");
    assert!(
        refused.contains("no hypothesis horizon on record"),
        "the refusal does not name the missing horizon: {refused}"
    );
    for figure in ["valuation_confidence", "horizon_secs", "expected_exit_days"] {
        assert!(
            bought.get(figure).is_none(),
            "a refused holding still carries {figure}: {bought}"
        );
    }
    Ok(())
}

/// A held fund whose mark passes its review date stops being stated: the
/// route serves `stated: false` with the review date named and no confidence
/// figure, and the holding stays in the list.
///
/// The failure prevented: an expired mark reported at some decayed
/// confidence reads as a figure somebody may size against. The refusal is
/// `Platform::sizing_confidence`'s own, the one construction reads.
///
/// Mutations: delete the `mark.is_stale(now)` refusal in
/// `Platform::sizing_confidence` (qip-kernel `platform.rs`) — the fund is
/// served stated and the first assertion after the clock moves fails; in
/// `portfolio_holdings` render the `Err` arm with `"stated":true` — the same
/// assertion fails.
#[test]
fn a_held_fund_whose_mark_passes_its_review_date_is_served_as_refused_with_the_date_named()
-> Result<()> {
    let rig = rig_holding_a_sized_fund_and_a_desk_bought_name(private_fund(
        365.0,
        FUND_CATALOGUE_EXIT_DAYS,
    )?)?;
    let next_review = {
        let platform = rig
            .platform
            .lock()
            .map_err(|_| Error::invalid("the platform lock is poisoned"))?;
        platform
            .illiquid_mark(FUND)
            .expect("premise: the valuation plane marked the fund")
            .next_review()
    };
    assert!(
        next_review > start(),
        "premise: the mark is in date at the start"
    );

    // The boundary, both sides. At the review instant itself the mark is
    // still in date and the record is stated; one nanosecond past it the
    // record is refused. A refusal that began a day late, or a day early,
    // would pass a test that only looked a day past the date.
    rig.clock.set(next_review);
    let at_the_date = holdings(&rig);
    assert_eq!(
        at_the_date[FUND]["stated"], true,
        "a mark read at its review instant is still in date: {}",
        at_the_date[FUND]
    );
    rig.clock
        .set(Timestamp::from_nanos(next_review.as_nanos() + 1));
    let just_past = holdings(&rig);
    assert_eq!(
        just_past[FUND]["stated"], false,
        "a mark one nanosecond past its review date was stated: {}",
        just_past[FUND]
    );

    rig.clock
        .set(next_review.saturating_add(Duration::from_days(1)));

    let served = holdings(&rig);
    let fund = &served[FUND];
    assert_eq!(fund["stated"], false, "a stale mark was stated: {fund}");
    let refused = fund["refused"]
        .as_str()
        .expect("a refusal carries its reason");
    assert!(
        refused.contains(&format!(
            "was due for review at {}",
            next_review.to_rfc3339()
        )),
        "the refusal does not name the review date: {refused}"
    );
    assert!(
        fund.get("valuation_confidence").is_none(),
        "a refused holding still carries a confidence figure: {fund}"
    );
    // The refusal is the fund's own: the desk-bought name beside it is still
    // refused for its horizon, not for a review date it never had.
    let other = served[DESK_BOUGHT]["refused"]
        .as_str()
        .expect("the desk-bought name is refused");
    assert!(
        other.contains("no hypothesis horizon on record") && !other.contains("due for review"),
        "{other}"
    );
    assert_eq!(
        served.len(),
        2,
        "a refused holding was dropped from the list"
    );
    Ok(())
}

/// A fund still inside its lockup is served the lockup's dated return of
/// capital as its expected exit, not the catalogue's shorter estimate.
///
/// The lockup ends inside the thesis's horizon, so the construction admits
/// the exit plan (ADR 0183), and beyond the catalogue's five days, so the
/// two figures differ and the test can tell which was served.
///
/// The failure prevented: a holding stated at the catalogue's guess while its
/// own contract returns no capital until later counts as exitable sooner than
/// it is.
///
/// Mutation: make `exit_days_with_forecast` (qip-kernel `platform.rs`)
/// return `stated_days` always — the served figure is five and the last
/// assertion fails.
#[test]
fn a_held_fund_inside_its_lockup_is_served_the_lockups_return_date_as_its_expected_exit()
-> Result<()> {
    const CATALOGUE_DAYS: f64 = 5.0;
    // 2024-01-01T00:00:00Z, the instant a 2024 vintage's lockup runs from.
    let vintage = Timestamp::from_secs(1_704_067_200);
    // 657 whole days from the vintage ends on 2025-10-19, some nine and a
    // half days after `start()`. The half day keeps the product clear of the
    // cast to whole days in `PrivateAssetDetails::lockup`.
    let lockup_end = vintage.saturating_add(Duration::from_days(657));
    let lockup_days_ahead = lockup_end.since(start()).as_days_f64();
    assert!(
        lockup_days_ahead > CATALOGUE_DAYS && lockup_days_ahead < 10.0,
        "premise: the lockup ends after the catalogue's estimate and soon: {lockup_days_ahead}"
    );
    let rig =
        rig_holding_a_sized_fund_and_a_desk_bought_name(private_fund(657.5, CATALOGUE_DAYS)?)?;
    let served = holdings(&rig);
    let fund = &served[FUND];
    let horizon_days = fund["horizon_secs"].as_i64().expect("a horizon") as f64 / 86_400.0;
    assert!(
        horizon_days >= lockup_days_ahead,
        "premise: the thesis's horizon of {horizon_days} day(s) reaches the lockup's end"
    );
    let exit_days = fund["expected_exit_days"].as_f64().expect("exit days");
    assert!(
        (exit_days - lockup_days_ahead).abs() < 1e-6,
        "the fund is served {exit_days} day(s) to exit; its lockup returns capital in \
         {lockup_days_ahead} and its catalogue says {CATALOGUE_DAYS}"
    );
    Ok(())
}
