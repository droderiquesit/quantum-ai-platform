//! The peer mesh as the deployed template configures it (lane B108).
//!
//! The execution node's startup template writes `QIP_TLS_MODE=cas`, and
//! until lane B108 a node given a peer mesh under it stopped at start: the
//! mesh asked for its security through `LinkSecurity::from_lookup`, which
//! refuses `cas` because no file can satisfy it. These tests read the mesh
//! through `qip_peer_link::PeerMesh::read` — what `main.rs`
//! calls — under the template's own mode and the exact
//! `QIP_PEER_MESH_PEERS` line the execution-node module renders for
//! `newyork-1` (`modules/execution-node/tests/peer-mesh.tftest.hcl` pins
//! the same form), and prove the mesh is admitted, bound by cell, and joined
//! to the issued identity.

#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

#[path = "../../../libs/qip-transport/tests/support/certs.rs"]
mod certs;

use qip_core::deployment::Deployment;
use qip_peer_link::PeerMesh;
use qip_peer_link::PeerSettings;
use qip_transport::tls::{LinkSecurity, WorkloadIdentity};
use std::collections::BTreeMap;
use std::sync::Arc;

const CHICAGO_CERTIFICATE: &str = "qip-exec-chicago-1-dev.algorik-qip-dev.iam.gserviceaccount.com";
const TEMPLATE: &str =
    "../../../../infrastructure/terraform/modules/execution-node/templates/startup.sh.tftpl";

fn deployed(peers: &str) -> BTreeMap<&'static str, String> {
    BTreeMap::from([
        ("QIP_TLS_MODE", "cas".to_string()),
        (
            "QIP_CAS_CA_POOL",
            "projects/algorik-qip-dev/locations/us-east4/caPools/qip-dev-internal".to_string(),
        ),
        (
            "QIP_CAS_CERTIFICATE_TEMPLATE",
            "projects/algorik-qip-dev/locations/us-east4/certificateTemplates/qip-dev-workload"
                .to_string(),
        ),
        ("QIP_CAS_LIFETIME_SECS", "86400".to_string()),
        (
            "QIP_TLS_TRUST_ROOTS_PATH",
            "/etc/qip/tls-trust-roots.pem".to_string(),
        ),
        (
            "QIP_GOOGLE_TLS_ROOTS_PATH",
            "/etc/qip/trust/google-roots.pem".to_string(),
        ),
        ("QIP_PEER_MESH_LISTEN", "0.0.0.0:7441".to_string()),
        ("QIP_PEER_MESH_PEERS", peers.to_string()),
    ])
}

/// What `main.rs` does: read the three mesh variables, hand the rest of
/// the environment to `link_source` through `lookup`.
fn read(
    cell: &str,
    lookup: &dyn Fn(&str) -> Option<String>,
) -> qip_core::error::Result<Option<PeerMesh>> {
    PeerMesh::read(
        cell,
        lookup("QIP_PEER_MESH_LISTEN").as_deref(),
        lookup("QIP_PEER_MESH_PEERS").as_deref(),
        lookup("QIP_PEER_MESH_CLOCK_BOUND_MS").as_deref(),
        Deployment::Dev,
        lookup,
    )
}

/// Mutations: route the `Issued` arm of `PeerMesh::read` through
/// `LinkSecurity::from_lookup` (the pre-B108 path) and the first `expect`
/// fails with the `cas` refusal; make `PeerMesh::settings` ignore the issued
/// identity's binding (secure the plan with `certificate_names` cleared) and
/// the certificate-name assertion fails.
#[test]
fn a_peer_mesh_under_the_templates_cas_mode_is_read_bound_by_cell_and_joined_to_the_issued_identity()
 {
    // The premise: the deployed template really says `cas`.
    let template =
        std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(TEMPLATE))
            .expect("the execution-node template is in the tree");
    assert!(
        template.contains("\nQIP_TLS_MODE=cas\n"),
        "the template no longer writes QIP_TLS_MODE=cas; this test's premise moved"
    );

    let env = deployed(&format!("chicago-1={CHICAGO_CERTIFICATE}@10.68.0.10:7441"));
    let lookup = |name: &str| env.get(name).cloned();

    // What the node did before: the same variables refused at start.
    let before = PeerSettings::read(
        "newyork-1",
        lookup("QIP_PEER_MESH_LISTEN").as_deref(),
        lookup("QIP_PEER_MESH_PEERS").as_deref(),
        None,
        &|| LinkSecurity::from_lookup(Deployment::Dev, &lookup),
    );
    assert!(
        before.is_err(),
        "the pre-B108 path admitted cas: {before:?}"
    );

    let mesh = read("newyork-1", &lookup)
        .expect("the deployed configuration is admitted")
        .expect("a mesh is configured");
    assert!(
        mesh.cas().is_some(),
        "the mesh is not waiting on an issued identity"
    );

    let ca = certs::authority("qip dev internal pool");
    let leaf = certs::leaf(
        &ca,
        2,
        "qip-exec-newyork-1-dev.algorik-qip-dev.iam.gserviceaccount.com",
    );
    let identity = Arc::new(
        WorkloadIdentity::from_pem(
            leaf.certificate_pem().as_bytes(),
            leaf.key_pem().as_bytes(),
            ca.certificate_pem().as_bytes(),
        )
        .expect("minted material loads"),
    );
    let settings = mesh
        .settings(Some(identity))
        .expect("joined to the identity");
    assert!(settings.security.is_mutual_tls());
    assert_eq!(
        settings.peers.keys().collect::<Vec<_>>(),
        ["chicago-1"],
        "the peer is not keyed by its cell id"
    );
    assert_eq!(settings.certificate_name("chicago-1"), CHICAGO_CERTIFICATE);
}

/// Under `cas` the mesh is still refused at configuration time when it is
/// malformed — before any certificate is requested — and an issued mesh
/// asked for its settings with no identity refuses rather than falling back.
///
/// Mutations: drop `plan.check(true)` from the `Issued` arm and the
/// malformed binding is admitted; make `settings(None)` secure the plan as
/// plaintext and the last assertion fails.
#[test]
fn under_cas_a_malformed_mesh_is_refused_at_start_and_a_mesh_with_no_issued_identity_refuses() {
    for (peers, why) in [
        (
            "chicago-1=not a dns name@10.68.0.10:7441",
            "a name no certificate carries",
        ),
        (
            "chicago-1=one.example@10.68.0.10:7441,dallas-1=one.example@10.69.0.10:7441",
            "one certificate bound to two cells",
        ),
        (
            "newyork-1=one.example@10.68.0.10:7441",
            "this cell as its own peer",
        ),
    ] {
        let env = deployed(peers);
        let read = read("newyork-1", &|name| env.get(name).cloned());
        assert!(read.is_err(), "{why} was admitted under cas: {read:?}");
    }
    let env = deployed(&format!("chicago-1={CHICAGO_CERTIFICATE}@10.68.0.10:7441"));
    let mesh = read("newyork-1", &|name| env.get(name).cloned())
        .expect("admitted")
        .expect("configured");
    let refused = mesh.settings(None).expect_err("no identity, no mesh");
    assert!(refused.message().contains("cas"), "{}", refused.message());
}
