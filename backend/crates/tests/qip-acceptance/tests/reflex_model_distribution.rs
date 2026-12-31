//! R12-MODEL-4024, across the seam: a promoted distillate is shipped by the
//! API's own mesh producer in the policy's `trained_models` slot, and a cell
//! that verified and applied that payload installs a plan carrying the
//! model; a model the manifest does not name is refused, and so is any
//! model at a cell holding no manifest.
//!
//! Each half was proven on its own side: `qip-api/tests/mesh.rs` shows the
//! slot names the distillate, and `qip-edge/tests/model_manifest.rs` shows a
//! cell refusing a model against a manifest the test wrote by hand. Nothing
//! handed the payload the API really produces to a cell that really installs
//! a plan, so the two sides could disagree about the name or the digest a
//! model is known by and every test would still pass. This suite is that
//! join, and it lives here because neither crate can see the other side.
//!
//! The payload under test is built by `qip_api::mesh::pending_policy`, the
//! function `POST /cycle` ships from; the cell side is
//! `VerifiedPolicy::verify`, `Cell::apply_policy` and `Cell::deploy`, the
//! path `qip-edge-node`'s plan installer takes.

#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use qip_ai::registry::ModelRegistry;
use qip_contracts::capital::CapitalEnvelope;
use qip_contracts::feature::FeatureKey;
use qip_contracts::policy::{InlineModel, ModelPack, PolicyPayload, Slot};
use qip_contracts::signal::{SignalKind, StrategyId};
use qip_contracts::trust::{ArtefactClass, ArtefactSigner, Publication, TrustBundle, TrustedKey};
use qip_contracts::venue::VenueId;
use qip_core::error::{Error, Result};
use qip_core::{Context, Duration, ObjectId, Timestamp, dec};
use qip_edge::TrustRoot;
use qip_edge::cell::{Cell, CellConfig};
use qip_edge::envelope::{VerifiedEnvelope, sign_payload};
use qip_edge::policy::VerifiedPolicy;
use qip_feature_dag::engine::FeatureEngine;
use qip_feature_dag::state::MarketState;
use qip_financial::universe::Universe;
use qip_kernel::central::models::register_fit;
use qip_kernel::{Platform, PlatformConfig};
use qip_observability::Telemetry;
use qip_risk::limits::LimitSet;
use qip_strategy::catalogue::FeatureCatalogue;
use qip_strategy::compile::{CompiledStrategy, StrategyCompiler};
use qip_strategy::ir::{Expr, Rule, StrategySpec, Type};
use qip_strategy::model::DistilledModel;
use qip_strategy::program::Program;
use qip_training::dataset::TrainingDataset;
use qip_training::job::TrainingSpec;
use qip_training::local::{LocalTrainer, ModelFamily, SkillPolicy, TrainedTeacher};
use qip_training::serve::InTreeProvider;
use qip_transport::trust::{BundleVerifier, LocalSigner};
use std::collections::BTreeSet;

const POLICY_KEY: &[u8] = b"a-cell-policy-key-for-tests";
const ENVELOPE_KEY: &[u8] = b"a-cell-envelope-key-for-tests";
const CELL: &str = "london-1";
const VENUE: &str = "XLON";
const STRATEGY: &str = "reflex-with-a-model-1";
const MODEL: &str = "bar-linear-reflex";

fn start() -> Timestamp {
    Timestamp::from_secs(1_760_000_000)
}

/// The two-feature linear process every fixture here is fitted and tested
/// on: rows `from..to`, one a minute.
fn window(name: &str, from: usize, to: usize) -> Result<TrainingDataset> {
    let (mut rows, mut targets, mut times) = (Vec::new(), Vec::new(), Vec::new());
    for i in from..to {
        let a = (i as f64 * 0.37).sin();
        let b = (i as f64 * 0.11).cos();
        let residual = ((i * 7919) % 13) as f64 / 13.0 * 0.02 - 0.01;
        rows.push(vec![a, b]);
        targets.push(0.5 * a - 0.25 * b + 0.1 + residual);
        times.push(start().saturating_add(Duration::from_mins(i as i64)));
    }
    TrainingDataset::new(
        name,
        vec!["a".to_string(), "b".to_string()],
        rows,
        targets,
        times,
    )
}

/// Run the promotion tests with the student on a window the teacher scores,
/// and assert the premise that the teacher passed and the student held
/// under attack: a promotion naming a student is refused without it.
fn clear_student(
    registry: &mut ModelRegistry,
    artifact: &qip_ai::serving::ModelArtifact,
    student: &DistilledModel,
    now: Timestamp,
) -> Result<()> {
    use qip_ai::serving::ModelProvider as _;
    let features = registry
        .get(&artifact.reference)
        .ok_or_else(|| Error::not_found("the card to clear"))?
        .features
        .clone();
    let served = InTreeProvider.serve(artifact)?;
    let (mut rows, mut targets, mut times) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..64_usize {
        let row: Vec<f64> = (0..features.len())
            .map(|j| ((i * (j + 3)) as f64 * 0.37).sin())
            .collect();
        targets.push(served.score(&row)?);
        rows.push(row);
        times.push(now.saturating_add(Duration::from_mins(i as i64)));
    }
    let recorded = TrainingDataset::new("student-window", features, rows, targets, times)?;
    let tests = qip_kernel::central::models::run_promotion_tests_with_student(
        &InTreeProvider,
        registry,
        artifact,
        &recorded,
        Some(student),
        now,
    )?;
    assert_eq!(
        tests.gap(&artifact.digest),
        None,
        "premise: the teacher passed its promotion tests on the student's window"
    );
    assert!(
        tests
            .results
            .get(qip_ai::registry::DISTILLED_ADVERSARIAL_TEST)
            .is_some_and(|test| test.passed),
        "premise: the student held under attack"
    );
    Ok(())
}

fn serving_platform() -> Result<Platform> {
    let config = PlatformConfig::default();
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let mut platform = Platform::new_serving(
        config,
        context,
        Telemetry::silent(),
        Universe::new(),
        LimitSet::conservative_default(),
        Box::new(InTreeProvider),
    )?;
    platform.name_model_desk("reflex-distribution-tests/model-desk")?;
    Ok(platform)
}

/// Fit, register, test, trial and promote a real linear fit with its
/// distilled student, through the seams the deep brain uses. Returns the
/// teacher's artifact digest and the student the cells will know it by.
fn promote(platform: &mut Platform, at: Timestamp) -> Result<(String, DistilledModel)> {
    let data = window("reflex-distribution-data", 0, 200)?;
    let spec = TrainingSpec::new(
        MODEL,
        "0.1.0",
        "reflex-distribution-tests",
        data.name(),
        ModelFamily::Linear { ridge: 1e-6 },
    )
    .with_holdout(0.25);
    let teacher: TrainedTeacher = LocalTrainer::new().fit(&spec, &data, start())?;
    let mut registry = ModelRegistry::new();
    let registration = register_fit(
        &mut registry,
        &teacher,
        &SkillPolicy::default(),
        "reflex-distribution-tests",
        start(),
    )?;
    assert!(
        registration.passed,
        "premise: the fit cleared the skill bar"
    );
    let artifact = InTreeProvider::pack(&teacher)?;
    let tests = qip_kernel::central::models::run_promotion_tests(
        &InTreeProvider,
        &mut registry,
        &artifact,
        &window("reflex-distribution-recorded", 200, 260)?,
        start(),
    )?;
    assert_eq!(
        tests.gap(&artifact.digest),
        None,
        "premise: the fit passed its promotion tests"
    );
    for round in 1..=i64::from(qip_ai::registry::MIN_TRIAL_ROUNDS) {
        registry.record_trial_round(
            &registration.reference,
            qip_ai::registry::TrialVenue::Paper,
            "staged by the test",
            start().saturating_add(Duration::from_secs(round)),
        )?;
    }
    let student = DistilledModel::linear(MODEL, 0.1, vec![0.5, -0.25])?;
    clear_student(&mut registry, &artifact, &student, at)?;
    platform.promote_model(&mut registry, &artifact, Some(&student), &[], at)?;
    Ok((artifact.digest, student))
}

/// The payload the API's mesh producer builds for [`CELL`] at `now`.
fn shipped(platform: &mut Platform, now: Timestamp) -> Result<PolicyPayload> {
    let pending =
        qip_api::mesh::pending_policy(platform, [CELL.to_string()].into_iter(), None, now);
    pending
        .payloads
        .into_iter()
        .find(|(cell, _)| cell == CELL)
        .map(|(_, payload)| payload)
        .ok_or_else(|| Error::not_found("the payload for the cell"))
}

/// Sign under the shared policy key, cross the wire as bytes, and verify at
/// the cell: what a cell applies is what it decoded and verified, not the
/// value the centre held.
fn over_the_wire(payload: PolicyPayload, now: Timestamp) -> Result<VerifiedPolicy> {
    let wire = serde_json::to_string(&payload.signed(POLICY_KEY)?)
        .map_err(|error| Error::invalid(format!("serialising the payload: {error}")))?;
    let decoded: PolicyPayload = serde_json::from_str(&wire)
        .map_err(|error| Error::invalid(format!("decoding the payload: {error}")))?;
    VerifiedPolicy::verify(decoded, POLICY_KEY, CELL, now)
}

fn cell() -> Result<Cell> {
    let config = CellConfig::new(CELL, "europe-west2").with_venue(VenueId::new(VENUE));
    let engine = FeatureEngine::new(MarketState::default(), Duration::from_secs(5));
    Cell::new(config, engine)
}

fn grant() -> Result<VerifiedEnvelope> {
    let build = |signature: &str| {
        CapitalEnvelope::new(
            StrategyId::new(STRATEGY),
            CELL,
            dec!("1000"),
            dec!("400"),
            dec!("50000"),
            vec![VenueId::new(VENUE)],
            start(),
            start().saturating_add(Duration::from_secs(7200)),
            "alice@example.com",
            signature,
        )
    };
    let unsigned = build("unsigned")?;
    let signature = sign_payload(ENVELOPE_KEY, &unsigned.signing_payload());
    VerifiedEnvelope::verify(
        build(&signature)?,
        ENVELOPE_KEY,
        CELL,
        start().saturating_add(Duration::from_secs(10)),
    )
}

/// A strategy whose entry evaluates `model` over two declared features, so
/// the compiled plan carries the model inline as `Op::Model`.
fn plan_carrying(model: DistilledModel) -> Result<(CompiledStrategy, Program)> {
    let subject = ObjectId::from_string("obj-ACME");
    let a = FeatureKey::new("a", subject.clone());
    let b = FeatureKey::new("b", subject.clone());
    let condition = Expr::Model {
        model,
        inputs: vec![Expr::feature(a.clone()), Expr::feature(b.clone())],
    }
    .greater_than(Expr::Statistic(0.0));
    let spec = StrategySpec::new(StrategyId::new(STRATEGY), subject, Duration::from_secs(30))
        .with_rule(Rule::new(
            "enter",
            SignalKind::Enter,
            condition,
            Expr::Exact(dec!("1")),
            Expr::Statistic(0.5),
            100,
        ));
    let catalogue =
        FeatureCatalogue::new().declaring([(a, Type::Statistic), (b, Type::Statistic)])?;
    let mut compiler = StrategyCompiler::new(catalogue);
    let compiled = compiler.compile(&spec)?;
    let program = compiler.into_program();
    assert!(
        program
            .nodes()
            .iter()
            .any(|node| matches!(&node.op, qip_strategy::program::Op::Model { .. })),
        "premise: the compiled plan carries the model inline"
    );
    Ok((compiled, program))
}

/// The whole chain on a shared-key cell: before the promotion the API ships
/// the slot unproduced and a cell that applied that payload refuses the
/// plan; after it, the payload names the distillate, the cell installs the
/// plan carrying it, and the same cell state refuses other weights under
/// the promoted name and the promoted weights under another name.
///
/// Mutations, each restored and compared identical: (1) in qip-api
/// `mesh.rs`, ship `payload.trained_models` unproduced — the cell holds no
/// manifest and the install after promotion fails; (2) in `Cell::
/// check_models_promoted`, skip the name-and-digest comparison — the
/// other-weights plan installs and its refusal assertion fails; (3) in the
/// same function, `continue` where no manifest is held — the plan installs
/// before any promotion and the first refusal assertion fails; (4) in
/// `Platform::model_manifest_targeted`, name the artifact's digest instead
/// of the student's — the cell refuses the promoted plan.
#[test]
fn a_promoted_distillate_the_api_ships_is_installed_by_a_cell_and_a_model_the_manifest_does_not_name_is_refused()
-> Result<()> {
    let mut platform = serving_platform()?;
    let before = start().saturating_add(Duration::from_mins(30));
    let promoted_at = start().saturating_add(Duration::from_hours(1));
    let after = promoted_at.saturating_add(Duration::from_mins(1));
    let student = DistilledModel::linear(MODEL, 0.1, vec![0.5, -0.25])?;

    // Before any promotion: the slot ships unproduced, and a cell that
    // verified and applied that payload holds no manifest and refuses a
    // plan carrying a model.
    let unpromoted = shipped(&mut platform, before)?;
    assert_eq!(unpromoted.trained_models, Slot::unproduced());
    let mut early = cell()?;
    early.apply_policy(over_the_wire(unpromoted, before)?, before)?;
    assert!(early.trained_models().is_none());
    let (strategy, program) = plan_carrying(student.clone())?;
    let refused = early
        .deploy(strategy, program, grant()?)
        .expect_err("a cell holding no manifest installed a plan carrying a model");
    assert!(
        refused.message().contains("holds no model manifest"),
        "{}",
        refused.message()
    );
    assert!(early.deployed_strategies().is_empty());

    // The promotion, then the payload the API ships next.
    let (artifact, promoted) = promote(&mut platform, promoted_at)?;
    assert_eq!(
        promoted.digest(),
        student.digest(),
        "premise: the plan carries the weights that were promoted"
    );
    assert_ne!(
        promoted.digest(),
        artifact,
        "premise: the cell's digest is not the artifact's"
    );
    let payload = shipped(&mut platform, after)?;
    let manifest = payload
        .trained_models
        .value()
        .ok_or_else(|| Error::invalid("the slot shipped unproduced after a promotion"))?;
    assert_eq!(manifest.models.len(), 1, "{:?}", manifest.models);
    assert_eq!(
        manifest.models.get(MODEL),
        Some(&qip_contracts::policy::ModelManifest::digest_of(
            &student.digest()
        ))
    );

    // The cell: verified, applied, and the plan carrying the model installed.
    let mut cell = cell()?;
    cell.apply_policy(over_the_wire(payload, after)?, after)?;
    assert_eq!(
        cell.trained_models()
            .and_then(|held| held.models.get(MODEL)),
        Some(&qip_contracts::policy::ModelManifest::digest_of(
            &student.digest()
        )),
        "premise: the cell holds the manifest the API shipped"
    );
    let (strategy, program) = plan_carrying(student.clone())?;
    cell.deploy(strategy, program, grant()?)?;
    assert_eq!(cell.deployed_strategies(), vec![STRATEGY]);

    // Absent from the manifest, two ways, each at a cell holding the same
    // applied manifest: other weights under the promoted name, and the
    // promoted weights under a name nobody promoted.
    let other_weights = DistilledModel::linear(MODEL, 0.1, vec![0.9, -0.25])?;
    let other_name = DistilledModel::linear("nobody-promoted-this", 0.1, vec![0.5, -0.25])?;
    for (case, model) in [
        ("other weights under the promoted name", other_weights),
        ("the promoted weights under another name", other_name),
    ] {
        assert_ne!(
            manifest_entry(&cell, model.name()),
            Some(qip_contracts::policy::ModelManifest::digest_of(
                &model.digest()
            )),
            "premise: {case} is absent from the manifest"
        );
        let mut fresh = self::cell()?;
        let payload = shipped(&mut platform, after)?;
        fresh.apply_policy(over_the_wire(payload, after)?, after)?;
        let (strategy, program) = plan_carrying(model)?;
        let refused = fresh
            .deploy(strategy, program, grant()?)
            .expect_err("a model the manifest does not name was installed");
        assert!(
            refused
                .message()
                .contains("the manifest this cell holds does not name it"),
            "{case}: refused for an unrelated reason: {}",
            refused.message()
        );
        assert!(fresh.deployed_strategies().is_empty(), "{case}");
    }
    Ok(())
}

fn manifest_entry(cell: &Cell, name: &str) -> Option<String> {
    cell.trained_models()
        .and_then(|manifest| manifest.models.get(name).cloned())
}

/// The same chain under a trust bundle, which is what a deployed node holds
/// (ADR 0110, Amendment 1): the payload the API ships after a promotion
/// names the distillate with no release pack, and a bundle cell refuses the
/// whole payload; once the kernel has admitted the model's two-person
/// release, the payload carries the pack, the bundle cell verifies it and
/// installs the plan.
///
/// Mutation: delete the `check_releases` call in
/// `VerifiedPolicy::verify_with` (qip-edge `policy.rs`) — the pack-less
/// payload is admitted and the refusal assertion fails.
#[test]
fn a_bundle_cell_installs_the_shipped_distillate_only_once_its_two_person_release_is_admitted()
-> Result<()> {
    let policy = LocalSigner::generate(ArtefactClass::Policy, "test/policy/1")?;
    let model_pack = LocalSigner::generate(ArtefactClass::ModelPack, "test/model-pack/1")?;
    let bundle = || -> Result<BundleVerifier> {
        let entries = [&policy, &model_pack]
            .into_iter()
            .map(|signer| TrustedKey {
                class: signer.class(),
                key_version: signer.key_version().to_string(),
                public_key: signer.public_key_hex(),
                not_after: Timestamp::from_secs(4_000_000_000),
            })
            .collect();
        Ok(BundleVerifier::new(TrustBundle::new(
            entries,
            BTreeSet::new(),
        )?))
    };
    let mut platform = serving_platform()?;
    let promoted_at = start().saturating_add(Duration::from_hours(1));
    let after = promoted_at.saturating_add(Duration::from_mins(1));
    let (artifact, student) = promote(&mut platform, promoted_at)?;

    // No release admitted: the API's payload names the model with no pack.
    let bare = shipped(&mut platform, after)?;
    let named = bare
        .trained_models
        .value()
        .ok_or_else(|| Error::invalid("the slot shipped unproduced after a promotion"))?;
    assert_eq!(
        named.models.get(MODEL),
        Some(&qip_contracts::policy::ModelManifest::digest_of(
            &student.digest()
        ))
    );
    assert!(
        named.packs.is_empty(),
        "premise: no release pack was admitted, so none is shipped"
    );
    let refused = VerifiedPolicy::verify_with(
        bare.signed_by(&policy)?,
        &TrustRoot::bundle(bundle()?),
        CELL,
        after,
    )
    .expect_err("a bundle cell admitted a model with no release pack");
    assert!(
        refused.message().contains("carries no release pack"),
        "{}",
        refused.message()
    );

    // The two-person release, admitted by the kernel under the same bundle.
    let release = ModelPack {
        artifact_digest: artifact,
        signature: String::new(),
        features: vec!["a".to_string(), "b".to_string()],
        calibration: 0.9,
        allowed_universes: BTreeSet::from(["XLON:ACME".to_string()]),
        budget_microseconds: 50,
        expires_at: 1_900_000_000,
        rollback_parent: String::new(),
        publication: Publication {
            author: "author@example.com".to_string(),
            approver: "approver@example.com".to_string(),
            approved_at: promoted_at,
        },
        provenance: None,
        inline_model: Some(InlineModel {
            name: student.name().to_string(),
            digest: student.digest(),
        }),
    }
    .signed_by(&model_pack)?;
    assert_eq!(
        platform.admit_model_packs(vec![release], &bundle()?, after)?,
        1
    );
    let released = shipped(&mut platform, after)?;
    assert!(
        released
            .trained_models
            .value()
            .is_some_and(|manifest| manifest.packs.contains_key(MODEL)),
        "the API's payload does not carry the admitted release"
    );
    let verified = VerifiedPolicy::verify_with(
        released.signed_by(&policy)?,
        &TrustRoot::bundle(bundle()?),
        CELL,
        after,
    )?;
    let mut cell = cell()?;
    cell.apply_policy(verified, after)?;
    let (strategy, program) = plan_carrying(student)?;
    cell.deploy(strategy, program, grant()?)?;
    assert_eq!(cell.deployed_strategies(), vec![STRATEGY]);
    Ok(())
}
