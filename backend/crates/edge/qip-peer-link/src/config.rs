//! The peer Reflex Mesh's configuration on a deployed node (ADR 0116, lane
//! B108).
//!
//! # Why this is not one call to `PeerSettings::read`
//!
//! The execution node's startup template writes `QIP_TLS_MODE=cas`: the
//! node's certificate is issued at run time by Certificate Authority Service
//! over a key held in memory, and renewed on its own thread. Until lane B108
//! the node read its peer mesh with `PeerSettings::read`, asking for the
//! link's security through `LinkSecurity::from_lookup` — which refuses `cas`
//! by design, because no file can satisfy it. So on the committed template a
//! node configured with a peer mesh stopped at start, and the only
//! configurations that read a mesh at all were the hand-placed-file and
//! local plaintext ones no deployment uses.
//!
//! It lives in this crate rather than in `qip-edge-node` because ADR 0116
//! lets only the node's `main.rs` name the link beyond
//! `qip_peer_link::boundary`; the root calls [`PeerMesh::read`].
//!
//! [`PeerMesh::read`] parses and refuses the mesh at configuration time as
//! before — a malformed entry, a certificate bound to two cells, a name no
//! certificate can carry all stop the process before anything opens — and
//! leaves the identity to be joined once the root holds one:
//! [`PeerMesh::Issued`] is completed by [`PeerMesh::settings`] with the
//! identity CA Service issues, the same `Arc` the fabric link presents when
//! one is configured.
//!
//! # A certificate speaks for one cell
//!
//! Under `cas` a peer's certificate carries its service account as a DNS
//! name, and its frames carry its cell id. `QIP_PEER_MESH_PEERS` binds the
//! two per entry (`cell=certificate-name@ip:port`, see
//! `qip_peer_link::PEERS_VARIABLE`), and the link tags every frame with the
//! bound cell, so `qip_peer::PeerEndpoint::receive_from` admits the peer's
//! own frames and still refuses one naming any other cell.

use crate::wire::{CLOCK_BOUND_VARIABLE, LISTEN_VARIABLE, PEERS_VARIABLE, PeerPlan, PeerSettings};
use qip_core::deployment::Deployment;
use qip_core::error::{Error, Result};
use qip_tls::cas::CasSettings;
use qip_tls::{LinkSecurity, TlsSource, WorkloadIdentity, link_source};
use std::sync::Arc;

/// A peer mesh read from configuration, with or without its identity yet.
#[derive(Debug)]
pub enum PeerMesh {
    /// Hand-placed certificate files, or plaintext on loopback in a local
    /// deployment: everything is known at configuration time.
    Ready(PeerSettings),
    /// `QIP_TLS_MODE=cas`: the mesh is parsed and checked as mutual TLS,
    /// and waits for the identity the root requests with `cas`.
    Issued { plan: PeerPlan, cas: CasSettings },
}

impl PeerMesh {
    /// `None` when neither `QIP_PEER_MESH_LISTEN` nor `QIP_PEER_MESH_PEERS`
    /// is set; the root reads the three mesh variables and passes them, and
    /// `lookup` serves the TLS variables `link_source` reads. Refuses everything `PeerPlan::parse` and
    /// `PeerSettings::validate` refuse, and a TLS configuration
    /// `link_source` refuses — checked only when a mesh is configured, so a
    /// node with no peers needs no certificate for a link it does not open.
    pub fn read(
        cell: &str,
        listen: Option<&str>,
        peers: Option<&str>,
        clock_bound: Option<&str>,
        deployment: Deployment,
        lookup: &dyn Fn(&str) -> Option<String>,
    ) -> Result<Option<Self>> {
        let Some(plan) = PeerPlan::parse(cell, listen, peers, clock_bound)? else {
            return Ok(None);
        };
        let configuration =
            |error: Error| Error::invalid(format!("configuration: {}", error.message()));
        match link_source(deployment, lookup).map_err(configuration)? {
            Some(TlsSource::Issued(cas)) => {
                plan.check(true)?;
                Ok(Some(Self::Issued { plan, cas }))
            }
            Some(TlsSource::Files(_)) | None => {
                let security =
                    LinkSecurity::from_lookup(deployment, lookup).map_err(configuration)?;
                Ok(Some(Self::Ready(plan.secure(security)?)))
            }
        }
    }

    /// The CA Service settings this mesh's identity must be requested
    /// with, when it is issued rather than placed.
    pub fn cas(&self) -> Option<&CasSettings> {
        match self {
            Self::Ready(_) => None,
            Self::Issued { cas, .. } => Some(cas),
        }
    }

    /// The settings the link spawns with. An issued mesh takes the identity
    /// CA Service issued; asked without one, it refuses rather than falling
    /// back to anything else.
    pub fn settings(self, issued: Option<Arc<WorkloadIdentity>>) -> Result<PeerSettings> {
        match self {
            Self::Ready(settings) => Ok(settings),
            Self::Issued { plan, .. } => match issued {
                Some(identity) => plan.secure(LinkSecurity::issued(identity)),
                None => Err(Error::invalid(
                    "configuration: QIP_TLS_MODE=cas and a peer mesh, but no issued workload \
                     certificate was started for it; the mesh has no identity to present",
                )),
            },
        }
    }
}
