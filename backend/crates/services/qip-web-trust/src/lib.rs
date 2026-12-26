//! `qip-web-trust` — scraping-era trust controls for the v13.0 ingestion fabric.
//!
//! Four pure, deterministic controls:
//!
//! * [`corroboration`] — canonical-source precedence and corroboration for
//!   scraped claims: official record over aggregator over commentary,
//!   independence-weighted agreement, duplicate collapse and visible
//!   contradictions (R13-EVID-11019).
//! * [`poisoning`] — poisoning and synthetic-content detection, automatic
//!   quarantine with a recorded reason, reputation decay and a data-only path
//!   for fetched content so it cannot invoke a tool, change policy or spend
//!   budget (R13-SEC-11020).
//! * [`personal_data`] — personal-data classification and minimisation at
//!   extraction, and a second fence at durable storage (R13-DATA-11050).
//! * [`takedown`] — takedown, correction and opt-out propagation to derived
//!   features, beliefs and world-model claims with an audit trail
//!   (R13-GOV-11051).
//!
//! Nothing here performs I/O, opens a socket or reads the environment.

pub mod corroboration;
pub mod personal_data;
pub mod poisoning;
pub mod takedown;

pub use corroboration::{
    Admission, Claim, Contradiction, CorroborationBook, Resolution, SourceTier,
};
pub use personal_data::{
    Classification, DurableStores, ExtractedRecord, LawfulBasisRecord, PiiFinding, PiiKind,
    RetentionClass, classify_payload, extract_for_storage, store_extraction,
};
pub use poisoning::{
    DataOnlyProcessor, IntakeRecord, Observation, PoisonSignal, PoisoningDefence,
    ProcessedDocument, QuarantineRecord, ReputationDecay, SourceBehaviour, ToolBroker,
    TrustedAuthority,
};
pub use takedown::{
    AuditAction, AuditEntry, KnowledgeGraph, KnowledgeNode, NodeKind, NodeStatus, RemovalOutcome,
    RemovalRequest, RequestKind,
};
