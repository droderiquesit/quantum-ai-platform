//! The versioned REST API.
//!
//! Every path is under `/api/v1`. Versioning the whole surface rather than
//! individual resources means a breaking change is one decision rather than a
//! negotiation per endpoint, and a client can pin to a version it understands.
//!
//! Authorisation is per route and stated in the table, not scattered through
//! the handlers. That makes it possible to read what the API permits without
//! reading what it does — which is the question a security review asks.

use crate::auth::{Authenticator, Principal, RateLimiter, Role};
use crate::cells::{CellRegistry, describe_age};
use crate::http::{Handler, Method, Request, Response, StreamDecision};
use crate::json;
use crate::stream::{
    EventSource, EventStream, HealthPulse, LAST_EVENT_ID, LoggedEvents, PlatformHealth, StreamKind,
    StreamLimits,
};
use qip_core::time::Timestamp;
use qip_kernel::Platform;
use qip_storage::ChainArchive;
use std::sync::{Arc, Mutex};

/// The prefix every route in the table sits under.
///
/// A constant rather than a literal in three places: the router, the discovery
/// endpoint and the generated OpenAPI document all have to agree about where
/// the API lives, and two of them agreeing is not enough.
pub const VERSION_PREFIX: &str = "/api/v1";

/// Where the unauthenticated route listing is served.
pub const DISCOVERY_PATH: &str = VERSION_PREFIX;

/// Where the generated OpenAPI document is served.
pub const OPENAPI_PATH: &str = "/api/v1/openapi.json";

/// The pattern a venue reinstatement is signed at, without [`VERSION_PREFIX`].
///
/// Three places name this path and only one of them can read a constant, which
/// is worth stating plainly because the arrangement it replaces claimed the
/// opposite. `venue_views.rs` used to declare
/// `REINSTATEMENT_PATTERN = "/api/v1/venues/:venue/reinstatements"` under a
/// comment saying it was "one constant read by the view **and by the route
/// table**, because a path served to an operator and a path the router matches
/// that disagreed would send the person holding the second signature to a 404
/// in the middle of recovering a venue". The route table read no such thing: it
/// carried its own literal, the handler arm a third, `tests/venues.rs` a
/// fourth, and the `/api/v1` half was typed out rather than taken from
/// [`VERSION_PREFIX`]. Every one of them would have survived a rename in
/// agreement about a stale value, producing exactly the 404 the comment named.
///
/// **[`ROUTES`] and the handler arm below deliberately keep their literals**,
/// and this is the honest half of the fix rather than an oversight.
/// `qip-acceptance` reads `routes.rs` as *text*: `api_boundary.rs` parses the
/// table's `pattern:` lines into the set of mutating routes it reviews, and
/// `security.rs` locates each handler arm by building `(Method::Post,
/// "<pattern>") => {` and searching for it. A named constant in either place
/// makes those suites blind — the first reports a route called
/// `REINSTATEMENT_PATTERN`, the second reports the arm as renamed away — and a
/// security walk that cannot see a route is worse than a duplicated literal.
///
/// So what holds the four copies together is not a constant, it is
/// `qip-api/tests/venues.rs::a_reinstatement_path_served_to_an_operator_is_a_
/// path_the_router_matches`, which takes the string the view actually serves,
/// checks [`ROUTES`] declares it, and drives it through the router. A test that
/// compares a copy to a copy would pass a rename; that one would not.
///
/// What this constant does fix is the half that was never load-bearing for the
/// suites: the view no longer hand-writes `/api/v1`.
pub const REINSTATEMENT_PATTERN: &str = "/venues/:venue/reinstatements";

/// The one route that answers in Prometheus text exposition rather than JSON.
///
/// Named once so the handler and the generated OpenAPI document cannot come to
/// different conclusions about the media type. A document that promises JSON
/// where the server sends `# HELP` produces a client that reports the endpoint
/// broken, and the endpoint is the one an operator reaches for when they
/// already believe something is broken.
pub const SCRAPE_PATH: &str = "/metrics";

/// One route's declaration.
#[derive(Clone, Copy, Debug)]
pub struct Route {
    pub method: Method,
    /// Path pattern under `/api/v1`, with `:name` for a parameter.
    pub pattern: &'static str,
    /// The least authority that may call it.
    pub required_role: Role,
    /// What it does, for the discovery endpoint and for a review.
    pub summary: &'static str,
    /// The status a successful call returns.
    ///
    /// In the table rather than in the OpenAPI generator, because the
    /// generator reads this table and nothing else. A second list of status
    /// codes kept beside it is a list that will disagree with the handlers
    /// one release from now, and a document that says `200` where the handler
    /// answers `202` is worse than one that says nothing.
    pub success: u16,
}

/// Every route the API exposes.
///
/// Written out so the whole surface, and what each part requires, can be read
/// in one place. Anything not in this table is a 404.
pub const ROUTES: &[Route] = &[
    Route {
        method: Method::Get,
        pattern: "/health",
        required_role: Role::Monitor,
        summary: "liveness, and whether the platform is halted",
        success: 200,
    },
    Route {
        method: Method::Get,
        pattern: "/system/status",
        required_role: Role::Viewer,
        summary: "autonomy level, kill switch, cycle count",
        success: 200,
    },
    Route {
        method: Method::Get,
        pattern: "/system/metrics",
        required_role: Role::Monitor,
        summary: "counters and gauges",
        success: 200,
    },
    Route {
        method: Method::Get,
        pattern: "/system/governance",
        required_role: Role::Viewer,
        summary: "the agent roster and its governance findings",
        success: 200,
    },
    Route {
        method: Method::Get,
        pattern: "/mesh",
        required_role: Role::Viewer,
        summary: "the mesh backbone: cells served, deltas absorbed, envelopes dispatched, inbox depth",
        success: 200,
    },
    Route {
        method: Method::Get,
        pattern: "/portfolio",
        required_role: Role::Viewer,
        summary: "positions, exposures and equity",
        success: 200,
    },
    Route {
        method: Method::Get,
        pattern: "/portfolio/holdings",
        required_role: Role::Viewer,
        summary: "each held position's valuation confidence, investment horizon and expected \
                  liquidity, or why the platform cannot state them",
        success: 200,
    },
    Route {
        method: Method::Get,
        pattern: "/opportunities",
        required_role: Role::Viewer,
        summary: "the current opportunity queue",
        success: 200,
    },
    Route {
        method: Method::Get,
        pattern: "/proposals",
        required_role: Role::Viewer,
        summary: "each proposal's decision record: the status and who decided it, the \
                  weights and reference price each leg was sized between, the hypotheses \
                  it expresses, what the construction compromised on and which controls \
                  passed",
        success: 200,
    },
    Route {
        method: Method::Get,
        pattern: "/orders",
        required_role: Role::Viewer,
        summary: "orders, fills, refusals and any venue/book disagreement",
        success: 200,
    },
    Route {
        method: Method::Get,
        pattern: "/agents",
        required_role: Role::Viewer,
        summary: "the agent roster and each agent's manifest",
        success: 200,
    },
    Route {
        method: Method::Post,
        pattern: "/cycle",
        required_role: Role::Analyst,
        summary: "run one cycle of the intelligence loop",
        success: 202,
    },
    Route {
        method: Method::Post,
        pattern: "/kill-switch",
        required_role: Role::Operator,
        summary: "halt the platform",
        success: 200,
    },
    Route {
        method: Method::Delete,
        pattern: "/kill-switch",
        required_role: Role::Operator,
        summary: "clear a halt",
        success: 200,
    },
    Route {
        method: Method::Get,
        pattern: "/autonomy",
        required_role: Role::Viewer,
        summary: "the current autonomy level and ceiling",
        success: 200,
    },
    // --- the console's read surface -----------------------------------------
    //
    // One route per panel group the operator console renders, so anything the
    // console shows can also be read as JSON by something that is not a
    // browser. Several of them have nothing behind them in this deployment and
    // say so in the response rather than returning a fabricated shape; which
    // ones, and why, is written down once in `crate::missing`.
    Route {
        method: Method::Get,
        pattern: "/system",
        required_role: Role::Viewer,
        summary: "autonomy, halt state, cycle count and the integrity of the event log",
        success: 200,
    },
    Route {
        method: Method::Get,
        pattern: SCRAPE_PATH,
        required_role: Role::Monitor,
        summary: "what the platform recorded, in Prometheus text exposition, for a scrape that \
                  holds no portfolio authority",
        success: 200,
    },
    Route {
        method: Method::Get,
        pattern: "/regions",
        required_role: Role::Viewer,
        summary: "every edge cell that has reported, its book and how old the report is",
        success: 200,
    },
    Route {
        method: Method::Get,
        pattern: "/markets",
        required_role: Role::Viewer,
        summary: "market state, where the desk's capability gate permits reading it",
        success: 200,
    },
    Route {
        method: Method::Get,
        pattern: "/assets",
        required_role: Role::Viewer,
        summary: "the reference universe, where the desk's capability gate permits reading it",
        success: 200,
    },
    Route {
        method: Method::Get,
        pattern: "/arbitrage",
        required_role: Role::Viewer,
        summary: "active three-arm and N-leg paths, their capital and their hedge state",
        success: 200,
    },
    Route {
        method: Method::Get,
        pattern: "/strategies",
        required_role: Role::Viewer,
        summary: "registered strategies, their stage on the ladder and whether they hold capital",
        success: 200,
    },
    Route {
        method: Method::Get,
        pattern: "/models",
        required_role: Role::Viewer,
        summary: "models in use, their cost, and what the agents actually spent",
        success: 200,
    },
    Route {
        method: Method::Get,
        pattern: "/capital",
        required_role: Role::Viewer,
        summary: "allocation bounds, issued envelopes and outstanding recalls",
        success: 200,
    },
    Route {
        method: Method::Get,
        pattern: "/risk",
        required_role: Role::Viewer,
        summary: "exposure, concentration, the kill switch, and what is not measurable here",
        success: 200,
    },
    // §40.1's eighth surface. Read-only, and the "Acts on" half of the row
    // — "adjust the exploration share" — is deliberately not here: the
    // share is a term of a `Mandate`, and a mandate changes through the
    // capital path with an authenticated operator, never through a viewer's
    // GET. A route that showed the share beside a control to move it would
    // be the console implying an authority this process does not grant.
    Route {
        method: Method::Get,
        pattern: "/exploration",
        required_role: Role::Viewer,
        summary: "what the platform is spending to learn, and what it has learned per kind",
        success: 200,
    },
    Route {
        method: Method::Get,
        pattern: "/fills",
        required_role: Role::Viewer,
        summary: "every fill, and whether it came from a simulated venue",
        success: 200,
    },
    Route {
        method: Method::Get,
        pattern: "/pnl",
        required_role: Role::Viewer,
        summary: "simulated realised profit and loss, net of fees, by day and rolling window",
        success: 200,
    },
    // The summary says what the handler returns and not what a data-source
    // surface would return, because the handler matches one expression and
    // answers `available: false` unconditionally: no deployment of this
    // process has ever served a source list, a health record, a freshness
    // instant or a quality score. The previous summary — "discovered,
    // approved and rejected data sources with health and licensing" —
    // described an intent, and a console built against the route table was
    // promising four fields no code path here can produce.
    Route {
        method: Method::Get,
        pattern: "/data-sources",
        required_role: Role::Viewer,
        summary: "why no source list is served: discovery, approval and rejection are the data \
                  finder's and this deployment runs none, so the body is that refusal with the \
                  reason and never an empty list. What each venue demands before it is read is \
                  on /registrations",
        success: 200,
    },
    Route {
        method: Method::Get,
        pattern: "/training",
        required_role: Role::Viewer,
        summary: "training runs and their status",
        success: 200,
    },
    Route {
        method: Method::Get,
        pattern: "/quantum",
        required_role: Role::Viewer,
        summary: "submitted quantum jobs and the classical run each is compared against",
        success: 200,
    },
    // --- the research read surface -------------------------------------------
    //
    // What the REASON and LEARN stages hold and the lifecycle ledger records,
    // for the portal pages that render them. The same rule as above: a route
    // is served from the platform's own state or it says which subsystem is
    // absent, and a computed figure carries the window and the cycle it was
    // computed at so it can be reproduced against the process that served it.
    Route {
        method: Method::Get,
        pattern: "/predictions",
        required_role: Role::Viewer,
        summary: "every falsifiable claim the platform holds, per instrument, with the belief \
                  calibration LEARN has computed",
        success: 200,
    },
    Route {
        method: Method::Get,
        pattern: "/regimes",
        required_role: Role::Viewer,
        summary: "the regime classification per instrument, where a classifier runs",
        success: 200,
    },
    Route {
        method: Method::Get,
        pattern: "/correlation",
        required_role: Role::Viewer,
        summary: "pairwise return correlation over the platform's own price tape, with the \
                  window and cycle it was computed at",
        success: 200,
    },
    Route {
        method: Method::Get,
        pattern: "/backtests",
        required_role: Role::Viewer,
        summary: "per-strategy holdout evidence, gate findings and the band each admission \
                  produced, as the lifecycle ledger recorded them",
        success: 200,
    },
    Route {
        method: Method::Get,
        pattern: "/news",
        required_role: Role::Viewer,
        summary: "narrative items the platform absorbed, where an adapter feeds it",
        success: 200,
    },
    // --- the cognition read surface ------------------------------------------
    //
    // What the LEARN stage has measured of the platform's own components and
    // the precedent REASON recorded beside each hypothesis. Read-only at the
    // viewer role: a self-estimate is portfolio reasoning, not liveness, and
    // a monitor credential holds no authority over it. An accuracy appears
    // only where the engine computed one; below its minimum sample the body
    // says `null`, never a number. The shapes are `crate::self_model_views`
    // and `ROUTES-COGNITION.md`.
    Route {
        method: Method::Get,
        pattern: "/cognition/self-model",
        required_role: Role::Viewer,
        summary: "every component the platform has graded (detector, analyst, rung or \
                  strategy) with its sample count and, where the sample reaches the stated \
                  minimum, the engine's estimated accuracy",
        success: 200,
    },
    Route {
        method: Method::Get,
        pattern: "/cognition/precedents",
        required_role: Role::Viewer,
        summary: "the precedent recorded beside each hypothesis: the nearest resolved \
                  episodes REASON recalled and how their outcomes sat against the claim, \
                  oldest first",
        success: 200,
    },
    // --- the treasury read surface -------------------------------------------
    //
    // The blueprint's per-account entitlements and wallet, corridor and
    // transfer-gate views, read-only, and one operator route beside them.
    // ADR 0021 permits the deterministic half of the treasury and refuses the
    // path by which capital leaves, so there is no route here that could
    // submit, approve, sign or move anything; `api_boundary.rs` pins the
    // whole mutating set, and the one addition here — an eligibility
    // decision — records a precondition the ledger checks *before* a
    // funding, which is the opposite of a transfer. Each body is read off
    // the kernel's fabric journal — the wallet
    // it last assembled, the registries it holds, the newest gate
    // assessment — and what the journal does not yet hold (a wallet, before
    // a statement and a cycle) is stated in the body, not zero-filled. The
    // shapes are `crate::ledger_views` and `ROUTES-LEDGER.md`.
    //
    // `/ledger/users` is the one route of the four that requires an analyst.
    // Its body carries every enrolled user's mandate, balances and inflow
    // references, and the portal grants the viewer role to anyone who
    // completes self-registration on the public front door — so at viewer
    // the route would hand every user's capital to whoever could sign up.
    // The other three carry no per-user datum (the desk's wallet, the
    // registries, the gate's checks and the kill switch) and stay readable
    // by a viewer.
    Route {
        method: Method::Get,
        pattern: "/ledger/users",
        required_role: Role::Analyst,
        summary: "every user in the mandate registry: mandate, the per-strategy balances the \
                  pro-rata booking moved with expected inflows kept apart, and the viewer-role \
                  entitlement evaluation, in which withdrawal is never granted",
        success: 200,
    },
    // The desk's private commitments and the capital calls standing against
    // them, as the reserve reads them (ADR 0085 §5). At viewer, like the
    // wallet: it carries no per-user datum — a commitment is the desk's
    // obligation to a fund, derived from the universe's private-asset
    // records, and a notice is what a fund demanded of the desk.
    Route {
        method: Method::Get,
        pattern: "/ledger/commitments",
        required_role: Role::Viewer,
        summary: "every unfunded private commitment the desk is on the hook for, with the \
                  capital calls standing against each, their consequence, and what failing an \
                  overdue one has cost — the obligation `deployable_capital` subtracts before \
                  anything is sized; nothing here is settled by this build",
        success: 200,
    },
    // Blueprint §40.1's private-positions surface, at viewer for the reason
    // the commitments route above is: a private position is the desk's own
    // holding, derived from the universe's private-asset records, and carries
    // no per-user datum. It shows what §40.1's row asks for — the
    // commitment, the calls standing against it, the distributions the
    // administrator's record dates, and the mark with the method it was
    // struck by — and it declares no write. The act on that row is "commit;
    // decline a call at stated consequence", and a commitment is a term of
    // the universe the deployment was assembled from while declining a call
    // is a statement to a fund that this platform has no channel to make.
    // Both stay absent by construction rather than by omission.
    Route {
        method: Method::Get,
        pattern: "/ledger/private-positions",
        required_role: Role::Viewer,
        summary: "every private position the universe holds a record for, with the mark the \
                  valuation plane struck and the method it used, the refusal where it would not \
                  mark one, the unfunded commitment and its notices where the holding still has \
                  one, and the distributions the record itself dates — the same figures the \
                  DECIDE stage sizes against",
        success: 200,
    },
    // The one route on this surface that changes anything, and an operator's.
    // Until it existed, an eligibility could be decided only from the
    // deployment's committed configuration or from a test, so the gate the
    // ledger runs before every funding could be moved by nobody a running
    // process could name. It raises the kernel's typed intent
    // `Platform::decide_eligibility`, which takes the same `OperatorIdentity`
    // an autonomy change does, journals the decision before the registry
    // adopts it, and refuses a credential older than the kernel accepts. It
    // moves no capital: an eligibility is a precondition of a funding.
    Route {
        method: Method::Post,
        pattern: "/ledger/users/:user/eligibility",
        required_role: Role::Operator,
        summary: "record the authenticated operator's eligibility decision for one user — \
                  granted on stated terms, or revoked with a reason — journalled before the \
                  registry adopts it and answered with that user's updated ledger row",
        success: 200,
    },
    // The typed-intent surface the blueprint's §40.9 gives `investment-api`:
    // it raises an investment request and it never raises an order. Until it
    // existed the ledger's own mandate gate — `UserLedger::admit`, which
    // decides against eligibility, entitlement, the mandate's currency, its
    // investable capital net of what is already at work, and the share it
    // tolerates losing at one strategy — was written, tested and reachable
    // from nothing a deployed process ran. A limit no running process can
    // consult reads as protection and is not.
    //
    // It moves no capital, and the body says so in a `funded` field that is
    // always false. An admitted request is a statement that the mandate would
    // admit this much at this strategy now; `Platform::fund_user` is what
    // funds, and it re-runs the gates because the books may have moved. The
    // two are deliberately not chained here: a request that funded itself
    // would be an order raised by an application API, which K3 refuses.
    Route {
        method: Method::Post,
        pattern: "/ledger/users/:user/investment-requests",
        required_role: Role::Operator,
        summary: "raise one user's investment request against their mandate and answer the \
                  ledger's verdict — admitted on a stated basis, or refused naming the limit \
                  that refused it — journalled under the authenticated operator; it funds \
                  nothing and places no order",
        success: 200,
    },
    // The §40.12 "Add capital" writer, as far as ADR 0085 lets it go: an
    // operator records that a user says a deposit is on its way, and can
    // record that it is not. Until these two existed `UserLedger::
    // expect_inflow` was reached by nothing a deployed process ran and
    // `cancel_inflow` did not exist, so `/ledger/users` rendered an
    // `expected_inflows` list nothing could ever put a row in. Both raise a
    // typed kernel intent — `Platform::expect_inflow`, `Platform::
    // cancel_inflow` — with the same `OperatorIdentity` an eligibility
    // decision carries, journalled before the ledger adopts them and
    // resumed from the log at the next boot. Neither moves money: a
    // declaration is held beside the balance and outside `available`, and
    // nothing this build runs ever posts it (see `INFLOW_POSTING`).
    Route {
        method: Method::Post,
        pattern: "/ledger/users/:user/expected-inflows",
        required_role: Role::Operator,
        summary: "declare, as the authenticated operator, that one user says a deposit is on \
                  its way — a reference and an amount held beside the balance and outside \
                  `available`, refused for an ineligible user, a reused reference or an amount \
                  the mandate could never take in — journalled before the ledger adopts it and \
                  answered with the user's updated ledger row; it receives, posts and invests \
                  nothing",
        success: 200,
    },
    Route {
        method: Method::Delete,
        pattern: "/ledger/users/:user/expected-inflows/:reference",
        required_role: Role::Operator,
        summary: "record, as the authenticated operator, that a declared deposit is not \
                  coming — refused for a reference no book of the user's expects — journalled \
                  before the ledger drops it and answered with the user's updated ledger row; \
                  nothing else on the book moves",
        success: 200,
    },
    // The §43.2 capital-call writer, as ADR 0085 §5 designed it: an operator
    // files a fund's drawdown notice against one of the desk's commitments,
    // and can retract one filed in error. Until these existed
    // `Commitment::record_call` was reached by nothing a deployed process
    // ran, so the penalty term of every commitment's obligation was
    // structurally zero and the reserve could not tell a missed call from a
    // met one. Both raise a typed kernel intent — `Platform::
    // record_capital_call`, `Platform::withdraw_capital_call` — with the
    // same `OperatorIdentity` an inflow declaration carries, journalled
    // before the book adopts them and resumed from the log at the next
    // boot. Neither pays anything: a notice can only ever raise what the
    // platform holds back, and nothing this build runs ever settles one
    // (see `CALL_SETTLEMENT`).
    Route {
        method: Method::Post,
        pattern: "/ledger/commitments/:commitment/capital-calls",
        required_role: Role::Operator,
        summary: "file, as the authenticated operator, a fund's capital-call notice against \
                  one of the desk's private commitments — a reference, an amount, a due \
                  instant and the consequence of failing it, refused for a commitment the \
                  universe does not hold, an amount past the undrawn balance, a due instant \
                  before the notice's own or a reference already standing — journalled before \
                  the book adopts it and answered with the commitment's updated row; it pays, \
                  settles and transfers nothing",
        success: 200,
    },
    Route {
        method: Method::Delete,
        pattern: "/ledger/commitments/:commitment/capital-calls/:reference",
        required_role: Role::Operator,
        summary: "withdraw, as the authenticated operator, a capital-call notice that stood — \
                  rescinded by the fund or filed in error — refused for a reference no notice \
                  stands under; journalled before the book drops it and answered with the \
                  commitment's updated row; the called and unfunded balances do not move",
        success: 200,
    },
    Route {
        method: Method::Get,
        pattern: "/wallet",
        required_role: Role::Viewer,
        summary: "the wallet the fabric journal last assembled and its reconciliation \
                  outcomes, or that none is assembled yet",
        success: 200,
    },
    Route {
        method: Method::Get,
        pattern: "/corridors",
        required_role: Role::Viewer,
        summary: "the corridor registry and destination allowlist the fabric journal holds, \
                  as records with stage and caps",
        success: 200,
    },
    Route {
        method: Method::Get,
        pattern: "/transfer-gate",
        required_role: Role::Viewer,
        summary: "the transfer gate's seven checks in order, the newest assessment the \
                  fabric journal holds (or null) and the kill switch its seventh check reads",
        success: 200,
    },
    // --- venue registrations ------------------------------------------------
    //
    // The platform does everything about a venue registration except the
    // part that must be a person's. The list names, per catalogued source,
    // what the venue demands, where the source stands and the terms to read;
    // the approval records that an operator did those things, under the
    // operator's own authenticated subject. The fourth mutating route, and
    // the typed intent it raises is `Platform::approve_registration`, which
    // takes the same `OperatorIdentity` an autonomy change does and refuses
    // a body whose secret looks like a key before the kernel sees it.
    // Nothing a caller sends becomes a credential: the body carries a
    // variable name, screened by the manifest's own shape rule, and the
    // value stays in Secret Manager where the operator put it. The shapes
    // are `crate::registration_views` and `ROUTES-REGISTRATIONS.md`.
    //
    // Two read routes rather than one whose body varies by caller. The slot
    // a credential is read under, and the `gcloud` line that writes one, are
    // facts about this deployment's secret store rather than about a venue,
    // and they were being served to a viewer credential — reproduced on the
    // wire before this split existed. Splitting them onto their own
    // operator-role route keeps this table a true statement of what the API
    // permits: a `Role::Viewer` row that served operator material to an
    // operator would mean a security review had to read the handlers, which
    // is exactly what the table exists to avoid.
    Route {
        method: Method::Get,
        pattern: "/registrations",
        required_role: Role::Viewer,
        summary: "every catalogued source with its registration requirement, standing \
                  (keyless, registered by whom, or pending and why) and the terms to read — \
                  and no credential slot: the deployment variable and the Secret Manager \
                  command that fills it are on /registrations/slots, at the operator role",
        success: 200,
    },
    Route {
        method: Method::Get,
        pattern: "/registrations/slots",
        required_role: Role::Operator,
        summary: "the same list with the credential slots beside each source: the deployment \
                  variable the connector manifest reads the credential under, the one Secret \
                  Manager command that puts a version behind it, any companion variable, and \
                  the variable the registration record itself names — names only, never a \
                  value",
        success: 200,
    },
    Route {
        method: Method::Post,
        pattern: "/registrations/:source/approve",
        required_role: Role::Operator,
        summary: "record that the authenticated operator registered with the venue, read the \
                  terms cited in the body and put the credential in Secret Manager under the \
                  variable the body names; journalled before it stands, answered with the \
                  source's new standing",
        success: 200,
    },
    Route {
        method: Method::Post,
        pattern: "/strategies/:strategy/promotion-approvals",
        required_role: Role::Operator,
        summary: "sign the authenticated operator's name to a promotion onto a rung that holds \
                  capital; the first signature is held and the second performs the promotion, \
                  which the gate may still refuse on the evidence",
        success: 200,
    },
    // The capital grant (ADR 0075; blueprint §36.3's centre column). The
    // one writer of the central plane's envelopes had no production caller,
    // and the plane's own doc forbids a cycle stage being it. This is the
    // operator route that raises the kernel's intent instead: two people,
    // each dated by the presence gate, so in this build it is authorised in
    // shape and refused in fact (ADR 0065, ADR 0076). A grant funds a
    // simulated desk — the envelope bounds paper orders — and the plane can
    // still refuse the pair on the allocation, the rung or a dark region.
    // ADR 0120 decision 2: the challenge an operator's authenticator signs
    // before an attested act. It changes nothing the platform holds — the API
    // keeps no table of challenges, the MAC is the record — and it is the only
    // way to an attested capital-grant signature.
    Route {
        method: Method::Post,
        pattern: "/operator-challenges",
        required_role: Role::Operator,
        summary: "issue a one-time challenge, MAC-bound to the method, path and body digest of \
                  the act an operator intends and to the canonical terms of its intent, for an \
                  enrolled authenticator to sign; refused when this deployment enrols no \
                  operator",
        success: 200,
    },
    Route {
        method: Method::Post,
        pattern: "/strategies/:strategy/capital-grants",
        required_role: Role::Operator,
        summary: "sign the authenticated operator's name to a capital grant for a strategy on \
                  a capital-holding rung, sized by the allocator; the first signature is held \
                  and the second asks the central plane to issue the envelope, which it may \
                  still refuse — the pair's decision is journalled before the plane is asked",
        success: 200,
    },
    // R12-CAPITAL-4079 (ADR 0159 decisions 9 and 10): a dated withdrawal the
    // ladder places as an outflow. It moves nothing and can only refuse an
    // idle-cash placement that could not be had back in time, and it is
    // still a capital-class act, so it is taken only on an enrolled capital
    // key's assertion (ADR 0120).
    Route {
        method: Method::Post,
        pattern: "/capital/redemption-notices/:notice",
        required_role: Role::Operator,
        summary: "declare, or supersede by id, a dated redemption notice in the attested \
                  operator's name; journalled before it is adopted, it places an outflow on \
                  the liquidity ladder and refuses any idle-cash placement that cannot be had \
                  back before it",
        success: 200,
    },
    // The recalibration surface (ADR 0061). A proposal is generated by the
    // LEARN stage from regret evidence and can be supplied by nobody; the
    // signature route takes a rationale and nothing else; and what two
    // signatures produce is an artefact for a deployment to commit and
    // mount, never a bound moving under the running process.
    Route {
        method: Method::Get,
        pattern: "/risk/recalibrations",
        required_role: Role::Viewer,
        summary: "the recalibration proposals the platform has generated from counterfactual \
                  regret and are standing open, with every proposal record the log holds — \
                  proposed, withdrawn, enacted — and the name of the limit set this process \
                  runs under",
        success: 200,
    },
    Route {
        method: Method::Post,
        pattern: "/risk/recalibrations/:rule/approvals",
        required_role: Role::Operator,
        summary: "sign the authenticated operator's name to a recalibration proposal the \
                  platform generated; the first signature is held and the second emits the \
                  limit set with the one bound replaced, for a deployment to commit and mount \
                  — the running process keeps the limits it booted with",
        success: 200,
    },
    // The venue-withdrawal surface (ADR 0062). The platform withdraws a venue
    // from its own feasibility evidence, in LEARN, after journaling the
    // record; these two routes are how a desk sees that it happened and how
    // two people put the venue back. Until they existed the withdrawal was
    // recoverable only with direct access to the kernel, which is the state
    // in which a fail-closed control gets recovered from by means nobody
    // audited.
    Route {
        method: Method::Get,
        pattern: "/venues/withdrawals",
        required_role: Role::Viewer,
        summary: "the venues the platform withdrew on feasibility evidence, each with the \
                  cluster it was withdrawn on — the dominating constraint, the count, the \
                  sample and the seams — and whether a first reinstatement signature is \
                  standing; who signed is on the event log and not on this list",
        success: 200,
    },
    Route {
        method: Method::Get,
        pattern: "/release/:plane",
        required_role: Role::Monitor,
        summary: "one plane's release standing from its own error budgets (ADR 0504): 200 \
                  when its promotion may proceed, 409 naming the objective whose budget is \
                  spent, 404 for a plane no objective is declared on; each with the count \
                  of the plane's objectives the answer rests on and the count it does not",
        success: 200,
    },
    Route {
        method: Method::Post,
        pattern: "/venues/:venue/reinstatements",
        required_role: Role::Operator,
        summary: "sign the authenticated operator's name to the reinstatement of a venue the \
                  platform withdrew; the first signature is held and a second, from a \
                  different person, puts the venue back at both seams — a venue the platform \
                  did not withdraw is refused as not found, and nothing here can permit a \
                  venue configuration did not already permit",
        success: 200,
    },
    // --- the live surface ---------------------------------------------------
    //
    // In the same table as everything else, so a security review reads one
    // list rather than two. A stream is held open for minutes and carries the
    // same data the equivalent REST route serves, so it requires the same
    // authority: `/stream/orders` is `/orders` over time and is not a lower
    // bar than it. What each stream carries, where it comes from and what a
    // reconnect recovers is in `crate::stream::StreamKind`.
    Route {
        method: Method::Get,
        pattern: "/stream/market",
        required_role: Role::Viewer,
        summary: StreamKind::Market.summary(),
        success: 200,
    },
    Route {
        method: Method::Get,
        pattern: "/stream/signals",
        required_role: Role::Viewer,
        summary: StreamKind::Signals.summary(),
        success: 200,
    },
    Route {
        method: Method::Get,
        pattern: "/stream/orders",
        required_role: Role::Viewer,
        summary: StreamKind::Orders.summary(),
        success: 200,
    },
    Route {
        method: Method::Get,
        pattern: "/stream/positions",
        required_role: Role::Viewer,
        summary: StreamKind::Positions.summary(),
        success: 200,
    },
    // The one stream a monitoring credential may read, matching `/health`:
    // liveness and the halt state are what a monitor is for, and they carry
    // no portfolio detail.
    Route {
        method: Method::Get,
        pattern: "/stream/health",
        required_role: Role::Monitor,
        summary: StreamKind::Health.summary(),
        success: 200,
    },
];

/// The API surface.
pub struct Api {
    platform: Arc<Mutex<Platform>>,
    authenticator: Arc<Authenticator>,
    rate_limiter: Arc<RateLimiter>,
    /// The clock the API reads. Injected so a test and a deployment differ
    /// only in which clock they pass.
    clock: Arc<dyn qip_core::Clock>,
    /// When each edge cell last reported.
    ///
    /// The central plane absorbs a cell report into its aggregate and keeps no
    /// arrival time, so without this `/regions` could only say what the cells
    /// hold and never how old that is. Shared with the operator console
    /// through [`Api::with_cells`] so the page and the JSON behind it cannot
    /// disagree about which cells are stale.
    cells: Arc<CellRegistry>,
    /// Where the event log's hash chain is kept across restarts.
    ///
    /// `None` means this instance archives nothing. That is not a fallback the
    /// server can reach: `qip-api`'s `main` resolves a store from the
    /// environment and refuses to start if the configuration does not describe
    /// one it can write to, so a running deployment always has an archive. The
    /// `None` case exists for tests and embedders that assemble an `Api`
    /// directly and have decided in their own code, rather than by
    /// configuration, that nothing should persist.
    archive: Option<Arc<ChainArchive>>,
    /// The mesh backbone's central half, where one is configured.
    ///
    /// `None` means this process serves no mesh, and `/mesh` says so in the
    /// words of `crate::missing` rather than with an empty status. Behind a
    /// mutex of its own because the drain needs the platform and the mesh
    /// together while dispatch must run with the platform lock released —
    /// the lock order is always platform first, then mesh, and no path takes
    /// them the other way around.
    mesh: Option<Arc<Mutex<crate::mesh::MeshBackbone>>>,
    /// Where the operator interface reads the last cycle's stages from.
    ///
    /// `None` when no interface is mounted alongside this API. When one is,
    /// this is the only writer: the interface never runs a cycle itself, and
    /// an API assembled without the handle leaves its overview empty for the
    /// life of the process — the defect this field exists to close.
    overview: Option<Arc<crate::web::CycleOverview>>,
    /// The source `POST /cycle` senses before it runs the loop.
    ///
    /// `None` is a process that senses nothing — the shipped state, and the
    /// cycle report carries no `sense` key for it rather than a zero. Behind
    /// a mutex of its own because a tape advances and a connector polls, and
    /// the lock order is always platform first, then feed; no path takes
    /// them the other way around. Records in transit from a source to the
    /// platform, not state the API keeps.
    feed: Option<Arc<Mutex<crate::feed::ApiFeed>>>,
    /// Where a connector credential slot is looked up when a registration is
    /// approved at runtime, or `None` to read the process environment at the
    /// instant of the lookup.
    ///
    /// `None` is what a deployment runs: reading the environment then rather
    /// than at start-up is what lets a secret mounted after the process came
    /// up be seen at all. The map exists because a test cannot put a
    /// `_FILE` variable into the process it runs in — `std::env::set_var` is
    /// unsafe in the 2024 edition and `unsafe` is forbidden at the workspace
    /// root — which is the same reason `FeedSettings::parse` takes a map
    /// rather than reading the environment. It holds variable *names* the
    /// caller supplied; no credential value is ever stored on this type.
    credential_variables: Option<std::collections::BTreeMap<String, String>>,
    /// The bounds every live connection runs under.
    ///
    /// Held here rather than read from a constant so a test can open a stream
    /// that ends in milliseconds instead of minutes. A test that had to wait
    /// out the production lifetime bound to prove the connection ends is a
    /// test nobody runs.
    stream_limits: StreamLimits,
    /// The health reading every subscriber to `/stream/health` shares.
    ///
    /// Shared so two dashboards watching the same process agree about which
    /// transition they are looking at; see [`HealthPulse`].
    pulse: Arc<HealthPulse>,
    /// Ships the desk's ledger records after each cycle. A shipper with no
    /// fabric configured reports, loudly, that it ships nothing; `None` is an
    /// `Api` assembled directly (tests, embedders) that ships nothing and says
    /// nothing.
    desk_shipper: Option<Mutex<qip_desk_ship::DeskShipper>>,
    /// Reads `qip-ledgerd`'s obligations before each cycle (R12-CAPITAL-4086).
    /// `None` is an `Api` assembled directly (tests, embedders) that reads
    /// nothing; the binary always installs one, which says at start-up when
    /// it has no URL.
    ledger_obligations: Option<crate::ledger_obligations::LedgerObligationsReader>,
    /// The WebAuthn verifier and challenge key (ADR 0120). `None` is a
    /// deployment that enrols no operator, and every attested route refuses
    /// as a standing bearer token always has.
    operator_presence: Option<Arc<crate::presence::OperatorPresence>>,
}

impl std::fmt::Debug for Api {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Api")
            .field("routes", &ROUTES.len())
            .field("credentials", &self.authenticator.credential_count())
            .finish_non_exhaustive()
    }
}

impl Api {
    pub fn new(
        platform: Arc<Mutex<Platform>>,
        authenticator: Arc<Authenticator>,
        rate_limiter: Arc<RateLimiter>,
        clock: Arc<dyn qip_core::Clock>,
    ) -> Self {
        Self {
            platform,
            authenticator,
            rate_limiter,
            clock,
            cells: Arc::new(CellRegistry::default()),
            archive: None,
            mesh: None,
            overview: None,
            feed: None,
            credential_variables: None,
            stream_limits: StreamLimits::default(),
            pulse: Arc::new(HealthPulse::default()),
            desk_shipper: None,
            ledger_obligations: None,
            operator_presence: None,
        }
    }

    /// Verify operator presence by WebAuthn assertion (ADR 0120).
    ///
    /// Without it the capital-grant route refuses every caller for want of
    /// attested presence, which is the posture of every deployment that has
    /// enrolled nobody.
    pub fn with_operator_presence(
        mut self,
        presence: Arc<crate::presence::OperatorPresence>,
    ) -> Self {
        self.operator_presence = Some(presence);
        self
    }

    /// Verify the attested approval `request` carries for the intent its
    /// path names, or refuse naming why.
    fn attest(
        &self,
        platform: &Platform,
        request: &Request,
        session: &str,
        now: Timestamp,
    ) -> qip_core::error::Result<qip_compliance::attestation::AttestedApproval> {
        let presence = self
            .operator_presence
            .as_ref()
            .ok_or_else(|| qip_core::error::Error::denied(crate::presence::NOT_ENROLLED))?;
        let intent = attested_intent(platform, &request.path, now)?;
        presence.attest(request, session, &intent, now)
    }

    /// Run live connections under `limits` rather than the defaults.
    ///
    /// The defaults are chosen for a browser behind a reverse proxy. A test
    /// needs a connection that heartbeats and closes in milliseconds, and an
    /// embedder behind a proxy with a shorter idle timeout than the usual
    /// sixty seconds needs a shorter heartbeat than the usual ten.
    pub fn with_stream_limits(mut self, limits: StreamLimits) -> Self {
        self.stream_limits = limits;
        self
    }

    /// Serve the mesh backbone this process assembled.
    ///
    /// With it, `POST /cycle` drains the cell-delta inbox into the platform
    /// and dispatches the plane's capital envelopes after each cycle, and
    /// `/mesh` reports what the backbone has done. Without it the API still
    /// serves everything else and says honestly that no mesh is served.
    pub fn with_mesh(mut self, mesh: Arc<Mutex<crate::mesh::MeshBackbone>>) -> Self {
        self.mesh = Some(mesh);
        self
    }

    /// Sense `feed` into the platform at the start of every `POST /cycle`.
    ///
    /// Without this the loop runs over a platform nothing observes into,
    /// which is what every cycle this process ever ran did until the
    /// composition root began choosing a source. The platform must have been
    /// assembled on the feed's own clock where it owns one — the root does
    /// that, and a feed handed here after a platform built on the wall clock
    /// would observe last year while reasoning about today.
    ///
    /// The platform's admission of a connector source is derived from the
    /// feed's here, one seam below the composition root, for the reason
    /// `ConnectorFeed::journal_to` gives for its own ordering: every rig that
    /// hands a feed to the API passes through this call, and a root or a test
    /// that forgot a separate `Platform::admit_source` would have a
    /// `POST /cycle` refusing every fetch as unadmitted. The feed's admission
    /// *is* the licensing gate's decision; the platform holding a copy is
    /// what lets its reference ledger name the licence a digest arrived
    /// under. Refuses a poisoned lock on either side rather than serving a
    /// feed the platform cannot reference.
    pub fn with_feed(
        mut self,
        feed: Arc<Mutex<crate::feed::ApiFeed>>,
    ) -> qip_core::error::Result<Self> {
        {
            let source = feed
                .lock()
                .map_err(|_| {
                    qip_core::error::Error::invalid(
                        "the feed is in an inconsistent state, so its source cannot be admitted \
                         to the platform's reference ledger",
                    )
                })?
                .admitted_source()
                .cloned();
            if let Some(source) = source {
                self.platform
                    .lock()
                    .map_err(|_| {
                        qip_core::error::Error::invalid(
                            "the platform is in an inconsistent state, so the feed's source \
                             cannot be admitted to its reference ledger",
                        )
                    })?
                    .admit_source(source);
            }
        }
        self.feed = Some(feed);
        Ok(self)
    }

    /// Look a connector credential slot up in `variables` rather than in the
    /// process environment.
    ///
    /// For a test, which cannot write the environment of the process it runs
    /// in: `std::env::set_var` is unsafe in the 2024 edition and this
    /// workspace forbids `unsafe`, so the only way to exercise the
    /// re-admission's `_FILE` indirection is to hand it the variables. A
    /// deployment never calls this and reads the environment, which is what
    /// lets a secret mounted after start-up be found.
    pub fn with_credential_variables(
        mut self,
        variables: std::collections::BTreeMap<String, String>,
    ) -> Self {
        self.credential_variables = Some(variables);
        self
    }

    /// The two places a credential slot can be set: the variable itself and
    /// its `_FILE` projection.
    ///
    /// Read here and resolved in [`crate::feed::credential_is_readable`], so
    /// the `_FILE` rule has exactly one implementation and this only decides
    /// *where* to look.
    fn credential_sources(&self, slot: &str) -> (Option<String>, Option<String>) {
        let file = format!("{slot}{}", qip_core::secret::FILE_SUFFIX);
        match &self.credential_variables {
            Some(variables) => (variables.get(slot).cloned(), variables.get(&file).cloned()),
            None => (std::env::var(slot).ok(), std::env::var(&file).ok()),
        }
    }

    /// Re-open this process's connector on a registration just approved.
    ///
    /// The failure this closes: the feed's admission gate runs once, at
    /// start-up, against the registry the deployment's configuration stood
    /// for. An operator who approved a registration through the API moved
    /// the registry and the event log and nothing else — the process went on
    /// refusing the source it had refused at boot, and the answer said the
    /// source was registered, which is true and was read as "and is now
    /// being read", which was not.
    ///
    /// `None` is "there is nothing here to re-open": no feed, a tape, or a
    /// connector for some other source. That is not a failure and is not
    /// reported as one.
    ///
    /// The feed lock is taken with the platform lock already held, which is
    /// the order `POST /cycle` takes them in and the only order any path in
    /// this file takes them in. Re-opening touches a socket under both, as
    /// the cycle's own SENSE does; what it must never do is leave the
    /// process with no feed, so the replacement happens inside
    /// [`crate::feed::ApiFeed::readmit`] only after the new connector is
    /// built.
    fn readmit_connector(
        &self,
        platform: &mut Platform,
        source_id: &str,
        slot: &str,
        now: Timestamp,
    ) -> Option<crate::registration_views::ConnectorAdmissionView> {
        use crate::registration_views::ConnectorAdmissionView as Admission;
        let feed = self.feed.as_ref()?;
        let Ok(mut feed) = feed.lock() else {
            return Some(Admission::refused(
                "the feed is in an inconsistent state, so the connector was not re-opened. The \
                 registration stands and is in the log; restart the process to sense through it",
            ));
        };
        if feed.connector_source() != Some(source_id) {
            return None;
        }
        // Asked before the gate, because a source admitted onto a feed whose
        // credential this process cannot read would fail at the vendor with
        // an error naming neither the variable nor the record.
        let (direct, path) = self.credential_sources(slot);
        if let Err(refusal) = crate::feed::credential_is_readable(slot, direct, path) {
            return Some(Admission::refused(refusal.message()));
        }
        match feed.readmit(platform.registrations(), now) {
            Ok(()) => {
                // The platform's own admission moves with the feed's: a
                // re-opened connector is the same source under a fresh
                // decision, and the reference ledger must hold that decision
                // or the next poll's digest is refused as unadmitted.
                if let Some(source) = feed.admitted_source() {
                    platform.admit_source(source.clone());
                }
                Some(Admission::admitted(feed.describe()))
            }
            Err(refusal) => Some(Admission::refused(refusal.message())),
        }
    }

    /// Read cell reports from a registry shared with the operator console.
    ///
    /// Without this the API has its own empty registry and `/regions` answers
    /// honestly that no cell has reported to it — which is true of an API that
    /// nothing feeds, and is why the default is an empty registry rather than
    /// a missing one.
    pub fn with_cells(mut self, cells: Arc<CellRegistry>) -> Self {
        self.cells = cells;
        self
    }

    /// Record each cycle's stages where the operator interface reads them.
    ///
    /// Without this the interface's stage overview stays empty after every
    /// cycle, which an operator cannot tell from a process that never cycled.
    pub fn with_cycle_overview(mut self, overview: Arc<crate::web::CycleOverview>) -> Self {
        self.overview = Some(overview);
        self
    }

    /// Archive the event log's hash chain into `archive` as cycles run.
    ///
    /// The platform's own log is in memory and begins again at every start, so
    /// without this the audit trail is only ever as long as the current
    /// process has been up — and the one question an incident review asks is
    /// what happened before the restart.
    /// Ship the desk's ledger records after every cycle this API runs.
    /// Read the ledger's obligations before every cycle (R12-CAPITAL-4086).
    pub fn with_ledger_obligations(
        mut self,
        reader: crate::ledger_obligations::LedgerObligationsReader,
    ) -> Self {
        self.ledger_obligations = Some(reader);
        self
    }

    pub fn with_desk_shipper(mut self, shipper: qip_desk_ship::DeskShipper) -> Self {
        self.desk_shipper = Some(Mutex::new(shipper));
        self
    }

    pub fn with_archive(mut self, archive: Arc<ChainArchive>) -> Self {
        self.archive = Some(archive);
        self
    }

    /// Hand the platform's log to the archive, once, at a cycle boundary.
    ///
    /// The hand-over happens here rather than inside the log's append, so a
    /// disk never sits on the path of an individual event. What that costs is
    /// the events of a cycle that was interrupted; what it buys is a decision
    /// loop whose latency is not a storage system's problem. `None` is a
    /// process with no archive configured, which the cycle response reports
    /// as such rather than as zero records written.
    ///
    /// A failure is reported — in the response and on stderr — and never
    /// propagated: the cycle already happened, so failing the request would be
    /// a lie about what the platform did, and an archive that stopped
    /// accepting records is an incident that a silent failure would hide.
    fn archive_from(&self, platform: &Platform) -> Option<std::result::Result<usize, String>> {
        let archived = self.archive.as_ref().map(|archive| {
            archive
                .absorb(platform.event_log().records())
                .map_err(|error| error.message().to_string())
        });
        if let Some(Err(reason)) = &archived {
            eprintln!("qip-api: the event chain could not be archived: {reason}");
        }
        archived
    }

    /// The registry of cell reports this API serves `/regions` from.
    ///
    /// Exposed so the router can hand the same registry to the operator
    /// interface: a page and the JSON behind it must not disagree about which
    /// cells have reported.
    pub fn cells(&self) -> &CellRegistry {
        &self.cells
    }

    /// The mesh backbone, where one is served.
    ///
    /// For the router to pass to the operator interface, which reads each
    /// cell's last standing off it. `None` is answered on the page in words,
    /// the same as `/mesh` answers it.
    pub fn mesh(&self) -> Option<&Mutex<crate::mesh::MeshBackbone>> {
        self.mesh.as_deref()
    }

    /// The mesh backbone's status as JSON, `None` when none is configured.
    ///
    /// A poisoned backbone lock still answers — with the fact of its own
    /// inconsistency — because `/mesh` claiming "not served" about a mesh
    /// that is bound and broken would send an operator to the wrong page.
    fn mesh_status_json(&self) -> Option<String> {
        let mesh = self.mesh.as_ref()?;
        Some(match mesh.lock() {
            Ok(mesh) => serde_json::to_string(&mesh.status()).unwrap_or_else(|error| {
                format!(r#"{{"error":{}}}"#, json::string(&error.to_string()))
            }),
            Err(_) => r#"{"served":true,"error":"the mesh backbone is in an inconsistent state"}"#
                .to_string(),
        })
    }

    /// Find the route matching a request, if any.
    pub fn route_for(method: Method, path: &str) -> Option<&'static Route> {
        let suffix = path.strip_prefix(VERSION_PREFIX)?;
        let suffix = if suffix.is_empty() { "/" } else { suffix };
        ROUTES
            .iter()
            .find(|route| route.method == method && matches_pattern(route.pattern, suffix))
    }

    /// Authenticate, charge the allowance, and check the role.
    ///
    /// One ladder, called from both the buffered path and the streaming one,
    /// so a stream cannot end up authorised by a check the REST surface does
    /// not make — or, worse, by no check at all. Returns the refusal rather
    /// than a bare error so each caller writes the same body a caller of the
    /// equivalent REST route would receive.
    fn admit(&self, request: &Request, route: &Route) -> std::result::Result<Principal, Response> {
        let now = self.clock.now();
        let principal = match self
            .authenticator
            .authenticate(request.header("authorization"), now)
        {
            Ok(principal) => principal,
            Err(error) => {
                return Err(Response::json(
                    401,
                    format!(r#"{{"error":{}}}"#, json::string(error.message())),
                )
                .with_header("www-authenticate", "Bearer"));
            }
        };

        if !self.rate_limiter.permit(&principal.subject, now) {
            return Err(Response::json(429, r#"{"error":"rate limit exceeded"}"#));
        }

        if let Err(error) = principal.require(route.required_role) {
            return Err(Response::json(
                403,
                format!(r#"{{"error":{}}}"#, json::string(error.message())),
            ));
        }
        Ok(principal)
    }

    fn dispatch(&self, request: &Request, principal: &Principal, route: &Route) -> Response {
        let now = self.clock.now();
        let Ok(mut platform) = self.platform.lock() else {
            // A poisoned lock means a thread panicked while holding the
            // platform. Serving from it could produce inconsistent state, so
            // the honest answer is that the service is unavailable.
            return Response::json(
                503,
                r#"{"error":"the platform is in an inconsistent state and is not serving"}"#,
            );
        };

        match (route.method, route.pattern) {
            (Method::Get, "/health") => Response::json(200, health(&platform)),
            (Method::Get, "/system/status") => {
                let mesh = self.mesh_status_json();
                Response::json(
                    200,
                    status(&platform, self.archive.as_deref(), mesh.as_deref()),
                )
            }
            (Method::Get, "/mesh") => match self.mesh_status_json() {
                Some(mesh) => Response::json(200, mesh),
                None => Response::json(200, unavailable("mesh", crate::missing::MESH_NOT_SERVED)),
            },
            (Method::Get, "/system/metrics") => Response::json(200, metrics(&platform)),
            (Method::Get, "/system/governance") => Response::json(200, governance(&platform, now)),
            (Method::Get, "/portfolio") => Response::json(200, portfolio(&platform)),
            (Method::Get, "/portfolio/holdings") => {
                Response::json(200, portfolio_holdings(&platform, now))
            }
            (Method::Get, "/opportunities") => Response::json(200, opportunities(&platform)),
            (Method::Get, "/proposals") => Response::json(200, proposals(&platform)),
            (Method::Get, "/orders") => Response::json(200, orders(&platform)),
            (Method::Get, "/agents") => Response::json(200, agents(&platform)),
            (Method::Get, "/autonomy") => Response::json(200, autonomy(&platform)),
            (Method::Get, "/system") => Response::json(200, system(&platform)),
            (Method::Get, "/metrics") => Response::text(200, scrape(&platform)),
            (Method::Get, "/regions") => {
                Response::json(200, regions(&platform, self.cells.as_ref(), now))
            }
            (Method::Get, "/markets") => {
                Response::json(200, unavailable("markets", crate::missing::DESK_GATED))
            }
            (Method::Get, "/assets") => {
                Response::json(200, unavailable("assets", crate::missing::DESK_GATED))
            }
            (Method::Get, "/arbitrage") => Response::json(
                200,
                unavailable("paths", crate::missing::NO_ARBITRAGE_ENGINE),
            ),
            (Method::Get, "/strategies") => Response::json(200, strategies(&platform)),
            (Method::Get, "/models") => Response::json(200, models(&platform)),
            (Method::Get, "/capital") => Response::json(200, capital(&platform, now)),
            (Method::Get, "/risk") => Response::json(200, risk(&platform, self.cells.as_ref())),
            (Method::Get, "/exploration") => Response::json(200, exploration(&platform)),
            (Method::Get, "/fills") => Response::json(200, fills(&platform)),
            (Method::Get, "/pnl") => Response::json(200, profit_and_loss(&platform, now)),
            (Method::Get, "/data-sources") => {
                Response::json(200, unavailable("sources", crate::missing::NO_DATA_FINDER))
            }
            (Method::Get, "/training") => Response::json(
                200,
                unavailable("runs", crate::missing::NO_TRAINING_SERVICE),
            ),
            (Method::Get, "/quantum") => Response::json(200, quantum(&platform)),
            (Method::Get, "/predictions") => Response::json(200, predictions(&platform)),
            (Method::Get, "/regimes") => Response::json(200, regimes()),
            (Method::Get, "/correlation") => Response::json(200, correlation(&platform)),
            (Method::Get, "/backtests") => Response::json(200, backtests(&platform)),
            (Method::Get, "/news") => Response::json(
                200,
                unavailable("news", crate::missing::NO_NARRATIVE_ADAPTER),
            ),
            // The cognition read surface, rendered the same way as the
            // treasury below. The self-model view is the one that can refuse
            // — its stated minimum sample is checked against the engine's
            // behaviour on every row — and a refusal is a 500 naming the
            // drift, not a body a page would misexplain.
            (Method::Get, "/cognition/self-model") => {
                match crate::self_model_views::self_model(&platform) {
                    Ok(view) => {
                        let (status, body) = crate::ledger_views::render(&view);
                        Response::json(status, body)
                    }
                    Err(reason) => {
                        Response::json(500, format!(r#"{{"error":{}}}"#, json::string(&reason)))
                    }
                }
            }
            (Method::Get, "/cognition/precedents") => {
                let (status, body) =
                    crate::ledger_views::render(&crate::self_model_views::precedents(&platform));
                Response::json(status, body)
            }
            // The treasury read surface. Each body is a `Serialize` view
            // built from what the platform holds at this instant; a view
            // that does not serialise answers 500 with the reason rather
            // than panicking under the lock every other route waits on.
            (Method::Get, "/ledger/users") => {
                // The refusal this caller would get at the declaration
                // route, obtained by making the same call that route makes
                // rather than by asserting what it would answer — the
                // discipline `/venues/withdrawals` keeps for the
                // reinstatement signature. A reader of this body is the
                // person who would declare an inflow, and ADR 0065 means the
                // act cannot be taken; saying so here costs one call and
                // saves a console attempting a write to discover it.
                let inflow_refusal = principal
                    .authentication_instant("declaring an expected inflow")
                    .err()
                    .map(|refusal| refusal.message().to_string());
                let (status, body) = crate::ledger_views::render_fallible(
                    crate::ledger_views::ledger_users(&platform, now, inflow_refusal),
                );
                Response::json(status, body)
            }
            (Method::Post, "/ledger/users/:user/eligibility") => {
                // The user is the path's third segment under the prefix; the
                // route matched, so it is present.
                let Some(user) = path_segment(&request.path, 2) else {
                    return Response::json(404, r#"{"error":"no such route"}"#);
                };
                let decided = match request
                    .body_as_str()
                    .map_err(|error| error.message().to_string())
                    .and_then(crate::ledger_views::EligibilityRequest::parse)
                {
                    Ok(decided) => decided,
                    Err(reason) => {
                        return Response::json(400, crate::registration_views::refusal(&reason));
                    }
                };
                // The user is taken from the mandate registry rather than
                // built from the path. Eligibility is a statement about a
                // mandate holder — the ledger's own first refusal says so —
                // and a decision recorded against a user nobody enrolled
                // would be a record `/ledger/users` never shows and nobody
                // would find again.
                let Some(held) = platform
                    .user_ledger()
                    .mandates()
                    .keys()
                    .find(|held| held.as_str() == user)
                    .cloned()
                else {
                    return Response::json(
                        404,
                        crate::registration_views::refusal(&format!(
                            "no mandate is registered for `{user}`, and eligibility is a \
                             statement about a mandate holder; enrol the mandate first"
                        )),
                    );
                };
                let decision = match decided.decision() {
                    Ok(decision) => decision,
                    Err(reason) => {
                        return Response::json(400, crate::registration_views::refusal(&reason));
                    }
                };
                // The operator is the authenticated principal, as clearing
                // the kill switch establishes one. This comment used to argue
                // for dating the identity at `principal.issued_at` rather than
                // `now`, on the ground that `now` would make the kernel's
                // fifteen-minute check a control that cannot fire. The
                // argument was right and the remedy was not: `issued_at` is
                // the instant this *process* minted its record of a standing
                // secret, so the window it produced measured uptime — every
                // token, however old, passed for the first fifteen minutes and
                // none passed afterwards.
                // The instant to date the identity at, asked for rather
                // than taken off the principal. There is none: every
                // credential this API accepts is a standing secret and a
                // standing secret attests nobody's presence, so this refuses
                // and the act does not happen. See
                // `crate::auth::Principal::authentication_instant` for why the
                // refusal is here — the credential class is the API's own
                // fact, and a kernel gate can only judge the number it is
                // handed.
                let authenticated_at =
                    match principal.authentication_instant("deciding a user's eligibility") {
                        Ok(instant) => instant,
                        Err(refusal) => {
                            return Response::json(
                                403,
                                crate::registration_views::refusal(refusal.message()),
                            );
                        }
                    };
                let operator = qip_risk_engine::autonomy::OperatorIdentity::verified(
                    principal.subject.clone(),
                    "api-bearer-token",
                    authenticated_at,
                );
                match platform.decide_eligibility(&held, decision, &operator, decided.reason(), now)
                {
                    Ok(_) => {
                        // The row is read back from the ledger, not built
                        // from the request: what an operator sees is what the
                        // registry adopted.
                        let (status, body) = crate::ledger_views::render_fallible(
                            crate::ledger_views::decided_eligibility(&platform, user, now),
                        );
                        Response::json(status, body)
                    }
                    // The same mapping the venue approval answers with, from
                    // the same place, so the two operator routes refuse in
                    // one grammar: the caller's to fix is 400, an identity
                    // the kernel will not act on is 409.
                    Err(error) => Response::json(
                        crate::registration_views::refusal_status(&error),
                        crate::registration_views::refusal(error.message()),
                    ),
                }
            }
            (Method::Post, "/ledger/users/:user/investment-requests") => {
                // The user is the path's third segment under the prefix; the
                // route matched, so it is present.
                let Some(user) = path_segment(&request.path, 2) else {
                    return Response::json(404, r#"{"error":"no such route"}"#);
                };
                let raised = match request
                    .body_as_str()
                    .map_err(|error| error.message().to_string())
                    .and_then(|body| {
                        crate::ledger_views::InvestmentRequestBody::parse(body, user, now)
                    }) {
                    Ok(raised) => raised,
                    Err(reason) => {
                        return Response::json(400, crate::registration_views::refusal(&reason));
                    }
                };
                // The user is resolved against the mandate registry rather
                // than taken from the path, exactly as the eligibility route
                // does it. The ledger would refuse an unenrolled user with
                // `NoMandate` and answer 200 with a verdict, which reads as a
                // decision about a person the platform has never heard of; a
                // 404 says what actually happened.
                if !platform
                    .user_ledger()
                    .mandates()
                    .keys()
                    .any(|held| held.as_str() == user)
                {
                    return Response::json(
                        404,
                        crate::registration_views::refusal(&format!(
                            "no mandate is registered for `{user}`, and an investment request is \
                             evaluated against a mandate; enrol one first"
                        )),
                    );
                }
                let investment = match raised.request() {
                    Ok(request) => request,
                    Err(reason) => {
                        return Response::json(400, crate::registration_views::refusal(&reason));
                    }
                };
                // The operator is the authenticated principal, for the
                // reason the eligibility route gives, and dated the way that
                // route dates it: by asking, and being refused.
                // The instant to date the identity at, asked for rather
                // than taken off the principal. There is none: every
                // credential this API accepts is a standing secret and a
                // standing secret attests nobody's presence, so this refuses
                // and the act does not happen. See
                // `crate::auth::Principal::authentication_instant` for why the
                // refusal is here — the credential class is the API's own
                // fact, and a kernel gate can only judge the number it is
                // handed.
                let authenticated_at =
                    match principal.authentication_instant("deciding an investment request") {
                        Ok(instant) => instant,
                        Err(refusal) => {
                            return Response::json(
                                403,
                                crate::registration_views::refusal(refusal.message()),
                            );
                        }
                    };
                let operator = qip_risk_engine::autonomy::OperatorIdentity::verified(
                    principal.subject.clone(),
                    "api-bearer-token",
                    authenticated_at,
                );
                match platform.decide_investment(investment, &operator, raised.reason(), now) {
                    Ok(decision) => {
                        // Serialised rather than named: the application layer
                        // holds no edge to the capital crate, so the view is
                        // read out of the decision's own JSON.
                        let rendered = serde_json::to_value(&decision)
                            .map_err(|error| error.to_string())
                            .and_then(|decision| {
                                crate::ledger_views::decided_investment(
                                    &platform, &decision, user, now,
                                )
                            });
                        let (status, body) = crate::ledger_views::render_fallible(rendered);
                        Response::json(status, body)
                    }
                    Err(error) => Response::json(
                        crate::registration_views::refusal_status(&error),
                        crate::registration_views::refusal(error.message()),
                    ),
                }
            }
            (Method::Post, "/ledger/users/:user/expected-inflows") => {
                // The user is the path's third segment under the prefix; the
                // route matched, so it is present.
                let Some(user) = path_segment(&request.path, 2) else {
                    return Response::json(404, r#"{"error":"no such route"}"#);
                };
                let declared = match request
                    .body_as_str()
                    .map_err(|error| error.message().to_string())
                    .and_then(crate::ledger_views::InflowDeclarationBody::parse)
                {
                    Ok(declared) => declared,
                    Err(reason) => {
                        return Response::json(400, crate::registration_views::refusal(&reason));
                    }
                };
                // The user is taken from the mandate registry rather than
                // built from the path, as the eligibility route takes it: a
                // declaration is a claim on a mandate holder's book, and one
                // recorded against a user nobody enrolled would be a record
                // `/ledger/users` never shows.
                let Some(held) = platform
                    .user_ledger()
                    .mandates()
                    .keys()
                    .find(|held| held.as_str() == user)
                    .cloned()
                else {
                    return Response::json(
                        404,
                        crate::registration_views::refusal(&format!(
                            "no mandate is registered for `{user}`, and an inflow is declared \
                             against a mandate holder's book; enrol the mandate first"
                        )),
                    );
                };
                let declaration = match declared.declaration() {
                    Ok(declaration) => declaration,
                    Err(reason) => {
                        return Response::json(400, crate::registration_views::refusal(&reason));
                    }
                };
                // The operator is the authenticated principal, dated the way
                // every signature-gated route dates it: by asking, and being
                // refused, because a standing bearer token attests nobody's
                // presence. See `Principal::authentication_instant`; the
                // route is authorised in shape and refused in fact until a
                // per-person credential exists (ADR 0075, ADR 0076).
                let authenticated_at =
                    match principal.authentication_instant("declaring an expected inflow") {
                        Ok(instant) => instant,
                        Err(refusal) => {
                            return Response::json(
                                403,
                                crate::registration_views::refusal(refusal.message()),
                            );
                        }
                    };
                let operator = qip_risk_engine::autonomy::OperatorIdentity::verified(
                    principal.subject.clone(),
                    "api-bearer-token",
                    authenticated_at,
                );
                match platform.expect_inflow(&held, declaration, &operator, now) {
                    Ok(()) => {
                        // The row is read back from the ledger, not built
                        // from the request: what the operator sees is what
                        // the ledger holds, beside the sentence saying it
                        // will never be posted by this build.
                        let (status, body) = crate::ledger_views::render_fallible(
                            crate::ledger_views::inflow_row(&platform, user, now),
                        );
                        Response::json(status, body)
                    }
                    Err(error) => Response::json(
                        crate::registration_views::refusal_status(&error),
                        crate::registration_views::refusal(error.message()),
                    ),
                }
            }
            (Method::Delete, "/ledger/users/:user/expected-inflows/:reference") => {
                // The user is the third segment and the reference the fifth;
                // the route matched, so both are present.
                let (Some(user), Some(reference)) = (
                    path_segment(&request.path, 2),
                    path_segment(&request.path, 4),
                ) else {
                    return Response::json(404, r#"{"error":"no such route"}"#);
                };
                let Some(held) = platform
                    .user_ledger()
                    .mandates()
                    .keys()
                    .find(|held| held.as_str() == user)
                    .cloned()
                else {
                    return Response::json(
                        404,
                        crate::registration_views::refusal(&format!(
                            "no mandate is registered for `{user}`, so no inflow can be \
                             expected for them and none cancelled"
                        )),
                    );
                };
                // Dated as the declaration is, and refused as it is, for the
                // same reason.
                let authenticated_at =
                    match principal.authentication_instant("cancelling an expected inflow") {
                        Ok(instant) => instant,
                        Err(refusal) => {
                            return Response::json(
                                403,
                                crate::registration_views::refusal(refusal.message()),
                            );
                        }
                    };
                let operator = qip_risk_engine::autonomy::OperatorIdentity::verified(
                    principal.subject.clone(),
                    "api-bearer-token",
                    authenticated_at,
                );
                match platform.cancel_inflow(&held, reference, &operator, now) {
                    Ok(()) => {
                        let (status, body) = crate::ledger_views::render_fallible(
                            crate::ledger_views::inflow_row(&platform, user, now),
                        );
                        Response::json(status, body)
                    }
                    Err(error) => Response::json(
                        crate::registration_views::refusal_status(&error),
                        crate::registration_views::refusal(error.message()),
                    ),
                }
            }
            (Method::Get, "/ledger/commitments") => {
                let (status, body) = crate::ledger_views::render_fallible(
                    crate::ledger_views::commitments(&platform, now),
                );
                Response::json(status, body)
            }
            (Method::Get, "/ledger/private-positions") => {
                let (status, body) = crate::ledger_views::render_fallible(
                    crate::ledger_views::private_positions(&platform, now),
                );
                Response::json(status, body)
            }
            (Method::Post, "/ledger/commitments/:commitment/capital-calls") => {
                // The commitment is the path's third segment under the
                // prefix; the route matched, so it is present.
                let Some(commitment) = path_segment(&request.path, 2) else {
                    return Response::json(404, r#"{"error":"no such route"}"#);
                };
                let filed = match request
                    .body_as_str()
                    .map_err(|error| error.message().to_string())
                    .and_then(crate::ledger_views::CapitalCallBody::parse)
                {
                    Ok(filed) => filed,
                    Err(reason) => {
                        return Response::json(400, crate::registration_views::refusal(&reason));
                    }
                };
                let notice = match filed.notice() {
                    Ok(notice) => notice,
                    Err(reason) => {
                        return Response::json(400, crate::registration_views::refusal(&reason));
                    }
                };
                // The operator is the authenticated principal, dated the way
                // every signature-gated route dates it: by asking, and being
                // refused, because a standing bearer token attests nobody's
                // presence. The route is authorised in shape and refused in
                // fact until a per-person credential exists (ADR 0075, ADR
                // 0076). The commitment is not resolved here first, as the
                // inflow route resolves its user: whether the book holds
                // the commitment is the kernel's own refusal, answered 404
                // by its class, and a route that pre-checked it would be a
                // second copy of that gate.
                let authenticated_at =
                    match principal.authentication_instant("filing a capital call") {
                        Ok(instant) => instant,
                        Err(refusal) => {
                            return Response::json(
                                403,
                                crate::registration_views::refusal(refusal.message()),
                            );
                        }
                    };
                let operator = qip_risk_engine::autonomy::OperatorIdentity::verified(
                    principal.subject.clone(),
                    "api-bearer-token",
                    authenticated_at,
                );
                match platform.record_capital_call(commitment, notice, &operator, now) {
                    Ok(()) => {
                        // The row is read back from the book, not built
                        // from the request: what the operator sees is what
                        // the reserve holds, beside the sentence saying it
                        // will never be settled by this build.
                        let (status, body) = crate::ledger_views::render_fallible(
                            crate::ledger_views::commitment_row(&platform, commitment, now),
                        );
                        Response::json(status, body)
                    }
                    Err(error) => Response::json(
                        crate::registration_views::refusal_status(&error),
                        crate::registration_views::refusal(error.message()),
                    ),
                }
            }
            (Method::Delete, "/ledger/commitments/:commitment/capital-calls/:reference") => {
                // The commitment is the third segment and the reference the
                // fifth; the route matched, so both are present.
                let (Some(commitment), Some(reference)) = (
                    path_segment(&request.path, 2),
                    path_segment(&request.path, 4),
                ) else {
                    return Response::json(404, r#"{"error":"no such route"}"#);
                };
                // Dated as the filing is, and refused as it is, for the same
                // reason.
                let authenticated_at =
                    match principal.authentication_instant("withdrawing a capital call") {
                        Ok(instant) => instant,
                        Err(refusal) => {
                            return Response::json(
                                403,
                                crate::registration_views::refusal(refusal.message()),
                            );
                        }
                    };
                let operator = qip_risk_engine::autonomy::OperatorIdentity::verified(
                    principal.subject.clone(),
                    "api-bearer-token",
                    authenticated_at,
                );
                match platform.withdraw_capital_call(commitment, reference, &operator, now) {
                    Ok(()) => {
                        let (status, body) = crate::ledger_views::render_fallible(
                            crate::ledger_views::commitment_row(&platform, commitment, now),
                        );
                        Response::json(status, body)
                    }
                    Err(error) => Response::json(
                        crate::registration_views::refusal_status(&error),
                        crate::registration_views::refusal(error.message()),
                    ),
                }
            }
            (Method::Get, "/wallet") => {
                let (status, body) = crate::ledger_views::render_fallible(
                    crate::ledger_views::wallet(&platform, now),
                );
                Response::json(status, body)
            }
            (Method::Get, "/corridors") => {
                let (status, body) = crate::ledger_views::render_fallible(
                    crate::ledger_views::corridors(&platform, now),
                );
                Response::json(status, body)
            }
            (Method::Get, "/transfer-gate") => {
                let (status, body) = crate::ledger_views::render_fallible(
                    crate::ledger_views::transfer_gate(&platform, now),
                );
                Response::json(status, body)
            }
            // The viewer's list: requirement, standing, terms. The slot a
            // credential is read under is not on it — see
            // `/registrations/slots` below and the module comment in
            // `registration_views`.
            (Method::Get, "/registrations") => {
                let (status, body) = crate::ledger_views::render_fallible(
                    crate::registration_views::standings(&platform, now),
                );
                Response::json(status, body)
            }
            // The operator's list: the same rows with the deployment
            // variables and the commands that fill them.
            (Method::Get, "/registrations/slots") => {
                let (status, body) = crate::ledger_views::render_fallible(
                    crate::registration_views::registrations(&platform, now),
                );
                Response::json(status, body)
            }
            (Method::Post, "/strategies/:strategy/promotion-approvals") => {
                let Some(strategy) = path_segment(&request.path, 1) else {
                    return Response::json(404, r#"{"error":"no such route"}"#);
                };
                let body = match request
                    .body_as_str()
                    .map_err(|error| error.message().to_string())
                    .and_then(crate::registration_views::PromotionApprovalRequest::parse)
                {
                    Ok(body) => body,
                    Err(reason) => {
                        return Response::json(400, crate::registration_views::refusal(&reason));
                    }
                };
                // The approver is the authenticated principal and never the
                // body — the same rule the registration approval keeps, and
                // the one that makes this an approval rather than a claim to
                // have been approved.
                //
                // Neither `now` nor `principal.issued_at`. `now` would make
                // the kernel's freshness check compute an age of zero on
                // every call; `issued_at` made it compute the process's
                // uptime, which admitted a six-week-old copy of the token for
                // the first fifteen minutes after every restart. On the route
                // that moves capital, the honest answer is that this
                // deployment cannot date an operator identity at all.
                // The instant to date the identity at, asked for rather
                // than taken off the principal. There is none: every
                // credential this API accepts is a standing secret and a
                // standing secret attests nobody's presence, so this refuses
                // and the act does not happen. See
                // `crate::auth::Principal::authentication_instant` for why the
                // refusal is here — the credential class is the API's own
                // fact, and a kernel gate can only judge the number it is
                // handed.
                let authenticated_at =
                    match principal.authentication_instant("signing a strategy promotion") {
                        Ok(instant) => instant,
                        Err(refusal) => {
                            return Response::json(
                                403,
                                crate::registration_views::refusal(refusal.message()),
                            );
                        }
                    };
                let operator = qip_risk_engine::autonomy::OperatorIdentity::verified(
                    principal.subject.clone(),
                    "api-bearer-token",
                    authenticated_at,
                );
                match platform.approve_promotion(
                    &qip_contracts::StrategyId::new(strategy),
                    &operator,
                    &body.rationale,
                    now,
                ) {
                    Ok(entry) => match serde_json::to_string(&entry) {
                        Ok(rendered) => Response::json(200, rendered),
                        Err(error) => Response::json(
                            500,
                            crate::registration_views::refusal(&error.to_string()),
                        ),
                    },
                    Err(error) => Response::json(
                        crate::registration_views::refusal_status(&error),
                        crate::registration_views::refusal(error.message()),
                    ),
                }
            }
            (Method::Post, "/operator-challenges") => {
                let Some(presence) = self.operator_presence.as_ref() else {
                    return Response::json(
                        403,
                        crate::registration_views::refusal(crate::presence::NOT_ENROLLED),
                    );
                };
                let wanted = match request
                    .body_as_str()
                    .map_err(|error| error.message().to_string())
                    .and_then(crate::presence::ChallengeRequest::parse)
                {
                    Ok(wanted) => wanted,
                    Err(reason) => {
                        return Response::json(400, crate::registration_views::refusal(&reason));
                    }
                };
                let issued = attested_intent(&platform, &wanted.path, now).and_then(|intent| {
                    crate::presence::os_nonce().map(|nonce| {
                        let issued = presence.issue_challenge(
                            &principal.subject,
                            Method::Post.as_str(),
                            &wanted.path,
                            &wanted.body_sha256,
                            &intent,
                            nonce,
                            now,
                        );
                        crate::presence::challenge_json(&issued, &intent)
                    })
                });
                match issued {
                    Ok(body) => Response::json(200, body),
                    Err(error) => Response::json(
                        crate::registration_views::refusal_status(&error),
                        crate::registration_views::refusal(error.message()),
                    ),
                }
            }
            (Method::Post, "/capital/redemption-notices/:notice") => {
                let Some(notice) = path_segment(&request.path, 2) else {
                    return Response::json(404, r#"{"error":"no such route"}"#);
                };
                let declared = match request
                    .body_as_str()
                    .map_err(|error| error.message().to_string())
                    .and_then(crate::presence::RedemptionNoticeBody::parse)
                {
                    Ok(declared) => declared,
                    Err(reason) => {
                        return Response::json(400, crate::registration_views::refusal(&reason));
                    }
                };
                // The declarer is the enrolled person whose key verified, as
                // on the capital grant; without an assertion the bearer path
                // refuses, as every signature route has since ADR 0065.
                let (operator, _authenticated_at) =
                    if request.header(crate::presence::ASSERTION_HEADER).is_some() {
                        match self.attest(&platform, request, &principal.subject, now) {
                            Ok(approval) => (
                                crate::presence::operator_identity(&approval),
                                approval.authenticated_at(),
                            ),
                            Err(refusal) => {
                                return Response::json(
                                    403,
                                    crate::registration_views::refusal(refusal.message()),
                                );
                            }
                        }
                    } else {
                        let asked =
                            principal.authentication_instant("declaring a redemption notice");
                        let authenticated_at = match asked {
                            Ok(instant) => instant,
                            Err(refusal) => {
                                return Response::json(
                                    403,
                                    crate::registration_views::refusal(refusal.message()),
                                );
                            }
                        };
                        (
                            qip_risk_engine::autonomy::OperatorIdentity::verified(
                                principal.subject.clone(),
                                "api-bearer-token",
                                authenticated_at,
                            ),
                            authenticated_at,
                        )
                    };
                // The amount was checked to parse when the body was read;
                // a second refusal here would mean the parser moved.
                let Some(amount) = qip_core::Decimal::parse(&declared.amount) else {
                    return Response::json(
                        400,
                        crate::registration_views::refusal("`amount` is not a decimal"),
                    );
                };
                match platform.declare_redemption_notice(
                    notice,
                    amount,
                    declared.effective,
                    &operator,
                    now,
                ) {
                    Ok(notice) => match serde_json::to_string(&notice) {
                        Ok(rendered) => Response::json(200, rendered),
                        Err(error) => Response::json(
                            500,
                            crate::registration_views::refusal(&error.to_string()),
                        ),
                    },
                    Err(error) => Response::json(
                        crate::registration_views::refusal_status(&error),
                        crate::registration_views::refusal(error.message()),
                    ),
                }
            }
            (Method::Post, "/strategies/:strategy/capital-grants") => {
                let Some(strategy) = path_segment(&request.path, 1) else {
                    return Response::json(404, r#"{"error":"no such route"}"#);
                };
                // The same body screen the promotion signature uses: a
                // rationale and nothing else, so the approver cannot be sent
                // and the screen's refusal names the position rather than
                // echoing the key.
                let body = match request
                    .body_as_str()
                    .map_err(|error| error.message().to_string())
                    .and_then(crate::registration_views::PromotionApprovalRequest::parse)
                {
                    Ok(body) => body,
                    Err(reason) => {
                        return Response::json(400, crate::registration_views::refusal(&reason));
                    }
                };
                // An attested signature (ADR 0120): the signer is the
                // enrolled person whose key verified, never the bearer
                // token's role subject, and the authority is the key's
                // enrolled ceiling checked against a capital-class intent
                // for exactly the terms the allocator sizes now. A request
                // that carries no assertion falls through to the bearer
                // path below, which refuses.
                let (operator, authenticated_at) =
                    if request.header(crate::presence::ASSERTION_HEADER).is_some() {
                        match self.attest(&platform, request, &principal.subject, now) {
                            Ok(approval) => (
                                crate::presence::operator_identity(&approval),
                                approval.authenticated_at(),
                            ),
                            // 403 for every failure, as the bearer path
                            // below answers: each is a refusal to accept
                            // who is asking, not a conflict with the book.
                            Err(refusal) => {
                                return Response::json(
                                    403,
                                    crate::registration_views::refusal(refusal.message()),
                                );
                            }
                        }
                    } else {
                        // The instant the identity is dated at, asked for rather than
                        // taken off the principal, for the reason the promotion
                        // route gives: a standing bearer token attests nobody's
                        // presence, so this refuses and the grant does not happen.
                        // The same instant dates the compliance credential the
                        // kernel builds, because `ApprovalChain::grant` needs both
                        // signers fresh at the instant of issue.
                        let authenticated_at =
                            match principal.authentication_instant("signing a capital grant") {
                                Ok(instant) => instant,
                                Err(refusal) => {
                                    return Response::json(
                                        403,
                                        crate::registration_views::refusal(refusal.message()),
                                    );
                                }
                            };
                        (
                            qip_risk_engine::autonomy::OperatorIdentity::verified(
                                principal.subject.clone(),
                                "api-bearer-token",
                                authenticated_at,
                            ),
                            authenticated_at,
                        )
                    };
                match platform.issue_capital(
                    &qip_contracts::StrategyId::new(strategy),
                    &operator,
                    authenticated_at,
                    &body.rationale,
                    now,
                ) {
                    Ok(entry) => match serde_json::to_string(&entry) {
                        Ok(rendered) => Response::json(200, rendered),
                        Err(error) => Response::json(
                            500,
                            crate::registration_views::refusal(&error.to_string()),
                        ),
                    },
                    Err(error) => Response::json(
                        crate::registration_views::refusal_status(&error),
                        crate::registration_views::refusal(error.message()),
                    ),
                }
            }
            (Method::Get, "/venues/withdrawals") => {
                // The refusal this caller would get at the signature route,
                // obtained by making the same call that route makes rather
                // than by asserting what it would answer. A reader of this
                // list is the person about to sign, and ADR 0065 means the
                // signature cannot be taken; saying so here costs one call
                // and saves an operator discovering it mid-recovery.
                let reinstatement_refusal = principal
                    .authentication_instant("signing a venue reinstatement")
                    .err()
                    .map(|refusal| refusal.message().to_string());
                let (status, body) = crate::ledger_views::render_fallible(
                    crate::venue_views::withdrawals(&platform, reinstatement_refusal),
                );
                Response::json(status, body)
            }
            // ADR 0504. Read-only, and the one route whose status is the
            // answer: a Kargo promotion step reads the status before the
            // body, so a refused release is a non-2xx and a standing that
            // cannot be produced — an undeclared plane here, a poisoned lock
            // above — is one too. Nothing on this arm can turn a refusal
            // into a 200.
            (Method::Get, "/release/:plane") => {
                let Some(plane) = path_segment(&request.path, 1) else {
                    return Response::json(404, r#"{"error":"no such route"}"#);
                };
                match platform.release_standing(plane, now) {
                    Ok(standing) => {
                        let (status, decision, reason) = match &standing.decision {
                            qip_observability::aiops::ReleaseDecision::Proceed => {
                                (200, "proceed", "null".to_string())
                            }
                            qip_observability::aiops::ReleaseDecision::Refused { reason } => {
                                (409, "refused", json::string(reason))
                            }
                        };
                        Response::json(
                            status,
                            format!(
                                r#"{{"plane":{},"decision":"{decision}","reason":{reason},"observed_objectives":{},"unobserved_objectives":{}}}"#,
                                json::string(&standing.plane),
                                standing.observed,
                                standing.unobserved,
                            ),
                        )
                    }
                    Err(refusal) => Response::json(
                        404,
                        format!(r#"{{"error":{}}}"#, json::string(refusal.message())),
                    ),
                }
            }
            (Method::Post, "/venues/:venue/reinstatements") => {
                let Some(venue) = path_segment(&request.path, 1) else {
                    return Response::json(404, r#"{"error":"no such route"}"#);
                };
                let body = match request
                    .body_as_str()
                    .map_err(|error| error.message().to_string())
                    .and_then(crate::venue_views::VenueReinstatementRequest::parse)
                {
                    Ok(body) => body,
                    Err(reason) => {
                        return Response::json(400, crate::registration_views::refusal(&reason));
                    }
                };
                // The approver is the authenticated principal and never the
                // body — the rule the promotion and recalibration signatures
                // above keep, and the one that makes this an approval rather
                // than a claim to have been approved. The kernel's "two
                // distinct people" check compares this subject against the
                // one holding the first signature, so what is passed here is
                // the whole of that guarantee.
                //
                // Neither `now` nor `principal.issued_at`, for the reason
                // the promotion signature above gives: the first computes an
                // age of zero, the second computes process uptime, and on a
                // route that puts a venue the platform stopped trading at
                // back into use both are a control that reads as protection
                // and admits what it names.
                // The instant to date the identity at, asked for rather
                // than taken off the principal. There is none: every
                // credential this API accepts is a standing secret and a
                // standing secret attests nobody's presence, so this refuses
                // and the act does not happen. See
                // `crate::auth::Principal::authentication_instant` for why the
                // refusal is here — the credential class is the API's own
                // fact, and a kernel gate can only judge the number it is
                // handed.
                let authenticated_at =
                    match principal.authentication_instant("signing a venue reinstatement") {
                        Ok(instant) => instant,
                        Err(refusal) => {
                            return Response::json(
                                403,
                                crate::registration_views::refusal(refusal.message()),
                            );
                        }
                    };
                let operator = qip_risk_engine::autonomy::OperatorIdentity::verified(
                    principal.subject.clone(),
                    "api-bearer-token",
                    authenticated_at,
                );
                match platform.reinstate_venue(venue, &operator, &body.rationale, now) {
                    Ok(entry) => match crate::venue_views::rendered(&entry) {
                        Ok(rendered) => Response::json(200, rendered),
                        Err(error) => {
                            Response::json(500, crate::registration_views::refusal(&error))
                        }
                    },
                    Err(error) => Response::json(
                        crate::registration_views::refusal_status(&error),
                        crate::registration_views::refusal(error.message()),
                    ),
                }
            }
            (Method::Get, "/risk/recalibrations") => {
                let (status, body) = crate::ledger_views::render_fallible(
                    crate::rule_views::recalibrations(&platform),
                );
                Response::json(status, body)
            }
            (Method::Post, "/risk/recalibrations/:rule/approvals") => {
                let Some(rule) = path_segment(&request.path, 2) else {
                    return Response::json(404, r#"{"error":"no such route"}"#);
                };
                let body = match request
                    .body_as_str()
                    .map_err(|error| error.message().to_string())
                    .and_then(crate::rule_views::RecalibrationApprovalRequest::parse)
                {
                    Ok(body) => body,
                    Err(reason) => {
                        return Response::json(400, crate::registration_views::refusal(&reason));
                    }
                };
                // The approver is the authenticated principal and never the
                // body — the rule the promotion signature above keeps, and
                // the one that makes this an approval rather than a claim to
                // have been approved.
                //
                // Neither `now` nor `principal.issued_at`, for the reason
                // the promotion signature above gives. On the route that
                // loosens a limit, a window that measured this process's
                // uptime is worse than no window: it read as fifteen minutes
                // of operator presence and was fifteen minutes of pod age.
                // The instant to date the identity at, asked for rather
                // than taken off the principal. There is none: every
                // credential this API accepts is a standing secret and a
                // standing secret attests nobody's presence, so this refuses
                // and the act does not happen. See
                // `crate::auth::Principal::authentication_instant` for why the
                // refusal is here — the credential class is the API's own
                // fact, and a kernel gate can only judge the number it is
                // handed.
                let authenticated_at =
                    match principal.authentication_instant("signing a risk recalibration") {
                        Ok(instant) => instant,
                        Err(refusal) => {
                            return Response::json(
                                403,
                                crate::registration_views::refusal(refusal.message()),
                            );
                        }
                    };
                let operator = qip_risk_engine::autonomy::OperatorIdentity::verified(
                    principal.subject.clone(),
                    "api-bearer-token",
                    authenticated_at,
                );
                match platform.approve_recalibration(rule, &operator, &body.rationale, now) {
                    Ok(entry) => match serde_json::to_string(&entry) {
                        Ok(rendered) => Response::json(200, rendered),
                        Err(error) => Response::json(
                            500,
                            crate::registration_views::refusal(&error.to_string()),
                        ),
                    },
                    Err(error) => Response::json(
                        crate::registration_views::refusal_status(&error),
                        crate::registration_views::refusal(error.message()),
                    ),
                }
            }
            (Method::Post, "/registrations/:source/approve") => {
                // The source is the path's second segment under the prefix;
                // the route matched, so it is present.
                let Some(source_id) = path_segment(&request.path, 1) else {
                    return Response::json(404, r#"{"error":"no such route"}"#);
                };
                // The body is screened before the kernel sees it, and the
                // screen never repeats what it refused: the one thing this
                // route exists to refuse is a pasted key where a variable
                // name belongs.
                let body = match request
                    .body_as_str()
                    .map_err(|error| error.message().to_string())
                    .and_then(crate::registration_views::ApprovalRequest::parse)
                {
                    Ok(body) => body,
                    Err(reason) => {
                        return Response::json(400, crate::registration_views::refusal(&reason));
                    }
                };
                // The operator is the authenticated principal, exactly as
                // clearing the kill switch establishes one; the kernel takes
                // the record's operator from this identity and from nothing
                // the body says.
                //
                // Passing `now` here once made `is_fresh(now,
                // REGISTRATION_CREDENTIAL_AGE)` compute an age of zero on
                // every call, so the kernel's fifteen-minute gate was a
                // control that could not fire — the `MaxExpectedShortfall`
                // shape the risk rules name by example. The fix was
                // `principal.issued_at`, and it was the same defect wearing a
                // different number: a standing secret's record is minted at
                // start-up, so the gate measured the pod's age. There is no
                // third number. The remedy a session older than the window
                // wants is that the operator signs in again, and this platform
                // has nowhere for them to do it.
                // The instant to date the identity at, asked for rather
                // than taken off the principal. There is none: every
                // credential this API accepts is a standing secret and a
                // standing secret attests nobody's presence, so this refuses
                // and the act does not happen. See
                // `crate::auth::Principal::authentication_instant` for why the
                // refusal is here — the credential class is the API's own
                // fact, and a kernel gate can only judge the number it is
                // handed.
                let authenticated_at =
                    match principal.authentication_instant("approving a venue registration") {
                        Ok(instant) => instant,
                        Err(refusal) => {
                            return Response::json(
                                403,
                                crate::registration_views::refusal(refusal.message()),
                            );
                        }
                    };
                let operator = qip_risk_engine::autonomy::OperatorIdentity::verified(
                    principal.subject.clone(),
                    "api-bearer-token",
                    authenticated_at,
                );
                match platform.approve_registration(
                    source_id,
                    &operator,
                    &body.terms,
                    body.secret,
                    now,
                ) {
                    Ok(record) => {
                        // The slot is the record the kernel just adopted,
                        // not the body that proposed it: one claim about
                        // which variable holds this venue's credential,
                        // taken from the side that will be replayed.
                        let connector = self.readmit_connector(
                            &mut platform,
                            source_id,
                            record.secret().variable(),
                            now,
                        );
                        let (status, body) =
                            crate::ledger_views::render(&crate::registration_views::approved(
                                &platform, source_id, now, connector,
                            ));
                        Response::json(status, body)
                    }
                    Err(error) => Response::json(
                        crate::registration_views::refusal_status(&error),
                        crate::registration_views::refusal(error.message()),
                    ),
                }
            }
            // A stream asked for through the handler rather than over a socket
            // — by a test, an embedder, or a client library that buffers a
            // whole response before returning it. Answering with the stream's
            // contract is more use than a refusal: it names the path, the
            // media type, the topics it carries and exactly what a reconnect
            // does and does not recover.
            (Method::Get, pattern) if StreamKind::from_pattern(pattern).is_some() => {
                match StreamKind::from_pattern(pattern) {
                    Some(kind) => Response::json(200, kind.descriptor()),
                    // Unreachable: the guard above just resolved it. Answered
                    // rather than asserted, because a panic on a path that
                    // cannot be taken is still a panic in a request handler.
                    None => Response::json(404, r#"{"error":"no such stream"}"#),
                }
            }
            (Method::Post, "/cycle") => {
                // SENSE, before the loop: the feed's records go into the
                // platform and the cycle runs at the instant the feed says —
                // tape time for a tape, which is why `now` is rebound here
                // rather than read again from the wall clock. A source that
                // fails to answer is a refusal to cycle, not a cycle over
                // stale state with a note attached: every stage after SENSE
                // would otherwise reason as if it were current.
                let (now, sensed) = match self.feed.as_ref() {
                    None => (now, None),
                    Some(feed) => {
                        let Ok(mut feed) = feed.lock() else {
                            return Response::json(
                                503,
                                r#"{"error":"the feed is in an inconsistent state and is not serving"}"#,
                            );
                        };
                        if feed.is_exhausted() {
                            return Response::json(
                                409,
                                format!(
                                    r#"{{"error":{}}}"#,
                                    json::string(
                                        "the tape is spent: every period has been released, \
                                         so there is no next instant to cycle at. Restart the \
                                         process to replay it"
                                    )
                                ),
                            );
                        }
                        // The fetch is referenced between the poll and the
                        // connector's checkpoint commit, and before its
                        // records are observed: a fetch the platform refuses
                        // to reference — a source it holds no admission for
                        // — stops the cycle here with the connector unwound
                        // to where it stood, so the records are re-fetched
                        // next cycle rather than dropped past a committed
                        // cursor. The ledger is what an audit reads; a record
                        // the loop reasoned over that the ledger cannot
                        // account for is the gap §22.3 exists to close.
                        if let Some(source) = feed.admitted_source()
                            && let Err(refusal) = platform.refuse_removed_source(source.source_id())
                        {
                            return Response::json(
                                409,
                                format!(r#"{{"error":{}}}"#, json::string(refusal.message())),
                            );
                        }
                        let mut sensed = match feed.sense(now, &mut |digest| {
                            platform.reference_fetch(digest, now).map(|_| ())
                        }) {
                            Ok(sensed) => sensed,
                            Err(error) => {
                                eprintln!("qip-api: the feed did not answer: {}", error.message());
                                return Response::json(
                                    503,
                                    format!(
                                        r#"{{"error":{},"source":{}}}"#,
                                        json::string(error.message()),
                                        json::string(&feed.descriptor().name)
                                    ),
                                );
                            }
                        };
                        let released = sensed.records.len();
                        // The connector's checked evidence into the world
                        // fabric every source shares, and only the records
                        // whose claim it stood behind on to `observe`
                        // (R12-EVID-1200). Until 2026-10-24 this route never
                        // drained the evidence, so the fabric held nothing
                        // this process's connector claimed.
                        let admitted = platform.admit_world_records(
                            feed.drain_evidence(),
                            sensed.take_claimed(),
                            now,
                        );
                        let withheld = admitted.withheld;
                        // `qip-api` owns no bus, so each record's lineage is
                        // minted here at the seam where the platform learns
                        // it. The event log and the cycle's journal entry
                        // then carry a correlation id per record, where
                        // `observe` left the cycle unable to name its inputs.
                        let observed =
                            platform.observe_fresh(admitted.records, "qip-api/sense", now);
                        (
                            sensed.at,
                            Some(SenseSummary {
                                source: sensed.source,
                                at: sensed.at,
                                released,
                                withheld,
                                observed,
                                rejections: sensed.rejections,
                            }),
                        )
                    }
                };
                // The ledger's obligations at the cycle's instant, installed
                // before the cycle runs so the survival waterfall reserves
                // what the ledger holds (R12-CAPITAL-4086). A reading that
                // cannot be taken or installed is a cycle problem, and the
                // cycle runs on the last reading held.
                if let Some(reader) = &self.ledger_obligations {
                    match reader.read(now) {
                        Ok(None) => {}
                        Ok(Some(obligations)) => {
                            if let Err(error) = platform.observe_ledger_obligations(obligations) {
                                platform.note_ledger_obligations_problem(format!(
                                    "the ledger's obligations were read and not installed: {}",
                                    error.message()
                                ));
                            }
                        }
                        Err(problem) => platform.note_ledger_obligations_problem(problem),
                    }
                    // R12-LEDGER-10185 (decision 33.341): the ledger's custody
                    // halts, pulled over the same link, signed here and sent
                    // to the one cell each names, and acknowledged once
                    // carried. Platform then mesh, the order this route
                    // already takes them in below. A failure is a cycle
                    // problem exactly as a failed obligations read is.
                    if let Some(mesh) = &self.mesh {
                        match mesh.lock() {
                            Ok(mut mesh) => {
                                let carried = crate::halt_intake::carry(reader, &mut mesh, now);
                                for problem in carried.problems {
                                    platform.note_ledger_obligations_problem(problem);
                                }
                            }
                            Err(_) => platform.note_ledger_obligations_problem(
                                "custody halts not pulled: the mesh backbone lock is poisoned"
                                    .to_string(),
                            ),
                        }
                    }
                }
                let report = platform.run_cycle(now);
                // Recorded before anything that can fail below, so the page
                // shows the cycle even when the archive or the mesh does not.
                if let Some(overview) = &self.overview {
                    overview.record(&report);
                }
                // The desk's fills go to the ledger's stream on the same
                // rhythm. `ship` never blocks: it hands a batch to the
                // shipper's own thread and collects the last one's result, so
                // nothing network-bound runs under the platform lock. A
                // failure is the shipper's bookkeeping, not delivery, and is
                // said rather than allowed to fail a cycle that happened.
                if let Some(shipper) = &self.desk_shipper {
                    match shipper.lock() {
                        Ok(mut shipper) => {
                            if let Err(error) = shipper.ship(&mut *platform) {
                                eprintln!(
                                    "qip-api: the desk shipper's bookkeeping failed: {}",
                                    error.message()
                                );
                            }
                        }
                        Err(_) => eprintln!(
                            "qip-api: the desk shipper's lock is poisoned; the desk's records \
                             stay pending until a restart re-queues them"
                        ),
                    }
                }
                // The mesh backbone rides this same rhythm: drain the cell
                // deltas into the platform while its lock is held, snapshot
                // the plane's live envelopes, then release the lock before
                // any dispatch socket is touched — a retry ladder must never
                // run under the lock every other request waits on.
                //
                // The archive hand-over sits *after* the whitelist is issued
                // and *before* the lock is released, and the order is the
                // point. It used to run first, straight after the cycle, and
                // `pending_policy` below then journaled the cycle whitelist
                // into a log the archive had already read — so the record of
                // what this cycle shipped reached the store only when the
                // next cycle archived, and the last cycle's never did: this
                // process has no signal handler, and a `qip-api` stopped
                // between two cycles left its final `policy_distributed`
                // record in memory while the cell it had been sent to was
                // already acting on it. A whitelist shipped without its record
                // is a permission reproducible from nothing, which is exactly
                // what journaling it was meant to prevent.
                let (archived, mesh) = match self.mesh.as_ref() {
                    None => (self.archive_from(&platform), None),
                    Some(mesh) => match mesh.lock() {
                        Ok(mut mesh) => {
                            let drained = mesh.drain_into(&mut platform, self.cells.as_ref(), now);
                            let pending = crate::mesh::pending_capital(&platform, now);
                            // Policy is built under the same lock so its grant
                            // manifest and the dispatched grants describe one
                            // instant, and sent after it for the same reason
                            // capital is. The cycle whitelist is issued and
                            // journaled here too, under the same lock, which
                            // is why the platform is borrowed mutably.
                            let cells: Vec<String> = mesh.cells().collect();
                            let policy_pending = crate::mesh::pending_policy(
                                &mut platform,
                                cells.into_iter(),
                                mesh.regions(),
                                now,
                            );
                            let archived = self.archive_from(&platform);
                            drop(platform);
                            // Said on stderr as well as in the response: an
                            // operator asking why a desk never installs reads
                            // the answer where the policy was shipped from,
                            // whichever they reach first.
                            for line in policy_pending
                                .whitelist
                                .iter()
                                .chain(policy_pending.shares.iter())
                                .chain(policy_pending.episodic.iter())
                                .chain(policy_pending.beliefs.iter())
                                .chain(policy_pending.causal.iter())
                            {
                                eprintln!("qip-api: {line}");
                            }
                            let dispatched = mesh.dispatch(pending, now);
                            let policy = mesh.dispatch_policy(policy_pending, now);
                            (
                                archived,
                                Some(crate::mesh::exchange_json(&drained, &dispatched, &policy)),
                            )
                        }
                        Err(_) => (
                            self.archive_from(&platform),
                            Some(
                                r#"{"error":"the mesh backbone is in an inconsistent state"}"#
                                    .to_string(),
                            ),
                        ),
                    },
                };
                Response::json(
                    202,
                    cycle_report(&report, archived.as_ref(), mesh.as_deref(), sensed.as_ref()),
                )
            }
            (Method::Post, "/kill-switch") => {
                let reason = request
                    .query_param("reason")
                    .unwrap_or("halted through the API");
                platform.autonomy_mut().kill_switch_mut().trip_global(
                    now,
                    format!("api:{}", principal.subject),
                    reason,
                );
                // The central switch is tripped either way; the broadcast is
                // what makes the same action reach the regions, closing the
                // gap where an operator's halt stopped the centre and left
                // every cell trading. Best effort, and the counts say what
                // happened — the payload's own halted flag re-carries the
                // state for a cell that missed it.
                drop(platform);
                let broadcast = self.mesh.as_ref().and_then(|mesh| {
                    let mut mesh = mesh.lock().ok()?;
                    Some(mesh.broadcast_halt(reason, now))
                });
                let broadcast_json = broadcast
                    .and_then(|summary| serde_json::to_string(&summary).ok())
                    .unwrap_or_else(|| "null".to_string());
                Response::json(
                    200,
                    format!(
                        r#"{{"halted":true,"by":{},"reason":{},"broadcast":{}}}"#,
                        json::string(&principal.subject),
                        json::string(reason),
                        broadcast_json
                    ),
                )
            }
            (Method::Delete, "/kill-switch") => {
                // Clearing a halt needs an operator identity, which the
                // Operator role on this route establishes — and an
                // authentication instant, which nothing in this deployment
                // establishes. An identity stamped `now` is fresh by
                // construction and answers zero forever; one stamped with the
                // credential record's minting instant answers the process's
                // uptime. `KillSwitch::clear_global` holds a fifteen-minute
                // window and it is entitled to a number that means something,
                // so it is handed none and the halt stands.
                // The instant to date the identity at, asked for rather
                // than taken off the principal. There is none: every
                // credential this API accepts is a standing secret and a
                // standing secret attests nobody's presence, so this refuses
                // and the act does not happen. See
                // `crate::auth::Principal::authentication_instant` for why the
                // refusal is here — the credential class is the API's own
                // fact, and a kernel gate can only judge the number it is
                // handed.
                let authenticated_at =
                    match principal.authentication_instant("clearing the kill switch") {
                        Ok(instant) => instant,
                        Err(refusal) => {
                            return Response::json(
                                403,
                                crate::registration_views::refusal(refusal.message()),
                            );
                        }
                    };
                let operator = qip_risk_engine::autonomy::OperatorIdentity::verified(
                    principal.subject.clone(),
                    "api-bearer-token",
                    authenticated_at,
                );
                match platform
                    .autonomy_mut()
                    .kill_switch_mut()
                    .clear_global(&operator, now)
                {
                    Ok(()) => Response::json(
                        200,
                        format!(
                            r#"{{"halted":false,"cleared_by":{}}}"#,
                            json::string(&principal.subject)
                        ),
                    ),
                    Err(error) => Response::json(
                        409,
                        format!(r#"{{"error":{}}}"#, json::string(error.message())),
                    ),
                }
            }
            _ => Response::json(404, r#"{"error":"no such route"}"#),
        }
    }
}

impl Handler for Api {
    fn handle(&self, request: &Request) -> Response {
        // Discovery is unauthenticated on purpose: a client needs to know the
        // API version before it can present a credential correctly, and the
        // route table is not a secret.
        if request.method == Method::Get && request.path == DISCOVERY_PATH {
            return Response::json(200, discovery());
        }
        // The same information in a form a generated client can read. Served
        // rather than checked in, so it is derived from `ROUTES` at the moment
        // it is asked for and cannot drift from the table the way a committed
        // file would. Unauthenticated for the same reason discovery is.
        if request.method == Method::Get && request.path == OPENAPI_PATH {
            return Response::json(200, crate::openapi::document());
        }

        let Some(route) = Api::route_for(request.method, &request.path) else {
            // A path that exists under a different method gets a 405 rather
            // than a 404, since hiding that would only confuse a legitimate
            // client without hiding anything from anyone else.
            let exists_under_another_method = ROUTES.iter().any(|candidate| {
                request
                    .path
                    .strip_prefix(VERSION_PREFIX)
                    .is_some_and(|suffix| matches_pattern(candidate.pattern, suffix))
            });
            return if exists_under_another_method {
                Response::json(405, r#"{"error":"that method is not allowed here"}"#)
            } else {
                Response::json(404, r#"{"error":"no such route"}"#)
            };
        };

        match self.admit(request, route) {
            Ok(principal) => self.dispatch(request, &principal, route),
            Err(refusal) => refusal,
        }
    }

    fn stream(&self, request: &Request) -> StreamDecision {
        // Streams are read-only and live under one prefix. Anything else is
        // not a stream request and is answered the ordinary way.
        if request.method != Method::Get {
            return StreamDecision::NotAStream;
        }
        let Some(suffix) = request.path.strip_prefix(VERSION_PREFIX) else {
            return StreamDecision::NotAStream;
        };
        let Some(kind) = StreamKind::from_pattern(suffix) else {
            return StreamDecision::NotAStream;
        };
        let Some(route) = Api::route_for(Method::Get, &request.path) else {
            return StreamDecision::NotAStream;
        };

        // The same ladder every other route goes through, run once. A refusal
        // is returned as a response rather than as "not a stream", because the
        // head of an accepted stream is a 200 that cannot be withdrawn once
        // written.
        let principal = match self.admit(request, route) {
            Ok(principal) => principal,
            Err(refusal) => return StreamDecision::Refused(refusal),
        };
        let _ = principal;

        let source: Box<dyn EventSource> = match kind {
            StreamKind::Health => Box::new(PlatformHealth::new(
                self.platform.clone(),
                self.cells.clone(),
                self.pulse.clone(),
                self.clock.clone(),
            )),
            log_backed => Box::new(LoggedEvents::new(
                self.platform.clone(),
                log_backed.topics(),
                self.stream_limits.backlog,
            )),
        };
        StreamDecision::Accepted(Box::new(EventStream::open(
            kind,
            source,
            self.clock.clone(),
            self.stream_limits,
            request.header(LAST_EVENT_ID),
        )))
    }
}

/// The instrument a redemption notice's attested intent names: the ladder it
/// places an outflow on, not a tradable instrument.
const REDEMPTION_NOTICE_INSTRUMENT: &str = "liquidity-ladder";

/// The capital-class intent an attested act at `path` is for, with the
/// terms the allocator sizes now (ADR 0120; R12-GOV-6125).
///
/// The opportunity is the capital request's subject, `capital:<strategy>@<cell>`
/// — the same spelling `ApprovalChain::grant_attested` derives — so the
/// authenticator signs the cell the grant will be issued at, and an
/// assertion over terms the allocator has since moved is refused. Every path
/// this does not name is refused: an attested act is an enumerated thing.
fn attested_intent(
    platform: &Platform,
    path: &str,
    now: Timestamp,
) -> qip_core::error::Result<qip_contracts::action::ActionIntent> {
    // The full path, prefix included, because that is the string the act's
    // request carries and the challenge's MAC is checked against.
    let segments: Vec<&str> = path
        .strip_prefix(VERSION_PREFIX)
        .unwrap_or("")
        .trim_start_matches('/')
        .split('/')
        .collect();
    if let ["capital", "redemption-notices", notice] = segments.as_slice() {
        // The notice's id is the opportunity; its amount and date are bound
        // by the challenge's MAC over the exact body.
        return match qip_contracts::action::ExecutableScope::new([
            REDEMPTION_NOTICE_INSTRUMENT.to_string()
        ])
        .route_with_class(
            &format!("redemption:{notice}"),
            REDEMPTION_NOTICE_INSTRUMENT,
            qip_contracts::action::ActionClass::Capital,
        ) {
            qip_contracts::action::Routed::Executable(intent) => Ok(intent),
            qip_contracts::action::Routed::Shadow(_) => Err(qip_core::error::Error::denied(
                "the redemption notice produced no executable intent",
            )),
        };
    }
    let ["strategies", strategy, "capital-grants"] = segments.as_slice() else {
        return Err(qip_core::error::Error::invalid(format!(
            "`{path}` is not an act that takes an attested approval; only \
             {VERSION_PREFIX}/strategies/<strategy>/capital-grants and \
             {VERSION_PREFIX}/capital/redemption-notices/<notice> do"
        )));
    };
    let (_, subject) =
        platform.capital_grant_terms(&qip_contracts::StrategyId::new(*strategy), now)?;
    match qip_contracts::action::ExecutableScope::new([strategy.to_string()]).route_with_class(
        &subject,
        strategy,
        qip_contracts::action::ActionClass::Capital,
    ) {
        qip_contracts::action::Routed::Executable(intent) => Ok(intent),
        qip_contracts::action::Routed::Shadow(_) => Err(qip_core::error::Error::denied(
            "the capital request produced no executable intent",
        )),
    }
}

/// The `index`th segment of a request path under the version prefix, for a
/// route whose pattern names a parameter there.
///
/// Read from the path the router already matched rather than parsed again
/// from the pattern, so the segment a handler acts on is the one the table
/// admitted. `None` only for a path that did not match, which the router
/// has already answered.
fn path_segment(path: &str, index: usize) -> Option<&str> {
    path.strip_prefix(VERSION_PREFIX)?
        .split('/')
        .filter(|segment| !segment.is_empty())
        .nth(index)
}

/// Whether a concrete path matches a pattern with `:name` parameters.
fn matches_pattern(pattern: &str, path: &str) -> bool {
    let pattern_parts: Vec<&str> = pattern.split('/').filter(|s| !s.is_empty()).collect();
    let path_parts: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    if pattern_parts.len() != path_parts.len() {
        return false;
    }
    pattern_parts
        .iter()
        .zip(&path_parts)
        .all(|(pattern, actual)| pattern.starts_with(':') || pattern == actual)
}

// --- response bodies --------------------------------------------------------

fn discovery() -> String {
    let routes: Vec<String> = ROUTES
        .iter()
        .map(|route| {
            format!(
                r#"{{"method":{},"path":{},"role":{},"summary":{}}}"#,
                json::string(route.method.as_str()),
                json::string(&format!("{VERSION_PREFIX}{}", route.pattern)),
                json::string(route.required_role.as_str()),
                json::string(route.summary)
            )
        })
        .collect();
    format!(r#"{{"version":"v1","routes":[{}]}}"#, routes.join(","))
}

fn health(platform: &Platform) -> String {
    let halted = platform.autonomy().kill_switch().is_globally_tripped();
    // A book that disagrees with the venue is reported here as well as on
    // `/orders`, because this is the endpoint a monitor polls and that
    // disagreement is the one condition under which none of the platform's own
    // numbers should be believed.
    let breaks = platform.orders().reconciliation_breaks().len();
    let status = if halted {
        "halted"
    } else if breaks > 0 {
        "reconciliation-break"
    } else {
        "ok"
    };
    format!(
        r#"{{"status":{},"halted":{},"autonomy":{},"live_capable":{},"reconciliation_breaks":{}}}"#,
        json::string(status),
        halted,
        json::string(platform.autonomy().level().as_str()),
        platform.is_live_capable(),
        breaks
    )
}

/// The platform's state, and how much of it is being kept.
///
/// `events` counts what this process holds in memory and `archived` counts what
/// survives it. Both are reported because they answer different questions and
/// the first one alone is the misleading half: an operator reading a healthy
/// event count has no way to tell it from a deployment that is keeping none of
/// it. `archived` is `null` when nothing is configured, rather than zero — a
/// zero would read as "configured and empty".
fn status(platform: &Platform, archive: Option<&ChainArchive>, mesh: Option<&str>) -> String {
    let switch = platform.autonomy().kill_switch();
    format!(
        r#"{{"autonomy":{},"configured_autonomy":{},"ceiling":{},"live_capable":{},"halted":{},"halted_scopes":[{}],"cycles":{},"events":{},"archived":{},"mesh":{}}}"#,
        json::string(platform.autonomy().level().as_str()),
        json::string(platform.autonomy().configured_level().as_str()),
        json::string(platform.autonomy().ceiling().as_str()),
        platform.is_live_capable(),
        switch.is_globally_tripped(),
        switch
            .halted_scopes()
            .iter()
            .map(|scope| json::string(scope))
            .collect::<Vec<_>>()
            .join(","),
        platform.cycle_count(),
        platform.event_log().len(),
        match archive {
            Some(archive) => archive.records_archived().to_string(),
            None => "null".to_string(),
        },
        // The status page states the truth about the backbone either way: a
        // served mesh reports its counters, and an unserved one says the
        // deltas have nowhere to land rather than saying nothing.
        match mesh {
            Some(mesh) => mesh.to_string(),
            None => r#"{"served":false}"#.to_string(),
        }
    )
}

/// The console's counts, counted from the platform's state.
///
/// Kept as it was, and deliberately not merged with [`scrape`]. This answers
/// "how big is the book right now" for a person reading a page; that answers
/// "what has this process done since it started" for a scrape. The two are
/// different questions and the second cannot be derived from the first — a
/// refusal that happened and was then superseded is gone from the state and
/// permanent in the counter.
fn metrics(platform: &Platform) -> String {
    format!(
        r#"{{"cycles":{},"events_logged":{},"opportunities_queued":{},"proposals":{},"orders":{},"fills":{},"refusals":{},"live_fills":{}}}"#,
        platform.cycle_count(),
        platform.event_log().len(),
        platform.queue().len(),
        platform.proposals().len(),
        platform.orders().orders().count(),
        platform.orders().fills().len(),
        platform.orders().refusals().len(),
        platform.orders().has_live_fills()
    )
}

/// What the platform actually recorded, in Prometheus text exposition.
///
/// This endpoint used to serve the same eight inferred counts as
/// [`metrics`] — a JSON object recomputed from platform state at the moment of
/// the request. It was a second claim about facts the platform already knew,
/// and the two disagreed the moment anything was superseded: an order refused
/// on cycle four and released on cycle five left `refusals` reading one, then
/// one forever, whatever happened next.
///
/// It is also why nothing could scrape this platform. A scrape needs text
/// exposition, Cloud Monitoring will not create a metric descriptor from a
/// bespoke JSON object, and the four alert policies in
/// `infrastructure/terraform/modules/observability/main.tf` are gated behind
/// `workload_metrics_exist` precisely because no descriptor by their names had
/// ever been ingested. Serving the recorded surface here is what makes a
/// descriptor possible; the scrape configuration and the flag are still
/// separate work, and neither should be turned on before a pod has been seen
/// to scrape.
///
/// Empty until the first cycle records something, and that is correct rather
/// than a gap: a scrape of a process that has done nothing should return
/// nothing, not zeroes it has no evidence for.
fn scrape(platform: &Platform) -> String {
    platform.telemetry().metrics.snapshot().to_prometheus()
}

fn governance(platform: &Platform, now: Timestamp) -> String {
    let findings = platform.review_governance(now);
    let rendered: Vec<String> = findings
        .iter()
        .map(|finding| {
            format!(
                r#"{{"severity":{},"rule":{},"detail":{},"agents":[{}]}}"#,
                json::string(match finding.severity {
                    qip_agents::governance::Severity::Error => "error",
                    qip_agents::governance::Severity::Warning => "warning",
                }),
                json::string(&finding.rule),
                json::string(&finding.detail),
                finding
                    .agents
                    .iter()
                    .map(|agent| json::string(agent))
                    .collect::<Vec<_>>()
                    .join(",")
            )
        })
        .collect();
    format!(
        r#"{{"agents":{},"findings":[{}]}}"#,
        platform.organisation().len(),
        rendered.join(",")
    )
}

fn portfolio(platform: &Platform) -> String {
    // The book is behind the desk's capability gate, so the API reports what
    // it can see without one: the counts and the risk posture. Position-level
    // detail is served through the read model, not by reaching past a control.
    format!(
        r#"{{"proposals":{},"orders":{},"fills":{},"paper_only":{}}}"#,
        platform.proposals().len(),
        platform.orders().orders().count(),
        platform.orders().fills().len(),
        !platform.orders().has_live_fills()
    )
}

/// Each held position's record (R12-ASSET-4067). The kernel builds each one
/// from the figures the platform decides with; a position whose record
/// refuses is served with the refusal, never omitted, so a holding with no
/// stated horizon or mark cannot read as a clean book.
fn portfolio_holdings(platform: &Platform, now: Timestamp) -> String {
    let rendered: Vec<String> = platform
        .position_holdings(now)
        .into_iter()
        .map(|(object, record)| match record {
            Ok(holding) => format!(
                r#"{{"object":{},"stated":true,"valuation_confidence":{},"hypothesis":{},"horizon_secs":{},"expected_exit_days":{}}}"#,
                json::string(&object),
                json::string(&holding.valuation_confidence().to_string()),
                json::string(holding.hypothesis()),
                holding.horizon().as_nanos() / 1_000_000_000,
                json::number(holding.expected_exit_days())
            ),
            Err(error) => format!(
                r#"{{"object":{},"stated":false,"refused":{}}}"#,
                json::string(&object),
                json::string(error.message())
            ),
        })
        .collect();
    format!(r#"{{"holdings":[{}]}}"#, rendered.join(","))
}

fn opportunities(platform: &Platform) -> String {
    let rendered: Vec<String> = platform
        .queue()
        .iter()
        .map(|opportunity| {
            format!(
                r#"{{"id":{},"headline":{},"score":{},"confidence":{},"detectors":[{}]}}"#,
                json::string(opportunity.opportunity_id.as_str()),
                json::string(&opportunity.headline),
                json::number(opportunity.rank.score),
                json::number(opportunity.rank.confidence),
                opportunity
                    .detectors
                    .iter()
                    .map(|detector| json::string(detector))
                    .collect::<Vec<_>>()
                    .join(",")
            )
        })
        .collect();
    format!(r#"{{"opportunities":[{}]}}"#, rendered.join(","))
}

/// The decision record behind each proposal, as the platform recorded it.
///
/// This route served six fields — id, status word, leg count, gross, turnover
/// and rationale — while the `qip_portfolio_engine::proposal::Proposal` behind
/// it carried the reason it was
/// vetoed, the control that vetoed it, the hypotheses each leg expresses and
/// the weights the sizing moved between. A console reading the old body could
/// say that a proposal was `vetoed` and could not say by what or why, so the
/// one question an operator asks of a refusal had no answer on any wire, and
/// blueprint §40.2's "why not the obvious trade?" was scored absent against a
/// platform that had already written the answer down.
///
/// Nothing here is computed. Every field is read off the proposal the DECIDE
/// stage produced; the browser is forbidden trading and risk logic
/// (`.claude/rules/domains/frontend.md`), so a term it must display apart has
/// to be projected apart here rather than divided out there.
///
/// **Where the exact and the statistical meet.** `equity`, `quantity` and
/// `reference_price` are [`qip_core::Decimal`] and are written as strings, so
/// no consumer can parse money into a float and lose a cent. The weights,
/// turnover, exposures and basis-point costs are `f64` on the proposal itself
/// — they are statistics about the book, not money — and are written as JSON
/// numbers. That is the crossing point, and it is here rather than in a
/// caller.
fn proposals(platform: &Platform) -> String {
    let rendered: Vec<String> = platform
        .proposals()
        .iter()
        .map(|proposal| {
            let legs: Vec<String> = proposal
                .legs
                .iter()
                .map(|leg| {
                    format!(
                        r#"{{"instrument":{},"side":{},"quantity":{},"reference_price":{},"notional":{},"current_weight":{},"target_weight":{},"weight_change":{},"estimated_cost_bps":{},"hypotheses":[{}]}}"#,
                        json::string(leg.object_id.as_str()),
                        json::string(leg.side.as_str()),
                        json::string(&leg.quantity.to_string()),
                        json::string(&leg.reference_price.to_string()),
                        json::string(&leg.notional().to_string()),
                        json::number(leg.current_weight),
                        json::number(leg.target_weight),
                        json::number(leg.weight_change()),
                        json::number(leg.estimated_cost_bps),
                        leg.hypotheses
                            .iter()
                            .map(|hypothesis| json::string(hypothesis))
                            .collect::<Vec<_>>()
                            .join(",")
                    )
                })
                .collect();
            format!(
                r#"{{"id":{},"status":{},"decision":{},"created_at":{},"as_of":{},"equity":{},"gross":{},"target_net":{},"turnover":{},"estimated_cost_bps":{},"rationale":{},"compromises":[{}],"checks_passed":[{}],"legs":{},"leg_detail":[{}]}}"#,
                json::string(proposal.proposal_id.as_str()),
                json::string(proposal.status().as_str()),
                proposal_decision(proposal.status()),
                json::string(&proposal.created_at.to_rfc3339()),
                json::string(&proposal.as_of.to_rfc3339()),
                json::string(&proposal.equity.to_string()),
                json::number(proposal.target_gross),
                json::number(proposal.target_net),
                json::number(proposal.turnover),
                json::number(proposal.estimated_cost_bps),
                json::string(&proposal.rationale),
                proposal
                    .compromises
                    .iter()
                    .map(|compromise| json::string(compromise))
                    .collect::<Vec<_>>()
                    .join(","),
                proposal
                    .checks_passed
                    .iter()
                    .map(|check| json::string(check))
                    .collect::<Vec<_>>()
                    .join(","),
                proposal.len(),
                legs.join(",")
            )
        })
        .collect();
    format!(r#"{{"proposals":[{}]}}"#, rendered.join(","))
}

/// The status's own detail: when it was decided, by which control, and why.
///
/// `qip_portfolio_engine::proposal::ProposalStatus` is an internally-tagged enum
/// whose every payload is a
/// string, a list of strings or a [`Timestamp`] that serialises as RFC 3339,
/// so it is written through `serde` rather than re-matched here. Re-matching
/// would put a second statement of the same shape in this file, and the two
/// would drift the first time a status gained a field — the wire would keep
/// reporting the old shape and nothing would fail.
///
/// The object carries its own `status` discriminant, equal to the sibling
/// `status` field above it. That repetition is deliberate: the flat field is
/// what every existing reader of this route already parses, and removing it
/// to tidy the body would break them to save eleven bytes.
///
/// The error arm cannot be reached by any value of this type — there is no
/// map with non-string keys and no float in it — but it is written as a
/// stated refusal rather than as `null`, because a `null` here would read to
/// a console as "this proposal was never decided", which is a claim about the
/// platform rather than about the encoder.
fn proposal_decision(status: &impl serde::Serialize) -> String {
    match serde_json::to_string(status) {
        Ok(encoded) => encoded,
        Err(error) => format!(
            r#"{{"unavailable":true,"reason":{}}}"#,
            json::string(&format!(
                "this proposal's decision could not be encoded: {error}"
            ))
        ),
    }
}

fn orders(platform: &Platform) -> String {
    let rendered: Vec<String> = platform
        .orders()
        .orders()
        .map(|order| {
            format!(
                r#"{{"id":{},"instrument":{},"side":{},"quantity":{},"state":{},"filled":{},"simulated":{}}}"#,
                json::string(order.order_id.as_str()),
                json::string(order.object_id.as_str()),
                json::string(order.side.as_str()),
                json::string(&order.quantity.to_string()),
                json::string(order.state.as_str()),
                json::string(&order.filled_quantity().to_string()),
                order.is_paper()
            )
        })
        .collect();
    let breaks: Vec<String> = platform
        .orders()
        .reconciliation_breaks()
        .iter()
        .map(|reason| json::string(reason))
        .collect();
    format!(
        r#"{{"orders":[{}],"refusals":{},"reconciliation_breaks":[{}]}}"#,
        rendered.join(","),
        platform.orders().refusals().len(),
        breaks.join(",")
    )
}

fn agents(platform: &Platform) -> String {
    let rendered: Vec<String> = platform
        .organisation()
        .roster()
        .iter()
        .map(|manifest| {
            format!(
                r#"{{"id":{},"name":{},"role":{},"owner":{},"purpose":{},"capabilities":[{}]}}"#,
                json::string(&manifest.id),
                json::string(&manifest.name),
                json::string(manifest.role.as_str()),
                json::string(&manifest.owner),
                json::string(&manifest.purpose),
                manifest
                    .capabilities
                    .iter()
                    .map(|capability| json::string(capability.as_str()))
                    .collect::<Vec<_>>()
                    .join(",")
            )
        })
        .collect();
    format!(r#"{{"agents":[{}]}}"#, rendered.join(","))
}

fn autonomy(platform: &Platform) -> String {
    let controller = platform.autonomy();
    let history: Vec<String> = controller
        .history()
        .iter()
        .map(|change| {
            format!(
                r#"{{"at":{},"from":{},"to":{},"operator":{},"reason":{}}}"#,
                change.at.as_nanos(),
                json::string(change.from.as_str()),
                json::string(change.to.as_str()),
                json::string(&change.operator),
                json::string(&change.reason)
            )
        })
        .collect();
    format!(
        r#"{{"level":{},"ceiling":{},"live":{},"history":[{}]}}"#,
        json::string(controller.level().as_str()),
        json::string(controller.ceiling().as_str()),
        controller.is_live(),
        history.join(",")
    )
}

/// What SENSE did before one cycle, for the cycle's response.
///
/// `released` is what the source handed over and `observed` is what the
/// platform took in; the two are reported separately because a record the
/// platform declined is a gap that would otherwise be invisible in a count
/// that only ever grew.
struct SenseSummary {
    source: String,
    at: Timestamp,
    released: usize,
    /// Of `released`, records whose claim the world fabric withheld, each
    /// named by its claim with the fabric's reason (R12-EVID-1200). The
    /// body carries the count under `withheld`, as before, and the names
    /// under `withheld_claims`: until 2026-11-12 it carried only the count,
    /// so a refused record was refused to nobody by name.
    withheld: Vec<qip_kernel::evidence_intake::WithheldRecord>,
    observed: usize,
    rejections: Vec<String>,
}

fn cycle_report(
    report: &qip_kernel::CycleReport,
    archived: Option<&std::result::Result<usize, String>>,
    mesh: Option<&str>,
    sensed: Option<&SenseSummary>,
) -> String {
    let stages: Vec<String> = report
        .stages
        .iter()
        .map(|outcome| {
            format!(
                r#"{{"stage":{},"ran":{},"produced":{},"detail":{},"problems":[{}]}}"#,
                json::string(outcome.stage.as_str()),
                outcome.ran,
                outcome.produced,
                json::string(&outcome.detail),
                outcome
                    .problems
                    .iter()
                    .map(|problem| json::string(problem))
                    .collect::<Vec<_>>()
                    .join(",")
            )
        })
        .collect();
    // Reported rather than omitted on failure: a caller that ran a cycle and
    // got a 202 has no other way to learn that the cycle left no durable
    // trace, and "the request succeeded" is not the same claim as "the record
    // was kept".
    let archived = match archived {
        None => r#""archived":null"#.to_string(),
        Some(Ok(count)) => format!(r#""archived":{count}"#),
        Some(Err(reason)) => format!(
            r#""archived":null,"archive_error":{}"#,
            json::string(reason)
        ),
    };
    // Absent rather than null when no mesh is configured: an absent key says
    // the process has no mesh, while `"mesh":null` would read as a mesh that
    // did nothing this cycle.
    let mesh = mesh
        .map(|exchange| format!(r#","mesh":{exchange}"#))
        .unwrap_or_default();
    // Absent for the same reason the mesh is: a process with no feed sensed
    // nothing, and `"observed":0` would read as a source that went quiet.
    let sense = sensed
        .map(|sensed| {
            format!(
                r#","sense":{{"source":{},"at":{},"released":{},"withheld":{},"withheld_claims":[{}],"observed":{},"rejected":{},"rejections":[{}]}}"#,
                json::string(&sensed.source),
                json::string(&sensed.at.to_rfc3339()),
                sensed.released,
                sensed.withheld.len(),
                sensed
                    .withheld
                    .iter()
                    .map(|record| format!(
                        r#"{{"claim":{},"reason":{}}}"#,
                        json::string(&record.claim),
                        json::string(&record.reason)
                    ))
                    .collect::<Vec<_>>()
                    .join(","),
                sensed.observed,
                sensed.rejections.len(),
                sensed
                    .rejections
                    .iter()
                    .map(|rejection| json::string(rejection))
                    .collect::<Vec<_>>()
                    .join(",")
            )
        })
        .unwrap_or_default();
    format!(
        r#"{{"cycle":{},"correlation_id":{},"halted":{},"traversed_every_stage":{},{},"stages":[{}]{}{}}}"#,
        report.cycle,
        json::string(report.correlation_id.as_str()),
        report.halted,
        report.traversed_every_stage(),
        archived,
        stages.join(","),
        mesh,
        sense
    )
}

// --- the console's read surface, as JSON ------------------------------------
//
// One function per route the operator console also renders, so anything on a
// panel can be read by something that is not a browser. They follow the rule
// the console follows and `crate::missing` exists for: where the platform
// holds nothing behind a panel, the body says which subsystem is missing and
// why, rather than returning a shape full of zeroes that a client would plot
// as a flat line.

/// The body for a surface this deployment has nothing behind.
///
/// `available` is stated rather than implied by an absent field, because a
/// client that forgot to check would otherwise read a missing key as an empty
/// collection — which is the same mistake as rendering a zero.
fn unavailable(subject: &str, reason: &str) -> String {
    format!(
        r#"{{"subject":{},"available":false,"reason":{}}}"#,
        json::string(subject),
        json::string(reason)
    )
}

/// Autonomy, halt state, cycle count, and whether the event log verifies.
fn system(platform: &Platform) -> String {
    let switch = platform.autonomy().kill_switch();
    let chain = platform.event_log().verify_chain();
    format!(
        r#"{{"autonomy":{},"ceiling":{},"live":{},"halted":{},"halted_scopes":[{}],"cycles":{},"events_logged":{},"chain_intact":{},"chain_broken_at":{}}}"#,
        json::string(platform.autonomy().level().as_str()),
        json::string(platform.autonomy().ceiling().as_str()),
        platform.autonomy().is_live(),
        switch.is_globally_tripped(),
        switch
            .halted_scopes()
            .iter()
            .map(|scope| json::string(scope))
            .collect::<Vec<_>>()
            .join(","),
        platform.cycle_count(),
        platform.event_log().len(),
        chain.is_ok(),
        // The sequence of the first broken link, or null. Null rather than a
        // sentinel sequence: zero is a record number.
        match chain {
            Ok(()) => "null".to_string(),
            Err(sequence) => sequence.to_string(),
        }
    )
}

/// Every edge cell that has reported here, its book, and how old the report is.
///
/// The aggregate the central plane holds says what the cells have; only the
/// arrival times in [`CellRegistry`] say whether it is current, so both are
/// reported together. With no cell reporting, this is an absence rather than
/// an empty book: the aggregate would show zero gross, and zero gross is what
/// a flat platform looks like too.
fn regions(platform: &Platform, cells: &CellRegistry, now: Timestamp) -> String {
    let observations = cells.observations();
    if observations.is_empty() {
        return unavailable("cells", crate::missing::NO_CELL_REPORTS);
    }
    let bound = cells.freshness_bound();
    let central = platform.central();
    let exposure = central.exposure();
    let switch = platform.autonomy().kill_switch();
    // "Dark" is the plane's derivation and never this route's own clock
    // arithmetic (ADR 0079): `stale` below is the registry's freshness
    // bound, a presentation threshold, and `dark` is the reading `issue`
    // refuses on, the share freeze reads and slot 11 ships. Rendering a
    // second derivation here would give the console and the plane two
    // answers to one question. `region_dark_after` is rendered so a reader
    // can tell "no region is dark" from "the derivation is off".
    let darkness = central.region_darkness(now);
    let rendered: Vec<String> = observations
        .iter()
        .map(|observation| {
            format!(
                r#"{{"cell":{},"region":{},"reported_at":{},"age":{},"stale":{},"dark":{},"halted":{},"positions":{},"strategies":{},"reconciliation_breaks":{},"gross":{},"net":{}}}"#,
                json::string(&observation.cell),
                json::string(&observation.region),
                json::string(&observation.at.to_rfc3339()),
                json::string(&describe_age(observation.age(now))),
                observation.is_stale(now, bound),
                !observation.region.is_empty() && darkness.contains_key(&observation.region),
                switch.is_halted(&observation.cell),
                observation.positions,
                observation.strategies,
                observation.reconciliation_breaks,
                json::string(&exposure.by_cell.gross_of(&observation.cell).to_string()),
                json::string(&exposure.by_cell.net_of(&observation.cell).to_string())
            )
        })
        .collect();
    let dark_regions: Vec<String> = darkness
        .values()
        .map(|reading| {
            format!(
                r#"{{"region":{},"last_heard_from":{},"last_heard_at":{},"dark_since":{}}}"#,
                json::string(&reading.region),
                json::string(&reading.last_heard_from),
                json::string(&reading.last_heard_at.to_rfc3339()),
                json::string(&reading.dark_since().to_rfc3339())
            )
        })
        .collect();
    let window = central.region_dark_after().map_or_else(
        || "null".to_string(),
        |window| json::string(&describe_age(window)),
    );
    format!(
        r#"{{"freshness_bound":{},"region_dark_after":{window},"dark_regions":[{}],"cells":[{}]}}"#,
        json::string(&describe_age(bound)),
        dark_regions.join(","),
        rendered.join(",")
    )
}

/// Registered strategies, their stage on the ladder, and whether they hold
/// capital.
fn strategies(platform: &Platform) -> String {
    let factory = platform.central().factory();
    let rendered: Vec<String> = factory
        .candidates()
        .map(|candidate| {
            format!(
                r#"{{"id":{},"cell":{},"venue":{},"stage":{},"holds_capital":{},"registered_at":{}}}"#,
                json::string(candidate.strategy().as_str()),
                json::string(candidate.cell()),
                json::string(candidate.venue().as_str()),
                json::string(factory.stage_of(candidate.strategy()).as_str()),
                factory.holds_capital(candidate.strategy()),
                json::string(&candidate.registered_at().to_rfc3339())
            )
        })
        .collect();
    // The factory is held in this process, so an empty list is an observed
    // zero: nothing has been registered.
    format!(r#"{{"strategies":[{}]}}"#, rendered.join(","))
}

/// What the agents spent on language models, and why there is no roster.
///
/// The platform attaches a model to the agent organisation and keeps no
/// registry of which models are attached, so there is no list of models to
/// return. What it does keep is an audit record of every agent run, which is a
/// record of use rather than a roster — reported as such, and separately from
/// the registry that does not exist.
fn models(platform: &Platform) -> String {
    // Totals since start, not sums over the records: the trail holds only
    // the most recent `AUDIT_TRAIL_CAPACITY` runs.
    let totals = platform.organisation().audit().totals();
    let (calls, tokens, cost) = (
        totals.language_model_calls,
        totals.tokens,
        totals.cost_micros,
    );
    format!(
        r#"{{"registry":{},"observed_use":{{"agent_runs":{},"model_calls":{},"tokens":{},"cost_micros":{}}}}}"#,
        unavailable("models", crate::missing::NO_MODEL_REGISTRY),
        totals.runs,
        calls,
        tokens,
        // Micros, as an integer, because that is the unit the budget is
        // charged in. Dividing it into a float here would report a spend
        // nobody recorded.
        cost
    )
}

/// Allocation bounds, issued envelopes, and outstanding recalls.
fn capital(platform: &Platform, now: Timestamp) -> String {
    let central = platform.central();
    let config = central.config();
    let envelopes: Vec<String> = central
        .factory()
        .candidates()
        .filter_map(|candidate| {
            let envelope = central.envelope(candidate.cell(), candidate.strategy())?;
            // What a cell has committed is only known if the cell said so.
            // Absent that, the field states that it was not reported: a zero
            // would read as an unused grant, which is the opposite of an
            // unknown one.
            let used = match central.utilisation(candidate.cell(), candidate.strategy()) {
                Some(utilisation) => format!(
                    r#"{{"reported":true,"gross_committed":{},"orders_sent":{}}}"#,
                    json::string(&utilisation.gross_committed.to_string()),
                    utilisation.orders_sent
                ),
                None => format!(
                    r#"{{"reported":false,"reason":{}}}"#,
                    json::string(
                        "the cell has not reported what it has committed against this envelope"
                    )
                ),
            };
            Some(format!(
                r#"{{"cell":{},"strategy":{},"gross_limit":{},"expires_at":{},"used":{}}}"#,
                json::string(candidate.cell()),
                json::string(candidate.strategy().as_str()),
                json::string(&envelope.gross_limit().to_string()),
                json::string(&envelope.expires_at().to_rfc3339()),
                used
            ))
        })
        .collect();
    let recalls: Vec<String> = central
        .recalls()
        .outstanding(now)
        .iter()
        .map(|recall| {
            format!(
                r#"{{"cell":{},"strategy":{},"reason":{},"detail":{},"issued_at":{},"acknowledge_by":{},"gross_recalled":{},"backstop_expiry":{}}}"#,
                json::string(&recall.cell),
                json::string(recall.strategy.as_str()),
                json::string(recall.reason.as_str()),
                json::string(&recall.detail),
                json::string(&recall.issued_at.to_rfc3339()),
                json::string(&recall.acknowledge_by.to_rfc3339()),
                json::string(&recall.gross_recalled.to_string()),
                // The one bound that holds without anyone being reachable: an
                // expired envelope admits nothing whatever the cell does.
                json::string(&recall.backstop_expiry.to_rfc3339())
            )
        })
        .collect();
    format!(
        r#"{{"bounds":{{"total_budget":{},"per_strategy":{},"per_cell":{},"per_venue":{}}},"envelopes":[{}],"outstanding_recalls":[{}]}}"#,
        json::string(&config.total_budget.to_string()),
        json::string(&config.per_strategy.to_string()),
        json::string(&config.per_cell.to_string()),
        json::string(&config.per_venue.to_string()),
        envelopes.join(","),
        recalls.join(",")
    )
}

/// §40.1's exploration surface: what the platform is spending to learn.
///
/// The blueprint names eight surfaces a user controls and this is the one
/// that had no route at all, so the console could not have rendered it had
/// anybody written the page: the exploration budget moves in every DECIDE
/// stage, through `qip_kernel::exploration::review`, and reached no reader
/// outside the cycle line.
///
/// Three things are deliberately not flattened.
///
/// * **Held, committed and spent are three numbers.** `held` is what the
///   reservation ledger is withholding from return-seeking capital;
///   `committed` is capital a probe still has open against it; `spend` is
///   what exploration has actually cost. Summing any two double-counts an
///   open probe, and reporting one alone answers a different question from
///   the one §40.1 asks.
/// * **The share is the desk mandate's, or it is absent.** A ledger with no
///   desk mandate has no exploration ceiling at all — `mandate_budget`
///   refuses on exactly that — so reporting a default here would be this
///   route inventing a term the capital path would refuse.
/// * **What each open probe is buying travels with it.** `learns` is
///   `ProbeKind::learns`, so a reader sees the question rather than an
///   enum token they would have to look up.
///
/// # The "what it learned" half, and why every kind is a row
///
/// §40.1's surface says "and what it learned". That is the per-kind record
/// the book keeps in `KindRecord`, reached here through
/// `qip_kernel::exploration`'s re-export of `ProbeKind` and `KindRecord` —
/// the kernel's own surface, not a shipped edge to the capital crate, which
/// `api_boundary.rs` refuses and which this handler does not take. The table
/// is walked over `ProbeKind::ALL`, **not** over the kinds the book happens
/// to hold a record for. The book only creates a record when a probe of that
/// kind opens, so a table built from its records alone would omit every kind
/// never bought, and a row missing from a table reads as a kind with nothing
/// to report rather than as a kind the platform has never asked about. A
/// kind with no record is rendered as the record the book would have
/// created for it — every counter zero — because that is what "nothing yet"
/// is in the book's own terms.
///
/// `measured_gain` is the one field that may be `null`, and `null` is not
/// `0`: `KindRecord::measured_gain` answers `None` where a kind has no probed
/// settlement to average, and a reader shown `0` there would take a question
/// nobody has asked for a question answered with nothing learned.
fn exploration(platform: &Platform) -> String {
    let desk = platform.exploration();
    let book = desk.book();
    let ledger = platform.user_ledger();
    let share = match ledger.mandate(ledger.desk()) {
        Some(mandate) => format!(
            r#"{{"declared":true,"share":{}}}"#,
            json::string(&mandate.exploration_share().to_string())
        ),
        None => unavailable(
            "exploration_share",
            "the ledger holds no desk mandate, so no exploration ceiling has been declared",
        ),
    };
    let open: Vec<String> = book
        .open()
        .map(|probe| {
            format!(
                r#"{{"id":{},"kind":{},"learns":{},"subject":{},"maximum_loss":{},"uncertainty_at_open":{},"opened_at":{},"expires_at":{}}}"#,
                json::string(&probe.id),
                json::string(probe.kind.as_str()),
                json::string(probe.kind.learns()),
                json::string(&probe.subject),
                json::string(&probe.maximum_loss.to_string()),
                // f64 → JSON number, and the only field here that is not a
                // `Decimal` rendered as a string: an uncertainty is a
                // statistic, not money.
                probe.uncertainty_at_open,
                json::string(&probe.opened_at.to_rfc3339()),
                json::string(&probe.expires_at.to_rfc3339())
            )
        })
        .collect();
    // Every kind, in the enum's declaration order, whether or not the book
    // holds a record for it. See the doc comment: a partial table is worse
    // than an absence.
    let empty = qip_kernel::exploration::KindRecord::default();
    let learned: Vec<String> = qip_kernel::exploration::ProbeKind::ALL
        .iter()
        .map(|kind| {
            let record = book.record(*kind).unwrap_or(&empty);
            format!(
                r#"{{"kind":{},"learns":{},"opened":{},"probed":{},"observed":{},"probed_gain":{},"realised_cost":{},"bound_breaches":{},"measured_gain":{}}}"#,
                json::string(kind.as_str()),
                json::string(kind.learns()),
                record.opened,
                record.probed,
                record.observed,
                // f64 → JSON number: a sum of information gains is a
                // statistic, not money. `realised_cost` beside it is a
                // `Decimal` and stays a string.
                json::number(record.probed_gain),
                json::string(&record.realised_cost.to_string()),
                record.bound_breaches,
                // `None` → `null`, never `0`: not measured is a different
                // statement from measured as nothing.
                record
                    .measured_gain()
                    .map_or_else(|| "null".to_string(), json::number)
            )
        })
        .collect();
    format!(
        r#"{{"share":{},"held":{},"committed":{},"spend":{},"open_count":{},"opened_total":{},"settled_total":{},"abandoned_total":{},"subjects_forgotten":{},"open":[{}],"learned":{{"available":true,"kinds":[{}]}}}}"#,
        share,
        json::string(&desk.held().to_string()),
        json::string(&book.committed().to_string()),
        json::string(&book.spend().to_string()),
        book.open_count(),
        book.opened_total(),
        book.settled_total(),
        book.abandoned_total(),
        book.subjects_forgotten(),
        open.join(","),
        learned.join(",")
    )
}

/// Exposure, concentration, the kill switch — and what cannot be measured here.
///
/// The exposure aggregate and the concentration findings are both built from
/// cell reports. With nothing reporting, the aggregate sums to zero and the
/// findings come back empty — which reads as a flat book with no breach in it,
/// and is indistinguishable from the truth, which is that nobody has looked.
/// So both are absences until a cell has reported, and neither is an empty
/// list.
fn risk(platform: &Platform, cells: &CellRegistry) -> String {
    let switch = platform.autonomy().kill_switch();
    let limits = platform.central().concentration_limits();
    let (exposure, concentrations) = if cells.is_empty() {
        (
            unavailable("exposure", crate::missing::NO_CELL_REPORTS),
            unavailable("concentrations", crate::missing::NO_CELL_REPORTS),
        )
    } else {
        let aggregate = platform.central().exposure();
        let buckets: Vec<String> = [
            (
                "instrument",
                &aggregate.by_instrument,
                limits.per_instrument,
            ),
            ("sector", &aggregate.by_sector, limits.per_sector),
            ("venue", &aggregate.by_venue, limits.per_venue),
            ("currency", &aggregate.by_currency, limits.per_currency),
            ("cell", &aggregate.by_cell, limits.per_cell),
        ]
        .into_iter()
        .flat_map(|(axis, view, limit)| {
            let shares = view.shares();
            view.ranked()
                .into_iter()
                .map(|(bucket, gross)| {
                    let share = shares.get(&bucket).copied().unwrap_or(0.0);
                    format!(
                        r#"{{"axis":{},"bucket":{},"gross":{},"net":{},"share":{},"limit":{},"breached":{}}}"#,
                        json::string(axis),
                        json::string(&bucket),
                        json::string(&gross.to_string()),
                        json::string(&view.net_of(&bucket).to_string()),
                        json::number(share),
                        json::number(limit),
                        share > limit
                    )
                })
                .collect::<Vec<_>>()
        })
        .collect();
        let findings: Vec<String> = aggregate
            .concentrations(&limits)
            .iter()
            .map(|finding| {
                format!(
                    r#"{{"axis":{},"bucket":{},"gross":{},"share":{},"limit":{}}}"#,
                    json::string(finding.axis),
                    json::string(&finding.bucket),
                    json::string(&finding.gross.to_string()),
                    json::number(finding.share),
                    json::number(finding.limit)
                )
            })
            .collect();
        (
            format!(r#"{{"available":true,"buckets":[{}]}}"#, buckets.join(",")),
            format!(
                r#"{{"available":true,"findings":[{}]}}"#,
                findings.join(",")
            ),
        )
    };
    format!(
        r#"{{"exposure":{},"concentrations":{},"kill_switch":{{"halted":{},"halted_scopes":[{}],"tripped_by":{},"reason":{},"clearances":{}}},"limit_utilisation":{},"tail_risk":{}}}"#,
        exposure,
        concentrations,
        switch.is_globally_tripped(),
        switch
            .halted_scopes()
            .iter()
            .map(|scope| json::string(scope))
            .collect::<Vec<_>>()
            .join(","),
        json::string(
            switch
                .global_trip()
                .map_or("", |trip| trip.tripped_by.as_str())
        ),
        json::string(switch.global_trip().map_or("", |trip| trip.reason.as_str())),
        switch.clearances().len(),
        // Two things a risk view is expected to carry that this process cannot
        // measure. Named rather than omitted: a client that finds no limits
        // would otherwise conclude there are none.
        unavailable("limits", crate::missing::NO_LIMIT_UTILISATION),
        unavailable("tail_risk", crate::missing::DESK_GATED)
    )
}

/// Every fill, and whether it came from a simulated venue.
fn fills(platform: &Platform) -> String {
    let manager = platform.orders();
    let rendered: Vec<String> = manager
        .fills()
        .into_iter()
        .map(|fill| {
            let order = manager.order(&fill.order_id);
            format!(
                r#"{{"order":{},"instrument":{},"side":{},"quantity":{},"price":{},"venue":{},"simulated":{}}}"#,
                json::string(fill.order_id.as_str()),
                json::string(
                    order.map_or("unknown", |order| order.object_id.as_str())
                ),
                json::string(order.map_or("unknown", |order| order.side.as_str())),
                json::string(&fill.quantity.to_string()),
                json::string(&fill.price.to_string()),
                json::string(&fill.venue),
                // On every row. A blotter where the reader has to work out
                // which fills were real is a blotter that will be misread.
                fill.simulated
            )
        })
        .collect();
    // The book is this process's own, so no fills is an observed zero.
    format!(
        r#"{{"fills":[{}],"any_live_fill":{}}}"#,
        rendered.join(","),
        manager.has_live_fills()
    )
}

/// What the desk's paper book realised, net of fees, from the event log.
///
/// Served to the role that already reads `/fills`, whose quantities and prices
/// determine every figure here, so nothing passes the desk's capability gate.
///
/// Two states are an absence and not a zero: no fill booked yet, and a log that
/// does not reproduce the live book. Six profit centres have no book in this
/// process and are named as unmeasured, for the same reason. Attribution to a
/// strategy or a source is still not projected, and says so on its own line.
fn profit_and_loss(platform: &Platform, now: Timestamp) -> String {
    let profit = match platform.daily_profit(now) {
        Ok(profit) if profit.fills == 0 => {
            return unavailable("pnl", crate::missing::NO_BOOKED_FILL);
        }
        Ok(profit) => profit,
        Err(why) => {
            return unavailable(
                "pnl",
                &format!(
                    "the daily report was refused, so no figure is shown: {}",
                    why.message()
                ),
            );
        }
    };
    let money = |value: qip_core::Decimal| json::string(&value.to_string());
    let window = |window: &qip_kernel::daily_profit::ScoreboardWindow| {
        let row = |label: &str, row: &qip_kernel::daily_profit::ScoreboardRow| {
            format!(
                r#"{{"centre":{},"net_profit":{},"hit_rate":{},"cost_ratio":{},"peak_capital":{},"drawdown":{}}}"#,
                json::string(label),
                money(row.net_profit),
                money(row.hit_rate),
                money(row.cost_ratio),
                money(row.capacity),
                money(row.drawdown)
            )
        };
        let mut rows = vec![row("firm", &window.firm)];
        rows.extend(profit.measured_centres.iter().filter_map(|centre| {
            window
                .centres
                .get(centre)
                .map(|found| row(centre.label(), found))
        }));
        format!(r#"{{"days":{},"rows":[{}]}}"#, window.days, rows.join(","))
    };
    let unmeasured: Vec<String> = profit
        .unmeasured_centres()
        .iter()
        .map(|centre| json::string(centre.label()))
        .collect();
    format!(
        r#"{{"available":true,"settlement":"simulated","posture":"PAPER TRADING","basis":{},"day":{},"fills":{},"day_fills":{},"day_net_profit":{},"day_costs":{},"total_realised":{},"total_fees":{},"total_compute":{},"total_net_profit":{},"windows":[{},{},{}],"unmeasured_centres":[{}],"reconciled_with_book":true,"ledger_digest":{},"attribution":{}}}"#,
        json::string(qip_kernel::daily_profit::BASIS),
        json::string(&profit.report.day.to_date_string()),
        profit.fills,
        profit.day_fills,
        money(profit.report.firm_net_profit),
        money(profit.report.firm_costs),
        money(profit.total_realised),
        money(profit.total_fees),
        money(profit.total_compute),
        money(profit.total_net),
        window(&profit.scoreboard.daily),
        window(&profit.scoreboard.rolling_seven_day),
        window(&profit.scoreboard.rolling_thirty_day),
        unmeasured.join(","),
        json::string(&profit.report.ledger_digest),
        unavailable("attribution", crate::missing::NO_ATTRIBUTION),
    )
}

/// Quantum jobs, and the classical run each would be compared against.
///
/// There are no jobs to report: the compute router that submits them keeps no
/// externally readable log. What the process does know is whether a provider
/// is attached at all, which is configuration rather than a result.
fn quantum(platform: &Platform) -> String {
    format!(
        r#"{{"jobs":{},"routing":{{"provider":{},"classical_baseline":"always","note":{}}}}}"#,
        unavailable("jobs", crate::missing::NO_QUANTUM_JOBS),
        json::string(if platform.config().quantum_enabled {
            "attached (simulated)"
        } else {
            "none"
        }),
        json::string(
            "every routed problem is solved classically as well; a quantum result is never \
             reported alone"
        )
    )
}

// --- the research read surface, as JSON ---------------------------------------
//
// What REASON wrote down, what LEARN concluded about it, and what the lifecycle
// ledger recorded about each strategy. Each body is read off the platform's
// own state through its accessors; where a figure is computed here rather than
// read, the body carries the window and the cycle so the figure can be
// recomputed against the same process. Nothing below is estimated in place of
// something the platform did not measure.

/// The fewest closes an instrument must hold before its returns enter the
/// correlation matrix.
///
/// Thirty closes is twenty-nine returns, about the floor below which a
/// Pearson coefficient's standard error is as large as the coefficient. Below
/// it the instrument is listed as excluded with its count rather than
/// correlated, so a portal cannot plot a coefficient over three prints as if
/// it were one over three hundred.
pub const CORRELATION_MINIMUM_CLOSES: usize = 30;

/// Every falsifiable claim the platform holds, grouped by the instrument it is
/// about, with the calibration LEARN has computed over the resolved ones.
///
/// The working set is served whole with its bound, so a reader can tell a
/// process that has made forty claims from one that has evicted a thousand.
/// The instrument comes from the claim where one was written down and from
/// the proposition's metric otherwise — a record written before the claim
/// field existed still names the series it is settled on.
fn predictions(platform: &Platform) -> String {
    let mut by_instrument: std::collections::BTreeMap<String, Vec<String>> =
        std::collections::BTreeMap::new();
    let (mut open, mut resolved) = (0usize, 0usize);
    for prediction in platform.predictions() {
        let metric = prediction
            .proposition
            .criteria
            .metrics()
            .into_iter()
            .next()
            .unwrap_or_default();
        let instrument = prediction
            .claim
            .as_ref()
            .map(|claim| claim.subject.clone())
            .or_else(|| {
                metric
                    .split_once(':')
                    .map(|(_, subject)| subject.to_string())
            })
            .unwrap_or_else(|| "unknown".to_string());
        // Direction as the claim stated it. "unstated" is a value, not a
        // default: a record with no claim carried no direction, and writing
        // "up" for it would be the platform grading itself on a call it
        // never made.
        let direction = match prediction.claim.as_ref().map(|claim| claim.direction) {
            Some(direction) if direction > 0.0 => "up",
            Some(direction) if direction < 0.0 => "down",
            _ => "unstated",
        };
        let state = match prediction.verdict.as_ref() {
            None => "open",
            Some(verdict) if !verdict.is_determined() => "undetermined",
            Some(verdict) if verdict.holds() => "held",
            Some(_) => "failed",
        };
        if prediction.is_open() {
            open += 1;
        } else {
            resolved += 1;
        }
        let horizon = prediction
            .proposition
            .resolves_at
            .since(prediction.recorded_at)
            .as_nanos()
            / 1_000_000_000;
        by_instrument.entry(instrument).or_default().push(format!(
            r#"{{"hypothesis":{},"cycle":{},"statement":{},"metric":{},"direction":{},"confidence":{},"expected_move_bps":{},"horizon_seconds":{},"made_at":{},"resolves_at":{},"state":{},"scored_at":{}}}"#,
            json::string(&prediction.hypothesis),
            prediction.cycle,
            json::string(&prediction.proposition.statement),
            json::string(&metric),
            json::string(direction),
            prediction
                .claim
                .as_ref()
                .map_or_else(|| "null".to_string(), |claim| json::number(claim.confidence)),
            prediction.claim.as_ref().map_or_else(
                || "null".to_string(),
                |claim| json::number(claim.expected_move_bps)
            ),
            horizon,
            json::string(&prediction.recorded_at.to_rfc3339()),
            json::string(&prediction.proposition.resolves_at.to_rfc3339()),
            json::string(state),
            prediction
                .scored_at
                .map_or_else(|| "null".to_string(), |at| json::string(&at.to_rfc3339())),
        ));
    }
    let instruments: Vec<String> = by_instrument
        .iter()
        .map(|(instrument, rendered)| {
            format!(
                r#"{}:{{"predictions":[{}]}}"#,
                json::string(instrument),
                rendered.join(",")
            )
        })
        .collect();
    // The calibration is an absence until a claim has resolved informatively,
    // and an absence with a reason: a Brier score of zero would read as a
    // perfectly calibrated platform rather than an ungraded one.
    let calibration = match platform.calibration() {
        None => unavailable("calibration", crate::missing::NO_CALIBRATION),
        Some(report) => format!(
            r#"{{"available":true,"evaluations_in_window":{},"material":{},"report":{}}}"#,
            platform.evaluations().len(),
            report.is_material(),
            serde_json::to_string(report).unwrap_or_else(|error| {
                format!(r#"{{"error":{}}}"#, json::string(&error.to_string()))
            })
        ),
    };
    format!(
        r#"{{"as_of_cycle":{},"window":{},"held":{},"open":{},"resolved":{},"instruments":{{{}}},"calibration":{}}}"#,
        platform.cycle_count(),
        Platform::prediction_window(),
        platform.predictions().len(),
        open,
        resolved,
        instruments.join(","),
        calibration
    )
}

/// Why there is no regime view, and what the declared stream topic is worth.
///
/// Served as a platform statement rather than left to the portal, and it
/// names the stream topic on purpose: `/stream/signals` declares
/// `regime.changed`, nothing in this composition publishes it, and a client
/// deciding whether to wait for one deserves to be told which.
fn regimes() -> String {
    format!(
        r#"{{"subject":"regimes","available":false,"reason":{},"stream_topic":{{"name":{},"declared_on":{},"published":false}}}}"#,
        json::string(crate::missing::NO_REGIME_CLASSIFIER),
        json::string(qip_events::topic::Topic::RegimeChanged.name()),
        json::string(&format!(
            "{VERSION_PREFIX}{}",
            StreamKind::Signals.pattern()
        ))
    )
}

/// Pairwise Pearson correlation of simple returns over the platform's tape.
///
/// Computed here rather than read, so everything a reader needs to recompute
/// it is in the body: the statistic, the window in closes and in returns, the
/// minimum below which an instrument is excluded, and the cycle. The window is
/// the shortest eligible series, taken from the most recent close backwards,
/// so every coefficient in one matrix is over the same number of returns.
///
/// Two refusals rather than a number. An instrument below the minimum, or
/// one with a non-positive close inside the window, is listed as excluded with
/// its count. A pair where either side's returns have zero variance has no
/// coefficient — the formula divides by that variance — and is written as
/// `null` and named under `undefined`, never as `NaN`, which is not JSON and
/// which a chart library would happily plot as zero.
fn correlation(platform: &Platform) -> String {
    let tape = platform.price_history();
    let mut excluded: Vec<String> = Vec::new();
    let mut eligible: Vec<(&String, &Vec<f64>)> = Vec::new();
    for (instrument, closes) in tape {
        if closes.len() < CORRELATION_MINIMUM_CLOSES {
            excluded.push(format!(
                r#"{{"instrument":{},"closes":{},"reason":{}}}"#,
                json::string(instrument),
                closes.len(),
                json::string(&format!(
                    "fewer than the {CORRELATION_MINIMUM_CLOSES} closes the estimate requires"
                ))
            ));
        } else {
            eligible.push((instrument, closes));
        }
    }
    let observed: Vec<String> = tape
        .iter()
        .map(|(instrument, closes)| {
            format!(
                r#"{{"instrument":{},"closes":{}}}"#,
                json::string(instrument),
                closes.len()
            )
        })
        .collect();
    if eligible.len() < 2 {
        return format!(
            r#"{{"subject":"correlation","available":false,"reason":{},"as_of_cycle":{},"minimum_closes":{},"instruments_observed":[{}]}}"#,
            json::string(crate::missing::TOO_FEW_SERIES),
            platform.cycle_count(),
            CORRELATION_MINIMUM_CLOSES,
            observed.join(",")
        );
    }
    let window = eligible
        .iter()
        .map(|(_, closes)| closes.len())
        .min()
        .unwrap_or(CORRELATION_MINIMUM_CLOSES);
    // Returns over the last `window` closes, or the reason there are none.
    // A non-positive close cannot be divided by, and skipping the step — as
    // the kernel's own return series does for a single instrument — would
    // misalign this series against every other in the matrix.
    let mut series: Vec<(&String, Vec<f64>)> = Vec::new();
    for (instrument, closes) in eligible {
        let recent = &closes[closes.len() - window..];
        if recent.iter().any(|close| *close <= 0.0) {
            excluded.push(format!(
                r#"{{"instrument":{},"closes":{},"reason":{}}}"#,
                json::string(instrument),
                closes.len(),
                json::string(
                    "a non-positive close inside the window; a return cannot be taken from it"
                )
            ));
            continue;
        }
        let returns: Vec<f64> = recent
            .windows(2)
            .map(|pair| (pair[1] - pair[0]) / pair[0])
            .collect();
        series.push((instrument, returns));
    }
    if series.len() < 2 {
        return format!(
            r#"{{"subject":"correlation","available":false,"reason":{},"as_of_cycle":{},"minimum_closes":{},"instruments_observed":[{}],"excluded":[{}]}}"#,
            json::string(crate::missing::TOO_FEW_SERIES),
            platform.cycle_count(),
            CORRELATION_MINIMUM_CLOSES,
            observed.join(","),
            excluded.join(",")
        );
    }
    let moments: Vec<(f64, f64)> = series
        .iter()
        .map(|(_, returns)| {
            let n = returns.len() as f64;
            let mean = returns.iter().sum::<f64>() / n;
            let deviation = (returns.iter().map(|r| (r - mean).powi(2)).sum::<f64>() / n).sqrt();
            (mean, deviation)
        })
        .collect();
    let mut undefined: Vec<String> = Vec::new();
    let rows: Vec<String> = series
        .iter()
        .enumerate()
        .map(|(i, (a, returns_a))| {
            let cells: Vec<String> = series
                .iter()
                .enumerate()
                .map(|(j, (b, returns_b))| {
                    let (mean_a, sd_a) = moments[i];
                    let (mean_b, sd_b) = moments[j];
                    let coefficient = if sd_a <= 0.0 || sd_b <= 0.0 {
                        if i <= j {
                            undefined.push(format!(
                                r#"{{"a":{},"b":{},"reason":"zero return variance inside the window on at least one side"}}"#,
                                json::string(a),
                                json::string(b)
                            ));
                        }
                        "null".to_string()
                    } else if i == j {
                        // The identity, stated exactly. Computing it would
                        // print 0.9999999999999998 for some series and a
                        // reader would wonder what the platform was unsure of.
                        json::number(1.0)
                    } else {
                        let n = returns_a.len() as f64;
                        let covariance = returns_a
                            .iter()
                            .zip(returns_b)
                            .map(|(ra, rb)| (ra - mean_a) * (rb - mean_b))
                            .sum::<f64>()
                            / n;
                        json::number(covariance / (sd_a * sd_b))
                    };
                    format!("{}:{}", json::string(b), coefficient)
                })
                .collect();
            format!("{}:{{{}}}", json::string(a), cells.join(","))
        })
        .collect();
    let instruments: Vec<String> = series
        .iter()
        .map(|(instrument, _)| json::string(instrument))
        .collect();
    format!(
        r#"{{"available":true,"as_of_cycle":{},"statistic":"pearson correlation of simple returns between consecutive closes","alignment":"by position from the most recent close backwards; the tape keeps closes without their instants, so two series are aligned by count rather than by timestamp","window_closes":{},"window_returns":{},"minimum_closes":{},"instruments":[{}],"matrix":{{{}}},"excluded":[{}],"undefined":[{}]}}"#,
        platform.cycle_count(),
        window,
        window - 1,
        CORRELATION_MINIMUM_CLOSES,
        instruments.join(","),
        rows.join(","),
        excluded.join(","),
        undefined.join(",")
    )
}

/// Per strategy: the holdout evidence submitted, the trial account it was
/// charged under, the band its holdout admission produced, and every move the
/// ledger recorded with the gate findings that admitted it.
///
/// Nothing here is recomputed. The holdout Sharpe is the band's centre — the
/// annualised figure the gate admitted on — and the deflated Sharpe is served
/// as the gate wrote it into its own finding, because the ledger keeps no
/// numeric copy and a second computation here would be a second claim about
/// the same evidence. No equity curve is served because none was kept.
fn backtests(platform: &Platform) -> String {
    let factory = platform.central().factory();
    let ledger = factory.ledger();
    let strategies: Vec<String> = factory
        .candidates()
        .map(|candidate| {
            let id = candidate.strategy();
            let evidence = candidate.evidence();
            let holdout = match evidence.holdout.as_ref() {
                None => r#"{"submitted":false}"#.to_string(),
                Some(holdout) => format!(
                    r#"{{"submitted":true,"observations":{},"trials_this_run":{},"periods_per_year":{},"cross_validation":{{"folds":{},"observations":{},"purged":{},"embargoed":{}}},"leakage_findings":[{}]}}"#,
                    holdout.holdout_returns.len(),
                    holdout.trials,
                    json::number(holdout.periods_per_year),
                    holdout.cross_validation.folds,
                    holdout.cross_validation.observations,
                    holdout.cross_validation.purged,
                    holdout.cross_validation.embargoed,
                    holdout
                        .leakage
                        .findings()
                        .iter()
                        .map(|finding| json::string(finding))
                        .collect::<Vec<_>>()
                        .join(",")
                ),
            };
            // The account on the submitted evidence, and the family's count on
            // the book, are two different facts and are served as two. The
            // gate charges the book directly and does not write the account
            // back onto the factory's copy of the evidence, so on the ordinary
            // path the first is absent while the second has moved — and
            // "unknown" for the first must not be read as "uncharged".
            let account = match evidence.trial_account.as_ref() {
                None => format!(
                    r#"{{"on_evidence":false,"reason":{}}}"#,
                    json::string(
                        "the submitted evidence carries no trial account of its own; the \
                         gate charges the family's trial book directly, and the lifetime \
                         count it deflated against is `family_lifetime_trials`"
                    )
                ),
                Some(account) => format!(
                    r#"{{"on_evidence":true,"lifetime":{},"this_run":{},"prior":{},"charged_at":{}}}"#,
                    account.lifetime(),
                    account.this_run(),
                    account.prior(),
                    json::string(&account.charged_at().to_rfc3339())
                ),
            };
            let family_lifetime_trials = ledger
                .trial_book()
                .and_then(|book| book.lifetime_trials(candidate.family()))
                .map_or_else(|| "null".to_string(), |count| count.to_string());
            let band = match ledger.holdout_band(id) {
                None => format!(
                    r#"{{"present":false,"reason":{}}}"#,
                    json::string(
                        "the strategy has not been admitted through the holdout gate, so no \
                         band was produced and there is no holdout Sharpe on record"
                    )
                ),
                Some(band) => format!(
                    r#"{{"present":true,"sharpe":{},"lower":{},"upper":{},"standard_error":{},"observations":{},"periods_per_year":{},"trials":{},"method":{},"as_of":{}}}"#,
                    json::number(band.centre),
                    json::number(band.lower),
                    json::number(band.upper),
                    json::number(band.standard_error),
                    band.observations,
                    json::number(band.periods_per_year),
                    band.trials,
                    json::string(&band.method.describe()),
                    json::string(&band.as_of.to_rfc3339())
                ),
            };
            let moves: Vec<String> = ledger
                .history(id)
                .iter()
                .map(|entry| {
                    let gate = match entry.outcome.as_ref() {
                        None => "null".to_string(),
                        Some(outcome) => format!(
                            r#"{{"stage":{},"passed":{},"findings":[{}]}}"#,
                            json::string(outcome.stage.as_str()),
                            outcome.passed,
                            outcome
                                .findings
                                .iter()
                                .map(|(check, passed, detail)| {
                                    format!(
                                        r#"{{"check":{},"passed":{},"detail":{}}}"#,
                                        json::string(check),
                                        passed,
                                        json::string(detail)
                                    )
                                })
                                .collect::<Vec<_>>()
                                .join(",")
                        ),
                    };
                    format!(
                        r#"{{"from":{},"to":{},"at":{},"approver":{},"rationale":{},"gate":{}}}"#,
                        json::string(entry.promotion.from.as_str()),
                        json::string(entry.promotion.to.as_str()),
                        json::string(&entry.promotion.at.to_rfc3339()),
                        entry
                            .promotion
                            .approver
                            .as_deref()
                            .map_or_else(|| "null".to_string(), json::string),
                        json::string(&entry.promotion.rationale),
                        gate
                    )
                })
                .collect();
            format!(
                r#"{{"strategy":{},"family":{},"cell":{},"venue":{},"stage":{},"registered_at":{},"holdout":{},"trial_account":{},"family_lifetime_trials":{},"holdout_band":{},"ledger":[{}]}}"#,
                json::string(id.as_str()),
                json::string(candidate.family().as_str()),
                json::string(candidate.cell()),
                json::string(candidate.venue().as_str()),
                json::string(factory.stage_of(id).as_str()),
                json::string(&candidate.registered_at().to_rfc3339()),
                holdout,
                account,
                family_lifetime_trials,
                band,
                moves.join(",")
            )
        })
        .collect();
    let trial_book = match ledger.trial_book() {
        None => r#"{"attached":false}"#.to_string(),
        Some(book) => format!(
            r#"{{"attached":true,"durable":{},"families":[{}]}}"#,
            book.is_durable(),
            book.families()
                .map(|family| {
                    format!(
                        r#"{{"family":{},"lifetime_trials":{}}}"#,
                        json::string(family.as_str()),
                        book.lifetime_trials(family)
                            .map_or_else(|| "null".to_string(), |count| count.to_string())
                    )
                })
                .collect::<Vec<_>>()
                .join(",")
        ),
    };
    // The factory is held in this process, so an empty list is an observed
    // zero: nothing has been registered.
    format!(
        r#"{{"strategies":[{}],"trial_book":{},"deflated_sharpe":{},"equity_curve":{}}}"#,
        strategies.join(","),
        trial_book,
        format_args!(
            r#"{{"available":false,"reason":{}}}"#,
            json::string(
                "the holdout gate computes the deflated Sharpe at admission and records it in \
                 its `deflated_sharpe_above_selection` finding, served under each ledger \
                 entry's gate; the ledger keeps no numeric copy and this process does not \
                 recompute one. The band's `sharpe` is the annualised holdout Sharpe the \
                 gate admitted on."
            )
        ),
        format_args!(
            r#"{{"available":false,"reason":{}}}"#,
            json::string(
                "no equity curve is kept. The ledger records returns as the evidence a gate \
                 saw and the band it produced, not a path a page could plot; a curve drawn \
                 here would be one nobody computed."
            )
        )
    )
}

#[cfg(test)]
#[allow(clippy::panic_in_result_fn)]
mod tests {
    use super::*;
    use qip_core::error::Result;
    use qip_core::{Context, Timestamp};
    use qip_financial::universe::Universe;
    use qip_kernel::config::PlatformConfig;
    use qip_observability::Telemetry;
    use qip_risk::limits::LimitSet;

    fn start() -> Timestamp {
        Timestamp::from_secs(1_760_000_000)
    }

    fn platform() -> Result<Platform> {
        let config = PlatformConfig::default();
        let (context, _clock) = Context::deterministic(start(), config.seed);
        Platform::new(
            config,
            context,
            // Not `silent()`: the metric registry inside a silent telemetry is
            // a real one — only the logger is quietened — and this test is
            // about what reaches that registry.
            Telemetry::new("qip-api-test", context_clock()),
            Universe::new(),
            LimitSet::conservative_default(),
        )
    }

    fn context_clock() -> std::sync::Arc<dyn qip_core::Clock> {
        std::sync::Arc::new(qip_core::ManualClock::new(start()))
    }

    #[test]
    fn the_scrape_surface_serves_what_the_platform_recorded_and_not_counts_computed_beside_it()
    -> Result<()> {
        let mut platform = platform()?;

        // The premise, and the defect this endpoint had: a platform that has
        // run nothing serves nothing it ran. It used to serve eight counts
        // recomputed from state, so it was never empty and never evidence of
        // anything — a scrape of a process that had done nothing looked
        // identical to a scrape of one that had. Since `78026e2` assembly
        // itself records one fact — the count of instruments the universe
        // may not trade on — and since ADR 0061 a second: every limit in the
        // boot set reads as not dormant, so a rule that never fires is a
        // zero and not an absent series. The honest state before the first
        // cycle is exactly those two gauges and no cycle series, not an
        // empty page.
        let before = scrape(&platform);
        assert!(
            before.contains("\nqip_universe_not_decision_grade 0\n"),
            "assembly records the unfit-instrument gauge, and the scrape must carry it: {before}"
        );
        assert!(
            before.contains("\nqip_rule_dormant{rule=\"order-notional\"} 0\n"),
            "assembly records every limit as not dormant, and the scrape must carry it: {before}"
        );
        assert!(
            !before.contains("qip_cycles_total"),
            "a process that has run no cycle must not serve a cycle count: {before}"
        );
        assert_eq!(
            before.matches("# TYPE ").count(),
            2,
            "before the first cycle the only series are the two assembly gauges: {before}"
        );

        platform.run_cycle(start());
        let text = scrape(&platform);
        assert!(
            text.contains("# TYPE qip_cycles_total counter"),
            "the scrape surface carries no type declaration; a scraper cannot ingest it: {text}"
        );
        assert!(
            text.contains("\nqip_cycles_total 1\n"),
            "the cycle the platform ran did not reach the scrape surface: {text}"
        );
        Ok(())
    }

    #[test]
    fn the_scrape_surface_and_the_console_counts_answer_two_different_questions() -> Result<()> {
        // Both are served, and deliberately: `/system/metrics` is how big the
        // book is now, `/metrics` is what this process has done since it
        // started. Serving the first at the second's path is what made this
        // platform unscrapeable, so the test is that they are not the same
        // answer wearing two names.
        let mut platform = platform()?;
        platform.run_cycle(start());

        let console = metrics(&platform);
        let scraped = scrape(&platform);
        assert!(
            console.starts_with('{'),
            "the console surface stopped being JSON: {console}"
        );
        assert!(
            !scraped.starts_with('{'),
            "the scrape surface is JSON again: {scraped}"
        );
        assert!(
            !scraped.is_empty() && scraped != console,
            "the two surfaces returned the same body"
        );
        Ok(())
    }

    #[test]
    fn the_generated_document_says_the_scrape_surface_is_text_and_the_rest_is_json() {
        // A generated client told `/metrics` is JSON parses `# HELP` and
        // reports the endpoint broken — and it is the endpoint an operator
        // reaches for when they already believe something is broken.
        let document = crate::openapi::document();
        let scrape_path = format!("{VERSION_PREFIX}{SCRAPE_PATH}");
        assert!(
            document.contains(&scrape_path),
            "the scrape route is missing from the document"
        );

        // Split at the scrape path so the media type asserted is the one on
        // that operation rather than one anywhere in a document that mentions
        // both. A `contains("text/plain")` over the whole document would pass
        // however wrongly the route was described.
        let (_, after) = document
            .split_once(&format!("{}:", json::string(&scrape_path)))
            .expect("the path key is present");
        let operation = after
            .split_once("},\"/api/v1/")
            .map_or(after, |(operation, _)| operation);
        assert!(
            operation.contains("text/plain"),
            "the scrape operation is not declared as text: {operation}"
        );
        assert!(
            !operation.contains("application/json"),
            "the scrape operation is still declared as JSON: {operation}"
        );

        let (_, health) = document
            .split_once(&format!("{}:", json::string("/api/v1/health")))
            .expect("the health path is present");
        let health = health
            .split_once("},\"/api/v1/")
            .map_or(health, |(operation, _)| operation);
        assert!(
            health.contains("application/json"),
            "an ordinary route stopped being JSON: {health}"
        );
    }

    /// R12-EVID-1200, "refused by name", on `POST /cycle`'s body: each
    /// record the world fabric withheld is named under `withheld_claims`
    /// with the fabric's reason, beside the count `withheld` already
    /// carried. Until 2026-11-12 the body carried only the count. Mutation:
    /// render `withheld_claims` empty — the claim and reason are missing
    /// and the test fails.
    #[test]
    fn the_cycle_body_names_each_withheld_claim_with_the_fabrics_reason() -> Result<()> {
        let mut platform = platform()?;
        let report = platform.run_cycle(start());
        let sensed = SenseSummary {
            source: "connector:ecb".to_string(),
            at: start(),
            released: 2,
            withheld: vec![qip_kernel::evidence_intake::WithheldRecord {
                claim: "ecb-eurusd-1".to_string(),
                reason: "judged spoofed by the world fabric: \"tls\" names another host"
                    .to_string(),
            }],
            observed: 1,
            rejections: Vec::new(),
        };
        let body = cycle_report(&report, None, None, Some(&sensed));
        assert!(
            body.contains(
                r#""withheld":1,"withheld_claims":[{"claim":"ecb-eurusd-1","reason":"judged spoofed by the world fabric: \"tls\" names another host"}],"observed":1"#
            ),
            "the body does not name the withheld claim and its reason: {body}"
        );
        Ok(())
    }
}
