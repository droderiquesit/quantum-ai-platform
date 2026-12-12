//! R12-LEDGER-10185: the custody-halt intake is served only over mutual TLS
//! and admits qip-ledgerd's certificate alone, through the production
//! `halt_intake::bind` on the in-tree certificate fixture (minted in memory,
//! no key committed).
//!
//! The ledger's certificate reaches the handler; here the intake has no mesh,
//! so the handler answers 503 and says the halt stays in the ledger's
//! outbox, which is the proof the request was admitted. A certificate from
//! the same pool naming another workload is refused by the listener before
//! the handler runs: being in the pool is not being the ledger.
//!
//! Mutation: bind the intake with `PeerNames::default()` instead of
//! `settings.peer_names()` (the other workload's certificate is admitted and
//! the refusal assertion fails).

#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

#[path = "../../../libs/qip-transport/tests/support/certs.rs"]
mod certs;

use qip_api::halt_intake::{ADDRESS_VARIABLE, ADMITTED_VARIABLE, IntakeSettings, PATH, bind};
use qip_contracts::policy::HaltCommand;
use qip_core::deployment::Deployment;
use qip_core::{Clock, SystemClock, Timestamp};
use qip_transport::ClientLimits;
use qip_transport::http::{HttpRequest, Method, TlsHttpClient};
use qip_transport::tls::WorkloadIdentity;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

const LEDGER: &str = "qip-dev-ledgerd.paper.iam.gserviceaccount.com";
const OTHER: &str = "qip-dev-fabricd.paper.iam.gserviceaccount.com";

fn write(dir: &std::path::Path, name: &str, text: &str) -> String {
    let path = dir.join(name);
    std::fs::write(&path, text).unwrap();
    path.to_string_lossy().into_owned()
}

fn client_for(leaf: &certs::Minted, ca: &certs::Minted) -> TlsHttpClient {
    let identity = WorkloadIdentity::from_pem(
        leaf.certificate_pem().as_bytes(),
        leaf.key_pem().as_bytes(),
        ca.certificate_pem().as_bytes(),
    )
    .unwrap();
    TlsHttpClient::new(
        ClientLimits {
            connect_timeout: Duration::from_secs(2),
            read_timeout: Duration::from_secs(2),
            write_timeout: Duration::from_secs(2),
            ..ClientLimits::default()
        },
        identity.client_config().unwrap(),
    )
}

#[test]
fn the_intake_admits_the_ledgers_certificate_and_its_listener_refuses_another_workloads() {
    let ca = certs::authority("qip test pool");
    let server = certs::leaf(&ca, 2, "localhost");
    let ledger = certs::leaf(&ca, 3, LEDGER);
    let other = certs::leaf(&ca, 4, OTHER);

    let dir = std::env::temp_dir().join(format!("qip-api-halt-intake-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let vars: BTreeMap<&str, String> = [
        (ADDRESS_VARIABLE, "127.0.0.1:0".to_string()),
        (ADMITTED_VARIABLE, LEDGER.to_string()),
        ("QIP_TLS_MODE", "mtls".to_string()),
        (
            "QIP_TLS_CERTIFICATE_CHAIN_PATH",
            write(&dir, "chain.pem", &server.certificate_pem()),
        ),
        (
            "QIP_TLS_PRIVATE_KEY_PATH",
            write(&dir, "key.pem", &server.key_pem()),
        ),
        (
            "QIP_TLS_TRUST_ROOTS_PATH",
            write(&dir, "roots.pem", &ca.certificate_pem()),
        ),
    ]
    .into_iter()
    .collect();
    let settings = IntakeSettings::from_lookup(Deployment::Dev, &|name| vars.get(name).cloned())
        .unwrap()
        .expect("the intake is configured");
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let bound = bind(&settings, None, clock).unwrap();
    let port = bound
        .server
        .local_address()
        .unwrap()
        .rsplit_once(':')
        .unwrap()
        .1
        .to_string();
    let server = bound.server;
    let serving = std::thread::spawn(move || {
        for _ in 0..2 {
            let _ = server.serve_once();
        }
    });

    let body = serde_json::to_vec(&HaltCommand::new(
        "london-1",
        Timestamp::from_secs(1_760_000_000),
        "custody reconciliation break at XSIM for session s-1 sequence 7: cash:USD",
    ))
    .unwrap();
    let url = format!("https://localhost:{port}{PATH}");

    let admitted = client_for(&ledger, &ca)
        .send(&HttpRequest::json_tls(Method::Post, &url, body.clone()).unwrap())
        .expect("the ledger's certificate completes the handshake");
    assert_eq!(
        admitted.status,
        503,
        "{}",
        String::from_utf8_lossy(&admitted.body)
    );
    assert!(
        String::from_utf8_lossy(&admitted.body).contains("stays in the ledger's outbox"),
        "{}",
        String::from_utf8_lossy(&admitted.body)
    );

    // Refused by the listener itself, after the handshake proved the name
    // and before the handler runs: the server's own 403, not the handler's.
    let refused = client_for(&other, &ca)
        .send(&HttpRequest::json_tls(Method::Post, &url, body).unwrap())
        .expect("the listener answers the refusal");
    assert_eq!(refused.status, 403);
    assert!(
        String::from_utf8_lossy(&refused.body)
            .contains("does not name a workload this server admits"),
        "another workload's certificate reached the handler: {}",
        String::from_utf8_lossy(&refused.body)
    );
    serving.join().unwrap();
}
