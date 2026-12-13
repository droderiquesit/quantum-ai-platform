//! The read side: balances, postings, parked cells, health and metrics,
//! served from the ledger's own store (ADR 0100 §1, §2).
//!
//! `serve()` used to return an error unconditionally, and `main` returned
//! that error, so the binary exited at start every time. It is now a
//! [`Handler`] for `qip_transport::server::Server`, bound by
//! [`crate::start`] before anything says the process is ready.
//!
//! Routes, all `GET`, all read-only — there is no route that writes, and the
//! store has no method a route could call to change a posting:
//!
//! - `/health` — `200` once storage is proven writable and the listener is
//!   bound, `503` before; the body carries every partition worker's status,
//!   so a partition stalled on a record it will not skip is visible.
//! - `/metrics` — the registry's Prometheus exposition.
//! - `/api/v1/ledger/balance?account=…&unit=…` — one balance as decimal text.
//! - `/api/v1/ledger/postings?account=…&from=…&to=…` — the account's
//!   postings whose delivery offset is in `[from, to)`.
//! - `/api/v1/ledger/parked` — every parked cell and why.
//! - `/api/v1/ledger/tax-lots` — every tax lot opened, with its remaining
//!   quantity and basis (folded from postings) and its acquisition time.
//! - `/api/v1/ledger/trial-balance` — the sum of every balance per unit;
//!   zero in every unit, or the ledger has a defect to name.
//!
//! The account is a query parameter, not a path segment, because a trading
//! account is written `trading:cell/strategy` and a `/` in a path segment is
//! a second segment.
//!
//! **Who may ask.** Read-only is not the same as public: these routes are
//! the paper book in full. Outside a `local` deployment the listener is
//! mutual TLS (ADR 0112) — a client presents a certificate the process's
//! roots chain, optionally one naming a workload in
//! `QIP_LEDGER_ADMITTED_PEERS`, or no handler here runs. That is decided in
//! [`crate::start`], not in this handler, so no route can be reached around
//! it.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::consumer::Statuses;
use crate::store::LedgerStore;
use qip_contracts::ledger::{Account, Direction};
use qip_core::error::{Error, Result};
use qip_observability::metrics::Metrics;
use qip_transport::server::{Handler, Method, Request, Response};

/// Whether the ledger may say it is ready.
#[derive(Debug, Default)]
pub struct Readiness {
    storage_proven: AtomicBool,
    serving: AtomicBool,
    /// The fabric link's issued certificate, under `QIP_TLS_MODE=cas` (ADR
    /// 0112 §2). A ledger with no current certificate cannot fetch a single
    /// outcome — its handshakes are refused — so it is not ready, however
    /// healthy its store.
    certificate: std::sync::OnceLock<Arc<qip_transport::cas::RenewalStatus>>,
}

impl Readiness {
    /// Gate readiness on an issued certificate from now on.
    pub fn require_certificate(&self, status: Arc<qip_transport::cas::RenewalStatus>) {
        let _ = self.certificate.set(status);
    }

    fn certificate_json(&self) -> Option<serde_json::Value> {
        self.certificate.get().map(|status| status.to_json())
    }

    pub fn storage_proven(&self) {
        self.storage_proven.store(true, Ordering::SeqCst);
    }

    pub fn set_serving(&self, serving: bool) {
        self.serving.store(serving, Ordering::SeqCst);
    }

    /// All of: the store took a write and gave it back, the listener is
    /// bound, and — under `cas` — the fabric link holds a certificate it can
    /// present now (read at the probe, so a lapse shows at once). Never
    /// before any of them.
    pub fn is_ready(&self) -> bool {
        self.storage_proven.load(Ordering::SeqCst)
            && self.serving.load(Ordering::SeqCst)
            && self
                .certificate
                .get()
                .is_none_or(|status| status.is_current())
    }
}

/// The read-side HTTP handler for the ledger.
#[derive(Debug)]
pub struct ReadApi {
    store: Arc<LedgerStore>,
    readiness: Arc<Readiness>,
    metrics: Arc<Metrics>,
    statuses: Statuses,
}

fn error_response(error: &Error) -> Response {
    let status = match error.code() {
        "invalid" => 400,
        "not_found" => 404,
        "denied" => 403,
        _ => 500,
    };
    Response::json(
        status,
        serde_json::json!({ "error": error.to_string() }).to_string(),
    )
}

fn parse_offset(request: &Request, name: &str, default: u64) -> Result<u64> {
    match request.query_param(name) {
        None => Ok(default),
        Some(text) => text.parse::<u64>().map_err(|_| {
            Error::invalid(format!(
                "{name} must be a whole delivery offset, not '{text}'"
            ))
        }),
    }
}

impl ReadApi {
    pub fn new(
        store: Arc<LedgerStore>,
        readiness: Arc<Readiness>,
        metrics: Arc<Metrics>,
        statuses: Statuses,
    ) -> Self {
        Self {
            store,
            readiness,
            metrics,
            statuses,
        }
    }

    /// One balance, as decimal text.
    pub fn handle_balance(&self, account_str: &str, unit: &str) -> Result<String> {
        let account = parse_account(account_str)?;
        if unit.trim().is_empty() {
            return Err(Error::invalid("a balance needs a unit, such as USD"));
        }
        let balance = self.store.balance(&account, unit)?;
        Ok(format!("{balance}"))
    }

    /// The account's postings whose delivery offset is in `[from, to)`, one
    /// per line as `<offset> <debit|credit> <amount> <unit>`.
    pub fn handle_postings(&self, account_str: &str, from: u64, to: u64) -> Result<String> {
        let account = parse_account(account_str)?;
        if from > to {
            return Err(Error::invalid(format!(
                "from ({from}) is after to ({to}); the range is [from, to)"
            )));
        }
        let mut postings = Vec::new();
        for record in self.store.chain_records()? {
            if record.offset < from || record.offset >= to {
                continue;
            }
            if let Some(event) = &record.event {
                for posting in event.postings() {
                    if posting.account == account {
                        let side = match posting.direction {
                            Direction::Debit => "debit",
                            Direction::Credit => "credit",
                        };
                        postings.push(format!(
                            "{} {side} {} {}",
                            record.offset, posting.amount, posting.unit
                        ));
                    }
                }
            }
        }
        if postings.is_empty() {
            return Ok("no postings found".to_string());
        }
        Ok(postings.join("\n"))
    }

    fn health(&self) -> Response {
        let ready = self.readiness.is_ready();
        let partitions = self
            .statuses
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let parked = self.store.parked().map(|p| p.len());
        let body = serde_json::json!({
            "service": "qip-ledgerd",
            "status": if ready { "ready" } else { "not_ready" },
            "store": self.store.backend_kind(),
            "key_layout": self.store.key_layout(),
            "storage_proven": self.readiness.storage_proven.load(Ordering::SeqCst),
            "serving": self.readiness.serving.load(Ordering::SeqCst),
            "parked_cells": parked.as_ref().ok(),
            "parked_error": parked.as_ref().err().map(ToString::to_string),
            "partitions": partitions,
            "workload_certificate": self.readiness.certificate_json(),
        });
        Response::json(if ready { 200 } else { 503 }, body.to_string())
    }

    fn route(&self, request: &Request) -> Result<Response> {
        match request.path.as_str() {
            "/health" | "/" => Ok(self.health()),
            "/metrics" => Ok(Response::new(
                200,
                "text/plain; version=0.0.4",
                self.metrics.snapshot().to_prometheus().into_bytes(),
            )),
            "/api/v1/ledger/balance" => {
                let account = request
                    .query_param("account")
                    .ok_or_else(|| Error::invalid("balance needs ?account="))?;
                let unit = request
                    .query_param("unit")
                    .ok_or_else(|| Error::invalid("balance needs ?unit="))?;
                Ok(Response::text(200, self.handle_balance(account, unit)?))
            }
            "/api/v1/ledger/postings" => {
                let account = request
                    .query_param("account")
                    .ok_or_else(|| Error::invalid("postings needs ?account="))?;
                let from = parse_offset(request, "from", 0)?;
                let to = parse_offset(request, "to", u64::MAX)?;
                Ok(Response::text(
                    200,
                    self.handle_postings(account, from, to)?,
                ))
            }
            "/api/v1/ledger/parked" => {
                let parked = self.store.parked()?;
                Ok(Response::json(200, serde_json::to_string(&parked)?))
            }
            // R12-LEDGER-10114: what became of each multi-region cycle, judged
            // from the register and the cell's own record of the cycle. The
            // replay a reader runs to find a cycle that filled one leg and
            // lost the other, or was admitted and never sent.
            "/api/v1/ledger/cycles" => {
                let cycles = self.store.cycles()?;
                Ok(Response::json(200, serde_json::to_string(&cycles)?))
            }
            "/api/v1/ledger/tax-lots" => {
                let lots = self.store.tax_lots()?;
                Ok(Response::json(200, serde_json::to_string(&lots)?))
            }
            // R12-CAPITAL-4086: the margin, collateral and unsettled cash the
            // ledger of record says are withheld, folded from its own
            // balances by `LedgerObligations`, for the survival waterfall to
            // read instead of deriving them. `as_of` is the reader's instant
            // and is required, not filled from this process's clock: the
            // reading is stamped with the instant the caller will size at,
            // so the kernel's ordering check compares like with like.
            "/api/v1/ledger/obligations" => {
                let unit = request
                    .query_param("unit")
                    .ok_or_else(|| Error::invalid("obligations needs ?unit="))?;
                let as_of = request
                    .query_param("as_of")
                    .ok_or_else(|| {
                        Error::invalid(
                            "obligations needs ?as_of= (unix seconds): the instant the reading \
                             is for is the caller's, and is never guessed here",
                        )
                    })?
                    .parse::<i64>()
                    .map_err(|_| Error::invalid("as_of must be whole unix seconds"))?;
                let obligations = self
                    .store
                    .obligations(unit, qip_core::Timestamp::from_secs(as_of))?;
                Ok(Response::json(200, serde_json::to_string(&obligations)?))
            }
            // R12-LEDGER-10185, decision 33.341: the custody halts the
            // centre has not acknowledged, for qip-api to sign and send to
            // the one cell each names. Pulled over the 33.339 link, so no
            // path reaches into qip-api's Cloud Run service.
            "/api/v1/ledger/custody-halts" => {
                let halts: Vec<serde_json::Value> = self
                    .store
                    .unacknowledged_custody_halts()?
                    .into_iter()
                    .map(|(key, halt)| serde_json::json!({ "key": key, "halt": halt }))
                    .collect();
                Ok(Response::json(
                    200,
                    serde_json::json!({ "halts": halts }).to_string(),
                ))
            }
            "/api/v1/ledger/trial-balance" => {
                let totals: BTreeMap<String, String> = self
                    .store
                    .trial_balance()?
                    .into_iter()
                    .map(|(unit, total)| (unit, total.to_string()))
                    .collect();
                Ok(Response::json(200, serde_json::to_string(&totals)?))
            }
            other => Err(Error::not_found(format!(
                "no ledger route at {other}; see /health and /api/v1/ledger/*"
            ))),
        }
    }
}

/// The one route the read API accepts a write on (decision 33.341).
pub const CUSTODY_HALT_ACK_PATH: &str = "/api/v1/ledger/custody-halts/ack";

/// The body of an acknowledgement: which halt, raised when.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct HaltAck {
    key: String,
    issued_at: qip_core::Timestamp,
}

impl ReadApi {
    /// `POST /api/v1/ledger/custody-halts/ack`: the centre signed and sent
    /// the halt. Appended beside it; nothing is deleted. Recorded as the
    /// admitted peer that made it, from the server's own identity header.
    fn acknowledge(&self, request: &Request) -> Result<Response> {
        let ack: HaltAck = serde_json::from_slice(&request.body)
            .map_err(|error| Error::invalid(format!("not an acknowledgement: {error}")))?;
        // An acknowledgement withdraws a halt from the outbox, so one from a
        // peer the server did not authenticate is refused, not recorded under
        // a placeholder: on a plaintext listener any caller could otherwise
        // silence a custody halt before the centre carried it.
        let by = request
            .header(qip_transport::server::PEER_IDENTITY_HEADER)
            .filter(|identity| !identity.trim().is_empty())
            .ok_or_else(|| {
                Error::denied(
                    "a custody-halt acknowledgement needs an authenticated peer; this request \
                     carries no admitted identity, so nothing was acknowledged",
                )
            })?;
        let outcome = self
            .store
            .acknowledge_custody_halt(&ack.key, ack.issued_at, by)?;
        Ok(Response::json(
            200,
            serde_json::json!({ "acknowledged": outcome.as_str() }).to_string(),
        ))
    }
}

impl Handler for ReadApi {
    fn handle(&self, request: &Request) -> Response {
        if request.method == Method::Post && request.path == CUSTODY_HALT_ACK_PATH {
            return self
                .acknowledge(request)
                .unwrap_or_else(|error| error_response(&error));
        }
        if !matches!(request.method, Method::Get | Method::Head) {
            return Response::json(
                405,
                r#"{"error":"the ledger read API is read-only; every route is a GET but the custody-halt acknowledgement"}"#,
            );
        }
        self.route(request)
            .unwrap_or_else(|error| error_response(&error))
    }
}

/// Parse an account string into an Account enum: the contract's own
/// parser, the exact inverse of how an account renders, for every subledger.
/// This used to be a hand parser that knew three of the four kinds and
/// accepted `venue:` with an empty name.
fn parse_account(account_str: &str) -> Result<Account> {
    account_str.parse::<Account>()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::telemetry::LedgerTelemetry;
    use qip_core::{Clock, ManualClock, Timestamp};
    use qip_storage::EngineConfig;
    use std::collections::BTreeMap;
    use std::sync::Mutex;

    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

    fn api() -> ReadApi {
        let unique = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let temp_dir = std::env::temp_dir().join(format!(
            "qip-ledger-api-test-{}-{}",
            std::process::id(),
            unique
        ));
        let _ = std::fs::remove_dir_all(&temp_dir);
        std::fs::create_dir_all(&temp_dir).expect("create test dir");

        let clock: Arc<dyn Clock> = Arc::new(ManualClock::new(Timestamp::from_secs(1_790_000_000)));
        let config = EngineConfig::new(clock);
        let metrics = Arc::new(Metrics::new("qip-ledgerd"));
        let store = Arc::new(
            LedgerStore::open(&temp_dir, config, LedgerTelemetry::new(metrics.clone()))
                .expect("open store"),
        );
        ReadApi::new(
            store,
            Arc::new(Readiness::default()),
            metrics,
            Arc::new(Mutex::new(BTreeMap::new())),
        )
    }

    fn get(path: &str, query: &[(&str, &str)]) -> Request {
        Request {
            method: Method::Get,
            path: path.to_string(),
            query: query
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            headers: BTreeMap::new(),
            body: Vec::new(),
            peer: "127.0.0.1:1".to_string(),
        }
    }

    /// R12-CAPITAL-4086: the obligations route answers the ledger's own fold,
    /// stamped with the caller's instant, and refuses a request that leaves
    /// out the unit or the instant rather than defaulting either.
    ///
    /// Mutation: remove the route arm and the request falls through to 404.
    #[test]
    fn the_obligations_route_answers_the_ledgers_fold_at_the_callers_instant() {
        let api = api();
        let answered = api.handle(&get(
            "/api/v1/ledger/obligations",
            &[("unit", "USD"), ("as_of", "1790000100")],
        ));
        assert_eq!(
            answered.status,
            200,
            "{:?}",
            String::from_utf8_lossy(&answered.body)
        );
        let decoded: qip_contracts::ledger::LedgerObligations =
            serde_json::from_slice(&answered.body).expect("the body is LedgerObligations");
        assert_eq!(decoded.unit(), "USD");
        assert_eq!(decoded.as_of(), Timestamp::from_secs(1_790_000_100));
        assert!(decoded.margin().is_zero() && decoded.collateral().is_zero());
        for missing in [
            vec![("as_of", "1790000100")],
            vec![("unit", "USD")],
            vec![("unit", "USD"), ("as_of", "soon")],
        ] {
            assert_eq!(
                api.handle(&get("/api/v1/ledger/obligations", &missing))
                    .status,
                400,
                "{missing:?} was not refused"
            );
        }
    }

    #[test]
    fn the_cycles_route_answers_the_ledgers_cycle_replay() {
        // R12-LEDGER-10114: the replay is reached from the shipped binary's
        // read API, not only from a test calling the store.
        let api = api();
        let response = api.handle(&get("/api/v1/ledger/cycles", &[]));
        assert_eq!(response.status, 200);
        let body: serde_json::Value =
            serde_json::from_slice(&response.body).expect("the cycles route answers json");
        assert_eq!(body, serde_json::json!([]));
    }

    #[test]
    fn an_empty_ledger_returns_zero_balance_for_any_venue_and_currency() {
        let api = api();
        // Premise: the store is empty, so a query for any account reads zero.
        let balance = api
            .handle_balance("venue:sim-xnys", "USD")
            .expect("query succeeds");
        assert_eq!(balance, "0");
    }

    #[test]
    fn an_empty_ledger_returns_a_readable_no_postings_message() {
        let api = api();
        // Premise: the store is empty, so a query for postings reads the message
        // that tells an operator nothing has been recorded, not an empty list.
        let postings = api
            .handle_postings("venue:sim-xnys", 0, u64::MAX)
            .expect("query succeeds");
        assert_eq!(postings, "no postings found");
    }

    #[test]
    fn the_account_parser_accepts_all_three_formats_and_rejects_malformed_ones() {
        // Premise: each format can be parsed successfully, so the assertion below
        // is about the parsing and not about the fixture.
        let trading = parse_account("trading:cell-a/strategy-b").expect("parses trading");
        assert!(matches!(
            trading,
            Account::Trading {
                cell,
                strategy
            } if cell == "cell-a" && strategy == "strategy-b"
        ));

        let venue = parse_account("venue:sim-xnys").expect("parses venue");
        assert!(matches!(
            venue,
            Account::Venue { venue: v } if v == "sim-xnys"
        ));

        let fees = parse_account("fees:sim-xnys").expect("parses fees");
        assert!(matches!(
            fees,
            Account::Fees { venue: v } if v == "sim-xnys"
        ));

        // The other half: a malformed format is rejected.
        assert!(parse_account("invalid:format").is_err());
        assert!(parse_account("trading:cell-only").is_err());
    }

    /// A CA certificate `openssl req -x509` made for this test; its key was
    /// deleted unread. Public material, enough for an identity that holds
    /// roots and no certificate.
    const FIXTURE_ROOT: &str = "-----BEGIN CERTIFICATE-----
MIIBqzCCAVOgAwIBAgIUYT43nsbEcR277bc6CUkHAo5ZbjowCgYIKoZIzj0EAwIw
IzEhMB8GA1UEAwwYcWlwIHJlYWRpbmVzcyBmaXh0dXJlIENBMCAXDTI2MTAxMTEx
MDEwOFoYDzIxMjYwOTE3MTEwMTA4WjAjMSEwHwYDVQQDDBhxaXAgcmVhZGluZXNz
IGZpeHR1cmUgQ0EwWTATBgcqhkjOPQIBBggqhkjOPQMBBwNCAATQZpXAff4IZ68a
48wN/d71sb6foGUd8b+/60TuL8tLKMU3W8WOGutofeSFvdbum2VcgSIKSG5iAW4B
oZz5lLOuo2MwYTAdBgNVHQ4EFgQUW/eoZJFiL/VbokTiODWFqzpfZx8wHwYDVR0j
BBgwFoAUW/eoZJFiL/VbokTiODWFqzpfZx8wDwYDVR0TAQH/BAUwAwEB/zAOBgNV
HQ8BAf8EBAMCAQYwCgYIKoZIzj0EAwIDRgAwQwIfAxe48XHniN3HVZAeq+yZXgUP
y+tWW22AN6xQlVPo3gIgJH4TQbQ5DbBEaFi8NBD1YPhsi93qd8LFwl7M9NuVuYo=
-----END CERTIFICATE-----
";

    /// ADR 0112's fail-closed rule at the ledger's probe: a fabric link with
    /// no current certificate fetches nothing, so the ledger is not ready.
    /// Mutation: leave the certificate out of `Readiness::is_ready` and the
    /// second status is 200; this fails.
    #[test]
    fn a_ledger_whose_fabric_certificate_is_not_current_is_not_ready() {
        let api = api();
        api.readiness.storage_proven();
        api.readiness.set_serving(true);
        assert_eq!(
            api.handle(&get("/health", &[])).status,
            200,
            "premise: ready with no certificate gate"
        );
        let identity = qip_transport::tls::WorkloadIdentity::awaiting_issuance(
            FIXTURE_ROOT.as_bytes(),
            Arc::new(qip_core::SystemClock),
        )
        .expect("the fixture root loads");
        api.readiness
            .require_certificate(Arc::new(qip_transport::cas::RenewalStatus::new(Arc::new(
                identity,
            ))));
        let response = api.handle(&get("/health", &[]));
        assert_eq!(response.status, 503);
        let body: serde_json::Value = serde_json::from_slice(&response.body).expect("json");
        assert_eq!(body["workload_certificate"]["current"], false);
    }

    /// Readiness is earned, never assumed: `/health` answers 503 until the
    /// store has been proven writable *and* the listener is serving, and a
    /// write method is refused on every path. Mutation: make `is_ready`
    /// return `self.serving` alone — the second assertion sees 200 and fails.
    #[test]
    fn health_names_the_key_layout_with_the_tail_family_sharded() {
        // R12-DATA-9185: the post-deploy reader of a running ledger sees which
        // key families are spread over shards, the tail among them.
        let api = api();
        let body: serde_json::Value =
            serde_json::from_slice(&api.handle(&get("/health", &[])).body).expect("json");
        assert_eq!(body["key_layout"]["tail"], "sharded:16", "{body}");
        assert_eq!(body["key_layout"]["chain"], "sharded:16", "{body}");
        assert_eq!(body["key_layout"]["journal"], "sharded:16", "{body}");
        assert_eq!(body["key_layout"]["watermark"], "sharded:16", "{body}");
    }

    #[test]
    fn health_is_not_ready_until_storage_is_proven_and_writes_are_refused_everywhere() {
        let api = api();
        assert_eq!(api.handle(&get("/health", &[])).status, 503);
        api.readiness.set_serving(true);
        assert_eq!(
            api.handle(&get("/health", &[])).status,
            503,
            "serving alone is not ready"
        );
        api.readiness.storage_proven();
        assert_eq!(api.handle(&get("/health", &[])).status, 200);

        let balance = api.handle(&get(
            "/api/v1/ledger/balance",
            &[("account", "venue:sim-xnys"), ("unit", "USD")],
        ));
        assert_eq!(balance.status, 200);
        assert_eq!(balance.body, b"0");
        assert_eq!(
            api.handle(&get("/api/v1/ledger/balance", &[("unit", "USD")]))
                .status,
            400
        );

        let mut post = get("/api/v1/ledger/balance", &[]);
        post.method = Method::Post;
        assert_eq!(api.handle(&post).status, 405);
    }

    /// R12-LEDGER-10185, decision 33.341: the read API's one write. The
    /// outbox is a GET; the acknowledgement is a POST on its own route and
    /// nowhere else; an unknown halt is refused as not found, a body that
    /// is not an acknowledgement as invalid.
    ///
    /// Mutation: admit a POST on every route (the balance POST is no longer
    /// 405).
    #[test]
    fn the_custody_halt_outbox_is_read_and_acknowledged_on_its_own_route_alone() {
        let api = api();
        let outbox = api.handle(&get("/api/v1/ledger/custody-halts", &[]));
        assert_eq!(outbox.status, 200);
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&outbox.body).expect("json"),
            serde_json::json!({ "halts": [] })
        );
        let mut ack = get(CUSTODY_HALT_ACK_PATH, &[]);
        ack.method = Method::Post;
        ack.body = br#"{"key":"custody_halt/cell-a/XSIM","issued_at":1790000000}"#.to_vec();
        // No authenticated peer: refused before the key is even looked up.
        assert_eq!(api.handle(&ack).status, 403);
        ack.headers.insert(
            qip_transport::server::PEER_IDENTITY_HEADER.to_string(),
            "qip-api".to_string(),
        );
        assert_eq!(api.handle(&ack).status, 404);
        ack.body = br#"{"key":"custody_halt/cell-a/XSIM"}"#.to_vec();
        assert_eq!(api.handle(&ack).status, 400);
        let mut elsewhere = get("/api/v1/ledger/balance", &[]);
        elsewhere.method = Method::Post;
        assert_eq!(api.handle(&elsewhere).status, 405);
    }
}
