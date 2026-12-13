//! The peer mesh off-host: mutual TLS 1.3 with workload certificates
//! (ADR 0112, R12-MESH-5035).
//!
//! Before this the link carried plaintext frames and so accepted loopback
//! addresses alone, which meant no cross-region link could be configured at
//! all. These tests drive two real sessions over real sockets under TLS and
//! prove the three things a peer link off-host must hold: a frame from an
//! admitted peer arrives tagged with the name its certificate proved; a
//! certificate from the right authority naming a workload this node does not
//! peer with is refused at the handshake; and a peer that speaks plaintext
//! to the TLS listener delivers nothing.

#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

#[path = "../../../libs/qip-transport/tests/support/certs.rs"]
mod certs;

use qip_core::error::Result;
use qip_core::{Clock, SystemClock};
use qip_peer::PeerMessage;
use qip_peer_link::{DEFAULT_CLOCK_BOUND, MAX_FRAME, PeerSession, PeerSettings, PeerTurn};
use qip_transport::tls::{LinkSecurity, WorkloadIdentity};
use std::collections::BTreeMap;
use std::io::Write;
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;

const PATIENCE: std::time::Duration = std::time::Duration::from_secs(10);

fn free_port() -> SocketAddr {
    let probe = TcpListener::bind("127.0.0.1:0").expect("a loopback port");
    probe.local_addr().expect("its address")
}

/// How many times to pick fresh ports before giving up.
const PORT_ATTEMPTS: usize = 10;

/// `N` distinct loopback ports nothing is listening on, at the instant they
/// are returned. Every probe is held until all are bound, so two calls in one
/// test cannot be handed the same port.
fn free_ports<const N: usize>() -> [SocketAddr; N] {
    let probes: [TcpListener; N] =
        std::array::from_fn(|_| TcpListener::bind("127.0.0.1:0").expect("a loopback port"));
    probes.map(|probe| probe.local_addr().expect("its address"))
}

/// Build what listens on fresh ports, retrying on another set when a bind is
/// refused.
///
/// A probed port is free only until something else takes it. In a workspace
/// run that is hundreds of test processes binding on loopback at once, and
/// PR #333's CI lost this file's first test to "Address already in use" on a
/// port `free_port` had just handed out. `saga.rs` met the same race first and
/// retries the same way. Only a bind refusal is retried: any other error is
/// returned at once, so a refused handshake or a bad setting still fails the
/// test on its first attempt.
fn with_ports<const N: usize, T>(mut build: impl FnMut([SocketAddr; N]) -> Result<T>) -> Result<T> {
    let mut last = None;
    for _ in 0..PORT_ATTEMPTS {
        match build(free_ports()) {
            Err(error) if error.message().contains("cannot listen on") => last = Some(error),
            other => return other,
        }
    }
    Err(last.expect("every attempt was a refused bind, so one is held"))
}

fn security(leaf: &certs::Minted, ca: &certs::Minted) -> LinkSecurity {
    LinkSecurity::MutualTls(Arc::new(
        WorkloadIdentity::from_pem(
            leaf.certificate_pem().as_bytes(),
            leaf.key_pem().as_bytes(),
            ca.certificate_pem().as_bytes(),
        )
        .expect("minted material loads"),
    ))
}

fn session(
    node: &str,
    listen: SocketAddr,
    peer: &str,
    peer_at: SocketAddr,
    security: LinkSecurity,
) -> Result<PeerSession> {
    PeerSession::with_clock(
        &PeerSettings {
            node: node.into(),
            listen,
            peers: BTreeMap::from([(peer.to_string(), peer_at)]),
            certificate_names: BTreeMap::new(),
            security,
            clock_bound: DEFAULT_CLOCK_BOUND,
        },
        Arc::new(SystemClock),
    )
}

fn edge_state(node: &str) -> Vec<u8> {
    qip_peer::encode(
        &PeerMessage::EdgeState {
            node: node.into(),
            sequence: 1,
            edges: vec![],
        },
        MAX_FRAME,
    )
    .expect("an empty edge state encodes")
}

/// Mutation: make `Wire::read` skip the `PeerNames::admit` step (accept any
/// certificate the roots chain) and the unlisted workload's frame arrives;
/// make the listener plaintext (`tls: None`) and the plaintext writer's
/// frame arrives.
#[test]
fn a_peer_link_under_mutual_tls_admits_only_the_configured_peers_and_tags_what_they_send()
-> Result<()> {
    let ca = certs::authority("qip peer mesh test pool");
    let americas = certs::leaf(&ca, 2, "americas");
    let europe = certs::leaf(&ca, 3, "europe");
    let tokyo = certs::leaf(&ca, 4, "tokyo");

    // Each names the other's port, so a refused bind retries the pair whole.
    let (sender, receiver) = with_ports(|[americas_at, europe_at]| {
        Ok((
            session(
                "americas",
                americas_at,
                "europe",
                europe_at,
                security(&americas, &ca),
            )?,
            session(
                "europe",
                europe_at,
                "americas",
                americas_at,
                security(&europe, &ca),
            )?,
        ))
    })?;
    let europe_at = receiver.link().local_addr();

    // An admitted peer: the frame crosses, tagged with the proven name.
    assert!(sender.send(edge_state("americas")));
    let began = std::time::Instant::now();
    let arrived = loop {
        let frames = receiver.link().take_inbound();
        if let Some(frame) = frames.into_iter().next() {
            break frame;
        }
        assert!(
            began.elapsed() < PATIENCE,
            "no frame crossed the TLS link: sender {:?}, receiver {:?}",
            sender.link().stats(),
            receiver.link().stats()
        );
        std::thread::sleep(std::time::Duration::from_millis(2));
    };
    assert_eq!(arrived.from.as_deref(), Some("americas"));
    assert_eq!(arrived.frame, edge_state("americas"));

    // A certificate from the same authority, for a workload europe does not
    // peer with: the handshake completes on the chain and is refused on the
    // name, and nothing it sends arrives.
    let stranger = with_ports(|[tokyo_at]| {
        session(
            "tokyo",
            tokyo_at,
            "europe",
            europe_at,
            security(&tokyo, &ca),
        )
    })?;
    assert!(stranger.send(edge_state("tokyo")));
    // Plaintext at the TLS listener: no handshake, no frame.
    let mut plain = TcpStream::connect(europe_at).expect("the listener accepts the connection");
    plain
        .write_all(&edge_state("americas"))
        .expect("the bytes are written");

    let began = std::time::Instant::now();
    while receiver.link().stats().handshakes_refused < 2 {
        assert!(
            began.elapsed() < PATIENCE,
            "the listener did not refuse both: {:?}; the stranger's wire {:?}",
            receiver.link().stats(),
            stranger.link().stats()
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(
        receiver.link().take_inbound().is_empty(),
        "a refused connection delivered a frame"
    );
    assert_eq!(receiver.link().stats().received, 1, "only americas' frame");
    drop(plain);
    Ok(())
}

/// Under mutual TLS a peer may be off loopback — that is the point — and
/// under plaintext it may not, whatever the settings were built from.
///
/// Mutation: drop the loopback loop from `PeerSettings::validate` and the
/// plaintext spawn binds.
#[test]
fn an_off_host_peer_is_admitted_under_mutual_tls_and_refused_in_plaintext_at_spawn() {
    let ca = certs::authority("qip peer mesh test pool");
    let leaf = certs::leaf(&ca, 2, "americas");
    let off_host: SocketAddr = "10.0.0.2:7000".parse().expect("an address");
    let mut settings = PeerSettings {
        node: "americas".into(),
        listen: free_port(),
        peers: BTreeMap::from([("europe".to_string(), off_host)]),
        certificate_names: BTreeMap::new(),
        security: security(&leaf, &ca),
        clock_bound: DEFAULT_CLOCK_BOUND,
    };
    assert!(
        settings.validate().is_ok(),
        "mutual TLS admits an off-host peer"
    );
    settings.security = LinkSecurity::plaintext_for_tests();
    let refused =
        PeerSession::new(&settings).expect_err("a plaintext off-host peer must not spawn");
    assert!(
        refused.message().contains("not loopback"),
        "{}",
        refused.message()
    );
}

/// The certificate names CA Service issues under `QIP_TLS_MODE=cas`: the
/// node's service account as a DNS name (`qip_tls::cas::WorkloadSubject`).
/// Neither equals the cell id its frames carry, which is the whole case.
const AMERICAS_CERTIFICATE: &str = "qip-exec-americas-1-dev.pool-test.iam.gserviceaccount.com";
const EUROPE_CERTIFICATE: &str = "qip-exec-europe-1-dev.pool-test.iam.gserviceaccount.com";

fn bound_session(
    node: &str,
    listen: SocketAddr,
    peer_cell: &str,
    peer_certificate: &str,
    peer_at: SocketAddr,
    security: LinkSecurity,
) -> Result<PeerSession> {
    PeerSession::with_clock(
        &PeerSettings {
            node: node.into(),
            listen,
            peers: BTreeMap::from([(peer_cell.to_string(), peer_at)]),
            certificate_names: BTreeMap::from([(
                peer_cell.to_string(),
                peer_certificate.to_string(),
            )]),
            security,
            clock_bound: DEFAULT_CLOCK_BOUND,
        },
        Arc::new(SystemClock),
    )
}

/// Absorb on `receiver` until `received` frames have arrived in all, and
/// return the summed turn.
fn absorb_until(receiver: &mut PeerSession, received: usize, sender: &PeerSession) -> PeerTurn {
    let mut total = PeerTurn::default();
    let began = std::time::Instant::now();
    while total.received < received {
        assert!(
            began.elapsed() < PATIENCE,
            "{received} frame(s) did not cross: receiver {:?}, sender {:?}",
            receiver.link().stats(),
            sender.link().stats()
        );
        let turn = receiver.listen(SystemClock.now());
        total.received += turn.received;
        total.refused += turn.refused;
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    total
}

/// Lane B108, the defect lane B85 found (R12-MESH-1018): the name a peer's
/// certificate carries and the cell its frames speak for are different
/// strings on every CAS deployment, and a link that used one name for both
/// refused every frame it authenticated as `sender_mismatch`. Here each node
/// binds its peer's cell to that peer's certificate name, as
/// `QIP_PEER_MESH_PEERS=cell=certificate-name@ip:port` does:
///
/// 1. a frame naming the bound cell is admitted — and arrives addressed by
///    cell id (`send_to`), so the outbound side verified the certificate for
///    the bound name while routing by the cell;
/// 2. a frame from the same authenticated connection naming any other cell
///    is still refused as `sender_mismatch`, so binding did not loosen
///    `sender_is`.
///
/// Mutations: tag inbound frames with the admitted certificate name instead
/// of its bound cell (drop the `tls.cells` lookup) and step 1 fails with the
/// frame refused; tag them with the frame's own claim or with `None` and step
/// 2 fails with the forgery admitted.
#[test]
fn a_certificate_bound_to_a_cell_speaks_for_that_cell_and_is_refused_for_any_other() -> Result<()> {
    let ca = certs::authority("qip peer mesh test pool");
    let americas = certs::leaf(&ca, 2, AMERICAS_CERTIFICATE);
    let europe = certs::leaf(&ca, 3, EUROPE_CERTIFICATE);
    // The premise: no certificate name here is a cell id.
    for (cell, certificate) in [
        ("americas-1", AMERICAS_CERTIFICATE),
        ("europe-1", EUROPE_CERTIFICATE),
    ] {
        assert_ne!(cell, certificate);
    }

    let (mut receiver, sender) = with_ports(|[americas_at, europe_at]| {
        Ok((
            bound_session(
                "americas-1",
                americas_at,
                "europe-1",
                EUROPE_CERTIFICATE,
                europe_at,
                security(&americas, &ca),
            )?,
            bound_session(
                "europe-1",
                europe_at,
                "americas-1",
                AMERICAS_CERTIFICATE,
                americas_at,
                security(&europe, &ca),
            )?,
        ))
    })?;

    // 1. Europe speaks for europe-1, addressed to americas-1 by cell id.
    assert!(sender.send_to(vec!["americas-1".to_string()], edge_state("europe-1")));
    let turn = absorb_until(&mut receiver, 1, &sender);
    assert_eq!(
        turn.refused,
        0,
        "the bound peer's own frame was refused: {:?}",
        receiver.refusals()
    );
    assert!(
        receiver.endpoint().peer_edges("europe-1").is_some(),
        "the frame was not applied as europe-1's edge state; peers held: {:?}",
        receiver.endpoint().edge_peers()
    );

    // 2. The same authenticated connection speaking for another cell.
    for forged in ["tokyo-1", "americas-1"] {
        assert!(sender.send(edge_state(forged)));
        let turn = absorb_until(&mut receiver, 1, &sender);
        assert_eq!(turn.refused, 1, "a frame naming `{forged}` was admitted");
        let refusal = receiver.refusals().last().expect("the refusal is kept");
        assert_eq!(refusal.kind, "sender_mismatch", "{refusal:?}");
        assert!(
            refusal.reason.contains(&format!("`{forged}`"))
                && refusal.reason.contains("from `europe-1`"),
            "the refusal does not name the claim and the bound cell: {}",
            refusal.reason
        );
    }
    assert!(
        receiver.endpoint().peer_edges("tokyo-1").is_none(),
        "the forged edge state was stored"
    );
    Ok(())
}

/// Lane B108: an outbound handshake must not hold the wire thread. Node `a`
/// names two peers: `b`, whose port completes TCP and then never answers the
/// TLS client hello (a peer that is up and wedged), and `c`, a healthy node.
/// `a` begins connecting to `b`; while that handshake is outstanding, `c`
/// connects to `a` and sends a frame, which must arrive at once.
///
/// Before B108 the wire ran each client handshake to completion, blocking,
/// so `a`'s thread sat in `b`'s handshake for the full handshake timeout (a
/// second) and served no listener meanwhile; on a deployed pair, where each
/// node names the other and both connect at start, both threads did this to
/// each other, timed out together, backed off the same fixed second and met
/// again, and no frame crossed in either direction.
///
/// Mutation: complete the client handshake inside `connect` with
/// `complete_io` (the pre-B108 shape) and `c`'s frame arrives a second late;
/// the bound below fails.
#[test]
fn a_wedged_peers_handshake_does_not_hold_the_listener_for_a_healthy_one() -> Result<()> {
    let ca = certs::authority("qip peer mesh test pool");
    let a_leaf = certs::leaf(&ca, 2, "a.peer.test");
    let c_leaf = certs::leaf(&ca, 3, "c.peer.test");
    // `b`: bound and listening, so TCP connects complete in the kernel's
    // backlog, and never accepted, so no byte of TLS is ever answered.
    let wedged = TcpListener::bind("127.0.0.1:0").expect("a loopback port");
    let b_at = wedged.local_addr().expect("its address");

    let (mut a, c) = with_ports(|[a_at, c_at]| {
        let a = PeerSession::with_clock(
            &PeerSettings {
                node: "a.peer.test".into(),
                listen: a_at,
                peers: BTreeMap::from([
                    ("b.peer.test".to_string(), b_at),
                    ("c.peer.test".to_string(), c_at),
                ]),
                certificate_names: BTreeMap::new(),
                security: security(&a_leaf, &ca),
                clock_bound: DEFAULT_CLOCK_BOUND,
            },
            Arc::new(SystemClock),
        )?;
        let c = session(
            "c.peer.test",
            c_at,
            "a.peer.test",
            a_at,
            security(&c_leaf, &ca),
        )?;
        Ok((a, c))
    })?;

    // `a` starts its handshake with the wedged `b`.
    assert!(a.send_to(vec!["b.peer.test".to_string()], edge_state("a.peer.test")));
    std::thread::sleep(std::time::Duration::from_millis(50));
    // Premise: `b`'s handshake is still outstanding — nothing was sent and
    // nothing has failed yet, since the timeout is a second.
    assert_eq!(a.link().stats().sent, 0, "{:?}", a.link().stats());
    assert_eq!(a.link().stats().send_failures, 0, "{:?}", a.link().stats());

    let began = std::time::Instant::now();
    assert!(c.send(edge_state("c.peer.test")));
    let turn = absorb_until(&mut a, 1, &c);
    let took = began.elapsed();
    assert_eq!(turn.refused, 0, "{:?}", a.refusals());
    assert!(
        took < std::time::Duration::from_millis(500),
        "c's frame took {took:?} to reach a while a's handshake with the wedged b was \
         outstanding: the wire thread is held by its own client handshake"
    );
    drop(wedged);
    Ok(())
}

/// R12-MESH-1018's bound, on the deployed link: a peer that completed the
/// handshake on a certificate bound to its cell, and then declares a frame
/// larger than `MAX_FRAME`, is cut off before a byte of the frame is
/// buffered, counted as oversized, and delivers nothing; the same peer's
/// frame at the bound's size is admitted first, so the refusal is about size.
///
/// Mutation: compare the declared length with `> MAX_FRAME * 2` in
/// `Wire::read` and the oversized counter stays zero.
#[test]
fn an_authenticated_peer_declaring_a_frame_past_the_bound_is_cut_off_and_delivers_nothing()
-> Result<()> {
    use qip_transport::tls::{ClientConnection, ServerName};
    let ca = certs::authority("qip peer mesh test pool");
    let americas = certs::leaf(&ca, 2, AMERICAS_CERTIFICATE);
    let europe = certs::leaf(&ca, 3, EUROPE_CERTIFICATE);
    let receiver = with_ports(|[europe_at, americas_at]| {
        bound_session(
            "europe-1",
            europe_at,
            "americas-1",
            AMERICAS_CERTIFICATE,
            americas_at,
            security(&europe, &ca),
        )
    })?;
    let at = receiver.link().local_addr();
    let identity = WorkloadIdentity::from_pem(
        americas.certificate_pem().as_bytes(),
        americas.key_pem().as_bytes(),
        ca.certificate_pem().as_bytes(),
    )?;
    let server = ServerName::try_from(EUROPE_CERTIFICATE.to_string()).expect("a DNS name");
    let mut session = ClientConnection::new(identity.client_config()?, server).expect("a client");
    let mut stream = TcpStream::connect(at).expect("the listener accepts");
    stream
        .set_read_timeout(Some(std::time::Duration::from_secs(5)))
        .expect("a timeout");
    while session.is_handshaking() {
        session
            .complete_io(&mut stream)
            .expect("the bound peer's handshake completes");
    }
    let mut send = |bytes: &[u8]| {
        session.writer().write_all(bytes).expect("buffered");
        while session.wants_write() {
            session.write_tls(&mut stream).expect("written");
        }
    };

    // Premise: an edge state within the bound, from this certificate, lands.
    send(&edge_state("americas-1"));
    let began = std::time::Instant::now();
    while receiver.link().stats().received < 1 {
        assert!(began.elapsed() < PATIENCE, "{:?}", receiver.link().stats());
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let _ = receiver.link().take_inbound();

    let declared = u32::try_from(MAX_FRAME + 1).expect("fits").to_be_bytes();
    send(&declared);
    send(&[0u8; 1024]);
    let began = std::time::Instant::now();
    while receiver.link().stats().oversized < 1 {
        assert!(
            began.elapsed() < PATIENCE,
            "a frame declared past the bound was not refused: {:?}",
            receiver.link().stats()
        );
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert_eq!(
        receiver.link().stats().received,
        1,
        "only the in-bound frame"
    );
    assert!(receiver.link().take_inbound().is_empty());
    Ok(())
}

/// R12-MESH-1072's unauthenticated-peer check, exactly as
/// `scripts/post-deploy/peer-mesh.sh` makes it: the six bytes it sends
/// (`00 00 00 02 7b 7d`, a length-prefixed `{}`) over plain TCP to a running
/// TLS listener. The listener answers with nothing or a TLS alert (a reply
/// whose first byte is 0x15), never admits the bytes as a frame, counts the
/// connection refused, and still serves its bound peer afterwards.
///
/// Mutation: build inbound connections with no TLS session (the listener
/// accepts plaintext) and the probe's frame is received, failing "admitted
/// as a frame".
#[test]
fn the_check_scripts_plaintext_probe_is_refused_and_the_listener_still_serves_its_bound_peer()
-> Result<()> {
    use std::io::Read;
    let ca = certs::authority("qip peer mesh test pool");
    let americas = certs::leaf(&ca, 2, AMERICAS_CERTIFICATE);
    let europe = certs::leaf(&ca, 3, EUROPE_CERTIFICATE);
    let (receiver, sender) = with_ports(|[europe_at, americas_at]| {
        Ok((
            bound_session(
                "europe-1",
                europe_at,
                "americas-1",
                AMERICAS_CERTIFICATE,
                americas_at,
                security(&europe, &ca),
            )?,
            bound_session(
                "americas-1",
                americas_at,
                "europe-1",
                EUROPE_CERTIFICATE,
                europe_at,
                security(&americas, &ca),
            )?,
        ))
    })?;
    let at = receiver.link().local_addr();

    let mut probe = TcpStream::connect(at).expect("the listener accepts TCP");
    probe
        .set_read_timeout(Some(std::time::Duration::from_secs(3)))
        .expect("a timeout");
    probe
        .write_all(&[0x00, 0x00, 0x00, 0x02, 0x7b, 0x7d])
        .expect("the probe is written");
    let mut reply = [0u8; 1];
    let answered = match probe.read(&mut reply) {
        Ok(0) | Err(_) => None,
        Ok(_) => Some(reply[0]),
    };
    assert!(
        answered.is_none() || answered == Some(0x15),
        "plaintext was answered with byte {answered:02x?}; the listener is not requiring TLS"
    );
    let began = std::time::Instant::now();
    while receiver.link().stats().handshakes_refused < 1 {
        assert!(
            began.elapsed() < PATIENCE,
            "the plaintext connection was not refused: {:?}",
            receiver.link().stats()
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(
        receiver.link().stats().received,
        0,
        "the probe's bytes were admitted as a frame"
    );

    // The listener still serves the bound peer.
    assert!(sender.send(edge_state("americas-1")));
    let began = std::time::Instant::now();
    while receiver.link().stats().received < 1 {
        assert!(
            began.elapsed() < PATIENCE,
            "the bound peer's frame did not arrive after the probe: {:?}",
            receiver.link().stats()
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let arrived = receiver.link().take_inbound();
    assert_eq!(arrived.len(), 1, "{arrived:?}");
    assert_eq!(arrived[0].from.as_deref(), Some("americas-1"));
    drop(probe);
    Ok(())
}
