//! `qip-release-assurance` — v13.0 release readiness and operational assurance.
//!
//! Release-candidate evidence bundles, the v13.0 release-gate definition, the
//! owner-switch register, the four v13.0 planes' service-level objectives and
//! alerts, game-day records and backup/restore verification for durable v13.0
//! stores. Paper only: no capability here is enabled by default.

pub mod bundle;
pub mod game_day;
pub mod gate;
pub mod restore;
pub mod slo;
pub mod switches;

pub use bundle::{
    BUNDLE_SCHEMA, EvidenceRow, GateNotRun, MutationEvidence, RegisterStatus, ReleaseCandidate,
    ready_requirements, validate_bundle, validate_ready_to_release,
};
pub use game_day::{
    GameDayRecord, GameDayScenario, GameDayStep, RECORD_SCHEMA, Verdict, missing_scenarios, run,
    run_all, validate_game_day_records,
};
pub use gate::{GateOutcome, GateReport, GateResult, ReleaseGateCheck, validate_gate_report};
pub use restore::{
    Backup, BackupManifest, DurableStore, DurableStoreKind, RestoreRecord, RestoredState,
    StoreDigest,
};
pub use slo::{
    Comparator, Measurement, OBJECTIVES, Objective, Plane, SloEvaluation, SloReport, SloStatus,
    evaluate,
};
pub use switches::{CapabilitySpec, CapabilitySwitch, OwnerDecision, SwitchBoard, V13Capability};
