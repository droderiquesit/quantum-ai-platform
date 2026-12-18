//! The mesh as a Cloud Run invoker (decision 33.343), over a real TLS socket.
//!
//! The execution node reaches the centre's one Cloud Run port over TLS, as an
//! IAM invoker, with two credentials on every request: a Google-signed ID
//! token in `x-serverless-authorization`, which Cloud Run's front end checks
//! and strips, and the cell's own mesh token in `authorization`, which the
//! centre checks against the hash it keeps for the lane the path names. These
//! tests hold the sending half to that: the right credential in the right
//! header, no plaintext peer under the TLS link and no TLS peer under the
//! plaintext one, and no connection at all when either credential cannot be
//! read.
//!
//! The server is a stand-in built on `rustls` directly, with no client
//! certificate asked for, because Cloud Run's front end asks for none. It
//! counts every connection it accepts, so a refusal can be shown to have
//! opened nothing rather than merely to have failed.
#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

#[path = "support/certs.rs"]
mod certs;

use qip_core::error::{Error, Result};
use qip_core::secret::Secret;
use qip_core::{Clock, Duration, ManualClock, Timestamp};
use qip_events::{AnyEvent, Envelope, EventBody, Topic};
use qip_transport::kms::IdentityTokenSource;
use qip_transport::mesh::split_lane_path;
use qip_transport::rustls;
use qip_transport::{
    Admission, CellTokenFile, ClientLimits, EndpointResponse, MemoryDeadLetters, MeshConfig,
    MeshEndpoint, MeshInbox, MeshMessage, MeshPublisher, MeshSecurity, Method, RecordingSleeper,
    RemoteSubscriber, RetryPolicy, Sleeper,
};
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

const BASE_NANOS: i64 = 1_704_205_445_000_000_000;

/// What the stand-in identity source hands out. Not a JWT: nothing on the
/// sending side parses one, and the test needs only to recognise it.
const ID_TOKEN: &str = "test-id-token-for-the-london-1-node";

/// What the cell's token file holds: 40 characters of the bearer alphabet,
/// long enough for the shape rule the mesh token shares with the fabric's.
const CELL_TOKEN: &str = "testmeshtokenlondon1xxxxxxxxxxxxxxxxxxxx";

fn at(millis: i64) -> Timestamp {
    Timestamp::from_nanos(BASE_NANOS + millis * 1_000_000)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct CellDelta {
    cell: String,
    sequence: u64,
}

impl EventBody for CellDelta {
    const TOPIC: Topic = Topic::OpportunityDetected;
    const SCHEMA_VERSION: u32 = 1;

    fn idempotency_key(&self) -> Option<String> {
        Some(format!("{}:{}", self.cell, self.sequence))
    }
}

fn frame(cell: &str, sequence: u64, known_at: Timestamp) -> Result<AnyEvent> {
    Envelope::new(
        qip_core::Id::from_string(format!("EVT{cell}{sequence:0>20}")),
        known_at,
        known_at,
        qip_core::Lineage::root(
            qip_core::CorrelationId::from_string(format!("COR{cell}{sequence:0>20}")),
            "qip-transport-tests",
        ),
        CellDelta {
            cell: cell.to_string(),
            sequence,
        },
    )
    .erase()
}

// --- the credentials -----------------------------------------------------

#[derive(Debug)]
struct FixedIdentity;

impl IdentityTokenSource for FixedIdentity {
    fn identity_token(&self) -> Result<Secret> {
        Ok(Secret::new(ID_TOKEN))
    }
}

/// A metadata server that did not answer.
#[derive(Debug)]
struct NoIdentity;

impl IdentityTokenSource for NoIdentity {
    fn identity_token(&self) -> Result<Secret> {
        Err(Error::unavailable(
            "the metadata server did not answer the identity request",
        ))
    }
}

/// A token file in the scratch directory, unique per test so concurrent
/// tests cannot see each other's.
fn token_file(name: &str, contents: Option<&str>) -> CellTokenFile {
    let path =
        std::env::temp_dir().join(format!("qip-mesh-cloud-run-{}-{name}", std::process::id()));
    match contents {
        Some(contents) => std::fs::write(&path, format!("{contents}\n")).expect("write the token"),
        None => {
            let _ = std::fs::remove_file(&path);
            assert!(!path.exists(), "premise: {} does not exist", path.display());
        }
    }
    CellTokenFile::new("QIP_MESH_TOKEN", path.to_string_lossy().into_owned())
}

// --- a TLS stand-in for the centre's one port -----------------------------

/// What one request carried.
#[derive(Clone, Debug)]
struct Seen {
    target: String,
    headers: BTreeMap<String, String>,
}

/// A TLS listener serving keyed lanes, one inbox per cell, counting every
/// connection it accepts and recording every request it reads.
struct CloudRunStandIn {
    port: u16,
    stop: Arc<AtomicBool>,
    connections: Arc<AtomicUsize>,
    seen: Arc<Mutex<Vec<Seen>>>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl CloudRunStandIn {
    fn spawn(server: &certs::Minted, lanes: BTreeMap<String, MeshEndpoint>) -> Self {
        let chain = vec![CertificateDer::from(server.certificate_der.clone())];
        let key = PrivateKeyDer::from_pem_slice(server.key_pem().as_bytes()).expect("key");
        let config = Arc::new(
            rustls::ServerConfig::builder_with_provider(Arc::new(
                rustls::crypto::ring::default_provider(),
            ))
            .with_protocol_versions(&[&rustls::version::TLS13])
            .expect("tls 1.3")
            .with_no_client_auth()
            .with_single_cert(chain, key)
            .expect("server config"),
        );
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = listener.local_addr().expect("address").port();
        listener.set_nonblocking(true).expect("pollable listener");
        let stop = Arc::new(AtomicBool::new(false));
        let connections = Arc::new(AtomicUsize::new(0));
        let seen = Arc::new(Mutex::new(Vec::new()));
        let (thread_stop, thread_connections, thread_seen) =
            (stop.clone(), connections.clone(), seen.clone());
        let handle = std::thread::spawn(move || {
            while !thread_stop.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((socket, _)) => {
                        thread_connections.fetch_add(1, Ordering::SeqCst);
                        serve(socket, Arc::clone(&config), &lanes, &thread_seen);
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(std::time::Duration::from_millis(1));
                    }
                    Err(_) => break,
                }
            }
        });
        Self {
            port,
            stop,
            connections,
            seen,
            handle: Some(handle),
        }
    }

    fn url(&self) -> String {
        format!("https://localhost:{}", self.port)
    }

    fn connections(&self) -> usize {
        self.connections.load(Ordering::SeqCst)
    }

    fn seen(&self) -> Vec<Seen> {
        self.seen.lock().unwrap_or_else(|p| p.into_inner()).clone()
    }
}

impl Drop for CloudRunStandIn {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn serve(
    mut socket: TcpStream,
    config: Arc<rustls::ServerConfig>,
    lanes: &BTreeMap<String, MeshEndpoint>,
    seen: &Mutex<Vec<Seen>>,
) {
    let _ = socket.set_nonblocking(false);
    let _ = socket.set_read_timeout(Some(std::time::Duration::from_secs(5)));
    let Ok(mut session) = rustls::ServerConnection::new(config) else {
        return;
    };
    while session.is_handshaking() {
        if session.complete_io(&mut socket).is_err() {
            return;
        }
    }
    let mut stream = rustls::StreamOwned::new(session, socket);
    let mut request = Vec::new();
    let mut buffer = [0u8; 4096];
    let head_end = loop {
        if let Some(index) = request.windows(4).position(|w| w == b"\r\n\r\n") {
            break index + 4;
        }
        match stream.read(&mut buffer) {
            Ok(0) | Err(_) => return,
            Ok(n) => request.extend_from_slice(&buffer[..n]),
        }
    };
    let head = String::from_utf8_lossy(&request[..head_end]).into_owned();
    let mut lines = head.lines();
    let mut request_line = lines.next().unwrap_or_default().split_whitespace();
    let Some(method) = request_line.next().and_then(Method::parse) else {
        return;
    };
    let target = request_line.next().unwrap_or_default().to_string();
    let headers: BTreeMap<String, String> = lines
        .filter_map(|line| line.split_once(':'))
        .map(|(name, value)| (name.trim().to_ascii_lowercase(), value.trim().to_string()))
        .collect();
    let length: usize = headers
        .get("content-length")
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);
    let mut body = request[head_end..].to_vec();
    while body.len() < length {
        match stream.read(&mut buffer) {
            Ok(0) | Err(_) => return,
            Ok(n) => body.extend_from_slice(&buffer[..n]),
        }
    }
    seen.lock().unwrap_or_else(|p| p.into_inner()).push(Seen {
        target: target.clone(),
        headers,
    });

    let response = match split_lane_path(&target)
        .and_then(|(cell, leaf)| lanes.get(cell).map(|endpoint| (endpoint, leaf)))
    {
        Some((endpoint, leaf)) => endpoint.handle(method, leaf.unkeyed_path(), &body),
        None => EndpointResponse {
            status: 404,
            body: br#"{"error":"no such lane"}"#.to_vec(),
        },
    };
    let mut out = format!(
        "HTTP/1.1 {} OK\r\ncontent-type: {}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
        response.status,
        EndpointResponse::CONTENT_TYPE,
        response.body.len()
    )
    .into_bytes();
    out.extend_from_slice(&response.body);
    let _ = stream.write_all(&out);
    let _ = stream.flush();
    stream.conn.send_close_notify();
    let _ = stream.flush();
}

// --- building links ---------------------------------------------------------

fn ladder() -> RetryPolicy {
    RetryPolicy {
        max_attempts: 2,
        initial_backoff: Duration::from_millis(5),
        max_backoff: Duration::from_millis(10),
        multiplier: 2,
        jitter_basis_points: 0,
    }
}

fn limits() -> ClientLimits {
    ClientLimits {
        connect_timeout: std::time::Duration::from_secs(2),
        read_timeout: std::time::Duration::from_secs(5),
        write_timeout: std::time::Duration::from_secs(5),
        ..ClientLimits::default()
    }
}

fn invoker(
    ca: &certs::Minted,
    identity: Arc<dyn IdentityTokenSource>,
    cell_token: CellTokenFile,
) -> MeshSecurity {
    MeshSecurity::CloudRunInvoker {
        tls: qip_transport::tls::server_authenticated_client(ca.certificate_pem().as_bytes())
            .expect("client config"),
        identity,
        cell_token,
    }
}

fn config(name: &str, peer: &str, security: MeshSecurity) -> MeshConfig {
    MeshConfig::new(name, peer)
        .with_lane("london-1")
        .with_security(security)
        .with_retry(ladder())
        .with_limits(limits())
}

fn publisher(config: MeshConfig) -> Result<MeshPublisher> {
    MeshPublisher::new(
        config,
        Arc::new(ManualClock::new(at(900))) as Arc<dyn Clock>,
        Arc::new(RecordingSleeper::new()) as Arc<dyn Sleeper>,
        Box::new(MemoryDeadLetters::new(16)),
    )
}

fn subscriber(config: MeshConfig) -> Result<RemoteSubscriber> {
    RemoteSubscriber::new(
        config,
        Arc::new(RecordingSleeper::new()) as Arc<dyn Sleeper>,
    )
}

/// A stand-in centre with one lane, london-1, holding one frame.
fn centre() -> (certs::Minted, CloudRunStandIn, MeshInbox) {
    let ca = certs::authority("cloud run stand-in ca");
    let leaf = certs::leaf(&ca, 2, "localhost");
    let inbox = MeshInbox::new("london-1", 64, 256).expect("inbox");
    let held = frame("centre", 1, at(1)).expect("frame");
    assert!(matches!(
        inbox.accept(&MeshMessage {
            key: held.dedup_key(),
            attempt: 1,
            frame: held,
        }),
        Admission::Accepted(_)
    ));
    let server = CloudRunStandIn::spawn(
        &leaf,
        BTreeMap::from([("london-1".to_string(), MeshEndpoint::new(inbox.clone()))]),
    );
    (ca, server, inbox)
}

// --- the tests ----------------------------------------------------------------

/// Each credential in its own header. Cloud Run's front end checks the ID
/// token in `x-serverless-authorization` and passes `authorization` through
/// to the container, where the centre checks the cell's token against the
/// lane the path names. The two swapped would put the cell's token in front
/// of Google's IAM check and the Google token in front of the centre's, and
/// both checks would refuse every request.
///
/// Mutation: swap the two headers in `Link::post_json`; this fails at the
/// first header assertion.
#[test]
fn a_cloud_run_link_sends_the_identity_token_in_the_serverless_header_and_the_cell_token_in_authorization()
-> Result<()> {
    let (ca, server, inbox) = centre();
    let security = invoker(
        &ca,
        Arc::new(FixedIdentity),
        token_file("headers", Some(CELL_TOKEN)),
    );

    let mut uplink = publisher(config("uplink:london-1", &server.url(), security.clone()))?;
    uplink.publish_frame(frame("london-1", 7, at(10))?, at(20))?;
    let mut downlink = subscriber(config("downlink:london-1", &server.url(), security))?;
    assert_eq!(downlink.poll(at(50))?.len(), 2);
    assert_eq!(inbox.depth(), 2, "premise: the publish reached the lane");

    let seen = server.seen();
    assert_eq!(
        seen.iter().map(|s| s.target.as_str()).collect::<Vec<_>>(),
        vec![
            "/v1/mesh/cells/london-1/publish",
            "/v1/mesh/cells/london-1/poll"
        ]
    );
    for request in &seen {
        assert_eq!(
            request
                .headers
                .get("x-serverless-authorization")
                .map(String::as_str),
            Some(format!("Bearer {ID_TOKEN}").as_str()),
            "the ID token must ride the header Cloud Run checks against IAM ({})",
            request.target
        );
        assert_eq!(
            request.headers.get("authorization").map(String::as_str),
            Some(format!("Bearer {CELL_TOKEN}").as_str()),
            "the cell's mesh token must ride authorization, which Cloud Run passes through ({})",
            request.target
        );
    }
    Ok(())
}

/// The scheme follows the security. A Cloud Run link sends two credentials
/// on every request, so an `http` peer would put both on the network in the
/// clear; a plaintext link handed an `https` peer would either fail on every
/// send or, worse, be mistaken for a protected one. And a Cloud Run link must
/// name its lane, because the cell token is bound to one.
///
/// Mutations, each failing here: accept either scheme under
/// `CloudRunInvoker` in `MeshSecurity::peer`; accept either scheme under
/// `Plaintext`; give a lane-less Cloud Run link the unkeyed route in
/// `MeshSecurity::route`.
#[test]
fn a_cloud_run_link_refuses_an_http_peer_and_a_plaintext_link_refuses_an_https_peer() -> Result<()>
{
    let ca = certs::authority("cloud run stand-in ca");
    let security = invoker(
        &ca,
        Arc::new(FixedIdentity),
        token_file("schemes", Some(CELL_TOKEN)),
    );

    // Premise: each security is admitted with its own scheme.
    assert!(publisher(config("uplink", "https://localhost:9", security.clone())).is_ok());
    assert!(subscriber(config("downlink", "https://localhost:9", security.clone())).is_ok());
    assert!(
        publisher(config(
            "uplink",
            "http://127.0.0.1:9",
            MeshSecurity::Plaintext
        ))
        .is_ok()
    );
    assert!(
        subscriber(config(
            "downlink",
            "http://127.0.0.1:9",
            MeshSecurity::Plaintext
        ))
        .is_ok()
    );

    let refused = publisher(config("uplink", "http://127.0.0.1:9", security.clone()))
        .expect_err("a Cloud Run link was built over http");
    assert!(
        refused.message().contains("https"),
        "the refusal must say what to use instead: {}",
        refused.message()
    );
    assert!(
        subscriber(config("downlink", "http://127.0.0.1:9", security.clone())).is_err(),
        "a Cloud Run subscriber was built over http"
    );
    assert!(
        publisher(config(
            "uplink",
            "https://localhost:9",
            MeshSecurity::Plaintext
        ))
        .is_err(),
        "a plaintext publisher was built over https"
    );
    assert!(
        subscriber(config(
            "downlink",
            "https://localhost:9",
            MeshSecurity::Plaintext
        ))
        .is_err(),
        "a plaintext subscriber was built over https"
    );

    let unbound = MeshConfig::new("uplink", "https://localhost:9").with_security(security);
    assert!(
        publisher(unbound.clone()).is_err(),
        "a Cloud Run publisher was built with no lane for its cell token to bind to"
    );
    assert!(
        subscriber(unbound).is_err(),
        "a Cloud Run subscriber was built with no lane for its cell token to bind to"
    );
    Ok(())
}

/// A credential that cannot be read sends nothing. A request without its ID
/// token is refused by Cloud Run as unauthenticated and one without the cell
/// token is refused by the centre, and either refusal reads, from the cell,
/// as the centre's fault; failing before the connection names the cause
/// where it is. The stand-in counts connections, so "it failed" is not
/// enough to pass: nothing may have been opened.
///
/// Mutations, each failing here: send without the ID token header when the
/// identity source fails; send without the authorization header when the
/// token file cannot be read.
#[test]
fn a_failed_identity_or_cell_token_read_opens_no_connection() -> Result<()> {
    let (ca, server, inbox) = centre();

    // Premise: a link with both credentials connects, and the stand-in
    // counts it.
    let good = invoker(
        &ca,
        Arc::new(FixedIdentity),
        token_file("good", Some(CELL_TOKEN)),
    );
    let mut downlink = subscriber(config("downlink:london-1", &server.url(), good))?;
    assert_eq!(downlink.poll(at(50))?.len(), 1);
    assert_eq!(server.connections(), 1, "premise: the stand-in counts");

    let no_identity = invoker(
        &ca,
        Arc::new(NoIdentity),
        token_file("no-identity", Some(CELL_TOKEN)),
    );
    let no_token = invoker(&ca, Arc::new(FixedIdentity), token_file("no-token", None));

    for (case, security) in [("identity", no_identity), ("cell token", no_token)] {
        let mut uplink = publisher(config("uplink:london-1", &server.url(), security.clone()))?;
        let error = uplink
            .publish_frame(frame("london-1", 8, at(10))?, at(20))
            .expect_err("a publish went out without its credentials");
        assert!(
            error.to_string().contains("nothing was sent"),
            "{case}: {error}"
        );

        let mut downlink = subscriber(config("downlink:london-1", &server.url(), security))?;
        let error = downlink
            .poll(at(50))
            .expect_err("a poll went out without its credentials");
        assert_eq!(error.code(), "credential", "{case}: {error}");

        assert_eq!(
            server.connections(),
            1,
            "a failed {case} read opened a connection to the centre"
        );
    }
    assert_eq!(inbox.depth(), 1, "nothing reached the lane");
    Ok(())
}
