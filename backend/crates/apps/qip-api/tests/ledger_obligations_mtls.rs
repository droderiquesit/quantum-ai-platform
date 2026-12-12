//! R12-CAPITAL-4086, decision 33.315: qip-api reads qip-ledgerd's
//! obligations over mutual TLS, as a CA Service requester like the other
//! socket-owning binaries, because a deployed ledger serves its read API on
//! nothing else.
//!
//! Four properties, through the production `LedgerObligationsReader::
//! from_lookup`: plaintext to a host that is not loopback is refused at
//! start; an `https` URL with no workload certificate, or with one whose
//! files are missing, stops the process at start with no fallback; and a
//! round trip against an mTLS server on the in-tree certificate fixture
//! (minted in memory, no key committed) returns the ledger's reading, while
//! a client certificate from another authority is refused by the server.
//!
//! Mutations: admit any `http://` host (the non-loopback refusal fails);
//! fall back to plaintext when no certificate source exists (the
//! no-certificate refusal fails); build the TLS client without the workload
//! identity — server-authenticated only (the server refuses the handshake
//! and the round trip fails).

#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

#[path = "../../../libs/qip-transport/tests/support/certs.rs"]
mod certs;

use qip_api::ledger_obligations::{LedgerObligationsReader, URL_VARIABLE};
use qip_contracts::ledger::{Account, LedgerObligations};
use qip_core::deployment::Deployment;
use qip_core::{Clock, SystemClock, Timestamp, dec};
use qip_transport::server::{Handler, Request, Response, Server, ServerLimits};
use qip_transport::tls::{PeerNames, TlsServer, WorkloadIdentity};
use std::collections::BTreeMap;

use std::sync::Arc;

fn clock() -> Arc<dyn Clock> {
    Arc::new(SystemClock)
}

fn lookup(vars: &[(&str, String)]) -> impl Fn(&str) -> Option<String> {
    let map: BTreeMap<String, String> = vars
        .iter()
        .map(|(k, v)| ((*k).to_string(), v.clone()))
        .collect();
    move |name| map.get(name).cloned()
}

#[test]
fn plaintext_to_a_host_that_is_not_loopback_is_refused_at_start() {
    let refused = LedgerObligationsReader::from_lookup(
        &lookup(&[(URL_VARIABLE, "http://10.0.38.10:8443".to_string())]),
        Deployment::Dev,
        clock(),
    )
    .expect_err("plaintext to the ledger's internal address");
    assert!(
        refused.message().contains("not loopback"),
        "{}",
        refused.message()
    );
    // Premise, the admitting half: a developer's own loopback is plaintext.
    for loopback in [
        "http://127.0.0.1:8443",
        "http://localhost:8443",
        "http://[::1]:8443",
    ] {
        LedgerObligationsReader::from_lookup(
            &lookup(&[(URL_VARIABLE, loopback.to_string())]),
            Deployment::Local,
            clock(),
        )
        .unwrap_or_else(|error| panic!("{loopback}: {}", error.message()));
    }
}

#[test]
fn an_https_ledger_with_no_or_missing_workload_certificate_stops_the_process() {
    let none = LedgerObligationsReader::from_lookup(
        &lookup(&[(URL_VARIABLE, "https://ledger.internal:8443".to_string())]),
        Deployment::Dev,
        clock(),
    )
    .expect_err("no certificate source");
    assert!(!none.message().is_empty());

    let missing = LedgerObligationsReader::from_lookup(
        &lookup(&[
            (URL_VARIABLE, "https://ledger.internal:8443".to_string()),
            ("QIP_TLS_MODE", "mtls".to_string()),
            (
                "QIP_TLS_CERTIFICATE_CHAIN_PATH",
                "/nonexistent/chain.pem".to_string(),
            ),
            (
                "QIP_TLS_PRIVATE_KEY_PATH",
                "/nonexistent/key.pem".to_string(),
            ),
            (
                "QIP_TLS_TRUST_ROOTS_PATH",
                "/nonexistent/roots.pem".to_string(),
            ),
        ]),
        Deployment::Local,
        clock(),
    )
    .expect_err("certificate files that do not exist");
    assert!(
        missing.message().contains("nonexistent"),
        "{}",
        missing.message()
    );
}

struct Obligations(String);

impl Handler for Obligations {
    fn handle(&self, request: &Request) -> Response {
        assert!(request.path.starts_with("/api/v1/ledger/obligations"));
        Response::json(200, self.0.clone())
    }
}

fn write(dir: &std::path::Path, name: &str, text: &str) -> String {
    let path = dir.join(name);
    std::fs::write(&path, text).unwrap();
    path.to_string_lossy().into_owned()
}

#[test]
fn the_reader_round_trips_over_mutual_tls_and_a_foreign_certificate_is_refused() {
    let ca = certs::authority("qip test pool");
    let server = certs::leaf(&ca, 2, "localhost");
    let client = certs::leaf(&ca, 3, "qip-api-dev.project.iam.gserviceaccount.com");
    let elsewhere = certs::authority("another pool");
    let foreign = certs::leaf(&elsewhere, 4, "qip-api-dev.project.iam.gserviceaccount.com");

    let at = Timestamp::from_secs(1_760_000_000);
    let balances: BTreeMap<(Account, String), qip_core::Decimal> = [(
        (
            Account::Margin {
                venue: "XNYS".to_string(),
            },
            "USD".to_string(),
        ),
        dec!("125000"),
    )]
    .into_iter()
    .collect();
    let reading = LedgerObligations::from_balances(&balances, "USD", at).unwrap();
    let body = serde_json::to_string(&reading).unwrap();

    let serve = |connections: usize| {
        let identity = WorkloadIdentity::from_pem(
            server.certificate_pem().as_bytes(),
            server.key_pem().as_bytes(),
            ca.certificate_pem().as_bytes(),
        )
        .unwrap();
        let bound = Server::bind_tls(
            "127.0.0.1:0",
            Arc::new(Obligations(body.clone())),
            ServerLimits::default(),
            TlsServer {
                config: identity.server_config().unwrap(),
                peers: PeerNames::default(),
            },
        )
        .unwrap();
        let port = bound
            .local_address()
            .unwrap()
            .rsplit_once(':')
            .unwrap()
            .1
            .to_string();
        let thread = std::thread::spawn(move || {
            for _ in 0..connections {
                let _ = bound.serve_once();
            }
        });
        (port, thread)
    };

    let dir = std::env::temp_dir().join(format!("qip-api-ledger-mtls-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let reader_for = |leaf: &certs::Minted, port: &str| {
        LedgerObligationsReader::from_lookup(
            &lookup(&[
                (URL_VARIABLE, format!("https://localhost:{port}")),
                ("QIP_TLS_MODE", "mtls".to_string()),
                (
                    "QIP_TLS_CERTIFICATE_CHAIN_PATH",
                    write(&dir, &format!("{port}-chain.pem"), &leaf.certificate_pem()),
                ),
                (
                    "QIP_TLS_PRIVATE_KEY_PATH",
                    write(&dir, &format!("{port}-key.pem"), &leaf.key_pem()),
                ),
                (
                    "QIP_TLS_TRUST_ROOTS_PATH",
                    write(&dir, &format!("{port}-roots.pem"), &ca.certificate_pem()),
                ),
            ]),
            Deployment::Local,
            clock(),
        )
        .unwrap()
    };

    let (port, thread) = serve(1);
    let read = reader_for(&client, &port)
        .read(at)
        .expect("a reading over mutual TLS")
        .expect("the URL is set");
    thread.join().unwrap();
    assert_eq!(read, reading);

    let (port, thread) = serve(1);
    let refused = reader_for(&foreign, &port).read(at);
    thread.join().unwrap();
    assert!(refused.is_err(), "a foreign client certificate was served");
    let _removed = std::fs::remove_dir_all(&dir);
}

/// Security read of 33.315, finding (a). The first version of the gate split
/// the authority on its last colon, so `http://localhost:80@evil.example`
/// read as host `localhost` and was admitted as loopback. The gate now reads
/// the host through the client's own parser, which refuses userinfo, so
/// every host-confusion form is refused at start, and none reaches a socket.
///
/// Mutation: restore the hand-split host (`rsplit_once(':')` over the
/// authority) in place of `Url::parse(..).host()` — the first two forms are
/// admitted and this test fails on them.
#[test]
fn userinfo_and_host_confusion_forms_are_refused_as_not_loopback() {
    for confused in [
        "http://localhost:80@evil.example",
        "http://127.0.0.1:8443@evil.example",
        "http://localhost@evil.example:8443",
        "http://evil.example#@127.0.0.1:8443",
        "http://[::1]@evil.example",
        "https://localhost:443@evil.example",
    ] {
        let refused = LedgerObligationsReader::from_lookup(
            &lookup(&[(URL_VARIABLE, confused.to_string())]),
            Deployment::Local,
            clock(),
        )
        .map(|_| ())
        .expect_err(confused);
        assert!(
            refused
                .message()
                .starts_with("configuration: QIP_LEDGERD_URL"),
            "{confused}: {}",
            refused.message()
        );
    }
}

/// Security read of 33.315, finding (b). Each socket operation has a
/// one-second timeout, and that does not bound the read: a peer sending one
/// byte every 400 ms never trips it. The read as a whole is bounded by
/// `TOTAL_DEADLINE`, and while the abandoned worker still runs a second read
/// refuses rather than start another thread.
///
/// Mutations: wait on the channel with no deadline (`recv()`) — the read
/// takes the dribble's full length and the elapsed assertion fails; drop the
/// in-flight check — the second read starts and the "still running"
/// assertion fails.
#[test]
fn a_ledger_that_dribbles_its_answer_is_abandoned_at_the_total_deadline() {
    use qip_api::ledger_obligations::TOTAL_DEADLINE;
    use std::io::{Read, Write};
    use std::time::{Duration, Instant};

    const ANSWER: &[u8] = b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\n{}";
    const GAP: Duration = Duration::from_millis(400);
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        for stream in listener.incoming().take(1) {
            let mut stream = stream.unwrap();
            let mut buffer = [0_u8; 4096];
            let _ = stream.read(&mut buffer);
            // A valid status line, one byte at a time, each well inside the
            // one-second read timeout, for longer than the total deadline.
            for byte in ANSWER {
                if stream.write_all(&[*byte]).is_err() {
                    return;
                }
                std::thread::sleep(GAP);
            }
        }
    });
    let reader = LedgerObligationsReader::new(Some(format!("http://{address}")));
    let started = Instant::now();
    let error = reader
        .read(Timestamp::from_secs(1_767_225_600))
        .expect_err("a dribbled answer");
    let elapsed = started.elapsed();
    // Premise: the dribble outlasts the deadline, so only the deadline ends it.
    assert!(GAP * u32::try_from(ANSWER.len()).unwrap() > TOTAL_DEADLINE * 2);
    assert!(
        elapsed < TOTAL_DEADLINE + Duration::from_millis(750),
        "the read took {elapsed:?}: {error}"
    );
    assert!(error.contains("deadline"), "{error}");
    let second = reader
        .read(Timestamp::from_secs(1_767_225_600))
        .expect_err("the first worker is still dribbling");
    assert!(second.contains("still running"), "{second}");
}
