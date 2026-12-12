//! The custody-halt intake (R12-LEDGER-10185): where `qip-ledgerd` hands the
//! centre a halt its custody reconciliation raised, for the centre to sign
//! and send to the one cell it names.
//!
//! The ledger builds the halt and cannot sign it: signing and broadcasting
//! are the centre's (ADR 0110), and the ledger's journal records the
//! unsigned command its `HaltSink` offers. Until this intake existed the
//! seam had no carrier, so a venue whose stated cash disagreed with the
//! cell's books was journaled as a break and halted nothing.
//!
//! Who may call it is decided by the certificate, never by the body: the
//! intake is served only over mutual TLS (ADR 0112), its server admits only
//! the names in [`ADMITTED_VARIABLE`], and the handler checks the server's
//! own peer-identity header against the same list again. A plaintext intake
//! is refused at start in every deployment, `local` included: a halt anyone
//! on the network could post is a halt anyone could use to stop a cell.
//!
//! What it accepts is narrow on purpose. The body is the ledger's
//! [`HaltCommand`] exactly (unknown fields refused), unsigned, naming a
//! cell, with the custody reason [`custody::halt_for`] writes. A halt can
//! only stop trading, so a wrong one fails closed; but a certificate that can
//! stop any cell for any reason is a stop button, and this one is scoped to
//! the one fact the ledger is the authority for.
//!
//! [`custody::halt_for`]: qip_contracts::ledger::custody::halt_for

use crate::mesh::{MeshBackbone, PolicySummary, UNKNOWN_CELL};
use qip_contracts::policy::HaltCommand;
use qip_core::Clock;
use qip_core::deployment::Deployment;
use qip_core::error::{Error, Result};
use qip_transport::server::{Handler, Method, PEER_IDENTITY_HEADER, Request, Response};
use qip_transport::tls::{PeerNames, TlsSource, link_source};
use std::sync::{Arc, Mutex};

/// The address the intake listens on, `ip:port`. Unset: no intake.
pub const ADDRESS_VARIABLE: &str = "QIP_HALT_INTAKE_ADDRESS";
/// The workload names (certificate DNS SANs) the intake admits, comma
/// separated. Required, and non-empty, whenever the address is set.
pub const ADMITTED_VARIABLE: &str = "QIP_HALT_INTAKE_ADMITTED_PEERS";
/// The one route.
pub const PATH: &str = "/internal/v1/custody-halts";
/// The reason every custody halt carries, as `custody::halt_for` writes it.
pub const CUSTODY_REASON_PREFIX: &str = "custody reconciliation break at ";
/// The longest reason admitted. `halt_for` writes a venue, a session, a
/// sequence and a one-line detail; anything near this is not one.
pub const MAX_REASON_BYTES: usize = 2048;

/// The intake's configuration, read at the composition root.
#[derive(Clone, Debug)]
pub struct IntakeSettings {
    pub address: String,
    pub admitted: Vec<String>,
    pub tls: TlsSource,
}

impl IntakeSettings {
    /// `None` when [`ADDRESS_VARIABLE`] is unset; the settings when it is
    /// set with a non-empty admitted list and this process's workload
    /// certificate; a refusal naming the missing piece otherwise.
    pub fn from_lookup(
        deployment: Deployment,
        lookup: &dyn Fn(&str) -> Option<String>,
    ) -> Result<Option<Self>> {
        let set = |name: &str| {
            lookup(name)
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty())
        };
        let admitted: Vec<String> = set(ADMITTED_VARIABLE)
            .map(|list| {
                list.split(',')
                    .map(str::trim)
                    .filter(|name| !name.is_empty())
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        let Some(address) = set(ADDRESS_VARIABLE) else {
            if !admitted.is_empty() {
                return Err(Error::invalid(format!(
                    "configuration: {ADMITTED_VARIABLE} is set and {ADDRESS_VARIABLE} is not; an \
                     admitted list for an intake nothing serves reads as a carrier that exists. \
                     Set {ADDRESS_VARIABLE}, or unset {ADMITTED_VARIABLE}"
                )));
            }
            return Ok(None);
        };
        if admitted.is_empty() {
            return Err(Error::invalid(format!(
                "configuration: {ADDRESS_VARIABLE}={address} and {ADMITTED_VARIABLE} is empty; \
                 an intake that admits every certificate the pool issues lets any workload halt \
                 any cell. Name qip-ledgerd's workload name"
            )));
        }
        PeerNames::new(admitted.clone())
            .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))?;
        let tls = link_source(deployment, lookup)?.ok_or_else(|| {
            Error::invalid(format!(
                "configuration: {ADDRESS_VARIABLE}={address} and this process has no workload \
                 certificate; the custody-halt intake is served only over mutual TLS, in every \
                 deployment. Set QIP_TLS_MODE=cas (or mtls with the certificate, key and roots)"
            ))
        })?;
        Ok(Some(Self {
            address,
            admitted,
            tls,
        }))
    }

    /// The names the listener's [`qip_transport::tls::TlsServer`] admits.
    pub fn peer_names(&self) -> Result<PeerNames> {
        PeerNames::new(self.admitted.clone())
    }
}

/// A bound intake: the server to serve, and the issued certificate whose
/// renewal loop must outlive it (`None` for hand-placed files).
pub struct BoundIntake {
    pub server: qip_transport::server::Server,
    pub certificate: Option<Arc<qip_transport::cas::CasIdentity>>,
}

impl std::fmt::Debug for BoundIntake {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("BoundIntake")
            .field("issued", &self.certificate.is_some())
            .finish_non_exhaustive()
    }
}

/// Bind the intake on its own mutual-TLS listener, presenting this process's
/// workload certificate and admitting only `settings.admitted`. A separate
/// listener from the API's: the API's port is plaintext behind Cloud Run's
/// front end with bearer tokens, and a halt route there would be reachable
/// by anything holding an operator's token rather than by the ledger's
/// certificate alone.
pub fn bind(
    settings: &IntakeSettings,
    mesh: Option<Arc<Mutex<MeshBackbone>>>,
    clock: Arc<dyn Clock>,
) -> Result<BoundIntake> {
    use qip_transport::server::{Server, ServerLimits};
    use qip_transport::tls::{TlsServer, WorkloadIdentity};
    let (identity, certificate) = match &settings.tls {
        TlsSource::Files(paths) => (Arc::new(WorkloadIdentity::from_files(paths)?), None),
        TlsSource::Issued(cas) => {
            let issued = qip_storage::gcp::workload_certificate::workload_certificate(
                cas,
                "qip-api",
                Arc::clone(&clock),
            )?;
            (issued.identity(), Some(Arc::new(issued)))
        }
    };
    let server = Server::bind_tls(
        &settings.address,
        Arc::new(HaltIntake::new(settings.admitted.clone(), mesh, clock)),
        ServerLimits::default(),
        TlsServer {
            config: identity.server_config()?,
            peers: settings.peer_names()?,
        },
    )?;
    Ok(BoundIntake {
        server,
        certificate,
    })
}

/// Why a posted halt was not accepted, mapped to a status by [`HaltIntake`].
#[derive(Debug, PartialEq, Eq)]
pub enum Refusal {
    /// No admitted certificate behind the request (403).
    Caller(String),
    /// The body is not a custody halt this intake carries (400). Offering it
    /// again will not change the answer.
    Body(String),
}

/// Decide whether `body`, posted by `peer`, is a custody halt this intake
/// carries, and return the ledger's command unchanged when it is.
pub fn accept(
    peer: Option<&str>,
    admitted: &[String],
    body: &[u8],
) -> std::result::Result<HaltCommand, Refusal> {
    let Some(peer) = peer.map(str::trim).filter(|peer| !peer.is_empty()) else {
        return Err(Refusal::Caller(
            "no client certificate identity reached the handler; the intake is served only \
             over mutual TLS"
                .to_string(),
        ));
    };
    if !admitted.iter().any(|name| name == peer) {
        return Err(Refusal::Caller(format!(
            "{peer} is not a workload this intake admits"
        )));
    }
    let command: HaltCommand = serde_json::from_slice(body)
        .map_err(|error| Refusal::Body(format!("the body is not a halt command: {error}")))?;
    if !command.signature.is_empty() {
        return Err(Refusal::Body(
            "the halt arrived signed; the centre signs halts, and a signature from the carrier \
             is one nobody here made"
                .to_string(),
        ));
    }
    if command.cell.trim().is_empty() || command.cell.trim() != command.cell {
        return Err(Refusal::Body(format!(
            "the halt names no cell, or one with surrounding whitespace: {:?}",
            command.cell
        )));
    }
    if !command.reason.starts_with(CUSTODY_REASON_PREFIX) {
        return Err(Refusal::Body(format!(
            "the reason does not start {CUSTODY_REASON_PREFIX:?}; this intake carries custody \
             reconciliation halts and nothing else"
        )));
    }
    if command.reason.len() > MAX_REASON_BYTES {
        return Err(Refusal::Body(format!(
            "the reason is {} bytes, over the {MAX_REASON_BYTES} a custody halt can need",
            command.reason.len()
        )));
    }
    Ok(command)
}

/// The intake's request handler: admit, sign, send to the one cell.
pub struct HaltIntake {
    admitted: Vec<String>,
    mesh: Option<Arc<Mutex<MeshBackbone>>>,
    clock: Arc<dyn Clock>,
}

impl std::fmt::Debug for HaltIntake {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("HaltIntake")
            .field("admitted", &self.admitted)
            .field("mesh", &self.mesh.is_some())
            .finish_non_exhaustive()
    }
}

impl HaltIntake {
    pub fn new(
        admitted: Vec<String>,
        mesh: Option<Arc<Mutex<MeshBackbone>>>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            admitted,
            mesh,
            clock,
        }
    }

    /// The start-up line.
    pub fn banner(settings: Option<&IntakeSettings>) -> String {
        match settings {
            Some(settings) => format!(
                "custody halts: accepted at {}{PATH} over mutual TLS from {}; each is signed \
                 here and sent to the one cell it names",
                settings.address,
                settings.admitted.join(", ")
            ),
            None => format!(
                "custody halts: NOT ACCEPTED — {ADDRESS_VARIABLE} is unset, so a custody break \
                 qip-ledgerd journals stays in its outbox and halts no cell"
            ),
        }
    }

    fn outcome(summary: &PolicySummary, cell: &str) -> Response {
        if summary.sent == 1 {
            return Response::json(
                202,
                format!(r#"{{"carried":{}}}"#, crate::json::string(cell)),
            );
        }
        let detail = serde_json::to_string(summary).unwrap_or_else(|_| "null".to_string());
        // A cell this centre does not serve will not appear by retrying, so
        // it is a refusal the ledger reports; everything else (no signer
        // yet, an open circuit, a send that failed) may clear, and the ledger
        // offers the halt again.
        let status = if summary
            .errors
            .iter()
            .any(|error| error.contains(UNKNOWN_CELL))
        {
            422
        } else {
            503
        };
        Response::json(
            status,
            format!(
                r#"{{"error":"the halt was not sent; it stays in the ledger's outbox","summary":{detail}}}"#
            ),
        )
    }
}

impl Handler for HaltIntake {
    fn handle(&self, request: &Request) -> Response {
        if request.path != PATH {
            return Response::json(404, r#"{"error":"the intake serves one route"}"#);
        }
        if request.method != Method::Post {
            return Response::json(405, r#"{"error":"a custody halt is a POST"}"#);
        }
        let command = match accept(
            request.header(PEER_IDENTITY_HEADER),
            &self.admitted,
            &request.body,
        ) {
            Ok(command) => command,
            Err(Refusal::Caller(reason)) => {
                return Response::json(
                    403,
                    format!(r#"{{"error":{}}}"#, crate::json::string(&reason)),
                );
            }
            Err(Refusal::Body(reason)) => {
                return Response::json(
                    400,
                    format!(r#"{{"error":{}}}"#, crate::json::string(&reason)),
                );
            }
        };
        let Some(mesh) = &self.mesh else {
            return Response::json(
                503,
                r#"{"error":"this qip-api serves no mesh, so no cell can be reached; the halt stays in the ledger's outbox"}"#,
            );
        };
        let Ok(mut mesh) = mesh.lock() else {
            return Response::json(503, r#"{"error":"the mesh backbone lock is poisoned"}"#);
        };
        let summary = mesh.halt_cell(&command, self.clock.now());
        Self::outcome(&summary, &command.cell)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use qip_core::Timestamp;

    const LEDGER: &str = "qip-dev-ledgerd.paper.iam.gserviceaccount.com";

    fn admitted() -> Vec<String> {
        vec![LEDGER.to_string()]
    }

    fn halt(reason: &str) -> HaltCommand {
        HaltCommand::new(
            "cell-local".to_string(),
            Timestamp::from_secs(1_760_000_000),
            reason,
        )
    }

    fn body(command: &HaltCommand) -> Vec<u8> {
        serde_json::to_vec(command).expect("a halt serialises")
    }

    fn custody() -> HaltCommand {
        halt(
            "custody reconciliation break at XSIM for session s-1 sequence 7: cash:USD venue over cell",
        )
    }

    /// The admitting half: the ledger's own command, from the ledger's own
    /// certificate, is accepted unchanged.
    #[test]
    fn the_ledgers_custody_halt_from_its_certificate_is_accepted_unchanged() {
        let command = custody();
        assert_eq!(
            accept(Some(LEDGER), &admitted(), &body(&command)),
            Ok(command)
        );
    }

    /// Mutation: drop the admitted-list check in `accept` (another pool
    /// certificate's halt is carried).
    #[test]
    fn a_caller_without_an_admitted_certificate_is_refused_whatever_it_posts() {
        for peer in [
            None,
            Some(""),
            Some("qip-dev-fabricd.paper.iam.gserviceaccount.com"),
        ] {
            assert!(
                matches!(
                    accept(peer, &admitted(), &body(&custody())),
                    Err(Refusal::Caller(_))
                ),
                "{peer:?} was admitted"
            );
        }
    }

    /// Mutations: drop the signature check (a carrier-signed halt is
    /// accepted); drop the reason-prefix check (an arbitrary halt is
    /// accepted).
    #[test]
    fn a_signed_halt_or_one_that_is_not_a_custody_break_is_refused() {
        let mut signed = custody();
        signed.signature = "00".repeat(32);
        assert!(matches!(
            accept(Some(LEDGER), &admitted(), &body(&signed)),
            Err(Refusal::Body(reason)) if reason.contains("arrived signed")
        ));
        let other = halt("operator drill");
        assert!(matches!(
            accept(Some(LEDGER), &admitted(), &body(&other)),
            Err(Refusal::Body(reason)) if reason.contains(CUSTODY_REASON_PREFIX)
        ));
        let unknown = br#"{"cell":"cell-local","issued_at":0,"reason":"custody reconciliation break at X","signature":"","extra":1}"#;
        assert!(matches!(
            accept(Some(LEDGER), &admitted(), unknown),
            Err(Refusal::Body(_))
        ));
    }

    fn lookup(vars: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let vars: Vec<(String, String)> = vars
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect();
        move |name| {
            vars.iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.clone())
        }
    }

    /// Mutations: admit an empty list (the empty-list refusal fails); fall
    /// back to a plaintext intake when no certificate source exists (the
    /// no-certificate refusal fails, in `local` too).
    #[test]
    fn an_intake_with_no_admitted_names_or_no_certificate_does_not_start() {
        assert!(
            IntakeSettings::from_lookup(Deployment::Dev, &lookup(&[]))
                .expect("unset is no intake")
                .is_none()
        );
        let empty = IntakeSettings::from_lookup(
            Deployment::Dev,
            &lookup(&[(ADDRESS_VARIABLE, "0.0.0.0:8443")]),
        )
        .expect_err("an intake that admits everyone");
        assert!(
            empty.message().contains(ADMITTED_VARIABLE),
            "{}",
            empty.message()
        );
        // Deployed with no certificate: the link's own refusal stops it.
        let deployed = IntakeSettings::from_lookup(
            Deployment::Dev,
            &lookup(&[
                (ADDRESS_VARIABLE, "0.0.0.0:8443"),
                (ADMITTED_VARIABLE, LEDGER),
            ]),
        )
        .expect_err("a deployed intake with no certificate");
        assert!(
            deployed.message().contains("no fallback to plaintext"),
            "{}",
            deployed.message()
        );
        // On a developer's machine that chose plaintext: still refused, by
        // the intake's own rule. Every other link may be plaintext there;
        // this one may not.
        let local = IntakeSettings::from_lookup(
            Deployment::Local,
            &lookup(&[
                (ADDRESS_VARIABLE, "127.0.0.1:8443"),
                (ADMITTED_VARIABLE, LEDGER),
                ("QIP_TLS_MODE", "plaintext"),
            ]),
        )
        .expect_err("a plaintext intake on a developer's machine");
        assert!(
            local.message().contains("only over mutual TLS"),
            "{}",
            local.message()
        );
        let stray =
            IntakeSettings::from_lookup(Deployment::Dev, &lookup(&[(ADMITTED_VARIABLE, LEDGER)]))
                .expect_err("an admitted list with no intake");
        assert!(
            stray.message().contains(ADDRESS_VARIABLE),
            "{}",
            stray.message()
        );
    }
}
