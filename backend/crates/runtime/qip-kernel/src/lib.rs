//! `qip-kernel` — the composition root.
//!
//! One place knows how the pieces fit together, which is what keeps the pieces
//! themselves free of assumptions about each other. [`Platform`] owns every
//! stage and [`Platform::run_cycle`] is one pass through SENSE → UNDERSTAND →
//! DISCOVER → REASON → SIMULATE → DECIDE → ACT → LEARN.
//!
//! A cycle never panics and never stops early. A stage that fails records its
//! problem in the [`cycle::CycleReport`] and the cycle continues, because the
//! learning stage is what would eventually notice that a stage keeps failing.
//!
//! [`config::PlatformConfig::default`] cannot trade live: the autonomy ceiling
//! starts at paper trading and nothing after assembly can raise it. A
//! live-capable platform is assembled through a different, visible call.
//!
//! [`central`] is the other half of the same composition root. The loop above
//! is what one process does with the market in front of it;
//! [`central::CentralPlane`] is what the platform does about strategies and
//! capital across every edge cell — research, approval gates, allocation,
//! aggregate exposure and the six governance controls. It is additive: a
//! platform that never touches it runs exactly the cycle it always did.
//!
//! # What this process contains
//!
//! A crate is not a service until a process ships it. Eight further service
//! crates are composed onto [`Platform`] and *called* by it, so a deployed
//! binary contains the capability rather than merely depending on the code:
//! the autonomous data finder and the mesh catalogue it feeds, the chain
//! observer and its confirmation discipline, the prediction record, the
//! durable event journal, the outcome capture and counterfactual twin, the
//! capital demand forecaster, and the cost meter that charges every cycle for
//! having been run. See [`platform`].

pub mod acceptable_builds;
pub mod adaptive_cadence;
pub mod adversary_review;
pub mod agent_journal;
pub mod asset_class_registry;
pub mod attribution;
pub mod blueprint_objectives;
pub mod breadth;
pub mod bus_bridge;
pub mod campaign_results;
pub mod capacity_review;
pub mod causal_review;
pub mod cell_cycle_scores;
pub mod central;
pub mod chain_settlement;
pub mod class_exposure;
pub mod commerce_ledger_journal;
pub mod commerce_research;
pub mod commodity_carry;
pub mod compute_routing;
pub mod event_contract_gate;
/// The regime a [`confidence::ThesisView`] names, re-exported so a caller
/// outside this crate can build one without taking a second dependency for a
/// type the governor's own signature already names.
#[doc(hidden)]
pub use qip_cost_router::context::MarketRegime;
/// Moved to `qip-survival` (ADR 0464); re-exported so `qip_kernel::confidence`
/// paths keep compiling.
pub use qip_survival::confidence;
pub mod challenge_desk;
pub mod config;
pub mod cost_anomaly_job;
pub mod cost_anomaly_tasks;
pub mod counterfactual_alternatives;
pub mod counterfactual_trial;
pub mod cross_margin;
pub mod cycle;
pub mod daily_profit;
pub mod decision_record;
pub mod desk_fabric;
pub mod desk_ledger;
pub mod event_markets;
pub mod evidence_intake;
pub mod evidence_removal;
pub mod executable_scope;
pub mod exit_cost;
pub mod exploration;
pub mod fabric_declaration;
pub mod falsification;
pub mod family_review;
pub mod feature_statistics;
pub mod federation_stage;
pub mod fill_bias_installation;
pub mod financing;
pub mod fusion;
pub mod hedge;
pub mod hedge_review;
pub mod lattice_stage;
pub mod limit_narrowing;
pub mod market_factory_stage;
pub mod memory_log;
pub mod microstructure_model;
pub mod microstructure_training;
pub mod mismatch;
pub mod model_risk_seam;
pub mod model_serving;
pub mod model_tournament;
pub mod model_trust;
pub mod now_stage;
pub mod paper_borrow;
pub mod path_counterfactual;
pub mod platform;
pub mod position_life;
pub mod position_register;
pub mod pre_positioning;
pub mod precedent_declines;
pub mod private_markets_feed;
pub mod quantum_routing;
pub mod queue_discipline;
pub mod quote_loop;
pub mod quote_trace;
pub mod reconciliation_breaks;
pub mod references;
mod refusal_seam;
pub mod regime_allocation;
pub mod regime_transition;
pub mod replay_divergence;
pub mod risk_pca;
pub mod routing_score;
pub mod rule_review;
pub mod saga_outcomes;
pub mod scout_intake;
pub mod scout_record;
pub mod self_watch;
pub mod session_replay;
pub mod shared_cause;
mod shared_cause_feed;
pub mod sizing_review;
pub mod source_alpha_record;
pub mod source_decision_attribution;
pub mod source_discovery;
pub mod source_lifecycle;
/// The survival kernel, moved to `qip-survival` (ADR 0464) and re-exported so
/// `qip_kernel::survival` paths keep compiling, beside the survival limit the
/// kernel installs because it composes the Capital and Risk Brains.
pub mod survival {
    pub use crate::survival_limit::install_survival_limit;
    pub use qip_survival::survival::*;
}
mod survival_limit;
pub mod symbolic_stage;
pub mod tactical_lane;
/// The tail worlds, moved to `qip-survival` (R12-CAPITAL-7204) and
/// re-exported so `qip_kernel::tail` paths keep compiling.
pub use qip_survival::tail;
pub mod theory_revision;
#[cfg(test)]
pub(crate) mod thesis_fixture;
pub mod training_export;
pub mod treasury;
pub mod valuation;
pub mod venue_admission;
pub mod venue_credentials;
pub mod venue_measurement;
pub mod venue_review;
pub mod world_snapshot;
pub mod yield_shelf;

pub use asset_class_registry::{
    AssetClassRecord, AssetClassRegistry, ValuationEngine, covered_interest_forward,
};
pub use bus_bridge::{PlatformBridge, SensedInput};
pub use central::{CellReport, CentralPlane, StrategyDna, StrategyFactory};
pub use config::{EventLogDestination, PlatformConfig};
pub use cycle::{CycleReport, Stage, StageOutcome};
pub use model_serving::{
    DistillationEvaluated, DistilledManifestEntry, ModelManifestIssue, ModelProducer,
    ModelPromotion,
};
pub use platform::{
    COMMODITY_CARRY_ORIGIN, CapitalGrantEntry, ChainAbsorption, CommodityCarryProposed,
    CycleJournalEntry, Platform, RecordedPrediction, SourceAssessment, UniverseAssembled,
};
pub use valuation::CreditRegister;
