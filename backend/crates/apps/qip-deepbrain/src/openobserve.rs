//! This process's side of the OpenObserve drain (ADR 0028, ADR 0156 §5).
//!
//! The exporter itself lives once, in `qip-telemetry-drain`: it needs the
//! bounded HTTP client and the OTLP encoding of a metrics snapshot, a library
//! cannot host a thread that performs network I/O, and an app cannot depend on
//! another app. What stays here is the one thing a service crate may not do and
//! a composition root must: read the process environment. The deep brain hands
//! the drain a lookup over its documented variables and nothing else, so the
//! drain cannot be made to read a variable it does not name.
//!
//! Since R12-OBS-7115 the drain is keyed: `QIP_DEEPBRAIN_REGION` and
//! `QIP_DEEPBRAIN_CELL` — the same pair the operations loop keys its entity
//! graph on — name the region and cell stamped on every exported signal, so
//! the collector joins this process's series to the other binaries' on one
//! deployment key.
//!
//! Nothing is pointed at a collector by this module: `QIP_OPENOBSERVE_URL`
//! stays unset in every deployment until a collector is vendored, attested and
//! listened for (ADR 0156 §5.4).

pub use qip_telemetry_drain::{
    BACKOFF_CEILING, CREDENTIAL_VARIABLE, DEFAULT_INTERVAL, DrainHandle, ExportPass,
    INTERVAL_VARIABLE, ORG_VARIABLE, OpenObserveConfig, SignalOutcome, URL_VARIABLE, VARIABLES,
    export_once, record, spawn,
};

use qip_core::error::Result;

/// The service name stamped on every export and in the deployment key.
pub const SERVICE: &str = "qip-deepbrain";
/// The region of the deployment key, the candidate's own configuration
/// variable (set by the deployment's catalogue and manifest).
pub const REGION_VARIABLE: &str = "QIP_DEEPBRAIN_REGION";
/// The cell of the deployment key.
pub const CELL_VARIABLE: &str = "QIP_DEEPBRAIN_CELL";

/// The keyed drain configuration from `lookup`, or `None` when the collector
/// URL is unset. Set, the URL requires both the region and the cell: a drain
/// that exported unkeyed would chart one process per node and leave the join
/// (R12-OBS-7115) to be done by hand.
///
/// Mutation: call `OpenObserveConfig::read` instead of `read_keyed` — the
/// keyed-export test fails because the body carries no `qip.region`,
/// `qip.cell` or `qip.deployment` resource attribute.
pub fn from_lookup(lookup: &dyn Fn(&str) -> Option<String>) -> Result<Option<OpenObserveConfig>> {
    let file_variable = format!("{CREDENTIAL_VARIABLE}{}", qip_core::secret::FILE_SUFFIX);
    OpenObserveConfig::read_keyed(SERVICE, REGION_VARIABLE, CELL_VARIABLE, &|name| {
        ((VARIABLES.contains(&name) || name == file_variable)
            || name == REGION_VARIABLE
            || name == CELL_VARIABLE)
            .then(|| lookup(name))
            .flatten()
    })
}

/// The drain's configuration from the process environment, or `None` when
/// `{URL_VARIABLE}` is unset and this process exports nothing.
///
/// The lookup answers [`VARIABLES`], the credential's `_FILE` spelling and the
/// two deployment-key variables, and refuses every other name, so a typo in
/// the drain cannot quietly start reading something else from the environment.
pub fn from_env() -> Result<Option<OpenObserveConfig>> {
    from_lookup(&|name| std::env::var(name).ok())
}
