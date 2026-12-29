//! Deterministic lawful-acquisition decision before every fetch
//! (R13-DATA-11015).
//!
//! Legality checked once at admission is stale the moment a source changes
//! its terms or robots policy. Every fetch is preceded by a decision computed
//! from stored policy covering robots.txt, terms and licence, jurisdiction
//! (source and requesting entity), privacy basis and rate limits. The crawler
//! identifies honestly, never bypasses a CAPTCHA, anti-bot measure, paywall
//! or authentication, and a refused fetch is quarantined and logged.

use qip_core::{Duration, Error, Result, Timestamp};
use std::collections::BTreeSet;

/// The honest crawler identity sent on every request.
pub const HONEST_USER_AGENT: &str = "qip-scout/1.0 (+contact: compliance@algorik.example)";

/// A control the crawler must never bypass.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AccessControl {
    Captcha,
    AntiBot,
    Paywall,
    Authentication,
}

impl AccessControl {
    pub const ALL: [AccessControl; 4] = [
        Self::Captcha,
        Self::AntiBot,
        Self::Paywall,
        Self::Authentication,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Captcha => "CAPTCHA",
            Self::AntiBot => "anti-bot measure",
            Self::Paywall => "paywall",
            Self::Authentication => "authentication",
        }
    }
}

/// Cached robots.txt policy. Longest matching prefix decides, as RFC 9309
/// specifies; a longer allow beats a shorter disallow and a longer disallow
/// beats a shorter allow.
#[derive(Debug, Clone)]
pub struct RobotsPolicy {
    pub fetched_at: Timestamp,
    pub valid_for: Duration,
    pub disallowed_prefixes: Vec<String>,
    pub allowed_prefixes: Vec<String>,
}

impl RobotsPolicy {
    pub fn is_fresh(&self, at: Timestamp) -> bool {
        at >= self.fetched_at && at.since(self.fetched_at) <= self.valid_for
    }

    pub fn permits(&self, path: &str) -> bool {
        let longest_disallow = self
            .disallowed_prefixes
            .iter()
            .filter(|prefix| !prefix.is_empty() && path.starts_with(prefix.as_str()))
            .map(String::len)
            .max();
        let longest_allow = self
            .allowed_prefixes
            .iter()
            .filter(|prefix| !prefix.is_empty() && path.starts_with(prefix.as_str()))
            .map(String::len)
            .max();
        match (longest_disallow, longest_allow) {
            (None, _) => true,
            (Some(disallow), None) => disallow == 0,
            (Some(disallow), Some(allow)) => allow >= disallow,
        }
    }
}

/// The stored terms decision for a source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TermsDecision {
    Permitted { terms_snapshot: String },
    Forbidden { reason: String },
    ReviewRequired,
}

/// The recorded lawful basis for personal data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrivacyBasis {
    Consent,
    Contract,
    LegalObligation,
    PublicInterest,
}

impl PrivacyBasis {
    pub fn label(self) -> &'static str {
        match self {
            Self::Consent => "consent",
            Self::Contract => "contract",
            Self::LegalObligation => "legal_obligation",
            Self::PublicInterest => "public_interest",
        }
    }
}

/// Stored policy for one source, evaluated before every fetch.
#[derive(Debug, Clone)]
pub struct SourcePolicy {
    pub source_id: String,
    pub user_agent: String,
    pub robots: RobotsPolicy,
    pub terms: TermsDecision,
    pub licence_id: Option<String>,
    pub source_jurisdictions_allowed: BTreeSet<String>,
    pub requesting_jurisdictions_allowed: BTreeSet<String>,
    pub personal_data: bool,
    pub privacy_basis: Option<PrivacyBasis>,
    pub max_fetches_per_window: u32,
    pub access_controls: BTreeSet<AccessControl>,
}

/// One fetch request to evaluate.
#[derive(Debug, Clone)]
pub struct FetchRequest {
    pub source_id: String,
    pub locator: String,
    pub path: String,
    pub source_jurisdiction: String,
    pub requesting_entity_jurisdiction: String,
    pub at: Timestamp,
    pub fetches_in_window: u32,
}

/// Why a fetch was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RefusalReason {
    RobotsDisallowed,
    RobotsCacheStale,
    TermsForbidden,
    TermsReviewRequired,
    LicenceMissing,
    SourceJurisdictionNotAllowed,
    RequestingJurisdictionNotAllowed,
    PrivacyBasisMissing,
    RateLimitExceeded,
    UserAgentNotHonest,
    AccessControlBypassRequired(AccessControl),
}

impl RefusalReason {
    pub fn label(&self) -> &'static str {
        match self {
            Self::RobotsDisallowed => "robots_disallowed",
            Self::RobotsCacheStale => "robots_cache_stale",
            Self::TermsForbidden => "terms_forbidden",
            Self::TermsReviewRequired => "terms_review_required",
            Self::LicenceMissing => "licence_missing",
            Self::SourceJurisdictionNotAllowed => "source_jurisdiction_not_allowed",
            Self::RequestingJurisdictionNotAllowed => "requesting_jurisdiction_not_allowed",
            Self::PrivacyBasisMissing => "privacy_basis_missing",
            Self::RateLimitExceeded => "rate_limit_exceeded",
            Self::UserAgentNotHonest => "user_agent_not_honest",
            Self::AccessControlBypassRequired(_) => "access_control_bypass_required",
        }
    }
}

/// A refused fetch, kept in the quarantine log for review and reputation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefusalRecord {
    pub source_id: String,
    pub locator: String,
    pub reason: RefusalReason,
    pub at: Timestamp,
}

/// The quarantine log for refused fetches.
#[derive(Debug, Clone, Default)]
pub struct QuarantineLog {
    entries: Vec<RefusalRecord>,
}

impl QuarantineLog {
    pub fn new() -> Self {
        Self::default()
    }

    fn record(&mut self, request: &FetchRequest, reason: RefusalReason) {
        self.entries.push(RefusalRecord {
            source_id: request.source_id.clone(),
            locator: request.locator.clone(),
            reason,
            at: request.at,
        });
    }

    pub fn entries(&self) -> &[RefusalRecord] {
        &self.entries
    }
}

/// Authorization to fetch a locator under a recorded policy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FetchAuthorization {
    pub source_id: String,
    pub locator: String,
    pub authorized_at: Timestamp,
    pub user_agent: String,
}

/// Refuse a user agent that does not identify the crawler honestly with a
/// contact. A browser string, an empty string or a missing contact is refused.
pub fn validate_honest_user_agent(user_agent: &str) -> Result<()> {
    let trimmed = user_agent.trim();
    if trimmed.is_empty() {
        return Err(Error::denied(
            "the crawler must identify itself with a contact user agent",
        ));
    }
    if !trimmed.starts_with("qip-scout/") {
        return Err(Error::denied(format!(
            "user agent {trimmed:?} does not identify qip-scout honestly"
        )));
    }
    if !trimmed.contains("(+contact:") && !trimmed.contains("(+https://") {
        return Err(Error::denied(
            "the crawler user agent needs a contact URL or address",
        ));
    }
    if trimmed.to_lowercase().contains("mozilla") {
        return Err(Error::denied("the crawler never impersonates a browser"));
    }
    Ok(())
}

/// There is no bypass path. Calling this for any access control is refused and
/// recorded as a denial; the only permitted action is to stop fetching.
pub fn attempt_bypass(control: AccessControl) -> Result<()> {
    Err(Error::denied(format!(
        "bypassing a {} is not permitted; the crawler identifies honestly and stops",
        control.label()
    )))
}

/// Decide a fetch from stored policy. A refusal is quarantined and logged,
/// and returns an error; an allowed fetch returns its authorization.
pub fn authorize_fetch(
    policy: &SourcePolicy,
    request: &FetchRequest,
    quarantine: &mut QuarantineLog,
) -> Result<FetchAuthorization> {
    if policy.source_id != request.source_id {
        return Err(Error::invalid(format!(
            "policy for {} cannot authorize a fetch for {}",
            policy.source_id, request.source_id
        )));
    }
    let refuse = |reason: RefusalReason, quarantine: &mut QuarantineLog| {
        quarantine.record(request, reason.clone());
        Err(Error::denied(format!(
            "fetch of {} refused: {}",
            request.locator,
            reason.label()
        )))
    };

    if validate_honest_user_agent(&policy.user_agent).is_err() {
        return refuse(RefusalReason::UserAgentNotHonest, quarantine);
    }
    if let Some(control) = policy.access_controls.iter().next().copied() {
        return refuse(
            RefusalReason::AccessControlBypassRequired(control),
            quarantine,
        );
    }
    if !policy.robots.is_fresh(request.at) {
        return refuse(RefusalReason::RobotsCacheStale, quarantine);
    }
    match &policy.terms {
        TermsDecision::Forbidden { .. } => {
            return refuse(RefusalReason::TermsForbidden, quarantine);
        }
        TermsDecision::ReviewRequired => {
            return refuse(RefusalReason::TermsReviewRequired, quarantine);
        }
        TermsDecision::Permitted { terms_snapshot } => {
            if terms_snapshot.trim().is_empty()
                || policy.licence_id.as_deref().is_none_or(str::is_empty)
            {
                return refuse(RefusalReason::LicenceMissing, quarantine);
            }
        }
    }
    if !policy
        .source_jurisdictions_allowed
        .contains(&request.source_jurisdiction)
    {
        return refuse(RefusalReason::SourceJurisdictionNotAllowed, quarantine);
    }
    if !policy
        .requesting_jurisdictions_allowed
        .contains(&request.requesting_entity_jurisdiction)
    {
        return refuse(RefusalReason::RequestingJurisdictionNotAllowed, quarantine);
    }
    if policy.personal_data && policy.privacy_basis.is_none() {
        return refuse(RefusalReason::PrivacyBasisMissing, quarantine);
    }
    if !policy.robots.permits(&request.path) {
        return refuse(RefusalReason::RobotsDisallowed, quarantine);
    }
    if request.fetches_in_window >= policy.max_fetches_per_window {
        return refuse(RefusalReason::RateLimitExceeded, quarantine);
    }
    Ok(FetchAuthorization {
        source_id: policy.source_id.clone(),
        locator: request.locator.clone(),
        authorized_at: request.at,
        user_agent: policy.user_agent.clone(),
    })
}
