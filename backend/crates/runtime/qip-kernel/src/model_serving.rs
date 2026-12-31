//! Where a trained model is promoted, served and named to a cell (ADR 0083).
//!
//! Three seams on [`Platform`], and the reason each is here rather than in
//! `qip-deepbrain`, which trains the models, or `qip-api`, which ships the
//! policy:
//!
//! * [`Platform::promote_model`] is the promote stage of blueprint §21.2.
//!   It asks the platform's provider to serve the artifact first, so a
//!   model nobody in this process can evaluate is never promoted; promotes
//!   a scratch copy of the registry, so a registry that would refuse is
//!   never journalled as having accepted; journals a [`ModelPromotion`]
//!   before the live registry adopts it, so the log never lacks a
//!   promotion the platform is acting on; and hands back the digest-named
//!   artifact for the composition root to write, because a kernel performs
//!   no I/O it cannot replay.
//! * [`Platform::model_manifest`] is the deploy stage's producer: the
//!   `trained_models` slot names every promoted distillate by the digest a
//!   cell checks on install, `DistilledModel::digest()`, keyed by the name
//!   the compiled plan carries it under. **Not** the artifact's SHA-256 —
//!   `Cell::check_models_promoted` compares the inline model's own digest,
//!   and a manifest filled from `ModelCard::artifact_digest` would name
//!   every promoted model at a digest no cell recognises. Both digests are
//!   on the record so a reader can match either.
//! * [`Platform::serve_model`] is the port §39.1's advisory row and the
//!   deep brain's incumbent comparison score through. The provider is the
//!   one the composition root handed in; `Platform::new` holds
//!   [`qip_ai::serving::NoProvider`] and serves nothing, which is what every
//!   root did before this module.
//!
//! Two records ride on those seams rather than beside them.
//!
//! * **Who moved the alias, and on what evidence** (MODEL-057). A promotion
//!   or a rollback is refused until the composition root has named the
//!   process's model desk through [`Platform::name_model_desk`]; the name and
//!   the evidence — the promoted card's own latest evaluation, read off the
//!   registry and never taken from the caller — are written on the
//!   [`ModelPromotion`] record and on the registry card in the same act as
//!   the move. A promoted card used to say when it was deployed and nothing
//!   about who decided.
//! * **Which version of the promoted set** (MODEL-037). Every record that
//!   changes the set makes a [`ModelPack`] naming the pack it supersedes and
//!   what it adds, keeps and removes. Derived from the promotion records and
//!   not journalled a second time; [`pack_membership`] walks the predecessor
//!   pointers and rebuilds any pack's members from the deltas alone.
//!
//! What is deliberately absent. No route promotes a model: the API holds no
//! registry and the promotion rule lives with the desk that fitted the
//! candidate and can rescore the incumbent on the same held-out rows. No
//! stage of the cycle reads a served score yet — the models this platform
//! trains predict a next-bar return per instrument, and §39.1 row 10 names
//! cost, dispersion and regime estimates; wiring a return prediction into
//! the regime filter would invent an observation, so the consumer waits on
//! a model of the kind the row names. And nothing here signs: a digest under
//! the mesh envelope's HMAC proves the bytes and the sender, not who trained
//! the model (ADR 0043).

use crate::platform::Platform;
use qip_ai::registry::{
    JournaledAdmission, ModelCard, ModelRegistry, ModelStage, PublishedArtifact,
};
use qip_ai::serving::{ModelArtifact, ModelFormat, ModelProvider, ServedModel};
use qip_contracts::policy::{InlineModel, ModelManifest, Slot};
use qip_core::Timestamp;
use qip_core::error::{Error, Result};
use qip_events::log::EventLog;
use qip_events::{EventBody, Topic};
use qip_observability::metrics::{labels, names};
use qip_quantum::foundry::{FamilyKind, FamilyStatus, Foundry};
use qip_strategy::model::DistilledModel;
use qip_streaming::envelope::StreamEnvelope;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// The producer on every promotion record, so a replay picks them out of
/// the `model.evaluated` topic they share with the deep brain's evaluation
/// records the way the venue review's records are picked out by origin.
pub const MODEL_PROMOTION_ORIGIN: &str = "kernel/model-promotion";

/// The lineage producer of every [`ModelRegistered`] record, which shares the
/// promotion records' topic and is told apart from them by this.
pub const MODEL_REGISTRATION_ORIGIN: &str = "kernel/model-registration";

/// A registered model card as it stood when the registry handed it to the
/// log (R12-MODEL-9003): its version, every evaluation, its lineage, its
/// stage and alias history and its limitations, whether or not it was ever
/// promoted.
///
/// The registry is in memory in the deep brain, and the promotion records
/// only carry promoted versions, so a card registered and evaluated and then
/// not promoted was lost at every restart — and with it the evidence that a
/// fit failed, which is the record that keeps a search from retrying until
/// something passes unseen. A record is written when a card is new or has
/// changed since the last one; the newest record per reference is the card.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ModelRegistered {
    pub card: qip_ai::registry::ModelCard,
}

impl EventBody for ModelRegistered {
    /// The Learn group, which the log never evicts, like the promotions.
    const TOPIC: Topic = Topic::ModelEvaluated;
    const SCHEMA_VERSION: u32 = 1;
}

/// The lineage producer of every [`DistillationEvaluated`] record, sharing
/// the `model.evaluated` topic with model cards and promotions.
pub const MODEL_DISTILLATION_ORIGIN: &str = "kernel/model-distillation";

/// One learning round's evaluation of its distilled student against the
/// measured teacher-error bar (R12-MODEL-4005, owner decision of
/// 2026-11-29).
///
/// The deep brain's default cycle judges the student with
/// `maximum_mean_gap` set to the teacher's mean absolute error on the same
/// holdout, measured each round, and journals the gap here so the evaluation
/// outlives the process and can be re-read from the log alone. The student
/// digest names the exact [`qip_strategy::model::DistilledModel`] the gap
/// belongs to.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DistillationEvaluated {
    pub at: Timestamp,
    /// The teacher's reference this student was distilled from.
    pub reference: String,
    /// The distilled student's content digest.
    pub student: String,
    pub form: String,
    pub probe_dataset: String,
    pub probe_samples: usize,
    /// The teacher's mean absolute error on the same holdout: the bar the
    /// student's mean absolute gap was measured against.
    pub teacher_mean_absolute_error: f64,
    pub maximum_mean_gap: f64,
    pub mean_absolute_gap: f64,
    pub maximum_absolute_gap: f64,
    pub agreement_r2: f64,
    pub rank_correlation: f64,
    pub decision_agreement: f64,
    pub approved: bool,
    pub shortfalls: Vec<String>,
    /// Why the student was not approved, when it was not; includes a teacher
    /// with no measured fit as well as every fidelity shortfall.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refusal: Option<String>,
}

impl EventBody for DistillationEvaluated {
    const TOPIC: Topic = Topic::ModelEvaluated;
    const SCHEMA_VERSION: u32 = 1;
}

/// The origin a refused model registration is journaled under.
pub const MODEL_REGISTRATION_REFUSED_ORIGIN: &str = "kernel/model-registration-refused";

/// A model card the registry refused because it holds
/// `qip_ai::registry::MAX_CARDS` cards (R12-MODEL-9003).
///
/// The cap refuses rather than evicts, and a refusal nobody can see is an
/// eviction with better manners: learning stops for a subject and nothing
/// says why. So each refusal is counted
/// (`MODEL_PACKAGES{outcome="card_refused_at_cap"}`) and journaled here,
/// naming what was refused: the card's reference when the card exists, or
/// the subject whose next fit the deep brain declined to start.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ModelRegistrationRefused {
    pub refused: String,
    pub reason: String,
    pub at: Timestamp,
}

impl EventBody for ModelRegistrationRefused {
    const TOPIC: Topic = Topic::ModelEvaluated;
    const SCHEMA_VERSION: u32 = 1;
}

/// Whether two cards differ only in a drift reading that stays on the same
/// side of the card's threshold. A reading that crosses it changes whether
/// the model may inform a decision, so it is a record; one that does not is
/// monitoring the next round re-measures.
fn same_but_drift(a: &qip_ai::registry::ModelCard, b: &qip_ai::registry::ModelCard) -> bool {
    let drifted = |card: &qip_ai::registry::ModelCard| card.drift_score > card.drift_threshold;
    if drifted(a) != drifted(b) {
        return false;
    }
    let mut b = b.clone();
    b.drift_score = a.drift_score;
    *a == b
}

/// Every card the log's registration records hold, the newest per
/// reference, for a restarted process to rebuild from.
pub(crate) fn resume_model_registrations(
    log: &EventLog,
) -> Result<BTreeMap<String, qip_ai::registry::ModelCard>> {
    let mut cards = BTreeMap::new();
    for event in log.events() {
        if event.topic != ModelRegistered::TOPIC
            || event.lineage.producer != MODEL_REGISTRATION_ORIGIN
        {
            continue;
        }
        let card = StreamEnvelope::from_frame(event)
            .and_then(|envelope| envelope.decode::<ModelRegistered>())?
            .body
            .card;
        cards.insert(card.reference(), card);
    }
    Ok(cards)
}

/// The `outcome` label values of `qip_model_serves_total`: the provider served
/// the artifact, or refused it. Constants, so the label stays a fixed pair
/// however many sites record it.
pub const SERVE_SERVED: &str = "served";
pub const SERVE_REFUSED: &str = "refused";

/// Who produced a promotion candidate (blueprint section 10, MODEL-067).
///
/// Deploy candidates come from the training pipeline and nowhere else. The
/// quantum gateway's output is a control signal (a selection or search
/// result) that may inform a classical candidate, and that candidate arrives
/// here as [`Self::QuantumInformed`] carrying the reference of the classical
/// baseline it was compared against, and the workload family its quantum
/// input answered (R12-QUANT-4018). A quantum result presented as the
/// candidate itself is [`Self::QuantumGateway`], and is refused.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelProducer {
    TrainingPipeline,
    /// A model the platform fitted and proposed for itself: the deep
    /// brain's learning desk. Promoted only out of a shadow period of at
    /// least [`MIN_SHADOW_ROUNDS`] won rounds (R12-EXPAND-6070), because a
    /// self-proposed change must run beside production, acted on by
    /// nothing, before it may replace what production runs.
    SelfFitted,
    QuantumGateway,
    QuantumInformed {
        baseline: String,
        /// The `qip_quantum::foundry::FamilyKind` (by its variant name) the
        /// quantum input was produced for. Absent from records written
        /// before the field existed; a candidate naming none is refused,
        /// because a quantum benefit is claimed only on a workload family
        /// the foundry has built.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        workload: Option<String>,
    },
}

impl ModelProducer {
    fn default_pipeline() -> Self {
        Self::TrainingPipeline
    }

    fn is_training_pipeline(&self) -> bool {
        matches!(self, Self::TrainingPipeline)
    }
}

/// The distillate a promotion names to the cells: the name the compiled
/// plan carries the model under and the digest `Cell::check_models_promoted`
/// compares against.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DistilledManifestEntry {
    pub name: String,
    /// `DistilledModel::digest()` — over the name and the coefficients'
    /// bits, which is what the cell computes from the inline model.
    pub digest: String,
}

/// One promotion, as the log holds it and as a restarted process rebuilds
/// its promoted set from.
///
/// Journalled *before* the registry adopts the promotion, and written on
/// the outcome only: a refused promotion is not a record here, because the
/// registry's refusal is the fact and the desk's round line carries it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelPromotion {
    /// `ModelCard::reference()` — name and version.
    pub reference: String,
    /// The card's name, under which the incumbent it displaced stood.
    pub name: String,
    pub format: ModelFormat,
    /// `ModelArtifact::digest` — SHA-256 over the canonical payload, the
    /// name of the file the composition root writes.
    pub artifact_digest: String,
    /// How many inputs the served model reads, as the provider served it.
    pub arity: usize,
    /// The distillate the cells may run inline, where the fidelity policy
    /// admitted one. `None` promotes the teacher for advisory use only and
    /// names nothing to a cell.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub distilled: Option<DistilledManifestEntry>,
    /// References retired by this promotion — the incumbents it beat on the
    /// held-out rows. Removed from the promoted set on apply and on replay,
    /// so a cell holding a plan with a displaced distillate inline refuses
    /// it on the next manifest.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub displaced: Vec<String>,
    /// Who produced the candidate. Absent from records written before the
    /// field existed, all of which came from the training pipeline.
    #[serde(
        default = "ModelProducer::default_pipeline",
        skip_serializing_if = "ModelProducer::is_training_pipeline"
    )]
    pub producer: ModelProducer,
    /// The model desk that moved the production alias: the name the
    /// composition root gave through [`Platform::name_model_desk`]
    /// (MODEL-057). Absent only from records written before the field
    /// existed; no record is written without one since.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moved_by: Option<String>,
    /// What the move rested on, as the kernel read it off the registry at
    /// that instant — the promoted card's own latest evaluation, and for a
    /// rollback the degraded model's drift reading beside it. Derived, never
    /// taken from the caller, so a desk cannot assert evidence it lacks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<String>,
    /// Where the promoted card's training-data licence lets it run
    /// (`ModelCard::permitted_locations`), read off the registry at the
    /// promotion and never taken from the caller; `None` when the card
    /// carries no data entitlement and so may run anywhere. A distillate of a
    /// restricted card is named only in a manifest issued for a permitted
    /// location (R12-TICK-2091). Absent from records written before the field
    /// existed, which replay as unrestricted because the log does not say
    /// otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permitted_locations: Option<BTreeSet<String>>,
    /// Every stage the promotion passed, in order, as the kernel read each
    /// off the registry and the verifier at that instant (R12-EXPAND-6070).
    /// Absent from records written before the field existed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stages: Vec<String>,
    /// The version the promoted card names as its rollback parent, as the
    /// registry chose it at the promotion: the most recently deployed of the
    /// displaced (`ModelRegistry::record_rollback_parent`). On the record so
    /// that a desk restoring after a crash between the record and the moved
    /// cards takes the same parent the live process did; the replay used to
    /// take the first displaced reference, and with two production cards
    /// displaced the two differed (R12-MODEL-9003). Absent from records
    /// written before the field existed, and from a promotion that displaced
    /// nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rollback_parent: Option<String>,
    /// The central plane's signature over [`Self::signed_payload`]: the
    /// reference, the artifact digest and the stages. A stage list edited
    /// after the fact does not verify (`Platform::promotion_verifies`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature: Option<String>,
    pub at: Timestamp,
}

impl ModelPromotion {
    /// What [`Self::signature`] covers.
    pub fn signed_payload(&self) -> String {
        format!(
            "model-promotion|{}|{}|{}",
            self.reference,
            self.artifact_digest,
            self.stages.join("\u{1f}")
        )
    }

    /// Whether this record carries a stage line for every one of
    /// [`qip_ai::registry::PROMOTION_TESTS`] (R12-MODEL-4021): the mark that
    /// the promotion it records spent a clearance minted on all of them,
    /// [`qip_ai::registry::ADVERSARIAL_TEST`] included.
    ///
    /// `promote_model_from` writes one `"{name}: {evidence} on {window}"`
    /// line per test, read off the clearance's results, into the signed
    /// stages; a rollback copies the stages of the promotion it restores. A
    /// record written by a build before the adversarial test was a promotion
    /// test has no `adversarial:` line, and readmitting its card after a
    /// restart would return a model nobody attacked to production. Matched
    /// on the delimited name before the first `": "`, never as a substring,
    /// because `distilled_adversarial` contains `adversarial`.
    ///
    /// A record that names a distilled student must also carry a
    /// [`qip_ai::registry::DISTILLED_ADVERSARIAL_TEST`] line: the student is
    /// the model the cells run inline, and until the round-81 review no
    /// record could show it had been attacked — `promote_model_from` wrote
    /// lines for the teacher's tests alone, so a student checked only for
    /// fidelity and one the suite attacked read the same on the log.
    pub fn records_every_promotion_test(&self) -> bool {
        let recorded = |name: &str| {
            self.stages
                .iter()
                .any(|stage| stage.split_once(": ").is_some_and(|(head, _)| head == name))
        };
        qip_ai::registry::PROMOTION_TESTS
            .iter()
            .all(|name| recorded(name))
            && (self.distilled.is_none() || recorded(qip_ai::registry::DISTILLED_ADVERSARIAL_TEST))
    }
}

/// The signed stage line a promotion naming a distilled student carries for
/// the student's own attack, read off the promotion tests the promoted card
/// holds, or the refusal (R12-MODEL-4021, round-81 review).
///
/// Apart from [`Platform::promote_model_from`] so that its refusal can be
/// tested at all, which the second round-81 review found it never had been.
/// Through the promotion no clearance the registry mints reaches it:
/// `PromotionClearance::minted_by_measured_promotion_tests` refuses to name a
/// student without a passing `distilled_adversarial` result,
/// `promote_model_from` refuses a student its clearance does not name, and
/// `ModelRegistry::promote_artifact` writes the clearance's own results onto
/// the card read here. It is the promotion's own refusal to sign a line
/// saying a student was attacked when the results in front of it do not say
/// so, and it stays for the day one of those three changes.
pub(crate) fn student_attack_stage(
    reference: &str,
    tests: &qip_ai::registry::PromotionTests,
) -> Result<String> {
    let name = qip_ai::registry::DISTILLED_ADVERSARIAL_TEST;
    let test = tests
        .results
        .get(name)
        .filter(|test| test.passed)
        .ok_or_else(|| {
            Error::denied(format!(
                "{reference} is not promoted naming a distilled student: its card holds no \
                 passing {name} test to record; run the promotion tests with the student \
                 before naming it"
            ))
        })?;
    Ok(format!("{name}: {} on {}", test.evidence, tests.window))
}

/// Shadow rounds a self-fitted model must win before it may be promoted: the
/// registry's own figure, which `ModelRegistry::promote` enforces for every
/// self-fitted card whoever calls it.
pub use qip_ai::registry::MIN_SHADOW_ROUNDS;

/// The shadow stage a self-fitted candidate must have completed, as one
/// stage line, or the refusal (R12-EXPAND-6070).
fn require_completed_shadow(registry: &ModelRegistry, reference: &str) -> Result<String> {
    let card = registry
        .get(reference)
        .ok_or_else(|| Error::not_found(format!("no model registered as {reference}")))?;
    match (&card.stage, &card.shadow) {
        (qip_ai::registry::ModelStage::Shadow, Some(shadow))
            if shadow.rounds_won >= MIN_SHADOW_ROUNDS =>
        {
            Ok(format!(
                "shadow since {}: {} round(s) won against production on data after the fit ({})",
                shadow.since.as_secs(),
                shadow.rounds_won,
                shadow.evidence.join("; ")
            ))
        }
        (qip_ai::registry::ModelStage::Shadow, Some(shadow)) => Err(Error::denied(format!(
            "{reference} is not promoted: a self-fitted model completes its shadow stage first, \
             and it has won {} of the {MIN_SHADOW_ROUNDS} shadow round(s) required",
            shadow.rounds_won
        ))),
        (stage, _) => Err(Error::denied(format!(
            "{reference} is not promoted: a self-fitted model that skipped its shadow stage is \
             refused production (it is in {stage:?}); run it beside production through \
             ModelRegistry::enter_shadow first"
        ))),
    }
}

/// The trial a training-pipeline or quantum-informed candidate must have
/// completed, as one stage line, or the refusal (ADR 0436, R12-MODEL-4022).
///
/// Its stage line is pushed onto the promotion record's signed stages, so the
/// trial a promotion rested on is in the log under the central plane's
/// signature, not only on a card a later edit could change.
fn require_completed_trial(
    registry: &ModelRegistry,
    reference: &str,
    now: Timestamp,
) -> Result<String> {
    let card = registry
        .get(reference)
        .ok_or_else(|| Error::not_found(format!("no model registered as {reference}")))?;
    match &card.trial {
        // A round dated after the promotion is not evidence the promotion
        // could have rested on: refused rather than read as a trial that
        // already happened.
        Some(trial) if trial.last_round > now => Err(Error::denied(format!(
            "{reference} is not promoted: its last trial round is dated {}, after this \
             promotion at {}; a trial is evidence only once it has run",
            trial.last_round.as_secs(),
            now.as_secs()
        ))),
        Some(trial) if trial.completed() => Ok(format!(
            "trial since {}: {} round(s) in {} ({})",
            trial.since.as_secs(),
            trial.rounds,
            trial
                .venues
                .iter()
                .map(|venue| venue.as_str())
                .collect::<Vec<_>>()
                .join(" and "),
            trial.evidence.join("; ")
        )),
        Some(trial) => Err(Error::denied(format!(
            "{reference} is not promoted: a candidate completes its simulation or paper trial \
             first, and it has run {} of the {MIN_TRIAL_ROUNDS} trial round(s) required",
            trial.rounds
        ))),
        None => Err(Error::denied(format!(
            "{reference} is not promoted: it has no recorded simulation or paper trial; run it \
             in simulation or against the paper broker and record each round through \
             ModelRegistry::record_trial_round first"
        ))),
    }
}

/// Trial rounds a candidate must complete before promotion: the registry's
/// figure (ADR 0436).
pub use qip_ai::registry::MIN_TRIAL_ROUNDS;

impl EventBody for ModelPromotion {
    /// The Learn group, which the log never evicts, so a restarted process
    /// rebuilds its promoted set from every promotion it ever made. Told
    /// apart from the deep brain's evaluation records by
    /// [`MODEL_PROMOTION_ORIGIN`].
    const TOPIC: Topic = Topic::ModelEvaluated;
    const SCHEMA_VERSION: u32 = 1;
}

/// What the `trained_models` slot carries this cycle, or why it ships
/// unproduced — the same shape as the causal and episodic issues, so
/// `pending_policy` reads all three alike.
#[derive(Clone, Debug, PartialEq)]
pub struct ModelManifestIssue {
    manifest: ModelManifest,
    /// The newest promotion the manifest names, which is the instant a cell
    /// reads the slot's age from: a manifest is as fresh as its last change,
    /// not as the cycle that shipped it.
    produced_at: Timestamp,
    /// Promotions that named no distillate — teachers promoted for advisory
    /// use — counted so the line says how many promoted models a cell is
    /// *not* being told about, and why.
    advisory_only: usize,
    /// The Model Pack this manifest was produced from (MODEL-037), so the
    /// shipping line names which version of the promoted set a cell was
    /// told about and which one it superseded.
    pack: Option<ModelPack>,
    /// Promoted distillates left out because no verified release pack names
    /// their artifact at the inline model the cells compute (ADR 0110),
    /// counted so the line says how many and why.
    /// Always zero while no release packs are admitted.
    unreleased: usize,
    /// Promoted distillates left out because their card's data licence does
    /// not permit the location the manifest was issued for (R12-TICK-2091).
    unlicensed: usize,
    /// Promoted distillates left out because the release's rollout record
    /// does not target the cell, or not now (ADR 0149 decision 4).
    untargeted: usize,
}

impl ModelManifestIssue {
    pub fn manifest(&self) -> &ModelManifest {
        &self.manifest
    }

    pub fn slot(&self) -> Slot<ModelManifest> {
        Slot::produced(self.manifest.clone(), self.produced_at)
    }

    /// The Model Pack the manifest was produced from.
    pub fn pack(&self) -> Option<&ModelPack> {
        self.pack.as_ref()
    }

    /// Promoted distillates withheld for want of a verified release pack.
    pub const fn unreleased(&self) -> usize {
        self.unreleased
    }

    /// Promoted distillates withheld because their licence does not permit
    /// the manifest's location.
    pub const fn unlicensed(&self) -> usize {
        self.unlicensed
    }

    pub fn describe(&self) -> String {
        let line = format!(
            "trained models: shipped {} distillate(s) by digest, newest promoted {}; {} \
             promoted model(s) named to no cell because the fidelity policy admitted no \
             distillate of them; {}",
            self.manifest.models.len(),
            self.produced_at.to_rfc3339(),
            self.advisory_only,
            self.pack.as_ref().map_or_else(
                || "no model pack on record".to_string(),
                ModelPack::describe
            )
        );
        let line = if self.unreleased == 0 {
            line
        } else {
            format!(
                "{line}; {} promoted distillate(s) withheld because no verified release pack \
                 names their artifact (ADR 0110)",
                self.unreleased
            )
        };
        let line = if self.unlicensed == 0 {
            line
        } else {
            format!(
                "{line}; {} promoted distillate(s) withheld because their training-data licence \
                 does not permit this location",
                self.unlicensed
            )
        };
        if self.untargeted == 0 {
            line
        } else {
            format!(
                "{line}; {} promoted distillate(s) withheld because the release's rollout record \
                 does not target this cell now",
                self.untargeted
            )
        }
    }

    /// Distillates withheld because their announcement does not target the
    /// cell the manifest was issued for.
    pub fn untargeted(&self) -> usize {
        self.untargeted
    }
}

/// One version of the promoted set — a Model Pack — and its lineage
/// (blueprint section 10, MODEL-037).
///
/// A projection of the log's [`ModelPromotion`] records and nothing else:
/// every record that changes the promoted set yields one pack, naming the
/// pack it supersedes and the delta that record made. Not journalled as a
/// record of its own, because the promotion records already hold the fact
/// and a second journal of it could disagree with the first.
///
/// Membership is deliberately not a field. A pack that carried both its
/// members and its delta would hold two claims about one fact; instead the
/// id is a digest over the predecessor's id and the full membership, so
/// [`pack_membership`] can rebuild the members from the deltas alone and
/// prove the rebuild against the id.
///
/// This is the pack's *version and lineage* and nothing more. What a pack
/// must carry to be applied — signed artifacts, features, calibration,
/// allowed universes, a resource budget, an expiry (CONTRACT-011) — is a
/// different contract, unbuilt here, and this type does not stand in for it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelPack {
    /// SHA-256 over the predecessor's id and every member as
    /// `reference=artifact digest`, in reference order.
    pub id: String,
    /// The pack this one supersedes; `None` for the first pack only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub predecessor: Option<String>,
    /// Model versions this pack adds, by reference, at the artifact digest
    /// each was promoted under.
    pub added: BTreeMap<String, String>,
    /// Model versions carried over from the predecessor unchanged.
    pub kept: BTreeSet<String>,
    /// Model versions the predecessor held and this pack does not.
    pub removed: BTreeSet<String>,
    /// The instant of the promotion record that made this pack.
    pub at: Timestamp,
}

impl ModelPack {
    /// The id a pack with this predecessor and this membership carries.
    fn id_of(predecessor: Option<&str>, members: &BTreeMap<String, String>) -> String {
        let mut canonical = format!("model-pack\n{}\n", predecessor.unwrap_or("-"));
        for (reference, digest) in members {
            canonical.push_str(&format!("{reference}={digest}\n"));
        }
        qip_core::sha256_hex(canonical.as_bytes())
    }

    /// The pack `record` makes of `members`, which this also updates — or
    /// `None`, leaving `members` as they were, for a record that changes
    /// nothing (the same version re-promoted at the same bytes), because a
    /// version of the set that differs from its predecessor in nothing is
    /// not a version.
    fn succeed(
        predecessor: Option<&ModelPack>,
        members: &mut BTreeMap<String, String>,
        record: &ModelPromotion,
    ) -> Option<Self> {
        let mut removed = BTreeSet::new();
        for displaced in &record.displaced {
            if displaced != &record.reference && members.remove(displaced).is_some() {
                removed.insert(displaced.clone());
            }
        }
        let mut added = BTreeMap::new();
        if members.get(&record.reference) != Some(&record.artifact_digest) {
            members.insert(record.reference.clone(), record.artifact_digest.clone());
            added.insert(record.reference.clone(), record.artifact_digest.clone());
        }
        if added.is_empty() && removed.is_empty() {
            return None;
        }
        let kept = members
            .keys()
            .filter(|reference| !added.contains_key(*reference))
            .cloned()
            .collect();
        let predecessor = predecessor.map(|pack| pack.id.clone());
        Some(Self {
            id: Self::id_of(predecessor.as_deref(), members),
            predecessor,
            added,
            kept,
            removed,
            at: record.at,
        })
    }

    /// One clause naming the pack, what it superseded and the delta.
    pub fn describe(&self) -> String {
        format!(
            "model pack {} supersedes {} (+{} added, {} kept, -{} removed)",
            short(&self.id),
            self.predecessor.as_deref().map_or("nothing", short),
            self.added.len(),
            self.kept.len(),
            self.removed.len()
        )
    }
}

/// The first twelve characters of a digest, for a line a person reads.
/// A quantum-informed candidate is evaluated only on a workload family the
/// platform's foundry has built (blueprint §10, QUANT-004): a family recorded
/// as not built has no encoding, baseline or benchmark, so no quantum
/// advantage on it could have been measured. Refuses a missing family, a name
/// that is no family, and a family the foundry holds only as not built.
fn require_eligible_workload(reference: &str, workload: Option<&str>) -> Result<()> {
    let Some(name) = workload else {
        return Err(Error::denied(format!(
            "{reference} is not promoted: a quantum-informed candidate must name the workload              family its quantum input answered, and this one names none"
        )));
    };
    let Some(kind) = FamilyKind::ALL
        .into_iter()
        .find(|kind| format!("{kind:?}") == name)
    else {
        return Err(Error::denied(format!(
            "{reference} is not promoted: `{name}` is not a workload family the blueprint names"
        )));
    };
    match Foundry::platform()?.status(kind) {
        Some(FamilyStatus::Registered(_)) => Ok(()),
        Some(FamilyStatus::NotBuilt { reason }) => Err(Error::denied(format!(
            "{reference} is not promoted: the {name} family is not built ({reason}); a quantum              benefit is evaluated only on a family with an encoding, baseline and benchmark"
        ))),
        None => Err(Error::denied(format!(
            "{reference} is not promoted: the foundry does not account for the {name} family"
        ))),
    }
}

fn short(digest: &str) -> &str {
    digest.get(..12).unwrap_or(digest)
}

/// Every pack the promotion records make, oldest first.
fn packs_of(records: &[ModelPromotion]) -> Vec<ModelPack> {
    let mut members = BTreeMap::new();
    let mut packs: Vec<ModelPack> = Vec::new();
    for record in records {
        if let Some(pack) = ModelPack::succeed(packs.last(), &mut members, record) {
            packs.push(pack);
        }
    }
    packs
}

/// Walk `lineage` from the pack named `id` back to the first through the
/// predecessor pointers, then rebuild that pack's membership — reference to
/// artifact digest — from the deltas alone.
///
/// Refuses rather than returning a membership nobody can vouch for: an id
/// the lineage does not hold, a predecessor pointer that leads nowhere, a
/// delta that removes or keeps a version its predecessor never held, and a
/// rebuilt membership whose digest is not the pack's id. Each is a lineage
/// edited after the fact or assembled from two logs, and a membership read
/// off it would name models nobody promoted.
pub fn pack_membership(lineage: &[ModelPack], id: &str) -> Result<BTreeMap<String, String>> {
    let by_id: BTreeMap<&str, &ModelPack> = lineage
        .iter()
        .map(|pack| (pack.id.as_str(), pack))
        .collect();
    let mut chain = Vec::new();
    let mut cursor = Some(id);
    while let Some(wanted) = cursor {
        let pack = by_id.get(wanted).ok_or_else(|| {
            Error::not_found(format!(
                "the lineage holds no model pack {wanted}; walk a lineage read from the log \
                 the pack was promoted in"
            ))
        })?;
        if chain.len() >= lineage.len() {
            return Err(Error::invalid(format!(
                "the lineage of model pack {id} loops through {wanted}; a pack cannot \
                 supersede itself — rebuild the lineage from the log"
            )));
        }
        chain.push(*pack);
        cursor = pack.predecessor.as_deref();
    }
    let mut members: BTreeMap<String, String> = BTreeMap::new();
    for pack in chain.iter().rev() {
        for reference in &pack.removed {
            if members.remove(reference).is_none() {
                return Err(Error::invalid(format!(
                    "model pack {} removes {reference}, which its predecessor did not hold; \
                     rebuild the lineage from the log",
                    pack.id
                )));
            }
        }
        let carried: BTreeSet<String> = members
            .keys()
            .filter(|reference| !pack.added.contains_key(*reference))
            .cloned()
            .collect();
        if carried != pack.kept {
            return Err(Error::invalid(format!(
                "model pack {} says it keeps {:?} and its predecessor leaves it {:?}; \
                 rebuild the lineage from the log",
                pack.id, pack.kept, carried
            )));
        }
        members.extend(pack.added.clone());
        if ModelPack::id_of(pack.predecessor.as_deref(), &members) != pack.id {
            return Err(Error::invalid(format!(
                "model pack {} does not digest to its own id once its lineage is walked; \
                 a delta or a predecessor pointer was changed after the pack was made — \
                 rebuild the lineage from the log",
                pack.id
            )));
        }
    }
    Ok(members)
}

/// The evidence a card's alias moves on: its latest evaluation, in words.
///
/// Read off the registry rather than supplied by the desk, for the reason
/// `register_fit` takes no `passed` argument: evidence a caller may state is
/// evidence a caller may misstate.
fn evaluation_evidence(registry: &ModelRegistry, reference: &str) -> Result<String> {
    let card = registry
        .get(reference)
        .ok_or_else(|| Error::not_found(format!("no model registered as {reference}")))?;
    let evaluation = card.latest_evaluation().ok_or_else(|| {
        Error::denied(format!(
            "{reference} holds no evaluation, so there is no evidence its alias could move \
             on; evaluate it first"
        ))
    })?;
    let metrics: Vec<String> = evaluation
        .metrics
        .iter()
        .map(|(name, value)| format!("{name}={value:.6}"))
        .collect();
    Ok(format!(
        "{reference} evaluated on {} at {}: {} ({})",
        evaluation.dataset,
        evaluation.evaluated_at.to_rfc3339(),
        if evaluation.passed {
            "passed"
        } else {
            "did not pass"
        },
        metrics.join(", ")
    ))
}

/// The promoted set a restarted process rebuilds from the log, and the
/// records it refused to put back (R12-MODEL-4021).
#[derive(Debug, Default)]
pub(crate) struct ResumedPromotions {
    /// What the `trained_models` slot is produced from after the restart.
    pub(crate) promoted: BTreeMap<String, ModelPromotion>,
    /// By reference, why a record for it was not put back. A reference a
    /// later, complete record restored again is not listed.
    pub(crate) quarantined: BTreeMap<String, String>,
}

/// Rebuild the promoted set from the log alone, in log order, applying
/// each record exactly as [`Platform::promote_model`] applied it.
///
/// A restored promotion passes the same workload check a live one does
/// (R12-QUANT-4018): a quantum-informed record naming a family the foundry
/// does not hold as built stops the restart, rather than putting back a
/// model the live seam would refuse. No legitimate record of that kind can
/// exist today (ADR 0150 decision 5), so the refusal names the record.
///
/// And the same test-record check [`Platform::readmit_promoted_card`] makes
/// (R12-MODEL-4021, round-81 review). Until it, the card door refused a
/// record from a build before the adversarial test was a promotion test
/// while this function put the same record back in the promoted set, and
/// [`Platform::model_manifest_targeted`] named its distilled student to the
/// cells from there: an unattacked model back on the manifest after a
/// restart, with its card refused. Such a record is quarantined rather than
/// stopping the restart, because a log that legitimately holds one from an
/// older build would otherwise never start again: its displacements still
/// apply (the models it retired stay retired), it is not inserted, and it
/// is listed in [`ResumedPromotions::quarantined`], which assembly reports
/// as a capture problem — never dropped silently.
///
/// [`Platform::rollback_model`] restores a record from the same log and makes
/// the same check on it, so a rollback never writes a record this function
/// would quarantine. It once relied on the card door instead — on a restarted
/// desk refilling its registry through [`Platform::readmit_promoted_card`],
/// which refuses a quarantined record's card — and a registry filled some
/// other way was held by nothing (second round-81 review).
pub(crate) fn resume_model_promotions(log: &EventLog) -> Result<ResumedPromotions> {
    let mut resumed = ResumedPromotions::default();
    for record in promotions_in(log)? {
        require_restorable(&record)?;
        if record.records_every_promotion_test() {
            resumed.quarantined.remove(&record.reference);
            apply_promotion(&mut resumed.promoted, record);
        } else {
            for displaced in &record.displaced {
                resumed.promoted.remove(displaced);
            }
            resumed.quarantined.insert(
                record.reference.clone(),
                format!(
                    "the promotion record of {} at artifact {} journaled at {} does not show \
                     every promotion test ({}{}); it is not restored to the promoted set — \
                     promote it again through the tests",
                    record.reference,
                    record.artifact_digest,
                    record.at.to_rfc3339(),
                    qip_ai::registry::PROMOTION_TESTS.join(", "),
                    if record.distilled.is_some() {
                        format!(
                            ", and {} for the student it names",
                            qip_ai::registry::DISTILLED_ADVERSARIAL_TEST
                        )
                    } else {
                        String::new()
                    }
                ),
            );
        }
    }
    Ok(resumed)
}

/// The live seam's workload check, for a promotion read back from the log.
fn require_restorable(record: &ModelPromotion) -> Result<()> {
    match &record.producer {
        ModelProducer::QuantumInformed { workload, .. } => {
            require_eligible_workload(&record.reference, workload.as_deref())
        }
        _ => Ok(()),
    }
}

/// The newest Model Pack the log's promotion records make, for a restarted
/// process to hold beside the promoted set it rebuilt from the same records.
pub(crate) fn resume_model_pack(log: &EventLog) -> Result<Option<ModelPack>> {
    Ok(packs_of(&promotions_in(log)?).pop())
}

/// Every promotion the log holds, in log order, including those since
/// displaced.
fn promotions_in(log: &EventLog) -> Result<Vec<ModelPromotion>> {
    let mut records = Vec::new();
    for event in log.events() {
        if event.topic != ModelPromotion::TOPIC || event.lineage.producer != MODEL_PROMOTION_ORIGIN
        {
            continue;
        }
        records.push(
            StreamEnvelope::from_frame(event)
                .and_then(|envelope| envelope.decode::<ModelPromotion>())?
                .body,
        );
    }
    Ok(records)
}

/// One apply for the live path and the replay, so they cannot diverge.
fn apply_promotion(promoted: &mut BTreeMap<String, ModelPromotion>, record: ModelPromotion) {
    for displaced in &record.displaced {
        promoted.remove(displaced);
    }
    promoted.insert(record.reference.clone(), record);
}

impl Platform {
    /// Journal every card in `registry` that is new or has changed since this
    /// process last journaled it — a registration, an evaluation, a stage or
    /// alias move, a limitation — and return how many were written
    /// (R12-MODEL-9003). The deep brain calls it after each learning round,
    /// so the registry it rebuilds empty at start can be refilled from the
    /// log by [`Self::registered_model_cards`]. A card is written before the
    /// in-memory mirror moves, so a refused write is retried next time
    /// rather than forgotten.
    pub fn journal_model_registry(
        &mut self,
        registry: &ModelRegistry,
        now: Timestamp,
    ) -> Result<usize> {
        let mut written = 0;
        for card in registry.iter() {
            let reference = card.reference();
            // A drift reading alone is not a new record. The desk re-measures
            // every earlier fit on a subject each round, so journaling each
            // reading would grow the never-evicted Learn group with the
            // square of the rounds; drift is a monitoring figure the next
            // round re-measures, not part of what the registry must keep.
            if self
                .journaled_cards
                .get(&reference)
                .is_some_and(|journaled| same_but_drift(journaled, card))
            {
                continue;
            }
            self.journal_record(
                ModelRegistered { card: card.clone() },
                MODEL_REGISTRATION_ORIGIN,
                now,
            )?;
            self.journaled_cards.insert(reference, card.clone());
            written += 1;
        }
        Ok(written)
    }

    /// Every promotion the log holds, in log order, displaced ones included:
    /// what a restarted desk fetches incumbent and predecessor artifacts by
    /// (R12-MODEL-9003).
    pub fn model_promotion_history(&self) -> Result<Vec<ModelPromotion>> {
        promotions_in(self.event_log())
    }

    /// Journal the cards a committed promotion or rollback moved. The record
    /// is the commit, so a failure here must not report the move as refused:
    /// the in-memory mirror is advanced only on a successful write, so the
    /// caller's next `journal_model_registry` writes them again, and a
    /// restart in between rebuilds their stages and lifecycle from the
    /// promotion records (R12-MODEL-9003). The failure is counted where the
    /// alerts look rather than dropped.
    fn journal_moved_cards(&mut self, registry: &ModelRegistry, now: Timestamp) {
        if self.journal_model_registry(registry, now).is_err() {
            self.telemetry.metrics.count(
                names::MODEL_PACKAGES,
                labels([("outcome", "cards_unjournaled")]),
            );
        }
    }

    /// Count and journal a model registration the registry refused at its
    /// cap (see [`ModelRegistrationRefused`]).
    pub fn refuse_model_registration(
        &mut self,
        refused: &str,
        reason: &str,
        now: Timestamp,
    ) -> Result<()> {
        self.telemetry.metrics.count(
            names::MODEL_PACKAGES,
            labels([("outcome", "card_refused_at_cap")]),
        );
        self.journal_record(
            ModelRegistrationRefused {
                refused: refused.to_string(),
                reason: reason.to_string(),
                at: now,
            },
            MODEL_REGISTRATION_REFUSED_ORIGIN,
            now,
        )
    }

    /// Every model registration the log records as refused at the cap, in log
    /// order.
    pub fn refused_model_registrations(&self) -> Result<Vec<ModelRegistrationRefused>> {
        let mut refused = Vec::new();
        for record in self.event_log().records() {
            if record.event.topic == Topic::ModelEvaluated
                && record.event.lineage.producer == MODEL_REGISTRATION_REFUSED_ORIGIN
            {
                refused.push(
                    StreamEnvelope::from_frame(&record.event)?
                        .decode::<ModelRegistrationRefused>()?
                        .body,
                );
            }
        }
        Ok(refused)
    }

    /// Every registered card the log holds, the newest record per reference,
    /// in reference order: what a restarted deep brain registers before its
    /// first round (R12-MODEL-9003).
    pub fn registered_model_cards(&self) -> impl Iterator<Item = &qip_ai::registry::ModelCard> {
        self.journaled_cards.values()
    }

    /// Journal one learning round's distillation evaluation (R12-MODEL-4005):
    /// the student's measured gap against the teacher's mean absolute error
    /// on the same holdout, the policy's verdict and every shortfall.
    pub fn journal_distillation_evaluation(
        &mut self,
        evaluation: DistillationEvaluated,
        now: Timestamp,
    ) -> Result<()> {
        self.journal_record(evaluation, MODEL_DISTILLATION_ORIGIN, now)
    }

    /// Every distillation evaluation the log holds, in log order.
    pub fn distillation_evaluations(&self) -> Result<Vec<DistillationEvaluated>> {
        let mut evaluations = Vec::new();
        for record in self.event_log().records() {
            if record.event.topic == DistillationEvaluated::TOPIC
                && record.event.lineage.producer == MODEL_DISTILLATION_ORIGIN
            {
                evaluations.push(
                    StreamEnvelope::from_frame(&record.event)?
                        .decode::<DistillationEvaluated>()?
                        .body,
                );
            }
        }
        Ok(evaluations)
    }

    /// Offer the tournament the forecasts of the fitted cards on `subject`
    /// (ADR 0390, R12-MODEL-3089), replacing whatever stood there. Returns
    /// one sentence per offer refused; the rest stand until the desk's next
    /// offer on the subject or the end of their own bar.
    ///
    /// The cards are judged against `registry`, the desk's, and not this
    /// process's journal mirror: the mirror skips a drift-only change by
    /// design, so a card that drifted past its threshold since it was last
    /// journaled would read as eligible there. A card enters only where it
    /// is registered, records this subject as the one it was fitted on, and
    /// is one a decision may use now ([`ModelCard::decision_eligibility`]):
    /// a development-stage, retired, failed, stale or drifted card is not an
    /// entrant. Nothing here pads the population: an empty `offered` leaves
    /// the subject with no card.
    ///
    /// [`ModelCard::decision_eligibility`]: qip_ai::registry::ModelCard::decision_eligibility
    ///
    /// Before eligibility, each card and its forecast are judged against the
    /// six model-risk exposures (R12-RISK-4099,
    /// [`crate::model_risk_seam::judge`]); a refusal is returned as the
    /// round's finding, its class named. Without a [`DecisionContext`] the
    /// regime, feature-failure and adversarial-input classes cannot be
    /// measured and are not judged — see [`Self::stage_card_forecasts_in`].
    ///
    /// [`DecisionContext`]: crate::model_risk_seam::DecisionContext
    pub fn stage_card_forecasts(
        &mut self,
        registry: &ModelRegistry,
        subject: &str,
        offered: Vec<crate::model_tournament::CardForecast>,
        now: Timestamp,
    ) -> Vec<String> {
        self.stage_card_forecasts_in(registry, subject, offered, None, now)
    }

    /// [`Self::stage_card_forecasts`] for a round that knows the regime it
    /// reads and the live feature row each card was scored on, so all six
    /// model-risk classes are judged (R12-RISK-4099).
    pub fn stage_card_forecasts_in(
        &mut self,
        registry: &ModelRegistry,
        subject: &str,
        offered: Vec<crate::model_tournament::CardForecast>,
        context: Option<&crate::model_risk_seam::DecisionContext>,
        now: Timestamp,
    ) -> Vec<String> {
        let mut refused = Vec::new();
        let mut admitted = Vec::new();
        for forecast in offered {
            let reference = forecast.reference.clone();
            let Some(card) = registry.get(&reference) else {
                refused.push(format!(
                    "{reference}: no such card is registered; register the fit before \
                     offering its forecast"
                ));
                continue;
            };
            if crate::central::models::subject_of(card) != Some(subject) {
                refused.push(format!(
                    "{reference}: its card does not record {subject} as the subject it was \
                     fitted on; a card answers only its own instrument's question"
                ));
                continue;
            }
            if let Err(refusal) = crate::model_risk_seam::judge(card, &forecast, context, now) {
                refused.push(refusal.sentence());
                continue;
            }
            if let Err(reason) = card.decision_eligibility(now) {
                refused.push(format!(
                    "{reference}: not an entrant while no decision may use it: {reason}"
                ));
                continue;
            }
            admitted.push(forecast);
        }
        refused.extend(self.tournament.stage_cards(subject, admitted));
        refused
    }

    /// The card forecasts standing on `subject` (ADR 0390).
    pub fn standing_card_forecasts(
        &self,
        subject: &str,
    ) -> Vec<crate::model_tournament::CardForecast> {
        self.tournament.standing_cards(subject).cloned().collect()
    }

    /// The provider the composition root handed in.
    pub fn model_provider(&self) -> &dyn ModelProvider {
        self.model_provider.as_ref()
    }

    /// Serve an artifact through the platform's provider, off the hot path.
    ///
    /// The one call every consumer of a served score goes through, so a
    /// process assembled without a provider refuses here with the null
    /// provider's own sentence rather than anywhere downstream.
    ///
    /// Counted on `qip_model_serves_total` by outcome, at the call and not at
    /// the consumer: a provider that refuses every artifact would otherwise
    /// leave the model-serving objective unmeasured, which reads as no
    /// problem. Promotion's own serve goes through the same count.
    pub fn serve_model(&self, artifact: &ModelArtifact) -> Result<Box<dyn ServedModel>> {
        let served = self.model_provider.serve(artifact);
        self.telemetry.metrics.count(
            names::MODEL_SERVES,
            labels([(
                "outcome",
                if served.is_ok() {
                    SERVE_SERVED
                } else {
                    SERVE_REFUSED
                },
            )]),
        );
        served
    }

    /// Run the four promotion tests on `artifact` over a recorded window,
    /// through this platform's provider, and write the results on its card
    /// in `registry` (ADR 0392, R12-MODEL-10202). The promotion that follows
    /// refuses without them. See
    /// [`crate::central::models::run_promotion_tests`].
    ///
    /// The tests run through this platform's provider, the provider
    /// [`Self::promote_model_from`] serves through, so the clearance a pass
    /// mints is one this platform accepts (R12-MODEL-4021).
    pub fn test_model_for_promotion(
        &self,
        registry: &mut ModelRegistry,
        artifact: &ModelArtifact,
        recorded: &qip_training::dataset::TrainingDataset,
        now: Timestamp,
    ) -> Result<qip_ai::registry::PromotionTests> {
        self.test_model_and_student_for_promotion(registry, artifact, recorded, None, now)
    }

    /// [`Self::test_model_for_promotion`] for a promotion that will name
    /// `student` to the cells: the student is attacked by the same
    /// adversarial suite, and the clearance names it only if it held
    /// (R12-MODEL-4021).
    pub fn test_model_and_student_for_promotion(
        &self,
        registry: &mut ModelRegistry,
        artifact: &ModelArtifact,
        recorded: &qip_training::dataset::TrainingDataset,
        student: Option<&DistilledModel>,
        now: Timestamp,
    ) -> Result<qip_ai::registry::PromotionTests> {
        crate::central::models::run_promotion_tests_with_student(
            self.model_provider.as_ref(),
            registry,
            artifact,
            recorded,
            student,
            now,
        )
    }

    /// Put `card` back into `registry` at the stage the promotion log gives
    /// it (R12-MODEL-4021): the restart path a desk refills its registry by.
    ///
    /// A card at `Production`, or a retired card carrying the bytes it was
    /// promoted with, is readmitted only on a promotion record on this
    /// platform's log naming the same reference at the same artifact digest;
    /// the [`JournaledAdmission`] is minted here and nowhere else in
    /// production. Any other card is registered as it is, which the registry
    /// refuses at `Production`. A card read back from storage is data: what
    /// admits it is the log's record of a promotion that spent a clearance.
    pub fn readmit_promoted_card(
        &self,
        registry: &mut ModelRegistry,
        card: ModelCard,
    ) -> Result<()> {
        let reference = card.reference();
        let Some(digest) = card.artifact_digest.clone() else {
            return registry.register(card);
        };
        if !matches!(card.stage, ModelStage::Production | ModelStage::Retired) {
            return registry.register(card);
        }
        let records: Vec<ModelPromotion> = promotions_in(self.event_log())?
            .into_iter()
            .filter(|record| record.reference == reference && record.artifact_digest == digest)
            .collect();
        if records.is_empty() {
            return Err(Error::denied(format!(
                "{reference} is not readmitted at artifact {digest}: no promotion record on the \
                 log promoted it with those bytes"
            )));
        }
        // A record from a build whose promotion tests did not include the
        // adversarial attack is not a clearance this build would mint: the
        // model it names was never attacked, and readmitting it would put an
        // unattacked model back in production on restart.
        if !records
            .iter()
            .any(ModelPromotion::records_every_promotion_test)
        {
            return Err(Error::denied(format!(
                "{reference} is not readmitted at artifact {digest}: the log's promotion record \
                 does not show every promotion test ({}) passed; promote it again through the \
                 tests",
                qip_ai::registry::PROMOTION_TESTS.join(", ")
            )));
        }
        let admission = JournaledAdmission::minted_from_the_promotion_log(&reference, &digest);
        registry.readmit_on_journaled_admission(card, admission)
    }

    /// Every promotion this process holds, by reference, in reference order.
    /// Whether a promotion record carries the central plane's signature
    /// over its reference, digest and stages (R12-EXPAND-6070). False for a
    /// record with no signature and for one edited after it was signed.
    pub fn promotion_verifies(&self, record: &ModelPromotion) -> bool {
        record.signature.as_deref().is_some_and(|signature| {
            self.central
                .verifies_record(&record.signed_payload(), signature)
        })
    }

    pub fn model_promotions(&self) -> &BTreeMap<String, ModelPromotion> {
        &self.model_promotions
    }

    /// The promotion records this process's restart refused to put back into
    /// [`Self::model_promotions`], by reference, with why (R12-MODEL-4021).
    /// Empty unless the log holds a record that does not show every promotion
    /// test — or names a student without the student's attack.
    pub fn quarantined_model_promotions(&self) -> &BTreeMap<String, String> {
        &self.quarantined_promotions
    }

    /// Name the desk that moves the production alias in this process
    /// (MODEL-057).
    ///
    /// One process has one model desk, and every promotion and rollback it
    /// journals carries that name, so "who moved the alias" is answered by
    /// the record itself. Naming the same desk again changes nothing, so the
    /// desk may name itself each time it acts. Refuses a blank name — an
    /// unnamed desk is the anonymous move this exists to rule out — and a
    /// second, different name, because a process whose moves are attributed
    /// to whoever spoke last attributes nothing.
    pub fn name_model_desk(&mut self, desk: &str) -> Result<()> {
        if desk.trim().is_empty() {
            return Err(Error::invalid(
                "a model desk has a name; a blank one would journal every promotion as moved \
                 by nobody — pass the composition root's own desk name",
            ));
        }
        match &self.model_desk {
            Some(named) if named != desk => Err(Error::denied(format!(
                "this process's model desk is already named {named}; a second name ({desk}) \
                 would attribute one desk's promotions to another — one process, one desk"
            ))),
            Some(_) => Ok(()),
            None => {
                self.model_desk = Some(desk.to_string());
                Ok(())
            }
        }
    }

    /// The desk promotions and rollbacks in this process are attributed to.
    pub fn model_desk(&self) -> Option<&str> {
        self.model_desk.as_deref()
    }

    /// The named desk, or the refusal an unattributed move earns.
    fn require_model_desk(&self, reference: &str, act: &str) -> Result<String> {
        self.model_desk.clone().ok_or_else(|| {
            Error::denied(format!(
                "{reference} is not {act}: no model desk is named in this process, so the \
                 move of its production alias could be attributed to nobody; call \
                 Platform::name_model_desk with the desk's name first"
            ))
        })
    }

    /// The Model Pack in force: the newest version of the promoted set, with
    /// the pack it superseded and the delta that made it (MODEL-037).
    pub fn model_pack(&self) -> Option<&ModelPack> {
        self.model_pack.as_ref()
    }

    /// Every Model Pack this platform's log records, oldest first — read
    /// from the log rather than held, because the lineage grows with every
    /// promotion and the log is already its record.
    pub fn model_pack_lineage(&self) -> Result<Vec<ModelPack>> {
        Ok(packs_of(&promotions_in(self.event_log())?))
    }

    /// Advance the pack in force by one record, from the promoted set as it
    /// stands *before* that record is applied. The live path's half of what
    /// [`resume_model_pack`] does on a restart, through the same
    /// [`ModelPack::succeed`], so the two cannot diverge.
    fn succeed_model_pack(&mut self, record: &ModelPromotion) {
        let mut members = self
            .model_promotions
            .iter()
            .map(|(reference, held)| (reference.clone(), held.artifact_digest.clone()))
            .collect();
        if let Some(pack) = ModelPack::succeed(self.model_pack.as_ref(), &mut members, record) {
            self.model_pack = Some(pack);
        }
    }

    /// Promote a model with its artifact: serve it first, promote a scratch
    /// registry, journal, then adopt (blueprint §21.2's promote stage).
    ///
    /// Six refusals, each before anything changes. The candidate has no
    /// completed simulation or paper trial on its card (ADR 0436,
    /// R12-MODEL-4022): out-of-sample statistics say how a model predicts,
    /// not how its decisions behave under execution. The card's four
    /// promotion tests — replay, calibration, classical baseline, envelope
    /// — are missing, failed or were run on other bytes (ADR 0392; the
    /// registry's refusal, and [`Self::test_model_for_promotion`] is what
    /// runs them). The provider cannot
    /// serve the artifact — ADR 0083's own sentence, and the reason this is
    /// on the platform: a model the process could not evaluate is not one
    /// it may act on. The served model's arity disagrees with the card's
    /// feature list — an artifact of one shape under a card describing
    /// another is two claims about one function. The registry refuses the
    /// promotion — no passing evaluation, a digest that is not the
    /// payload's, a version whose bytes changed — with its own sentence.
    /// A displaced reference the registry does not hold.
    ///
    /// `displaced` is the caller's finding: the desk that fitted the
    /// candidate rescored the incumbent on the same held-out rows and is
    /// naming what it beat. Retired here, on the same scratch, so a
    /// promotion and its retirements are one record or none.
    pub fn promote_model(
        &mut self,
        registry: &mut ModelRegistry,
        artifact: &ModelArtifact,
        distilled: Option<&DistilledModel>,
        displaced: &[String],
        now: Timestamp,
    ) -> Result<PublishedArtifact> {
        self.promote_model_from(
            ModelProducer::TrainingPipeline,
            registry,
            artifact,
            distilled,
            displaced,
            now,
        )
    }

    /// [`Self::promote_model`] for a candidate whose producer is named.
    ///
    /// Refuses a candidate produced by the quantum gateway, and a
    /// quantum-informed one whose classical baseline is not on record with a
    /// fitted calibration (ADR 0006): a quantum-informed candidate is
    /// admitted only with its baseline comparison attached.
    pub fn promote_model_from(
        &mut self,
        producer: ModelProducer,
        registry: &mut ModelRegistry,
        artifact: &ModelArtifact,
        distilled: Option<&DistilledModel>,
        displaced: &[String],
        now: Timestamp,
    ) -> Result<PublishedArtifact> {
        let mut stages = Vec::new();
        match &producer {
            ModelProducer::TrainingPipeline => {
                stages.push(require_completed_trial(registry, &artifact.reference, now)?);
            }
            ModelProducer::SelfFitted => {
                stages.push(require_completed_shadow(registry, &artifact.reference)?);
            }
            ModelProducer::QuantumGateway => {
                return Err(Error::denied(format!(
                    "{} is not promoted: its producer is the quantum gateway, whose output is a \
                     control signal and never a deploy candidate; train a classical candidate \
                     informed by it and promote that",
                    artifact.reference
                )));
            }
            ModelProducer::QuantumInformed { baseline, workload } => {
                require_eligible_workload(&artifact.reference, workload.as_deref())?;
                crate::central::models::require_calibrated_baseline(registry, baseline).map_err(
                    |error| {
                        Error::denied(format!(
                            "{} is not promoted: a quantum-informed candidate needs its \
                             classical baseline comparison attached: {}",
                            artifact.reference,
                            error.message()
                        ))
                    },
                )?;
                // A baseline on record is not a comparison: the candidate
                // must also have beaten it (R12-QUANT-4018).
                crate::central::models::require_beats_baseline(
                    registry,
                    &artifact.reference,
                    baseline,
                )
                .map_err(|error| {
                    Error::denied(format!(
                        "{} is not promoted: {}",
                        artifact.reference,
                        error.message()
                    ))
                })?;
                // Beating the baseline on held-out rows is a statistic; the
                // trial is the behaviour under execution (ADR 0436).
                stages.push(require_completed_trial(registry, &artifact.reference, now)?);
            }
        }
        // A version names one artifact for good (MODEL-034). The log is the
        // history, so the first digest a reference was ever promoted under is
        // read from it: a registry that forgot the card, a restarted desk
        // whose fit counter began again at the same version, and a retired
        // reference are all caught here, where the registry's own per-card
        // refusal cannot see them.
        if let Some(first) = promotions_in(self.event_log())?
            .into_iter()
            .find(|record| record.reference == artifact.reference)
            && first.artifact_digest != artifact.digest
        {
            return Err(Error::denied(format!(
                "{} is not promoted: the log records it first promoted at artifact {}, and this \
                 artifact is {}; a version names one artifact, so publish the new bytes under a \
                 new version",
                artifact.reference, first.artifact_digest, artifact.digest
            )));
        }
        // A version the log promoted and has since taken out of production
        // returns only through `rollback_model`, which checks the reading it
        // rolls back on and the predecessor's eligibility. Promoted again, it
        // skipped both, stood in production with its retirement still on the
        // card (so `decision_eligibility` refused it), and a restarted desk
        // replayed the record as the rollback it was not, restoring a history
        // that differed from the live one (R12-MODEL-9003, eighth review). A
        // version still in production may be published again under the same
        // bytes, as a restarted desk does.
        if !self.model_promotions().contains_key(&artifact.reference)
            && let Some(first) = promotions_in(self.event_log())?
                .into_iter()
                .find(|record| record.reference == artifact.reference)
        {
            return Err(Error::denied(format!(
                "{} is not promoted: the log promoted it at {} and has since taken it out of \
                 production; a version returns to production only through a rollback",
                artifact.reference, first.at
            )));
        }
        let served = self.serve_model(artifact).map_err(|error| {
            Error::denied(format!(
                "{} is not promoted: {}",
                artifact.reference,
                error.message()
            ))
        })?;
        let card = registry.get(&artifact.reference).ok_or_else(|| {
            Error::not_found(format!("no model registered as {}", artifact.reference))
        })?;
        if card.features.len() != served.arity() {
            return Err(Error::invalid(format!(
                "{} is not promoted: its card names {} feature(s) and the artifact the \
                 provider served reads {} input(s); the card and the artifact describe \
                 different functions — re-pack the artifact from the fit the card records",
                artifact.reference,
                card.features.len(),
                served.arity()
            )));
        }
        let name = card.name.clone();
        // R12-MODEL-4021: the clearance was measured through this platform's
        // provider — the one that just served the bytes above — and on the
        // student this promotion names, if any. A clearance measured through
        // another provider measured some other arithmetic; a student it does
        // not name was never attacked.
        if let Some(clearance) = registry.clearance(&artifact.reference) {
            if clearance.measured_through() != self.model_provider.name() {
                return Err(Error::denied(format!(
                    "{} is not promoted: its promotion clearance was measured through provider \
                     {} and this platform serves it through {}; run the promotion tests \
                     through the provider that serves it",
                    artifact.reference,
                    clearance.measured_through(),
                    self.model_provider.name()
                )));
            }
            if let Some(student) = distilled
                && clearance.distilled_digest() != Some(student.digest().as_str())
            {
                return Err(Error::denied(format!(
                    "{} is not promoted naming the distilled student {}: its promotion clearance \
                     names {}; a student is named to the cells only once the adversarial suite \
                     ran on it",
                    artifact.reference,
                    student.digest(),
                    clearance.distilled_digest().unwrap_or("no student")
                )));
            }
        }
        let desk = self.require_model_desk(&artifact.reference, "promoted")?;
        let mut scratch = registry.clone();
        let published = scratch.promote_artifact(artifact, now)?;
        // Blueprint §9.11 (R12-MODEL-7201): the verifier society attacks the
        // candidate before the alias moves. Placed after the registry's own
        // refusals so a card the registry refuses is refused for the
        // registry's reason; journaled whichever way it goes, so a promotion
        // the society let through is as visible as one it stopped. A
        // refutation refuses the promotion — authority not added, never a
        // path created. See `crate::model_tournament`.
        let verification = self.tournament.verify_model(
            card,
            self.quarantined_datasets(),
            self.regime_crossing_for(card),
            now,
        );
        let refuted = verification
            .verdict
            .is_refuted()
            .then(|| verification.verdict.summary());
        let verified = verification.verdict.summary();
        self.journal_record(
            crate::model_tournament::ModelVerified { verification },
            crate::model_tournament::VERIFIER_ORIGIN,
            now,
        )?;
        if let Some(summary) = refuted {
            return Err(Error::denied(format!(
                "{} is not promoted: {summary}",
                artifact.reference
            )));
        }
        for reference in displaced {
            scratch.retire(reference, now)?;
        }
        // MODEL-057: who moved the alias and on what evidence, on the same
        // scratch as the move, so the registry never holds a production
        // alias nobody can be asked about. The evidence is the promoted
        // card's own latest evaluation, which `promote_artifact` has just
        // required to have passed.
        let evidence = evaluation_evidence(&scratch, &artifact.reference)?;
        scratch.record_alias_move(&artifact.reference, &desk, &evidence, now)?;
        for reference in displaced {
            scratch.record_alias_move(
                reference,
                &desk,
                &format!("displaced by {}: {evidence}", artifact.reference),
                now,
            )?;
        }
        // EXPAND-038: the promotion records what it displaced as the rollback
        // parent, on the same scratch, so the record that says a model went
        // live and the record of where to go back to are one write or none.
        // Done after the retirements and from the pre-retirement deploy
        // times, which retire does not touch.
        scratch.record_rollback_parent(&artifact.reference, displaced)?;
        // R12-TICK-2091: the licence travels with the record, read off the
        // card here, because the manifest is issued long after the registry
        // the desk handed in has gone and a cell must never be named a model
        // its training data may not run beside.
        let card = scratch.get(&artifact.reference).ok_or_else(|| {
            Error::not_found(format!(
                "{} has no card in the registry it was promoted in; its licence cannot be read",
                artifact.reference
            ))
        })?;
        let permitted_locations =
            (!card.data_entitlements.is_empty()).then(|| card.permitted_locations.clone());
        let rollback_parent = card.rollback_parent.clone();
        // The stages in the order they ran: the shadow period (for a
        // self-fitted candidate, checked above), the registry's evaluation,
        // the verifier society's verdict.
        stages.push(format!("evaluation: {evidence}"));
        // ADR 0392 (R12-MODEL-10202): the four promotion tests the registry
        // has just required, each on the signed record with what it
        // measured. Read off the card and never taken from the caller, and a
        // card that lost them between the registry's check and here is a
        // refusal, not a record with four lines missing.
        let tests = card.promotion_tests.as_ref().ok_or_else(|| {
            Error::denied(format!(
                "{} is not promoted: its card holds no promotion tests to record",
                artifact.reference
            ))
        })?;
        for name in qip_ai::registry::PROMOTION_TESTS {
            let test = tests.results.get(name).ok_or_else(|| {
                Error::denied(format!(
                    "{} is not promoted: its card holds no {name} test to record",
                    artifact.reference
                ))
            })?;
            stages.push(format!("{name}: {} on {}", test.evidence, tests.window));
        }
        // R12-MODEL-4021 (round-81 review): a promotion that names a student
        // names the model the cells run inline, so the signed record carries
        // what the student's own attack measured — the line
        // `run_promotion_tests_with_student` wrote under the same default
        // policy, on the same rows, read off the card like the four above.
        // Without it no record could show a named student was attacked, and
        // a restart could not tell one that was from one that was not.
        if distilled.is_some() {
            stages.push(student_attack_stage(&artifact.reference, tests)?);
        }
        stages.push(format!("verifier: {verified}"));
        // ADR 0480 (R12-MODEL-7022): a microstructure card's distillate is
        // named to a cell only under a verified release pack. Read off the
        // card, not the caller, and carried in the signed stages so the
        // requirement is on the record a restart rebuilds from.
        if card.purpose == crate::microstructure_training::MICROSTRUCTURE_PURPOSE {
            stages.push(crate::microstructure_training::RELEASE_PACK_REQUIRED_STAGE.to_string());
        }
        let mut record = ModelPromotion {
            reference: artifact.reference.clone(),
            name,
            format: artifact.format,
            artifact_digest: artifact.digest.clone(),
            arity: served.arity(),
            distilled: distilled.map(|model| DistilledManifestEntry {
                name: model.name().to_string(),
                digest: model.digest(),
            }),
            displaced: displaced.to_vec(),
            producer,
            moved_by: Some(desk),
            evidence: Some(evidence),
            permitted_locations,
            stages,
            rollback_parent,
            signature: None,
            at: now,
        };
        // Signed first, so every copy of the record on the log carries the
        // centre's signature (lane L4). Then every card as it stands *before*
        // the move, journaled before the record (R12-MODEL-9003), so the
        // candidate's card and its evaluation are on the log whatever happens
        // next, and nothing on the log claims a promotion the record does not
        // hold. Then the record, which is the commit; then the moved cards,
        // whose write may not unmake it.
        record.signature = Some(self.central.sign_record(&record.signed_payload()));
        self.journal_model_registry(registry, now)?;
        self.journal_record(record.clone(), MODEL_PROMOTION_ORIGIN, now)?;
        *registry = scratch;
        self.succeed_model_pack(&record);
        apply_promotion(&mut self.model_promotions, record);
        self.journal_moved_cards(registry, now);
        Ok(published)
    }

    /// Retire a degraded promoted model and reactivate the one it displaced:
    /// automatic retirement with rollback to the last known-good (MODEL-045).
    ///
    /// The predecessor is read from the log, not from the caller: the records
    /// this promotion displaced, newest first, each taken back at the digest
    /// it was first promoted under (which is the digest that passed the gate,
    /// and which [`Self::promote_model_from`] guarantees is the only one that
    /// reference ever carried). A predecessor the registry will not
    /// reactivate (drifted itself, never carried an artifact), or whose
    /// record does not show every promotion test
    /// ([`ModelPromotion::records_every_promotion_test`]), is skipped for the
    /// one before it. Same discipline as a promotion: a scratch registry,
    /// the record journalled first, then adopted, so a refused rollback leaves
    /// the log and the registry as they were. Returns the reactivated
    /// reference.
    pub fn rollback_model(
        &mut self,
        registry: &mut ModelRegistry,
        degraded: &str,
        now: Timestamp,
    ) -> Result<String> {
        let active = self
            .model_promotions
            .get(degraded)
            .cloned()
            .ok_or_else(|| {
                Error::not_found(format!(
                    "{degraded} is not in the promoted set, so there is nothing to roll back from"
                ))
            })?;
        let desk = self.require_model_desk(degraded, "rolled back")?;
        let reading = registry.get(degraded).map_or_else(
            || format!("{degraded} holds no card to read a drift from"),
            |card| {
                format!(
                    "{degraded} read drift {:.3} against its threshold {:.3}",
                    card.drift_score, card.drift_threshold
                )
            },
        );
        let history = promotions_in(self.event_log())?;
        let mut refusals = Vec::new();
        for predecessor in active.displaced.iter().rev() {
            let Some(original) = history
                .iter()
                .find(|record| &record.reference == predecessor)
            else {
                refusals.push(format!("{predecessor} has no promotion record in the log"));
                continue;
            };
            // R12-MODEL-4021 (second round-81 review): the rollback record
            // copies the stages and the student of the record it restores,
            // so it shows every promotion test exactly when that record
            // does. Restoring one that does not would put a model nobody
            // attacked — or a student nobody attacked — back on the manifest
            // the cells read, in this process, and journal a record the
            // next restart quarantines. This was left to the card door, which
            // holds only a registry refilled through `readmit_promoted_card`;
            // the check is the rollback's own now, on the record it writes.
            if !original.records_every_promotion_test() {
                refusals.push(format!(
                    "{predecessor}'s promotion record at artifact {} does not show every \
                     promotion test ({}{}), so a rollback to it would restore a model the \
                     record does not show was attacked; promote a new version through the \
                     tests instead",
                    original.artifact_digest,
                    qip_ai::registry::PROMOTION_TESTS.join(", "),
                    if original.distilled.is_some() {
                        format!(
                            ", and {} for the student it names",
                            qip_ai::registry::DISTILLED_ADVERSARIAL_TEST
                        )
                    } else {
                        String::new()
                    }
                ));
                continue;
            }
            let mut scratch = registry.clone();
            if let Err(error) = scratch.reactivate(predecessor, now) {
                refusals.push(error.message().to_string());
                continue;
            }
            // The card must carry the digest the log first recorded: what
            // comes back is the artifact that passed, not a card edited since.
            if scratch
                .get(predecessor)
                .and_then(|card| card.artifact_digest.as_deref())
                != Some(original.artifact_digest.as_str())
            {
                refusals.push(format!(
                    "{predecessor}'s card does not carry the digest the log first recorded for it"
                ));
                continue;
            }
            scratch.retire(degraded, now)?;
            // MODEL-057: a rollback moves the alias twice — off the degraded
            // model and back on to its predecessor — and both moves name the
            // desk and the reading it acted on.
            let evidence = format!("{reading}; {}", evaluation_evidence(&scratch, predecessor)?);
            scratch.record_alias_move(predecessor, &desk, &evidence, now)?;
            scratch.record_alias_move(degraded, &desk, &evidence, now)?;
            let record = ModelPromotion {
                displaced: vec![degraded.to_string()],
                moved_by: Some(desk),
                evidence: Some(evidence),
                at: now,
                ..original.clone()
            };
            // As in a promotion: the unmoved cards, the record, then the
            // moved cards, whose write may not unmake the rollback.
            self.journal_model_registry(registry, now)?;
            self.journal_record(record.clone(), MODEL_PROMOTION_ORIGIN, now)?;
            *registry = scratch;
            self.succeed_model_pack(&record);
            apply_promotion(&mut self.model_promotions, record);
            self.journal_moved_cards(registry, now);
            return Ok(predecessor.clone());
        }
        Err(Error::not_found(format!(
            "{degraded} has no known-good predecessor to roll back to: {}",
            if refusals.is_empty() {
                "it displaced nothing".to_string()
            } else {
                refusals.join("; ")
            }
        )))
    }

    /// The regime crossing `card` has not been evaluated since, if there is
    /// one (R12-MODEL-10096): its own subject's latest crossing where that is
    /// later than the card's latest evaluation, or than no evaluation at all.
    ///
    /// `None` is the answer for a card evaluated at or after the crossing, so
    /// a desk that renews an evaluation once is not asked again until the
    /// subject crosses again. Before this existed the only reader of a
    /// crossing was the promotion gate, and a model already in production
    /// when its market changed was never looked at a second time.
    pub fn reevaluation_due(&self, card: &qip_ai::registry::ModelCard) -> Option<Timestamp> {
        let crossing = self.regime_crossing_for(card)?;
        match card.latest_evaluation() {
            Some(evaluation) if evaluation.evaluated_at >= crossing => None,
            _ => Some(crossing),
        }
    }

    /// Put a production model back in front of the verifier society and
    /// journal the verdict (R12-MODEL-10096). Returns the refutation, in the
    /// society's words, or `None` where the model survived.
    ///
    /// The same attack, on the same dossier, as the one a promotion faces,
    /// and journaled under the same origin whichever way it goes: a model the
    /// society let stand is as visible on the log as one it refuted. This
    /// moves nothing. A refuted model leaves production through
    /// [`Self::rollback_model`], which the caller decides to call.
    ///
    /// Refuses a reference that is not in the promoted set: re-verifying a
    /// model that is not in production would journal a verdict about a model
    /// no decision reads.
    pub fn reverify_model(
        &mut self,
        registry: &ModelRegistry,
        reference: &str,
        now: Timestamp,
    ) -> Result<Option<String>> {
        if !self.model_promotions.contains_key(reference) {
            return Err(Error::not_found(format!(
                "{reference} is not in the promoted set, so there is no production model to \
                 re-verify"
            )));
        }
        let card = registry
            .get(reference)
            .ok_or_else(|| Error::not_found(format!("no model registered as {reference}")))?;
        let verification = self.tournament.verify_model(
            card,
            self.quarantined_datasets(),
            self.regime_crossing_for(card),
            now,
        );
        let refuted = verification
            .verdict
            .is_refuted()
            .then(|| verification.verdict.summary());
        self.journal_record(
            crate::model_tournament::ModelVerified { verification },
            crate::model_tournament::VERIFIER_ORIGIN,
            now,
        )?;
        Ok(refuted)
    }

    /// The `trained_models` slot: every promoted distillate by the digest a
    /// cell checks, or the reason the slot ships unproduced.
    ///
    /// Refuses, rather than producing an empty manifest, when no distillate
    /// has been promoted in this process. An empty produced manifest and no
    /// manifest narrow a cell identically — `check_models_promoted` refuses
    /// any inline model either way — but they are different facts with
    /// different owners: "the centre promoted nothing" is the deep brain's
    /// and "this process has not resumed a promotion" is the shipper's, and
    /// the line says which.
    pub fn model_manifest(&self) -> Result<ModelManifestIssue> {
        self.model_manifest_for(None)
    }

    /// The `trained_models` slot as issued for `location`: a distillate whose
    /// card's training-data licence names permitted locations is named only
    /// where `location` is one of them, with the same rule as
    /// `ModelCard::authorise_location` (R12-TICK-2091). `None` — a cell whose
    /// location the centre has not been told — withholds every restricted
    /// distillate: a licence that cannot be checked is not a licence granted.
    pub fn model_manifest_for(&self, location: Option<&str>) -> Result<ModelManifestIssue> {
        self.model_manifest_targeted(location, None)
    }

    /// [`Self::model_manifest_for`], for one cell: `target` is the cell's
    /// region, its node id and the instant the manifest is issued at. With
    /// control-pack announcements admitted (ADR 0149 decision 4), a
    /// distillate whose pack is announced is named only where its
    /// announcement targets that region and node inside its window, and
    /// withheld from every manifest issued with no target — a rollout record
    /// can only narrow what a cell is told. A pack nobody announced is
    /// unaffected.
    pub fn model_manifest_targeted(
        &self,
        location: Option<&str>,
        target: Option<(&str, &str, Timestamp)>,
    ) -> Result<ModelManifestIssue> {
        let mut untargeted = 0usize;
        let mut models = BTreeMap::new();
        let mut packs = BTreeMap::new();
        let mut produced_at: Option<Timestamp> = None;
        let mut advisory_only = 0usize;
        let mut unreleased = 0usize;
        let mut unlicensed = 0usize;
        for promotion in self.model_promotions.values() {
            let Some(entry) = &promotion.distilled else {
                advisory_only += 1;
                continue;
            };
            if let Some(permitted) = &promotion.permitted_locations
                && !location.is_some_and(|location| permitted.contains(location))
            {
                unlicensed += 1;
                continue;
            }
            // ADR 0480 (R12-MODEL-7022): a microstructure model reaches a
            // cell only under a verified release pack. With none admitted
            // every other distillate is ungated; this one is withheld, and
            // counted as unreleased, because the release is the only thing
            // that says a person approved these weights for the reflex path.
            if self.release_packs.is_none()
                && crate::microstructure_training::requires_release_pack(&promotion.stages)
            {
                unreleased += 1;
                continue;
            }
            // ADR 0110: with release packs admitted, a distillate is named to
            // a cell only when a verified pack names its artifact *and* the
            // inline model the cell will compute — name and digest — and
            // the pack rides beside it, because a bundle cell verifies that
            // pack itself rather than trusting this process's payload
            // signature (Amendment 1). A pack for the artifact that names a
            // different inline model, or none, would be refused by every
            // cell, so it is withheld and counted here instead.
            if let Some(released) = &self.release_packs {
                let inline = InlineModel {
                    name: entry.name.clone(),
                    digest: entry.digest.clone(),
                };
                match released.get(&promotion.artifact_digest) {
                    Some(pack) if pack.inline_model.as_ref() == Some(&inline) => {
                        let announced = self
                            .control_announcements
                            .as_ref()
                            .and_then(|held| held.get(&promotion.artifact_digest));
                        if let Some(announcement) = announced
                            && !target.is_some_and(|(region, node, now)| {
                                announcement.targets(region, node, now)
                            })
                        {
                            untargeted += 1;
                            continue;
                        }
                        packs.insert(entry.name.clone(), pack.clone());
                    }
                    _ => {
                        unreleased += 1;
                        continue;
                    }
                }
            }
            // The manifest's value is the fixed-shape digest of the canonical form;
            // the pack's inline model above keeps the canonical form it signs
            // (R12-FABRIC-7060).
            models.insert(
                entry.name.clone(),
                qip_contracts::policy::ModelManifest::digest_of(&entry.digest),
            );
            produced_at = Some(produced_at.map_or(promotion.at, |at| at.max(promotion.at)));
        }
        match produced_at {
            Some(produced_at) => Ok(ModelManifestIssue {
                manifest: ModelManifest { models, packs },
                produced_at,
                advisory_only,
                pack: self.model_pack.clone(),
                unreleased,
                unlicensed,
                untargeted,
            }),
            None if untargeted > 0 => Err(Error::denied(format!(
                "{untargeted} promoted distillate(s) held and the release's rollout record \
                 targets none of them at {} inside its window; the trained_models slot ships \
                 unproduced for it",
                target.map_or_else(
                    || "a cell the manifest was not issued for".to_string(),
                    |(region, node, _)| format!("node {node} in {region}")
                )
            ))),
            None if unlicensed > 0 && unreleased == 0 => Err(Error::denied(format!(
                "{unlicensed} promoted distillate(s) held and the training-data licence of each \
                 refuses {}; the trained_models slot ships unproduced for it",
                location.map_or_else(
                    || "a cell whose location is not declared".to_string(),
                    |location| format!("location {location}")
                )
            ))),
            None if unreleased > 0 => Err(Error::not_found(format!(
                "{unreleased} promoted distillate(s) held and no verified release pack names any \
                 of their artifacts at the inline model the cells compute (ADR 0110); the trained_models slot ships unproduced and \
                 every cell refuses a plan carrying a model inline until a two-person release \
                 signs one under the model-pack key"
            ))),
            None => Err(Error::not_found(format!(
                "no distilled model has been promoted in this process ({} promotion(s) held, \
                 {advisory_only} advisory-only); the trained_models slot ships unproduced and \
                 every cell refuses a plan carrying a model inline until the deep brain \
                 promotes a distillate and this process resumes it from the log",
                self.model_promotions.len()
            ))),
        }
    }
}
