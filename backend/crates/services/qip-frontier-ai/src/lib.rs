//! `qip-frontier-ai` — the v13.0 Frontier AI and Agentic Intelligence controls.
//!
//! The controls here keep four promises that the rest of the platform depends
//! on:
//!
//! * a model is called only after it has been admitted per role with a
//!   recorded evaluation, a pinned version, an owner, an expiry and a rollback
//!   path ([`model_registry`]);
//! * routing is provider-neutral, capped, metered and fails over without
//!   changing the caller, and deterministic work cannot reach the gateway at
//!   all ([`gateway`], [`usage`]);
//! * an agent acts only through typed, allow-listed, audited tools; fetched
//!   content is data, never an instruction; generated code runs with a
//!   minimal grant; and external actions pass every gate ([`agentic`]);
//! * model reasoning is grounded in cited evidence, surfaces contradictions,
//!   states uncertainty and never supplies a number a decision depends on
//!   ([`grounding`]), and slow-lane discoveries become signed, independently
//!   evaluated reflex packages with no model call on the order path
//!   ([`distillation`]).
//!
//! Evaluation and training-corpus rights are the remaining two controls
//! ([`evaluation`], [`corpus`]). Nothing here submits an order works with real
//! money or opens a socket: providers are simulated adapters and every cost is
//! recorded in the paper ledger.

pub mod agentic;
pub mod corpus;
pub mod distillation;
pub mod evaluation;
pub mod gateway;
pub mod grounding;
pub mod model_registry;
pub mod usage;

pub use agentic::{
    AgentManifest, AgentRole, AuditRecord, ExternalGates, GeneratedCode, SandboxGrant,
    SandboxPolicy, ToolCall, ToolName, ToolRunner, UntrustedContent, authorise_generated_code,
    validate_generated_output,
};
pub use corpus::{
    CorpusProvenance, DocumentRights, ModelPack, TermsUse, TrainingCorpus, TrainingPurpose,
    TrainingReport,
};
pub use distillation::{
    Attestation, DiscoveryKind, DistilledContent, DistilledPackage, IndependentEvaluation,
    PackageArtifact, ReflexProgram, ReflexRuntime, sign_package,
};
pub use evaluation::{
    ChampionChallengerResult, DriftReport, EvaluationOutcome, EvaluationPolicy, EvaluationRecord,
    FindingStatus, ModelStage, Prediction, RedTeamFinding, RedTeamSchedule, Regime, Verdict,
    apply_evaluation, brier_score, champion_challenger, evaluate, log_loss, tail_accuracy,
};
pub use gateway::{
    Determinism, GatewayCall, GatewayResponse, ModelGateway, ModelOffer, ProviderKind, Workload,
};
pub use grounding::{
    Contradiction, EvidenceGraph, EvidenceRecord, GroundedProposal, GroundingReport, Polarity,
    validate_model_answer, validate_proposal,
};
pub use model_registry::{
    AdmissionState, CalibrationAndHallucination, ModelAdmission, ModelRegistry, ModelRole,
    RedTeamResults, RoleFitEvaluation,
};
pub use usage::{SpendCaps, UsageEntry, UsageLedger};
