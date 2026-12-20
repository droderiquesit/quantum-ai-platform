//! R12-SEC-8100: on a listener configured with a peer-account table the
//! certificate SAN, mapped to a GCP service account, is the caller's identity
//! on every route, and a bearer token authorises nothing there. Before this a
//! token stolen from a mounted file was a producer on every non-admin route
//! even over mutual TLS.
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use qip_core::{Clock, SystemClock, sha256_hex};
use qip_events::event_fabric::catalogue::Catalogue;
use qip_events::event_fabric::policy::StreamPolicy;
use qip_storage::segment::log::SegmentLogConfig;
use qip_streaming::event_fabric::broker::Broker;
use qip_streaming::event_fabric::peer_accounts::PeerAccounts;
use qip_streaming::event_fabric::service::{SegmentConfigFor, Service, TopiclessStreams};
use qip_transport::event_fabric::auth::IdentityTable;
use qip_transport::event_fabric::protocol::{ProducerInitRequest, Request, Route, encode_request};

const STREAM: &str = "telemetry.topicless";
const AGENT: &str = "agent:telemetry-1";
const TOKEN: &str = "fixture-token-for-the-agent-000000000000000000000000";
const SAN: &str = "telemetry-1.fabric.internal";
const ACCOUNT: &str = "telemetry-1@qip-dev.iam.gserviceaccount.com";

static DIRECTORIES: AtomicU64 = AtomicU64::new(0);

fn service(accounts: Option<PeerAccounts>) -> Service {
    let unique = DIRECTORIES.fetch_add(1, Ordering::Relaxed);
    let dir: PathBuf =
        std::env::temp_dir().join(format!("qip-peer-accounts-{}-{unique}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let json = format!(
        r#"{{"streams":[{{"name":"{STREAM}","qos_class":"p4_telemetry","partition_key":"cell",
            "ordering":"per_partition","retention":"derived_state","replication_factor":1,
            "mirroring":"none","overload_policy":"sample_or_shed","ack_profile":"none",
            "byte_quota_per_producer":262144,"message_quota_per_producer":4096,
            "lag_limit":4096,"entitlement_dataset":"qip-test","entitlement_usage":"research",
            "seal_age_ms":5000,"peak_bytes_per_second":262144,"topics":[]}}],
            "grants":[{{"identity":"{AGENT}","stream":"{STREAM}","permission":"produce","key_scope":"any"}}]}}"#
    );
    let catalogue = Catalogue::parse(json.as_bytes()).unwrap();
    let identities =
        IdentityTable::parse(&format!("{AGENT} {}\n", sha256_hex(TOKEN.as_bytes()))).unwrap();
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let broker = Arc::new(Broker::open(dir, clock.clone()).unwrap());
    let segments: SegmentConfigFor = Arc::new(move |policy: &StreamPolicy| {
        SegmentLogConfig::new(clock.clone()).with_archive_required(policy.archive_required())
    });
    let service = Service::new(
        broker,
        identities,
        &catalogue,
        1,
        segments,
        TopiclessStreams::AdmitNone,
    )
    .unwrap();
    match accounts {
        Some(accounts) => service.with_peer_accounts(accounts),
        None => service,
    }
}

fn table() -> PeerAccounts {
    PeerAccounts::new([(SAN.to_string(), ACCOUNT.to_string(), AGENT.to_string())]).unwrap()
}

fn init_body() -> Vec<u8> {
    encode_request(&Request::ProducerInit(ProducerInitRequest {
        stream: STREAM.to_string(),
        partition: 0,
        producer_id: AGENT.to_string(),
    }))
    .unwrap()
}

fn status(service: &Service, bearer: bool, peer: Option<&str>) -> u16 {
    let header = format!("Bearer {TOKEN}");
    service
        .handle(
            bearer.then_some(header.as_str()),
            peer,
            Route::ProducerInit.path(),
            &init_body(),
        )
        .status
}

/// Mutations, run and restored (reader r114): drop the `peer_accounts` branch
/// in `Service::handle` (the `if let Some(accounts) = &self.peer_accounts`
/// arm) and the mapped certificate's 200 becomes a 401, so this fails, as do
/// the bearer and admin-route tests; the table is what authorises here.
#[test]
fn a_certificate_mapped_to_a_service_account_is_authorised_with_no_token() {
    // Premise: the same request is refused with neither credential, so the
    // 200 below is the mapping's doing and not an open route.
    assert_eq!(status(&service(None), false, None), 401);
    assert_eq!(status(&service(Some(table())), false, Some(SAN)), 200);
}

/// Mutations, run and restored (reader r114): make `resolve`'s `Err` fall back
/// to the bearer in `Service::handle` and the 403 for a bearer beside an
/// unmapped certificate becomes a 200, so this fails; drop the table branch
/// altogether and the bearer is accepted on a strict listener.
#[test]
fn a_valid_bearer_token_authorises_nothing_where_certificates_are_required() {
    // Premise: the token is genuine — without a table it is accepted.
    assert_eq!(status(&service(None), true, None), 200);
    let strict = service(Some(table()));
    assert_eq!(status(&strict, true, None), 403);
    assert_eq!(status(&strict, true, Some("other.fabric.internal")), 403);
}

#[test]
fn the_table_refuses_a_malformed_account_a_duplicate_san_and_a_shared_identity() {
    let row = |san: &str, account: &str, identity: &str| {
        (san.to_string(), account.to_string(), identity.to_string())
    };
    assert!(PeerAccounts::new([row("a", "a@gmail.com", "x")]).is_err());
    assert!(
        PeerAccounts::new([row("a", "a@a-long-host-that-is-not-iam.example.com", "x")]).is_err()
    );
    assert!(PeerAccounts::new([row("a", ACCOUNT, "x"), row("a", ACCOUNT, "y")]).is_err());
    assert!(PeerAccounts::new([row("a", ACCOUNT, "x"), row("b", ACCOUNT, "x")]).is_err());
    assert!(PeerAccounts::new(Vec::<(String, String, String)>::new()).is_err());
}

/// The committed text form: three fields a row, comments and blanks skipped, and
/// a row of any other width refused naming its line.
///
/// Mutation: let `parse` take the first two fields of a short row and the
/// two-field refusal below passes; stop skipping `#` lines and the comment
/// fails the three-field rule.
#[test]
fn the_table_reads_from_committed_text_and_refuses_a_row_that_is_not_three_fields() {
    let text = "# the broker's callers\n\
                ledgerd.p.iam.gserviceaccount.com ledgerd@p.iam.gserviceaccount.com ledger\n\
                \n\
                fastbrain.p.iam.gserviceaccount.com fastbrain@p.iam.gserviceaccount.com reflex:desk\n";
    let table = PeerAccounts::parse(text).expect("a committed table parses");
    assert_eq!(
        table
            .resolve(Some("fastbrain.p.iam.gserviceaccount.com"))
            .unwrap()
            .identity,
        "reflex:desk"
    );
    assert!(
        table
            .resolve(Some("nobody.p.iam.gserviceaccount.com"))
            .is_err()
    );
    let short = PeerAccounts::parse("ledgerd.p.iam.gserviceaccount.com ledger\n")
        .expect_err("a two-field row was read");
    assert!(short.message().contains("line 1"), "{}", short.message());
    // A fourth field is a row somebody meant differently, not a row to trim.
    assert!(
        PeerAccounts::parse(
            "ledgerd.p.iam.gserviceaccount.com ledgerd@p.iam.gserviceaccount.com ledger extra\n"
        )
        .is_err(),
        "a four-field row was read as three"
    );
    assert!(
        PeerAccounts::parse("# only a comment\n").is_err(),
        "an empty table is refused"
    );
}

// --- R12-SEC-8100, reader r114: the admin routes and the admission class ---

const OUTCOMES: &str = "outcomes.priority";
const OPERATOR: &str = "operator:desk";
const OPERATOR_TOKEN: &str = "fixture-token-for-the-operator-0000000000000000000";
const OPERATOR_SAN: &str = "operator.fabric.internal";
const OPERATOR_ACCOUNT: &str = "operator@qip-dev.iam.gserviceaccount.com";
const PRIORITY: &str = "ledger";
const PRIORITY_TOKEN: &str = "fixture-token-for-the-ledger-000000000000000000000";
const PRIORITY_SAN: &str = "ledger-1.fabric.internal";
const PRIORITY_ACCOUNT: &str = "ledger-1@qip-dev.iam.gserviceaccount.com";

/// A service with an admin grant for the operator on the telemetry stream, a
/// produce grant for the agent on it (no Admin), and a consume grant for a
/// third identity on a P1 stream, which is what earns `Priority`.
fn admin_service(accounts: Option<PeerAccounts>) -> Service {
    let unique = DIRECTORIES.fetch_add(1, Ordering::Relaxed);
    let dir: PathBuf =
        std::env::temp_dir().join(format!("qip-peer-admin-{}-{unique}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let json = format!(
        r#"{{"streams":[{{"name":"{STREAM}","qos_class":"p4_telemetry","partition_key":"cell",
            "ordering":"per_partition","retention":"derived_state","replication_factor":1,
            "mirroring":"none","overload_policy":"sample_or_shed","ack_profile":"none",
            "byte_quota_per_producer":262144,"message_quota_per_producer":4096,
            "lag_limit":4096,"entitlement_dataset":"qip-test","entitlement_usage":"research",
            "seal_age_ms":5000,"peak_bytes_per_second":262144,"topics":[]}},
            {{"name":"{OUTCOMES}","qos_class":"p1_outcomes","partition_key":"cell",
            "ordering":"per_partition","retention":"derived_state","replication_factor":1,
            "mirroring":"none","overload_policy":"refuse_producer","ack_profile":"archived",
            "byte_quota_per_producer":262144,"message_quota_per_producer":4096,
            "lag_limit":4096,"entitlement_dataset":"qip-test","entitlement_usage":"research",
            "seal_age_ms":5000,"peak_bytes_per_second":262144,"topics":[]}}],
            "grants":[
            {{"identity":"{AGENT}","stream":"{STREAM}","permission":"produce","key_scope":"any"}},
            {{"identity":"{OPERATOR}","stream":"{STREAM}","permission":"admin","key_scope":"any"}},
            {{"identity":"{PRIORITY}","stream":"{OUTCOMES}","permission":"consume","key_scope":"any"}}]}}"#
    );
    let catalogue = Catalogue::parse(json.as_bytes()).unwrap();
    let identities = IdentityTable::parse(&format!(
        "{AGENT} {}\n{OPERATOR} {}\n{PRIORITY} {}\n",
        sha256_hex(TOKEN.as_bytes()),
        sha256_hex(OPERATOR_TOKEN.as_bytes()),
        sha256_hex(PRIORITY_TOKEN.as_bytes())
    ))
    .unwrap();
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let broker = Arc::new(Broker::open(dir, clock.clone()).unwrap());
    let segments: SegmentConfigFor = Arc::new(move |policy: &StreamPolicy| {
        SegmentLogConfig::new(clock.clone()).with_archive_required(policy.archive_required())
    });
    let service = Service::new(
        broker,
        identities,
        &catalogue,
        1,
        segments,
        TopiclessStreams::AdmitNone,
    )
    .unwrap();
    match accounts {
        Some(accounts) => service.with_peer_accounts(accounts),
        None => service,
    }
}

fn three_accounts() -> PeerAccounts {
    PeerAccounts::new([
        (SAN.to_string(), ACCOUNT.to_string(), AGENT.to_string()),
        (
            OPERATOR_SAN.to_string(),
            OPERATOR_ACCOUNT.to_string(),
            OPERATOR.to_string(),
        ),
        (
            PRIORITY_SAN.to_string(),
            PRIORITY_ACCOUNT.to_string(),
            PRIORITY.to_string(),
        ),
    ])
    .unwrap()
}

fn admin_status(
    service: &Service,
    bearer: Option<&str>,
    peer: Option<&str>,
    isolate: bool,
) -> (u16, &'static str) {
    let (route, body) = if isolate {
        (
            Route::AdminIsolate,
            encode_request(&Request::AdminIsolate(
                qip_transport::event_fabric::protocol::AdminIsolateRequest {
                    stream: STREAM.to_string(),
                    partition: 0,
                    operator: peer_identity_for(peer).to_string(),
                    reason: "fixture isolation".to_string(),
                },
            ))
            .unwrap(),
        )
    } else {
        (
            Route::AdminRelease,
            encode_request(&Request::AdminRelease(
                qip_transport::event_fabric::protocol::AdminReleaseRequest {
                    stream: STREAM.to_string(),
                    partition: 0,
                    operator: peer_identity_for(peer).to_string(),
                },
            ))
            .unwrap(),
        )
    };
    let header = bearer.map(|token| format!("Bearer {token}"));
    let handled = service.handle(header.as_deref(), peer, route.path(), &body);
    (handled.status, handled.observation.outcome)
}

/// The identity a SAN maps to in [`three_accounts`], which an operator action
/// has to name as itself.
fn peer_identity_for(peer: Option<&str>) -> &'static str {
    match peer {
        Some(OPERATOR_SAN) => OPERATOR,
        Some(SAN) => AGENT,
        _ => OPERATOR,
    }
}

/// On a listener with a peer table the admin routes are authorised by the
/// certificate too: a bearer alone gets 403, a mapped SAN without the Admin
/// grant is refused, and a mapped SAN with it succeeds, for isolate and release
/// both. Before this test only the produce route was proven, and the admin
/// routes' separate branch (`peer_identity.filter(admin)`) is the one a stolen
/// operator token would have used.
///
/// Premise asserted first: without the table the operator's bearer alone is
/// enough on both routes, so the 403 below is the table's doing.
///
/// Mutations, run: let `handle` fall back to the bearer path when the table
/// refuses the peer (the 403 becomes 200 for a bearer alone); resolve the peer
/// and then ignore the account's identity (the SAN without the Admin grant
/// succeeds).
#[test]
fn a_peer_table_authorises_the_admin_routes_by_certificate_and_refuses_a_bearer() {
    let open = admin_service(None);
    assert_eq!(
        admin_status(&open, Some(OPERATOR_TOKEN), None, true),
        (200, "success"),
        "premise: the operator's bearer isolates with no table"
    );
    assert_eq!(
        admin_status(&open, Some(OPERATOR_TOKEN), None, false),
        (200, "success"),
        "premise: and releases"
    );
    let strict = admin_service(Some(three_accounts()));
    for isolate in [true, false] {
        assert_eq!(
            admin_status(&strict, Some(OPERATOR_TOKEN), None, isolate).0,
            403,
            "a bearer alone authorised an admin route under a peer table (isolate={isolate})"
        );
        assert_eq!(
            admin_status(
                &strict,
                Some(OPERATOR_TOKEN),
                Some("other.fabric.internal"),
                isolate
            )
            .0,
            403,
            "a bearer beside an unmapped certificate authorised an admin route"
        );
        let without_grant = admin_status(&strict, None, Some(SAN), isolate);
        assert_eq!(
            without_grant.1, "refused",
            "a mapped SAN without the Admin grant exercised an admin route (isolate={isolate})"
        );
    }
    assert_eq!(
        admin_status(&strict, None, Some(OPERATOR_SAN), true),
        (200, "success"),
        "a mapped SAN with the Admin grant could not isolate"
    );
    assert_eq!(
        admin_status(&strict, None, Some(OPERATOR_SAN), false),
        (200, "success"),
        "and could not release"
    );
}

/// Under a peer table the admission class follows the certificate's mapped
/// identity and nothing else: a P1 identity's SAN is `Priority` whatever bearer
/// rides beside it, and an unmapped SAN is `Bulk` even with a valid P1 bearer.
/// Without the table the bearer decides, which is the premise asserted first.
///
/// Mutation, run: skip the table branch in `admission_class` (the bearer is
/// consulted first) and the second assertion fails, a Bulk bearer's request
/// riding a Priority certificate classed Bulk.
#[test]
fn admission_class_under_a_peer_table_follows_the_certificate_identity() {
    use qip_transport::server::AdmissionClass;
    let open = admin_service(None);
    let priority_bearer = format!("Bearer {PRIORITY_TOKEN}");
    let agent_bearer = format!("Bearer {TOKEN}");
    assert_eq!(
        open.admission_class(Some(&priority_bearer), None),
        AdmissionClass::Priority,
        "premise: without a table the P1 bearer is Priority"
    );
    assert_eq!(
        open.admission_class(Some(&agent_bearer), None),
        AdmissionClass::Bulk,
        "premise: and the telemetry bearer is Bulk"
    );
    let strict = admin_service(Some(three_accounts()));
    assert_eq!(
        strict.admission_class(Some(&agent_bearer), Some(PRIORITY_SAN)),
        AdmissionClass::Priority,
        "the class is the mapped identity's, whatever bearer rides beside the certificate"
    );
    assert_eq!(
        strict.admission_class(Some(&priority_bearer), Some(SAN)),
        AdmissionClass::Bulk,
        "a P1 bearer on a telemetry certificate took the bearer's class"
    );
    assert_eq!(
        strict.admission_class(Some(&priority_bearer), Some("other.fabric.internal")),
        AdmissionClass::Bulk,
        "an unmapped certificate with a valid P1 bearer must be Bulk"
    );
    assert_eq!(
        strict.admission_class(Some(&priority_bearer), None),
        AdmissionClass::Bulk,
        "no certificate at all, under a table, is Bulk"
    );
}

/// R12-FABRIC-1027, decision 33.520. The broker records a produce under the
/// authenticated identity that made it, so a check can ask whether the desk's two
/// shippers have shipped without reading either brain (their ingress is internal
/// only). The identity is the table's name for the caller: the SAN's mapped
/// identity on a certificate listener, the token's on a bearer one, and absent
/// on a request refused before the caller is known; it is never the caller's
/// own string, so a series labelled by it has the table's cardinality.
///
/// Mutation: drop `seen.identity = Some(identity.clone())` in `Service::handle`
/// and every `Some` below becomes `None`; set it before authentication (to the
/// peer's own name) and the refused case no longer reads `None`.
#[test]
fn the_observation_names_the_identity_the_caller_was_authenticated_as_and_none_when_refused() {
    let observed = |service: &Service, bearer: bool, peer: Option<&str>| {
        let header = format!("Bearer {TOKEN}");
        service
            .handle(
                bearer.then_some(header.as_str()),
                peer,
                Route::ProducerInit.path(),
                &init_body(),
            )
            .observation
            .identity
    };
    // A certificate listener: the SAN's mapped identity, whatever the peer string was.
    assert_eq!(
        observed(&service(Some(table())), false, Some(SAN)),
        Some(AGENT.to_string())
    );
    // A bearer listener: the token table's name.
    assert_eq!(
        observed(&service(None), true, None),
        Some(AGENT.to_string())
    );
    // Refused before the caller is known: no identity, and a peer's own name is not one.
    assert_eq!(
        observed(&service(None), false, Some("typo.fabric.internal")),
        None
    );
    assert_eq!(
        observed(
            &service(Some(table())),
            false,
            Some("other.fabric.internal")
        ),
        None
    );
    assert_eq!(observed(&service(Some(table())), true, None), None);
}
