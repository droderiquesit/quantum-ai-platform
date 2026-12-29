//! `qip-ingest-fabric` — the v13.0 worldwide data ingestion fabric.
//!
//! Pure decision and record logic: the coverage matrix, crawl frontier,
//! lawful-acquisition decision, pass-through manifests, multilingual
//! extraction provenance, incremental recrawl, freshness classes, crawl
//! budgets, source compliance records and ingestion observability.
//!
//! The crate performs no network fetch and no I/O. It models the decisions the
//! fleet makes; the actual fetcher runs behind the isolated scout zone's
//! policy-controlled egress.

pub mod budget;
pub mod compliance;
pub mod coverage;
pub mod freshness;
pub mod frontier;
pub mod legality;
pub mod multilingual;
pub mod observability;
pub mod passthrough;
pub mod recrawl;
pub mod scout_zone;
