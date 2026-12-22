//! Operator presence by WebAuthn assertion over a challenge this API issued
//! (ADR 0120 decision 2; R12-GOV-6125).
//!
//! # The failure this closes
//!
//! Every credential `qip-api` accepted was a standing bearer token, so
//! [`crate::auth::Principal::authentication_instant`] refuses every signature
//! route: a token proves possession and nothing about a person at the
//! keyboard (ADR 0065). That refusal is correct and it left the capital-grant
//! route unreachable, so `qip_compliance::attestation`'s verifier — the one
//! place capital authority is checked against an enrolled key rather than an
//! enum anybody can write — had no caller in any shipped binary.
//!
//! # What is checked, in order, and what each check prevents
//!
//! 1. **The challenge's MAC**, under a key only this process holds, over the
//!    authenticated session that asked for it, the nonce, the issue instant,
//!    and the method, path and body digest of the act. The API keeps no table of challenges; a challenge it did not issue,
//!    or one issued for a different request, fails here.
//! 2. **The assertion**, by [`ApprovalVerifier::verify`]: age at most
//!    [`qip_compliance::attestation::ATTESTATION_MAX_AGE`], an unused nonce,
//!    an enrolled subject, `webauthn.get` over the digest of exactly this
//!    intent and challenge, the configured origin and relying party, user
//!    presence *and* verification, and the signature under the enrolled key.
//! 3. **The authority**, by [`check_attested`]: the *enrolled* ceiling, never
//!    a requested one, must permit the intent's class. A key enrolled at
//!    `operational` verifies perfectly and is still refused a capital intent.
//!
//! # What this does not do
//!
//! - It does not make a bearer token attested. [`crate::auth::Presence`]
//!   stays `Unattested` for every token; a route reaches attested authority
//!   only through [`OperatorPresence::attest`], whose product
//!   ([`AttestedApproval`]) has no public constructor.
//! - It does not open an order path. The verifier is called from the
//!   capital-grant route only (ADR 0120 §5).
//! - The used-nonce set is the verifier's, in memory. ADR 0120 item 6 asks
//!   for the nonce in the event log in the same append as the act; that is
//!   not built, and a restart inside a challenge's 120-second life forgets
//!   which nonces were spent. Recorded as remaining, not claimed.

use crate::http::Request;
use qip_compliance::attestation::{
    ApprovalVerifier, Assertion, AttestedApproval, Challenge, OperatorKeyDirectory,
    challenge_digest, check_attested,
};
use qip_contracts::action::{ActionIntent, AuthorityLevel};
use qip_core::Timestamp;
use qip_core::error::{Error, Result};
use qip_core::hash::{constant_time_eq, from_hex, hmac_sha256, sha256, to_hex};
use std::path::Path;
use std::sync::Mutex;

/// The header carrying the challenge back: `<nonce hex>.<issued_at secs>.<mac hex>`.
pub const CHALLENGE_HEADER: &str = "x-qip-challenge";

/// The header carrying the assertion:
/// `<authenticatorData hex>.<clientDataJSON hex>.<signature hex>.<subject>`.
/// The subject is last because ADR 0076's pattern admits `.` in it.
pub const ASSERTION_HEADER: &str = "x-qip-assertion";

const MAC_DOMAIN: &[u8] = b"qip-operator-challenge/v1";

/// The shortest challenge key accepted. Thirty-two bytes is the HMAC-SHA-256
/// block-size floor RFC 2104 recommends; a shorter key is refused rather than
/// padded.
pub const MINIMUM_CHALLENGE_KEY_BYTES: usize = 32;

/// The enrolment subdirectories and the ceiling each confers.
///
/// A key's ceiling is where its file sits, not anything in a request, so the
/// highest authority a person may attest is a reviewed fact about the image
/// (ADR 0120 decision 1). Only these two are read: a capital-class act needs
/// `capital`, and `operational` exists so the refusal of a lower key is a
/// property of a real enrolment rather than of a test fixture.
pub const ENROLMENT_LEVELS: [(&str, AuthorityLevel); 2] = [
    ("operational", AuthorityLevel::Operational),
    ("capital", AuthorityLevel::Capital),
];

/// A challenge as the API hands it out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IssuedChallenge {
    pub nonce: [u8; 16],
    pub issued_at: Timestamp,
    pub mac: [u8; 32],
    /// The 32 bytes the authenticator must sign as its WebAuthn challenge,
    /// hex: the digest of the intent's terms and this challenge.
    pub sign: [u8; 32],
}

impl IssuedChallenge {
    /// The value of [`CHALLENGE_HEADER`] that returns this challenge.
    pub fn header(&self) -> String {
        format!(
            "{}.{}.{}",
            to_hex(&self.nonce),
            self.issued_at.as_secs(),
            to_hex(&self.mac)
        )
    }
}

/// The verifier and the challenge key, held by the API alone.
pub struct OperatorPresence {
    challenge_key: Vec<u8>,
    verifier: Mutex<ApprovalVerifier>,
}

impl std::fmt::Debug for OperatorPresence {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The key is never printed.
        f.debug_struct("OperatorPresence").finish_non_exhaustive()
    }
}

fn push_prefixed(buffer: &mut Vec<u8>, part: &[u8]) {
    buffer.extend_from_slice(&(part.len() as u64).to_be_bytes());
    buffer.extend_from_slice(part);
}

fn mac_message(
    session: &str,
    nonce: &[u8; 16],
    issued_at: Timestamp,
    method: &str,
    path: &str,
    body_sha256: &[u8; 32],
) -> Vec<u8> {
    let mut message = MAC_DOMAIN.to_vec();
    push_prefixed(&mut message, session.as_bytes());
    push_prefixed(&mut message, nonce);
    push_prefixed(&mut message, &issued_at.as_secs().to_be_bytes());
    push_prefixed(&mut message, method.as_bytes());
    push_prefixed(&mut message, path.as_bytes());
    push_prefixed(&mut message, body_sha256);
    message
}

impl OperatorPresence {
    /// Assemble from an enrolled directory and a challenge key.
    pub fn new(
        directory: OperatorKeyDirectory,
        challenge_key: Vec<u8>,
        rp_id: &str,
        origin: &str,
    ) -> Result<Self> {
        if challenge_key.len() < MINIMUM_CHALLENGE_KEY_BYTES {
            return Err(Error::invalid(format!(
                "the operator challenge key is {} bytes; at least {MINIMUM_CHALLENGE_KEY_BYTES} \
                 are required, and a short key is refused rather than padded",
                challenge_key.len()
            )));
        }
        Ok(Self {
            challenge_key,
            verifier: Mutex::new(ApprovalVerifier::new(directory, rp_id, origin)?),
        })
    }

    /// Read the enrolment under `keys_dir`: one file per person in
    /// `operational/` or `capital/`, the file name the subject and the
    /// contents the hex P-256 point (ADR 0120 decision 1). A directory that
    /// enrols nobody is refused: a verifier with no keys would refuse every
    /// act while reading in the logs as configured.
    pub fn load_directory(keys_dir: &Path) -> Result<OperatorKeyDirectory> {
        let mut directory = OperatorKeyDirectory::new();
        let mut enrolled = 0usize;
        for (level_name, level) in ENROLMENT_LEVELS {
            let level_dir = keys_dir.join(level_name);
            if !level_dir.exists() {
                continue;
            }
            let entries = std::fs::read_dir(&level_dir).map_err(|error| {
                Error::io(format!("cannot read {}: {error}", level_dir.display()))
            })?;
            let mut names = Vec::new();
            for entry in entries {
                let entry = entry.map_err(|error| {
                    Error::io(format!("cannot read {}: {error}", level_dir.display()))
                })?;
                names.push(entry.path());
            }
            // Sorted so a duplicate across levels is refused the same way on
            // every start-up, whatever order the file system lists them in.
            names.sort();
            for path in names {
                let subject = path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .ok_or_else(|| {
                        Error::invalid(format!("{} is not a UTF-8 subject", path.display()))
                    })?
                    .to_string();
                let text = std::fs::read_to_string(&path).map_err(|error| {
                    Error::io(format!("cannot read {}: {error}", path.display()))
                })?;
                directory.enrol(&subject, text.trim(), level)?;
                enrolled += 1;
            }
        }
        if enrolled == 0 {
            return Err(Error::invalid(format!(
                "{} enrols no operator under operational/ or capital/; leave operator presence \
                 unconfigured instead, and every signature route refuses as before",
                keys_dir.display()
            )));
        }
        Ok(directory)
    }

    /// Issue a challenge for `method` and `path` with `body_sha256`, bound to
    /// `intent`'s terms and to `session`, the authenticated subject asking.
    /// `nonce` comes from the operating system's entropy in production
    /// ([`os_nonce`]); a test may pass its own.
    ///
    /// The session is in the MAC so a challenge is redeemable only by the
    /// credential that asked for it: a challenge leaked from one console
    /// session is refused on another, before any assertion is read.
    #[allow(clippy::too_many_arguments)]
    pub fn issue_challenge(
        &self,
        session: &str,
        method: &str,
        path: &str,
        body_sha256: &[u8; 32],
        intent: &ActionIntent,
        nonce: [u8; 16],
        now: Timestamp,
    ) -> IssuedChallenge {
        // Whole seconds: the instant travels in a header as seconds and the
        // digest the authenticator signs is over seconds, so the MAC is too.
        let issued_at = Timestamp::from_secs(now.as_secs());
        let mac = hmac_sha256(
            &self.challenge_key,
            &mac_message(session, &nonce, issued_at, method, path, body_sha256),
        );
        let sign = challenge_digest(intent, &Challenge { nonce, issued_at });
        IssuedChallenge {
            nonce,
            issued_at,
            mac,
            sign,
        }
    }

    /// Verify the challenge and assertion `request` carries, for `intent`,
    /// and admit it only if the enrolled authority permits the intent's
    /// class. Refuses naming the first check that fails.
    pub fn attest(
        &self,
        request: &Request,
        session: &str,
        intent: &ActionIntent,
        now: Timestamp,
    ) -> Result<AttestedApproval> {
        let challenge = self.check_challenge(request, session)?;
        let assertion = parse_assertion(request)?;
        let approval = self
            .verifier
            .lock()
            .map_err(|_| Error::invalid("the operator verifier is in an inconsistent state"))?
            .verify(intent, &challenge, &assertion, now)?;
        check_attested(intent, &approval)?;
        Ok(approval)
    }

    fn check_challenge(&self, request: &Request, session: &str) -> Result<Challenge> {
        let header = request.header(CHALLENGE_HEADER).ok_or_else(|| {
            Error::denied(format!(
                "no {CHALLENGE_HEADER} header; request a challenge at POST /operator-challenges"
            ))
        })?;
        let mut parts = header.split('.');
        let (Some(nonce), Some(issued_at), Some(mac), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(Error::denied(format!(
                "{CHALLENGE_HEADER} is not <nonce>.<issued_at>.<mac>"
            )));
        };
        let nonce: [u8; 16] = from_hex(nonce)
            .and_then(|bytes| bytes.try_into().ok())
            .ok_or_else(|| Error::denied("the challenge nonce is not 16 hex bytes"))?;
        let issued_at = issued_at
            .parse::<i64>()
            .map(Timestamp::from_secs)
            .map_err(|_| Error::denied("the challenge instant is not whole seconds"))?;
        let mac = from_hex(mac).ok_or_else(|| Error::denied("the challenge MAC is not hex"))?;
        let expected = hmac_sha256(
            &self.challenge_key,
            &mac_message(
                session,
                &nonce,
                issued_at,
                request.method.as_str(),
                &request.path,
                &sha256(&request.body),
            ),
        );
        if !constant_time_eq(&mac, &expected) {
            return Err(Error::denied(
                "the challenge was not issued by this API for this session, method, path and \
                 body; request a new one for the act you are sending",
            ));
        }
        Ok(Challenge { nonce, issued_at })
    }
}

fn parse_assertion(request: &Request) -> Result<Assertion> {
    let header = request.header(ASSERTION_HEADER).ok_or_else(|| {
        Error::denied(format!(
            "no {ASSERTION_HEADER} header; an attested act carries the authenticator's assertion"
        ))
    })?;
    let mut parts = header.splitn(4, '.');
    let (Some(data), Some(client), Some(signature), Some(subject)) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(Error::denied(format!(
            "{ASSERTION_HEADER} is not <authenticatorData>.<clientDataJSON>.<signature>.<subject>"
        )));
    };
    let hex = |field: &str, value: &str| {
        from_hex(value).ok_or_else(|| Error::denied(format!("the assertion's {field} is not hex")))
    };
    Ok(Assertion {
        subject: subject.to_string(),
        authenticator_data: hex("authenticatorData", data)?,
        client_data_json: hex("clientDataJSON", client)?,
        signature: hex("signature", signature)?,
    })
}

/// Sixteen bytes from the operating system's entropy, or a refusal: a
/// challenge with a predictable nonce is one an attacker can pre-compute.
pub fn os_nonce() -> Result<[u8; 16]> {
    use std::io::Read;
    let mut nonce: [u8; 16] = Default::default();
    std::fs::File::open("/dev/urandom")
        .and_then(|mut file| file.read_exact(&mut nonce))
        .map_err(|error| {
            Error::io(format!(
                "cannot read the operating system's entropy: {error}"
            ))
        })?;
    Ok(nonce)
}

/// The refusal every attested route gives on a deployment that enrols nobody.
pub const NOT_ENROLLED: &str = "this deployment enrols no operator key, so no act can be attested \
     (ADR 0120): enrol each person's WebAuthn key under the operator key directory and configure \
     the challenge key, relying-party id and origin; a standing bearer token cannot carry it \
     (ADR 0065)";

/// What `POST /operator-challenges` takes: the path of the act and the
/// SHA-256 of the exact body that will be sent with it. The method is
/// always `POST`, because every attested act is one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChallengeRequest {
    pub path: String,
    pub body_sha256: [u8; 32],
}

impl ChallengeRequest {
    const FIELDS: [&'static str; 2] = ["path", "body_sha256"];

    /// Parse, refusing an unknown key by position rather than echoing it.
    pub fn parse(body: &str) -> std::result::Result<Self, String> {
        let value: serde_json::Value =
            serde_json::from_str(body).map_err(|_| "the body is not a JSON object".to_string())?;
        let object = value
            .as_object()
            .ok_or_else(|| "the body is not a JSON object".to_string())?;
        if let Some(position) = object
            .keys()
            .position(|key| !Self::FIELDS.contains(&key.as_str()))
        {
            return Err(format!(
                "key {} of the body is not one of {:?}",
                position + 1,
                Self::FIELDS
            ));
        }
        let text = |name: &str| {
            object
                .get(name)
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| format!("`{name}` is required and must be a string"))
        };
        let path = text("path")?.to_string();
        let body_sha256 = from_hex(text("body_sha256")?)
            .and_then(|bytes| <[u8; 32]>::try_from(bytes).ok())
            .ok_or_else(|| "`body_sha256` must be 32 hex bytes".to_string())?;
        Ok(Self { path, body_sha256 })
    }
}

/// The challenge as JSON, with the canonical terms the console must render
/// verbatim (ADR 0120, "What it costs": the person sees the terms through the
/// console, so the API states them).
pub fn challenge_json(issued: &IssuedChallenge, intent: &ActionIntent) -> String {
    format!(
        r#"{{"header":{},"nonce":"{}","issued_at":{},"sign":"{}","terms":{{"opportunity":{},"instrument":{},"action_class":"{}"}}}}"#,
        crate::json::string(&issued.header()),
        to_hex(&issued.nonce),
        issued.issued_at.as_secs(),
        to_hex(&issued.sign),
        crate::json::string(intent.opportunity()),
        crate::json::string(intent.instrument()),
        intent.action_class().as_str(),
    )
}

/// The four settings operator presence is assembled from. Read by the
/// composition root; held here so the all-or-none rule is tested without the
/// process environment.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PresenceSettings {
    /// `QIP_OPERATOR_KEYS_DIR`: the enrolment directory.
    pub keys_dir: Option<String>,
    /// `QIP_OPERATOR_CHALLENGE_KEY` (or its `_FILE` projection): the
    /// challenge MAC key, hex.
    pub challenge_key_hex: Option<String>,
    /// `QIP_WEBAUTHN_RP_ID`: the relying-party id.
    pub rp_id: Option<String>,
    /// `QIP_WEBAUTHN_ORIGIN`: the console's origin, exactly.
    pub origin: Option<String>,
}

/// The variable names, in the order [`PresenceSettings`] holds them.
pub const PRESENCE_VARIABLES: [&str; 4] = [
    "QIP_OPERATOR_KEYS_DIR",
    "QIP_OPERATOR_CHALLENGE_KEY",
    "QIP_WEBAUTHN_RP_ID",
    "QIP_WEBAUTHN_ORIGIN",
];

impl PresenceSettings {
    /// `None` when none of the four is set: no operator is enrolled and every
    /// attested route refuses. A **partial** configuration stops the process
    /// rather than being read as either: a key directory without a challenge
    /// key is a deployment somebody meant to enrol, and serving it as
    /// unenrolled would hide the mistake behind a refusal that looks routine.
    pub fn assemble(&self) -> Result<Option<OperatorPresence>> {
        let values = [
            &self.keys_dir,
            &self.challenge_key_hex,
            &self.rp_id,
            &self.origin,
        ];
        let set: Vec<&str> = PRESENCE_VARIABLES
            .iter()
            .zip(values)
            .filter(|(_, value)| value.as_deref().is_some_and(|v| !v.trim().is_empty()))
            .map(|(name, _)| *name)
            .collect();
        if set.is_empty() {
            return Ok(None);
        }
        if set.len() != PRESENCE_VARIABLES.len() {
            let missing: Vec<&str> = PRESENCE_VARIABLES
                .iter()
                .copied()
                .filter(|name| !set.contains(name))
                .collect();
            return Err(Error::invalid(format!(
                "operator presence is partly configured: {} set and {} not; set all four or none",
                set.join(", "),
                missing.join(", ")
            )));
        }
        let (Some(keys_dir), Some(key_hex), Some(rp_id), Some(origin)) = (
            &self.keys_dir,
            &self.challenge_key_hex,
            &self.rp_id,
            &self.origin,
        ) else {
            return Err(Error::invalid(
                "operator presence settings changed while read",
            ));
        };
        let key = from_hex(key_hex.trim()).ok_or_else(|| {
            Error::invalid("QIP_OPERATOR_CHALLENGE_KEY is not hex; it is never printed")
        })?;
        let directory = OperatorPresence::load_directory(Path::new(keys_dir))?;
        OperatorPresence::new(directory, key, rp_id.trim(), origin.trim()).map(Some)
    }
}

/// The operator identity an attested approval stands for: the enrolled
/// person, the method `webauthn`, dated at the challenge's server-side issue
/// instant.
///
/// The one place outside `Principal::authentication_instant`'s refusal that
/// dates an `OperatorIdentity`, and it takes nothing but an
/// [`AttestedApproval`] — which only [`ApprovalVerifier::verify`] builds. It
/// lives here rather than in `routes.rs` so the route walk in
/// `tests/api.rs::no_route_dates_an_operator_identity_from_a_value_the_principal_carries`
/// keeps its rule unchanged: every identity a route builds itself is dated by
/// the refusing accessor. That test also pins this site — exactly one
/// `OperatorIdentity::verified(` here, dated by `approval.authenticated_at()`.
pub fn operator_identity(
    approval: &AttestedApproval,
) -> qip_risk_engine::autonomy::OperatorIdentity {
    qip_risk_engine::autonomy::OperatorIdentity::verified(
        approval.subject().to_string(),
        qip_compliance::attestation::ATTESTED_METHOD,
        approval.authenticated_at(),
    )
}

/// The body of `POST /capital/redemption-notices/:notice`: an amount as a
/// decimal string and the instant it falls due, and nothing else. The
/// declarer is never in the body; it is the person whose key attested.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RedemptionNoticeBody {
    /// The amount as the caller wrote it, checked to parse as an exact
    /// decimal. Text rather than a money type, because the application
    /// layer holds no field typed as money (`api_boundary.rs`); the route
    /// parses it once more into a local at the kernel call.
    pub amount: String,
    pub effective: Timestamp,
}

impl RedemptionNoticeBody {
    const FIELDS: [&'static str; 2] = ["amount", "effective"];

    /// Parse, refusing an unknown key by position, a JSON number for the
    /// amount (a float a parser rounded is not the amount declared), and an
    /// instant that is not RFC 3339.
    pub fn parse(body: &str) -> std::result::Result<Self, String> {
        let value: serde_json::Value = serde_json::from_str(body).map_err(|_| {
            "the body is not JSON; send {\"amount\": \"250000.00\", \"effective\": \
             \"2026-12-31T00:00:00Z\"}"
                .to_string()
        })?;
        let object = value
            .as_object()
            .ok_or_else(|| "the body is not a JSON object".to_string())?;
        if let Some(position) = object
            .keys()
            .position(|key| !Self::FIELDS.contains(&key.as_str()))
        {
            return Err(format!(
                "key {} of the body is not one of {:?}",
                position + 1,
                Self::FIELDS
            ));
        }
        let amount = match object.get("amount") {
            Some(serde_json::Value::String(text)) => {
                let text = text.trim();
                if qip_core::Decimal::parse(text).is_none() {
                    return Err("`amount` is not a decimal".to_string());
                }
                text.to_string()
            }
            Some(_) => {
                return Err(
                    "`amount` must be a JSON string such as \"250000.00\", never a number"
                        .to_string(),
                );
            }
            None => return Err("`amount` is required".to_string()),
        };
        let effective = object
            .get("effective")
            .and_then(serde_json::Value::as_str)
            .and_then(Timestamp::parse_rfc3339)
            .ok_or_else(|| "`effective` is required as an RFC 3339 instant".to_string())?;
        Ok(Self { amount, effective })
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;
    use qip_contracts::action::{ActionClass, ExecutableScope, Routed};
    use std::collections::BTreeMap;

    fn intent() -> ActionIntent {
        match ExecutableScope::new(["desk".to_string()]).route_with_class(
            "capital:desk@cell-1",
            "desk",
            ActionClass::Capital,
        ) {
            Routed::Executable(intent) => intent,
            Routed::Shadow(_) => panic!("the fixture intent routes to shadow"),
        }
    }

    fn presence() -> OperatorPresence {
        let mut directory = OperatorKeyDirectory::new();
        let point = format!("04{}", "11".repeat(64));
        directory
            .enrol("alice.chen", &point, AuthorityLevel::Capital)
            .expect("the fixture key enrols");
        OperatorPresence::new(directory, vec![7u8; 32], "rp.example.test", "https://rp")
            .expect("the fixture assembles")
    }

    fn request(challenge: &str) -> Request {
        let mut headers = BTreeMap::new();
        headers.insert(CHALLENGE_HEADER.to_string(), challenge.to_string());
        headers.insert(
            ASSERTION_HEADER.to_string(),
            "00.00.00.alice.chen".to_string(),
        );
        Request {
            method: crate::http::Method::Post,
            path: "/api/v1/strategies/desk/capital-grants".to_string(),
            query: BTreeMap::new(),
            headers,
            body: b"{}".to_vec(),
            peer: "127.0.0.1:1".to_string(),
        }
    }

    /// A challenge issued to one session is refused under another before
    /// any assertion is read, and the same challenge under its own session
    /// passes the MAC and reaches the assertion. The second half is the
    /// premise: without it a MAC that refused everything would pass.
    #[test]
    fn a_challenge_is_redeemable_only_by_the_session_it_was_issued_to() {
        let presence = presence();
        let now = Timestamp::from_secs(1_760_000_000);
        let nonce = os_nonce().expect("the operating system provides a nonce");
        let issued = presence.issue_challenge(
            "operator@dev",
            "POST",
            "/api/v1/strategies/desk/capital-grants",
            &sha256(b"{}"),
            &intent(),
            nonce,
            now,
        );
        let request = request(&issued.header());

        let other = presence
            .attest(&request, "viewer@dev", &intent(), now)
            .expect_err("another session's challenge must be refused");
        assert!(
            other
                .message()
                .contains("not issued by this API for this session"),
            "{}",
            other.message()
        );

        let own = presence
            .attest(&request, "operator@dev", &intent(), now)
            .expect_err("the fixture assertion is not a real signature");
        assert!(
            !own.message().contains("not issued by this API"),
            "the issuing session's challenge must pass the MAC: {}",
            own.message()
        );
    }

    /// A key shorter than the HMAC floor is refused, not padded.
    #[test]
    fn a_short_challenge_key_is_refused() {
        let refusal = OperatorPresence::new(
            OperatorKeyDirectory::new(),
            vec![7u8; MINIMUM_CHALLENGE_KEY_BYTES - 1],
            "rp",
            "https://rp",
        )
        .expect_err("a 31-byte key must be refused");
        assert!(
            refusal.message().contains("at least 32"),
            "{}",
            refusal.message()
        );
    }
}
