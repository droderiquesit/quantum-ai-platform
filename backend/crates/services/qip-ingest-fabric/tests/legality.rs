#![allow(clippy::unwrap_used, clippy::expect_used)]

use qip_core::{Duration, Timestamp};
use qip_ingest_fabric::legality::{
    AccessControl, FetchRequest, HONEST_USER_AGENT, PrivacyBasis, QuarantineLog, RefusalReason,
    RobotsPolicy, SourcePolicy, TermsDecision, attempt_bypass, authorize_fetch,
    validate_honest_user_agent,
};
use std::collections::BTreeSet;

fn ts(seconds: i64) -> Timestamp {
    Timestamp::from_secs(seconds)
}

fn policy() -> SourcePolicy {
    SourcePolicy {
        source_id: "src-1".to_string(),
        user_agent: HONEST_USER_AGENT.to_string(),
        robots: RobotsPolicy {
            fetched_at: ts(1_000),
            valid_for: Duration::from_secs(3_600),
            disallowed_prefixes: vec!["/admin".to_string(), "/private/".to_string()],
            allowed_prefixes: vec!["/private/public".to_string()],
        },
        terms: TermsDecision::Permitted {
            terms_snapshot: "terms-2026-12-23".to_string(),
        },
        licence_id: Some("licence-1".to_string()),
        source_jurisdictions_allowed: BTreeSet::from(["DE".to_string()]),
        requesting_jurisdictions_allowed: BTreeSet::from(["DE".to_string()]),
        personal_data: true,
        privacy_basis: Some(PrivacyBasis::PublicInterest),
        max_fetches_per_window: 2,
        access_controls: BTreeSet::new(),
    }
}

fn request(path: &str) -> FetchRequest {
    FetchRequest {
        source_id: "src-1".to_string(),
        locator: format!("https://example.test{path}"),
        path: path.to_string(),
        source_jurisdiction: "DE".to_string(),
        requesting_entity_jurisdiction: "DE".to_string(),
        at: ts(1_100),
        fetches_in_window: 0,
    }
}

#[test]
fn a_fetch_refused_by_robots_is_quarantined_and_logged() {
    let policy = policy();
    let mut quarantine = QuarantineLog::new();
    let error = authorize_fetch(&policy, &request("/admin/panel"), &mut quarantine)
        .expect_err("robots.txt disallows /admin");
    assert!(
        error.to_string().contains("robots_disallowed"),
        "refusal names the robots rule: {error}"
    );
    assert_eq!(quarantine.entries().len(), 1);
    let entry = &quarantine.entries()[0];
    assert_eq!(entry.source_id, "src-1");
    assert_eq!(entry.locator, "https://example.test/admin/panel");
    assert_eq!(entry.reason, RefusalReason::RobotsDisallowed);

    // Longest-match: a longer allow beats the shorter disallow, while a longer
    // disallow still refuses.
    assert!(policy.robots.permits("/private/public/report"));
    assert!(!policy.robots.permits("/private/secret"));
    assert!(policy.robots.permits("/news/article"));

    let allowed = authorize_fetch(&policy, &request("/news/article"), &mut quarantine)
        .expect("an allowed fetch is authorized");
    assert_eq!(allowed.user_agent, HONEST_USER_AGENT);
    assert_eq!(
        quarantine.entries().len(),
        1,
        "an allowed fetch adds no quarantine record"
    );
}

#[test]
fn terms_jurisdiction_privacy_and_rate_refusals_are_deterministic_and_quarantined() {
    let mut quarantine = QuarantineLog::new();

    let mut forbidden = policy();
    forbidden.terms = TermsDecision::Forbidden {
        reason: "terms forbid crawling".to_string(),
    };
    let error = authorize_fetch(&forbidden, &request("/news"), &mut quarantine)
        .expect_err("forbidden terms refuse the fetch");
    assert!(error.to_string().contains("terms_forbidden"));

    let mut review = policy();
    review.terms = TermsDecision::ReviewRequired;
    let error = authorize_fetch(&review, &request("/news"), &mut quarantine)
        .expect_err("unreviewed terms refuse the fetch");
    assert!(error.to_string().contains("terms_review_required"));

    let mut no_licence = policy();
    no_licence.licence_id = None;
    let error = authorize_fetch(&no_licence, &request("/news"), &mut quarantine)
        .expect_err("missing licence refuses the fetch");
    assert!(error.to_string().contains("licence_missing"));

    let error = authorize_fetch(&policy(), &request("/news"), &mut quarantine)
        .expect("the baseline policy allows /news for DE");
    drop(error);
    let foreign_source = FetchRequest {
        source_jurisdiction: "FR".to_string(),
        ..request("/news")
    };
    let error = authorize_fetch(&policy(), &foreign_source, &mut quarantine)
        .expect_err("source jurisdiction outside the policy is refused");
    assert!(
        error
            .to_string()
            .contains("source_jurisdiction_not_allowed")
    );

    let foreign_requester = FetchRequest {
        requesting_entity_jurisdiction: "FR".to_string(),
        ..request("/news")
    };
    let error = authorize_fetch(&policy(), &foreign_requester, &mut quarantine)
        .expect_err("requesting entity jurisdiction is checked too");
    assert!(
        error
            .to_string()
            .contains("requesting_jurisdiction_not_allowed")
    );

    let mut no_basis = policy();
    no_basis.privacy_basis = None;
    let error = authorize_fetch(&no_basis, &request("/news"), &mut quarantine)
        .expect_err("personal data without a lawful basis is refused");
    assert!(error.to_string().contains("privacy_basis_missing"));

    let over_rate = FetchRequest {
        fetches_in_window: 2,
        ..request("/news")
    };
    let error = authorize_fetch(&policy(), &over_rate, &mut quarantine)
        .expect_err("the per-window rate limit is enforced in the decision");
    assert!(error.to_string().contains("rate_limit_exceeded"));

    let mut stale = policy();
    stale.robots.valid_for = Duration::from_secs(60);
    let error = authorize_fetch(&stale, &request("/news"), &mut quarantine)
        .expect_err("a stale robots cache is refused");
    assert!(error.to_string().contains("robots_cache_stale"));

    let reasons: Vec<&RefusalReason> = quarantine
        .entries()
        .iter()
        .map(|entry| &entry.reason)
        .collect();
    assert!(reasons.contains(&&RefusalReason::TermsForbidden));
    assert!(reasons.contains(&&RefusalReason::PrivacyBasisMissing));
    assert!(reasons.contains(&&RefusalReason::RateLimitExceeded));
    assert!(reasons.contains(&&RefusalReason::RobotsCacheStale));
    assert_eq!(
        quarantine.entries().len(),
        8,
        "every refusal above must be quarantined and logged"
    );
}

#[test]
fn a_bypass_of_captcha_antibot_paywall_or_authentication_is_refused() {
    for control in AccessControl::ALL {
        let error = attempt_bypass(control).expect_err("there is no bypass path");
        assert!(
            error.to_string().contains(control.label()),
            "bypass refusal names the control: {error}"
        );

        let mut protected = policy();
        protected.access_controls = BTreeSet::from([control]);
        let mut quarantine = QuarantineLog::new();
        let error = authorize_fetch(&protected, &request("/news"), &mut quarantine)
            .expect_err("a source behind an access control is not fetched");
        assert!(error.to_string().contains("access_control_bypass_required"));
        assert_eq!(
            quarantine.entries().first().map(|entry| &entry.reason),
            Some(&RefusalReason::AccessControlBypassRequired(control))
        );
    }
}

#[test]
fn a_dishonest_or_contactless_user_agent_is_refused() {
    for bad in [
        "Mozilla/5.0 (compatible; fake)",
        "qip-scout/1.0",
        "curl/8.0",
        "",
    ] {
        assert!(
            validate_honest_user_agent(bad).is_err(),
            "user agent {bad:?} must not pass as honest"
        );
        let mut dishonest = policy();
        dishonest.user_agent = bad.to_string();
        let mut quarantine = QuarantineLog::new();
        let error = authorize_fetch(&dishonest, &request("/news"), &mut quarantine)
            .expect_err("a dishonest user agent refuses the fetch");
        assert!(error.to_string().contains("user_agent_not_honest"));
        assert_eq!(quarantine.entries().len(), 1);
    }
    assert!(validate_honest_user_agent(HONEST_USER_AGENT).is_ok());
}
