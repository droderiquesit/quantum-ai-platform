//! The ledger's obligations, read from `qip-ledgerd` before each cycle
//! (R12-CAPITAL-4086).
//!
//! The survival waterfall reserves margin, collateral and unsettled cash
//! before it sizes anything, and the ledger is the only source of those
//! three figures. `qip-ledgerd` serves them at
//! `GET /api/v1/ledger/obligations?unit=&as_of=`, and
//! `Platform::observe_ledger_obligations` takes them, but nothing in a
//! shipped binary connected the two, so every cycle sized against a
//! waterfall that reserved nothing the ledger held.
//!
//! Each `POST /cycle` reads the route at the cycle's instant in the
//! settlement currency and installs the reading before the cycle runs. A
//! timeout, a non-200 answer or a body that does not decode installs no
//! reading and is recorded as a cycle problem: the cycle runs on the last
//! reading the platform holds, said aloud, rather than on a figure nobody
//! read. Unset [`URL_VARIABLE`] reads nothing and says so at start-up, as
//! the desk shipper does.
//!
//! The read happens under the platform lock, because the instant it is
//! taken at is the cycle's, which only exists once the feed has sensed under
//! that lock. The bounds are therefore tight and explicit: one second on
//! each socket operation, and [`TOTAL_DEADLINE`] on the read as a whole, so
//! a ledger that does not answer costs the cycle that long, not a hang.

use qip_contracts::ledger::LedgerObligations;
use qip_core::Timestamp;
use qip_core::deployment::Deployment;
use qip_core::error::{Error, Result};
use qip_transport::http::Url;
use qip_transport::http::{ClientLimits, HttpClient, TlsHttpClient};
use qip_transport::tls::{TlsSource, WorkloadIdentity};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration as StdDuration;

/// The variable naming `qip-ledgerd`'s read API: `https://host:port` on a
/// deployment, where the ledger serves its read API only over mutual TLS
/// (decision 33.315, ADR 0112), or `http://` to a loopback address on a
/// developer's machine.
pub const URL_VARIABLE: &str = "QIP_LEDGERD_URL";

/// The settlement currency the survival waterfall sizes in, which is the
/// unit the reading is taken in.
pub const UNIT: &str = "USD";

/// The explicit bounds every read is taken under: a ledger that does not
/// answer in a second costs the cycle a second, not a hang.
fn limits() -> ClientLimits {
    ClientLimits {
        connect_timeout: StdDuration::from_secs(1),
        read_timeout: StdDuration::from_secs(1),
        write_timeout: StdDuration::from_secs(1),
        max_body: 64 * 1024,
        ..ClientLimits::default()
    }
}

/// How the reader reaches the ledger.
#[derive(Clone)]
enum Transport {
    /// Plaintext, to a loopback address only.
    Plain(HttpClient),
    /// Mutual TLS presenting this process's workload certificate. The issued
    /// identity, when CA Service issues it, is held so its renewal loop runs
    /// for as long as the reader exists.
    Tls(
        TlsHttpClient,
        #[allow(dead_code)] Option<Arc<qip_transport::cas::CasIdentity>>,
    ),
}

impl std::fmt::Debug for Transport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Plain(_) => f.write_str("Plain"),
            Self::Tls(..) => f.write_str("MutualTls"),
        }
    }
}

/// The wall-clock bound on one whole read: connect, request, every byte of
/// the answer and its decoding. [`limits`] bounds each socket operation, and
/// that alone does not bound the read — a ledger, or anything between it and
/// this process, that sends one byte every 900 ms never trips a one-second
/// read timeout and holds the platform lock for as long as it likes, up to
/// the 64 KiB body bound times the timeout. This is the bound that makes
/// "costs the cycle a second, not a hang" true of the read and not of each
/// syscall inside it.
pub const TOTAL_DEADLINE: StdDuration = StdDuration::from_secs(2);

/// Reads `qip-ledgerd`'s obligations, or nothing when no URL is set.
#[derive(Clone, Debug)]
pub struct LedgerObligationsReader {
    base: Option<String>,
    transport: Transport,
    /// Set while a read's worker is still running. A read abandoned at
    /// [`TOTAL_DEADLINE`] leaves its worker to finish under the per-I/O
    /// timeouts; the next read refuses rather than start a second one, so a
    /// ledger that dribbles holds at most one thread, never one per cycle.
    in_flight: Arc<AtomicBool>,
}

/// Clears the in-flight flag when the worker ends, however it ends.
struct InFlight(Arc<AtomicBool>);

impl Drop for InFlight {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

/// Whether `host` (as a URL carries it) is a loopback address.
fn is_loopback(host: &str) -> bool {
    let host = host.trim_start_matches('[').trim_end_matches(']');
    host == "localhost"
        || host
            .parse::<std::net::IpAddr>()
            .is_ok_and(|address| address.is_loopback())
}

impl LedgerObligationsReader {
    /// From the environment (decision 33.315). Unset reads nothing. An
    /// `https://` URL needs this process's workload certificate —
    /// `QIP_TLS_MODE=cas` (CA Service issues it to qip-api's own service
    /// account) or `mtls` with the certificate, key and roots placed — and a
    /// certificate that cannot be loaded stops the process here: there is no
    /// plaintext fallback. An `http://` URL is admitted only to a loopback
    /// address, a developer's own machine; anything else is refused.
    pub fn from_lookup(
        lookup: &dyn Fn(&str) -> Option<String>,
        deployment: Deployment,
        clock: Arc<dyn qip_core::Clock>,
    ) -> Result<Self> {
        let base = lookup(URL_VARIABLE)
            .map(|value| value.trim().trim_end_matches('/').to_string())
            .filter(|value| !value.is_empty());
        let Some(base) = base else {
            return Ok(Self::new(None));
        };
        // The gate reads the host the client will connect to, through the
        // client's own parser: a hand-split authority read
        // `http://localhost:80@evil.example` as `localhost`, and a gate that
        // disagrees with its client about what an address is admits what the
        // client would open somewhere else (see `require_loopback_egress`).
        if base.starts_with("http://") {
            let url = Url::parse(&base).map_err(|error| {
                Error::invalid(format!(
                    "configuration: {URL_VARIABLE} is not an address the client can read: {error}"
                ))
            })?;
            if !is_loopback(url.host()) {
                return Err(Error::invalid(format!(
                    "configuration: {URL_VARIABLE}={base} is plaintext to a host that is not \
                     loopback; qip-ledgerd serves its read API only over mutual TLS (decision \
                     33.315, ADR 0112), so name it https:// and give this process its workload \
                     certificate"
                )));
            }
            return Ok(Self::new(Some(base)));
        }
        if !base.starts_with("https://") {
            return Err(Error::invalid(format!(
                "configuration: {URL_VARIABLE}={base} is neither https:// nor a loopback http://"
            )));
        }
        Url::parse_https(&base).map_err(|error| {
            Error::invalid(format!(
                "configuration: {URL_VARIABLE} is not an address the client can read: {error}"
            ))
        })?;
        let source = qip_transport::tls::link_source(deployment, lookup)?.ok_or_else(|| {
            Error::invalid(format!(
                "configuration: {URL_VARIABLE}={base} is mutual TLS and this process has no \
                 workload certificate; set QIP_TLS_MODE=cas (or mtls with the certificate, key \
                 and roots). There is no plaintext fallback"
            ))
        })?;
        let (identity, issued) = match source {
            TlsSource::Files(paths) => (Arc::new(WorkloadIdentity::from_files(&paths)?), None),
            TlsSource::Issued(settings) => {
                let issued = qip_storage::gcp::workload_certificate::workload_certificate(
                    &settings, "qip-api", clock,
                )?;
                (issued.identity(), Some(Arc::new(issued)))
            }
        };
        let client = TlsHttpClient::new(limits(), identity.client_config()?);
        Ok(Self {
            base: Some(base),
            transport: Transport::Tls(client, issued),
            in_flight: Arc::new(AtomicBool::new(false)),
        })
    }

    /// A plaintext reader for `base`, or one that reads nothing for `None`.
    pub fn new(base: Option<String>) -> Self {
        Self {
            base,
            transport: Transport::Plain(HttpClient::new(limits())),
            in_flight: Arc::new(AtomicBool::new(false)),
        }
    }

    /// A mutual-TLS reader for `base` with the given client configuration —
    /// for a test holding the in-tree fixture's identity.
    pub fn over_tls(base: String, config: Arc<qip_transport::rustls::ClientConfig>) -> Self {
        Self {
            base: Some(base),
            transport: Transport::Tls(TlsHttpClient::new(limits(), config), None),
            in_flight: Arc::new(AtomicBool::new(false)),
        }
    }

    /// The start-up line.
    pub fn banner(&self) -> String {
        match &self.base {
            Some(base) => {
                format!("ledger obligations: read from {base} before every cycle, in {UNIT}")
            }
            None => format!(
                "ledger obligations: NOT READ — {URL_VARIABLE} is unset, so the survival \
                 waterfall reserves no margin, collateral or unsettled cash the ledger holds"
            ),
        }
    }

    /// The ledger's obligations as of `at`, `Ok(None)` when no URL is set,
    /// or the reason no reading was taken. The whole read is bounded by
    /// [`TOTAL_DEADLINE`]; a read still running when it passes is abandoned
    /// and reported, and no second read starts until it ends.
    pub fn read(&self, at: Timestamp) -> std::result::Result<Option<LedgerObligations>, String> {
        let Some(base) = &self.base else {
            return Ok(None);
        };
        let url = format!(
            "{base}/api/v1/ledger/obligations?unit={UNIT}&as_of={}",
            at.as_secs()
        );
        self.bounded("obligations", url, |transport, url| {
            let response = exchange(&transport, Verb::Get, &url, None)?;
            if response.status != 200 {
                return Err(format!(
                    "the ledger answered {} {} for its obligations at {url}",
                    response.status, response.reason
                ));
            }
            serde_json::from_slice(&response.body).map_err(|error| {
                format!("the ledger's obligations from {url} did not decode: {error}")
            })
        })
        .map(Some)
    }

    /// The custody halts the ledger holds that the centre has not
    /// acknowledged (R12-LEDGER-10185, decision 33.341), `Ok(None)` when no
    /// URL is set, or the reason no reading was taken. Read over the same
    /// link and under the same bounds as the obligations, and a failure is
    /// handled the same way: reported, never skipped silently.
    pub fn pending_custody_halts(&self) -> std::result::Result<Option<Vec<PendingHalt>>, String> {
        let Some(base) = &self.base else {
            return Ok(None);
        };
        let url = format!("{base}{CUSTODY_HALTS_PATH}");
        self.bounded("custody-halt outbox", url, |transport, url| {
            let response = exchange(&transport, Verb::Get, &url, None)?;
            if response.status != 200 {
                return Err(format!(
                    "the ledger answered {} {} for its custody-halt outbox at {url}",
                    response.status, response.reason
                ));
            }
            serde_json::from_slice::<Outbox>(&response.body)
                .map(|outbox| outbox.halts)
                .map_err(|error| {
                    format!("the ledger's custody-halt outbox from {url} did not decode: {error}")
                })
        })
        .map(Some)
    }

    /// Acknowledge that the halt at `key`, raised at `issued_at`, was signed
    /// and sent: the one write this process makes to the ledger (decision
    /// 33.341). Called only after the mesh answered carried.
    pub fn acknowledge_custody_halt(
        &self,
        key: &str,
        issued_at: Timestamp,
    ) -> std::result::Result<(), String> {
        let Some(base) = &self.base else {
            return Err("no ledger is configured to acknowledge to".to_string());
        };
        let url = format!("{base}{CUSTODY_HALT_ACK_PATH}");
        let body = serde_json::json!({ "key": key, "issued_at": issued_at }).to_string();
        self.bounded(
            "custody-halt acknowledgement",
            url,
            move |transport, url| {
                let response = exchange(&transport, Verb::Post, &url, Some(body.into_bytes()))?;
                if response.status != 200 {
                    return Err(format!(
                        "the ledger answered {} {} to the acknowledgement at {url}: {}",
                        response.status,
                        response.reason,
                        String::from_utf8_lossy(&response.body)
                    ));
                }
                Ok(())
            },
        )
    }

    /// Run `job` on a worker thread under [`TOTAL_DEADLINE`], one at a time:
    /// a call still running past its deadline is abandoned, and no second
    /// call starts beside it.
    fn bounded<T, F>(&self, what: &str, url: String, job: F) -> std::result::Result<T, String>
    where
        T: Send + 'static,
        F: FnOnce(Transport, String) -> std::result::Result<T, String> + Send + 'static,
    {
        if self
            .in_flight
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return Err(format!(
                "the ledger's {what} was not read from {url}: an earlier call abandoned at \
                 its {}s deadline is still running, and no second call is started beside it",
                TOTAL_DEADLINE.as_secs()
            ));
        }
        let guard = InFlight(Arc::clone(&self.in_flight));
        let transport = self.transport.clone();
        let (sender, receiver) = std::sync::mpsc::sync_channel(1);
        let worker_url = url.clone();
        let spawned = std::thread::Builder::new()
            .name("ledger-read".to_string())
            .spawn(move || {
                let _guard = guard;
                // The receiver may be gone after the deadline; the answer is
                // then dropped, which is what abandoning it means.
                let _ = sender.send(job(transport, worker_url));
            });
        if let Err(error) = spawned {
            // The closure, and with it the guard, was dropped unrun.
            return Err(format!(
                "the ledger's {what} was not read from {url}: no reader thread: {error}"
            ));
        }
        match receiver.recv_timeout(TOTAL_DEADLINE) {
            Ok(result) => result,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => Err(format!(
                "the ledger's {what} was not read from {url}: no complete answer within \
                 the {}s deadline",
                TOTAL_DEADLINE.as_secs()
            )),
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => Err(format!(
                "the ledger's {what} was not read from {url}: the reader thread ended \
                 without an answer"
            )),
        }
    }
}

/// The ledger's custody-halt outbox route.
pub const CUSTODY_HALTS_PATH: &str = "/api/v1/ledger/custody-halts";
/// The ledger's one acknowledgement route.
pub const CUSTODY_HALT_ACK_PATH: &str = "/api/v1/ledger/custody-halts/ack";

/// One halt the ledger offers: the key to acknowledge it by, and the
/// ledger's unsigned command.
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PendingHalt {
    pub key: String,
    pub halt: qip_contracts::policy::HaltCommand,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Outbox {
    halts: Vec<PendingHalt>,
}

#[derive(Clone, Copy)]
enum Verb {
    Get,
    Post,
}

/// One request over `transport`, under the per-I/O [`limits`].
fn exchange(
    transport: &Transport,
    verb: Verb,
    url: &str,
    body: Option<Vec<u8>>,
) -> std::result::Result<qip_transport::http::HttpResponse, String> {
    use qip_transport::http::{HttpRequest, Method};
    let method = match verb {
        Verb::Get => Method::Get,
        Verb::Post => Method::Post,
    };
    let request = match (transport, body) {
        (Transport::Plain(_), Some(body)) => HttpRequest::json(method, url, body),
        (Transport::Plain(_), None) => HttpRequest::new(method, url),
        (Transport::Tls(..), Some(body)) => HttpRequest::json_tls(method, url, body),
        (Transport::Tls(..), None) => HttpRequest::new_tls(method, url),
    }
    .map_err(|error| format!("the ledger was not called at {url}: {error}"))?;
    match transport {
        Transport::Plain(client) => client.send(&request),
        Transport::Tls(client, _) => client.send(&request),
    }
    .map_err(|error| format!("the ledger was not reached at {url}: {error}"))
}
