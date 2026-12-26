//! The ledger's metrics-only loopback listener (R12-OBS-9162).
//!
//! The read API serves `/metrics` behind mutual TLS, and the key of the
//! certificate it presents lives in memory only (ADR 0112), so the machine's
//! Ops Agent cannot scrape it: the ledger's objectives (`qip_ledger_lag_*`,
//! `qip_ledger_mismatch_age_*`, commit and abort series) were recorded and
//! reached nothing. This listener answers one route, `/metrics`, over
//! plaintext on a loopback address the configuration names, and refuses every
//! other path with 404. `/health` is deliberately not served: it names every
//! stream and partition with its offset and last error, and the reason
//! `start` gives for having no probe port holds for it still. A series name
//! and its outcome label carry no balance.

use qip_observability::metrics::Metrics;
use qip_transport::server::{Handler, Method, Request, Response};
use std::sync::Arc;

/// Serves the registry's Prometheus exposition at `/metrics`, and nothing else.
#[derive(Debug)]
pub struct MetricsOnly {
    metrics: Arc<Metrics>,
}

impl MetricsOnly {
    pub fn new(metrics: Arc<Metrics>) -> Self {
        Self { metrics }
    }
}

impl Handler for MetricsOnly {
    fn handle(&self, request: &Request) -> Response {
        if !matches!(request.method, Method::Get | Method::Head) {
            return Response::json(405, r#"{"error":"the metrics listener is read-only"}"#);
        }
        if request.path != "/metrics" {
            return Response::json(
                404,
                r#"{"error":"this listener serves /metrics and nothing else"}"#,
            );
        }
        Response::new(
            200,
            "text/plain; version=0.0.4",
            self.metrics.snapshot().to_prometheus().into_bytes(),
        )
    }
}
