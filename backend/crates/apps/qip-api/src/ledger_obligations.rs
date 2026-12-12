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
//! that lock. The timeouts are therefore tight and explicit: a ledger that
//! does not answer in a second costs the cycle a second, not a hang.

use qip_contracts::ledger::LedgerObligations;
use qip_core::Timestamp;
use qip_core::deployment::Deployment;
use qip_core::error::{Error, Result};
use qip_transport::http::{ClientLimits, HttpClient, TlsHttpClient};
use qip_transport::tls::{TlsSource, WorkloadIdentity};
use std::sync::Arc;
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

/// Reads `qip-ledgerd`'s obligations, or nothing when no URL is set.
#[derive(Clone, Debug)]
pub struct LedgerObligationsReader {
    base: Option<String>,
    transport: Transport,
}

/// Whether `host` (as a URL carries it) is a loopback address.
fn is_loopback(host: &str) -> bool {
    let host = host.trim_start_matches('[').trim_end_matches(']');
    host == "localhost"
        || host
            .parse::<std::net::IpAddr>()
            .is_ok_and(|address| address.is_loopback())
}

/// The host of an `http://` or `https://` base, without port or path.
fn host_of(base: &str) -> &str {
    let rest = base.split_once("://").map_or(base, |(_, rest)| rest);
    let authority = rest.split('/').next().unwrap_or(rest);
    if let Some(stripped) = authority.strip_prefix('[') {
        return stripped.split(']').next().unwrap_or(stripped);
    }
    authority
        .rsplit_once(':')
        .map_or(authority, |(host, _)| host)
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
        if base.starts_with("http://") {
            if !is_loopback(host_of(&base)) {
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
        })
    }

    /// A plaintext reader for `base`, or one that reads nothing for `None`.
    pub fn new(base: Option<String>) -> Self {
        Self {
            base,
            transport: Transport::Plain(HttpClient::new(limits())),
        }
    }

    /// A mutual-TLS reader for `base` with the given client configuration —
    /// for a test holding the in-tree fixture's identity.
    pub fn over_tls(base: String, config: Arc<qip_transport::rustls::ClientConfig>) -> Self {
        Self {
            base: Some(base),
            transport: Transport::Tls(TlsHttpClient::new(limits(), config), None),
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
    /// or the reason no reading was taken.
    pub fn read(&self, at: Timestamp) -> std::result::Result<Option<LedgerObligations>, String> {
        let Some(base) = &self.base else {
            return Ok(None);
        };
        let url = format!(
            "{base}/api/v1/ledger/obligations?unit={UNIT}&as_of={}",
            at.as_secs()
        );
        let fetched = match &self.transport {
            Transport::Plain(client) => client.get(&url),
            Transport::Tls(client, _) => {
                qip_transport::http::HttpRequest::new_tls(qip_transport::http::Method::Get, &url)
                    .and_then(|request| client.send(&request))
            }
        };
        let response = fetched.map_err(|error| {
            format!("the ledger's obligations were not read from {url}: {error}")
        })?;
        if response.status != 200 {
            return Err(format!(
                "the ledger answered {} {} for its obligations at {url}",
                response.status, response.reason
            ));
        }
        let obligations: LedgerObligations =
            serde_json::from_slice(&response.body).map_err(|error| {
                format!("the ledger's obligations from {url} did not decode: {error}")
            })?;
        Ok(Some(obligations))
    }
}
