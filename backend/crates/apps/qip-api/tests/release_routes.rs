//! `GET /release/:plane` — one plane's release standing, served to the Kargo
//! promotion out of a stage (ADR 0504, R12-OBS-9156).
//!
//! The requirement's bar is "a spent budget refuses a release for that plane
//! only". Each half is asserted against a platform driven into the state, not
//! against a fixture that asserts it: the netting-ratio objective (plane
//! `edge`) is spent by ingesting the same twenty thin cell reports the
//! kernel's own `self_observation` test uses, through
//! `Platform::ingest_cell_report`, which is the seam production reaches.
//!
//! The premise of every test is asserted first. A route that answered 200 to
//! everything would pass "a healthy plane proceeds" whether or not it read
//! anything, so each test that expects a 200 also drives or checks a state in
//! which the same route answers something else.

#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_api::auth::{Authenticator, Credential, RateLimiter, Role};
use qip_api::http::{Handler, Method, Request, Response};
use qip_api::routes::{Api, ROUTES};
use qip_contracts::message::BookSide;
use qip_contracts::signal::StrategyId;
use qip_contracts::venue::VenueId;
use qip_core::error::{Error, Result};
use qip_core::time::{Duration, Timestamp};
use qip_core::{Context, ManualClock, ObjectId, dec};
use qip_financial::universe::Universe;
use qip_kernel::central::{BreakOrigin, CellReport, ReconciliationBreak};
use qip_kernel::config::PlatformConfig;
use qip_kernel::platform::Platform;
use qip_mesh::delta::DeltaOrder;
use qip_observability::Telemetry;
use qip_risk::limits::LimitSet;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

const MONITOR_TOKEN: &str = "monitor-token";
const CELL: &str = "cell-lon-1";

fn start() -> Timestamp {
    Timestamp::from_secs(1_760_000_000)
}

struct Rig {
    api: Api,
    platform: Arc<Mutex<Platform>>,
}

fn rig() -> Result<Rig> {
    let config = PlatformConfig::default();
    let clock = Arc::new(ManualClock::new(start()));
    let context = Context::new(clock.clone(), config.seed);
    let platform = Platform::new(
        config,
        context,
        Telemetry::silent(),
        Universe::new(),
        LimitSet::new("release-route-test"),
    )?;
    let platform = Arc::new(Mutex::new(platform));
    let authenticator = Arc::new(Authenticator::new(vec![Credential::from_token(
        "promotion@example.com",
        Role::Monitor,
        MONITOR_TOKEN.to_string(),
        start(),
        start().saturating_add(Duration::from_days(30)),
    )]));
    let rate_limiter = Arc::new(RateLimiter::new(Duration::from_secs(60), 1000));
    Ok(Rig {
        api: Api::new(platform.clone(), authenticator, rate_limiter, clock),
        platform,
    })
}

impl Rig {
    fn get(&self, path: &str) -> Response {
        let mut headers = BTreeMap::new();
        headers.insert(
            "authorization".to_string(),
            format!("Bearer {MONITOR_TOKEN}"),
        );
        self.api.handle(&Request {
            method: Method::Get,
            path: format!("/api/v1{path}"),
            query: BTreeMap::new(),
            headers,
            body: Vec::new(),
            peer: "127.0.0.1:1".to_string(),
        })
    }

    /// Spend the `edge` plane's netting-ratio budget: twenty observations,
    /// every one a miss, is past `SloStatus::is_page_worthy`'s bar.
    fn spend_the_edge_budget(&self) -> Result<()> {
        let mut platform = self
            .platform
            .lock()
            .map_err(|_| Error::invalid("the platform lock is poisoned"))?;
        for _ in 0..20 {
            platform.ingest_cell_report(thin_report(), start())?;
        }
        Ok(())
    }

    /// Spend the `kernel` plane's reconciliation budget: twenty reports, each
    /// carrying an unexplained break, from twenty cells, since a break halts
    /// the cell that reported it. `kernel` is the plane the `paper` stage
    /// asks about for `qip-images`, so this is the budget whose spending
    /// refuses a real promotion.
    fn spend_the_kernel_budget(&self) -> Result<()> {
        let mut platform = self
            .platform
            .lock()
            .map_err(|_| Error::invalid("the platform lock is poisoned"))?;
        for cell in 0..20 {
            let report = CellReport::new(format!("cell-break-{cell}"), start()).with_break(
                ReconciliationBreak {
                    instrument: "AAA".to_string(),
                    cell_quantity: dec!("10"),
                    external_quantity: dec!("4"),
                    detail: "six lots the venue has no record of".to_string(),
                    origin: BreakOrigin::Book,
                },
            );
            platform.ingest_cell_report(report, start())?;
        }
        Ok(())
    }
}

/// Gross 120 over a net of 100: 1.2, under §49.1's 1.5 netting floor.
fn thin_report() -> CellReport {
    let contributors = ["100", "20", "-20"]
        .iter()
        .enumerate()
        .map(|(index, size)| qip_contracts::intent::Contributor {
            strategy: StrategyId::new(format!("contributor-{index}")),
            signed_size: qip_core::Decimal::parse(size).unwrap_or(qip_core::Decimal::ZERO),
            inputs: Vec::new(),
        })
        .collect();
    CellReport::new(CELL, start()).with_orders(vec![DeltaOrder {
        order_id: "ord-thin".to_string(),
        strategy: StrategyId::new("objectives-strategy"),
        object_id: ObjectId::from_string("AAA"),
        venue: VenueId::new("XNYS"),
        side: BookSide::Bid,
        quantity: dec!("100"),
        price: dec!("100"),
        simulated: true,
        contributors,
    }])
}

fn body_of(response: &Response) -> serde_json::Value {
    let text = String::from_utf8(response.body.clone()).expect("a UTF-8 body");
    serde_json::from_str(&text).unwrap_or_else(|error| panic!("{error}: {text}"))
}

#[test]
fn the_release_route_is_declared_read_only_in_the_table() {
    let route = ROUTES
        .iter()
        .find(|route| route.pattern == "/release/:plane")
        .expect("ROUTES declares the release-standing route");
    assert_eq!(
        route.method,
        Method::Get,
        "a standing is read, never written"
    );
    assert_eq!(route.required_role, Role::Monitor);
}

/// R12-OBS-1172: the console's table of the API surface mirrors the release
/// route, at the same path and the same least role, and the published
/// document carries it. The route was served and asked by Kargo while
/// `frontend/portal/src/lib/api/endpoints.ts` omitted it, so the one read
/// deployment verification rests on was missing from every description of
/// the API but the router's own.
///
/// Mutations: delete the `release` row from `endpoints.ts`; change its role
/// to `viewer`.
#[test]
fn the_release_route_is_mirrored_in_the_console_table_and_the_openapi_document() {
    let route = ROUTES
        .iter()
        .find(|route| route.pattern == "/release/:plane")
        .expect("premise: ROUTES declares the release-standing route");
    assert_eq!(route.required_role, Role::Monitor, "premise");

    let table = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../../frontend/portal/src/lib/api/endpoints.ts"),
    )
    .expect("the console's endpoint table is in the tree");
    let squeezed: String = table.split_whitespace().collect();
    // The whole row, delimited, so a neighbour's path or role cannot satisfy
    // it: the path is the route's with `:plane` written `{plane}`, as every
    // parameterised row of that table writes it.
    let row = r#"release:{method:"GET",path:"/release/{plane}",role:"monitor","#;
    assert_eq!(
        squeezed.matches(row).count(),
        1,
        "endpoints.ts does not mirror GET /release/:plane at role monitor exactly once"
    );

    let document: serde_json::Value =
        serde_json::from_str(&qip_api::openapi::document()).expect("the document is JSON");
    assert!(
        document["paths"]["/api/v1/release/{plane}"]["get"].is_object(),
        "the OpenAPI document does not describe GET /release/{{plane}}"
    );
}

/// The requirement's bar, both halves, on one platform.
#[test]
fn a_spent_budget_refuses_its_own_planes_release_and_no_other_planes() -> Result<()> {
    let rig = rig()?;

    let before = rig.get("/release/edge");
    assert_eq!(
        before.status, 200,
        "premise: a platform that measured nothing refuses nothing"
    );
    assert_eq!(body_of(&before)["decision"], "proceed");
    assert_eq!(
        body_of(&before)["observed_objectives"],
        0,
        "premise: and says it rests on no observation"
    );

    rig.spend_the_edge_budget()?;

    let edge = rig.get("/release/edge");
    assert_eq!(
        edge.status, 409,
        "a spent budget refuses its plane's release"
    );
    let body = body_of(&edge);
    assert_eq!(body["decision"], "refused");
    assert_eq!(body["plane"], "edge");
    let reason = body["reason"].as_str().expect("a refusal carries a reason");
    assert!(
        reason.contains("netting-ratio"),
        "the refusal names the objective whose budget is gone: {reason}"
    );
    assert!(
        body["observed_objectives"].as_u64().unwrap_or(0) >= 1,
        "the refusal rests on an observation: {body}"
    );

    // "That plane only": every other declared plane still proceeds.
    for plane in ["kernel", "edge-node", "strategy", "portfolio"] {
        let other = rig.get(&format!("/release/{plane}"));
        assert_eq!(
            other.status,
            200,
            "`{plane}` is not refused by `edge`'s budget: {:?}",
            body_of(&other)
        );
        assert_eq!(body_of(&other)["decision"], "proceed");
    }
    Ok(())
}

/// An undeclared plane is refused, not waved through. `release_gate` alone
/// answers `Proceed` for a name it has no objective on, so a promotion step
/// with a typo in its plane would read a green light for ever.
#[test]
fn a_plane_no_objective_is_declared_on_is_refused_and_not_waved_through() -> Result<()> {
    let rig = rig()?;
    rig.spend_the_edge_budget()?;
    assert_eq!(
        rig.get("/release/edge").status,
        409,
        "premise: the real plane is refused"
    );
    let typo = rig.get("/release/edges");
    assert_eq!(typo.status, 404, "an undeclared plane has no standing");
    let error = body_of(&typo)["error"]
        .as_str()
        .expect("the refusal says why")
        .to_string();
    assert!(
        error.contains("`edges`") && error.contains("edge-node"),
        "the refusal names the plane asked for and the planes that exist: {error}"
    );
    Ok(())
}

/// The route requires a credential: a promotion step that could read a
/// standing anonymously could also be fed one by anybody who can answer on
/// its address.
#[test]
fn the_release_route_refuses_an_unauthenticated_caller() -> Result<()> {
    let rig = rig()?;
    assert_eq!(
        rig.get("/release/edge").status,
        200,
        "premise: the authenticated caller is served"
    );
    let anonymous = rig.api.handle(&Request {
        method: Method::Get,
        path: "/api/v1/release/edge".to_string(),
        query: BTreeMap::new(),
        headers: BTreeMap::new(),
        body: Vec::new(),
        peer: "127.0.0.1:1".to_string(),
    });
    assert_eq!(anonymous.status, 401);
    Ok(())
}

/// The plane Kargo gates: a spent reconciliation budget refuses `kernel`'s
/// promotion, and leaves `edge` — whose budget is untouched — proceeding.
///
/// Mutations (R12-OBS-9156), each restored byte for byte: pinning
/// `release_standing`'s decision to the `kernel` plane regardless of the
/// request fails here at the `edge` 200 assertion; dropping the plane filter in
/// `qip_observability::aiops::release_gate` fails here the same way; and
/// loosening its `>= 1.0` to `> 1.0` fails here, so a budget spent exactly to
/// its limit is refused, not waved through.
#[test]
fn a_spent_kernel_budget_refuses_the_kernel_release_and_leaves_edge_proceeding() -> Result<()> {
    let rig = rig()?;
    assert_eq!(
        rig.get("/release/kernel").status,
        200,
        "premise: nothing is spent yet"
    );
    rig.spend_the_kernel_budget()?;
    let kernel = rig.get("/release/kernel");
    assert_eq!(kernel.status, 409, "{:?}", body_of(&kernel));
    let reason = body_of(&kernel)["reason"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    assert!(
        reason.contains("reconciliation-breaks-zero-unexplained"),
        "the refusal names the spent objective: {reason}"
    );
    for plane in ["edge", "edge-node", "strategy", "portfolio"] {
        assert_eq!(
            rig.get(&format!("/release/{plane}")).status,
            200,
            "`{plane}` is not refused by `kernel`'s budget"
        );
    }
    Ok(())
}

/// How the release-standing token is checked (R12-OBS-9156): by qip-api's own
/// bearer authentication, before the route runs, and not by anything the
/// deployment adds in front of it. The Kargo step sends
/// `Authorization: Bearer <qip-release-standing token>`; this proves what
/// the route answers to a request that carries none, a wrong one, or a scheme
/// the authenticator does not take.
///
/// The failure this prevents: a standing route that answered a spent budget's
/// 409 to anybody on the network would disclose which plane's budget is spent
/// and, worse, a check that answered 200 without reading the token would let
/// a promotion pass on a caller nobody had authenticated. Every refusal below
/// is asserted against a platform whose `kernel` budget is spent, so a route
/// that skipped authentication would answer 409 here and fail on status, and
/// the premise (the authenticated caller sees that 409) is asserted first.
///
/// Mutations (R12-OBS-9156), each restored byte for byte, are recorded in
/// docs/blueprint/lanes/wave1204-B133-release.json.
#[test]
fn release_route_refuses_a_missing_token() -> Result<()> {
    let rig = rig()?;
    rig.spend_the_kernel_budget()?;
    let premise = rig.get("/release/kernel");
    assert_eq!(
        premise.status, 409,
        "premise: the authenticated caller is told the kernel budget is spent"
    );

    let ask = |authorization: Option<&str>| {
        let mut headers = BTreeMap::new();
        if let Some(value) = authorization {
            headers.insert("authorization".to_string(), value.to_string());
        }
        rig.api.handle(&Request {
            method: Method::Get,
            path: "/api/v1/release/kernel".to_string(),
            query: BTreeMap::new(),
            headers,
            body: Vec::new(),
            peer: "127.0.0.1:1".to_string(),
        })
    };
    let wrong = format!("Bearer {MONITOR_TOKEN}-but-not-quite");
    let basic = format!("Basic {MONITOR_TOKEN}");
    let empty = "Bearer ";
    for (label, response) in [
        ("no Authorization header", ask(None)),
        ("a token that is not the credential", ask(Some(&wrong))),
        ("the token under the wrong scheme", ask(Some(&basic))),
        ("an empty bearer", ask(Some(empty))),
    ] {
        assert_eq!(
            response.status, 401,
            "{label} must be refused, not answered with the standing"
        );
        let body = String::from_utf8(response.body.clone()).expect("a UTF-8 body");
        assert!(
            !body.contains("reconciliation-breaks-zero-unexplained"),
            "{label}: a refused caller is not told which objective is spent: {body}"
        );
    }
    Ok(())
}
