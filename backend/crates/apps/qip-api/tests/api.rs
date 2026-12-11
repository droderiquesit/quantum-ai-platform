//! Tests for the HTTP surface.
//!
//! The security-relevant properties: that limits are enforced while reading
//! rather than after, that a path cannot escape its prefix, that token
//! comparison does not leak, and that the authorisation table actually gates
//! what it claims to.

// The workspace denies `panic_in_result_fn` for production code, where an
// assertion that aborts a `Result`-returning function is a bug. In a test the
// assertion is the deliverable, and `?` is what keeps the setup readable.
#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_api::auth::{Authenticator, Credential, Principal, RateLimiter, Role};
use qip_api::cells::CellRegistry;
use qip_api::console::Console;
use qip_api::http::{
    Handler, Method, Request, Response, Server, ServerLimits, normalise_path, percent_decode,
};
use qip_api::json;
use qip_api::routes::{Api, DISCOVERY_PATH, OPENAPI_PATH, ROUTES};
use qip_api::web::{Router, Web};
use qip_core::error::Result;
use qip_core::time::{Duration, Timestamp};
use qip_core::{Context, ManualClock};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::Arc;

fn now() -> Timestamp {
    Timestamp::from_secs(1_760_000_000)
}

// --- path handling ----------------------------------------------------------

#[test]
fn a_path_cannot_escape_its_prefix() {
    // Resolving `..` correctly is possible and getting it subtly wrong is the
    // classic traversal bug, so it is refused outright.
    for attempt in [
        "/api/../../etc/passwd",
        "/api/v1/../secret",
        "/..",
        "/a/b/../../..",
        // Percent-encoded, which is how the naive check gets bypassed.
        "/api/%2e%2e/secret",
        "/api/%2E%2E%2Fsecret",
    ] {
        assert!(normalise_path(attempt).is_none(), "{attempt} was accepted");
    }
}

#[test]
fn a_path_with_a_control_character_is_refused() {
    // A null byte is how a decoded path smuggles a separator past a later
    // check.
    assert!(normalise_path("/api/v1/health%00.txt").is_none());
    assert!(normalise_path("/api/v1/he%0Aalth").is_none());
}

#[test]
fn a_malformed_escape_is_refused_rather_than_passed_through() {
    assert!(percent_decode("%zz").is_none());
    assert!(percent_decode("%2").is_none());
    assert_eq!(percent_decode("%2F").as_deref(), Some("/"));
    assert_eq!(percent_decode("plain").as_deref(), Some("plain"));
}

#[test]
fn repeated_separators_collapse_so_routing_is_unambiguous() {
    assert_eq!(
        normalise_path("/api//v1///health").as_deref(),
        Some("/api/v1/health")
    );
    assert_eq!(normalise_path("/health").as_deref(), Some("/health"));
    assert!(normalise_path("relative").is_none());
}

// --- authentication ---------------------------------------------------------

fn credentials() -> Vec<Credential> {
    vec![
        Credential::from_token(
            "monitor@example.com",
            Role::Monitor,
            "monitor-token".to_string(),
            now(),
            now().saturating_add(Duration::from_days(30)),
        ),
        Credential::from_token(
            "viewer@example.com",
            Role::Viewer,
            "viewer-token".to_string(),
            now(),
            now().saturating_add(Duration::from_days(30)),
        ),
        Credential::from_token(
            "operator@example.com",
            Role::Operator,
            "operator-token".to_string(),
            now(),
            now().saturating_add(Duration::from_days(30)),
        ),
        Credential::from_token(
            "expired@example.com",
            Role::Operator,
            "expired-token".to_string(),
            now().saturating_sub(Duration::from_days(60)),
            now().saturating_sub(Duration::from_days(1)),
        ),
    ]
}

#[test]
fn a_credential_stores_only_the_hash_of_its_token() {
    // A configuration file or a memory dump containing this struct must not
    // contain a usable token.
    let credential = credentials().into_iter().next().unwrap();
    let encoded = serde_json::to_string(&credential).unwrap();
    assert!(
        !encoded.contains("monitor-token"),
        "the token survived serialisation: {encoded}"
    );
    assert_eq!(credential.token_hash.len(), 64, "a SHA-256 hex digest");
}

#[test]
fn a_valid_token_authenticates_to_its_role() -> Result<()> {
    let authenticator = Authenticator::new(credentials());
    let principal = authenticator.authenticate(Some("Bearer viewer-token"), now())?;
    assert_eq!(principal.subject, "viewer@example.com");
    assert_eq!(principal.role, Role::Viewer);
    Ok(())
}

#[test]
fn an_unrecognised_token_is_refused_without_saying_why() {
    // Telling a caller that a token is nearly right is a gift.
    let authenticator = Authenticator::new(credentials());
    let error = authenticator
        .authenticate(Some("Bearer wrong-token"), now())
        .unwrap_err();
    assert_eq!(error.message(), "the credential was not recognised");
}

#[test]
fn an_expired_credential_is_refused() {
    let authenticator = Authenticator::new(credentials());
    let error = authenticator
        .authenticate(Some("Bearer expired-token"), now())
        .unwrap_err();
    assert!(error.message().contains("expired"), "{}", error.message());
}

#[test]
fn a_missing_or_malformed_credential_is_refused() {
    let authenticator = Authenticator::new(credentials());
    assert!(authenticator.authenticate(None, now()).is_err());
    assert!(
        authenticator
            .authenticate(Some("Basic dXNlcjpwYXNz"), now())
            .unwrap_err()
            .message()
            .contains("bearer token")
    );
}

#[test]
fn roles_are_ordered_so_authority_accumulates() {
    assert!(Role::Operator.includes(Role::Viewer));
    assert!(Role::Operator.includes(Role::Monitor));
    assert!(!Role::Viewer.includes(Role::Operator));
    assert!(!Role::Monitor.includes(Role::Viewer));
    for role in every_role() {
        assert_eq!(Role::parse(role.as_str()).unwrap(), role);
        assert!(role.includes(role), "a role includes itself");
    }
}

/// Every role the API defines, kept level with the enum by an exhaustive match.
///
/// The `match` is the whole point of the helper. A role added to `Role` and not
/// added here makes this function fail to compile, so the list cannot fall
/// quietly behind the type — which is how the approver role came to exist for
/// months in an enum, in a credential loop and in four environments' secret
/// mounts while nothing checked it against the route table.
fn every_role() -> Vec<Role> {
    let all = vec![Role::Monitor, Role::Viewer, Role::Analyst, Role::Operator];
    for role in &all {
        match role {
            Role::Monitor | Role::Viewer | Role::Analyst | Role::Operator => {}
        }
    }
    all
}

#[test]
fn every_role_the_api_defines_is_required_by_at_least_one_route() {
    // The defect this refuses, which was real in this repository rather than
    // hypothetical. `Role::Approver` sat in the enum, was minted from
    // QIP_TOKEN_APPROVER at start-up, and had a Secret Manager container
    // mounted into all four environments — and
    // `grep -c 'required_role: Role::Approver' src/routes.rs` was 0. Its
    // holder could do precisely what an analyst could do. Nothing failed,
    // because the enum and the route table were never compared.
    //
    // A role no route requires is worse than an absent role: it reads on the
    // deployment as a distinct authority, an operator rotates a secret for it,
    // and a security review counts one more level of separation than exists.
    // The temptation when this fires is to hand the role a route it can just
    // about justify, which lowers whatever that route required before. Removing
    // the role is the other answer and usually the right one.
    //
    // Premise first: a route table this test could not read would make every
    // assertion below vacuous.
    assert!(
        ROUTES.len() > 10,
        "the route table holds {} rows, so it is not being read and no role \
         could be found unrequired",
        ROUTES.len()
    );
    let roles = every_role();
    assert!(
        roles.len() >= 4,
        "only {} roles were enumerated",
        roles.len()
    );

    for role in roles {
        let requiring = ROUTES
            .iter()
            .filter(|route| route.required_role == role)
            .count();
        assert!(
            requiring > 0,
            "no route requires the {} role, so the credential minted for it \
             authorises nothing: it is loaded at start-up, mounted from Secret \
             Manager into every environment, rotated by someone, and grants its \
             holder exactly what the role below it grants. Give it a route or \
             remove it — and if the only candidate route already requires a \
             higher role, removing it is the answer, because widening that \
             route to fit is weakening a live control to occupy a dead one.",
            role.as_str()
        );
    }
}

#[test]
fn a_principal_below_the_required_role_is_refused_without_naming_its_own() {
    // An unauthorised caller learning the shape of the hierarchy is a small
    // leak with no upside.
    let principal = Principal {
        subject: "viewer@example.com".to_string(),
        role: Role::Viewer,
        issued_at: now(),
    };
    let error = principal.require(Role::Operator).unwrap_err();
    assert!(error.message().contains("operator"));
    assert!(!error.message().contains("viewer"));
}
// --- what a standing secret attests -----------------------------------------

/// A phrase from the refusal, matched whole.
///
/// `contains("standing")` would also be true of half a dozen sentences on this
/// surface, and `contains("authentication")` of most of them. This is the
/// clause that names the *class* of credential, which is the finding.
const NO_PRESENCE: &str = "a standing bearer token cannot carry it";

#[test]
fn an_authenticated_principal_carries_no_authentication_instant_whatever_the_clock_says() {
    // The defect this prevents, and it shipped: `Principal` exposed
    // `issued_at`, the seven signature-gated routes passed it to
    // `OperatorIdentity::verified` as `authenticated_at`, and `qip-api`'s
    // composition root set it once — `let now = clock.now()` at the top of
    // `run` — for every credential it minted. So the fifteen-minute window on
    // every one of those routes measured the *process's uptime*. A six-week-old
    // copy of `QIP_TOKEN_OPERATOR` presented five minutes after a restart
    // computed an age of five minutes and was admitted; the operator actually
    // at the keyboard was refused from minute sixteen onwards and no amount of
    // re-authenticating helped, because there is nothing to re-authenticate
    // against.
    //
    // Both halves are asserted, because the dangerous half is the *admission*
    // and a test that only checked the refusal at some late instant would have
    // passed against the broken implementation.
    let authenticator = Authenticator::new(credentials());
    let principal = authenticator
        .authenticate(Some("Bearer operator-token"), now())
        .expect("the operator credential authenticates");

    // Premise: this is a real, authenticated principal with the operator role,
    // so what follows is about presence and not about a failed authentication.
    assert_eq!(principal.subject, "operator@example.com");
    assert!(principal.require(Role::Operator).is_ok());

    assert!(
        principal.presence().attested_at().is_none(),
        "a standing secret reported an instant at which somebody was present"
    );
    let refusal = principal
        .authentication_instant("clearing the kill switch")
        .expect_err("a standing secret has no authentication instant to give");
    assert!(
        refusal.message().contains(NO_PRESENCE),
        "the refusal does not name the credential class: {}",
        refusal.message()
    );
    assert!(
        refusal.message().contains("clearing the kill switch"),
        "the refusal does not name the act it is refusing: {}",
        refusal.message()
    );
    // A refusal names what to do instead, and here what to do instead is not
    // something the caller can do — so it says so, and says what would be
    // required of the platform.
    assert!(
        refusal
            .message()
            .contains("an interactive authentication step or a per-request proof of recency"),
        "the refusal does not name what would be required instead: {}",
        refusal.message()
    );

    // And the answer does not depend on the clock. This is the assertion that
    // fails against the implementation that shipped: authenticating at the
    // instant the credential record was minted used to yield an age of zero
    // and an admitted call, and authenticating an hour later used to yield a
    // refusal naming an age. One credential, two instants, one answer.
    let later = authenticator
        .authenticate(
            Some("Bearer operator-token"),
            now().saturating_add(Duration::from_secs(3600)),
        )
        .expect("the operator credential still authenticates an hour later");
    assert_eq!(
        later.presence().attested_at(),
        principal.presence().attested_at(),
        "an hour of uptime changed what the credential attests"
    );
    assert!(
        !refusal.message().contains(" ago"),
        "the refusal reports an age, so something is still dating this identity: {}",
        refusal.message()
    );
}

#[test]
fn no_route_dates_an_operator_identity_from_a_value_the_principal_carries() {
    // The regression guard for the defect above, at the seam a *new* route
    // would reintroduce it. `qip-acceptance/tests/security.rs` already walks
    // the first argument of every `OperatorIdentity::verified` call in
    // `routes.rs` and holds it to `principal.subject.clone()`. Nothing held
    // the third, and the third was the fabricated instant.
    //
    // The rule is that the instant must come from a binding produced by
    // `Principal::authentication_instant`, which refuses. Passing
    // `principal.issued_at` (the process's own minting instant) or `now` (an
    // age of zero) are the two wrong answers this file has now seen shipped,
    // one after the other.
    let routes = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/routes.rs"),
    )
    .expect("routes.rs is readable");

    let mut call_sites = 0usize;
    for (index, window) in routes.lines().collect::<Vec<_>>().windows(4).enumerate() {
        if !window[0].contains("OperatorIdentity::verified(") {
            continue;
        }
        call_sites += 1;
        assert_eq!(
            window[3].trim(),
            "authenticated_at,",
            "routes.rs:{}: an operator identity is dated from something other than the instant \
             `Principal::authentication_instant` returned. That is how the fifteen-minute \
             window became a measurement of process uptime: {}",
            index + 4,
            window[3]
        );
    }
    // Premise: the walk found the call sites at all. A parser that reads
    // nothing asserts nothing, and this file has the whole route table to be
    // wrong about.
    assert!(
        call_sites >= 5,
        "only {call_sites} `OperatorIdentity::verified` call sites were found in routes.rs; the \
         walk is not reaching the file it is written against"
    );

    // And the binding it insists on is produced by the refusing accessor,
    // once per call site. Without this the assertion above would be satisfied
    // by `let authenticated_at = now;`.
    assert_eq!(
        routes.matches("principal.authentication_instant(").count(),
        call_sites,
        "the number of identities built and the number of instants asked for disagree, so at \
         least one route is dating an identity from somewhere else"
    );

    // ADR 0120's one other dating site, outside the route file and pinned
    // here so that moving an identity out of `routes.rs` is not a way past
    // this walk: exactly one construction in `presence.rs`, dated by the
    // attested approval's own instant, inside a function that takes nothing
    // but the verifier's product.
    let presence = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/presence.rs"),
    )
    .expect("presence.rs is readable");
    let lines: Vec<&str> = presence.lines().collect();
    let sites: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, line)| {
            line.contains("OperatorIdentity::verified(") && !line.trim_start().starts_with("//")
        })
        .map(|(index, _)| index)
        .collect();
    assert_eq!(
        sites.len(),
        1,
        "presence.rs builds an operator identity at {sites:?}; ADR 0120 allows exactly one"
    );
    assert_eq!(
        lines.get(sites[0] + 3).map(|line| line.trim()),
        Some("approval.authenticated_at(),"),
        "presence.rs dates its operator identity from something other than the attested approval"
    );
    assert!(
        presence.contains("pub fn operator_identity(\n    approval: &AttestedApproval,\n)"),
        "presence.rs's identity builder takes something other than the verifier's product"
    );
    // Every route that builds an identity without the refusing accessor
    // goes through the attested builder, and only the two capital-class
    // routes do: the capital grant and the redemption notice.
    assert_eq!(
        routes
            .matches("crate::presence::operator_identity(")
            .count(),
        2,
        "the attested identity is reached from a route other than the capital grant and the \
         redemption notice"
    );
}

// --- the brute-force budget -------------------------------------------------
//
// These guard a defect that was real in this file, not a hypothetical one: the
// failure counter used to be keyed by subject, a subject was only known after
// a hash match, and so guessing random tokens incremented nothing. The threat
// model documented the hole. The property below is the one that was missing —
// unattributable failures are counted, and counted together.

/// The refusal a spent budget produces, matched as a whole phrase.
///
/// `contains("unrecognised")` would also be true of "the credential was not
/// recognised" under a careless edit, which is exactly the substring trap this
/// suite has been bitten by before.
const BUDGET_SPENT: &str = "too many unrecognised credentials have been presented";

#[test]
fn repeated_unrecognised_tokens_reach_the_budget_and_are_then_refused_as_a_flood() {
    let authenticator = Authenticator::new(credentials());
    let threshold = authenticator.lockout_threshold();
    assert!(threshold >= 2, "a threshold of {threshold} proves nothing");

    // The premise: every attempt short of the threshold is an ordinary
    // refusal, so the assertion below is about the threshold and not about the
    // authenticator refusing everything from the start.
    for attempt in 1..threshold {
        let error = authenticator
            .authenticate(Some(&format!("Bearer guess-{attempt}")), now())
            .unwrap_err();
        assert_eq!(
            error.message(),
            "the credential was not recognised",
            "attempt {attempt} of {threshold} was refused early"
        );
        assert_eq!(authenticator.unrecognised_attempts(now()), attempt);
    }

    let error = authenticator
        .authenticate(Some("Bearer guess-at-the-threshold"), now())
        .unwrap_err();
    assert!(
        error.message().contains(BUDGET_SPENT),
        "the budget did not fire: {}",
        error.message()
    );
    assert_eq!(authenticator.unrecognised_attempts(now()), threshold);
}

#[test]
fn a_valid_credential_authenticates_while_another_callers_budget_is_spent() -> Result<()> {
    // The asymmetry is the design. A budget that also refused valid tokens
    // would let any anonymous caller lock the desk out of the halt and
    // kill-switch routes with ten wrong guesses.
    let authenticator = Authenticator::new(credentials());
    for attempt in 0..authenticator.lockout_threshold() + 5 {
        assert!(
            authenticator
                .authenticate(Some(&format!("Bearer guess-{attempt}")), now())
                .is_err()
        );
    }
    assert_eq!(
        authenticator.unrecognised_attempts(now()),
        authenticator.lockout_threshold(),
        "the premise: the budget is spent before the operator calls"
    );

    let principal = authenticator.authenticate(Some("Bearer operator-token"), now())?;
    assert_eq!(principal.subject, "operator@example.com");
    assert_eq!(principal.role, Role::Operator);
    Ok(())
}

#[test]
fn distinct_random_tokens_share_one_budget_and_leave_no_state_behind() {
    // Keying the counter on the presented token would make every guess its own
    // first offence — the control would never fire — and would let an
    // anonymous caller allocate a map entry per guess. Both failures show up
    // here: five thousand distinct tokens must still be refused as a flood,
    // and the recorded count must stay at the threshold rather than climbing
    // with the traffic.
    let authenticator = Authenticator::new(credentials());
    let threshold = authenticator.lockout_threshold();
    let mut flooded = 0_u32;
    for attempt in 0..5_000_u32 {
        // Distinct and spread across the token space rather than sequential,
        // so a per-token map could not coincidentally collide them together.
        let token = qip_core::hash::to_hex(&qip_core::hash::sha256(
            format!("random-guess-{attempt}").as_bytes(),
        ));
        let error = authenticator
            .authenticate(Some(&format!("Bearer {token}")), now())
            .unwrap_err();
        if error.message().contains(BUDGET_SPENT) {
            flooded += 1;
        }
    }
    assert_eq!(
        flooded,
        5_000 - (threshold - 1),
        "every attempt from the threshold onwards must be refused as a flood"
    );
    assert_eq!(
        authenticator.unrecognised_attempts(now()),
        threshold,
        "the counter grew with the traffic instead of saturating"
    );
}

#[test]
fn a_successful_authentication_does_not_clear_the_budget() -> Result<()> {
    // Clearing on success is the wrong answer and was worth writing down: an
    // attacker holding any low-privilege token could reset the budget between
    // guesses, and an ordinary monitoring poll every second would reset it
    // forever, so the control could never fire. Only time clears it.
    let authenticator = Authenticator::new(credentials());
    for attempt in 0..3 {
        assert!(
            authenticator
                .authenticate(Some(&format!("Bearer guess-{attempt}")), now())
                .is_err()
        );
    }
    assert_eq!(
        authenticator.unrecognised_attempts(now()),
        3,
        "the premise: three failures are on the books"
    );

    authenticator.authenticate(Some("Bearer monitor-token"), now())?;
    assert_eq!(
        authenticator.unrecognised_attempts(now()),
        3,
        "a successful authentication wiped the guessing pressure"
    );
    Ok(())
}

#[test]
fn the_budget_starts_again_in_the_next_window() {
    // A refusal that never lifts is an outage. The window is what keeps a
    // brute-force burst from permanently refusing a caller who mistypes a
    // token afterwards.
    let authenticator = Authenticator::new(credentials());
    for attempt in 0..authenticator.lockout_threshold() {
        assert!(
            authenticator
                .authenticate(Some(&format!("Bearer guess-{attempt}")), now())
                .is_err()
        );
    }
    assert!(
        authenticator
            .authenticate(Some("Bearer another-guess"), now())
            .unwrap_err()
            .message()
            .contains(BUDGET_SPENT),
        "the premise: the budget is spent in this window"
    );

    let later = now().saturating_add(Duration::from_mins(1));
    assert_eq!(authenticator.unrecognised_attempts(later), 0);
    let error = authenticator
        .authenticate(Some("Bearer another-guess"), later)
        .unwrap_err();
    assert_eq!(error.message(), "the credential was not recognised");
}

#[test]
fn an_expired_credential_does_not_spend_the_unrecognised_budget() {
    // The two failure paths are not the same fact. An expired credential is
    // attributable and its holder has already lost access; counting it here
    // would let one stale poller keep the budget permanently spent, which is
    // an attacker disarming the control by looking like a tired client.
    let authenticator = Authenticator::new(credentials());
    for _ in 0..authenticator.lockout_threshold() + 5 {
        let error = authenticator
            .authenticate(Some("Bearer expired-token"), now())
            .unwrap_err();
        assert!(error.message().contains("expired"), "{}", error.message());
        assert!(
            !error.message().contains(BUDGET_SPENT),
            "an expired credential was treated as a guess: {}",
            error.message()
        );
    }
    assert_eq!(authenticator.unrecognised_attempts(now()), 0);
}

#[test]
fn only_a_caller_holding_a_real_token_can_tell_the_two_refusals_apart() {
    // An attacker who can distinguish "unrecognised" from "expired" learns
    // which tokens exist. The expired refusal names its subject on purpose,
    // but reaching it requires presenting a token that matched a stored hash —
    // possession of the secret itself. Nothing on the unattributable path may
    // name a subject or an expiry.
    let authenticator = Authenticator::new(credentials());
    for attempt in 0..authenticator.lockout_threshold() + 2 {
        let message = authenticator
            .authenticate(Some(&format!("Bearer guess-{attempt}")), now())
            .unwrap_err()
            .message()
            .to_string();
        for leak in ["expired", "@example.com", "monitor", "operator", "viewer"] {
            assert!(
                !message.contains(leak),
                "the refusal for an unrecognised token leaked {leak}: {message}"
            );
        }
    }
}

// --- rate limiting ----------------------------------------------------------

#[test]
fn the_rate_limiter_refuses_past_its_maximum_and_resets_after_the_window() {
    let limiter = RateLimiter::new(Duration::from_secs(60), 3);
    for i in 0..3 {
        assert!(limiter.permit("caller", now()), "request {i} was refused");
    }
    assert!(
        !limiter.permit("caller", now()),
        "the fourth must be refused"
    );

    // A different caller is unaffected: limiting per subject rather than per
    // address means one caller cannot lock out the rest.
    assert!(limiter.permit("someone-else", now()));

    // And the window resets.
    assert!(limiter.permit("caller", now().saturating_add(Duration::from_secs(61))));
}

// --- the route table --------------------------------------------------------

#[test]
fn every_route_declares_a_role_and_a_summary() {
    // The table is what a security review reads instead of the handlers.
    assert!(!ROUTES.is_empty());
    for route in ROUTES {
        assert!(route.pattern.starts_with('/'), "{}", route.pattern);
        assert!(
            !route.summary.trim().is_empty(),
            "{} has no summary",
            route.pattern
        );
    }
}

#[test]
fn mutating_routes_require_more_than_read_authority() {
    // The rule the table exists to make checkable.
    for route in ROUTES.iter().filter(|route| route.method.is_mutating()) {
        assert!(
            route.required_role.includes(Role::Analyst),
            "{} {} is mutating but only needs {}",
            route.method.as_str(),
            route.pattern,
            route.required_role.as_str()
        );
    }
}

#[test]
fn the_kill_switch_requires_an_operator_in_both_directions() {
    // Tripping and clearing are both operator actions through the API, even
    // though the switch itself lets any component trip it: a caller reaching
    // the platform over HTTP is not a component, it is a caller.
    for method in [Method::Post, Method::Delete] {
        let route = ROUTES
            .iter()
            .find(|route| route.method == method && route.pattern == "/kill-switch")
            .expect("both directions exist");
        assert_eq!(route.required_role, Role::Operator);
    }
}

#[test]
fn no_route_can_change_the_autonomy_level() {
    // Changing the autonomy level is an authenticated operator action with a
    // second approver, which a bearer token cannot establish. There is
    // deliberately no endpoint for it.
    assert!(
        !ROUTES
            .iter()
            .any(|route| route.pattern.contains("autonomy") && route.method.is_mutating()),
        "the API must not expose a way to raise autonomy"
    );
}

#[test]
fn routes_resolve_only_under_the_version_prefix() {
    assert!(Api::route_for(Method::Get, "/api/v1/health").is_some());
    assert!(Api::route_for(Method::Get, "/health").is_none());
    assert!(Api::route_for(Method::Get, "/api/v2/health").is_none());
    assert!(Api::route_for(Method::Post, "/api/v1/health").is_none());
}

// --- JSON encoding ----------------------------------------------------------

#[test]
fn json_strings_escape_what_would_break_out_of_them() {
    assert_eq!(json::string("a\"b"), "\"a\\\"b\"");
    assert_eq!(json::string("a\\b"), "\"a\\\\b\"");
    assert_eq!(json::string("a\nb"), "\"a\\nb\"");
    // A control character escaped numerically, since passing it through
    // produces JSON a strict parser rejects.
    assert_eq!(json::string("a\u{0001}b"), "\"a\\u0001b\"");
}

#[test]
fn json_numbers_that_are_not_json_numbers_become_null() {
    assert_eq!(json::number(1.5), "1.5");
    assert_eq!(json::number(f64::NAN), "null");
    assert_eq!(json::number(f64::INFINITY), "null");
}

// --- the server -------------------------------------------------------------

/// A handler that echoes what it was given, so the parsing can be checked.
#[derive(Debug)]
struct Echo;

impl Handler for Echo {
    fn handle(&self, request: &Request) -> Response {
        Response::json(
            200,
            format!(
                "{{\"method\":{},\"path\":{},\"body_len\":{},\"headers\":{}}}",
                json::string(request.method.as_str()),
                json::string(&request.path),
                request.body.len(),
                request.headers.len()
            ),
        )
    }
}

fn send(address: &str, raw: &str) -> String {
    let mut stream = TcpStream::connect(address).expect("connects");
    stream.write_all(raw.as_bytes()).expect("writes");
    stream.flush().expect("flushes");
    let mut response = String::new();
    let _ = stream.read_to_string(&mut response);
    response
}

fn serve_one(limits: ServerLimits, raw: &str) -> String {
    let server =
        Server::bind("127.0.0.1:0", Arc::new(Echo), limits).expect("binds an ephemeral port");
    let address = server.local_address().expect("has an address");
    let handle = std::thread::spawn(move || {
        let _ = server.serve_once();
    });
    let response = send(&address, raw);
    let _ = handle.join();
    response
}

#[test]
fn a_well_formed_request_is_parsed() {
    let response = serve_one(
        ServerLimits::default(),
        "GET /api/v1/health?x=1 HTTP/1.1\r\nhost: localhost\r\n\r\n",
    );
    assert!(response.starts_with("HTTP/1.1 200 OK"), "{response}");
    assert!(
        response.contains("\"path\":\"/api/v1/health\""),
        "{response}"
    );
}

#[test]
fn every_response_carries_the_security_headers() {
    let response = serve_one(
        ServerLimits::default(),
        "GET /api/v1/health HTTP/1.1\r\nhost: localhost\r\n\r\n",
    );
    for header in [
        "content-security-policy",
        "x-content-type-options: nosniff",
        "x-frame-options: DENY",
        "referrer-policy: no-referrer",
        "strict-transport-security",
    ] {
        assert!(response.contains(header), "missing {header}: {response}");
    }
    // The policy forbids script entirely, which is what makes the web UI's
    // zero-JavaScript decision enforceable rather than aspirational.
    assert!(response.contains("default-src 'none'"), "{response}");
    assert!(!response.contains("script-src"), "{response}");
}

#[test]
fn an_oversized_body_is_refused_before_it_is_buffered() {
    let limits = ServerLimits {
        max_body: 64,
        ..ServerLimits::default()
    };
    // The declared length alone is enough to refuse: the allocation never
    // happens.
    let response = serve_one(
        limits,
        "POST /api/v1/cycle HTTP/1.1\r\nhost: localhost\r\ncontent-length: 100000000\r\n\r\n",
    );
    assert!(
        response.starts_with("HTTP/1.1 413"),
        "an unbounded declared length must be refused: {response}"
    );
}

#[test]
fn an_oversized_request_line_is_refused() {
    let limits = ServerLimits {
        max_request_line: 128,
        ..ServerLimits::default()
    };
    let long = "a".repeat(500);
    let response = serve_one(
        limits,
        &format!("GET /api/v1/{long} HTTP/1.1\r\nhost: localhost\r\n\r\n"),
    );
    assert!(response.starts_with("HTTP/1.1 413"), "{response}");
}

#[test]
fn too_many_headers_are_refused() {
    // An unbounded header list is an unbounded allocation.
    let limits = ServerLimits {
        max_headers: 4,
        ..ServerLimits::default()
    };
    let headers: String = (0..50)
        .map(|i| format!("x-filler-{i}: value\r\n"))
        .collect();
    let response = serve_one(
        limits,
        &format!("GET /api/v1/health HTTP/1.1\r\n{headers}\r\n"),
    );
    assert!(response.starts_with("HTTP/1.1 413"), "{response}");
}

#[test]
fn a_malformed_request_is_refused_rather_than_guessed_at() {
    for raw in [
        "NOTAMETHOD / HTTP/1.1\r\n\r\n",
        "GET\r\n\r\n",
        "GET / HTTP/9.9\r\n\r\n",
        "GET ../etc/passwd HTTP/1.1\r\n\r\n",
    ] {
        let response = serve_one(ServerLimits::default(), raw);
        assert!(
            response.starts_with("HTTP/1.1 400"),
            "{raw:?} produced {response}"
        );
    }
}

#[test]
fn a_header_value_cannot_inject_a_second_response() {
    // CR or LF in a header value would let a caller inject headers or a whole
    // second response. The encoder is what strips it.
    let server = Server::bind(
        "127.0.0.1:0",
        Arc::new(|_: &Request| {
            Response::json(200, "{}").with_header("x-test", "value\r\nx-injected: yes")
        }),
        ServerLimits::default(),
    )
    .expect("binds");
    let address = server.local_address().unwrap();
    let handle = std::thread::spawn(move || {
        let _ = server.serve_once();
    });
    let raw = send(&address, "GET /api/v1/health HTTP/1.1\r\nhost: x\r\n\r\n");
    let _ = handle.join();

    assert!(
        !raw.contains("\r\nx-injected:"),
        "a header injection survived: {raw}"
    );
    assert!(
        raw.contains("x-test: valuex-injected: yes"),
        "the value should survive with its line breaks removed: {raw}"
    );
}

#[test]
fn a_head_request_returns_the_headers_without_the_body() {
    let response = serve_one(
        ServerLimits::default(),
        "HEAD /api/v1/health HTTP/1.1\r\nhost: localhost\r\n\r\n",
    );
    assert!(response.starts_with("HTTP/1.1 200"), "{response}");
    let (_, body) = response
        .split_once("\r\n\r\n")
        .expect("has a body separator");
    assert!(
        body.is_empty(),
        "a HEAD response must have no body: {body:?}"
    );
    // But the length is still declared, so a client knows what a GET would
    // return.
    assert!(response.contains("content-length:"), "{response}");
}

// --- the API, end to end ----------------------------------------------------

/// The whole server, assembled the way `main` assembles it.
///
/// One platform, one clock, one cell registry: the API and the console read
/// the same state, which is the property that keeps a page and the JSON behind
/// it from disagreeing.
struct Assembled {
    api: Arc<Api>,
    console: Arc<Console>,
    web: Arc<Web>,
    cells: Arc<CellRegistry>,
    clock: Arc<ManualClock>,
    /// The platform the API and the interface share, for a test to drive a
    /// fact into before asserting a page shows it.
    platform: Arc<std::sync::Mutex<qip_kernel::Platform>>,
}

fn assemble() -> Result<Assembled> {
    assemble_with(qip_kernel::PlatformConfig::default())
}

/// The same assembly over a stated configuration, for a test whose subject is
/// a route that refuses before it reaches its gate unless the platform holds
/// something first.
fn assemble_with(config: qip_kernel::PlatformConfig) -> Result<Assembled> {
    assemble_over(config, listed_universe()?)
}

/// The universe every assembly starts from: one listed name and nothing else.
fn listed_universe() -> Result<qip_financial::universe::Universe> {
    use qip_financial::asset_class::{InstrumentType, Sector};
    use qip_financial::object::FinancialObject;
    use qip_financial::quality::Provenance;
    use qip_financial::universe::Universe;

    let mut universe = Universe::new();
    universe.insert(
        FinancialObject::builder(
            qip_core::ObjectId::from_string("obj-AAA"),
            "AAA",
            InstrumentType::CommonStock,
            qip_financial::costs::LiquidityProfile::listed(
                qip_core::Decimal::from_int(1_000_000),
                5.0,
            ),
        )
        .venue("XNYS")
        .sector(Sector::InformationTechnology)
        .price(qip_core::Decimal::from_int(100))
        .provenance(Provenance::synthetic("test", now()))
        .build(now())?,
    )?;
    Ok(universe)
}

/// The same assembly over a stated universe, for a test whose subject is a
/// route projecting something the universe's own records produce — a private
/// position's mark and schedule exist only where a private-asset record does.
fn assemble_over(
    config: qip_kernel::PlatformConfig,
    universe: qip_financial::universe::Universe,
) -> Result<Assembled> {
    use qip_kernel::Platform;
    use qip_observability::Telemetry;
    use qip_risk::limits::LimitSet;

    let clock = Arc::new(ManualClock::new(now()));
    let context = Context::new(clock.clone(), config.seed);

    let platform = Platform::new(
        config,
        context,
        Telemetry::silent(),
        universe,
        LimitSet::conservative_default(),
    )?;

    let platform = Arc::new(std::sync::Mutex::new(platform));
    let authenticator = Arc::new(Authenticator::new(credentials()));
    let rate_limiter = Arc::new(RateLimiter::new(Duration::from_secs(60), 1000));
    let cells = Arc::new(CellRegistry::default());

    // Wired the way `main.rs` wires it: the API records each cycle where the
    // interface reads it. A fixture that skipped this would pass every test
    // while the deployed page stayed empty.
    let web = Arc::new(Web::new(
        platform.clone(),
        authenticator.clone(),
        rate_limiter.clone(),
        clock.clone(),
    ));

    Ok(Assembled {
        api: Arc::new(
            Api::new(
                platform.clone(),
                authenticator.clone(),
                rate_limiter.clone(),
                clock.clone(),
            )
            .with_cells(cells.clone())
            .with_cycle_overview(web.cycle_overview()),
        ),
        console: Arc::new(Console::new(
            platform.clone(),
            cells.clone(),
            authenticator,
            rate_limiter,
            clock.clone(),
        )),
        web,
        cells,
        clock,
        platform,
    })
}

fn api() -> Result<Arc<Api>> {
    Ok(assemble()?.api)
}

fn request(method: Method, path: &str, token: Option<&str>) -> Request {
    let mut headers = BTreeMap::new();
    if let Some(token) = token {
        headers.insert("authorization".to_string(), format!("Bearer {token}"));
    }
    Request {
        method,
        path: path.to_string(),
        query: BTreeMap::new(),
        headers,
        body: Vec::new(),
        peer: "127.0.0.1:1".to_string(),
    }
}

fn get(api: &Api, path: &str, token: Option<&str>) -> Response {
    api.handle(&request(Method::Get, path, token))
}

#[test]
fn discovery_is_unauthenticated_because_a_client_needs_it_first() -> Result<()> {
    let api = api()?;
    let response = get(&api, "/api/v1", None);
    assert_eq!(response.status, 200);
    let body = String::from_utf8(response.body).unwrap();
    assert!(body.contains("\"version\":\"v1\""), "{body}");
    Ok(())
}

#[test]
fn an_unauthenticated_request_to_a_real_route_is_refused() -> Result<()> {
    let api = api()?;
    let response = get(&api, "/api/v1/health", None);
    assert_eq!(response.status, 401);
    assert!(
        response
            .headers
            .iter()
            .any(|(name, value)| name == "www-authenticate" && value == "Bearer")
    );
    Ok(())
}

#[test]
fn a_monitor_can_check_health_but_not_read_the_portfolio() -> Result<()> {
    let api = api()?;
    assert_eq!(
        get(&api, "/api/v1/health", Some("monitor-token")).status,
        200
    );
    let refused = get(&api, "/api/v1/portfolio", Some("monitor-token"));
    assert_eq!(refused.status, 403);
    Ok(())
}

#[test]
fn a_viewer_cannot_halt_the_platform() -> Result<()> {
    // The authorisation table, enforced.
    let api = api()?;
    let response = api.handle(&request(
        Method::Post,
        "/api/v1/kill-switch",
        Some("viewer-token"),
    ));
    assert_eq!(response.status, 403);
    Ok(())
}

#[test]
fn an_operator_can_halt_the_platform_and_no_bearer_token_can_clear_it() -> Result<()> {
    // This test was `an_operator_can_halt_and_clear_the_platform`, and the
    // second half of that name is the change. Stopping and restarting are
    // deliberately asymmetric here — the kill switch's own doc says tripping
    // should be easy and clearing should not — and the asymmetry is now
    // absolute in one direction.
    //
    // `KillSwitch::clear_global` requires an operator identity authenticated
    // within fifteen minutes. The API's credential is a standing bearer token
    // mounted from Secret Manager: it proves possession and attests nobody's
    // presence. The route used to date the identity at the instant *this
    // process* minted its record of that token, so the window measured the
    // pod's uptime — a copy of the token of any age lifted a halt for the
    // first fifteen minutes after a restart, and afterwards no token lifted
    // one at all. Refusing is the fail-closed direction of a control whose
    // safe state is "stopped". ADR 0065 records the cost: a halt is now lifted
    // by restarting the process, which is a deployment action with its own
    // audit trail, and the `KillSwitchClearance` record naming who lifted it
    // is no longer obtainable through the API.
    let api = api()?;
    let halt = api.handle(&request(
        Method::Post,
        "/api/v1/kill-switch",
        Some("operator-token"),
    ));
    assert_eq!(halt.status, 200);

    let status = get(&api, "/api/v1/health", Some("monitor-token"));
    let body = String::from_utf8(status.body).unwrap();
    assert!(body.contains("\"halted\":true"), "{body}");

    let clear = api.handle(&request(
        Method::Delete,
        "/api/v1/kill-switch",
        Some("operator-token"),
    ));
    assert_eq!(
        clear.status,
        403,
        "{}",
        String::from_utf8_lossy(&clear.body)
    );
    let refusal = String::from_utf8(clear.body).unwrap();
    assert!(
        refusal.contains("a standing bearer token cannot carry it"),
        "the refusal is not the credential-class gate: {refusal}"
    );
    assert!(
        refusal.contains("per-request proof of recency"),
        "the refusal does not name what would be required instead: {refusal}"
    );

    // And the platform is still halted, which is the half that matters: a
    // refusal that had cleared the switch anyway would be the worst of both.
    let body = String::from_utf8(get(&api, "/api/v1/health", Some("monitor-token")).body).unwrap();
    assert!(body.contains("\"halted\":true"), "{body}");
    Ok(())
}

#[test]
fn the_health_endpoint_reports_that_the_platform_is_not_live_capable() -> Result<()> {
    // The question an operator and a health check both ask.
    let api = api()?;
    let body = String::from_utf8(get(&api, "/api/v1/health", Some("monitor-token")).body).unwrap();
    assert!(body.contains("\"live_capable\":false"), "{body}");
    assert!(body.contains("\"autonomy\":\"paper_trading\""), "{body}");
    Ok(())
}

#[test]
fn an_unknown_path_is_a_404_and_a_wrong_method_is_a_405() -> Result<()> {
    let api = api()?;
    assert_eq!(
        get(&api, "/api/v1/nonexistent", Some("viewer-token")).status,
        404
    );
    let wrong_method = api.handle(&request(
        Method::Delete,
        "/api/v1/health",
        Some("operator-token"),
    ));
    assert_eq!(wrong_method.status, 405);
    Ok(())
}

#[test]
fn the_agents_endpoint_lists_the_whole_organisation() -> Result<()> {
    let api = api()?;
    let body = String::from_utf8(get(&api, "/api/v1/agents", Some("viewer-token")).body).unwrap();
    assert!(body.contains("macro-analyst"), "{body}");
    assert!(body.contains("risk-control"), "{body}");
    // Counted from the roster, not a literal: the literal said nineteen and
    // went stale the day the poisoning detector was rostered.
    let roster = qip_investment_agents::manifests::roster(qip_core::Timestamp::from_secs(0));
    assert_eq!(
        body.matches("\"id\":").count(),
        roster.len(),
        "every rostered agent is listed"
    );
    Ok(())
}

#[test]
fn running_a_cycle_through_the_api_traverses_every_stage() -> Result<()> {
    let api = api()?;
    let response = api.handle(&request(
        Method::Post,
        "/api/v1/cycle",
        Some("operator-token"),
    ));
    assert_eq!(response.status, 202);
    let body = String::from_utf8(response.body).unwrap();
    assert!(body.contains("\"traversed_every_stage\":true"), "{body}");
    Ok(())
}

/// The overview page reads its stages from a store only the cycle route
/// writes. Until this was wired, nothing wrote it: the store was private to
/// the interface, the interface never ran a cycle, and the stage overview
/// rendered empty for the life of every process — which an operator cannot
/// tell from "no cycle has run". Driven through the router, as a browser
/// would, so the seam under test is the one that is deployed.
#[test]
fn a_cycle_run_through_the_router_reaches_the_operator_interfaces_stage_overview() -> Result<()> {
    let assembled = assemble()?;
    let overview = assembled.web.cycle_overview();
    // Premise: nothing has been recorded before a cycle runs.
    assert!(
        overview.rows().is_empty(),
        "the overview held stages before any cycle ran"
    );

    let router = Router::new(assembled.api.clone(), assembled.web.clone());
    let response = router.handle(&request(
        Method::Post,
        "/api/v1/cycle",
        Some("operator-token"),
    ));
    assert_eq!(response.status, 202);

    let rows = overview.rows();
    assert!(
        !rows.is_empty(),
        "the cycle ran and the operator interface's stage overview is still empty"
    );
    let stages: Vec<&str> = rows.iter().map(|row| row.stage.as_str()).collect();
    // Exact tokens, not substrings: every stage of the loop, in cycle order.
    assert_eq!(
        stages,
        [
            "sense",
            "understand",
            "discover",
            "reason",
            "simulate",
            "decide",
            "act",
            "learn"
        ]
    );
    Ok(())
}

// --- the console's read surface, as JSON ------------------------------------

/// Parse a response body, failing loudly if it is not JSON.
///
/// Every body this API returns is assembled by hand from `crate::json`, so
/// "does it parse at all" is a real question and the tests below ask it of
/// everything they read.
fn body_of(response: Response) -> serde_json::Value {
    let text = String::from_utf8(response.body).expect("a UTF-8 body");
    serde_json::from_str(&text).unwrap_or_else(|error| panic!("{error}: {text}"))
}

/// Whether any number appears anywhere in a value.
fn contains_a_number(value: &serde_json::Value) -> bool {
    match value {
        serde_json::Value::Number(_) => true,
        serde_json::Value::Array(items) => items.iter().any(contains_a_number),
        serde_json::Value::Object(fields) => fields.values().any(contains_a_number),
        _ => false,
    }
}

#[test]
fn a_surface_with_nothing_behind_it_names_the_reason_and_returns_no_number() -> Result<()> {
    // The rule the whole crate is built around. A client that plots whatever
    // it is given must not be given a zero the platform never observed, so
    // these bodies carry no number at all — only what is missing and why.
    let api = api()?;
    for path in [
        "/api/v1/markets",
        "/api/v1/assets",
        "/api/v1/arbitrage",
        "/api/v1/pnl",
        "/api/v1/data-sources",
        "/api/v1/training",
        "/api/v1/regimes",
        "/api/v1/news",
    ] {
        let response = get(&api, path, Some("viewer-token"));
        assert_eq!(response.status, 200, "{path}");
        let body = body_of(response);
        assert_eq!(body["available"], serde_json::json!(false), "{path}");
        let reason = body["reason"].as_str().unwrap_or_default();
        assert!(
            reason.len() > 40,
            "{path} gives no usable reason: {reason:?}"
        );
        assert!(
            !contains_a_number(&body),
            "{path} returned a number nothing reported: {body}"
        );
    }
    Ok(())
}

#[test]
fn regions_reports_that_no_cell_has_reported_rather_than_an_empty_book() -> Result<()> {
    // An empty aggregate and a silent feed are the same JSON if the endpoint
    // renders the aggregate, and they are opposite readings.
    let api = api()?;
    let body = body_of(get(&api, "/api/v1/regions", Some("viewer-token")));
    assert_eq!(body["available"], serde_json::json!(false), "{body}");
    assert!(
        body["reason"]
            .as_str()
            .unwrap_or_default()
            .contains("no edge cell has reported"),
        "{body}"
    );
    Ok(())
}

#[test]
fn a_cell_that_reported_is_shown_with_its_age_and_goes_stale_on_the_clock() -> Result<()> {
    let assembled = assemble()?;
    assembled
        .cells
        .record(&qip_kernel::CellReport::new("eu-west", now()));

    let body = body_of(get(&assembled.api, "/api/v1/regions", Some("viewer-token")));
    let cell = &body["cells"][0];
    assert_eq!(cell["cell"], serde_json::json!("eu-west"), "{body}");
    assert_eq!(cell["stale"], serde_json::json!(false), "{body}");
    assert_eq!(cell["age"], serde_json::json!("0s"), "{body}");

    // The registry's freshness bound is a minute, and the point of recording
    // arrival times at all is that a book stops being presented as current.
    assembled.clock.advance(Duration::from_secs(120));
    let body = body_of(get(&assembled.api, "/api/v1/regions", Some("viewer-token")));
    assert_eq!(body["cells"][0]["stale"], serde_json::json!(true), "{body}");
    assert_eq!(
        body["cells"][0]["age"],
        serde_json::json!("2m 0s"),
        "{body}"
    );
    Ok(())
}

#[test]
fn regions_renders_dark_from_the_planes_derivation_and_says_when_the_derivation_is_off()
-> Result<()> {
    // ADR 0079: `stale` is the registry's presentation threshold and `dark`
    // is the plane's derivation — the reading `issue` refuses on — and the
    // route must render the second rather than compute one of its own, so
    // the console and the plane never disagree about which regions are
    // dark. And "no region is dark" must be distinguishable from "nobody is
    // looking": the default configuration leaves the derivation off and the
    // route says so.
    use qip_kernel::central::CentralConfig;
    let off = assemble()?;
    let report = qip_kernel::CellReport::new("eu-west", now()).with_region("europe-west2");
    off.cells.record(&report);
    off.platform
        .lock()
        .map_err(|_| qip_core::Error::invalid("the platform lock is poisoned"))?
        .ingest_cell_report(report.clone(), now())?;
    off.clock.advance(Duration::from_secs(600));
    let body = body_of(get(&off.api, "/api/v1/regions", Some("viewer-token")));
    assert_eq!(body["region_dark_after"], serde_json::Value::Null, "{body}");
    assert_eq!(body["cells"][0]["stale"], serde_json::json!(true), "{body}");
    assert_eq!(
        body["cells"][0]["dark"],
        serde_json::json!(false),
        "with the derivation off the route derived darkness itself: {body}"
    );

    let on = assemble_with(
        qip_kernel::PlatformConfig::default().with_central(CentralConfig {
            region_dark_after: Some(Duration::from_secs(300)),
            ..CentralConfig::default()
        }),
    )?;
    on.cells.record(&report);
    on.platform
        .lock()
        .map_err(|_| qip_core::Error::invalid("the platform lock is poisoned"))?
        .ingest_cell_report(report, now())?;
    let body = body_of(get(&on.api, "/api/v1/regions", Some("viewer-token")));
    assert_eq!(
        body["region_dark_after"],
        serde_json::json!("5m 0s"),
        "{body}"
    );
    assert_eq!(
        body["cells"][0]["region"],
        serde_json::json!("europe-west2"),
        "{body}"
    );
    assert_eq!(body["cells"][0]["dark"], serde_json::json!(false), "{body}");
    assert_eq!(body["dark_regions"], serde_json::json!([]), "{body}");

    // Past the window the plane derives the region dark, and the route says
    // so from that derivation — with the reading it was made from.
    on.clock.advance(Duration::from_secs(301));
    let body = body_of(get(&on.api, "/api/v1/regions", Some("viewer-token")));
    assert_eq!(body["cells"][0]["dark"], serde_json::json!(true), "{body}");
    assert_eq!(
        body["dark_regions"][0]["region"],
        serde_json::json!("europe-west2"),
        "{body}"
    );
    assert_eq!(
        body["dark_regions"][0]["last_heard_from"],
        serde_json::json!("eu-west"),
        "{body}"
    );
    Ok(())
}

#[test]
fn risk_reports_no_exposure_rather_than_zero_exposure_when_no_cell_has_reported() -> Result<()> {
    // Zero gross exposure is what a flat book looks like. It is also what a
    // platform nothing is reporting to looks like, and only one of those is a
    // reason to relax.
    let api = api()?;
    let body = body_of(get(&api, "/api/v1/risk", Some("viewer-token")));
    assert_eq!(
        body["exposure"]["available"],
        serde_json::json!(false),
        "{body}"
    );
    assert!(!contains_a_number(&body["exposure"]), "{body}");
    // And no empty findings list either: "no concentration breach" and "nobody
    // has looked" are the same empty array and opposite readings.
    assert_eq!(
        body["concentrations"]["available"],
        serde_json::json!(false),
        "{body}"
    );
    // The two risk figures this process cannot measure are named rather than
    // omitted: a client that found no limits would otherwise read it as a
    // platform with no limits.
    assert_eq!(
        body["limit_utilisation"]["available"],
        serde_json::json!(false)
    );
    assert_eq!(body["tail_risk"]["available"], serde_json::json!(false));
    // What it does know.
    assert_eq!(body["kill_switch"]["halted"], serde_json::json!(false));
    Ok(())
}

#[test]
fn models_reports_what_the_agents_spent_without_inventing_a_roster() -> Result<()> {
    let api = api()?;
    let body = body_of(get(&api, "/api/v1/models", Some("viewer-token")));
    assert_eq!(
        body["registry"]["available"],
        serde_json::json!(false),
        "{body}"
    );
    // Spend is an observation this process holds: the audit trail is its own,
    // so a zero here is a measured zero rather than a missing feed.
    assert_eq!(
        body["observed_use"]["agent_runs"],
        serde_json::json!(0),
        "{body}"
    );
    assert_eq!(
        body["observed_use"]["cost_micros"],
        serde_json::json!(0),
        "{body}"
    );
    Ok(())
}

#[test]
fn system_reports_the_event_log_chain_and_where_it_broke() -> Result<()> {
    let api = api()?;
    let body = body_of(get(&api, "/api/v1/system", Some("viewer-token")));
    assert_eq!(body["chain_intact"], serde_json::json!(true), "{body}");
    // Null rather than a sentinel: zero is a record number.
    assert!(body["chain_broken_at"].is_null(), "{body}");
    assert_eq!(
        body["autonomy"],
        serde_json::json!("paper_trading"),
        "{body}"
    );
    Ok(())
}

#[test]
fn quantum_shows_no_job_at_all_rather_than_a_result_without_its_classical_run() -> Result<()> {
    let api = api()?;
    let body = body_of(get(&api, "/api/v1/quantum", Some("viewer-token")));
    assert_eq!(
        body["jobs"]["available"],
        serde_json::json!(false),
        "{body}"
    );
    assert_eq!(
        body["routing"]["classical_baseline"],
        serde_json::json!("always"),
        "{body}"
    );
    Ok(())
}

#[test]
fn every_console_route_answers_a_viewer_with_json_and_refuses_a_monitor() -> Result<()> {
    // The console's read surface is portfolio data, and a monitoring token
    // holds no portfolio authority. The table says so; this checks the table
    // is enforced rather than merely written down.
    let api = api()?;
    for route in ROUTES
        .iter()
        .filter(|route| route.required_role == Role::Viewer)
    {
        let path = format!("/api/v1{}", route.pattern);
        let response = get(&api, &path, Some("viewer-token"));
        assert_eq!(response.status, 200, "{path}");
        let _ = body_of(response);
        assert_eq!(
            get(&api, &path, Some("monitor-token")).status,
            403,
            "{path} is readable by a monitoring token"
        );
    }
    Ok(())
}

// --- the generated OpenAPI document -----------------------------------------

#[test]
fn the_openapi_document_is_unauthenticated_valid_json_and_declares_its_version() -> Result<()> {
    let api = api()?;
    let response = api.handle(&request(Method::Get, OPENAPI_PATH, None));
    assert_eq!(response.status, 200);
    let document = body_of(response);
    assert!(
        document["openapi"]
            .as_str()
            .is_some_and(|version| version.starts_with("3.1")),
        "{document}"
    );
    // The two endpoints served ahead of the table are in it, and are the only
    // operations declaring no security.
    assert!(document["paths"][DISCOVERY_PATH].is_object(), "{document}");
    assert!(document["paths"][OPENAPI_PATH].is_object(), "{document}");
    Ok(())
}

/// A route-table pattern in the document's syntax: `:name` becomes
/// `{name}`, which is how OpenAPI spells a path parameter and how the
/// generator renders one. Spelled here independently of the generator so
/// the two comparisons below read the document the way a client would
/// rather than through the code that wrote it.
fn openapi_pattern(pattern: &str) -> String {
    pattern
        .split('/')
        .map(|segment| match segment.strip_prefix(':') {
            Some(name) => format!("{{{name}}}"),
            None => segment.to_string(),
        })
        .collect::<Vec<_>>()
        .join("/")
}

#[test]
fn the_openapi_document_describes_every_route_and_the_authority_it_requires() {
    // The document is generated from the route table, so this is really a
    // check that nothing was lost on the way: a path a security review reads
    // in the document must require what the table says it requires.
    let document: serde_json::Value =
        serde_json::from_str(&qip_api::document()).expect("valid JSON");
    let paths = &document["paths"];
    for route in ROUTES {
        let path = format!("/api/v1{}", openapi_pattern(route.pattern));
        let method = route.method.as_str().to_ascii_lowercase();
        let operation = &paths[&path][&method];
        assert!(
            operation.is_object(),
            "{} {path} is not in the document",
            route.method.as_str()
        );
        assert_eq!(
            operation["x-required-role"],
            serde_json::json!(route.required_role.as_str()),
            "{path} states the wrong authority"
        );
        assert_eq!(
            operation["summary"],
            serde_json::json!(route.summary),
            "{path}"
        );
        // The success status comes from the table too, so a route answering
        // 202 is not documented as answering 200.
        assert!(
            operation["responses"][route.success.to_string()].is_object(),
            "{path} does not document its {} response",
            route.success
        );
        assert!(
            operation["responses"]["403"].is_object(),
            "{path} does not document the refusal its role check produces"
        );
    }
}

#[test]
fn the_openapi_document_declares_nothing_the_router_does_not_serve() {
    // The other direction, and the one that catches a document drifting into
    // describing an endpoint that was removed.
    let document: serde_json::Value =
        serde_json::from_str(&qip_api::document()).expect("valid JSON");
    let paths = document["paths"].as_object().expect("a paths object");

    let mut identifiers: Vec<String> = Vec::new();
    for (path, operations) in paths {
        if path == DISCOVERY_PATH || path == OPENAPI_PATH {
            continue;
        }
        let suffix = path
            .strip_prefix("/api/v1")
            .unwrap_or_else(|| panic!("{path} is not under the version prefix"));
        for (method, operation) in operations.as_object().expect("operations") {
            if method == "parameters" {
                continue;
            }
            assert!(
                ROUTES.iter().any(|route| {
                    openapi_pattern(route.pattern) == suffix
                        && route.method.as_str().to_ascii_lowercase() == *method
                }),
                "the document declares {method} {path}, which is not a route"
            );
            identifiers.push(
                operation["operationId"]
                    .as_str()
                    .expect("an operation id")
                    .to_string(),
            );
        }
    }
    let mut unique = identifiers.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(
        unique.len(),
        identifiers.len(),
        "two operations share an id, which no generated client can express"
    );
}

#[test]
fn the_openapi_document_carries_no_credential() {
    // It declares that a bearer token is required. It must not contain one,
    // and no token exists in this crate to leak.
    let document = qip_api::document();
    assert!(document.contains(r#""scheme":"bearer""#), "{document}");
    for token in ["monitor-token", "viewer-token", "operator-token"] {
        assert!(!document.contains(token), "{document}");
    }
}

// --- the operator console ---------------------------------------------------

#[test]
fn the_console_is_served_under_console_and_is_not_a_lower_bar_than_the_api() -> Result<()> {
    let assembled = assemble()?;
    let router = Router::new(assembled.api.clone(), assembled.web.clone())
        .with_console(assembled.console.clone());

    let page = router.handle(&request(Method::Get, "/console", Some("viewer-token")));
    assert_eq!(page.status, 200);
    let html = String::from_utf8(page.body).expect("UTF-8");
    assert!(html.starts_with("<!DOCTYPE html>"), "{html}");
    // A panel with nothing behind it says so on the page as well as in the
    // JSON, and in the same words.
    assert!(html.contains("No data."), "{html}");

    assert_eq!(
        router
            .handle(&request(Method::Get, "/console", Some("monitor-token")))
            .status,
        403,
        "a monitoring token must not read the console"
    );
    assert_eq!(
        router
            .handle(&request(Method::Get, "/console", None))
            .status,
        401
    );
    Ok(())
}

#[test]
fn a_router_with_no_console_refuses_the_console_paths_rather_than_answering_them() -> Result<()> {
    // Answering with the surfaces' overview page would be worse than a
    // refusal: an operator would read a page that is not the console and not
    // notice.
    let assembled = assemble()?;
    let router = Router::new(assembled.api.clone(), assembled.web.clone());
    let response = router.handle(&request(Method::Get, "/console/risk", Some("viewer-token")));
    assert_eq!(response.status, 503);
    Ok(())
}

#[test]
fn the_console_can_trip_the_kill_switch_and_has_no_path_that_clears_one() -> Result<()> {
    let assembled = assemble()?;
    let router = Router::new(assembled.api.clone(), assembled.web.clone())
        .with_console(assembled.console.clone());

    let tripped = router.handle(&request(
        Method::Post,
        "/console/risk/kill-switch",
        Some("viewer-token"),
    ));
    // See Other, so a refresh after the POST does not trip it again.
    assert_eq!(tripped.status, 303);
    let body = body_of(get(&assembled.api, "/api/v1/health", Some("monitor-token")));
    assert_eq!(body["halted"], serde_json::json!(true), "{body}");

    // And there is no console path that lifts it. Clearing requires an
    // operator identity verified minutes ago, which a page cannot establish.
    for path in [
        "/console/risk/kill-switch/clear",
        "/console/risk/clear",
        "/console/risk/resume",
    ] {
        let response = router.handle(&request(Method::Post, path, Some("operator-token")));
        assert_eq!(response.status, 404, "{path} did something");
    }
    let body = body_of(get(&assembled.api, "/api/v1/health", Some("monitor-token")));
    assert_eq!(body["halted"], serde_json::json!(true), "{body}");
    Ok(())
}

// --- the operator interface reads platform facts through the router ---------

/// Fetch one surface through the router as a viewer, asserting it rendered.
fn page(router: &Router, path: &str) -> String {
    let response = router.handle(&request(Method::Get, path, Some("viewer-token")));
    assert_eq!(response.status, 200, "{path}");
    String::from_utf8(response.body).expect("a UTF-8 page")
}

#[test]
fn the_execution_page_renders_the_settlement_the_platform_counted_and_not_a_zero_it_did_not()
-> Result<()> {
    use qip_contracts::message::BookSide;
    use qip_contracts::signal::StrategyId;
    use qip_contracts::venue::VenueId;
    use qip_kernel::central::{BreakDirection, CellReport, ReconciliationBreak};
    use qip_observability::metrics::{labels, names};

    let assembled = assemble()?;
    let router = Router::new(assembled.api.clone(), assembled.web.clone());

    // Premise: the platform has counted nothing and no cell has reported.
    {
        let platform = assembled.platform.lock().expect("the platform lock");
        let snapshot = platform.telemetry().metrics.snapshot();
        assert!(
            !snapshot
                .series
                .iter()
                .any(|series| series.name == names::CENTRAL_ORDERS_SENT),
            "the premise is a platform that has registered no sent order"
        );
    }
    assert!(assembled.cells.is_empty());

    let before = page(&router, "/execution");
    assert!(
        before.contains(r#"data-panel="Cells" data-state="absent""#),
        "{before}"
    );
    for key in [
        "central_orders_sent",
        "central_breaks_unsent_fill",
        "central_cell_halts_reconciliation",
    ] {
        assert!(
            before.contains(&format!(
                r#"data-fact="{key}" data-state="not-recorded">not recorded<"#
            )),
            "{key} was not rendered as not recorded: {before}"
        );
        assert!(
            !before.contains(&format!(r#"data-fact="{key}" data-state="recorded">0<"#)),
            "{key} rendered a zero the platform never counted"
        );
    }

    // One report: an order the venue accepted, and a break the cell shipped.
    // The plane registers the first and halts the cell on the second.
    let report = CellReport::new("eu-west", now())
        .with_orders(vec![qip_mesh::delta::DeltaOrder {
            order_id: "eu-west-1".to_string(),
            strategy: StrategyId::new("strat-1"),
            object_id: qip_core::ObjectId::from_string("obj-AAA"),
            venue: VenueId::new("XNYS"),
            side: BookSide::Ask,
            quantity: qip_core::Decimal::from_int(10),
            price: qip_core::Decimal::from_int(100),
            simulated: true,
            contributors: Vec::new(),
        }])
        .with_break(ReconciliationBreak {
            instrument: "obj-AAA".to_string(),
            cell_quantity: qip_core::Decimal::from_int(10),
            external_quantity: qip_core::Decimal::from_int(4),
            detail: "the venue confirms less than the cell holds".to_string(),
            origin: Default::default(),
        });
    assembled.cells.record(&report);
    let ingestion = {
        let mut platform = assembled.platform.lock().expect("the platform lock");
        platform.ingest_cell_report(report, now())?
    };
    assert_eq!(ingestion.settlement.orders_sent, 1, "{ingestion:?}");
    assert!(ingestion.halted.is_some(), "{ingestion:?}");

    // Premise for the rendering: the platform now holds the counted facts.
    {
        let platform = assembled.platform.lock().expect("the platform lock");
        let snapshot = platform.telemetry().metrics.snapshot();
        assert_eq!(snapshot.counter_total(names::CENTRAL_ORDERS_SENT), 1);
        assert_eq!(
            snapshot.counter(
                names::CENTRAL_RECONCILIATION_BREAKS,
                &labels([("direction", BreakDirection::CellOverVenue.as_str())])
            ),
            1
        );
        assert!(platform.autonomy().kill_switch().is_halted("eu-west"));
    }

    let after = page(&router, "/execution");
    assert!(
        after.contains(r#"data-fact="central_orders_sent" data-state="recorded">1<"#),
        "{after}"
    );
    assert!(
        after.contains(r#"data-fact="central_breaks_cell_over_venue" data-state="recorded">1<"#),
        "{after}"
    );
    assert!(
        after.contains(r#"data-fact="central_cell_halts_reconciliation" data-state="recorded">1<"#),
        "{after}"
    );
    // A direction nothing incremented is still not recorded, beside one that
    // was: the page distinguishes the arms per series, not per page.
    assert!(
        after.contains(r#"data-fact="central_breaks_unsent_fill" data-state="not-recorded">"#),
        "{after}"
    );
    // The cell's row: reported, halted by the centre's own scope, and its
    // per-cell settlement said to be not recorded rather than zero.
    assert!(
        after.contains(r#"data-panel="Cells" data-state="current""#),
        "{after}"
    );
    assert!(
        after.contains(r#"data-fact="cell.eu-west.halted_by_centre"><span class="pill bad">yes<"#),
        "{after}"
    );
    assert!(
        after.contains(r#"data-fact="cell.eu-west.policy_halt_flag"><span class="pill good">no<"#),
        "the centre's global switch is not tripped, so the policy flag it ships is no: {after}"
    );
    assert!(
        after.contains(
            r#"data-fact="cell.eu-west.orders_sent" data-state="not-recorded">not recorded<"#
        ),
        "{after}"
    );
    assert!(
        !after.contains(r#"data-fact="cell.eu-west.orders_sent" data-state="recorded">0<"#),
        "{after}"
    );
    // No mesh is served here, so the cell's own halted flag — which travels
    // only on its delta — is not recorded, and the polled flag never is.
    assert!(
        after
            .contains(r#"data-fact="cell.eu-west.cell_reports_halted" data-state="not-recorded">"#),
        "{after}"
    );
    assert!(
        after.contains(r#"data-fact="cell.eu-west.polled_halt_flag" data-state="not-recorded">"#),
        "{after}"
    );
    assert!(after.contains(">PAPER TRADING<"), "{after}");
    Ok(())
}

#[test]
fn the_mesh_status_the_api_serves_never_names_a_cells_endpoint() -> Result<()> {
    use qip_api::mesh::{CellAddress, MeshBackbone, MeshSettings};

    let assembled = assemble()?;
    let settings = MeshSettings {
        cells: vec![CellAddress {
            cell: "eu-west".to_string(),
            address: "127.0.0.1:0".to_string(),
        }],
        inbox_capacity: 8,
        spool_capacity: 8,
        regions: None,
    };
    let mesh = MeshBackbone::open(
        &settings,
        Arc::new(qip_storage::kv::MemoryKeyValueStore::new()),
        assembled.clock.clone() as Arc<dyn qip_core::Clock>,
        None,
    )?;
    let status = mesh.status();
    // Premise: the cell is served, so an absent address is not an absent cell.
    assert_eq!(status.cells.len(), 1);
    let body = serde_json::to_string(&status).unwrap();
    assert!(body.contains(r#""cell":"eu-west""#), "{body}");
    assert!(
        !body.contains("\"address\""),
        "a cell's address is served: {body}"
    );
    assert!(
        !body.contains("127.0.0.1"),
        "a cell's host is served: {body}"
    );
    Ok(())
}

#[test]
fn a_router_with_a_mesh_lends_it_to_the_page_and_the_page_says_no_delta_was_decoded() -> Result<()>
{
    use qip_api::mesh::{CellAddress, MeshBackbone, MeshSettings};

    let assembled = assemble()?;
    let settings = MeshSettings {
        cells: vec![CellAddress {
            cell: "eu-west".to_string(),
            address: "127.0.0.1:0".to_string(),
        }],
        inbox_capacity: 8,
        spool_capacity: 8,
        regions: None,
    };
    let mesh = MeshBackbone::open(
        &settings,
        Arc::new(qip_storage::kv::MemoryKeyValueStore::new()),
        assembled.clock.clone() as Arc<dyn qip_core::Clock>,
        None,
    )?;
    // Premise: the mesh has decoded no delta.
    assert!(mesh.status().standings.is_empty());
    let api = Arc::new(
        Api::new(
            assembled.platform.clone(),
            Arc::new(Authenticator::new(credentials())),
            Arc::new(RateLimiter::new(Duration::from_secs(60), 1000)),
            assembled.clock.clone(),
        )
        .with_cells(assembled.cells.clone())
        .with_mesh(Arc::new(std::sync::Mutex::new(mesh))),
    );
    assembled
        .cells
        .record(&qip_kernel::CellReport::new("eu-west", now()));
    let router = Router::new(api, assembled.web.clone());

    let page = page(&router, "/execution");
    assert!(
        page.contains(r#"data-fact="cell.eu-west.cell_reports_halted" data-state="not-recorded">not recorded<small class="muted"> — the mesh has decoded no delta from this cell"#),
        "{page}"
    );
    Ok(())
}

#[test]
fn the_governance_page_renders_the_whitelist_the_platform_journaled_and_no_slot_it_did_not()
-> Result<()> {
    use qip_events::Topic;

    let assembled = assemble()?;
    let router = Router::new(assembled.api.clone(), assembled.web.clone());

    // Premise: nothing has been journaled under the policy topic.
    {
        let platform = assembled.platform.lock().expect("the platform lock");
        assert!(
            platform
                .event_log()
                .by_topic(Topic::PolicyDistributed)
                .is_empty()
        );
    }
    let before = page(&router, "/governance");
    assert!(
        before.contains(r#"data-panel="Last payload per cell" data-state="absent""#),
        "{before}"
    );
    assert!(
        !before.contains(r#"data-fact="policy.eu-west.whitelist""#),
        "{before}"
    );

    // The platform issues and journals one cell's whitelist — what the cycle
    // route does at the shipping seam.
    let issue = {
        let mut platform = assembled.platform.lock().expect("the platform lock");
        let issue = platform.issue_cycle_whitelist("eu-west", now())?;
        assert_eq!(
            platform
                .event_log()
                .by_topic(Topic::PolicyDistributed)
                .len(),
            1
        );
        issue
    };

    let after = page(&router, "/governance");
    assert!(
        after.contains(&format!(
            r#"data-fact="policy.eu-west.whitelist">{}<"#,
            issue.describe()
        )),
        "the line the platform journaled is not the line on the page: {after}"
    );
    assert!(
        after.contains(&format!(
            r#"data-fact="policy.eu-west.cycle_whitelist" data-state="recorded">produced at {}<"#,
            now().to_rfc3339()
        )),
        "{after}"
    );
    // The other eleven slots are assembled at the shipping seam and not
    // journaled; the page says so rather than claiming they were produced.
    for slot in [
        "trained_models",
        "capital_grants",
        "risk_envelope",
        "adversary_profiles",
    ] {
        assert!(
            after.contains(&format!(
                r#"data-fact="policy.eu-west.{slot}" data-state="not-recorded">not recorded<"#
            )),
            "{slot}: {after}"
        );
    }
    assert!(
        after.contains(r#"data-fact="policy.eu-west.sequence" data-state="not-recorded">"#),
        "{after}"
    );
    assert!(after.contains(">PAPER TRADING<"), "{after}");
    Ok(())
}

#[test]
fn the_governance_page_reads_slot_four_off_the_journal_rather_than_declaring_it_unrecorded()
-> Result<()> {
    // Slot 4 became a journaled slot when `pending_policy` started calling
    // the episodic producer. Until then this page could say "the platform
    // journals slot 8 and records no other slot" and be right; saying it
    // afterwards would be a page asserting an absence the journal
    // contradicts, which is the failure the panel exists to prevent.
    use qip_events::Topic;

    let assembled = assemble()?;
    let router = Router::new(assembled.api.clone(), assembled.web.clone());

    let whitelist_line = {
        let mut platform = assembled.platform.lock().expect("the platform lock");
        // The row key: without a whitelist there is no row to read slot 4 on.
        let whitelist = platform.issue_cycle_whitelist("eu-west", now())?;
        let issue = platform.issue_episodic_digest(now())?;
        // Premise: an empty memory is what a fresh process has, so this is
        // the state a deployment reads, and the producer said so rather than
        // producing a digest of nothing.
        assert_eq!(
            issue.outcome,
            qip_kernel::central::EpisodicOutcome::NothingKnowable { held: 0 }
        );
        // Premise: both issues are on one topic, so a panel reading the topic
        // alone could not tell them apart — and would have to call one of
        // them the other.
        assert_eq!(
            platform
                .event_log()
                .by_topic(Topic::PolicyDistributed)
                .len(),
            2
        );
        whitelist.describe()
    };

    let page = page(&router, "/governance");
    // The reason is the record's own: the instant it was issued and the count
    // memory held. No blanket sentence can produce those two numbers.
    let from_the_record = format!(
        r#"data-fact="policy.eu-west.episodic_digest" data-state="not-recorded">not recorded<small class="muted"> — the platform journaled an episodic issue at {}: memory holds 0 episode(s) and none is knowable yet, so slot 4 shipped unproduced and every cell pauses situational recognition</small>"#,
        now().to_rfc3339()
    );
    assert!(
        page.contains(&from_the_record),
        "the page did not read the episodic record the platform journaled: {page}"
    );
    // Premise for the refutation below: the blanket sentence is still on this
    // page for the ten slots nothing records, so its absence on slot 4 is a
    // choice the panel made and not a string that vanished.
    let blanket = r#"data-state="not-recorded">not recorded<small class="muted"> — the platform journals slot 8 (cycle_whitelist) per cell and slot 4 (episodic_digest) per cycle, and records no other slot"#;
    assert!(
        page.contains(&format!(
            r#"data-fact="policy.eu-west.causal_digest" {blanket}"#
        )),
        "{page}"
    );
    assert!(
        !page.contains(&format!(
            r#"data-fact="policy.eu-west.episodic_digest" {blanket}"#
        )),
        "the page declared slot 4 unrecorded by a sentence the journal contradicts: {page}"
    );
    // The whitelist row is unchanged by the record beside it.
    assert!(
        page.contains(&format!(
            r#"data-fact="policy.eu-west.whitelist">{whitelist_line}<"#
        )),
        "{page}"
    );
    assert!(page.contains(">PAPER TRADING<"), "{page}");
    Ok(())
}

#[test]
fn the_overview_renders_the_instruments_the_platform_found_unfit_and_says_what_it_cannot_attest()
-> Result<()> {
    let assembled = assemble()?;
    let router = Router::new(assembled.api.clone(), assembled.web.clone());

    // Premise: the fixture's one instrument is synthetic, and the platform
    // said so at assembly.
    let excluded = {
        let platform = assembled.platform.lock().expect("the platform lock");
        platform.universe_not_decision_grade().to_vec()
    };
    assert_eq!(excluded.len(), 1, "{excluded:?}");
    assert_eq!(excluded[0].0, "obj-AAA");
    assert_eq!(
        excluded[0].1,
        "licensing class Synthetic is not production-eligible"
    );

    let page = page(&router, "/");
    assert!(
        page.contains(r#"data-fact="universe.not_decision_grade" data-state="recorded">1<"#),
        "{page}"
    );
    assert!(
        page.contains(
            r#"<td class="mono">obj-AAA</td><td>licensing class Synthetic is not production-eligible</td>"#
        ),
        "{page}"
    );
    // The catalogue's identity is not readable from the platform, and the
    // page says so instead of printing a version it did not read.
    for key in [
        "universe.version",
        "universe.sha256",
        "universe.instruments",
    ] {
        assert!(
            page.contains(&format!(
                r#"data-fact="{key}" data-state="not-recorded">not recorded<"#
            )),
            "{key}: {page}"
        );
    }
    assert!(page.contains(">PAPER TRADING<"), "{page}");
    Ok(())
}
// --- an eighth signature route inherits the guard ---------------------------

/// A concrete call for every mutating route an operator may make: the path
/// with its parameters filled in, and a body the route's own parser accepts.
///
/// A body that fails to parse is refused with a 400 before the route reaches
/// any gate, so a table of empty bodies would assert nothing about presence
/// while looking as though it did.
const OPERATOR_CALLS: &[(Method, &str, &str)] = &[
    (Method::Post, "/kill-switch", ""),
    (Method::Delete, "/kill-switch", ""),
    (
        Method::Post,
        "/ledger/users/user-1/eligibility",
        r#"{"decision":"revoked","reason":"the mandate holder asked to stop"}"#,
    ),
    (
        Method::Post,
        "/ledger/users/user-1/investment-requests",
        r#"{"strategy":"strat-1","family":"fam-1","currency":"USD","amount":"1000.00","reason":"rebalancing into the family"}"#,
    ),
    (
        Method::Post,
        "/ledger/users/user-1/expected-inflows",
        r#"{"strategy":"strat-1","reference":"wire-0001","amount":"250.00"}"#,
    ),
    (
        Method::Delete,
        "/ledger/users/user-1/expected-inflows/wire-0001",
        "",
    ),
    // The commitment named here is held by no universe this file assembles,
    // and that is deliberate: the route dates the operator *before* the
    // kernel is asked whether the commitment exists, so a presence refusal
    // is reachable on a book that holds no commitment at all — which is
    // what proves the gate is in front of the lookup and not behind it.
    (
        Method::Post,
        "/ledger/commitments/obj-FUND/capital-calls",
        r#"{"reference":"call-1","amount":"100000.00","due":"2026-10-01T00:00:00Z","consequence":{"kind":"interest","annual_rate_bps":800}}"#,
    ),
    (
        Method::Delete,
        "/ledger/commitments/obj-FUND/capital-calls/call-1",
        "",
    ),
    (
        Method::Post,
        "/registrations/a-source/approve",
        r#"{"terms":"https://example.test/terms","secret":"QIP_SOURCE_SECRET"}"#,
    ),
    (
        Method::Post,
        "/strategies/strat-1/promotion-approvals",
        r#"{"rationale":"the shadow run cleared every gate and the evidence is filed"}"#,
    ),
    (
        Method::Post,
        "/strategies/strat-1/capital-grants",
        r#"{"rationale":"the pilot gate passed and the allocator sized it inside the budget"}"#,
    ),
    (
        Method::Post,
        "/capital/redemption-notices/q4-redemption",
        r#"{"amount":"250000.00","effective":"2026-12-31T00:00:00Z"}"#,
    ),
    // ADR 0120's challenge. On a deployment that enrols nobody it refuses on
    // the presence sentence, because no act it could lead to can be attested.
    (
        Method::Post,
        "/operator-challenges",
        r#"{"path":"/api/v1/strategies/strat-1/capital-grants","body_sha256":"0000000000000000000000000000000000000000000000000000000000000000"}"#,
    ),
    (
        Method::Post,
        "/risk/recalibrations/max-leverage/approvals",
        r#"{"rationale":"the bound was measured against three months of realised gross"}"#,
    ),
    (
        Method::Post,
        "/venues/simulated-venue/reinstatements",
        r#"{"rationale":"the venue's lot grid was re-read and the desk's sizing corrected"}"#,
    ),
];

/// The mutating operator routes that deliberately do **not** need a person to
/// have authenticated, and why.
///
/// One, and the reason is the whole of the asymmetry ADR 0065 records:
/// engaging the kill switch is the platform's safe direction, and a halt
/// gated on a control that always refuses is a platform nobody can stop.
/// Clearing it is the unsafe direction and is gated.
const NO_PRESENCE_NEEDED: &[(Method, &str)] = &[(Method::Post, "/kill-switch")];

#[test]
fn every_mutating_operator_route_is_either_gated_on_presence_or_named_as_needing_none() -> Result<()>
{
    // **What an eighth signature route inherits, and until now it inherited
    // nothing.** Seven routes date an operator identity from
    // `Principal::authentication_instant`, which refuses because a standing
    // bearer token attests nobody. Each has a behavioural test of its own,
    // and the only cross-cutting guard was textual: a count of
    // `OperatorIdentity::verified(` against a count of
    // `principal.authentication_instant(` in `routes.rs`. A review defeated
    // it by putting a free helper in `auth.rs` that read `principal.issued_at`
    // — neither string appeared at the compromised site, the counts stayed
    // equal, and the acceptance suite stayed green.
    //
    // This walks the route table instead. Every mutating route an operator
    // may call must either refuse for want of attested presence or be named
    // above as needing none. A route added to the table and to neither list
    // fails here, and the failure names it — so the next signature route
    // cannot ship guarded by nothing, and cannot ship *exempt* without
    // somebody writing down why.
    // A mandate for the user the ledger routes name, because two of them
    // refuse with a 404 before they reach any gate when nobody is enrolled —
    // and a 404 would satisfy a test that merely asserted "not a success"
    // while proving nothing about presence.
    let assembled = assemble_with(
        qip_kernel::PlatformConfig::default().with_user_mandates(vec![enrolled_mandate()?]),
    )?;
    let api = assembled.api.clone();

    for route in ROUTES
        .iter()
        .filter(|route| route.method.is_mutating() && route.required_role == Role::Operator)
    {
        let call = OPERATOR_CALLS
            .iter()
            .find(|(method, path, _)| *method == route.method && route.pattern == pattern_of(path))
            .unwrap_or_else(|| {
                panic!(
                    "{} {} is a mutating operator route with no call in `OPERATOR_CALLS`; add \
                     one, so this test can say whether it is gated on presence",
                    route.method.as_str(),
                    route.pattern
                )
            });
        let exempt = NO_PRESENCE_NEEDED
            .iter()
            .any(|(method, pattern)| *method == route.method && *pattern == route.pattern);
        let response = api.handle(&with_body(
            call.0,
            &format!("/api/v1{}", call.1),
            Some("operator-token"),
            call.2,
        ));
        let body = String::from_utf8_lossy(&response.body).into_owned();
        if exempt {
            // The admitting half. Without it every assertion below is
            // satisfied by an API that refuses everything, which is not a
            // gate — and this particular route refusing would mean the
            // platform could not be halted.
            assert_eq!(
                response.status,
                200,
                "{} {} is named as needing no attested presence and did not succeed: {body}",
                route.method.as_str(),
                route.pattern
            );
            continue;
        }
        assert_eq!(
            response.status,
            403,
            "{} {} mutates state at the operator role, is not named in `NO_PRESENCE_NEEDED`, \
             and did not refuse for want of an attested person: {body}",
            route.method.as_str(),
            route.pattern
        );
        assert!(
            body.contains(NO_PRESENCE),
            "{} {} refused, but not on the presence gate — so it is refusing for some other \
             reason and this test would not notice the gate being removed: {body}",
            route.method.as_str(),
            route.pattern
        );
    }
    Ok(())
}

/// The capital-grant route (ADR 0075; blueprint §36.3), proven from both
/// sides: refused on the role below operator, refused on presence at the
/// operator — on the gate's own sentence — and refused on a body that names
/// an approver, with nothing journalled and no envelope issued by any of
/// them. The presence walk above covers the operator half for every route;
/// this one is here because the grant is the route whose successful outcome
/// is capital behind a strategy, and its refusals deserve to be read one by
/// one.
#[test]
fn a_capital_grant_is_refused_below_operator_on_presence_at_operator_and_on_a_body_naming_an_approver()
-> Result<()> {
    let assembled = assemble()?;
    let api = assembled.api.clone();
    let path = "/api/v1/strategies/strat-1/capital-grants";
    let body =
        r#"{"rationale":"the pilot gate passed and the allocator sized it inside the budget"}"#;

    // Premise: the route is in the table at operator, and a viewer's token
    // is live for a route it may read.
    let route = ROUTES
        .iter()
        .find(|route| route.pattern == "/strategies/:strategy/capital-grants")
        .expect("the capital-grant route is in the table");
    assert_eq!(route.required_role, Role::Operator);
    assert_eq!(
        api.handle(&with_body(
            Method::Get,
            "/api/v1/wallet",
            Some("viewer-token"),
            ""
        ))
        .status,
        200,
        "premise: the viewer's credential is live"
    );

    let response = api.handle(&with_body(Method::Post, path, Some("viewer-token"), body));
    let text = String::from_utf8_lossy(&response.body).into_owned();
    assert_eq!(response.status, 403, "{text}");
    assert!(
        text.contains("requires the operator role") && !text.contains(NO_PRESENCE),
        "the viewer must be refused on the role and not further in: {text}"
    );

    let response = api.handle(&with_body(Method::Post, path, Some("operator-token"), body));
    let text = String::from_utf8_lossy(&response.body).into_owned();
    assert_eq!(response.status, 403, "{text}");
    assert!(text.contains(NO_PRESENCE), "{text}");

    // A body naming an approver is refused by position, before the
    // presence gate: the screen is what keeps a caller from naming the
    // person accountable, and it must not be reachable only past a gate
    // that today refuses everyone.
    let named = r#"{"approver":"somebody.else","rationale":"the pilot gate passed and the allocator sized it"}"#;
    let response = api.handle(&with_body(
        Method::Post,
        path,
        Some("operator-token"),
        named,
    ));
    let text = String::from_utf8_lossy(&response.body).into_owned();
    assert_eq!(response.status, 400, "{text}");
    assert!(
        text.contains("position 1") && !text.contains("somebody.else"),
        "the screen must refuse by position and never echo the key: {text}"
    );

    // Nothing written and nothing issued by any of the three.
    let platform = assembled
        .platform
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    assert_eq!(
        platform
            .event_log()
            .records()
            .iter()
            .filter(|record| record.event.lineage.producer == "kernel/capital-grant")
            .count(),
        0,
        "a refused request reached the event log"
    );
    assert!(
        platform
            .pending_capital_grant(&qip_contracts::StrategyId::new("strat-1"))
            .is_none(),
        "a refused request left a first signature standing"
    );
    Ok(())
}

/// The route pattern a concrete path belongs to: every segment that is not a
/// fixed part of some declared pattern is a parameter.
///
/// Matched against the table by walking it rather than by parsing the path,
/// so a pattern this test cannot find is a loud failure and not a silent
/// mismatch.
fn pattern_of(path: &str) -> &'static str {
    let segments: Vec<&str> = path.trim_start_matches('/').split('/').collect();
    ROUTES
        .iter()
        .map(|route| route.pattern)
        .find(|pattern| {
            let declared: Vec<&str> = pattern.trim_start_matches('/').split('/').collect();
            declared.len() == segments.len()
                && declared
                    .iter()
                    .zip(&segments)
                    .all(|(declared, actual)| declared.starts_with(':') || declared == actual)
        })
        .unwrap_or_else(|| panic!("`{path}` matches no route the table declares"))
}

/// The one enrolled mandate the ledger routes in `OPERATOR_CALLS` name.
fn enrolled_mandate() -> Result<qip_kernel::config::UserMandate> {
    use qip_capital::ledger::{
        Jurisdiction, Mandate, MandateId, MandateTerms, PermittedFamilies, UserId,
    };
    Ok(qip_kernel::config::UserMandate {
        user: UserId::new("user-1")?,
        id: MandateId::new("mandate-user-1")?,
        mandate: Mandate::new(MandateTerms {
            capital: qip_core::Decimal::from_int(1_000),
            currency: qip_core::Currency::USD,
            risk_tolerance: qip_core::Decimal::ONE,
            permitted_families: PermittedFamilies::Any,
            liquidity_floor: qip_core::Decimal::ZERO,
            exploration_share: qip_core::Decimal::ZERO,
            jurisdiction: Jurisdiction::new("GB")?,
        })?,
    })
}

fn with_body(method: Method, path: &str, token: Option<&str>, body: &str) -> Request {
    let mut request = request(method, path, token);
    request.body = body.as_bytes().to_vec();
    request
}
// --- §40.1's exploration surface --------------------------------------------

#[test]
fn the_exploration_surface_reports_the_ceiling_the_desk_mandate_declares_rather_than_a_default()
-> Result<()> {
    // The failure this prevents: a surface that renders a plausible number
    // nobody declared. The exploration share is a term of the desk's
    // `Mandate`, and `qip_kernel::exploration`'s budget refuses outright when
    // the ledger holds none — so a route answering with a default here would
    // show an operator a ceiling the capital path would not honour.
    // The shipped default sets nothing aside, so a fixture on it would make
    // "the surface reports the declared share" and "the surface reports zero"
    // the same assertion. The configuration states a share, which is exactly
    // the value the route must be shown to be reading.
    let assembled = assemble_with(
        qip_kernel::PlatformConfig::default().with_exploration_share(
            qip_core::Decimal::parse("0.025").expect("a well-formed share"),
        ),
    )?;
    let declared = {
        let platform = assembled
            .platform
            .lock()
            .expect("the fixture's platform mutex");
        let ledger = platform.user_ledger();
        let mandate = ledger
            .mandate(ledger.desk())
            .expect("the platform opens its book under a desk mandate");
        mandate.exploration_share().to_string()
    };
    // Premise, in two parts. The share is really declared, and it is not the
    // zero that an undeclared term and a declared nothing would both produce
    // — without this the assertion below could pass against a route that
    // read no ledger at all.
    assert_ne!(declared, "0", "the fixture's desk mandate explores nothing");

    let body = body_of(get(
        &assembled.api,
        "/api/v1/exploration",
        Some("viewer-token"),
    ));
    assert_eq!(body["share"]["declared"], serde_json::json!(true), "{body}");
    // Compared as a whole JSON string rather than by substring: "0.02" is a
    // substring of "0.025", and a share that drifted by a factor of ten would
    // survive a `contains`.
    assert_eq!(
        body["share"]["share"],
        serde_json::Value::String(declared),
        "the surface does not report the share the desk mandate declares: {body}"
    );
    Ok(())
}

#[test]
fn the_exploration_surface_keeps_what_is_held_committed_and_spent_as_three_numbers() -> Result<()> {
    // §40.1 asks what the platform is *spending* to learn. Held capital,
    // capital an open probe has committed, and capital exploration has
    // actually cost are three different answers, and a surface that summed
    // any two of them would double-count every open probe. They are asserted
    // present rather than by value, because a fresh platform has opened
    // nothing and every value is legitimately zero — the property under test
    // is that the reader is never handed one number where the budget has
    // three.
    let assembled = assemble()?;
    let body = body_of(get(
        &assembled.api,
        "/api/v1/exploration",
        Some("viewer-token"),
    ));
    for field in ["held", "committed", "spend"] {
        assert!(
            body[field].is_string(),
            "the exploration surface has no `{field}`: {body}"
        );
    }
    // And the account's own counters, so a reader can tell "nothing was ever
    // bought" from "everything bought has settled".
    for field in [
        "open_count",
        "opened_total",
        "settled_total",
        "abandoned_total",
    ] {
        assert!(
            body[field].is_number(),
            "the exploration surface has no `{field}`: {body}"
        );
    }
    // The "what it learned" half: one row per `ProbeKind`, including the
    // kinds the book holds no record for. The book creates a record only
    // when a probe of that kind opens, so a fresh platform holds none — and a
    // table walked over the records rather than the enum would be empty
    // here, which is the exact failure this asserts against: a missing row
    // reads as a kind with nothing to report, not as a kind never asked.
    // Premise first — the enum has more than one variant, so "every kind
    // appears" is a claim about a set and not about a single token.
    let kinds = qip_kernel::exploration::ProbeKind::ALL;
    assert!(
        kinds.len() > 1,
        "ProbeKind has one variant; the table test is vacuous"
    );
    assert_eq!(
        body["learned"]["available"],
        serde_json::json!(true),
        "{body}"
    );
    let rows = body["learned"]["kinds"]
        .as_array()
        .unwrap_or_else(|| panic!("`learned.kinds` is not an array: {body}"));
    assert_eq!(
        rows.len(),
        kinds.len(),
        "the table has a row count other than the enum's: {body}"
    );
    for (kind, row) in kinds.iter().zip(rows) {
        // Compared as a whole token, in the enum's declaration order, not by
        // substring: `capacity_at_size` and `stale_estimate` share no
        // substring worth worrying about today, but a kind added tomorrow
        // whose name contains another's would pass a `contains`.
        assert_eq!(
            row["kind"],
            serde_json::Value::String(kind.as_str().to_string()),
            "row {row} is not the kind the enum lists in this position; the table is partial \
             or out of order: {body}"
        );
        assert_eq!(
            row["learns"],
            serde_json::Value::String(kind.learns().to_string()),
            "{body}"
        );
        for counter in ["opened", "probed", "observed", "bound_breaches"] {
            assert!(
                row[counter].is_u64(),
                "row {row} has no counter `{counter}`: {body}"
            );
        }
        // Money is a decimal string; a sum of gains is a statistic and a
        // number.
        assert!(row["realised_cost"].is_string(), "{body}");
        assert!(row["probed_gain"].is_number(), "{body}");
        // A kind nothing has probed has a gain nobody has measured, and the
        // route says `null`, never `0` — a zero here would report a question
        // answered with nothing learned in place of a question never asked.
        assert_eq!(row["probed"], serde_json::json!(0), "{body}");
        assert!(
            row["measured_gain"].is_null(),
            "an unprobed kind reports a measured gain: {body}"
        );
    }
    Ok(())
}

// --- §40.1's private-positions surface ---------------------------------------

/// A private fund the administrator reported on 180 days ago: 400,000
/// promised against 150,000 drawn, a residual of 160,000 and years of lockup
/// left to run.
///
/// The report is dated 180 days back on purpose. That is one `LastRound`
/// half-life, so the mark's confidence at the instant served is half what the
/// method struck it at — which is what makes "the surface reports the decayed
/// confidence" a different assertion from "the surface reports the struck
/// one". A record dated today would make the two numbers equal and the test
/// vacuous.
fn reported_fund() -> Result<qip_financial::object::FinancialObject> {
    use qip_financial::asset_class::InstrumentType;
    use qip_financial::extensions::{Extension, PrivateAssetDetails};
    use qip_financial::object::FinancialObject;
    use qip_financial::quality::Provenance;

    let reported_at = now().saturating_sub(qip_core::time::Duration::from_days(180));
    FinancialObject::builder(
        qip_core::ObjectId::from_string("obj-FUND"),
        "FUND",
        InstrumentType::PrivateEquityFund,
        qip_financial::costs::LiquidityProfile::illiquid(90.0, 250.0),
    )
    .venue("OTC")
    .price(qip_core::Decimal::from_int(100))
    .extension(Extension::PrivateAsset(PrivateAssetDetails {
        vintage_year: 2024,
        committed_capital: qip_core::Decimal::from_int(400_000),
        called_capital: qip_core::Decimal::from_int(150_000),
        distributed_capital: qip_core::Decimal::ZERO,
        residual_value: qip_core::Decimal::from_int(160_000),
        stage: "buyout".to_string(),
        lockup_years: 7.0,
        capital_call_notice_days: 10,
        call_schedule: None,
    }))
    .provenance(Provenance::synthetic("administrator", reported_at))
    .build(reported_at)
}

/// A private fund wholly drawn and reporting no residual: 300,000 promised,
/// 300,000 called, nothing left to call and nothing its record dates a return
/// of.
///
/// Two facts at once, and both are the point. It has no commitment — the book
/// records one only where something is still unfunded — so a surface walked
/// from the commitment book would not list it at all. And its record states
/// no schedule, which is a different claim from a schedule with no flows in
/// it.
fn drawn_fund() -> Result<qip_financial::object::FinancialObject> {
    use qip_financial::asset_class::InstrumentType;
    use qip_financial::extensions::{Extension, PrivateAssetDetails};
    use qip_financial::object::FinancialObject;
    use qip_financial::quality::Provenance;

    let reported_at = now().saturating_sub(qip_core::time::Duration::from_days(30));
    FinancialObject::builder(
        qip_core::ObjectId::from_string("obj-DRAWN"),
        "DRAWN",
        InstrumentType::PrivateEquityFund,
        qip_financial::costs::LiquidityProfile::illiquid(90.0, 250.0),
    )
    .venue("OTC")
    .price(qip_core::Decimal::from_int(100))
    .extension(Extension::PrivateAsset(PrivateAssetDetails {
        vintage_year: 2024,
        committed_capital: qip_core::Decimal::from_int(300_000),
        called_capital: qip_core::Decimal::from_int(300_000),
        distributed_capital: qip_core::Decimal::ZERO,
        residual_value: qip_core::Decimal::ZERO,
        stage: "buyout".to_string(),
        lockup_years: 7.0,
        capital_call_notice_days: 10,
        call_schedule: None,
    }))
    .provenance(Provenance::synthetic("administrator", reported_at))
    .build(reported_at)
}

/// The listed name, the reporting fund and the wholly drawn one.
fn private_universe() -> Result<qip_financial::universe::Universe> {
    let mut universe = listed_universe()?;
    universe.insert(reported_fund()?)?;
    universe.insert(drawn_fund()?)?;
    Ok(universe)
}

fn private_positions_body(assembled: &Assembled) -> serde_json::Value {
    body_of(get(
        &assembled.api,
        "/api/v1/ledger/private-positions",
        Some("viewer-token"),
    ))
}

fn position_of<'a>(body: &'a serde_json::Value, subject: &str) -> &'a serde_json::Value {
    body["positions"]
        .as_array()
        .unwrap_or_else(|| panic!("`positions` is not an array: {body}"))
        .iter()
        .find(|position| position["subject"] == serde_json::json!(subject))
        .unwrap_or_else(|| panic!("no position for {subject}: {body}"))
}

#[test]
fn the_private_positions_surface_reports_the_mark_struck_and_the_confidence_it_carries_now()
-> Result<()> {
    // The failure this prevents: a surface that renders a private holding at
    // its face value with no method beside it. §40.1's row asks for "mark and
    // method", and the two are one fact — 160,000 on a last round and 160,000
    // on a quoted market are not the same claim about the same number. The
    // platform has struck this mark on every assembly since the valuation
    // plane landed, and until this route existed nothing outside the cycle
    // could read it.
    let assembled = assemble_over(qip_kernel::PlatformConfig::default(), private_universe()?)?;
    // Premise, read off the kernel rather than assumed: the platform holds a
    // mark for this fund, and the confidence it carries now is not the one it
    // was struck at. Without the second half the assertions below would pass
    // against a surface that reported either number for both fields.
    let (value, method, struck, decayed, next_review) = {
        let platform = assembled
            .platform
            .lock()
            .expect("the fixture's platform mutex");
        let mark = platform
            .illiquid_mark("obj-FUND")
            .expect("the valuation plane marks a fund reporting a residual");
        (
            mark.value().to_string(),
            mark.method().label().to_string(),
            mark.struck_confidence(),
            mark.confidence_at(now())
                .expect("a mark struck in the past"),
            mark.next_review().to_rfc3339(),
        )
    };
    assert!(
        (struck - decayed).abs() > 0.01,
        "the fixture's mark has not decayed ({struck} against {decayed}); the two confidence \
         fields would hold the same number and the test would prove nothing"
    );

    let body = private_positions_body(&assembled);
    let position = position_of(&body, "obj-FUND");
    let mark = &position["mark"];
    assert_eq!(mark["available"], serde_json::json!(true), "{body}");
    // Money as the platform's own decimal text, compared whole: "16000" is a
    // substring of "160000", and a mark wrong by a factor of ten would
    // survive a `contains`.
    assert_eq!(
        mark["value"],
        serde_json::Value::String(value),
        "the surface does not report the value the plane marked: {body}"
    );
    // The method as a whole token in the enum's own spelling, not a
    // substring — `model` is a substring of plenty of prose a summary might
    // carry.
    assert_eq!(
        mark["method"],
        serde_json::Value::String(method),
        "the surface does not name the method the mark was struck by: {body}"
    );
    assert_eq!(
        mark["struck_confidence"],
        serde_json::json!(struck),
        "{body}"
    );
    assert_eq!(
        mark["confidence_now"],
        serde_json::json!(decayed),
        "the surface reports the struck confidence where the sized-against one belongs; an \
         operator would read a half-year-old appraisal as a fresh one: {body}"
    );
    assert_eq!(
        mark["next_review"],
        serde_json::Value::String(next_review),
        "{body}"
    );
    assert_eq!(
        body["posture"],
        serde_json::json!("PAPER TRADING"),
        "{body}"
    );
    Ok(())
}

#[test]
fn a_private_position_with_nothing_left_to_call_is_still_a_position_on_the_surface() -> Result<()> {
    // The failure this prevents, and it is why this surface is walked from
    // the marks rather than from the commitment book: a wholly drawn holding
    // has no commitment, because the book records one only where capital is
    // still unfunded. A private-positions page built off `/ledger/commitments`
    // would show the desk one fund where it holds two, and would do it
    // silently.
    let assembled = assemble_over(qip_kernel::PlatformConfig::default(), private_universe()?)?;
    // Premise in two parts, both off the kernel: the drawn fund really is
    // absent from the commitment book, and the book is not simply empty —
    // without the second, "the book omits it" would be true of a fixture
    // where nothing was ever committed.
    {
        let platform = assembled
            .platform
            .lock()
            .expect("the fixture's platform mutex");
        let book = platform.commitments();
        assert!(
            book.get("obj-DRAWN").is_none(),
            "the fixture's drawn fund still carries a commitment; it cannot show that this \
             surface reads something the book does not"
        );
        assert!(
            book.get("obj-FUND").is_some(),
            "the fixture's commitment book holds nothing at all"
        );
    }

    let body = private_positions_body(&assembled);
    let drawn = position_of(&body, "obj-DRAWN");
    assert_eq!(
        drawn["mark"]["available"],
        serde_json::json!(true),
        "{body}"
    );
    assert!(
        drawn.get("commitment").is_none(),
        "the surface invents a commitment for a wholly drawn holding: {body}"
    );
    // And the fund that does have one carries it, so the absence above is the
    // book's answer and not a field this route never renders.
    let held = position_of(&body, "obj-FUND");
    assert_eq!(
        held["commitment"]["unfunded"],
        serde_json::json!("250000"),
        "the surface does not carry the unfunded balance the book holds: {body}"
    );
    Ok(())
}

#[test]
fn a_private_record_that_dates_no_distribution_says_so_rather_than_sending_an_empty_schedule()
-> Result<()> {
    // The failure this prevents: "this fund will distribute nothing" and
    // "nobody has said what this fund will distribute" rendered as the same
    // empty table. The first is a forecast and the second is a silence, and a
    // desk that reads one as the other will either write off a return
    // somebody promised or plan around one nobody did.
    let assembled = assemble_over(qip_kernel::PlatformConfig::default(), private_universe()?)?;
    // Premise: the platform really does hold a schedule for one of the two
    // funds, so the `stated: false` below is the drawn record's own answer
    // and not this route failing to build any schedule at all.
    {
        let platform = assembled
            .platform
            .lock()
            .expect("the fixture's platform mutex");
        assert!(
            platform.private_forecast("obj-FUND").is_some(),
            "the fixture holds no schedule for the reporting fund; a `stated: false` elsewhere \
             would prove nothing"
        );
        assert!(
            platform.private_forecast("obj-DRAWN").is_none(),
            "the fixture's drawn fund dates a return after all"
        );
    }

    let body = private_positions_body(&assembled);
    let drawn = position_of(&body, "obj-DRAWN");
    assert_eq!(
        drawn["forecast_schedule"]["stated"],
        serde_json::json!(false),
        "a record that dates no distribution is rendered as a schedule: {body}"
    );
    assert_eq!(
        drawn["forecast_schedule"]["flows"],
        serde_json::json!([]),
        "{body}"
    );

    let held = position_of(&body, "obj-FUND");
    assert_eq!(
        held["forecast_schedule"]["stated"],
        serde_json::json!(true),
        "{body}"
    );
    let flows = held["forecast_schedule"]["flows"]
        .as_array()
        .unwrap_or_else(|| panic!("`flows` is not an array: {body}"));
    assert_eq!(
        flows.len(),
        1,
        "the record states one distribution — the administrator's own residual at the end of \
         the lockup — and the surface reports a different number of them: {body}"
    );
    assert_eq!(
        flows[0]["kind"],
        serde_json::json!("distribution"),
        "{body}"
    );
    // The administrator's reported residual, whole rather than by substring,
    // and unsigned: `ForecastCashflow` holds a magnitude and the direction is
    // the kind's.
    assert_eq!(flows[0]["amount"], serde_json::json!("160000"), "{body}");
    Ok(())
}
/// A private fund that has published a drawdown pacing schedule as well as a
/// residual: 500,000 promised, 100,000 called, and two dated draws ahead.
///
/// The fixture the rename needed. Every other private fixture here leaves
/// `call_schedule` at `None`, so the forecast they produce holds nothing but
/// a `distribution` and a container called `distributions` looked honest
/// against all of them.
fn pacing_fund() -> Result<qip_financial::object::FinancialObject> {
    use qip_financial::asset_class::InstrumentType;
    use qip_financial::cashflow::{CallSchedule, ScheduledCall};
    use qip_financial::extensions::{Extension, PrivateAssetDetails};
    use qip_financial::object::FinancialObject;
    use qip_financial::quality::Provenance;

    let reported_at = now().saturating_sub(qip_core::time::Duration::from_days(60));
    let call_schedule = CallSchedule::published(vec![
        ScheduledCall {
            due: now().saturating_add(qip_core::time::Duration::from_days(90)),
            amount: qip_core::Decimal::from_int(120_000),
        },
        ScheduledCall {
            due: now().saturating_add(qip_core::time::Duration::from_days(270)),
            amount: qip_core::Decimal::from_int(80_000),
        },
    ])?;
    FinancialObject::builder(
        qip_core::ObjectId::from_string("obj-PACED"),
        "PACED",
        InstrumentType::PrivateEquityFund,
        qip_financial::costs::LiquidityProfile::illiquid(90.0, 250.0),
    )
    .venue("OTC")
    .price(qip_core::Decimal::from_int(100))
    .extension(Extension::PrivateAsset(PrivateAssetDetails {
        vintage_year: 2024,
        committed_capital: qip_core::Decimal::from_int(500_000),
        called_capital: qip_core::Decimal::from_int(100_000),
        distributed_capital: qip_core::Decimal::ZERO,
        residual_value: qip_core::Decimal::from_int(110_000),
        stage: "buyout".to_string(),
        lockup_years: 7.0,
        capital_call_notice_days: 10,
        call_schedule: Some(call_schedule),
    }))
    .provenance(Provenance::synthetic("administrator", reported_at))
    .build(reported_at)
}

#[test]
fn the_private_positions_surface_renders_a_paced_draw_under_a_field_that_does_not_call_it_a_distribution()
-> Result<()> {
    // The failure this prevents, and it had already shipped: the container
    // was called `distributions` while `Platform::private_forecast` carries
    // the record's published **call** schedule too, so a fund pacing its
    // drawdowns rendered money going *out* under a field named for money
    // coming *in*. Nothing in the payload was wrong — `kind` carries the
    // direction per flow — which is precisely why it survived review: a
    // reader who trusts the field name never reaches the values, and books a
    // capital call as a return.
    //
    // This test is the guard on the name and on the contents together. It
    // asserts a draw is present, and it reads it from `forecast_schedule`, so
    // a rename back to `distributions` fails to compile the lookup's
    // expectation and a forecast that stopped carrying draws fails the kind
    // assertion.
    let mut universe = private_universe()?;
    universe.insert(pacing_fund()?)?;
    let assembled = assemble_over(qip_kernel::PlatformConfig::default(), universe)?;

    // Premise, off the kernel rather than off the payload: the platform holds
    // a forecast for this fund and that forecast really does carry an
    // outflow. Without this the assertions below would pass against a surface
    // that rendered an empty schedule under any name at all.
    {
        let platform = assembled
            .platform
            .lock()
            .expect("the fixture's platform mutex");
        let forecast = platform
            .private_forecast("obj-PACED")
            .expect("the fixture publishes a call schedule, so a forecast exists");
        assert!(
            forecast.flows().any(|flow| flow.kind().is_outflow()),
            "the fixture's forecast carries no outflow, so this test cannot \
             show a draw being rendered under any field name"
        );
    }

    let body = private_positions_body(&assembled);
    let paced = position_of(&body, "obj-PACED");
    assert_eq!(
        paced["forecast_schedule"]["stated"],
        serde_json::json!(true),
        "the surface reports no schedule for a fund that published one: {body}"
    );
    let flows = paced["forecast_schedule"]["flows"]
        .as_array()
        .unwrap_or_else(|| panic!("`flows` is not an array: {body}"));
    // The whole token, in the enum's own spelling. `call` is a substring of
    // plenty; `capital_call` compared whole is the fact.
    let draws: Vec<&serde_json::Value> = flows
        .iter()
        .filter(|flow| flow["kind"] == serde_json::json!("capital_call"))
        .collect();
    assert_eq!(
        draws.len(),
        2,
        "the record paces two draws and the surface renders a different \
         number of them: {body}"
    );
    // Money as the platform's own decimal text, compared whole: "12000" is a
    // substring of "120000".
    assert_eq!(draws[0]["amount"], serde_json::json!("120000"), "{body}");
    assert_eq!(draws[1]["amount"], serde_json::json!("80000"), "{body}");
    // And the field is not called `distributions` any more, which is the
    // half of this that a correct payload under a wrong name would pass.
    assert!(
        paced.get("distributions").is_none(),
        "the surface still renders a container called `distributions` while \
         carrying capital calls in it: {body}"
    );
    Ok(())
}

// --- OBS-018: the API's own four golden signals ----------------------------

/// The API records latency, traffic, errors and saturation for its own
/// requests, driven over a real socket through the real router.
///
/// Until `qip_api::golden` this crate recorded nothing about a request, so an
/// API refusing every caller scraped exactly like a healthy one. The mix is
/// one served request, one the caller got wrong, one the service could not
/// serve, and a scrape — whose own body is where saturation is read, because
/// a gauge of requests in flight reads zero from anywhere outside a request.
#[test]
fn a_request_mix_with_failures_moves_all_four_of_the_apis_golden_signals() -> Result<()> {
    use qip_api::golden::GoldenHandler;
    use qip_observability::metrics::{Labels, labels, names};

    let assembled = assemble()?;
    let metrics = assembled
        .platform
        .lock()
        .expect("the platform lock")
        .telemetry()
        .metrics
        .clone();
    // No console attached, as a deployment without one: `/console/...` is
    // then a route the service cannot serve, which is the 503 in the mix.
    let router = Router::new(assembled.api.clone(), assembled.web.clone());
    let limits = ServerLimits::default();
    let handler = Arc::new(GoldenHandler::new(
        Arc::new(router),
        metrics.clone(),
        limits.max_concurrent,
    )?);

    // The premise: nothing has been asked, so none of the four exists.
    let before = metrics.snapshot();
    assert_eq!(before.counter_total(names::SERVICE_REQUESTS), 0);
    assert_eq!(before.counter_total(names::SERVICE_ERRORS), 0);
    assert!(
        before
            .gauge(names::SERVICE_SATURATION, &Labels::new())
            .is_none()
    );

    let server = Server::bind("127.0.0.1:0", handler, limits)?;
    let address = server.local_address()?;
    let serving = std::thread::spawn(move || {
        for _ in 0..4 {
            let _ = server.serve_once();
        }
    });
    let ask = |path: &str, token: Option<&str>| {
        let authorization = token
            .map(|token| format!("Authorization: Bearer {token}\r\n"))
            .unwrap_or_default();
        send(
            &address,
            &format!("GET {path} HTTP/1.1\r\nHost: test\r\n{authorization}\r\n"),
        )
    };

    let served = ask("/api/v1", None);
    assert!(served.starts_with("HTTP/1.1 200"), "{served}");
    let refused = ask("/api/v1/portfolio", None);
    assert!(refused.starts_with("HTTP/1.1 401"), "{refused}");
    let unserved = ask("/console/risk", Some("viewer-token"));
    assert!(unserved.starts_with("HTTP/1.1 503"), "{unserved}");
    let scrape = ask("/api/v1/metrics", Some("viewer-token"));
    assert!(scrape.starts_with("HTTP/1.1 200"), "{scrape}");
    serving.join().expect("the server thread");

    // Saturation, read where it is true: the scrape rendered itself in
    // flight, one request of the sixty-four the server admits.
    assert_eq!(limits.max_concurrent, 64, "the premise of the figure below");
    let saturation_line = scrape
        .lines()
        .find(|line| line.starts_with(names::SERVICE_SATURATION))
        .unwrap_or_else(|| panic!("the scrape carries no saturation series: {scrape}"));
    assert!(
        saturation_line.ends_with(" 0.015625"),
        "one request in flight of 64 is not what the scrape reported: {saturation_line}"
    );

    let after = metrics.snapshot();
    assert_eq!(after.counter_total(names::SERVICE_REQUESTS), 4, "traffic");
    assert_eq!(
        after.counter(names::SERVICE_ERRORS, &labels([("class", "caller")])),
        1,
        "the 401"
    );
    assert_eq!(
        after.counter(names::SERVICE_ERRORS, &labels([("class", "service")])),
        1,
        "the 503"
    );
    let latency = after
        .histogram(names::SERVICE_LATENCY_MS, &Labels::new())
        .expect("the latency histogram");
    assert_eq!(latency.count, 4, "latency");
    assert_eq!(
        after.gauge(names::SERVICE_SATURATION, &Labels::new()),
        Some(0.0),
        "with nothing in flight the gauge did not come back down"
    );
    Ok(())
}

/// The binary serves through the wrapper, on the platform's own registry and
/// under the limits it reports saturation against. A source scan, because
/// `main.rs` is a binary and no test can call its assembly: a wrapper the
/// root never installs would pass the test above and record nothing deployed.
#[test]
fn the_api_binary_serves_through_the_golden_signal_wrapper_under_the_limits_it_binds_with() {
    let main = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/main.rs"))
        .expect("the API's main.rs is readable");
    assert!(
        main.contains("Server::bind(") && main.contains("Router::new("),
        "the scan is not reading the composition root"
    );
    assert!(
        main.contains("let request_metrics = telemetry.metrics.clone();"),
        "the wrapper's registry is no longer the one the platform records into"
    );
    assert!(
        main.contains("qip_api::golden::GoldenHandler::new(")
            && main.contains("server_limits.max_concurrent"),
        "the handler is no longer wrapped, or not against the server's own connection limit"
    );
    assert!(
        main.contains("Server::bind(&address, handler, server_limits)"),
        "the server is bound with limits other than the ones saturation is reported against"
    );
}

/// OBS-023: A request-scoped span is created for each API request.
#[test]
fn a_request_scoped_span_is_created_for_each_api_request() {
    use qip_api::http::{Handler, Request, Response, StreamDecision};
    use qip_observability::trace::SpanKind;
    use std::sync::Arc;

    struct TestHandler;

    impl Handler for TestHandler {
        fn handle(&self, _: &Request) -> Response {
            Response {
                status: 200,
                headers: Default::default(),
                body: "test response".into(),
            }
        }

        fn stream(&self, _: &Request) -> StreamDecision {
            StreamDecision::NotAStream
        }
    }

    let clock = Arc::new(ManualClock::new(now()));
    let tracer = Arc::new(qip_observability::trace::Tracer::new("qip-api-test", clock));

    let inner = Arc::new(TestHandler);
    let handler = qip_api::TracingHandler::new(inner, tracer.clone());

    // Make first request
    let request1 = Request {
        method: qip_api::http::Method::Get,
        path: "/api/v1".to_string(),
        query: Default::default(),
        headers: Default::default(),
        body: Default::default(),
        peer: "127.0.0.1:54321".to_string(),
    };
    let response1 = handler.handle(&request1);
    assert_eq!(response1.status, 200);

    // Make second request
    let request2 = Request {
        method: qip_api::http::Method::Get,
        path: "/api/v1/governance".to_string(),
        query: Default::default(),
        headers: Default::default(),
        body: Default::default(),
        peer: "127.0.0.1:54322".to_string(),
    };
    let response2 = handler.handle(&request2);
    assert_eq!(response2.status, 200);

    // Verify spans were created
    let spans = tracer.spans();
    assert!(
        spans.len() >= 2,
        "expected at least 2 spans, got {}",
        spans.len()
    );

    // Check first span attributes
    let first_span = &spans[0];
    assert_eq!(first_span.kind, SpanKind::Server);
    assert_eq!(
        first_span.attributes.get("http.method"),
        Some(&"GET".to_string())
    );
    assert_eq!(
        first_span.attributes.get("http.status_code"),
        Some(&"200".to_string())
    );
    assert_eq!(
        first_span.attributes.get("http.url"),
        Some(&"/api/v1".to_string())
    );

    // Check second span attributes
    let second_span = &spans[1];
    assert_eq!(second_span.kind, SpanKind::Server);
    assert_eq!(
        second_span.attributes.get("http.method"),
        Some(&"GET".to_string())
    );
    assert_eq!(
        second_span.attributes.get("http.status_code"),
        Some(&"200".to_string())
    );
    assert_eq!(
        second_span.attributes.get("http.url"),
        Some(&"/api/v1/governance".to_string())
    );
}
