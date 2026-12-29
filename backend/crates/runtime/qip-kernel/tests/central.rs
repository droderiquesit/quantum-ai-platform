//! Tests for the central plane.
//!
//! Almost every test here tries to get a cell to hold capital it has not
//! earned: skip the dual approval, ship a bundle for a strategy still in
//! shadow, edit a grant after it was signed, or keep issuing against a
//! strategy an automatic trigger has already pushed down. The rest are about
//! the things a distributed platform can get wrong that a single process
//! cannot — three cells accumulating one name between them, and one cell's
//! books not agreeing with its venue.
//!
//! One test says how nearly additive the module is: the same cycle, stage for
//! stage, on a platform whose central plane has been used and one whose has
//! not — with a small enumerated set of exceptions, each written out in that
//! test as a substitution so the assertion stays an equality rather than being
//! excused by comparing less.
//!
//! **No count is given here, because this sentence said "one exception" while
//! the test carried two.** ADR 0064's family review was the first; ADR 0066's
//! cadence added a second on 2026-09-14 and this line was not amended; §49.1's
//! objective reader added a third on 2026-09-19. The exceptions are the
//! substitutions in
//! `attaching_the_central_plane_changes_no_stage_but_the_family_review_the_learn_stage_now_runs`
//! and reading them is the only way to know how many there are.

// The workspace denies `panic_in_result_fn` for production code, where an
// assertion that aborts a `Result`-returning function is a bug. In a test the
// assertion is the deliverable, and `?` is what keeps the setup readable.
#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_capital::allocation::{Allocation, AllocationPlan, StrategyProposal};
use qip_capital::capacity::CapacityModel;
use qip_capital::envelope::{EnvelopeIssuer, EnvelopeTerms, MAXIMUM_ENVELOPE_VALIDITY};
use qip_capital::exposure::CellPosition;
use qip_compliance::approval::{ApprovalChain, CapitalRequest, OperatorCredential};
use qip_compliance::incident::HaltScope;
use qip_compliance::signing::SigningKey;
use qip_contracts::feature::FeatureKey;
use qip_contracts::gate::GateStage;
use qip_contracts::governance::{Approval, Control};
use qip_contracts::signal::{SignalKind, StrategyId};
use qip_contracts::venue::{VenueClass, VenueId};
use qip_contracts::{CapitalEnvelope, Utilisation};
use qip_core::error::Result;
use qip_core::rng::{Rng, Xoshiro256};
use qip_core::time::{Duration, Timestamp};
use qip_core::{Context, Currency, Decimal, ObjectId, dec};
use qip_financial::asset_class::{InstrumentType, Sector};
use qip_financial::costs::{LiquidityProfile, TransactionCostModel};
use qip_financial::extensions::{Extension, PrivateAssetDetails};
use qip_financial::object::FinancialObject;
use qip_financial::quality::{DataQuality, Provenance as DataProvenance};
use qip_financial::universe::Universe;
use qip_kernel::central::darkness::{RegionSpokeAgain, RegionWentDark};
use qip_kernel::central::{
    ArbitragePolicy, BreakOrigin, CellOutcome, CellReport, CentralConfig, CentralPlane,
    DispositionInstruction, DispositionOutcome, DispositionRefused, IssuedCapital, LearningVerdict,
    ReconciliationBreak, RetirementDisposition, StrategyCandidate, StrategyDna, WhitelistIssue,
    WhitelistOutcome, WhitelistedMarket, WhitelistedVenue, capital_subject,
};
use qip_kernel::central::{HorizonArming, HorizonClaim, HorizonPolicy};
use qip_kernel::central::{ManifestDecision, RegionMembership, RegionShare, RegionTransition};
use qip_kernel::config::PlatformConfig;
use qip_kernel::cycle::Stage;
use qip_kernel::platform::Platform;
use qip_lifecycle::evidence::{
    CrossValidationRun, DatasetManifest, FeatureTiming, HoldoutEvidence, KillCondition,
    LeakageAudit, PaperEvidence, PilotEvidence, ScaledEvidence, ShadowDecision, ShadowEvidence,
    StrategyEvidence,
};
use qip_lifecycle::ledger::MAX_LIVE_STRATEGIES;
use qip_lifecycle::trials::StrategyFamily;
use qip_market::bar::{Bar, Interval};
use qip_market_ingestion::adapter::SensedRecord;
use qip_observability::Telemetry;
use qip_observability::metrics::{labels, names};
use qip_optimization_engine::horizons::Horizon;
use qip_risk::limits::{Limit, LimitKind, LimitSet};
use qip_simulation_engine::validation::PurgedSplit;
use qip_strategy::catalogue::FeatureCatalogue;
use qip_strategy::compile::{CompiledStrategy, StrategyCompiler};
use qip_strategy::ir::{Expr, Rule, StrategySpec, Type};
use qip_strategy::program::Program;
use std::collections::BTreeMap;

/// R12-MODEL-4021: `ModelRegistry::register` refuses a card at `Production`
/// that the registry never admitted, because a card is plain data whose
/// stage anyone can write. These tests start from a model already in
/// production, which in a running process means a promotion the log
/// recorded; they stage that as the restart path does, readmitting the card
/// on the log's admission (tests may mint one; production may not). A card
/// below production is registered as it is.
trait AdmitForTest {
    fn admit_for_test(&mut self, card: qip_ai::registry::ModelCard) -> qip_core::error::Result<()>;
}

impl AdmitForTest for qip_ai::registry::ModelRegistry {
    fn admit_for_test(
        &mut self,
        mut card: qip_ai::registry::ModelCard,
    ) -> qip_core::error::Result<()> {
        if card.stage != qip_ai::registry::ModelStage::Production {
            return self.register(card);
        }
        let digest = card
            .artifact_digest
            .get_or_insert_with(|| "0".repeat(64))
            .clone();
        let admission = qip_ai::registry::JournaledAdmission::minted_from_the_promotion_log(
            &card.reference(),
            &digest,
        );
        self.readmit_on_journaled_admission(card, admission)
    }
}

/// The liquidity every fixture in this file states, because nothing states it
/// for them any more.
///
/// [`qip_financial::costs::LiquidityProfile`] has no `Default`: the one it had
/// asserted a 10bp quote and a one-session exit for any instrument at all, and
/// `MinLiquidity` and `MaxDaysToLiquidate` — controls whose job is to veto
/// trading — read exactly those two figures. A fixture may state its own
/// premise; it may not inherit one nobody wrote down. A liquid listed name on
/// five million units a day, quoted at three basis points.
fn fixture_liquidity() -> qip_financial::costs::LiquidityProfile {
    qip_financial::costs::LiquidityProfile::listed(qip_core::Decimal::from_int(5_000_000), 3.0)
}

// --- the instants and identities every test shares ---------------------------

fn start() -> Timestamp {
    Timestamp::from_secs(1_760_000_000)
}

/// Ninety days of pilot plus a month, so the scaled gate's duration bar is met
/// without every test having to say so.
fn scaled_at() -> Timestamp {
    start().saturating_add(Duration::from_days(120))
}

const CELL: &str = "cell-lon-1";
const VENUE: &str = "XNYS";
const INSTRUMENT: &str = "AAA";

fn strategy() -> StrategyId {
    StrategyId::new("central-momentum")
}

fn venue() -> VenueId {
    VenueId::new(VENUE)
}

// --- compiled strategies -----------------------------------------------------

/// A one-rule strategy and the arena it points into.
///
/// Compiled rather than hand-built: the thing the centre ships has to be the
/// thing the compiler produced, and a hand-built program would prove nothing
/// about that.
fn compile(id: &str) -> Result<(CompiledStrategy, Program)> {
    let subject = ObjectId::from_string(format!("obj-{id}"));
    let pressure = FeatureKey::new("book_pressure", subject.clone()).with("levels", 5);
    let mut catalogue = FeatureCatalogue::new();
    catalogue.declare(pressure.clone(), Type::Statistic)?;

    let spec = StrategySpec::new(StrategyId::new(id), subject, Duration::from_millis(250))
        .with_rule(Rule::new(
            "enter",
            SignalKind::Enter,
            Expr::feature(pressure).greater_than(Expr::Statistic(0.4)),
            Expr::Exact(Decimal::from_int(100)),
            Expr::Statistic(0.62),
            500,
        ));

    let mut compiler = StrategyCompiler::new(catalogue);
    let compiled = compiler.compile(&spec)?;
    Ok((compiled, compiler.into_program()))
}

// --- evidence that passes every gate ----------------------------------------

/// Returns with a genuine positive drift, drawn from a seeded stream so every
/// run of this suite sees the same numbers.
fn good_returns(seed: u64, n: usize, drift: f64) -> Vec<f64> {
    let mut rng = Xoshiro256::seeded(seed);
    (0..n)
        .map(|_| {
            let u = rng.next_f64() + rng.next_f64() - 1.0;
            drift + u * 0.01
        })
        .collect()
}

fn clean_leakage_audit() -> LeakageAudit {
    LeakageAudit {
        timings: (0..8)
            .map(|i| FeatureTiming {
                feature: format!("feature-{i}"),
                known_at: start(),
                used_at: start().saturating_add(Duration::from_hours(1)),
            })
            .collect(),
        restated_without_snapshots: Vec::new(),
    }
}

/// A cross-validation run whose reported purge and embargo counts are the ones
/// a real `PurgedSplit` produces, so the holdout gate's reconstruction agrees.
fn honest_cross_validation(observations: usize) -> Result<CrossValidationRun> {
    let (folds, label_horizon, embargo) = (5, 10, 5);
    let splits = PurgedSplit::new(folds, label_horizon, embargo)?.split(observations)?;
    Ok(CrossValidationRun {
        folds,
        label_horizon,
        embargo,
        observations,
        purged: splits.iter().map(|s| s.purged).sum(),
        embargoed: splits.iter().map(|s| s.embargoed).sum(),
    })
}

fn strong_holdout() -> Result<HoldoutEvidence> {
    let observations = 400;
    Ok(HoldoutEvidence {
        holdout_returns: good_returns(1, observations, 0.0018),
        in_sample_folds: (0..5).map(|f| good_returns(10 + f, 80, 0.0020)).collect(),
        out_of_sample_folds: (0..5).map(|f| good_returns(20 + f, 80, 0.0018)).collect(),
        trials: 12,
        periods_per_year: 252.0,
        cross_validation: honest_cross_validation(observations)?,
        leakage: clean_leakage_audit(),
    })
}

fn strong_paper() -> PaperEvidence {
    PaperEvidence {
        against_live_data: true,
        assumed_cost_bps: 8.0,
        realised_cost_bps: (0..400).map(|i| 7.0 + f64::from(i % 5) * 0.2).collect(),
        peak_participation: 0.04,
        modelled_participation_limit: 0.10,
        unfillable_orders: 4,
        filled_orders: 400,
    }
}

fn strong_shadow() -> ShadowEvidence {
    ShadowEvidence {
        decisions: (0..400)
            .map(|i| ShadowDecision {
                at: start().saturating_add(Duration::from_mins(i)),
                object_id: ObjectId::from_string(format!("obj-{}", i % 20)),
                live: SignalKind::Enter,
                predicted: SignalKind::Enter,
                live_quantity: dec!("100"),
                predicted_quantity: dec!("100"),
            })
            .collect(),
        orders_reached_a_venue: false,
        decision_latency_p99: Duration::from_millis(40),
    }
}

fn dual_approval(subject: &str, at: Timestamp, rationale: &str) -> Result<Approval> {
    Approval::new(subject, "alice.chen", at, rationale)?.countersigned_by("bram.oduya")
}

/// The bound the pilot gate reads. Not the grant a cell enforces: that one is
/// issued by the central plane and signed per `qip-capital`.
fn proposed_envelope(id: &StrategyId, cell: &str, now: Timestamp) -> Result<CapitalEnvelope> {
    CapitalEnvelope::new(
        id.clone(),
        cell,
        dec!("250000"),
        dec!("250000"),
        dec!("250000"),
        vec![venue()],
        now,
        now.saturating_add(Duration::from_days(14)),
        "alice.chen",
        "proposed-not-issued",
    )
}

fn strong_pilot(id: &StrategyId, cell: &str, now: Timestamp) -> Result<PilotEvidence> {
    Ok(PilotEvidence {
        approval: Some(dual_approval(
            &format!("{id} pilot"),
            now,
            "shadow agreement held at 100% over 400 decisions",
        )?),
        envelope: Some(proposed_envelope(id, cell, now)?),
        kill_conditions: vec![
            KillCondition::RealisedLoss(dec!("25000")),
            KillCondition::Drawdown(0.08),
            KillCondition::ConsecutiveLosingDays(5),
        ],
    })
}

fn strong_scaled(
    id: &StrategyId,
    pilot_start: Timestamp,
    now: Timestamp,
) -> Result<ScaledEvidence> {
    Ok(ScaledEvidence {
        pilot_returns: good_returns(99, 120, 0.0030),
        pilot_started_at: pilot_start,
        pilot_utilisation: Utilisation {
            gross_committed: dec!("180000"),
            realised_loss: dec!("0"),
            orders_sent: 5_400,
        },
        proposed_notional: dec!("1000000"),
        modelled_capacity: dec!("4000000"),
        pilot_approval: Some(dual_approval(
            &format!("{id} pilot"),
            pilot_start,
            "shadow agreement held at 100% over 400 decisions",
        )?),
        scaling_approval: Some(dual_approval(
            &format!("{id} scaling"),
            now,
            "ninety days at pilot returned a 0.7 Sharpe inside a quarter of capacity",
        )?),
    })
}

/// A manifest wide enough for every hand-built holdout in this suite: the
/// gate checks the series and its folds fit inside the bars it names.
fn fixture_manifest() -> Result<DatasetManifest> {
    DatasetManifest::new(
        "obj-AAA",
        VENUE,
        2_000,
        start().saturating_sub(Duration::from_days(2_000)),
        start(),
        qip_core::sha256_hex(b"fixture bars"),
    )
}

fn full_evidence(id: &StrategyId, cell: &str) -> Result<StrategyEvidence> {
    Ok(StrategyEvidence::new()
        .with_holdout(strong_holdout()?)
        .with_simulation(fixture_manifest()?)
        .with_paper(strong_paper())
        .with_shadow(strong_shadow())
        .with_pilot(strong_pilot(id, cell, start())?)
        .with_scaled(strong_scaled(id, start(), scaled_at())?))
}

// --- assembling a plane ------------------------------------------------------

fn plane() -> Result<CentralPlane> {
    CentralPlane::new(&[7u8; 32], CentralConfig::default())
}

fn credentials(at: Timestamp) -> Result<Vec<OperatorCredential>> {
    Ok(vec![
        OperatorCredential::verified("alice.chen", "webauthn", at)?,
        OperatorCredential::verified("bram.oduya", "webauthn", at)?,
    ])
}

fn proposal(id: &StrategyId, cell: &str) -> Result<StrategyProposal> {
    Ok(StrategyProposal {
        strategy: id.clone(),
        cell: cell.to_string(),
        venue: venue(),
        expected_sharpe: 1.8,
        sharpe_standard_error: 0.05,
        capacity: CapacityModel::new(
            LiquidityProfile::listed(Decimal::from_int(5_000_000), 4.0),
            TransactionCostModel::listed(4.0),
            45.0,
            dec!("100"),
            0.5,
        )?,
        capacity_uncertainty: 0.2,
    })
}

/// Register a candidate with evidence that passes every gate.
fn register(plane: &mut CentralPlane, id: &StrategyId, cell: &str) -> Result<()> {
    register_in_family(plane, id, cell, "central-tests")
}

fn register_in_family(
    plane: &mut CentralPlane,
    id: &StrategyId,
    cell: &str,
    family: &str,
) -> Result<()> {
    let (compiled, program) = compile(id.as_str())?;
    let candidate = StrategyCandidate::new(
        compiled,
        program,
        StrategyFamily::new(family)?,
        cell,
        venue(),
        start(),
    )?
    .with_evidence(full_evidence(id, cell)?)
    .with_model("microprice-distilled@3")
    .with_evidence_artifacts(vec![
        format!("sha256:holdout-{id}"),
        format!("sha256:shadow-{id}"),
    ]);
    plane.factory_mut().register(candidate)?;
    plane.set_proposal(proposal(id, cell)?);
    Ok(())
}

/// [`register_in_family`] for a sweep that declares the alpha family it
/// harvests: the declaration the compliance register judges a promotion by
/// (R12-GOV-6116), apart from the sweep's minted name.
fn register_declaring(
    plane: &mut CentralPlane,
    id: &StrategyId,
    cell: &str,
    sweep: &str,
    alpha: qip_kernel::central::factory::AlphaFamily,
) -> Result<()> {
    let (compiled, program) = compile(id.as_str())?;
    let candidate = StrategyCandidate::new(
        compiled,
        program,
        StrategyFamily::new(sweep)?,
        cell,
        venue(),
        start(),
    )?
    .with_alpha_family(alpha)
    .with_evidence(full_evidence(id, cell)?)
    .with_model("microprice-distilled@3")
    .with_evidence_artifacts(vec![
        format!("sha256:holdout-{id}"),
        format!("sha256:shadow-{id}"),
    ]);
    plane.factory_mut().register(candidate)?;
    plane.set_proposal(proposal(id, cell)?);
    Ok(())
}

/// Walk a registered candidate up to a rung, collecting a dual approval where
/// the rung demands one.
fn walk_to(plane: &mut CentralPlane, id: &StrategyId, target: GateStage) -> Result<()> {
    for (rung, at) in [
        (GateStage::Holdout, start()),
        (GateStage::Paper, start()),
        (GateStage::Shadow, start()),
        (GateStage::Pilot, start()),
        (GateStage::Scaled, scaled_at()),
    ] {
        let approval = if rung.requires_human_approval() {
            Some(dual_approval(
                id.as_str(),
                at,
                "every gate check passed with the evidence attached",
            )?)
        } else {
            None
        };
        plane
            .factory_mut()
            .promote(id, approval, "the gate passed", at)?;
        if rung == target {
            return Ok(());
        }
    }
    Ok(())
}

/// Issue a grant the way a deployment would: an approval naming the request's
/// own subject, two fresh credentials, and a requester who is neither approver.
fn issue(
    plane: &mut CentralPlane,
    id: &StrategyId,
    cell: &str,
    now: Timestamp,
) -> Result<IssuedCapital> {
    let approval = dual_approval(
        &capital_subject(id, cell),
        now,
        "the pilot gate passed and the allocator sized it inside the budget",
    )?;
    plane.issue(id, "research.desk", &approval, &credentials(now)?, 0.0, now)
}

// --- the tests ---------------------------------------------------------------

#[test]
fn a_candidate_with_perfect_evidence_but_no_dual_approval_never_yields_an_envelope() -> Result<()> {
    let mut plane = plane()?;
    let id = strategy();
    register(&mut plane, &id, CELL)?;
    walk_to(&mut plane, &id, GateStage::Shadow)?;
    assert_eq!(plane.factory().stage_of(&id), GateStage::Shadow);

    // No approval at all.
    let unapproved = plane
        .factory_mut()
        .promote(&id, None, "the evidence speaks for itself", start())
        .unwrap_err();
    assert!(
        unapproved.message().contains("recorded human approval"),
        "a promotion to pilot without an approval should say so: {}",
        unapproved.message()
    );

    // One name, which is one short.
    let alone = Approval::new(
        id.as_str(),
        "alice.chen",
        start(),
        "I have reviewed the shadow run myself",
    )?;
    let single = plane
        .factory_mut()
        .promote(&id, Some(alone), "one reviewer is enough", start())
        .unwrap_err();
    assert!(
        single.message().contains("two approvers"),
        "a single approver should be named as the problem: {}",
        single.message()
    );

    // The strategy has not moved, so no envelope can be issued for it however
    // willing the approvers of the *grant* are.
    assert_eq!(plane.factory().stage_of(&id), GateStage::Shadow);
    let refused = issue(&mut plane, &id, CELL, start()).unwrap_err();
    assert!(
        refused.message().contains("holds no capital"),
        "issuance should refuse on the stage, not on the paperwork: {}",
        refused.message()
    );
    assert!(plane.envelope(CELL, &id).is_none());
    Ok(())
}

#[test]
fn a_dna_cannot_be_sealed_for_a_strategy_that_is_still_in_shadow() -> Result<()> {
    let mut plane = plane()?;
    let id = strategy();
    register(&mut plane, &id, CELL)?;
    walk_to(&mut plane, &id, GateStage::Shadow)?;

    // Build a genuinely approved grant outside the plane, so the only thing
    // wrong with the DNA is the rung the strategy stands on.
    let (key, envelope, approved) = approved_grant_outside_the_plane(&id, CELL, start())?;
    let candidate = plane
        .factory()
        .candidate(&id)
        .ok_or_else(|| qip_core::Error::not_found("the candidate was registered"))?;

    let refused = StrategyDna::seal(
        candidate,
        GateStage::Shadow,
        &approved,
        &envelope,
        &key,
        "central-plane",
        start(),
    )
    .unwrap_err();
    assert!(
        refused.message().contains("shadow") && refused.message().contains("holds no capital"),
        "the refusal should name the rung: {}",
        refused.message()
    );

    // The same call at a capital-holding rung succeeds, so the refusal above is
    // about the stage and not about the setup.
    let sealed = StrategyDna::seal(
        candidate,
        GateStage::Pilot,
        &approved,
        &envelope,
        &key,
        "central-plane",
        start(),
    )?;
    assert_eq!(sealed.stage(), GateStage::Pilot);
    sealed.verify(&key, start())?;
    Ok(())
}

#[test]
fn a_tampered_dna_fails_verification_naming_the_section_that_changed() -> Result<()> {
    let mut plane = plane()?;
    let id = strategy();
    register(&mut plane, &id, CELL)?;
    walk_to(&mut plane, &id, GateStage::Pilot)?;
    let issued = issue(&mut plane, &id, CELL, start())?;
    let dna = plane.ship(&issued, "central-plane", start())?;
    plane.verify_dna(&dna, start())?;

    // Widen the grant after it was signed, exactly as a compromised transport
    // would. The bundle still parses; that is the point.
    let mut wire: serde_json::Value = serde_json::from_str(&serde_json::to_string(&dna)?)?;
    wire["payload"]["envelope"]["gross_limit"] = serde_json::json!("999999999.000000000");
    let tampered: StrategyDna = serde_json::from_value(wire)?;
    assert_ne!(
        tampered.envelope().gross_limit(),
        dna.envelope().gross_limit(),
        "the tamper did not take"
    );

    let refused = plane.verify_dna(&tampered, start()).unwrap_err();
    assert!(
        refused.message().contains("`envelope` section"),
        "verification should name the section that changed: {}",
        refused.message()
    );

    // Editing the section digest to match hides which part changed and no
    // more: the provenance covers the whole payload.
    let mut wire: serde_json::Value = serde_json::from_str(&serde_json::to_string(&tampered)?)?;
    let repaired = qip_core::sha256_hex(&serde_json::to_vec(&tampered.envelope())?);
    wire["payload"]["section_digests"]["envelope"] = serde_json::json!(repaired);
    let doubly_tampered: StrategyDna = serde_json::from_value(wire)?;
    let refused = plane.verify_dna(&doubly_tampered, start()).unwrap_err();
    assert!(
        refused.message().contains("provenance records"),
        "the whole-payload digest should catch a repaired section: {}",
        refused.message()
    );
    Ok(())
}

#[test]
fn an_issued_envelope_is_sized_inside_the_allocators_budget_and_expires() -> Result<()> {
    let mut plane = plane()?;
    let id = strategy();
    register(&mut plane, &id, CELL)?;
    walk_to(&mut plane, &id, GateStage::Pilot)?;

    let plan = plane.allocate(0.0, start())?;
    assert!(
        plan.is_within_budget(),
        "the allocator over-committed: {} against {}",
        plan.allocated(),
        plan.budget
    );

    let issued = issue(&mut plane, &id, CELL, start())?;
    let envelope = issued.envelope();
    assert!(envelope.gross_limit().is_positive());
    assert!(
        envelope.gross_limit() <= plan.budget,
        "the grant of {} exceeds the {} budget it was sized against",
        envelope.gross_limit(),
        plan.budget
    );
    assert!(
        envelope.gross_limit() <= plane.config().per_strategy,
        "the per-strategy limit did not bind"
    );

    // Every envelope expires, and the ceiling is hours: that is the only
    // backstop against a cell nobody can reach.
    let life = envelope.expires_at().since(start());
    assert_eq!(life, plane.config().envelope_validity);
    assert!(life <= MAXIMUM_ENVELOPE_VALIDITY);
    assert!(envelope.is_live(start()));
    assert!(
        !envelope.is_live(envelope.expires_at()),
        "an envelope that is still live at its own expiry bounds nothing"
    );

    // The governance record and the cell's bound describe the same grant.
    assert_eq!(
        issued.approved().envelope().signing_payload(),
        envelope.signing_payload()
    );
    assert_eq!(
        issued.approved().approvers(),
        vec!["alice.chen", "bram.oduya"]
    );
    Ok(())
}

#[test]
fn three_cells_holding_one_name_produce_a_concentration_recall() -> Result<()> {
    let mut plane = plane()?;
    let cells = ["cell-lon-1", "cell-nyc-1", "cell-sin-1"];
    let ids: Vec<StrategyId> = cells
        .iter()
        .map(|cell| StrategyId::new(format!("momentum-{cell}")))
        .collect();

    for (id, cell) in ids.iter().zip(cells) {
        register(&mut plane, id, cell)?;
        walk_to(&mut plane, id, GateStage::Pilot)?;
        issue(&mut plane, id, cell, start())?;
    }

    let mut switch = qip_risk_engine::autonomy::AutonomyController::new();
    let mut last = None;
    for (id, cell) in ids.iter().zip(cells) {
        let report = CellReport::new(cell, start()).with_positions(vec![position(
            cell,
            id,
            INSTRUMENT,
            dec!("1000"),
        )]);
        last = Some(plane.ingest(&halt_gate(), report, switch.kill_switch_mut(), start())?);
    }

    let ingestion =
        last.ok_or_else(|| qip_core::Error::not_found("three reports were ingested"))?;
    let crowded = &ingestion.crowded;
    assert_eq!(
        crowded.len(),
        1,
        "one name is held by all three cells: {crowded:?}"
    );
    assert_eq!(crowded[0].instrument, INSTRUMENT);
    assert_eq!(crowded[0].cells.len(), 3);

    assert!(
        ingestion
            .concentrations
            .iter()
            .any(|finding| finding.axis == "instrument" && finding.bucket == INSTRUMENT),
        "the whole book in one name should breach the instrument limit: {:?}",
        ingestion.concentrations
    );
    assert_eq!(
        ingestion.recalls.len(),
        3,
        "every cell holding the crowded name should be recalled: {:?}",
        ingestion.recalls
    );
    for order in &ingestion.recalls {
        assert!(cells.contains(&order.cell.as_str()));
        // A recall is a request; the grant's own expiry is what actually
        // bounds an unreachable cell.
        assert_eq!(
            order.backstop_expiry,
            order
                .issued_at
                .saturating_add(plane.config().envelope_validity)
        );
        assert!(order.unbounded_window(start()) > Duration::ZERO);
    }
    assert!(plane.recalls().outstanding(start()).len() == 3);
    Ok(())
}

#[test]
fn a_reconciliation_break_halts_that_cell_and_only_that_cell() -> Result<()> {
    let mut platform = platform()?;
    let id = strategy();

    let clean = CellReport::new("cell-nyc-1", start()).with_positions(vec![position(
        "cell-nyc-1",
        &id,
        INSTRUMENT,
        dec!("10"),
    )]);
    let quiet = platform.ingest_cell_report(clean, start())?;
    assert!(quiet.halted.is_none());

    let broken = CellReport::new(CELL, start())
        .with_positions(vec![position(CELL, &id, INSTRUMENT, dec!("10"))])
        .with_break(ReconciliationBreak {
            instrument: INSTRUMENT.to_string(),
            cell_quantity: dec!("10"),
            external_quantity: dec!("4"),
            detail: "six lots the venue has no record of".to_string(),
            origin: BreakOrigin::Book,
        });
    let ingestion = platform.ingest_cell_report(broken, start())?;

    assert_eq!(ingestion.halted, Some(HaltScope::Cell(CELL.to_string())));
    let switch = platform.autonomy().kill_switch();
    assert!(
        switch.is_halted(CELL),
        "the reporting cell should be halted"
    );
    assert!(
        !switch.is_halted("cell-nyc-1"),
        "a cell whose book reconciles should keep trading"
    );
    assert!(
        !switch.is_globally_tripped(),
        "one cell's bookkeeping failure is not the platform's outage"
    );
    assert!(!platform.central().may_act(id.as_str(), CELL));
    assert!(platform.central().may_act(id.as_str(), "cell-nyc-1"));
    Ok(())
}

/// A reconciliation break tripped a scoped kill switch and raised an incident
/// and wrote no series, so the highest-consequence thing the central plane does
/// was the one thing no operator could chart. The break is counted by its
/// direction and the halt by its cause; neither the cell nor the instrument is
/// a label, because both are dimensions that grow.
///
/// One asymmetric break at a time, and the mirror only after the first has
/// been asserted on its own. An earlier version ingested both directions in
/// one report and asserted `over == 1 && under == 1`, which is also what a
/// swapped sign produces: anyone "correcting" `difference()` to
/// `external - cell` would have inverted every dashboard and left the suite
/// green.
#[test]
fn a_reconciliation_break_is_recorded_by_direction_and_the_halt_by_cause() -> Result<()> {
    let mut platform = platform()?;
    let id = strategy();
    let over = labels([("direction", "cell_over_venue")]);
    let under = labels([("direction", "venue_over_cell")]);
    let detail_only = labels([("direction", "detail_only")]);
    let halted = labels([("cause", "reconciliation")]);

    // Premise: a report that reconciles moves nothing.
    let clean = CellReport::new("cell-nyc-1", start()).with_positions(vec![position(
        "cell-nyc-1",
        &id,
        INSTRUMENT,
        dec!("10"),
    )]);
    let quiet = platform.ingest_cell_report(clean, start())?;
    assert!(quiet.halted.is_none());
    let snapshot = platform.telemetry().metrics.snapshot();
    assert_eq!(
        snapshot.counter_total(names::CENTRAL_RECONCILIATION_BREAKS),
        0,
        "a clean report is not a break"
    );
    assert_eq!(snapshot.counter_total(names::CENTRAL_CELL_HALTS), 0);

    // The cell holds more than the venue confirms, and nothing else.
    let cell_over = CellReport::new(CELL, start())
        .with_positions(vec![position(CELL, &id, INSTRUMENT, dec!("10"))])
        .with_break(ReconciliationBreak {
            instrument: INSTRUMENT.to_string(),
            cell_quantity: dec!("10"),
            external_quantity: dec!("4"),
            detail: "six lots the venue has no record of".to_string(),
            origin: BreakOrigin::Book,
        });
    let ingestion = platform.ingest_cell_report(cell_over, start())?;
    assert_eq!(ingestion.halted, Some(HaltScope::Cell(CELL.to_string())));

    let snapshot = platform.telemetry().metrics.snapshot();
    assert_eq!(
        snapshot.counter(names::CENTRAL_RECONCILIATION_BREAKS, &over),
        1,
        "one break where the cell holds more than the venue confirms"
    );
    assert_eq!(
        snapshot.counter(names::CENTRAL_RECONCILIATION_BREAKS, &under),
        0,
        "a cell-over-venue break must not be charted as its mirror"
    );
    assert_eq!(
        snapshot.counter(names::CENTRAL_RECONCILIATION_BREAKS, &detail_only),
        0
    );
    assert_eq!(snapshot.counter(names::CENTRAL_CELL_HALTS, &halted), 1);

    // The mirror, from the other cell: the venue confirms more than the cell
    // holds. The first series must not move again.
    let venue_over = CellReport::new("cell-nyc-1", start())
        .with_positions(vec![position("cell-nyc-1", &id, INSTRUMENT, dec!("1"))])
        .with_break(ReconciliationBreak {
            instrument: "BBB".to_string(),
            cell_quantity: dec!("1"),
            external_quantity: dec!("3"),
            detail: "two lots the cell never booked".to_string(),
            origin: BreakOrigin::Book,
        });
    let ingestion = platform.ingest_cell_report(venue_over, start())?;
    assert_eq!(
        ingestion.halted,
        Some(HaltScope::Cell("cell-nyc-1".to_string()))
    );

    let snapshot = platform.telemetry().metrics.snapshot();
    assert_eq!(
        snapshot.counter(names::CENTRAL_RECONCILIATION_BREAKS, &under),
        1,
        "one break where the venue confirms more than the cell holds"
    );
    assert_eq!(
        snapshot.counter(names::CENTRAL_RECONCILIATION_BREAKS, &over),
        1,
        "the mirror must not be charted as the first"
    );
    assert_eq!(
        snapshot.counter(names::CENTRAL_RECONCILIATION_BREAKS, &detail_only),
        0
    );
    assert_eq!(
        snapshot.counter(names::CENTRAL_CELL_HALTS, &halted),
        2,
        "one scoped halt per halted cell, whatever the number of breaks behind it"
    );
    // Bounded by construction: no label names the cell or the instrument.
    for series in snapshot.series.iter().filter(|s| {
        s.name == names::CENTRAL_RECONCILIATION_BREAKS || s.name == names::CENTRAL_CELL_HALTS
    }) {
        assert!(
            !series.labels.contains_key("cell") && !series.labels.contains_key("instrument"),
            "{} is keyed on an unbounded dimension: {:?}",
            series.name,
            series.labels
        );
        assert!(
            !series.help.is_empty(),
            "{} exports without a description",
            series.name
        );
    }
    Ok(())
}

/// The third arm. A break whose quantities agree is still a break — the
/// discrepancy lives in the detail, a wrong venue or a wrong settlement date —
/// and it still halts the cell. Nothing exercised the arm before this, so
/// replacing it with either neighbour left the suite green.
#[test]
fn a_break_with_equal_quantities_is_recorded_as_detail_only_and_still_halts() -> Result<()> {
    let mut platform = platform()?;
    let id = strategy();
    let detail_only = labels([("direction", "detail_only")]);
    let over = labels([("direction", "cell_over_venue")]);
    let under = labels([("direction", "venue_over_cell")]);
    let halted = labels([("cause", "reconciliation")]);

    let reconciliation_break = ReconciliationBreak {
        instrument: INSTRUMENT.to_string(),
        cell_quantity: dec!("10"),
        external_quantity: dec!("10"),
        detail: "the venue books the lot for T+1 and the cell for T+2".to_string(),
        origin: BreakOrigin::Book,
    };
    // Premise: the quantities agree, so this is the arm neither sign selects.
    assert_eq!(reconciliation_break.difference(), Decimal::ZERO);

    let report = CellReport::new(CELL, start())
        .with_positions(vec![position(CELL, &id, INSTRUMENT, dec!("10"))])
        .with_break(reconciliation_break);
    let ingestion = platform.ingest_cell_report(report, start())?;
    assert_eq!(ingestion.halted, Some(HaltScope::Cell(CELL.to_string())));
    assert!(platform.autonomy().kill_switch().is_halted(CELL));

    let snapshot = platform.telemetry().metrics.snapshot();
    assert_eq!(
        snapshot.counter(names::CENTRAL_RECONCILIATION_BREAKS, &detail_only),
        1,
        "a break with agreeing quantities is charted as detail-only"
    );
    assert_eq!(
        snapshot.counter(names::CENTRAL_RECONCILIATION_BREAKS, &over),
        0
    );
    assert_eq!(
        snapshot.counter(names::CENTRAL_RECONCILIATION_BREAKS, &under),
        0
    );
    assert_eq!(
        snapshot.counter(names::CENTRAL_CELL_HALTS, &halted),
        1,
        "agreeing quantities do not make a break less of a halt"
    );
    Ok(())
}

/// `recall_acknowledgement` was a public field with a default and no check.
/// At zero, the recall register refused the first concentration recall — but
/// the refusal surfaced inside `ingest`, after a reconciliation break had
/// already halted the cell and raised the incident, and it propagated out of
/// the one call meant to record the halt. Refused at construction instead,
/// naming the field, on both the plane and the platform that carries it.
#[test]
fn a_zero_recall_acknowledgement_window_is_refused_at_construction() -> Result<()> {
    let config = CentralConfig {
        recall_acknowledgement: Duration::ZERO,
        ..CentralConfig::default()
    };
    // Premise: the default itself is accepted, so the refusal is the window's.
    CentralPlane::new(&[7u8; 32], CentralConfig::default())?;

    let Err(error) = CentralPlane::new(&[7u8; 32], config.clone()) else {
        panic!("a plane with no recall window should not assemble");
    };
    let message = error.to_string();
    assert!(
        message.contains("recall_acknowledgement"),
        "the refusal should name the field: {message}"
    );

    let platform_config = PlatformConfig::default().with_central(config);
    let (context, _clock) = Context::deterministic(start(), platform_config.seed);
    let Err(error) = Platform::new(
        platform_config,
        context,
        Telemetry::silent(),
        universe(),
        limits(),
    ) else {
        panic!("a platform carrying a zero recall window should not start");
    };
    assert!(
        error.to_string().contains("recall_acknowledgement"),
        "the platform's refusal should be the plane's: {error}"
    );
    Ok(())
}

/// The plane a deployment builds arrives through `set_central`, after the
/// platform already owns the registry. If the swap did not attach it, every
/// deployed ledger would count its rungs into nothing while the reproducible
/// plane the tests use counted fine — a silence that begins exactly when the
/// real key arrives. This test walks the swapped-in plane, not the default.
#[test]
fn a_swapped_in_central_plane_counts_its_rungs_into_the_platform_registry() -> Result<()> {
    let mut platform = platform()?;
    platform.set_central(plane()?);
    let id = strategy();
    register(platform.central_mut(), &id, CELL)?;
    assert_eq!(
        platform
            .telemetry()
            .metrics
            .snapshot()
            .counter_total(names::STRATEGY_PROMOTIONS),
        0,
        "registration is not a rung"
    );

    walk_to(platform.central_mut(), &id, GateStage::Shadow)?;
    assert_eq!(
        platform.central().factory().stage_of(&id),
        GateStage::Shadow
    );
    platform.central_mut().factory_mut().demote(
        &id,
        GateStage::Paper,
        "test",
        "looked wrong",
        start(),
    )?;

    let snapshot = platform.telemetry().metrics.snapshot();
    assert_eq!(
        snapshot.counter(
            names::STRATEGY_PROMOTIONS,
            &labels([("from", "paper"), ("to", "shadow")])
        ),
        1
    );
    assert_eq!(snapshot.counter_total(names::STRATEGY_PROMOTIONS), 3);
    assert_eq!(
        snapshot.counter(
            names::STRATEGY_DEMOTIONS,
            &labels([("from", "shadow"), ("to", "paper")])
        ),
        1
    );
    for series in snapshot
        .series
        .iter()
        .filter(|s| s.name == names::STRATEGY_PROMOTIONS || s.name == names::STRATEGY_DEMOTIONS)
    {
        assert!(
            !series.help.is_empty(),
            "{} exports undescribed",
            series.name
        );
    }
    Ok(())
}

#[test]
fn the_compliance_report_enumerates_all_six_controls_with_its_caveats_intact() -> Result<()> {
    let platform = platform()?;
    let report = platform.compliance_report(start())?;

    assert_eq!(report.statuses().len(), Control::all().len());
    for control in Control::all() {
        let status = report.status(control).ok_or_else(|| {
            qip_core::Error::not_found(format!("{} is reported", control.as_str()))
        })?;
        assert!(
            status.enforced,
            "{} is not enforced: {}",
            control.as_str(),
            status.mechanism
        );
        assert!(
            !status.mechanism.trim().is_empty(),
            "{} names no mechanism",
            control.as_str()
        );
    }
    report.require_fully_enforced()?;

    // The honest gaps are part of the compliance position. A report that lost
    // them would look better and describe less.
    let caveats = report.caveats();
    assert!(
        !caveats.is_empty(),
        "the report enumerated six enforced controls and no caveats, which is not what any of \
         them says about itself"
    );
    assert!(
        caveats
            .iter()
            .any(|(control, _)| *control == Control::SignedArtifactsAndProvenance),
        "the symmetric-signing caveat is the largest one and must survive: {caveats:?}"
    );
    Ok(())
}

/// ADR 0386: the lifecycle no longer holds the model registry, so
/// `StrategyFactory::review` asks it and hands the monitor a record. This is
/// the composed path, and what it must not lose is the refusal: a registry
/// that will not clear a baseline's model has to demote the strategy that
/// model drives, in the registry's own words, exactly as it did when the
/// monitor asked the registry itself.
///
/// Mutations, each fails this test: in `StrategyFactory::review`, record
/// `record_eligible` in the `Err` arm; or build the record from an empty
/// set of references (the monitor then reads "no verdict", and the reason
/// asserted below is not the registry's).
#[test]
fn a_model_the_registry_refuses_demotes_the_strategy_it_drives_through_the_composed_review()
-> Result<()> {
    use qip_ai::registry::{EvaluationRecord, ModelCard, ModelRegistry, ModelStage};
    const MODEL: &str = "microprice-distilled@3";
    let later = start().saturating_add(Duration::from_hours(1));
    let overdue = |report: &qip_kernel::central::LearningReport| -> Vec<String> {
        report
            .learnings
            .iter()
            .flat_map(|learning| learning.review.triggers.iter())
            .filter_map(|trigger| match trigger {
                qip_lifecycle::demotion::DemotionTrigger::ModelReviewOverdue { model, reason } => {
                    Some(format!("{model}: {reason}"))
                }
                _ => None,
            })
            .collect()
    };
    let healthy =
        |id: &StrategyId| CellOutcome::new(id.clone(), CELL, later, good_returns(5, 30, 0.0018));

    // Premise: with the model registered, in production and evaluated, the
    // same healthy outcome raises no model trigger and the strategy stays.
    let mut cleared = ModelRegistry::new();
    let mut card = ModelCard::new(
        qip_core::ModelId::from_string("mdl-microprice-distilled"),
        "microprice-distilled",
        "3",
        "quant-research",
        later,
    );
    card.stage = ModelStage::Production;
    card.evaluations.push(EvaluationRecord {
        evaluated_at: later,
        dataset: "holdout".to_string(),
        metrics: BTreeMap::new(),
        passed: true,
    });
    cleared.admit_for_test(card)?;
    cleared.require_for_decision(MODEL, later)?;
    let mut plane_a = plane()?;
    let id = strategy();
    register(&mut plane_a, &id, CELL)?;
    walk_to(&mut plane_a, &id, GateStage::Pilot)?;
    let report = plane_a.learn(&[healthy(&id)], Some(&cleared), later)?;
    assert_eq!(
        report.learnings.len(),
        1,
        "premise: the outcome was reviewed"
    );
    assert_eq!(overdue(&report), Vec::<String>::new());
    assert_eq!(plane_a.factory().stage_of(&id), GateStage::Pilot);

    // A registry that does not know the model refuses it, and the refusal
    // reaches the trigger in the registry's words.
    let unknown = ModelRegistry::new();
    let mut plane_b = plane()?;
    register(&mut plane_b, &id, CELL)?;
    walk_to(&mut plane_b, &id, GateStage::Pilot)?;
    let report = plane_b.learn(&[healthy(&id)], Some(&unknown), later)?;
    assert_eq!(
        overdue(&report),
        vec![format!("{MODEL}: no model registered as {MODEL}")]
    );
    assert_ne!(
        plane_b.factory().stage_of(&id),
        GateStage::Pilot,
        "a strategy driven by a model the registry refuses kept its capital stage"
    );
    Ok(())
}

#[test]
fn a_demotion_revokes_nothing_retroactively_but_the_next_issuance_refuses() -> Result<()> {
    let mut plane = plane()?;
    let id = strategy();
    register(&mut plane, &id, CELL)?;
    walk_to(&mut plane, &id, GateStage::Pilot)?;
    let issued = issue(&mut plane, &id, CELL, start())?;
    let granted = issued.envelope().clone();

    // A loss past the condition the pilot gate recorded, an hour later.
    let later = start().saturating_add(Duration::from_hours(1));
    let outcome = CellOutcome::new(id.clone(), CELL, later, good_returns(5, 30, 0.0018))
        .with_realised_loss(dec!("30000"));
    let report = plane.learn(&[outcome], None, later)?;

    let learning = report
        .learnings
        .first()
        .ok_or_else(|| qip_core::Error::not_found("the outcome was reviewed"))?;
    assert!(
        !learning.review.triggers.is_empty(),
        "the realised loss passed a stated kill condition"
    );
    assert_eq!(learning.review.stage_after, GateStage::Shadow);
    assert_eq!(plane.factory().stage_of(&id), GateStage::Shadow);

    // Nothing was clawed back. The grant the cell holds is still live and still
    // bounds it, because a demotion at the centre reaches a cell no faster than
    // a message does — the expiry is what actually stops it.
    assert!(granted.is_live(later));
    assert_eq!(
        plane.envelope(CELL, &id).map(CapitalEnvelope::gross_limit),
        Some(granted.gross_limit())
    );
    // And the record of how it got there is untouched.
    assert!(plane.factory().ledger().reached(&id, GateStage::Pilot));
    assert!(
        plane
            .factory()
            .ledger()
            .admission_evidence(&id, GateStage::Pilot)
            .is_some_and(|outcome| outcome.passed)
    );

    // The next grant is refused, which is the part that is actually enforced.
    let refused = issue(&mut plane, &id, CELL, later).unwrap_err();
    assert!(
        refused.message().contains("holds no capital"),
        "issuance after a demotion should refuse on the stage: {}",
        refused.message()
    );
    Ok(())
}

#[test]
fn the_learn_edge_widens_a_strategys_error_bar_and_never_narrows_it() -> Result<()> {
    let mut plane = plane()?;
    let id = strategy();
    register(&mut plane, &id, CELL)?;
    walk_to(&mut plane, &id, GateStage::Pilot)?;
    issue(&mut plane, &id, CELL, start())?;

    let submitted = plane
        .proposal(&id)
        .ok_or_else(|| qip_core::Error::not_found("the proposal was registered"))?
        .sharpe_standard_error;

    let later = start().saturating_add(Duration::from_hours(1));
    // Live beats the baseline by more than the stated error bar and stays
    // inside the band the holdout validation defined. The drift used to be
    // twice this, which put the live Sharpe at twenty against a band topping
    // out near ten — and a strategy performing far *above* its validation is
    // not the strategy that was validated, which is why the band trips in
    // either direction. The property under test is the learn edge widening
    // the error bar on a strategy that did what it said, not the band.
    let outcome = CellOutcome::new(id.clone(), CELL, later, good_returns(77, 60, 0.0030));
    let report = plane.learn(&[outcome], None, later)?;
    let learning = report
        .learnings
        .first()
        .ok_or_else(|| qip_core::Error::not_found("the outcome was reviewed"))?;

    assert!(
        learning.review.triggers.is_empty(),
        "live beat the baseline, so nothing should have tripped: {:?}",
        learning.review.triggers
    );
    assert!(learning.realised_sharpe > learning.expected_sharpe);
    assert_eq!(learning.verdict, LearningVerdict::Scale);
    assert_eq!(report.scaling_candidates().len(), 1);

    let widened = plane
        .proposal(&id)
        .ok_or_else(|| qip_core::Error::not_found("the proposal survived the update"))?
        .sharpe_standard_error;
    assert!(
        widened > submitted,
        "being wrong by more than the stated error bar should widen it: {submitted} -> {widened}"
    );

    // Scaling is a recommendation. The strategy is still at pilot until the
    // scaled gate has been walked and two more names collected.
    assert_eq!(plane.factory().stage_of(&id), GateStage::Pilot);
    Ok(())
}

#[test]
fn the_whole_walk_from_candidate_to_scaled_is_reconstructable_from_the_ledger() -> Result<()> {
    let mut plane = plane()?;
    let id = strategy();
    register(&mut plane, &id, CELL)?;
    walk_to(&mut plane, &id, GateStage::Scaled)?;

    assert_eq!(
        plane.factory().path(&id),
        vec![
            GateStage::Candidate,
            GateStage::Holdout,
            GateStage::Paper,
            GateStage::Shadow,
            GateStage::Pilot,
            GateStage::Scaled,
        ],
        "no rung may be skipped, and shadow least of all"
    );

    let narration = plane.factory().narrate(&id);
    assert_eq!(narration.len(), 5, "one line per move: {narration:?}");
    for line in &narration[..3] {
        assert!(
            line.contains("no approver"),
            "the rungs below capital need none: {line}"
        );
    }
    for line in &narration[3..] {
        assert!(
            line.contains("alice.chen"),
            "every rung that can lose money names somebody: {line}"
        );
    }

    let ledger = plane.factory().ledger();
    for rung in [
        GateStage::Holdout,
        GateStage::Paper,
        GateStage::Shadow,
        GateStage::Pilot,
        GateStage::Scaled,
    ] {
        let outcome = ledger.admission_evidence(&id, rung).ok_or_else(|| {
            qip_core::Error::not_found(format!("the {} gate's outcome was kept", rung.as_str()))
        })?;
        assert!(outcome.passed);
        assert!(
            !outcome.findings.is_empty(),
            "the {} gate recorded no checks",
            rung.as_str()
        );
    }
    Ok(())
}

/// Until ADR 0064 this was `attaching_the_central_plane_leaves_a_cycle_exactly_as_it_was`
/// and asserted whole-report equality. That claim is now false by design, for
/// exactly one clause of exactly one stage: the LEARN stage reviews the
/// families the factory has registered, so a plane holding a candidate reports
/// a standing and an empty plane reports nothing.
///
/// The assertion is narrowed rather than dropped, and narrowed by enumerating
/// the permitted difference rather than by comparing less. Seven stages must
/// still match outcome for outcome; the LEARN stage must match in everything
/// but a suffix, and that suffix must be the family review and nothing else —
/// so a change that perturbed the counterfactual pass, the rule review or the
/// attribution would still fail here. The name says what it asserts, because
/// a test called "exactly as it was" that no longer checks that is a false
/// statement in the one place a reader looks first.
#[test]
fn attaching_the_central_plane_changes_no_stage_but_the_family_review_the_learn_stage_now_runs()
-> Result<()> {
    let mut untouched = platform()?;
    let mut worked = platform()?;

    // Everything the central plane does, on one of the two platforms.
    let id = strategy();
    register(worked.central_mut(), &id, CELL)?;
    walk_to(worked.central_mut(), &id, GateStage::Pilot)?;
    let issued = issue(worked.central_mut(), &id, CELL, start())?;
    let dna = worked.central().ship(&issued, "central-plane", start())?;
    worked.central().verify_dna(&dna, start())?;
    worked.ingest_cell_report(
        CellReport::new(CELL, start()).with_positions(vec![position(
            CELL,
            &id,
            INSTRUMENT,
            dec!("10"),
        )]),
        start(),
    )?;

    untouched.observe(bars("AAA", 90));
    worked.observe(bars("AAA", 90));
    let expected = untouched.run_cycle(start());
    let actual = worked.run_cycle(start());

    assert_eq!(actual.cycle, expected.cycle);
    assert_eq!(actual.correlation_id, expected.correlation_id);
    assert_eq!(actual.halted, expected.halted);
    for (actual_stage, expected_stage) in actual.stages.iter().zip(expected.stages.iter()) {
        assert_eq!(actual_stage.stage, expected_stage.stage);
        if actual_stage.stage != Stage::Learn {
            assert_eq!(
                actual_stage, expected_stage,
                "the central plane changed the {:?} stage, which it is not part of",
                actual_stage.stage
            );
        }
    }
    let actual_learn = actual
        .stage(Stage::Learn)
        .ok_or_else(|| qip_core::Error::not_found("the LEARN stage ran"))?;
    let expected_learn = expected
        .stage(Stage::Learn)
        .ok_or_else(|| qip_core::Error::not_found("the LEARN stage ran"))?;
    assert_eq!(actual_learn.produced, expected_learn.produced);
    assert_eq!(actual_learn.problems, expected_learn.problems);
    // The premise the whole comparison rests on: the empty plane says nothing
    // about families, so the suffix below is the difference and not part of a
    // line both platforms write.
    assert!(
        !expected_learn
            .detail
            .contains("reviewed against funding standing"),
        "the untouched platform reviewed a family, so there is no difference to attribute: {}",
        expected_learn.detail
    );
    // The second permitted difference, added 2026-09-14 with ADR 0066's
    // cadence. A platform with a central plane has a registered strategy
    // family and one without does not, so the cadence holds the evaluation-tier
    // census for a *different stated reason* — "this is cycle 1" against "no
    // strategy is registered under a family". Both are saving cycles and
    // neither runs any work; what differs is the sentence naming why, which is
    // the cadence correctly reporting a real difference in its subject rather
    // than the central plane leaking into a second decision.
    //
    // It is substituted here rather than matched loosely, so this assertion
    // stays an equality: a third difference, or a change in either clause,
    // still fails. Relaxing it to `contains` would have retired the property
    // the test exists for.
    let expected_with_a_registered_family = expected_learn.detail.replace(
        "no strategy is registered under a family, so there is nothing to tier",
        "the evaluation-tier census runs on one cycle in 12 and this is cycle 1",
    );
    assert_ne!(
        expected_with_a_registered_family, expected_learn.detail,
        "the premise failed: the cadence clause this substitution accounts for is not in the \
         detail, so the equality below would be comparing something else"
    );
    // The third permitted difference, added 2026-09-19 with §49.1's reader.
    // The LEARN stage now closes with a line saying where the blueprint's own
    // targets stand, and it differs between the two platforms for a reason
    // that is the reader working rather than the plane leaking: `worked` has
    // absorbed a cell report, so §49.1's reconciliation objective rests on an
    // observation, and `untouched` has absorbed nothing, so it rests on none.
    // One met and fourteen unobserved against nothing met and fifteen
    // unobserved is exactly the distinction the reader exists to make, and a
    // reader that printed the same sentence on both would be the one this
    // repository refuses.
    //
    // Substituted rather than appended, because the §49.1 clause is last on
    // both details and the family review sits in front of it. Writing it as
    // one replacement keeps the assertion below an equality: a fourth
    // difference, or any change to either clause, still fails.
    let permitted = expected_with_a_registered_family.replace(
        "§49.1: 0 of 15 objective(s) met, 0 missed, 15 unobserved (2 fed by this process)",
        "1 strategy family(ies) reviewed against funding standing, 1 of them funded \
         [central-tests (1 member(s), 1 funded)]; the review allocates nothing; §49.1: 1 of 15 \
         objective(s) met, 0 missed, 14 unobserved (2 fed by this process)",
    );
    assert_ne!(
        permitted, expected_with_a_registered_family,
        "the premise failed: the §49.1 clause this substitution accounts for is not in the \
         detail, so the equality below would be comparing something else"
    );
    assert_eq!(
        actual_learn.detail, permitted,
        "the central plane changed the LEARN stage by more than the family review it now runs, \
         the cadence's own reason for saving, and the §49.1 objective the absorbed cell report \
         put an observation under"
    );
    // One extra record on the log, and one only: the family review's.
    assert_eq!(
        actual.events_logged,
        expected.events_logged + 1,
        "the central plane wrote a record beyond the one family review"
    );
    assert!(actual.traversed_every_stage());
    assert_eq!(
        actual
            .stages
            .iter()
            .map(|outcome| outcome.stage)
            .collect::<Vec<_>>(),
        Stage::all()
    );
    assert!(!actual.halted);
    Ok(())
}

// --- shared fixtures for the platform-level tests -----------------------------

fn platform() -> Result<Platform> {
    let config = PlatformConfig::default();
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let mut platform = Platform::new(config, context, Telemetry::silent(), universe(), limits())?;
    // R12-RISK-4096: an order on an instrument nothing has priced is refused,
    // so each listed instrument has observed its catalogue price as a close.
    platform.observe_listed_closes(start());
    Ok(platform)
}

fn universe() -> Universe {
    let mut universe = Universe::new();
    for symbol in ["AAA", "BBB"] {
        if let Ok(object) = FinancialObject::builder(
            ObjectId::from_string(format!("obj-{symbol}")),
            symbol,
            InstrumentType::CommonStock,
            fixture_liquidity(),
        )
        .venue(VENUE)
        .sector(Sector::InformationTechnology)
        .price(dec!("100"))
        .provenance(DataProvenance::synthetic("test", start()))
        .build(start())
        {
            let _ = universe.insert(object);
        }
    }
    universe
}

fn limits() -> LimitSet {
    LimitSet::new("central-test").with(
        Limit::new("max-leverage", LimitKind::MaxLeverage { limit: 2.0 })
            .with_rationale("gross exposure is capped at 2x equity"),
    )
}

fn bars(symbol: &str, count: usize) -> Vec<SensedRecord> {
    let mut price = 100.0_f64;
    (0..count)
        .map(|i| {
            // Deterministic pseudo-noise plus a jump two thirds of the way in,
            // so the detectors have something real to find.
            let noise = ((i as f64 * 0.754_877_666_2) % 1.0 - 0.5) * 0.008;
            let jump = if i == count * 2 / 3 { 0.09 } else { 0.0 };
            let open = price;
            price *= 1.0 + noise + jump;
            let at = start().saturating_sub(Duration::from_days((count - i) as i64));
            SensedRecord::Bar(Box::new(Bar {
                object_id: ObjectId::from_string(format!("obj-{symbol}")),
                venue: VENUE.to_string(),
                interval: Interval::Day,
                open_time: at,
                open: Decimal::from_f64(open).unwrap_or(Decimal::ONE),
                high: Decimal::from_f64(open.max(price) * 1.002).unwrap_or(Decimal::ONE),
                low: Decimal::from_f64(open.min(price) * 0.998).unwrap_or(Decimal::ONE),
                close: Decimal::from_f64(price).unwrap_or(Decimal::ONE),
                volume: dec!("1000000"),
                trade_count: 5_000,
                vwap: Decimal::from_f64((open + price) / 2.0),
                quality: DataQuality::default(),
            }))
        })
        .collect()
}

fn position(
    cell: &str,
    strategy: &StrategyId,
    instrument: &str,
    quantity: Decimal,
) -> CellPosition {
    CellPosition {
        cell: cell.to_string(),
        strategy: strategy.clone(),
        instrument: instrument.to_string(),
        sector: Sector::InformationTechnology,
        venue: venue(),
        currency: Currency::USD,
        quantity,
        price: dec!("100"),
    }
}

/// A signed grant and its approval, built without the central plane.
///
/// Used where a test needs a genuine [`qip_compliance::ApprovedCapital`] for a
/// strategy the plane would refuse to issue one for, so the only thing wrong
/// with the resulting bundle is the thing under test.
fn approved_grant_outside_the_plane(
    id: &StrategyId,
    cell: &str,
    now: Timestamp,
) -> Result<(
    SigningKey,
    CapitalEnvelope,
    qip_compliance::approval::ApprovedCapital,
)> {
    let secret = [3u8; 32];
    let key = SigningKey::from_secret("test-key", &secret)?;
    let issuer = EnvelopeIssuer::new(secret.to_vec(), "test-key")?;
    let approval = dual_approval(
        &capital_subject(id, cell),
        now,
        "granted directly for the purposes of this test",
    )?;

    let allocation = qip_capital::allocation::Allocation {
        strategy: id.clone(),
        cell: cell.to_string(),
        venue: venue(),
        notional: dec!("500000"),
        indicated: dec!("500000"),
        risk_adjusted_edge: 1.5,
        binding_constraints: Vec::new(),
    };
    let terms = EnvelopeTerms::from_allocation(&allocation, Duration::from_hours(8));
    let envelope = issuer.issue(&terms, &approval, now)?;

    let request = CapitalRequest {
        strategy: id.clone(),
        cell: cell.to_string(),
        gross_limit: envelope.gross_limit(),
        order_limit: envelope.order_limit(),
        loss_limit: envelope.loss_limit(),
        venues: terms.venues.clone(),
        expires_at: envelope.expires_at(),
        requested_by: "research.desk".to_string(),
        exposure: envelope.exposure().cloned(),
        drawdown: envelope.drawdown().cloned(),
        authority: envelope.bounds().cloned(),
    };
    let mut chain = ApprovalChain::new(Decimal::ZERO, key.clone())?;
    let approved = chain.grant(&request, &approval, &credentials(now)?, now)?;
    Ok((key, envelope, approved))
}

#[test]
fn a_platform_signing_with_a_reproducible_secret_says_so_in_its_own_report() -> Result<()> {
    // The platform has no ambient entropy and must not grow one, so a default
    // assembly derives its signing secret from the configured seed. That is
    // the right trade for replay and the wrong key for production: anyone who
    // knows the seed can mint an envelope.
    //
    // The failure this guards against is not the derivation. It is a
    // deployment that never supplied real key material and looks identical to
    // one that did — six controls enforced, nothing amiss. A report that
    // enumerated them while the secret sat in a config file would be accurate
    // and misleading, which is worse than being wrong.
    let platform = platform()?;
    assert!(
        platform.central().signing_key_is_reproducible(),
        "a default assembly should be honest that its key is derived"
    );

    let report = platform.compliance_report(start())?;
    // Still fully enforced: the signing control works, its key is simply not
    // one a production deployment should keep.
    report.require_fully_enforced()?;

    let signing_caveats: Vec<&str> = report
        .caveats()
        .into_iter()
        .filter(|(control, _)| *control == Control::SignedArtifactsAndProvenance)
        .map(|(_, caveat)| caveat)
        .collect();
    assert!(
        signing_caveats
            .iter()
            .any(|caveat| caveat.contains("reproducible") && caveat.contains("set_central")),
        "the report does not disclose the reproducible key, or does not say how to replace it: \
         {signing_caveats:?}"
    );

    // And the crate's own caveat survived alongside it — the honest gap the
    // compliance plane already recorded is not displaced by this one.
    assert!(
        signing_caveats.len() >= 2,
        "adding the key caveat dropped the ones the compliance plane recorded"
    );
    Ok(())
}

// --- the cycle whitelist: slot 8 of the shipping payload -----------------------

/// A policy trading `AAA` against `USD` at each of `venues`, funded in `USD`
/// by the strategy the ladder tests issue a grant to.
fn arbitrage_policy(venues: &[&str]) -> ArbitragePolicy {
    ArbitragePolicy {
        strategy: strategy(),
        funding_instrument: "USD".to_string(),
        venues: venues
            .iter()
            .map(|venue| {
                (
                    venue.to_string(),
                    WhitelistedVenue {
                        class: VenueClass::Exchange,
                        taker_cost: dec!("0.0005"),
                        simulated: true,
                    },
                )
            })
            .collect(),
        markets: venues
            .iter()
            .map(|venue| WhitelistedMarket {
                venue: venue.to_string(),
                market: format!("AAA-USD@{venue}"),
                base: "AAA".to_string(),
                quote: "USD".to_string(),
                costs: None,
                base_terms: None,
                quote_terms: None,
            })
            .collect(),
        start_sizes: BTreeMap::from([("AAA".to_string(), dec!("100"))]),
    }
}

fn plane_with_arbitrage(policy: ArbitragePolicy) -> Result<CentralPlane> {
    CentralPlane::new(
        &[7u8; 32],
        CentralConfig {
            arbitrage: Some(policy),
            ..CentralConfig::default()
        },
    )
}

/// A platform whose centre names `venues` in its arbitrage policy — the
/// configured half of what the centre knows a cell may trade at.
fn platform_with_arbitrage(venues: &[&str]) -> Result<Platform> {
    let config = PlatformConfig::default().with_central(CentralConfig {
        arbitrage: Some(arbitrage_policy(venues)),
        ..CentralConfig::default()
    });
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let mut platform = Platform::new(config, context, Telemetry::silent(), universe(), limits())?;
    // R12-RISK-4096: an order on an instrument nothing has priced is refused,
    // so each listed instrument has observed its catalogue price as a close.
    platform.observe_listed_closes(start());
    Ok(platform)
}

/// A cell report carrying one refusal the lot gate made at `venue`, as the
/// delta sink would build it.
fn report_with_lot_refusal(venue: &str) -> CellReport {
    report_with_lot_refusal_from(CELL, venue)
}

/// `count` refusals under the withdrawn-venue gate at `venue`, all on one
/// report — what one pass of a desk installed before a withdrawal puts on
/// the wire once `qip_edge::feasibility::assess` reads slot 11, one refusal
/// per intent it still offers through the withdrawn venue.
///
/// `count` is a parameter because the two things a caller wants to say are
/// different facts: `1` is a cell still routing there, and `8` is a pass's
/// whole intent fan-out, which is what must not buy eight window seats.
fn report_with_withdrawn_venue_refusals(cell: &str, venue: &str, count: usize) -> CellReport {
    CellReport::new(cell, start()).with_refusals(
        (0..count)
            .map(|_| qip_mesh::delta::DeltaRefusal {
                gate: qip_contracts::feasibility::GATE_WITHDRAWN_VENUE.to_string(),
                reason: format!("{venue} is withdrawn on feasibility evidence"),
                venue: Some(venue.to_string()),
                legs: Vec::new(),
            })
            .collect(),
    )
}

/// The same report, from a named cell rather than the fixed [`CELL`] —
/// what a second, genuinely distinct cell corroborating the same venue looks
/// like on the wire.
fn report_with_lot_refusal_from(cell: &str, venue: &str) -> CellReport {
    CellReport::new(cell, start()).with_refusals(vec![qip_mesh::delta::DeltaRefusal {
        gate: "feasibility_lot".to_string(),
        reason: "10.5 is not a whole number of lots".to_string(),
        venue: Some(venue.to_string()),
        legs: Vec::new(),
    }])
}

fn feasibility_refusals_under(platform: &Platform, venue: &str, constraint: &str) -> u64 {
    platform.telemetry().metrics.snapshot().counter(
        names::FEASIBILITY_REFUSALS,
        &labels([("venue", venue), ("constraint", constraint)]),
    )
}

/// A traceable off-lot buy on `AAA`, which the desk's lot gate refuses
/// before any other control — one feasibility refusal at the desk's venue.
fn refuse_off_lot(platform: &mut Platform, n: usize) -> Result<()> {
    let order = platform.order_from(
        ObjectId::from_string("obj-AAA"),
        qip_execution_engine::order::Side::Buy,
        dec!("10.5"),
        dec!("100"),
        &format!("prop-off-lot-{n}"),
        vec![format!("hyp-off-lot-{n}")],
        start(),
    );
    let error = platform
        .submit_order(order, start())
        .expect_err("ten and a half shares of a one-lot listing reached the venue");
    assert!(
        error.message().contains("infeasible (feasibility_lot):"),
        "the premise failed: refused for another reason than the lot grid: {}",
        error.message()
    );
    Ok(())
}

fn withdrawals(platform: &Platform) -> Result<Vec<qip_kernel::venue_review::VenueWithdrawal>> {
    use qip_events::{EventFilter, Topic};
    platform
        .replay_journal(&EventFilter::new().topic(Topic::VenueWithdrawn))?
        .iter()
        .map(|envelope| {
            Ok(envelope
                .decode::<qip_kernel::venue_review::VenueWithdrawal>()?
                .body)
        })
        .collect()
}

#[test]
fn ten_feasibility_refusals_of_which_eight_are_on_one_venue_withdraw_it_and_the_next_order_there_is_refused()
-> Result<()> {
    // Blueprint §12.3's fourth row, end to end on the desk seam. Eight desk
    // refusals at the desk's one broker and two cell refusals at the policy
    // venue share one window; LEARN finds the desk venue at eight of ten,
    // journals the withdrawal *before* withdrawing, and the next on-grid
    // order — one the premise proves is otherwise accepted — is refused
    // under `venue-availability` with the reinstatement path named. The
    // cell venue, at two of ten, is untouched.
    let mut platform = platform_with_arbitrage(&[VENUE])?;
    // Premise: an on-grid order is accepted, so the refusal at the end is
    // the withdrawal and not some control that refuses every order.
    let on_grid = platform.order_from(
        ObjectId::from_string("obj-AAA"),
        qip_execution_engine::order::Side::Buy,
        dec!("1000"),
        dec!("100"),
        "prop-on-grid-before",
        vec!["hyp-on-grid".to_string()],
        start(),
    );
    platform.submit_order(on_grid, start())?;
    assert!(platform.withdrawn_venues().is_empty());
    assert!(withdrawals(&platform)?.is_empty());

    for n in 0..8 {
        refuse_off_lot(&mut platform, n)?;
    }
    for _ in 0..2 {
        platform.ingest_cell_report(report_with_lot_refusal(VENUE), start())?;
    }
    let window = platform.feasibility_refusals();
    assert_eq!(window.len(), 10, "the premise is a window of ten");
    assert_eq!(
        window
            .iter()
            .filter(|refusal| refusal.venue == "simulated-venue")
            .count(),
        8
    );

    let cycle = platform.run_cycle(start());
    let learn = cycle.stage(Stage::Learn).expect("learn ran");
    assert!(
        learn
            .detail
            .contains("venue simulated-venue withdrawn on feasibility evidence (8 of 10"),
        "LEARN did not report the withdrawal: {}",
        learn.detail
    );
    let records = withdrawals(&platform)?;
    assert_eq!(records.len(), 1, "the withdrawal is not on the record");
    assert_eq!(records[0].venue, "simulated-venue");
    assert_eq!(records[0].constraint, "feasibility_lot");
    assert_eq!((records[0].sample, records[0].count), (10, 8));
    assert!((records[0].share - 0.8).abs() < f64::EPSILON);
    assert_eq!(
        records[0].seams,
        vec![qip_kernel::venue_review::FeasibilitySeam::Desk]
    );
    assert_eq!(
        platform.withdrawn_venues().iter().collect::<Vec<_>>(),
        vec!["simulated-venue"]
    );

    // The consequence at the desk seam.
    let after = platform.order_from(
        ObjectId::from_string("obj-AAA"),
        qip_execution_engine::order::Side::Buy,
        dec!("1000"),
        dec!("100"),
        "prop-on-grid-after",
        vec!["hyp-on-grid".to_string()],
        start(),
    );
    let error = platform
        .submit_order(after, start())
        .expect_err("an on-grid order reached a withdrawn venue");
    assert!(
        error
            .message()
            .contains("withdrawn on feasibility evidence")
            && error.message().contains("two operator signatures"),
        "the refusal does not name the withdrawal or the way back: {}",
        error.message()
    );
    assert_eq!(
        platform.telemetry().metrics.snapshot().counter(
            names::ORDERS_REFUSED,
            &labels([("control", "venue-availability")])
        ),
        1,
        "the refusal is not charted under the venue-availability control"
    );

    // Reviewed again on the next cycle, the same window withdraws nothing
    // more: the desk venue is already withdrawn and the cell venue is two
    // of ten. One record, not one per cycle.
    platform.run_cycle(start());
    assert_eq!(withdrawals(&platform)?.len(), 1);
    assert_eq!(platform.withdrawn_venues().len(), 1);
    Ok(())
}

#[test]
fn ten_refusals_purely_for_a_venue_withdrawal_do_not_move_the_instruments_sizing_confidence()
-> Result<()> {
    // A code-review finding on ADR 0062 crossing ADR 0055: `capture_
    // submission` pushed every refusal onto the declined queue
    // unconditionally, including `RefusalReason::VenueUnavailable`, and
    // `counterfactual_sizing_multiplier` groups what the twin priced by
    // instrument alone, with no gate filter. Once a venue is withdrawn,
    // every further order routed there is refused this way, every cycle,
    // for as long as it stays withdrawn — an administrative fact about the
    // venue's reachability, not a judgment about whether the order was
    // well sized — and ten such refusals, easily reached within a cycle or
    // two of a withdrawal, would otherwise flood the instrument's
    // declined-score sample and could halve its sizing confidence for a
    // reason no rule found.
    let mut platform = platform_with_arbitrage(&[VENUE])?;

    // Withdraw the desk's one broker on ten off-lot refusals — legitimate,
    // single-source evidence ADR 0062 accepts alone, and untouched by this
    // fix (`Malformed` stays sizing evidence; only the withdrawal refusals
    // that follow are the ones under test).
    for n in 0..10 {
        refuse_off_lot(&mut platform, n)?;
    }
    platform.run_cycle(start());
    assert_eq!(
        platform.withdrawn_venues().iter().collect::<Vec<_>>(),
        vec!["simulated-venue"],
        "the premise failed: the desk's venue was not withdrawn"
    );
    let declined_before = platform.declined_awaiting_score();

    // A different instrument from the one the off-lot refusals used, so its
    // declined-score sample starts genuinely empty and cannot be confused
    // with the evidence that triggered the withdrawal above.
    let object_id = ObjectId::from_string("obj-BBB");
    assert_eq!(
        platform.sizing_confidence(object_id.as_str(), start())?,
        Decimal::ONE,
        "the premise failed: sizing was already narrowed before any refusal on this instrument"
    );

    for n in 0..10 {
        let order = platform.order_from(
            object_id.clone(),
            qip_execution_engine::order::Side::Buy,
            dec!("1000"),
            dec!("100"),
            &format!("prop-withdrawn-{n}"),
            vec![format!("hyp-withdrawn-{n}")],
            start(),
        );
        let error = platform
            .submit_order(order, start())
            .expect_err("an order to a withdrawn venue was accepted");
        assert!(
            error
                .message()
                .contains("withdrawn on feasibility evidence"),
            "the refusal is not the venue withdrawal: {}",
            error.message()
        );
    }
    assert_eq!(
        platform.declined_awaiting_score(),
        declined_before,
        "a venue-withdrawal refusal was queued for the twin"
    );
    assert_eq!(
        platform.sizing_confidence(object_id.as_str(), start())?,
        Decimal::ONE,
        "ten refusals for venue withdrawal alone narrowed the instrument's sizing confidence"
    );
    Ok(())
}

#[test]
fn a_window_dominated_by_a_venue_the_policy_does_not_name_changes_no_whitelist() -> Result<()> {
    // Why evidence can never add a venue, shown from the other side: the
    // desk's broker is not a policy venue, so a cluster on it withdraws the
    // desk's broker and leaves the cells' whitelist exactly as the policy
    // and the grant produced it — nothing omitted, nothing added, and the
    // journaled issue names no withdrawal. The withdrawn set is read only
    // to `retain`; a venue it names that the policy does not is a venue the
    // whitelist never carried.
    let now = start();
    let id = strategy();
    let mut platform = platform_with_arbitrage(&[VENUE])?;
    register(platform.central_mut(), &id, CELL)?;
    walk_to(platform.central_mut(), &id, GateStage::Pilot)?;
    issue(platform.central_mut(), &id, CELL, now)?;
    let before = platform.issue_cycle_whitelist(CELL, now)?;
    let WhitelistOutcome::Emitted {
        edges: 2,
        withdrawn,
        ..
    } = &before.outcome
    else {
        panic!("the premise failed: {}", before.describe());
    };
    assert!(withdrawn.is_empty());

    for n in 0..10 {
        refuse_off_lot(&mut platform, n)?;
    }
    platform.run_cycle(now);
    assert_eq!(
        platform.withdrawn_venues().iter().collect::<Vec<_>>(),
        vec!["simulated-venue"],
        "the premise failed: the desk venue was not withdrawn"
    );

    let after = platform.issue_cycle_whitelist(CELL, now)?;
    assert_eq!(
        after.outcome,
        before.outcome,
        "a withdrawal of a venue the policy does not name changed the whitelist's outcome: {}",
        after.describe()
    );
    assert_eq!(after.whitelist.conversions, before.whitelist.conversions);
    assert!(
        after
            .whitelist
            .conversions
            .iter()
            .all(|conversion| conversion.venue == VENUE),
        "a conversion names a venue the policy does not"
    );
    Ok(())
}

#[test]
fn ten_refusals_from_one_cell_do_not_withdraw_the_only_policy_venue() -> Result<()> {
    // The security fix: before it, this exact scenario — ten reports from
    // one cell registration, naming one venue — withdrew the platform's only
    // policy venue on the evidence of a single, unauthenticated reporter.
    // The cell→centre uplink authenticates nobody (`qip-api/src/mesh.rs`,
    // `qip-edge/src/mesh.rs`), so one compromised or spoofed cell process
    // could deny the venue to every other cell and the desk. Corroboration
    // from a second distinct cell is now required before edge-only evidence
    // clears the bar (`VENUE_WITHDRAWAL_MIN_CELLS`), so the same ten reports
    // from the same one cell withdraw nothing: no record is journaled and
    // the whitelist the centre next issues is exactly what it was before.
    let now = start();
    let id = strategy();
    let mut platform = platform_with_arbitrage(&[VENUE])?;
    register(platform.central_mut(), &id, CELL)?;
    walk_to(platform.central_mut(), &id, GateStage::Pilot)?;
    issue(platform.central_mut(), &id, CELL, now)?;
    let before = platform.issue_cycle_whitelist(CELL, now)?;
    assert!(
        !before.is_empty(),
        "the premise failed: the grant emits no whitelist"
    );

    for _ in 0..10 {
        platform.ingest_cell_report(report_with_lot_refusal(VENUE), now)?;
    }
    assert_eq!(
        platform.feasibility_refusals().len(),
        10,
        "the premise failed: the refusals did not reach the window"
    );
    platform.run_cycle(now);
    assert_eq!(
        withdrawals(&platform)?,
        Vec::new(),
        "a single cell's uncorroborated evidence withdrew a venue"
    );
    assert!(
        platform.withdrawn_venues().is_empty(),
        "a single cell's uncorroborated evidence withdrew a venue"
    );

    let after = platform.issue_cycle_whitelist(CELL, now)?;
    assert_eq!(
        after.outcome,
        before.outcome,
        "the whitelist moved on evidence from one cell alone: {}",
        after.describe()
    );
    Ok(())
}

#[test]
fn ten_cell_refusals_from_two_distinct_cells_at_the_only_policy_venue_withdraw_it_and_the_whitelist_says_so()
-> Result<()> {
    // The admitting half of the same fix, so it isn't just a refusal:
    // corroboration from a second, genuinely distinct cell still withdraws
    // the venue exactly as ten refusals from one cell did before the fix.
    // Six from `CELL` and four from a second registration together clear
    // both the sample/share bars and the two-cell corroboration bar, and
    // the next whitelist the centre issues for either cell is empty and
    // says why — `AllWithdrawn`, on the journaled issue — so the installer
    // installs nothing. Reviewed once: the venue is withdrawn on the first
    // cycle and the second finds nothing new.
    const OTHER_CELL: &str = "cell-fra-1";
    let now = start();
    let id = strategy();
    let mut platform = platform_with_arbitrage(&[VENUE])?;
    register(platform.central_mut(), &id, CELL)?;
    walk_to(platform.central_mut(), &id, GateStage::Pilot)?;
    issue(platform.central_mut(), &id, CELL, now)?;
    assert!(
        !platform.issue_cycle_whitelist(CELL, now)?.is_empty(),
        "the premise failed: the grant emits no whitelist"
    );

    for _ in 0..6 {
        platform.ingest_cell_report(report_with_lot_refusal(VENUE), now)?;
    }
    for _ in 0..4 {
        platform.ingest_cell_report(report_with_lot_refusal_from(OTHER_CELL, VENUE), now)?;
    }
    platform.run_cycle(now);
    let records = withdrawals(&platform)?;
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].venue, VENUE);
    assert_eq!(
        records[0].seams,
        vec![qip_kernel::venue_review::FeasibilitySeam::Edge]
    );

    let issue = platform.issue_cycle_whitelist(CELL, now)?;
    assert_eq!(
        issue.outcome,
        WhitelistOutcome::AllWithdrawn {
            venues: vec![VENUE.to_string()]
        },
        "{}",
        issue.describe()
    );
    assert!(issue.is_empty(), "a conversion survived the withdrawal");
    Ok(())
}

#[test]
fn a_refusal_naming_a_venue_no_grant_permits_is_counted_unknown_and_kept_out_of_the_window()
-> Result<()> {
    // The refusal case first. A cell that ships a refusal at a venue neither
    // the arbitrage policy nor any live grant names is a cell reporting a
    // venue the centre never told it about. Admitting it would let a delta
    // mint a `venue` label and, ten refusals later, withdraw a name nothing
    // permitted in the first place — a withdrawal nobody could explain. It
    // is counted under the `unknown` literal, and the window does not move.
    let mut platform = platform_with_arbitrage(&[VENUE])?;
    assert!(
        platform.feasibility_refusals().is_empty(),
        "the premise failed: the window is not empty before any report"
    );

    let ingestion = platform.ingest_cell_report(report_with_lot_refusal("XZZZ"), start())?;
    assert!(
        ingestion.feasibility_refusals.is_empty(),
        "a refusal at an unpermitted venue was admitted: {:?}",
        ingestion.feasibility_refusals
    );
    assert_eq!(
        ingestion.feasibility_refusals_unattributed,
        vec![("unknown".to_string(), "feasibility_lot".to_string())]
    );
    assert!(
        platform.feasibility_refusals().is_empty(),
        "a refusal at an unpermitted venue reached the window"
    );
    assert_eq!(
        feasibility_refusals_under(&platform, "unknown", "feasibility_lot"),
        1
    );
    assert_eq!(
        feasibility_refusals_under(&platform, "XZZZ", "feasibility_lot"),
        0,
        "the cell's own venue string became a label"
    );

    // And a gate outside the feasibility vocabulary, at a known venue, is
    // counted under `other` and admitted no further: only a feasibility
    // gate says anything about a venue.
    let posture =
        CellReport::new(CELL, start()).with_refusals(vec![qip_mesh::delta::DeltaRefusal {
            gate: "halted".to_string(),
            reason: "the cell is halted".to_string(),
            venue: Some(VENUE.to_string()),
            legs: Vec::new(),
        }]);
    let ingestion = platform.ingest_cell_report(posture, start())?;
    assert!(ingestion.feasibility_refusals.is_empty());
    assert_eq!(
        ingestion.feasibility_refusals_unattributed,
        vec![(VENUE.to_string(), "other".to_string())]
    );
    assert!(platform.feasibility_refusals().is_empty());
    Ok(())
}

#[test]
fn an_edge_feasibility_refusal_travels_on_the_cell_report_and_lands_in_the_window() -> Result<()> {
    // The failure this guards: `CellReport` carried no refusals at all, so
    // the window blueprint §12.3's fourth row is judged over could hold the
    // desk's feasibility refusals and no cell's, and a venue every cell found
    // infeasible looked, from the centre, like a venue nobody had trouble
    // with. A refusal the lot gate made at a venue the policy names lands in
    // the window under the edge seam, at the report's instant, and is counted
    // under the same series the desk's refusals are.
    let mut platform = platform_with_arbitrage(&[VENUE])?;
    assert!(platform.feasibility_refusals().is_empty());

    let ingestion = platform.ingest_cell_report(report_with_lot_refusal(VENUE), start())?;
    assert_eq!(ingestion.feasibility_refusals.len(), 1);
    assert!(ingestion.feasibility_refusals_unattributed.is_empty());

    let window = platform.feasibility_refusals();
    assert_eq!(
        window.len(),
        1,
        "the carried refusal did not land in the window"
    );
    assert_eq!(window[0].venue, VENUE);
    assert_eq!(window[0].constraint, "feasibility_lot");
    assert_eq!(
        window[0].seam,
        qip_kernel::venue_review::FeasibilitySeam::Edge
    );
    assert_eq!(
        window[0].cell,
        Some(CELL.to_string()),
        "the reporting cell's identity did not travel into the window, which is what \
         corroboration is checked against"
    );
    assert_eq!(window[0].at, start());
    assert_eq!(
        feasibility_refusals_under(&platform, VENUE, "feasibility_lot"),
        1
    );
    assert_eq!(
        feasibility_refusals_under(&platform, "unknown", "feasibility_lot"),
        0,
        "a refusal at a configured venue was counted as unknown"
    );
    Ok(())
}

/// The cell's installer reads an empty whitelist as
/// `Installation::EmptyWhitelist` and installs no desk. That is the state a
/// deployment is in until an operator sets `CentralConfig::arbitrage`, and
/// this test is the statement that the default says so rather than shipping
/// the slot unproduced and leaving the operator to infer it.
#[test]
fn an_unset_arbitrage_policy_emits_an_empty_whitelist_that_says_why() -> Result<()> {
    let plane = plane()?;
    // Premise: the default carries no policy.
    assert!(plane.config().arbitrage.is_none());
    let issue = plane.cycle_whitelist_for(CELL, start())?;
    assert_eq!(issue.outcome, WhitelistOutcome::NoPolicy);
    assert!(issue.is_empty(), "{}", issue.describe());
    assert!(issue.whitelist.start_sizes.is_empty());

    // A policy with no live grant for its strategy at the cell is the other
    // empty case: nothing sizes the funding instrument, and the cell's
    // installer would decline with no envelope regardless.
    let plane = plane_with_arbitrage(arbitrage_policy(&[VENUE]))?;
    let issue = plane.cycle_whitelist_for(CELL, start())?;
    assert_eq!(
        issue.outcome,
        WhitelistOutcome::NoLiveGrant {
            strategy: strategy()
        }
    );
    assert!(issue.is_empty(), "{}", issue.describe());
    Ok(())
}

/// The grant the ladder issues permits one venue. A policy trading at a
/// second is refused where the whitelist is made, naming the venue — not at
/// the cell, whose `graph_from_whitelist` would refuse the whole whitelist
/// and say so only in its delta stream.
#[test]
fn a_policy_venue_the_grant_does_not_permit_is_refused_at_production_not_at_the_cell() -> Result<()>
{
    let now = start();
    let id = strategy();

    // Premise: with only the granted venue, the same grant emits.
    let mut plane = plane_with_arbitrage(arbitrage_policy(&[VENUE]))?;
    register(&mut plane, &id, CELL)?;
    walk_to(&mut plane, &id, GateStage::Pilot)?;
    let issued = issue(&mut plane, &id, CELL, now)?;
    assert!(
        issued.envelope().permits_venue(&venue())
            && !issued.envelope().permits_venue(&VenueId::new("XLON")),
        "the ladder grants one venue"
    );
    let accepted = plane.cycle_whitelist_for(CELL, now)?;
    assert_eq!(
        accepted.outcome,
        WhitelistOutcome::Emitted {
            edges: 2,
            sized_against: issued.envelope().signature().to_string(),
            withdrawn: Vec::new(),
        },
        "{}",
        accepted.describe()
    );
    assert_eq!(
        accepted.whitelist.start_sizes.get("USD"),
        Some(&issued.envelope().order_limit())
    );

    let mut plane = plane_with_arbitrage(arbitrage_policy(&[VENUE, "XLON"]))?;
    register(&mut plane, &id, CELL)?;
    walk_to(&mut plane, &id, GateStage::Pilot)?;
    issue(&mut plane, &id, CELL, now)?;
    let Err(error) = plane.cycle_whitelist_for(CELL, now) else {
        panic!("a venue the grant does not permit should not reach a whitelist");
    };
    let message = error.to_string();
    assert!(
        message.contains("XLON") && message.contains("does not permit"),
        "the refusal should name the venue: {message}"
    );
    Ok(())
}

/// A market naming a venue the policy does not describe has no class and no
/// cost, so no conversion could be made from it. Refused when the plane
/// assembles, naming the market, rather than when the first payload ships.
#[test]
fn a_market_at_an_undescribed_venue_is_refused_when_the_plane_assembles() -> Result<()> {
    let mut policy = arbitrage_policy(&[VENUE]);
    // Premise: the policy is accepted before the market is added.
    plane_with_arbitrage(policy.clone())?;
    policy.markets.push(WhitelistedMarket {
        venue: "XPAR".to_string(),
        market: "AAA-USD@XPAR".to_string(),
        base: "AAA".to_string(),
        quote: "USD".to_string(),
        costs: None,
        base_terms: None,
        quote_terms: None,
    });
    let Err(error) = plane_with_arbitrage(policy) else {
        panic!("a market at an undescribed venue should not assemble");
    };
    let message = error.to_string();
    assert!(
        message.contains("XPAR") && message.contains("CentralConfig::arbitrage"),
        "the refusal should name the venue and the field: {message}"
    );
    Ok(())
}

/// The slot's digest is over its serialised bytes, and `conversions` and
/// `start_sizes` are skipped when empty so old signatures still verify. The
/// other direction has to hold too: a payload carrying a produced whitelist
/// must survive the wire and verify at the cell with every conversion intact.
#[test]
fn a_signed_payload_carrying_the_whitelist_round_trips_and_verifies() -> Result<()> {
    use qip_contracts::policy::{PolicyPayload, Slot};
    use qip_core::hash::to_hex;
    use qip_core::hmac_sha256;

    let now = start();
    let id = strategy();
    let mut plane = plane_with_arbitrage(arbitrage_policy(&[VENUE]))?;
    register(&mut plane, &id, CELL)?;
    walk_to(&mut plane, &id, GateStage::Pilot)?;
    issue(&mut plane, &id, CELL, now)?;
    let emitted = plane.cycle_whitelist_for(CELL, now)?;
    // Premise: there is something to carry.
    assert!(!emitted.is_empty(), "{}", emitted.describe());

    let key = [9u8; 32];
    let mut payload = PolicyPayload::unproduced(1, CELL, now);
    payload.cycle_whitelist = Slot::produced(emitted.whitelist.clone(), now);
    let signed = payload.signed(&key)?;

    let wire = serde_json::to_string(&signed)?;
    assert!(
        wire.contains("\"conversions\"") && wire.contains("\"start_sizes\""),
        "the produced fields must reach the wire"
    );
    let received: PolicyPayload = serde_json::from_str(&wire)?;
    assert_eq!(
        received.cycle_whitelist.value(),
        Some(&emitted.whitelist),
        "every conversion and size survives the wire"
    );
    // Verified the way `qip_edge::policy::VerifiedPolicy::verify` does — the
    // kernel cannot depend on the edge, so the check is recomputed here.
    let expected = to_hex(&hmac_sha256(&key, received.signing_payload()?.as_bytes()));
    assert_eq!(
        received.signature, expected,
        "the signature verifies after the round trip"
    );

    // And a whitelist altered in flight does not: the slot digest is in the
    // signing payload, so one changed cost is a different payload.
    let mut altered = received.clone();
    let mut whitelist = emitted.whitelist.clone();
    whitelist.conversions[0].cost_fraction = dec!("0.5");
    altered.cycle_whitelist = Slot::produced(whitelist, now);
    let recomputed = to_hex(&hmac_sha256(&key, altered.signing_payload()?.as_bytes()));
    assert_ne!(altered.signature, recomputed);
    Ok(())
}

/// A whitelist that reached a cell with no record at the centre would be a
/// permission reproducible from nothing. The platform's entry point journals
/// every issue — including the empty ones, which are the fact an operator
/// asking why the desk never installs needs to find.
#[test]
fn issuing_a_whitelist_through_the_platform_journals_what_was_issued() -> Result<()> {
    use qip_events::{EventFilter, Topic};

    let now = start();
    let id = strategy();
    let config = PlatformConfig::default().with_central(CentralConfig {
        arbitrage: Some(arbitrage_policy(&[VENUE])),
        ..CentralConfig::default()
    });
    let (context, _clock) = Context::deterministic(now, config.seed);
    let mut platform = Platform::new(config, context, Telemetry::silent(), universe(), limits())?;
    // Premise: nothing has been distributed yet.
    let distributed = EventFilter::new().topic(Topic::PolicyDistributed);
    assert!(platform.replay_journal(&distributed)?.is_empty());

    let empty = platform.issue_cycle_whitelist(CELL, now)?;
    assert_eq!(
        empty.outcome,
        WhitelistOutcome::NoLiveGrant {
            strategy: id.clone()
        }
    );

    register(platform.central_mut(), &id, CELL)?;
    walk_to(platform.central_mut(), &id, GateStage::Pilot)?;
    issue(platform.central_mut(), &id, CELL, now)?;
    let emitted = platform.issue_cycle_whitelist(CELL, now)?;
    assert!(!emitted.is_empty(), "{}", emitted.describe());

    let recorded = platform.replay_journal(&distributed)?;
    assert_eq!(recorded.len(), 2, "both issues were journaled");
    let bodies: Vec<WhitelistIssue> = recorded
        .iter()
        .map(|event| {
            event
                .decode::<WhitelistIssue>()
                .map(|envelope| envelope.body)
        })
        .collect::<Result<_>>()?;
    assert_eq!(bodies, vec![empty, emitted]);
    Ok(())
}

// --- §35.2: a retirement dispositions the strategy's positions -----------------

/// One order the cell sent for the strategy alone, and the venue's fill of
/// it attributed wholly to that strategy — the shortest path to a lot in the
/// centre's books.
fn strategy_order_and_fill(
    id: &StrategyId,
    order_id: &str,
    side: qip_contracts::message::BookSide,
    quantity: Decimal,
    price: Decimal,
    at: Timestamp,
) -> (qip_mesh::delta::DeltaOrder, qip_contracts::wire::FillRecord) {
    let order = qip_mesh::delta::DeltaOrder {
        order_id: order_id.to_string(),
        strategy: id.clone(),
        object_id: ObjectId::from_string(INSTRUMENT),
        venue: venue(),
        side,
        quantity,
        price,
        simulated: true,
        contributors: vec![qip_contracts::intent::Contributor {
            strategy: id.clone(),
            signed_size: if side == qip_contracts::message::BookSide::Ask {
                quantity
            } else {
                -quantity
            },
            inputs: vec![("book_pressure".to_string(), 1)],
        }],
    };
    let fill = qip_contracts::wire::FillRecord {
        order_id: order_id.to_string(),
        object_id: ObjectId::from_string(INSTRUMENT),
        venue: venue(),
        side,
        quantity,
        price,
        simulated: true,
        at,
        shares: vec![qip_contracts::wire::FillShare {
            strategy: id.clone(),
            quantity,
        }],
    };
    (order, fill)
}

/// Live returns with the drift gone: the same series the lifecycle suite
/// retires on, so the review trips decay and nothing else.
fn decayed_returns() -> Vec<f64> {
    good_returns(11, 60, -0.0002)
}

/// Drive a pilot strategy off capital by decay and then, the default ninety
/// days later and still decaying, to retirement — through `learn_from_cells`
/// alone, exactly as the LEARN edge would. Returns the retiring report.
fn retire_by_decay(platform: &mut Platform, id: &StrategyId) -> Result<LearningReportAt> {
    let demoted_at = start().saturating_add(Duration::from_days(60));
    let demoting = platform.learn_from_cells(
        &[CellOutcome::new(
            id.clone(),
            CELL,
            demoted_at,
            decayed_returns(),
        )],
        demoted_at,
    )?;
    assert_eq!(
        platform.central().factory().stage_of(id),
        GateStage::Shadow,
        "premise: decay demoted the strategy off capital: {:?}",
        demoting.learnings.first().map(|l| &l.review.triggers)
    );
    assert!(
        demoting.dispositions.is_empty(),
        "premise: a demotion that is not a retirement dispositions nothing: {:?}",
        demoting.dispositions
    );

    let retired_at = demoted_at.saturating_add(Duration::from_days(90));
    let retiring = platform.learn_from_cells(
        &[CellOutcome::new(
            id.clone(),
            CELL,
            retired_at,
            decayed_returns(),
        )],
        retired_at,
    )?;
    assert_eq!(
        platform.central().factory().stage_of(id),
        GateStage::Retired,
        "premise: sustained decay at the floor retired the strategy: {:?}",
        retiring.learnings.first().map(|l| &l.review.triggers)
    );
    Ok(LearningReportAt {
        report: retiring,
        retired_at,
    })
}

struct LearningReportAt {
    report: qip_kernel::central::LearningReport,
    retired_at: Timestamp,
}

/// Blueprint §35.2: "on retirement, each position is ... scheduled for
/// unwinding". Before this, `DemotionMonitor::enforce` retired the strategy
/// through the ledger and its lot stayed in the books under a strategy that
/// no longer existed at any rung — the orphan the blueprint calls a
/// reconciliation break — with nothing in the log saying so.
#[test]
fn an_automatic_retirement_schedules_every_lot_the_strategy_holds_for_unwinding_and_journals_it()
-> Result<()> {
    use qip_contracts::message::BookSide;
    use qip_events::{EventFilter, Topic};

    let mut platform = platform()?;
    let id = strategy();
    register(platform.central_mut(), &id, CELL)?;
    walk_to(platform.central_mut(), &id, GateStage::Pilot)?;

    // The strategy buys a hundred at fifty, and the centre attributes it.
    let (order, fill) = strategy_order_and_fill(
        &id,
        "ord-retire-1",
        BookSide::Ask,
        dec!("100"),
        dec!("50"),
        start(),
    );
    let ingestion = platform.ingest_cell_report(
        CellReport::new(CELL, start())
            .with_orders(vec![order])
            .with_fills(vec![fill]),
        start(),
    )?;
    assert!(
        ingestion.settlement.refused.is_empty(),
        "premise: the fill settled: {:?}",
        ingestion.settlement.refused
    );
    let held = platform
        .central()
        .strategy_lot(CELL, &id, INSTRUMENT)
        .copied()
        .ok_or_else(|| qip_core::Error::not_found("the strategy's lot"))?;
    assert_eq!(
        (held.quantity, held.average_price),
        (dec!("100"), dec!("50")),
        "premise: the attribution holds the lot"
    );
    assert!(
        platform.central().scheduled_unwinds().is_empty(),
        "premise: a lot held by a strategy at a rung is not scheduled for anything"
    );
    let positions = EventFilter::new().topic(Topic::PositionUpdated);
    assert!(
        platform.replay_journal(&positions)?.is_empty(),
        "premise: nothing about positions has been journaled yet"
    );

    let LearningReportAt { report, retired_at } = retire_by_decay(&mut platform, &id)?;

    // One disposition, for the retired strategy, naming the one lot.
    assert_eq!(report.dispositions.len(), 1, "{:?}", report.dispositions);
    let DispositionOutcome::Dispositioned(disposition) = &report.dispositions[0] else {
        panic!(
            "the attribution names the lot, so nothing was there to refuse: {:?}",
            report.dispositions[0]
        );
    };
    assert_eq!(disposition.strategy, id);
    assert_eq!(disposition.retired_at, retired_at);
    assert!(
        disposition.rationale.contains("retirement threshold"),
        "the record carries the ledger's own rationale: {}",
        disposition.rationale
    );
    let keys: Vec<&String> = disposition.positions.keys().collect();
    assert_eq!(keys, vec![&format!("{CELL}/{INSTRUMENT}")]);
    let lot = &disposition.positions[&format!("{CELL}/{INSTRUMENT}")];
    assert_eq!(
        (
            lot.cell.as_str(),
            lot.instrument.as_str(),
            lot.quantity,
            lot.average_price
        ),
        (CELL, INSTRUMENT, dec!("100"), dec!("50"))
    );
    // The instruction flattens: a hundred long is sold a hundred, through
    // the cell's own path, and nothing here is an order.
    assert_eq!(
        lot.instruction,
        DispositionInstruction::Unwind {
            flatten_by: dec!("-100")
        }
    );

    // The same record is in the log, decodable, and equal to what the
    // report said — the disposition is reproducible from the log alone.
    let journaled = platform.replay_journal(&positions)?;
    assert_eq!(journaled.len(), 1, "one disposition, journaled once");
    let replayed = journaled[0].decode::<RetirementDisposition>()?.body;
    assert_eq!(&replayed, disposition);

    // And the lot is now listed as awaiting its unwind, from the ledger and
    // the books rather than from any schedule kept beside them.
    let scheduled = platform.central().scheduled_unwinds();
    assert_eq!(
        scheduled
            .get(&id)
            .and_then(|lots| lots.get(&format!("{CELL}/{INSTRUMENT}"))),
        Some(&dec!("-100"))
    );

    // The cell flattens it — a fill the venue confirmed — and the schedule
    // empties by the same arithmetic that moved the lot.
    let later = retired_at.saturating_add(Duration::from_hours(1));
    let (order, fill) = strategy_order_and_fill(
        &id,
        "ord-retire-2",
        BookSide::Bid,
        dec!("100"),
        dec!("52"),
        later,
    );
    platform.ingest_cell_report(
        CellReport::new(CELL, later)
            .with_orders(vec![order])
            .with_fills(vec![fill]),
        later,
    )?;
    assert!(
        platform.central().scheduled_unwinds().is_empty(),
        "the lot was flattened, so nothing is left to unwind: {:?}",
        platform.central().scheduled_unwinds()
    );
    Ok(())
}

/// The other half of §35.2's answer: a position with no owner is a
/// reconciliation break. When the cell's own book and the attribution
/// disagree about what the retired strategy holds, the centre does not
/// schedule an unwind for either number; it records the disagreement, and
/// that record is what the desk reconciles from.
#[test]
fn a_retirement_whose_lots_the_cells_book_and_the_attribution_disagree_on_is_refused_not_guessed()
-> Result<()> {
    use qip_contracts::message::BookSide;
    use qip_events::{EventFilter, Topic};

    let mut platform = platform()?;
    let id = strategy();
    register(platform.central_mut(), &id, CELL)?;
    walk_to(platform.central_mut(), &id, GateStage::Pilot)?;

    // The venue filled a hundred; the cell's book says sixty.
    let (order, fill) = strategy_order_and_fill(
        &id,
        "ord-retire-3",
        BookSide::Ask,
        dec!("100"),
        dec!("50"),
        start(),
    );
    platform.ingest_cell_report(
        CellReport::new(CELL, start())
            .with_positions(vec![position(CELL, &id, INSTRUMENT, dec!("60"))])
            .with_orders(vec![order])
            .with_fills(vec![fill]),
        start(),
    )?;
    assert_eq!(
        platform
            .central()
            .strategy_lot(CELL, &id, INSTRUMENT)
            .map(|lot| lot.quantity),
        Some(dec!("100")),
        "premise: the attribution holds a hundred"
    );
    assert_eq!(
        platform
            .central()
            .reported_positions()
            .map(|p| p.quantity)
            .sum::<Decimal>(),
        dec!("60"),
        "premise: the cell's book claims sixty"
    );

    let LearningReportAt { report, retired_at } = retire_by_decay(&mut platform, &id)?;

    assert_eq!(report.dispositions.len(), 1, "{:?}", report.dispositions);
    let DispositionOutcome::Refused(refusal) = &report.dispositions[0] else {
        panic!(
            "two claims that disagree must be refused, not dispositioned: {:?}",
            report.dispositions[0]
        );
    };
    assert_eq!(refusal.strategy, id);
    assert_eq!(refusal.retired_at, retired_at);
    let discrepancy = refusal
        .discrepancies
        .get(&format!("{CELL}/{INSTRUMENT}"))
        .ok_or_else(|| qip_core::Error::not_found("the disagreeing lot"))?;
    assert_eq!(
        (discrepancy.attributed, discrepancy.reported),
        (dec!("100"), dec!("60"))
    );
    assert!(
        refusal
            .describe()
            .contains("attributed 100, cell reports 60"),
        "{}",
        refusal.describe()
    );

    // The refusal is its own record, and no unwind instruction was written
    // for either number.
    let refusals =
        platform.replay_journal(&EventFilter::new().topic(Topic::ReconciliationCompleted))?;
    assert_eq!(refusals.len(), 1, "the refusal was journaled once");
    assert_eq!(&refusals[0].decode::<DispositionRefused>()?.body, refusal);
    assert!(
        platform
            .replay_journal(&EventFilter::new().topic(Topic::PositionUpdated))?
            .is_empty(),
        "no disposition was guessed"
    );
    Ok(())
}

/// A retired strategy that holds nothing is still recorded as such: the
/// absence of a record would read the same as a retirement nobody
/// dispositioned, and the log is where the desk checks.
#[test]
fn a_retired_strategy_holding_no_lot_is_dispositioned_as_holding_nothing_and_that_is_journaled()
-> Result<()> {
    use qip_events::{EventFilter, Topic};

    let mut platform = platform()?;
    let id = strategy();
    register(platform.central_mut(), &id, CELL)?;
    walk_to(platform.central_mut(), &id, GateStage::Pilot)?;
    assert!(
        platform
            .central()
            .strategy_books()
            .keys()
            .all(|(_, owner, _)| owner != &id),
        "premise: the strategy holds nothing anywhere"
    );

    let LearningReportAt { report, retired_at } = retire_by_decay(&mut platform, &id)?;

    assert_eq!(
        report.dispositions.len(),
        1,
        "a retirement with nothing held is still dispositioned: {:?}",
        report.dispositions
    );
    let DispositionOutcome::Dispositioned(disposition) = &report.dispositions[0] else {
        panic!("nothing to disagree about: {:?}", report.dispositions[0]);
    };
    assert_eq!(disposition.strategy, id);
    assert_eq!(disposition.retired_at, retired_at);
    assert!(disposition.positions.is_empty());
    let journaled = platform.replay_journal(&EventFilter::new().topic(Topic::PositionUpdated))?;
    assert_eq!(journaled.len(), 1);
    assert_eq!(
        &journaled[0].decode::<RetirementDisposition>()?.body,
        disposition
    );
    Ok(())
}

// --- §20.3 through the cycle: the LEARN stage reviews what the cells realised --

/// One session's round trip for the strategy: `quantity` bought at par and
/// sold at par plus whatever moves the day's attributed P&L to `pnl`.
fn round_trip(
    id: &StrategyId,
    day: usize,
    quantity: Decimal,
    pnl: Decimal,
    at: Timestamp,
) -> Result<CellReport> {
    use qip_contracts::message::BookSide;
    let entry = dec!("100");
    let exit = entry
        + pnl
            .checked_div(quantity)
            .ok_or_else(|| qip_core::Error::numeric("a positive quantity divides any P&L"))?;
    let (buy, bought) = strategy_order_and_fill(
        id,
        &format!("ord-session-{day}-buy"),
        BookSide::Ask,
        quantity,
        entry,
        at,
    );
    let (sell, sold) = strategy_order_and_fill(
        id,
        &format!("ord-session-{day}-sell"),
        BookSide::Bid,
        quantity,
        exit,
        at,
    );
    Ok(CellReport::new(CELL, at)
        .with_orders(vec![buy, sell])
        .with_fills(vec![bought, sold]))
}

/// The cycle's own record of what its LEARN stage reviewed, decoded from the
/// log rather than read off the returned report.
fn journaled_reviews(
    platform: &Platform,
) -> Result<Vec<Option<qip_kernel::platform::StrategyReviewJournal>>> {
    use qip_events::{EventFilter, Topic};
    platform
        .replay_journal(&EventFilter::new().topic(Topic::LearningCompleted))?
        .iter()
        .map(|event| {
            event
                .decode::<qip_kernel::platform::CycleJournalEntry>()
                .map(|envelope| envelope.body.strategy_review)
        })
        .collect()
}

/// Blueprint §20.3, "retirement is as automated as promotion", proven
/// through the cycle and the ingest path alone — nothing here calls
/// `learn_from_cells`, `learn`, `review` or `retire`. Before this, every one
/// of those was reached only by a test: `stage_learn` never called the
/// strategy review, no composition root did, and a strategy could decay at
/// the floor for a year in a deployed `qip-api` with the trigger written to
/// catch it never once evaluated. The series the review reads is the
/// centre's own attribution of the fills the cell reported, one session per
/// day, and the LEARN stage's record says how many it reviewed, demoted,
/// retired and dispositioned so the outcome is reproducible from the log.
#[test]
fn the_learn_stage_retires_a_strategy_whose_cells_realised_sustained_decay_and_journals_its_disposition()
-> Result<()> {
    use qip_contracts::message::BookSide;
    use qip_events::{EventFilter, Topic};
    use qip_kernel::platform::StrategyReviewJournal;

    let mut platform = platform()?;
    let id = strategy();
    register(platform.central_mut(), &id, CELL)?;
    walk_to(platform.central_mut(), &id, GateStage::Pilot)?;
    let issued = issue(platform.central_mut(), &id, CELL, start())?;
    let capital = issued.envelope().gross_limit();
    assert!(
        capital.is_positive(),
        "premise: the grant has a gross limit for a return to be a fraction of"
    );
    assert_eq!(
        platform.central().factory().stage_of(&id),
        GateStage::Pilot,
        "premise: the strategy holds capital"
    );
    // A tenth of the grant per leg at par, so a day's return of a percent
    // or so moves the exit price by a few units rather than off the scale.
    let quantity = capital
        .checked_div(dec!("1000"))
        .ok_or_else(|| qip_core::Error::numeric("a thousand divides any grant"))?;

    // Sixty closed sessions in decay: each day's attributed P&L is the day's
    // decayed return on the grant, made by a round trip the venue filled.
    let returns = decayed_returns();
    assert!(
        returns.len() >= 20,
        "premise: enough sessions for decay to be judged at all"
    );
    for (day, realised) in returns.iter().enumerate() {
        let at = start().saturating_add(Duration::from_days(day as i64));
        // The test crosses from the f64 return it wants to the Decimal P&L
        // the fills must realise; the platform under test crosses back.
        let pnl = Decimal::from_f64(realised * capital.to_f64())
            .ok_or_else(|| qip_core::Error::numeric("a finite return"))?;
        let ingestion =
            platform.ingest_cell_report(round_trip(&id, day, quantity, pnl, at)?, at)?;
        assert!(
            ingestion.settlement.refused.is_empty(),
            "premise: session {day} settled: {:?}",
            ingestion.settlement.refused
        );
        assert_eq!(
            ingestion.settlement.fills_settled, 2,
            "premise: both legs of session {day} were billed"
        );
    }
    // Then a lot left open, so the retirement has something to disposition.
    let opened_at = start().saturating_add(Duration::from_days(returns.len() as i64));
    let (order, fill) = strategy_order_and_fill(
        &id,
        "ord-session-open",
        BookSide::Ask,
        quantity,
        dec!("100"),
        opened_at,
    );
    platform.ingest_cell_report(
        CellReport::new(CELL, opened_at)
            .with_orders(vec![order])
            .with_fills(vec![fill]),
        opened_at,
    )?;
    assert_eq!(
        platform
            .central()
            .strategy_lot(CELL, &id, INSTRUMENT)
            .map(|lot| lot.quantity),
        Some(quantity),
        "premise: the attribution holds the open lot"
    );
    let positions = EventFilter::new().topic(Topic::PositionUpdated);
    assert!(
        platform.replay_journal(&positions)?.is_empty(),
        "premise: nothing about positions has been journaled by ingest"
    );

    // Cycle one, the day after the last session closed: decay is judged on
    // the closed sessions and the strategy is pushed off capital.
    let demoting_at = opened_at.saturating_add(Duration::from_days(1));
    let demoting = platform.run_cycle(demoting_at);
    let learn = demoting
        .stage(Stage::Learn)
        .ok_or_else(|| qip_core::Error::not_found("the LEARN stage ran"))?;
    assert_eq!(
        platform.central().factory().stage_of(&id),
        GateStage::Shadow,
        "the LEARN stage demoted the strategy on the sessions its cell realised: {}",
        learn.detail
    );
    assert!(
        learn
            .detail
            .contains("1 strategy(ies) reviewed on realised sessions (1 demoted, 0 retired"),
        "the stage says what its review did: {}",
        learn.detail
    );
    assert!(
        learn.problems.is_empty(),
        "the review ran clean: {:?}",
        learn.problems
    );

    // Cycle two, the retirement threshold later and still decaying: retired
    // without a human, and the open lot scheduled for unwinding.
    let retiring_at = demoting_at.saturating_add(Duration::from_days(90));
    let retiring = platform.run_cycle(retiring_at);
    let learn = retiring
        .stage(Stage::Learn)
        .ok_or_else(|| qip_core::Error::not_found("the LEARN stage ran"))?;
    assert_eq!(
        platform.central().factory().stage_of(&id),
        GateStage::Retired,
        "the LEARN stage retired the strategy after sustained decay at the floor; \
         the stage said: {}",
        learn.detail
    );
    assert!(
        learn
            .detail
            .contains("1 strategy(ies) reviewed on realised sessions (0 demoted, 1 retired, 1 dispositioned, 0 disposition(s) refused, 0 skipped)"),
        "the stage says what its review did: {}",
        learn.detail
    );

    // The disposition is in the log, from the cycle and nothing else.
    let journaled = platform.replay_journal(&positions)?;
    assert_eq!(journaled.len(), 1, "one retirement, dispositioned once");
    let disposition = journaled[0].decode::<RetirementDisposition>()?.body;
    assert_eq!(disposition.strategy, id);
    assert_eq!(disposition.retired_at, retiring_at);
    assert!(
        disposition.rationale.contains("retirement threshold"),
        "the record carries the ledger's own rationale: {}",
        disposition.rationale
    );
    assert_eq!(
        disposition
            .positions
            .get(&format!("{CELL}/{INSTRUMENT}"))
            .map(|lot| lot.instruction),
        Some(DispositionInstruction::Unwind {
            flatten_by: -quantity
        })
    );

    // And the cycle's own entries carry the counts, so the two reviews are
    // reproducible from the journal without the returned reports.
    assert_eq!(
        journaled_reviews(&platform)?,
        vec![
            Some(StrategyReviewJournal {
                reviewed: 1,
                demoted: 1,
                retired: 0,
                dispositioned: 0,
                dispositions_refused: 0,
                skipped: 0,
            }),
            Some(StrategyReviewJournal {
                reviewed: 1,
                demoted: 0,
                retired: 1,
                dispositioned: 1,
                dispositions_refused: 0,
                skipped: 0,
            }),
        ]
    );

    // A retired strategy is finished with: the next cycle reviews nothing
    // and its entry says so by carrying no review at all.
    let after = platform.run_cycle(retiring_at.saturating_add(Duration::from_days(1)));
    let learn = after
        .stage(Stage::Learn)
        .ok_or_else(|| qip_core::Error::not_found("the LEARN stage ran"))?;
    assert!(
        !learn.detail.contains("reviewed on realised sessions"),
        "a retired strategy's sessions are not reviewed again: {}",
        learn.detail
    );
    assert_eq!(journaled_reviews(&platform)?.last(), Some(&None));
    Ok(())
}

// --- ADR 0039: the share a cell's grant manifest carries -----------------------

#[test]
fn a_cells_manifest_names_only_grants_whose_gross_fits_its_share() -> Result<()> {
    // The half of ADR 0039 the plan-only suite cannot reach: the manifest a
    // cell is shipped names the grants the centre holds live for it, and is
    // withheld — not trimmed, not shipped anyway — when those grants already
    // sum past the cell's share under the current plan. A manifest that
    // named them regardless would have the cell derive a share the
    // partitioner never produced.
    let mut plane = plane()?;
    let id = strategy();
    register(&mut plane, &id, CELL)?;
    walk_to(&mut plane, &id, GateStage::Pilot)?;
    let issued = issue(&mut plane, &id, CELL, start())?;
    let envelope = issued.envelope().clone();
    let plan = plane.allocate(0.0, start())?;
    assert_eq!(
        plan.for_cell(CELL),
        envelope.gross_limit(),
        "the premise: the envelope was issued against this plan's gross for the cell"
    );
    let region = "europe-west2".to_string();
    let membership = qip_kernel::central::RegionMembership::new(
        BTreeMap::from([(region.clone(), plan.for_cell(CELL))]),
        BTreeMap::from([(CELL.to_string(), region.clone())]),
    )?;

    let shares = plane.region_shares(&plan, &membership, start())?;
    let share = shares
        .for_cell(CELL)
        .unwrap_or_else(|| panic!("the cell was withheld a share: {:?}", shares.withheld()));
    assert_eq!(share.region(), region);
    assert_eq!(share.amount(), plan.for_cell(CELL));
    assert_eq!(
        share.live_grants(),
        &[envelope.signature().to_string()],
        "the manifest did not name exactly the issued grant"
    );
    assert_eq!(share.named_gross(), envelope.gross_limit());
    assert!(share.named_gross() <= share.amount());
    assert_eq!(share.manifest().live_grants, share.live_grants());

    // A narrower plan — the allocator under a drawdown, say — gives the cell
    // less than its live grant already admits. The cell is withheld, with
    // the reason, rather than shipped a manifest naming a grant its share
    // cannot cover.
    let narrower = qip_capital::allocation::AllocationPlan {
        allocations: plan
            .allocations
            .iter()
            .cloned()
            .map(|mut allocation| {
                allocation.notional -= Decimal::ONE;
                allocation
            })
            .collect(),
        ..plan.clone()
    };
    assert!(
        narrower.for_cell(CELL) < envelope.gross_limit(),
        "the premise: the narrower plan is below the live grant"
    );
    let withheld = plane.region_shares(&narrower, &membership, start())?;
    assert!(
        withheld.for_cell(CELL).is_none(),
        "a manifest was shipped naming grants past the cell's share: {:?}",
        withheld.for_cell(CELL)
    );
    let reason = withheld
        .withheld()
        .get(CELL)
        .unwrap_or_else(|| panic!("the cell was neither shared nor withheld with a reason"));
    assert!(
        reason.contains("past its share") && reason.contains("renewed"),
        "the reason did not say what to do instead: {reason}"
    );
    // And once the grant has expired it no longer counts against the share:
    // the cell is shipped an empty manifest, which its table reads as
    // nothing, rather than being withheld forever on a dead grant.
    let later = envelope.expires_at();
    let after = plane.region_shares(&narrower, &membership, later)?;
    let expired = after.for_cell(CELL).unwrap_or_else(|| {
        panic!(
            "the cell was withheld on an expired grant: {:?}",
            after.withheld()
        )
    });
    assert!(expired.live_grants().is_empty());
    assert_eq!(expired.named_gross(), Decimal::ZERO);
    Ok(())
}

#[test]
fn the_centres_manifests_for_a_regions_cells_never_together_exceed_its_grant_and_each_payload_carries_its_own()
-> Result<()> {
    // The producer's call, end to end at the centre: two cells of one
    // region, each holding a grant this plane issued, and the manifests
    // `grant_manifests` decides for them from the plan it sizes itself. What
    // a cell will derive from its manifest is the gross of the grants it
    // names, so the property is that the two manifests' gross sums to at
    // most the region's grant — and that when it cannot, nothing ships.
    use qip_contracts::policy::{PolicyPayload, Slot};
    let mut plane = plane()?;
    let first = strategy();
    let second = StrategyId::new("central-momentum-2");
    const SECOND_CELL: &str = "cell-lon-2";
    register(&mut plane, &first, CELL)?;
    register(&mut plane, &second, SECOND_CELL)?;
    walk_to(&mut plane, &first, GateStage::Pilot)?;
    walk_to(&mut plane, &second, GateStage::Pilot)?;
    let first_envelope = issue(&mut plane, &first, CELL, start())?.envelope().clone();
    let second_envelope = issue(&mut plane, &second, SECOND_CELL, start())?
        .envelope()
        .clone();
    let plan = plane.allocate(0.0, start())?;
    assert_eq!(
        plan.for_cell(CELL),
        first_envelope.gross_limit(),
        "the premise: the first grant was issued against this plan's gross for its cell"
    );
    assert_eq!(
        plan.for_cell(SECOND_CELL),
        second_envelope.gross_limit(),
        "the premise: the second grant was issued against this plan's gross for its cell"
    );
    let together = plan.for_cell(CELL) + plan.for_cell(SECOND_CELL);
    assert!(
        together.is_positive(),
        "the premise: the plan allocates to both cells"
    );
    let region = "europe-west2";
    let cells = [CELL, SECOND_CELL, "cell-nyc-9"];
    let membership = qip_kernel::central::RegionMembership::parse(&format!(
        "{region}={together}:{CELL},{SECOND_CELL}"
    ))?;
    assert!(
        membership.covering(cells).is_err(),
        "the premise: the third cell is in no region"
    );

    let manifests = plane.grant_manifests(cells, &membership, 0.0, start());
    let mut named_gross = Decimal::ZERO;
    for (cell, envelope) in [(CELL, &first_envelope), (SECOND_CELL, &second_envelope)] {
        let share = match manifests.for_cell(cell) {
            Some(qip_kernel::central::ManifestDecision::Ship(share)) => share,
            other => panic!("{cell} was not shipped a share: {other:?}"),
        };
        assert_eq!(share.region(), region);
        assert_eq!(
            share.live_grants(),
            &[envelope.signature().to_string()],
            "{cell}'s manifest did not name exactly its own grant"
        );
        named_gross += share.named_gross();
        // The slot as the producer places it: a produced manifest naming
        // the grant, on a payload addressed to the cell.
        let mut payload = PolicyPayload::unproduced(1, cell, start());
        let manifest = manifests
            .for_cell(cell)
            .and_then(qip_kernel::central::ManifestDecision::manifest)
            .unwrap_or_else(|| panic!("{cell}'s decision carries no manifest"));
        payload.capital_grants = Slot::produced(manifest, start());
        assert_eq!(
            payload
                .capital_grants
                .value()
                .map(|manifest| manifest.live_grants.clone()),
            Some(vec![envelope.signature().to_string()]),
            "{cell}'s payload does not carry its manifest"
        );
    }
    assert!(
        named_gross <= together,
        "the manifests together name {named_gross} of grants against a grant of {together}"
    );
    match manifests.for_cell("cell-nyc-9") {
        Some(qip_kernel::central::ManifestDecision::Withhold(reason)) => {
            assert!(reason.contains("in no region"), "{reason}");
        }
        other => panic!("a cell in no region was decided as {other:?}"),
    }

    // A grant one unit short of what the plan allocates: the plan is
    // refused whole and neither cell ships a manifest — not the first cell
    // alone, not a scaled pair — with the refusal on each.
    let short = qip_kernel::central::RegionMembership::parse(&format!(
        "{region}={}:{CELL},{SECOND_CELL}",
        together - Decimal::ONE
    ))?;
    let withheld = plane.grant_manifests(cells, &short, 0.0, start());
    for cell in [CELL, SECOND_CELL] {
        match withheld.for_cell(cell) {
            Some(qip_kernel::central::ManifestDecision::Withhold(reason)) => assert!(
                reason.contains("could not be partitioned") && reason.contains("past its grant"),
                "{cell}'s withholding does not carry the refusal: {reason}"
            ),
            other => panic!("{cell} was shipped a share under a grant the plan exceeds: {other:?}"),
        }
        assert_eq!(
            withheld
                .for_cell(cell)
                .and_then(qip_kernel::central::ManifestDecision::manifest),
            None,
            "{cell} was given a manifest under a refused plan"
        );
    }
    Ok(())
}

// --- §23.1 LEVEL 1: the corpus retains a grant, and LEARN measures on it -------

/// The retention gap, closed and proven at the seam that writes it: a day the
/// centre held a live grant and settled nothing is retained as a day of the
/// record, and a day after that grant lapsed is not.
///
/// Before this, `absorb` ran only on a settlement, so the first day left no
/// session at all and was indistinguishable afterwards from the second. The
/// difference matters because one is a return of zero — a fact — and the
/// other is not a return, and anything aligning strategies to one calendar
/// has to fill the gap or throw the day away unless the record keeps them
/// apart.
#[test]
fn a_day_under_a_live_grant_that_settled_nothing_is_retained_and_a_day_after_it_lapsed_is_not()
-> Result<()> {
    let mut plane = plane()?;
    let id = strategy();
    register(&mut plane, &id, CELL)?;
    walk_to(&mut plane, &id, GateStage::Pilot)?;
    let issued = issue(&mut plane, &id, CELL, start())?;
    let grant = issued.envelope().gross_limit();
    assert!(
        issued.envelope().is_live(start()),
        "premise: the grant is live at the instant it was issued"
    );

    // A report the cell sent while holding the grant, carrying no fill at all.
    let mut kill_switch = qip_risk_engine::autonomy::KillSwitch::new();
    let quiet = start().saturating_add(Duration::from_hours(1));
    plane.ingest(
        &halt_gate(),
        CellReport::new(CELL, quiet),
        &mut kill_switch,
        quiet,
    )?;

    // And one three days later, by which time the eight-hour grant has lapsed
    // and nothing has re-issued it.
    let lapsed = start().saturating_add(Duration::from_days(3));
    assert!(
        !issued.envelope().is_live(lapsed),
        "premise: the grant has expired by the second report"
    );
    plane.ingest(
        &halt_gate(),
        CellReport::new(CELL, lapsed),
        &mut kill_switch,
        lapsed,
    )?;

    let calendar = plane.realised_calendar(lapsed.saturating_add(Duration::from_days(1)));
    assert_eq!(
        calendar.day_count(),
        1,
        "one of the two days was under a grant the centre held live"
    );
    let day = start().start_of_day();
    let observed = calendar
        .by_strategy()
        .get(&id)
        .and_then(|days| days.get(&day))
        .copied()
        .ok_or_else(|| qip_core::Error::not_found("the granted day is in the calendar"))?;
    assert_eq!(observed.grant, grant, "the day carries the grant behind it");
    assert_eq!(
        observed.pnl,
        Decimal::ZERO,
        "and no P&L, because nothing settled"
    );
    assert_eq!(
        observed.fraction(),
        Some(0.0),
        "which is a return of zero, not an absence"
    );
    Ok(())
}

/// One session's fills for `id`, sized so the day's attributed P&L is `pnl`.
fn session_fills(
    id: &StrategyId,
    tag: &str,
    quantity: Decimal,
    pnl: Decimal,
    at: Timestamp,
) -> Result<(
    Vec<qip_mesh::delta::DeltaOrder>,
    Vec<qip_contracts::wire::FillRecord>,
)> {
    use qip_contracts::message::BookSide;
    let entry = dec!("100");
    let exit = entry
        + pnl
            .checked_div(quantity)
            .ok_or_else(|| qip_core::Error::numeric("a positive quantity divides any P&L"))?;
    let (buy, bought) = strategy_order_and_fill(
        id,
        &format!("ord-{tag}-buy"),
        BookSide::Ask,
        quantity,
        entry,
        at,
    );
    let (sell, sold) = strategy_order_and_fill(
        id,
        &format!("ord-{tag}-sell"),
        BookSide::Bid,
        quantity,
        exit,
        at,
    );
    Ok((vec![buy, sell], vec![bought, sold]))
}

/// Blueprint §23.1 LEVEL 1 through the cycle: the LEARN stage measures family
/// structure on the days the centre's own corpus retained a grant for, and
/// the cycle's journal carries what it found.
///
/// Nothing here calls `measure`, `family_structure` or the clustering stage.
/// The capability was complete, tested and unreachable, because the corpus
/// could not produce one series per strategy on one calendar: a day that
/// settled nothing left no session, so aligning three strategies to one
/// window would have meant inventing observations for the days they were
/// quiet. One of the three strategies here is quiet on every fifth session,
/// and it is clustered anyway — on a zero it actually earned, under a grant
/// the centre actually held.
#[test]
fn the_learn_stage_measures_family_structure_on_the_days_the_corpus_retained_a_grant() -> Result<()>
{
    use qip_kernel::central::CLUSTERING_WINDOW;

    // Three strategies at one cell, so the cell's headroom has to hold three
    // grants rather than the two the default budget leaves room for. Nothing
    // about the measurement depends on the figure; it is the allocator's
    // refusal, correctly applied, that would otherwise leave the third
    // strategy ungranted and the population too small to correlate.
    let mut config = PlatformConfig::default();
    config.central.per_cell = Decimal::from_int(9_000_000);
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let mut platform = Platform::new(config, context, Telemetry::silent(), universe(), limits())?;
    let ids = [
        StrategyId::new("family-alpha"),
        StrategyId::new("family-beta"),
        StrategyId::new("family-gamma"),
    ];
    for id in &ids {
        register(platform.central_mut(), id, CELL)?;
        walk_to(platform.central_mut(), id, GateStage::Pilot)?;
    }

    let mut grants = Vec::new();
    for id in &ids {
        let issued = issue(platform.central_mut(), id, CELL, start())?;
        grants.push(issued.envelope().gross_limit());
    }
    let quantity = grants[0]
        .checked_div(dec!("1000"))
        .ok_or_else(|| qip_core::Error::numeric("a thousand divides any grant"))?;

    for session in 0..(CLUSTERING_WINDOW as i64) {
        let at = start().saturating_add(Duration::from_days(session));
        let mut orders = Vec::new();
        let mut fills = Vec::new();
        for (index, id) in ids.iter().enumerate() {
            // The grant is re-issued each session, because an envelope lives
            // eight hours and a day under a lapsed one is not a day under a
            // grant.
            issue(platform.central_mut(), id, CELL, at)?;
            // Gamma trades on four sessions in five. The fifth is a day it
            // held the grant and made nothing.
            if index == 2 && session % 5 == 4 {
                continue;
            }
            // Alpha and beta track one factor, gamma another, so the
            // clustering has a structure to find rather than noise.
            let shape = if index < 2 {
                ((session % 11) as f64 - 5.0) * 0.002
            } else {
                ((session % 7) as f64 - 3.0) * 0.002
            };
            let wobble = ((session % 3) as f64 - 1.0) * 0.0003 * ((index + 1) as f64);
            let pnl = Decimal::from_f64((shape + wobble) * grants[index].to_f64())
                .ok_or_else(|| qip_core::Error::numeric("a finite return"))?;
            let (session_orders, session_fills) =
                session_fills(id, &format!("s{session}-{index}"), quantity, pnl, at)?;
            orders.extend(session_orders);
            fills.extend(session_fills);
        }
        let ingestion = platform.ingest_cell_report(
            CellReport::new(CELL, at)
                .with_orders(orders)
                .with_fills(fills),
            at,
        )?;
        assert!(
            ingestion.settlement.refused.is_empty(),
            "premise: session {session} settled: {:?}",
            ingestion.settlement.refused
        );
    }

    // The corpus, before any cycle reads it: three strategies aligned on a
    // window of closed sessions, including the sessions gamma was quiet on.
    let measuring_at = start().saturating_add(Duration::from_days(CLUSTERING_WINDOW as i64));
    let calendar = platform.central().realised_calendar(measuring_at);
    assert_eq!(
        calendar.day_count(),
        CLUSTERING_WINDOW,
        "premise: every session the desk held a grant on is a day of the calendar"
    );
    let quiet_day = start()
        .saturating_add(Duration::from_days(4))
        .start_of_day();
    assert_eq!(
        calendar
            .by_strategy()
            .get(&ids[2])
            .and_then(|days| days.get(&quiet_day))
            .map(|day| (day.pnl, day.fraction())),
        Some((Decimal::ZERO, Some(0.0))),
        "premise: a session gamma held the grant and settled nothing is a return of zero"
    );

    let report = platform.run_cycle(measuring_at);
    let learn = report
        .stage(Stage::Learn)
        .ok_or_else(|| qip_core::Error::not_found("the LEARN stage ran"))?;
    assert!(
        learn
            .detail
            .contains("3 strategy(ies) clustered into 2 family(ies)"),
        "the stage says what it measured: {}",
        learn.detail
    );
    assert!(
        learn.detail.contains(&format!(
            "on {CLUSTERING_WINDOW} closed session(s) (12 stress, 108 calm)"
        )),
        "and over how much, at the decile the window is cut at: {}",
        learn.detail
    );

    // And the cycle's own entry carries it, so the measurement is
    // reproducible from the log without the returned report.
    let journaled: Vec<Option<qip_kernel::central::FamilyStructureJournal>> = platform
        .replay_journal(
            &qip_events::EventFilter::new().topic(qip_events::Topic::LearningCompleted),
        )?
        .iter()
        .map(|event| {
            event
                .decode::<qip_kernel::platform::CycleJournalEntry>()
                .map(|envelope| envelope.body.family_structure)
        })
        .collect::<Result<Vec<_>>>()?;
    let measured = journaled
        .last()
        .and_then(|entry| *entry)
        .ok_or_else(|| qip_core::Error::not_found("the cycle journalled its measurement"))?;
    assert_eq!(measured.strategies, 3);
    assert_eq!(measured.sessions, CLUSTERING_WINDOW);
    assert_eq!(measured.stress_sessions, 12);
    assert_eq!(measured.calm_sessions, CLUSTERING_WINDOW - 12);
    assert_eq!(measured.excluded_unaligned, 0);
    assert_eq!(measured.excluded_flat, 0);
    assert_eq!(measured.pairs_total, 3);
    assert!(
        measured.mean_intra_family_correlation > measured.mean_inter_family_correlation,
        "the two strategies on one factor are filed together: intra {} inter {}",
        measured.mean_intra_family_correlation,
        measured.mean_inter_family_correlation
    );
    Ok(())
}

/// The other half of §23.1 LEVEL 1, and the state of every deployment as this
/// is written: no grant, no measurement, however much the cells settle.
///
/// `CentralPlane::issue` has no production caller — every call site is a test —
/// and it is the only writer of the plane's envelope map, so `retain_grants`
/// retains no day and the calendar the family stage reads stays empty. This
/// runs the cycle with everything else the measurement needs already true:
/// three strategies at pilot, `CLUSTERING_WINDOW` closed sessions, every one
/// settled and attributed, and the same corpus read by the demotion monitor in
/// the same LEARN stage. The returns are shaped on two factors exactly as the
/// test above shapes them, so the population is one a clustering would succeed
/// on. The only thing absent is the grant.
///
/// What it prevents is the repair that would look like progress: supplying a
/// denominator the centre never signed, so that the stage has something to
/// report. A day's return is P&L over the grant it was made under, and a
/// family drawn on an invented denominator is a correlation between two
/// numbers nobody granted — capital structure asserted by arithmetic rather
/// than by two humans. `realised.rs` proves that of one series; this proves it
/// through the cycle, where the fabrication could be put anywhere between the
/// fill and the journal. It is also what would fail first if a stage were ever
/// wired to issue capital for itself.
#[test]
fn the_learn_stage_measures_no_family_structure_on_a_corpus_the_centre_never_granted() -> Result<()>
{
    use qip_kernel::central::CLUSTERING_WINDOW;

    let mut config = PlatformConfig::default();
    config.central.per_cell = Decimal::from_int(9_000_000);
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let mut platform = Platform::new(config, context, Telemetry::silent(), universe(), limits())?;
    let ids = [
        StrategyId::new("ungranted-alpha"),
        StrategyId::new("ungranted-beta"),
        StrategyId::new("ungranted-gamma"),
    ];
    for id in &ids {
        register(platform.central_mut(), id, CELL)?;
        walk_to(platform.central_mut(), id, GateStage::Pilot)?;
    }
    // No `issue` call anywhere below. That is the whole of the difference from
    // the test above, and it is the difference a deployment has.
    for id in &ids {
        assert!(
            platform.central().envelope(CELL, id).is_none(),
            "premise: {id} stands at pilot and holds no envelope"
        );
    }

    // What the allocator would have sized each of these at, used only to shape
    // the P&L into two correlated factors. Nothing reads it as a denominator,
    // which is the point: if anything downstream invents one, the clustering
    // has a population to succeed on and this test fails.
    let would_have_granted = 2_000_000.0_f64;
    let quantity = dec!("2000");
    let mut fills_settled = 0usize;
    for session in 0..(CLUSTERING_WINDOW as i64) {
        let at = start().saturating_add(Duration::from_days(session));
        let mut orders = Vec::new();
        let mut fills = Vec::new();
        for (index, id) in ids.iter().enumerate() {
            let shape = if index < 2 {
                ((session % 11) as f64 - 5.0) * 0.002
            } else {
                ((session % 7) as f64 - 3.0) * 0.002
            };
            let wobble = ((session % 3) as f64 - 1.0) * 0.0003 * ((index + 1) as f64);
            let pnl = Decimal::from_f64((shape + wobble) * would_have_granted)
                .ok_or_else(|| qip_core::Error::numeric("a finite return"))?;
            let (session_orders, session_fills) =
                session_fills(id, &format!("u{session}-{index}"), quantity, pnl, at)?;
            orders.extend(session_orders);
            fills.extend(session_fills);
        }
        let ingestion = platform.ingest_cell_report(
            CellReport::new(CELL, at)
                .with_orders(orders)
                .with_fills(fills),
            at,
        )?;
        assert!(
            ingestion.settlement.refused.is_empty(),
            "premise: session {session} settled: {:?}",
            ingestion.settlement.refused
        );
        fills_settled += ingestion.settlement.fills_settled;
    }
    // Two fills a session each — an entry and an exit — for every strategy on
    // every session of the window. Asserted because a corpus that recorded
    // nothing would satisfy every absence below for the wrong reason.
    assert_eq!(
        fills_settled,
        CLUSTERING_WINDOW * ids.len() * 2,
        "premise: every session's fills were booked by the centre"
    );

    let measuring_at = start().saturating_add(Duration::from_days(CLUSTERING_WINDOW as i64));
    assert_eq!(
        platform.central().live_outcomes(measuring_at).len(),
        ids.len(),
        "premise: all three strategies have closed, settled sessions in the corpus"
    );
    // And the calendar, which is the family stage's only input, has nothing:
    // a settled day whose grant the centre never held is not an observation of
    // a return, because there is no denominator it could be a fraction of.
    let calendar = platform.central().realised_calendar(measuring_at);
    assert!(
        calendar.is_empty(),
        "the calendar holds no day under a grant"
    );
    assert_eq!(calendar.day_count(), 0);
    assert_eq!(calendar.strategy_count(), 0);

    let report = platform.run_cycle(measuring_at);
    let learn = report
        .stage(Stage::Learn)
        .ok_or_else(|| qip_core::Error::not_found("the LEARN stage ran"))?;
    // Matched on `clustered into`, which is `FamilyStructureJournal::describe`'s
    // own wording, and not on `family(ies)`. It was the latter until ADR 0064
    // put a second, unrelated family on this line — the *provenance* family,
    // the sweep a candidate was registered under — and the loose token then
    // made this test fail for a reason that had nothing to do with the
    // correlation clustering it is about. The exact trap
    // `.claude/rules/architecture/01-testing-strategy.md` names: a substring
    // that was unique when it was written and stopped being so without
    // anybody touching this file.
    assert!(
        !learn.detail.contains("clustered into"),
        "the stage measured no family structure: {}",
        learn.detail
    );
    // And the distinguishing positive: the *other* family review did run on
    // this same cycle. Without this the assertion above would pass equally
    // well on a LEARN stage that had stopped saying anything about families
    // at all, which is a different platform from the one under test.
    assert!(
        learn
            .detail
            .contains("strategy family(ies) reviewed against funding standing"),
        "the provenance-family review did not run, so the absence above proves nothing: {}",
        learn.detail
    );

    let entry = platform
        .replay_journal(
            &qip_events::EventFilter::new().topic(qip_events::Topic::LearningCompleted),
        )?
        .last()
        .ok_or_else(|| qip_core::Error::not_found("the cycle journalled an entry"))?
        .decode::<qip_kernel::platform::CycleJournalEntry>()?
        .body;
    // The premise the absence rests on, in the entry itself: this cycle's
    // LEARN did read the realised corpus — it reviewed every strategy in it
    // against the pilot baseline — so the missing measurement is the missing
    // grant and not a stage that never ran.
    let review = entry
        .strategy_review
        .ok_or_else(|| qip_core::Error::not_found("LEARN reviewed the realised sessions"))?;
    assert_eq!(
        review.reviewed + review.skipped,
        ids.len(),
        "premise: every strategy's sessions reached the review this cycle"
    );
    assert_eq!(
        entry.family_structure, None,
        "and no family structure was measured on capital nobody granted"
    );
    Ok(())
}

// --- blueprint §23.4: the horizon gate the LEARN stage arms ------------------

/// The desk's §23.4 statement, with the whole risk budget in one bucket and a
/// single unit in the one every fixture below claims against.
///
/// `deployable` is the pool `Horizon::HoursToDays` is allocated against, and
/// every claim here names that horizon, so a test can make a pool tight or
/// roomy by moving one number without disturbing the sum — which
/// `CapitalPools::new` refuses to let drift.
fn horizon_policy(strategies: &[&StrategyId], deployable: Decimal) -> Result<HorizonPolicy> {
    let inventory = Decimal::from_int(10_000_000)
        .checked_sub(deployable)
        .ok_or_else(|| qip_core::Error::numeric("the split fits inside the budget"))?;
    Ok(HorizonPolicy {
        available_inventory: inventory,
        deployable_capital: deployable,
        capital_not_reserved_for_calls: Decimal::ZERO,
        reserved_capital: Decimal::ZERO,
        claims: strategies
            .iter()
            .map(|strategy| HorizonClaim {
                strategy: (*strategy).clone(),
                source: "research-enrolment".to_string(),
                horizon: Horizon::HoursToDays,
            })
            .collect(),
        despite: None,
    })
}

/// A platform whose central plane carries `policy`, with room at the cell for
/// more than the two grants the default per-cell limit leaves.
fn platform_with_horizons(policy: HorizonPolicy) -> Result<Platform> {
    let mut config = PlatformConfig::default();
    config.central.per_cell = Decimal::from_int(9_000_000);
    config.central.horizons = Some(policy);
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let mut platform = Platform::new(config, context, Telemetry::silent(), universe(), limits())?;
    // R12-RISK-4096: an order on an instrument nothing has priced is refused,
    // so each listed instrument has observed its catalogue price as a close.
    platform.observe_listed_closes(start());
    Ok(platform)
}

/// The arming the LEARN stage journalled on the last cycle.
fn journalled_arming(platform: &Platform) -> Result<Option<HorizonArming>> {
    Ok(platform
        .replay_journal(
            &qip_events::EventFilter::new().topic(qip_events::Topic::LearningCompleted),
        )?
        .last()
        .ok_or_else(|| qip_core::Error::not_found("the cycle journalled an entry"))?
        .decode::<qip_kernel::platform::CycleJournalEntry>()?
        .body
        .horizon_arming)
}

/// Blueprint §23.4 through the cycle: LEARN arms the pool gate on the
/// allocator's own budgets, and a promotion whose bucket is already over its
/// pool is refused rather than trimmed.
///
/// The arithmetic, the seam and the gate were each complete and tested before
/// this, and reachable by nobody — the shape
/// `.claude/rules/domains/risk-and-execution.md` names as a defect rather than
/// a spare part. What is proven here is the call path and nothing else: a real
/// cycle's LEARN stage, the plane's own allocator sizing the proposal book, and
/// the refusal arriving out of `StrategyFactory::promote`.
#[test]
fn a_promotion_whose_bucket_is_over_its_pool_is_refused_once_the_learn_stage_has_armed_the_gate()
-> Result<()> {
    let incumbent = StrategyId::new("horizon-incumbent");
    let candidate = StrategyId::new("horizon-candidate");
    // One currency unit of deployable capital, so any budget at all breaches.
    let mut platform =
        platform_with_horizons(horizon_policy(&[&incumbent, &candidate], dec!("1"))?)?;

    // The incumbent reaches a capital-holding rung *before* the gate is armed,
    // which is the position a desk is really in: the pool was divided after
    // strategies were already drawing on it.
    register(platform.central_mut(), &incumbent, CELL)?;
    walk_to(platform.central_mut(), &incumbent, GateStage::Pilot)?;
    register(platform.central_mut(), &candidate, CELL)?;
    walk_to(platform.central_mut(), &candidate, GateStage::Shadow)?;
    // Both listed instruments priced (decision 33.439): an unpriced one has no
    // proposition, which is unmeasured, which withholds the allocation this
    // test measures.
    platform.observe(tape_before_the_fills(100.0));
    platform.observe(quiet_tape_of("obj-BBB"));

    let report = platform.run_cycle(start());
    let learn = report
        .stage(Stage::Learn)
        .ok_or_else(|| qip_core::Error::not_found("the LEARN stage ran"))?;
    assert!(
        learn
            .detail
            .contains("the §23.4 horizon gate is armed on 2"),
        "the stage says what it armed the gate with: {}",
        learn.detail
    );

    // The premise, and the half that makes the refusal below mean anything: the
    // allocator really did size both strategies, and the figures the gate holds
    // are its sizes rather than a number typed beside the split.
    let arming = journalled_arming(&platform)?
        .ok_or_else(|| qip_core::Error::not_found("the cycle journalled its arming"))?;
    assert_eq!(
        arming.strategies_budgeted, 2,
        "both proposals were sized by the allocator: {arming:?}"
    );
    assert!(
        arming.budgeted > dec!("1"),
        "the budgets the allocator produced exceed the deployable pool, or this \
         test measures nothing: {}",
        arming.budgeted
    );
    let deployable = arming
        .standings
        .iter()
        .find(|standing| standing.bucket.as_str() == "hours_to_days")
        .ok_or_else(|| qip_core::Error::not_found("the contested bucket is reported"))?;
    assert_eq!(deployable.pool, dec!("1"));
    assert_eq!(
        deployable.committed, arming.budgeted,
        "both budgets are charged to the one pool both strategies claimed"
    );

    // And the refusal, out of the ordinary promotion path.
    let approval = dual_approval(
        candidate.as_str(),
        start(),
        "every gate check passed with the evidence attached",
    )?;
    let error = platform
        .central_mut()
        .factory_mut()
        .promote(&candidate, Some(approval), "the gate passed", start())
        .expect_err("an over-committed pool must refuse the promotion");
    assert_eq!(error.code(), "denied", "{error:?}");
    let message = error.to_string();
    assert!(
        message.contains("horizon-candidate"),
        "the refusal names the promotion it is about: {message}"
    );
    assert!(
        message.contains("hours_to_days is over its pool of 1 by"),
        "the refusal names the bucket, its pool and the overdraft: {message}"
    );
    assert!(
        message.contains("will not trim them for you"),
        "and says it declined to trim rather than choosing which strategy goes \
         unfunded: {message}"
    );
    assert_eq!(
        platform.central().factory().stage_of(&candidate),
        GateStage::Shadow,
        "the refusal left the candidate where it was"
    );
    Ok(())
}

/// The other half, without which the test above proves only that something
/// refuses: a gate that refused every promotion would satisfy every assertion
/// in it.
#[test]
fn the_gate_the_learn_stage_arms_admits_a_promotion_the_pools_have_room_for() -> Result<()> {
    let incumbent = StrategyId::new("horizon-incumbent");
    let candidate = StrategyId::new("horizon-candidate");
    // The whole budget deployable: every claim below is at that horizon, and
    // the allocator cannot size more than the budget it was given.
    let mut platform = platform_with_horizons(horizon_policy(
        &[&incumbent, &candidate],
        Decimal::from_int(10_000_000),
    )?)?;
    register(platform.central_mut(), &incumbent, CELL)?;
    walk_to(platform.central_mut(), &incumbent, GateStage::Pilot)?;
    register(platform.central_mut(), &candidate, CELL)?;
    walk_to(platform.central_mut(), &candidate, GateStage::Shadow)?;

    platform.run_cycle(start());
    let arming = journalled_arming(&platform)?
        .ok_or_else(|| qip_core::Error::not_found("the cycle journalled its arming"))?;
    // Premise: the gate really is armed and really is holding figures, so the
    // admission below is a gate passing rather than a gate absent.
    assert_eq!(arming.strategies_budgeted, 2);
    assert!(!arming.is_breached(), "{arming:?}");

    let approval = dual_approval(
        candidate.as_str(),
        start(),
        "every gate check passed with the evidence attached",
    )?;
    platform.central_mut().factory_mut().promote(
        &candidate,
        Some(approval),
        "the gate passed",
        start(),
    )?;
    assert_eq!(
        platform.central().factory().stage_of(&candidate),
        GateStage::Pilot
    );

    // And the verdict is on the record, because a promotion taken over an
    // unresolved horizon disagreement is otherwise indistinguishable afterwards
    // from one taken on agreement.
    let verdict = platform
        .central()
        .factory()
        .ledger()
        .history(&candidate)
        .last()
        .and_then(|entry| entry.horizon.clone())
        .ok_or_else(|| {
            qip_core::Error::not_found("the ledger entry carries the horizon verdict")
        })?;
    assert_eq!(verdict.horizon.as_str(), "hours_to_days");
    assert!(verdict.treatment.contains("deployable capital"));
    assert!(!verdict.decided_over_disagreement());
    Ok(())
}

/// The unfunded commitment liability the platform's own commitment book holds
/// reaches the gate, and the reserved pool has to meet it as well as the
/// positions booked at the years horizon.
///
/// A commitment nobody allocated against is exactly the one that surprises a
/// desk when it is called. The liability is measured at the cycle's instant
/// rather than restated in the policy beside the split: two claims about one
/// number disagree, and the one in configuration would be the one nobody
/// re-derived.
#[test]
fn the_commitment_books_unfunded_total_reaches_the_gate_the_learn_stage_arms() -> Result<()> {
    let candidate = StrategyId::new("horizon-candidate");
    let mut policy = horizon_policy(&[&candidate], Decimal::from_int(9_000_000))?;
    // A million of reserved capital against nine hundred thousand of unfunded
    // commitments, so the years pool has room for the liability and not for
    // much else.
    policy.available_inventory = Decimal::ZERO;
    policy.capital_not_reserved_for_calls = Decimal::ZERO;
    policy.reserved_capital = Decimal::from_int(1_000_000);
    let mut config = PlatformConfig::default();
    config.central.per_cell = Decimal::from_int(9_000_000);
    config.central.horizons = Some(policy);
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let mut universe = universe();
    universe.insert(private_fund(
        "PEF",
        dec!("1000000"),
        dec!("100000"),
        dec!("0"),
        dec!("400000"),
    )?)?;
    let mut platform = Platform::new(config, context, Telemetry::silent(), universe, limits())?;

    register(platform.central_mut(), &candidate, CELL)?;
    walk_to(platform.central_mut(), &candidate, GateStage::Shadow)?;
    platform.run_cycle(start());

    let arming = journalled_arming(&platform)?
        .ok_or_else(|| qip_core::Error::not_found("the cycle journalled its arming"))?;
    assert_eq!(
        arming.liability,
        dec!("900000"),
        "the liability is the commitment book's own unfunded total, not a \
         figure the policy restated: {arming:?}"
    );
    let years = arming
        .standings
        .iter()
        .find(|standing| standing.bucket.as_str() == "years")
        .ok_or_else(|| qip_core::Error::not_found("the years bucket is reported"))?;
    assert_eq!(
        years.committed,
        dec!("900000"),
        "the reserved pool is charged the liability although no strategy \
         budgeted for it"
    );
    // Premise: nothing is budgeted at the years horizon at all, so the charge
    // above is the liability and nothing else.
    assert!(!years.is_breached(), "the reserved pool still covers it");
    assert_eq!(years.headroom()?, dec!("100000"));
    Ok(())
}

/// A private fund, so the platform's commitment book has an unfunded total to
/// charge the reserved pool with.
fn private_fund(
    symbol: &str,
    committed: Decimal,
    called: Decimal,
    distributed: Decimal,
    residual: Decimal,
) -> Result<FinancialObject> {
    FinancialObject::builder(
        ObjectId::from_string(format!("obj-{symbol}")),
        symbol,
        InstrumentType::PrivateEquityFund,
        LiquidityProfile::illiquid(90.0, 250.0),
    )
    .venue("OTC")
    .price(dec!("100"))
    .extension(Extension::PrivateAsset(PrivateAssetDetails {
        vintage_year: 2024,
        committed_capital: committed,
        called_capital: called,
        distributed_capital: distributed,
        residual_value: residual,
        stage: "buyout".to_string(),
        lockup_years: 7.0,
        capital_call_notice_days: 10,
        call_schedule: None,
    }))
    .provenance(DataProvenance::synthetic("administrator", start()))
    .build(start())
}

/// A desk that has stated no §23.4 split arms no gate, and its promotions are
/// exactly what they were before this existed.
///
/// The `MaxExpectedShortfall` shape, avoided from the other side. A plane that
/// armed an empty reconciler would refuse every promotion to a capital-holding
/// rung for want of a claim — a control that reads as protection, fires always,
/// and measured nothing.
#[test]
fn a_desk_that_has_stated_no_horizon_split_arms_no_gate_and_promotes_as_it_did_before() -> Result<()>
{
    let candidate = StrategyId::new("horizon-candidate");
    let mut platform = platform()?;
    // Premise: no policy is stated, which is every deployment as this is
    // written.
    assert_eq!(platform.central().config().horizons, None);
    register(platform.central_mut(), &candidate, CELL)?;
    walk_to(platform.central_mut(), &candidate, GateStage::Shadow)?;

    let report = platform.run_cycle(start());
    let learn = report
        .stage(Stage::Learn)
        .ok_or_else(|| qip_core::Error::not_found("the LEARN stage ran"))?;
    assert!(
        !learn.detail.contains("horizon gate"),
        "the stage arms nothing and says nothing about it: {}",
        learn.detail
    );
    assert_eq!(journalled_arming(&platform)?, None);

    let approval = dual_approval(
        candidate.as_str(),
        start(),
        "every gate check passed with the evidence attached",
    )?;
    platform.central_mut().factory_mut().promote(
        &candidate,
        Some(approval),
        "the gate passed",
        start(),
    )?;
    assert_eq!(
        platform.central().factory().stage_of(&candidate),
        GateStage::Pilot
    );
    assert!(
        platform
            .central()
            .factory()
            .ledger()
            .history(&candidate)
            .last()
            .is_some_and(|entry| entry.horizon.is_none()),
        "no assurance was attached, so the entry records no horizon verdict"
    );
    Ok(())
}

/// A split that does not sum to the risk budget stops the plane at start-up.
///
/// Refused here rather than at the first promotion, because a split that does
/// not sum reaches the lifecycle gate as a refusal of every promotion to a
/// capital-holding rung — indistinguishable, months later, from a book that is
/// genuinely over-committed.
#[test]
fn a_horizon_split_that_does_not_sum_to_the_risk_budget_stops_the_plane_rather_than_the_promotion()
-> Result<()> {
    let candidate = StrategyId::new("horizon-candidate");
    let mut config = CentralConfig::default();
    let mut policy = horizon_policy(&[&candidate], dec!("1"))?;
    // One unit short of the budget the desk configured.
    policy.available_inventory = policy
        .available_inventory
        .checked_sub(dec!("1"))
        .ok_or_else(|| qip_core::Error::numeric("the inventory pool carries a unit to remove"))?;
    config.horizons = Some(policy);
    let error = CentralPlane::new(&[7u8; 32], config).expect_err("the plane refuses to start");
    assert_eq!(error.code(), "invalid", "{error:?}");
    assert!(
        error.message().contains("sum exactly"),
        "the refusal says the pools must sum to the total: {error:?}"
    );

    // And a policy naming no strategy is refused for the opposite reason: it
    // would refuse every promotion for want of a claim, which reads as a
    // control working and is a control with no subject.
    let empty = CentralConfig {
        horizons: Some(horizon_policy(&[], dec!("1"))?),
        ..CentralConfig::default()
    };
    let error = CentralPlane::new(&[7u8; 32], empty).expect_err("the plane refuses to start");
    assert!(error.message().contains("names no strategy"), "{error:?}");
    Ok(())
}

/// A cycle whose arming fails closes the gate rather than leaving the last
/// successful arming in force.
///
/// The defect this pins was found by an independent security review of
/// `27da0c5`, while the gate still had no production producer.
/// `CentralPlane::arm_horizons` attached its assurance only on the success
/// path, so a cycle that could no longer measure the pools went on reconciling
/// promotions against bounds computed from an older liability — the gate
/// stayed green by being out of date. Refusing a promotion is recoverable; the
/// next successful arming lets it through. Admitting one against a liability
/// nobody measured this cycle is not.
///
/// Note what is deliberately NOT asserted: that the assurance is detached.
/// `LifecycleLedger` holds it as an `Option` and `None` is the *ungated*
/// state — the legitimate one for a plane with no stated policy — so a detach
/// would admit every promotion instead of refusing it.
#[test]
fn an_arming_that_fails_refuses_promotions_rather_than_reusing_the_last_successful_one()
-> Result<()> {
    let incumbent = StrategyId::new("horizon-incumbent");
    let candidate = StrategyId::new("horizon-candidate");
    let mut platform =
        platform_with_horizons(horizon_policy(&[&incumbent, &candidate], dec!("1000000"))?)?;
    register(platform.central_mut(), &incumbent, CELL)?;
    walk_to(platform.central_mut(), &incumbent, GateStage::Pilot)?;
    register(platform.central_mut(), &candidate, CELL)?;
    walk_to(platform.central_mut(), &candidate, GateStage::Shadow)?;

    // The premise, and the half without which the refusal below proves nothing:
    // one good cycle arms the gate, and a promotion IS admitted through it. If
    // this ever fails, the assertion after it is passing because the gate was
    // never armed rather than because a failed arming closed it.
    let report = platform.run_cycle(start());
    let learn = report
        .stage(Stage::Learn)
        .ok_or_else(|| qip_core::Error::not_found("the LEARN stage ran"))?;
    assert!(
        learn
            .detail
            .contains("the §23.4 horizon gate is armed on 2"),
        "the premise: a good cycle armed the gate: {}",
        learn.detail
    );

    // Now an arming that fails, at the seam a failing `unfunded_total` reaches:
    // a negative liability, which `CapitalPools::new` refuses by name.
    let failed = platform
        .central_mut()
        .arm_horizons(dec!("-1"), 0.0, start())
        .expect_err("a negative liability must refuse the arming");
    assert!(
        failed.to_string().contains("unfunded_commitments"),
        "the arming failed for the reason this test intends, not another: {failed}"
    );

    // The gate is now closed, not stale. A promotion the FIRST arming would
    // have admitted — the pool is a million against two small budgets — is
    // refused, and the refusal names the arming failure rather than a bucket.
    let approval = dual_approval(
        candidate.as_str(),
        start(),
        "every gate check passed with the evidence attached",
    )?;
    let error = platform
        .central_mut()
        .factory_mut()
        .promote(&candidate, Some(approval), "the gate passed", start())
        .expect_err("a failed arming must close the gate, not leave the old one in force");
    assert_eq!(error.code(), "denied", "{error:?}");
    let message = error.to_string();
    assert!(
        message.contains("could not be armed this cycle"),
        "the refusal says the gate is unarmed rather than naming a pool it did not \
         measure: {message}"
    );
    assert!(
        message.contains("unfunded_commitments"),
        "and carries the arming failure through, so an operator reads why: {message}"
    );
    assert!(
        message.contains("clears itself as soon as one cycle arms"),
        "and says the refusal is recoverable rather than a judgement about the \
         strategy: {message}"
    );
    assert_eq!(
        platform.central().factory().stage_of(&candidate),
        GateStage::Shadow,
        "the refusal left the candidate where it was"
    );
    Ok(())
}

/// The drawdown response shrinks what is charged to the §23.4 pools and leaves
/// the pools themselves at the capital the desk holds.
///
/// The asymmetry is the design, not an oversight, and this test exists because
/// an independent review could not tell the two apart from the code: nothing
/// exercised a non-unit drawdown multiplier through `arm_horizons`, so both
/// readings passed the suite. The pools are a statement of capital held and how
/// liquid it is; the multiplier is an appetite schedule (0.25 at a fifteen per
/// cent drawdown in the shipped one), and a book that has lost fifteen per cent
/// does not hold a quarter of its capital. Scaling the denominator too would
/// put a figure nobody measured on the measuring side of the comparison.
///
/// Both halves are asserted because either alone proves nothing: that the
/// charges moved, and that the pools did not.
#[test]
fn a_drawdown_shrinks_the_charges_and_leaves_the_pools_at_the_capital_the_desk_holds() -> Result<()>
{
    let first = StrategyId::new("horizon-first");
    let second = StrategyId::new("horizon-second");
    // Room in the deployable pool for both budgets, so nothing here turns on a
    // breach; what is measured is the two sides of the comparison.
    let mut platform =
        platform_with_horizons(horizon_policy(&[&first, &second], dec!("4000000"))?)?;
    register(platform.central_mut(), &first, CELL)?;
    register(platform.central_mut(), &second, CELL)?;

    // Premise: the schedule really does respond at the drawdown this test uses.
    // Without this the assertions below would pass on a flat schedule, which is
    // the shape of a test that guards nothing.
    let schedule = qip_capital::allocation::DrawdownSchedule::default();
    assert_eq!(
        schedule.multiplier_at(0.0),
        Decimal::ONE,
        "premise: an undrawn book allocates in full"
    );
    let drawn_multiplier = schedule.multiplier_at(0.15);
    assert!(
        drawn_multiplier.is_positive() && drawn_multiplier < Decimal::ONE,
        "premise: a fifteen per cent drawdown allocates less than in full and \
         more than nothing, so both sides of the comparison are non-trivial: \
         {drawn_multiplier}"
    );

    let full = platform
        .central_mut()
        .arm_horizons(Decimal::ZERO, 0.0, start())?
        .ok_or_else(|| qip_core::Error::not_found("the undrawn arming produced a standing"))?;
    let drawn = platform
        .central_mut()
        .arm_horizons(Decimal::ZERO, 0.15, start())?
        .ok_or_else(|| qip_core::Error::not_found("the drawn arming produced a standing"))?;

    // Premise: the same book was sized both times, and it was sized at all.
    assert_eq!(full.strategies_budgeted, 2, "{}", full.describe());
    assert_eq!(drawn.strategies_budgeted, 2, "{}", drawn.describe());
    assert!(
        full.budgeted.is_positive(),
        "premise: the undrawn arming charged something: {}",
        full.describe()
    );

    // The numerator moved.
    assert!(
        drawn.budgeted < full.budgeted,
        "the drawdown shrank what is charged: {} against {}",
        drawn.budgeted,
        full.budgeted
    );

    // And the denominator did not. Compared bucket by bucket rather than on the
    // total, because a scaling that moved capital between pools while holding
    // the sum would read identically on a total.
    let pools_of = |arming: &HorizonArming| -> BTreeMap<String, Decimal> {
        arming
            .standings
            .iter()
            .map(|standing| (standing.bucket.to_string(), standing.pool))
            .collect()
    };
    let undrawn_pools = pools_of(&full);
    assert_eq!(
        undrawn_pools.get("hours_to_days"),
        Some(&dec!("4000000")),
        "premise: the standings name the desk's stated split: {undrawn_pools:?}"
    );
    assert_eq!(
        pools_of(&drawn),
        undrawn_pools,
        "every pool is the capital the desk holds, whatever the drawdown \
         response is doing to the charges against it"
    );

    // The committed side of the same standings moved, which is what makes the
    // equality above a statement about the pools and not about an empty book.
    let committed_of = |arming: &HorizonArming| -> Option<Decimal> {
        arming
            .standings
            .iter()
            .find(|standing| standing.bucket.to_string() == "hours_to_days")
            .map(|standing| standing.committed)
    };
    let undrawn_committed = committed_of(&full)
        .ok_or_else(|| qip_core::Error::not_found("the undrawn standing names the bucket"))?;
    let drawn_committed = committed_of(&drawn)
        .ok_or_else(|| qip_core::Error::not_found("the drawn standing names the bucket"))?;
    assert!(
        drawn_committed < undrawn_committed,
        "the charge against the bucket fell with the book: {drawn_committed} \
         against {undrawn_committed}"
    );
    Ok(())
}

/// A drawdown deep enough to stop all deployment still charges the unfunded
/// commitment liability against the reserved pool, and the years bucket can
/// still breach.
///
/// This is the case that decides which reading of §23.4 is right. At the
/// schedule's deepest step the multiplier is zero, so the allocator budgets
/// nothing and no charge a drawdown could scale exists. If the pools scaled
/// with it they would all be zero, `CapitalPools::new` would refuse the split
/// by name, the arming would fail and `UnarmedHorizons` would refuse every
/// promotion to a capital-holding rung — a control firing on the claim that the
/// desk holds nothing, at the one drawdown where nothing could breach anyway. A
/// capital call does not shrink because the platform chose to deploy less, so
/// the liability is charged in full against reserved capital the desk still
/// has, and the gate keeps the only judgement it can still usefully make.
#[test]
fn a_drawdown_deep_enough_to_stop_all_deployment_still_charges_the_commitment_liability()
-> Result<()> {
    let first = StrategyId::new("horizon-first");
    let second = StrategyId::new("horizon-second");
    // A reserved pool of a million, taken out of the inventory bucket so the
    // four still sum exactly to the risk budget.
    let mut policy = horizon_policy(&[&first, &second], dec!("1000000"))?;
    policy.available_inventory = policy
        .available_inventory
        .checked_sub(dec!("1000000"))
        .ok_or_else(|| qip_core::Error::numeric("the inventory pool carries the reserve"))?;
    policy.reserved_capital = dec!("1000000");
    let mut platform = platform_with_horizons(policy)?;
    register(platform.central_mut(), &first, CELL)?;
    register(platform.central_mut(), &second, CELL)?;

    // Premise: this drawdown really does stop deployment altogether.
    let schedule = qip_capital::allocation::DrawdownSchedule::default();
    assert_eq!(
        schedule.multiplier_at(0.25),
        Decimal::ZERO,
        "premise: a twenty-five per cent drawdown deploys nothing"
    );

    // Twice the reserved pool, so the breach is unambiguous.
    let arming = platform
        .central_mut()
        .arm_horizons(dec!("2000000"), 0.25, start())?
        .ok_or_else(|| {
            qip_core::Error::not_found(
                "the gate arms in a deep drawdown rather than refusing to measure",
            )
        })?;
    assert_eq!(
        arming.strategies_budgeted,
        0,
        "premise: the allocator sized nothing, so no charge here is a scaled \
         budget: {}",
        arming.describe()
    );
    assert_eq!(
        arming.budgeted,
        Decimal::ZERO,
        "premise: and nothing was charged from the plan: {}",
        arming.describe()
    );

    let years = arming
        .standings
        .iter()
        .find(|standing| standing.bucket.to_string() == "years")
        .ok_or_else(|| qip_core::Error::not_found("the standings name the years bucket"))?;
    assert_eq!(
        years.pool,
        dec!("1000000"),
        "the reserved pool is the capital the desk holds, undisturbed by a \
         deployment schedule: {}",
        arming.describe()
    );
    assert_eq!(
        years.committed,
        dec!("2000000"),
        "and the liability is charged in full against it: {}",
        arming.describe()
    );
    assert!(
        arming.is_breached(),
        "so the gate still finds the book short at the years horizon, which is \
         the only judgement left to make once deployment has stopped: {}",
        arming.describe()
    );
    Ok(())
}

// --- execution cost: the measurement that lets CostOverrun fire ---------------

/// One order the cell sent at `sent`, filled by the venue at `filled`.
///
/// The two prices are separate parameters because that difference is the
/// whole subject: [`strategy_order_and_fill`] above passes one price for
/// both, which is a fill at exactly the price the platform asked for and so
/// a cost of zero — the case that cannot distinguish a working measurement
/// from the constant it replaced.
fn order_filled_away(
    id: &StrategyId,
    order_id: &str,
    side: qip_contracts::message::BookSide,
    quantity: Decimal,
    sent: Decimal,
    filled: Decimal,
    at: Timestamp,
) -> (qip_mesh::delta::DeltaOrder, qip_contracts::wire::FillRecord) {
    let (mut order, mut fill) = strategy_order_and_fill(id, order_id, side, quantity, sent, at);
    order.price = sent;
    fill.price = filled;
    (order, fill)
}

#[test]
fn a_fill_away_from_the_price_the_platform_sent_is_measured_as_execution_cost() -> Result<()> {
    let mut platform = platform()?;
    let id = StrategyId::new("cost-measured");
    register(platform.central_mut(), &id, CELL)?;

    // Bought: sent at 50, filled at 50.10. Paying 0.10 on 50 is 20 basis
    // points, and the sign is positive because the platform paid away.
    let (order, fill) = order_filled_away(
        &id,
        "ord-cost-1",
        qip_contracts::message::BookSide::Ask,
        dec!("100"),
        dec!("50"),
        dec!("50.10"),
        start(),
    );
    let ingestion = platform.ingest_cell_report(
        CellReport::new(CELL, start())
            .with_orders(vec![order])
            .with_fills(vec![fill]),
        start(),
    )?;
    assert!(
        ingestion.settlement.refused.is_empty(),
        "premise: the fill settled: {:?}",
        ingestion.settlement.refused
    );
    assert!(
        ingestion.settlement.breaks.is_empty(),
        "premise: the fill matched an order the centre saw sent: {:?}",
        ingestion.settlement.breaks
    );

    let cost = ingestion.settlement.cost_bps_by_strategy();
    let measured = cost
        .get(id.as_str())
        .copied()
        .ok_or_else(|| qip_core::Error::not_found("the strategy's measured cost"))?;
    assert!(
        (measured - 20.0).abs() < 1e-9,
        "a buy of 100 sent at 50 and filled at 50.10 costs 20bp; the centre measured {measured}"
    );
    Ok(())
}

#[test]
fn price_improvement_is_measured_as_a_negative_cost_rather_than_floored_at_zero() -> Result<()> {
    let mut platform = platform()?;
    let id = StrategyId::new("cost-improved");
    register(platform.central_mut(), &id, CELL)?;

    // The same trade filled *better* than it was sent: bought at 49.90 having
    // asked for 50. Floored at zero this would read as break-even, and a
    // series of improvements would then bias the mean upward toward the
    // overrun the kill condition watches for.
    let (order, fill) = order_filled_away(
        &id,
        "ord-cost-2",
        qip_contracts::message::BookSide::Ask,
        dec!("100"),
        dec!("50"),
        dec!("49.90"),
        start(),
    );
    let ingestion = platform.ingest_cell_report(
        CellReport::new(CELL, start())
            .with_orders(vec![order])
            .with_fills(vec![fill]),
        start(),
    )?;
    let measured = ingestion
        .settlement
        .cost_bps_by_strategy()
        .get(id.as_str())
        .copied()
        .ok_or_else(|| qip_core::Error::not_found("the strategy's measured cost"))?;
    assert!(
        (measured + 20.0).abs() < 1e-9,
        "a buy filled 0.10 below the price sent is 20bp of improvement, so -20; measured \
         {measured}"
    );
    Ok(())
}

#[test]
fn a_sale_filled_below_the_price_sent_costs_rather_than_earns() -> Result<()> {
    let mut platform = platform()?;
    let id = StrategyId::new("cost-sold");
    register(platform.central_mut(), &id, CELL)?;

    // The sign convention is the half of this measurement a wrong guess
    // would invert silently: selling *below* what you asked is paying away
    // exactly as buying above it is. Without this case a cost function that
    // ignored the side would pass the buy tests above and read every sale
    // backwards, turning a venue that fills sales badly into a strategy that
    // looks cheap to trade.
    let (order, fill) = order_filled_away(
        &id,
        "ord-cost-3",
        qip_contracts::message::BookSide::Bid,
        dec!("100"),
        dec!("50"),
        dec!("49.90"),
        start(),
    );
    let ingestion = platform.ingest_cell_report(
        CellReport::new(CELL, start())
            .with_orders(vec![order])
            .with_fills(vec![fill]),
        start(),
    )?;
    let measured = ingestion
        .settlement
        .cost_bps_by_strategy()
        .get(id.as_str())
        .copied()
        .ok_or_else(|| qip_core::Error::not_found("the strategy's measured cost"))?;
    assert!(
        (measured - 20.0).abs() < 1e-9,
        "a sale of 100 asked at 50 and filled at 49.90 costs 20bp; measured {measured}"
    );
    Ok(())
}

#[test]
fn the_cost_overrun_kill_condition_fires_on_a_measured_overrun_and_holds_within_tolerance()
-> Result<()> {
    // The test this whole measurement exists for. `KillCondition::CostOverrun`
    // compares the realised cost against a modelled figure plus a tolerance,
    // and the centre used to hand it the literal `0.0` — so the comparison was
    // `0.0 > modelled + tolerance`, false for every non-negative modelled cost
    // anyone would write. The condition shipped inside kill-condition sets,
    // read as protection, and could not fire. What follows drives a real fill
    // through `ingest_cell_report` and reads the cost back off
    // `live_outcomes`, which is the path `stage_learn` reads.
    let mut platform = platform()?;
    let id = StrategyId::new("cost-overrun");
    register(platform.central_mut(), &id, CELL)?;
    walk_to(platform.central_mut(), &id, GateStage::Pilot)?;
    issue(platform.central_mut(), &id, CELL, start())?;

    // Bought 100 sent at 50, filled at 50.25: 50 basis points paid away.
    let (order, fill) = order_filled_away(
        &id,
        "ord-overrun-1",
        qip_contracts::message::BookSide::Ask,
        dec!("100"),
        dec!("50"),
        dec!("50.25"),
        start(),
    );
    let ingestion = platform.ingest_cell_report(
        CellReport::new(CELL, start())
            .with_orders(vec![order])
            .with_fills(vec![fill]),
        start(),
    )?;
    assert!(
        ingestion.settlement.refused.is_empty() && ingestion.settlement.breaks.is_empty(),
        "premise: the fill settled cleanly: {:?} {:?}",
        ingestion.settlement.refused,
        ingestion.settlement.breaks
    );

    // The day must be closed before the series will report it: a day still
    // being traded is not a return yet, and the same rule governs the cost.
    let next_day = start().saturating_add(Duration::from_days(1));
    let outcomes = platform.central().live_outcomes(next_day);
    let outcome = outcomes
        .iter()
        .find(|outcome| outcome.strategy == id)
        .ok_or_else(|| qip_core::Error::not_found("the strategy's live outcome"))?;
    assert!(
        (outcome.realised_cost_bps - 50.0).abs() < 1e-9,
        "the measured cost did not reach the outcome the LEARN stage reads: {}",
        outcome.realised_cost_bps
    );

    let observation = qip_lifecycle::demotion::LiveObservation {
        strategy: id.clone(),
        at: next_day,
        returns: Vec::new(),
        realised_loss: Decimal::ZERO,
        peak_to_trough_drawdown: 0.0,
        consecutive_losing_days: 0,
        realised_cost_bps: outcome.realised_cost_bps,
        envelope: None,
    };

    // Veto: modelled 10bp with 5bp of tolerance is breached by 50bp.
    let breached = qip_lifecycle::evidence::KillCondition::CostOverrun {
        modelled_bps: 10.0,
        tolerance_bps: 5.0,
    }
    .breach(&observation)
    .ok_or_else(|| qip_core::Error::not_found("the breach the overrun should have raised"))?;
    assert!(
        breached.contains("50.00") && breached.contains("10.00"),
        "the breach does not name the measured cost and the modelled one: {breached}"
    );

    // Pass: the same measured cost inside a tolerance a desk actually set.
    // Without this half the test would pass against a condition that fired on
    // everything, which is the failure mode a veto-only fixture cannot see.
    assert!(
        qip_lifecycle::evidence::KillCondition::CostOverrun {
            modelled_bps: 45.0,
            tolerance_bps: 10.0,
        }
        .breach(&observation)
        .is_none(),
        "50bp measured against a modelled 45bp with 10bp of tolerance is within the band and \
         must not demote"
    );
    Ok(())
}

#[test]
fn the_cost_of_a_settlement_is_weighted_by_quantity_and_not_a_mean_of_the_fills() -> Result<()> {
    // Two fills of very different size, costing very differently. A plain
    // mean of the two costs is 55bp; weighted by the quantity that actually
    // paid it, it is 14bp. Every other test in this group uses one fill, and
    // against one fill the two arithmetics agree — so without this case a
    // mean-of-fills would pass the lot while overstating the cost of any
    // strategy that does one small bad trade among many good ones, which is
    // the shape that would demote a working strategy.
    let mut platform = platform()?;
    let id = StrategyId::new("cost-weighted");
    register(platform.central_mut(), &id, CELL)?;

    // 1000 bought at 50, filled at 50.02 → 4bp.
    let (big_order, big_fill) = order_filled_away(
        &id,
        "ord-weight-1",
        qip_contracts::message::BookSide::Ask,
        dec!("1000"),
        dec!("50"),
        dec!("50.02"),
        start(),
    );
    // 100 bought at 50, filled at 50.53 → 106bp.
    let (small_order, small_fill) = order_filled_away(
        &id,
        "ord-weight-2",
        qip_contracts::message::BookSide::Ask,
        dec!("100"),
        dec!("50"),
        dec!("50.53"),
        start(),
    );
    let ingestion = platform.ingest_cell_report(
        CellReport::new(CELL, start())
            .with_orders(vec![big_order, small_order])
            .with_fills(vec![big_fill, small_fill]),
        start(),
    )?;
    assert_eq!(
        ingestion.settlement.fills_settled, 2,
        "premise: both fills settled, so the mean has two terms to disagree about"
    );

    let measured = ingestion
        .settlement
        .cost_bps_by_strategy()
        .get(id.as_str())
        .copied()
        .ok_or_else(|| qip_core::Error::not_found("the strategy's measured cost"))?;
    let weighted = (4.0 * 1000.0 + 106.0 * 100.0) / 1100.0;
    assert!(
        (measured - weighted).abs() < 1e-9,
        "the cost should be the quantity-weighted {weighted:.4}bp, not the mean of the fills \
         (55bp); measured {measured}"
    );
    Ok(())
}

// --- the dual approval that lets a strategy reach a capital-holding rung ------

/// Walk a strategy to `Shadow`, the rung below the first that needs signing.
///
/// Stops there on purpose: everything below `Pilot` is admitted on evidence
/// alone, so this is the state in which the approval route is the only way up
/// and the tests below are about that route rather than about the ladder.
fn walk_to_shadow(platform: &mut Platform, id: &StrategyId) -> Result<()> {
    register(platform.central_mut(), id, CELL)?;
    walk_to(platform.central_mut(), id, GateStage::Shadow)
}

fn operator(name: &str, at: Timestamp) -> qip_risk_engine::autonomy::OperatorIdentity {
    qip_risk_engine::autonomy::OperatorIdentity::verified(name, "hardware-token", at)
}

const WHY: &str = "the pilot evidence was reviewed against the shadow record";

#[test]
fn one_signature_does_not_promote_and_a_second_from_the_same_person_is_refused() -> Result<()> {
    // The property the whole route exists for. `Pilot` is a rung that holds
    // capital, and one person must not be able to put a strategy on it —
    // including by signing twice from two sessions, which is the shape a
    // single-signer bypass would actually take.
    let mut platform = platform()?;
    let id = StrategyId::new("dual-approval");
    walk_to_shadow(&mut platform, &id)?;
    assert_eq!(
        platform.central().factory().stage_of(&id),
        GateStage::Shadow,
        "premise: the strategy is one rung below the first that needs signing"
    );

    let first = platform.approve_promotion(&id, &operator("ops-dana", start()), WHY, start())?;
    assert_eq!(first.outcome, "awaiting_countersignature");
    assert_eq!(
        platform.central().factory().stage_of(&id),
        GateStage::Shadow,
        "one signature moved the strategy; a dual approval is not dual if the first one acts"
    );

    let again = platform
        .approve_promotion(&id, &operator("ops-dana", start()), WHY, start())
        .expect_err("the same operator signing twice is not two approvers");
    assert!(
        again
            .message()
            .contains("a second session is not a second person"),
        "the refusal does not say why one person cannot be two: {}",
        again.message()
    );
    assert_eq!(
        platform.central().factory().stage_of(&id),
        GateStage::Shadow,
        "signing twice promoted the strategy"
    );
    Ok(())
}

#[test]
fn the_two_promotion_signatures_are_held_to_one_rationale_floor() -> Result<()> {
    // The defect this prevents, and it shipped. `Approval::new` refuses a
    // first rationale under ten trimmed characters. `Approval::countersigned_by`
    // checks none — it cannot, it is never handed the second rationale — and
    // the countersigning arm wrote the second signer's string onto
    // `PromotionApprovalEntry.rationale` and passed it down through
    // `factory().promote` to the lifecycle ledger, neither of which validates
    // it either. So the first signer had to argue and the second could write
    // "x", on the act that puts capital behind a strategy, and the second
    // signer's text is the one the record keeps.
    //
    // Found while fixing the same defect on `reinstate_venue` and then again
    // on `approve_recalibration`. Three sites, one check.
    let mut platform = platform()?;
    let id = StrategyId::new("dual-approval-rationale");
    walk_to_shadow(&mut platform, &id)?;
    // Premise: the strategy is at the rung where a signature is what moves it,
    // so a refusal below is about the rationale and not about the ladder.
    assert_eq!(
        platform.central().factory().stage_of(&id),
        GateStage::Shadow,
        "premise: the strategy is one rung below the first that needs signing"
    );

    // Premise: the floor is real on the *first* signature and it is ten
    // trimmed characters. Asserted against `Approval::new`'s own refusal
    // rather than against the kernel's mirrored constant, so the two signers
    // cannot silently come to be held to different numbers.
    //
    // **The two strings below are the whole of that proof, and until
    // 2026-09-14 they were not.** This premise passed `"  fine  "` — four
    // trimmed characters — and the countersignature `"   x   "`, one. Both
    // sit so far below either floor that the kernel's constant was free to
    // move: a review dropped it from ten to five and all three tests that
    // claim to hold it stayed green, so the second signer could have been
    // held to half the first signer's bar with nothing catching it. Nine
    // trimmed characters must be refused and exactly ten admitted at *both*
    // signatures, which pins each floor from both sides and so pins them
    // equal.
    const BELOW_FLOOR: &str = "  lot fixed  ";
    const AT_FLOOR: &str = "  grid fixed  ";
    assert_eq!(BELOW_FLOOR.trim().len(), 9);
    assert_eq!(AT_FLOOR.trim().len(), 10);

    let short = platform
        .approve_promotion(&id, &operator("ops-dana", start()), BELOW_FLOOR, start())
        .expect_err("a rationale one character below the floor signed the first half");
    assert!(
        short
            .message()
            .contains("state a rationale somebody can review later"),
        "the first signature was refused for some other reason: {}",
        short.message()
    );

    // And admitted at exactly the floor, which pins `Approval::new`'s number
    // from above: a contracts-side floor of eleven fails here rather than
    // silently holding the first signer to a bar the second is not.
    platform.approve_promotion(&id, &operator("ops-dana", start()), AT_FLOOR, start())?;

    // The countersignature, one character below the same floor. Trimmed, so
    // padding it with spaces does not buy a signer past the bar.
    let thin = platform
        .approve_promotion(&id, &operator("ops-ravi", start()), BELOW_FLOOR, start())
        .expect_err("a countersignature below the floor put capital behind a strategy");
    assert!(
        thin.message().contains("must state a rationale"),
        "the countersignature was refused for some other reason: {}",
        thin.message()
    );
    assert!(
        thin.message().contains("promotion"),
        "the refusal does not name which signature is short: {}",
        thin.message()
    );

    // The consequence, which is the half that matters. A test asserting only
    // the refusal would pass against an implementation that promoted first
    // and complained afterwards.
    assert_eq!(
        platform.central().factory().stage_of(&id),
        GateStage::Shadow,
        "a countersignature with an unreviewable rationale promoted the strategy anyway"
    );
    assert!(
        !platform.central().factory().holds_capital(&id),
        "a refused countersignature put the strategy on a capital-holding rung"
    );
    // The admitting half, which does double duty. Without it this test passes
    // against an `approve_promotion` that refuses every countersignature —
    // a floor nobody can clear rather than a floor. And because it *promotes*
    // rather than reporting `awaiting_countersignature`, it also proves the
    // first signature survived the refusal above: a refusal on the floor is
    // not a refusal of the pair, so the second signer restates their reason
    // rather than sending the first back to sign again.
    let done =
        platform.approve_promotion(&id, &operator("ops-ravi", start()), AT_FLOOR, start())?;
    assert_eq!(done.outcome, "promoted", "detail: {:?}", done.detail);
    assert_eq!(
        done.approver, "ops-dana",
        "the first signature was discarded by the refused countersignature and this is a \
         fresh pair"
    );
    assert_eq!(done.second_approver.as_deref(), Some("ops-ravi"));
    assert_eq!(
        done.rationale.trim().len(),
        AT_FLOOR.trim().len(),
        "the record does not carry the second signer's own text"
    );
    Ok(())
}

#[test]
fn two_operators_carry_the_strategy_onto_the_rung_and_the_gate_still_rules() -> Result<()> {
    // The pass half. Without it every test here would be satisfied by a route
    // that refuses everything, which is the failure a veto-only fixture
    // cannot see.
    let mut platform = platform()?;
    let id = StrategyId::new("dual-approval-pass");
    walk_to_shadow(&mut platform, &id)?;
    assert!(
        !platform.central().factory().holds_capital(&id),
        "premise: the strategy holds no capital at Shadow"
    );

    platform.approve_promotion(&id, &operator("ops-dana", start()), WHY, start())?;
    let done = platform.approve_promotion(&id, &operator("ops-ravi", start()), WHY, start())?;

    assert_eq!(done.outcome, "promoted", "detail: {:?}", done.detail);
    assert_eq!(done.approver, "ops-dana");
    assert_eq!(done.second_approver.as_deref(), Some("ops-ravi"));
    assert_eq!(
        platform.central().factory().stage_of(&id),
        GateStage::Pilot,
        "two approvers signed and the strategy did not reach the rung"
    );
    assert!(
        platform.central().factory().baseline(&id).is_some(),
        "reaching the pilot rung did not write the baseline the demotion monitor needs; the \
         interlock this route exists to close is still open"
    );
    Ok(())
}

#[test]
fn a_stale_first_signature_is_discarded_rather_than_countersigned() -> Result<()> {
    // Two signatures far apart are two people agreeing about two different
    // states of the world. The first is dropped and named, so the pair start
    // again on today's evidence rather than completing yesterday's agreement.
    let mut platform = platform()?;
    let id = StrategyId::new("dual-approval-stale");
    walk_to_shadow(&mut platform, &id)?;

    platform.approve_promotion(&id, &operator("ops-dana", start()), WHY, start())?;
    let much_later = start().saturating_add(Duration::from_days(2));
    let refused = platform
        .approve_promotion(&id, &operator("ops-ravi", much_later), WHY, much_later)
        .expect_err("a countersignature two days later is not a review of the same decision");
    assert!(
        refused.message().contains("must follow within"),
        "the refusal does not name the window: {}",
        refused.message()
    );
    assert_eq!(
        platform.central().factory().stage_of(&id),
        GateStage::Shadow
    );

    // And the stale signature is gone rather than lying in wait: a fresh
    // countersignature now starts a new pair instead of completing the old
    // one, which is what "discarded" has to mean to be worth anything.
    let fresh =
        platform.approve_promotion(&id, &operator("ops-ravi", much_later), WHY, much_later)?;
    assert_eq!(
        fresh.outcome, "awaiting_countersignature",
        "the discarded signature was still there and this completed it"
    );
    assert_eq!(fresh.approver, "ops-ravi");
    Ok(())
}

#[test]
fn a_stale_credential_cannot_sign_a_promotion_that_puts_capital_to_work() -> Result<()> {
    let mut platform = platform()?;
    let id = StrategyId::new("dual-approval-credential");
    walk_to_shadow(&mut platform, &id)?;

    // Authenticated this morning, signing this afternoon. A session token is
    // not evidence that the person named on the record is at the keyboard.
    let long_ago = start().saturating_sub(Duration::from_hours(4));
    let refused = platform
        .approve_promotion(&id, &operator("ops-dana", long_ago), WHY, start())
        .expect_err("a four-hour-old credential is not fresh enough to move capital");
    assert!(
        refused.message().contains("re-authenticate"),
        "the refusal does not say what to do: {}",
        refused.message()
    );

    // The premise that makes the above about freshness and not about the
    // operator: the same person with a fresh credential is admitted.
    let accepted = platform.approve_promotion(&id, &operator("ops-dana", start()), WHY, start())?;
    assert_eq!(accepted.outcome, "awaiting_countersignature");
    Ok(())
}

#[test]
fn a_rung_that_needs_no_signature_refuses_one_rather_than_accepting_it() -> Result<()> {
    // Signing for a rung the gate admits on evidence alone is refused, so an
    // operator is never taught that their signature is what moved a strategy
    // up a rung that takes none.
    let mut platform = platform()?;
    let id = StrategyId::new("dual-approval-unsigned-rung");
    register(platform.central_mut(), &id, CELL)?;
    assert_eq!(
        platform.central().factory().stage_of(&id),
        GateStage::Candidate,
        "premise: the strategy is at a rung whose next takes no approval"
    );

    let refused = platform
        .approve_promotion(&id, &operator("ops-dana", start()), WHY, start())
        .expect_err("the holdout rung takes no human approval");
    assert!(
        refused.message().contains("takes no human approval"),
        "the refusal does not say why: {}",
        refused.message()
    );
    Ok(())
}

// --- blueprint §12.3's fifth row, through the cycle (ADR 0064) ---------------

/// A feature catalogue wide enough for the generator not to starve: at least
/// two features of every type, so a type-preserving choice always has
/// somewhere to go. The same shape `tests/foundry.rs` uses, because the
/// population under test has to be one the production search could mint.
fn family_catalogue(on: &ObjectId) -> Result<qip_strategy::catalogue::FeatureCatalogue> {
    use qip_strategy::ir::Type;
    let mut catalogue = qip_strategy::catalogue::FeatureCatalogue::new();
    for (name, value_type) in [
        ("microprice", Type::Exact),
        ("mid", Type::Exact),
        ("spread", Type::Exact),
        ("imbalance", Type::Statistic),
        ("volatility", Type::Statistic),
        ("momentum", Type::Statistic),
        ("trades", Type::Count),
        ("cancels", Type::Count),
        ("halted", Type::Flag),
        ("auction", Type::Flag),
    ] {
        catalogue.declare(FeatureKey::new(name, on.clone()), value_type)?;
    }
    Ok(catalogue)
}

/// Register `count` candidates under `lineage` through the production path:
/// a `StrategyFoundry` searches, and its `register` hands the survivors to the
/// factory with the search's own trial count attached.
///
/// Through the foundry and not `StrategyFactory::register` directly, because
/// the family the review reads is the *provenance* family — the sweep's
/// lineage — and the foundry is what mints it. A test that named the family
/// itself would prove the review can read a name a test wrote.
fn register_family(platform: &mut Platform, lineage: &str, count: usize) -> Result<()> {
    use qip_evolution::grammar::Grammar;
    use qip_evolution::palette::FeaturePalette;
    use qip_kernel::central::foundry::{HoldoutInputs, StrategyFoundry};

    let on = ObjectId::from_string("obj-AAA");
    let catalogue = family_catalogue(&on)?;
    let grammar = Grammar::over(FeaturePalette::from_catalogue(&catalogue, &on)?);
    let mut foundry = StrategyFoundry::new(
        catalogue,
        grammar,
        CELL,
        venue(),
        lineage,
        // One seed per lineage, so two families are two different searches
        // rather than the same strategies under two names.
        u64::from(lineage.len() as u32) * 7 + 3,
    )?;
    foundry.search(count.max(1) * 4)?;
    let pending: Vec<StrategyId> = foundry
        .pending()
        .iter()
        .take(count)
        .map(|candidate| candidate.id().clone())
        .collect();
    assert_eq!(
        pending.len(),
        count,
        "premise: the search produced {count} compilable candidates for {lineage}"
    );
    for strategy in pending {
        foundry.register(
            platform.central_mut().factory_mut(),
            &strategy,
            HoldoutInputs {
                returns: good_returns(9, 300, 0.0018),
                in_sample_folds: vec![vec![0.001; 40]],
                out_of_sample_folds: vec![vec![0.0006; 20]],
                periods_per_year: 252.0,
                cross_validation: honest_cross_validation(300)?,
                leakage: clean_leakage_audit(),
                manifest: fixture_manifest()?,
            },
            start(),
        )?;
    }
    Ok(())
}

/// Every family-allocation review this process journalled, in stream order.
///
/// Read from the journal, which carries the bodies typed. `filter_map` on the
/// decode rather than `?`, because the topic carries two bodies and a
/// `MisallocationFinding` is not a review.
fn family_reviews(
    platform: &Platform,
) -> Result<Vec<qip_kernel::family_review::FamilyAllocationReview>> {
    use qip_events::{EventFilter, Topic};
    Ok(platform
        .replay_journal(&EventFilter::new().topic(Topic::FamilyAllocationReviewed))?
        .iter()
        .filter_map(|envelope| {
            envelope
                .decode::<qip_kernel::family_review::FamilyAllocationReview>()
                .ok()
                .map(|decoded| decoded.body)
        })
        .collect())
}

/// The deduplication keys the **event log** holds on the family-review topic.
///
/// The log and not the journal, because the log is what spans a restart and
/// the journal is this process's own — a test that counted journal records
/// would see a restarted platform as having written nothing, which is the
/// opposite of the property under test. Keys and not decoded bodies, because
/// the log stores the sealed frame and `AnyEvent::decode` reads the frame
/// rather than the body inside it; `dedup_key` is the exact string
/// `journal_once` consults, so this is the set the suppression is made of.
fn family_review_keys(platform: &Platform) -> Result<Vec<String>> {
    use qip_events::Topic;
    let mut out = Vec::new();
    platform.event_log().replay(|event| {
        if event.topic == Topic::FamilyAllocationReviewed {
            out.push(event.dedup_key());
        }
        Ok(())
    })?;
    Ok(out)
}

#[test]
fn the_learn_stage_reviews_family_allocation_on_a_population_the_foundry_actually_registered()
-> Result<()> {
    // Blueprint §12.3's fifth row reaching the cycle. Two sweeps register
    // candidates through `StrategyFoundry::register` — the production path —
    // and the LEARN stage measures where each family stands and puts it on
    // the record.
    //
    // What this does NOT assert is as much the point as what it does: no
    // weight, grant, budget or bound moves, because there is no code path
    // that would (ADR 0064). The review is a measurement and a record.
    let mut platform = platform()?;

    // Premise: before any family is registered, the review has nothing to
    // journal — so a record found afterwards is this population's and not
    // something the cycle writes unconditionally.
    let quiet = platform.run_cycle(start());
    let quiet_learn = quiet
        .stage(Stage::Learn)
        .ok_or_else(|| qip_core::Error::not_found("the LEARN stage ran"))?;
    assert!(
        !quiet_learn
            .detail
            .contains("reviewed against funding standing"),
        "an empty population journalled a family review: {}",
        quiet_learn.detail
    );
    assert!(
        family_reviews(&platform)?.is_empty(),
        "premise: no family review is on the record yet"
    );

    register_family(&mut platform, "sweep-alpha", 2)?;
    register_family(&mut platform, "sweep-omega", 3)?;
    assert_eq!(
        platform.central().factory().candidates().count(),
        5,
        "premise: the foundry registered five candidates across two families"
    );
    assert_eq!(
        platform.family_standings().len(),
        2,
        "premise: the factory groups them into exactly two families"
    );

    let cycle = platform.run_cycle(start().saturating_add(Duration::from_mins(5)));
    let learn = cycle
        .stage(Stage::Learn)
        .ok_or_else(|| qip_core::Error::not_found("the LEARN stage ran"))?;
    assert!(
        learn.detail.contains(
            "2 strategy family(ies) reviewed against funding standing, 0 of \
             them funded"
        ),
        "the LEARN stage did not report the family review: {}",
        learn.detail
    );
    // Both families by name, and the counts that distinguish them, so a
    // review that found one family twice would fail here.
    assert!(
        learn.detail.contains("sweep-alpha (2 member(s), 0 funded)"),
        "the first sweep is not named on the cycle: {}",
        learn.detail
    );
    assert!(
        learn.detail.contains("sweep-omega (3 member(s), 0 funded)"),
        "the second sweep is not named on the cycle: {}",
        learn.detail
    );

    let records = family_reviews(&platform)?;
    assert_eq!(
        records.len(),
        1,
        "the review is not on the record exactly once"
    );
    assert_eq!(records[0].families, 2);
    assert_eq!(records[0].funded_families, 0);
    // Both families are refused at this point and the record says so: a
    // registered candidate has not been in front of the holdout gate, so its
    // family's lifetime trial count is zero and there is nothing to deflate
    // against. Refused rather than scored zero, and counted rather than
    // dropped, so a family of ten unevaluated members does not read as a
    // family of none.
    for standing in &records[0].standings {
        assert_eq!(
            standing.admitted, 0,
            "{} was scored unevaluated",
            standing.family
        );
        assert_eq!(standing.refused, standing.members);
    }
    assert_eq!(
        records[0]
            .standings
            .iter()
            .map(|standing| standing.family.as_str())
            .collect::<Vec<_>>(),
        vec!["sweep-alpha", "sweep-omega"],
        "the record's families are not in name order, so a replay would reorder them"
    );
    // Nothing was funded, so there is no funded side to compare against and
    // no finding — the state every deployment of this platform is in, stated
    // rather than inferred.
    assert!(
        !learn
            .detail
            .contains("holds no capital and its deflated evidence"),
        "a misallocation finding was raised with nothing funded: {}",
        learn.detail
    );

    // And the admitting half of the deflation, without which every standing in
    // this platform would read `admitted: 0` for ever and the comparison would
    // be a control that cannot fire — the `MaxExpectedShortfall` shape, which
    // is the one thing ADR 0064 exists to refuse. Putting one candidate of one
    // family in front of the holdout gate charges its family's lifetime count,
    // and the next cycle's standing reads that family as admitted.
    let evaluated = platform
        .central()
        .factory()
        .candidates()
        .find(|candidate| candidate.family().as_str() == "sweep-alpha")
        .map(|candidate| candidate.strategy().clone())
        .ok_or_else(|| qip_core::Error::not_found("a candidate of the first sweep"))?;
    // The gate's verdict is not the subject here — the charge happens before
    // the gate reads, which is the whole reason a failed evaluation still
    // counts as a trial — so a refusal is tolerated and the count is asserted.
    let _ = platform.central_mut().factory_mut().promote(
        &evaluated,
        None,
        "put in front of the holdout gate",
        start(),
    );
    let standings = platform.family_standings();
    let alpha = standings
        .get("sweep-alpha")
        .ok_or_else(|| qip_core::Error::not_found("the first sweep stands"))?;
    assert_eq!(
        alpha.admitted, 2,
        "the holdout charge left the family's members unscoreable, so the comparison could          never fire for any population"
    );
    assert_eq!(alpha.refused, 0);
    assert_eq!(
        standings
            .get("sweep-omega")
            .map(|standing| standing.admitted),
        Some(0),
        "the sweep that was never evaluated is still refused, so the charge is what admitted          the other one"
    );
    Ok(())
}

/// The cycle counter starts at zero on every `Platform::new` — it is not
/// resumed from the log (`grep -n 'cycle: 0,' qip-kernel/src/platform.rs`) —
/// so a process restarted over a journal it already wrote runs a *second*
/// cycle 1. Every record the LEARN stage keys on the cycle therefore has a
/// twin waiting on the next restart, and `qip-api` and `qip-deepbrain` both
/// mount a file-backed journal that spans one.
///
/// The failure this refuses: two records on the log, each claiming to be the
/// family-allocation measurement for cycle 1, disagreeing about a population
/// that changed between the two runs. An auditor replaying the log cannot
/// tell which is the measurement and which is the restart, and the row's
/// whole claim is that it is reproducible from the log alone.
#[test]
fn a_platform_restarted_over_its_own_log_journals_no_second_family_review_for_the_same_cycle()
-> Result<()> {
    use qip_risk::limits::LimitSet;

    let directory = std::env::temp_dir().join(format!(
        "qip-kernel-family-review-{}-{}",
        std::process::id(),
        start().as_nanos()
    ));
    let _ = std::fs::remove_dir_all(&directory);
    let path = directory.join("events.jsonl");
    let at = start().saturating_add(Duration::from_mins(5));

    let first_keys = {
        let config = PlatformConfig::default().with_event_log_file(&path);
        let (context, _clock) = Context::deterministic(start(), config.seed);
        let mut platform = Platform::new(
            config,
            context,
            Telemetry::silent(),
            universe(),
            LimitSet::conservative_default(),
        )?;
        register_family(&mut platform, "sweep-alpha", 2)?;
        platform.run_cycle(at);
        let keys = family_review_keys(&platform)?;
        assert_eq!(keys.len(), 1, "premise: one cycle wrote one record");
        assert_eq!(
            family_reviews(&platform)?.len(),
            1,
            "premise: that record is a review and decodes as one"
        );
        keys
    };

    // The restart. A fresh platform over the same file, the same population
    // registered again, the same cycle number reached — because the counter
    // starts at zero and is not resumed.
    let config = PlatformConfig::default().with_event_log_file(&path);
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let mut restarted = Platform::new(
        config,
        context,
        Telemetry::silent(),
        universe(),
        LimitSet::conservative_default(),
    )?;
    assert_eq!(
        family_review_keys(&restarted)?,
        first_keys,
        "premise: the restarted platform reads the record the first run wrote, so a duplicate \
         would be visible here"
    );
    register_family(&mut restarted, "sweep-alpha", 2)?;
    restarted.run_cycle(at);

    let after_restart = family_review_keys(&restarted)?;
    assert_eq!(
        after_restart, first_keys,
        "the restart wrote a second family review under a key the log already held"
    );

    // The admitting half. A cycle the log has *not* seen is journalled
    // normally — without this the assertion above would pass just as well
    // against a review that had stopped writing anything after the first
    // record, which is a different and worse platform.
    restarted.run_cycle(at.saturating_add(Duration::from_mins(5)));
    let after_next = family_review_keys(&restarted)?;
    assert_eq!(
        after_next.len(),
        2,
        "the next cycle's own measurement was suppressed along with the duplicate: {after_next:?}"
    );
    assert_ne!(
        after_next[0], after_next[1],
        "two records share one key, so one of them is a duplicate"
    );
    assert!(
        after_next[0].starts_with("learning.family_allocation_reviewed:family-review:"),
        "the key is not the review's own: {}",
        after_next[0]
    );

    let _ = std::fs::remove_dir_all(&directory);
    Ok(())
}
#[test]
fn the_slot_the_centre_ships_carries_the_withdrawn_set_it_applies_and_states_no_grid() -> Result<()>
{
    // Policy slot 11 had no producer anywhere, which is why a venue withdrawn
    // at the centre reached a cell only by being omitted from the next
    // whitelist — and a cell that had already installed its desk took no new
    // whitelist. What the producer ships is bounded two ways, and both are
    // asserted here because either failing would be a different defect.
    //
    // First, it ships what the centre is *applying*: `withdrawn_venues` is
    // written only after the `venue.withdrawn` record is in the log, and it
    // is the same field `cycle_whitelist_for` retains against, so the set a
    // cell refuses on and the set the whitelist omits on cannot disagree.
    //
    // Second, the three grid maps stay empty. `central::whitelist`'s register
    // refuses them because the centre's grids are keyed by instrument and the
    // slot is keyed by venue, and `qip_edge::feasibility::effective` takes a
    // slot grid in *preference* to the cell's own — so a re-keyed grid would
    // replace the right number rather than sit beside it. A producer that
    // quietly began filling them would be signing a number nobody computed,
    // and this is the assertion that fails when it does.
    const OTHER_CELL: &str = "cell-fra-1";
    let now = start();
    let id = strategy();
    let mut platform = platform_with_arbitrage(&[VENUE])?;
    register(platform.central_mut(), &id, CELL)?;
    walk_to(platform.central_mut(), &id, GateStage::Pilot)?;
    issue(platform.central_mut(), &id, CELL, now)?;
    assert!(
        !platform.issue_cycle_whitelist(CELL, now)?.is_empty(),
        "the premise failed: the grant emits no whitelist, so nothing is being withdrawn from"
    );
    let before = platform.feasibility_constraints(now);
    assert!(
        before.withdrawn_venues.is_empty(),
        "the premise failed: something was already withdrawn: {:?}",
        before.withdrawn_venues
    );

    for _ in 0..6 {
        platform.ingest_cell_report(report_with_lot_refusal(VENUE), now)?;
    }
    for _ in 0..4 {
        platform.ingest_cell_report(report_with_lot_refusal_from(OTHER_CELL, VENUE), now)?;
    }
    platform.run_cycle(now);
    assert_eq!(
        withdrawals(&platform)?.len(),
        1,
        "the premise failed: no withdrawal was journaled, so the slot has nothing to carry"
    );

    let shipped = platform.feasibility_constraints(now);
    assert_eq!(
        shipped.withdrawn_venues,
        [VENUE.to_string()].into_iter().collect(),
        "the slot does not carry the venue the platform withdrew"
    );
    assert_eq!(
        shipped.withdrawn_venues,
        platform.withdrawn_venues().clone(),
        "the slot and the set the whitelist is retained against disagree"
    );
    assert!(
        shipped.minimum_order.is_empty() && shipped.fee_floor.is_empty() && shipped.tick.is_empty(),
        "the producer began stating a per-venue grid the centre does not hold: {shipped:?}"
    );
    Ok(())
}

#[test]
fn a_repeated_echo_of_one_withdrawal_is_counted_in_full_and_seated_once() -> Result<()> {
    // Two failures this sits between, and the shape that satisfies both.
    //
    // Once the cells refuse a withdrawn venue at pass time, a desk installed
    // before the withdrawal reports one such refusal *per intent per pass*,
    // for as long as it keeps offering cycles through that venue. Admitted
    // whole to a 256-entry rate window they evict every genuine refusal in a
    // few passes and then hold the denominator every other venue's share is
    // measured against, so no second venue could ever reach three in four —
    // a withdrawal control that reads as protection and cannot fire twice,
    // which is the `MaxExpectedShortfall` shape this repository names as the
    // template for what not to ship.
    //
    // Kept out of the window entirely — which is what this test asserted
    // until a security review of the merged lane — the withdrawn venue
    // vanishes from the *denominator* instead, and the runner-up becomes a
    // cluster of whatever remains. That is the finding
    // `a_venue_withdrawn_on_edge_evidence_stays_in_the_denominator_the_runner_up_is_judged_against`
    // below drives; the old assertion here ("admitted to nothing") was the
    // defect, not the guarantee, and it is replaced rather than relaxed.
    //
    // So: the first echo of a venue in a report takes a window seat, because
    // a venue the platform is still attempting belongs in the denominator;
    // every repeat in the same report is counted on the series and seated
    // nowhere, because the number of intents a stale desk enumerated is a
    // fact about the desk and not about the venue.
    const OTHER_CELL: &str = "cell-fra-1";
    const FIRST: &str = "XLON";
    let now = start();
    let mut platform = platform_with_arbitrage(&[VENUE, FIRST])?;

    for _ in 0..6 {
        platform.ingest_cell_report(report_with_lot_refusal(FIRST), now)?;
    }
    for _ in 0..4 {
        platform.ingest_cell_report(report_with_lot_refusal_from(OTHER_CELL, FIRST), now)?;
    }
    platform.run_cycle(now);
    assert_eq!(
        platform.withdrawn_venues().iter().collect::<Vec<_>>(),
        vec![FIRST],
        "the premise failed: the first venue was not withdrawn, so there is no echo to make"
    );
    let seated_before = platform.feasibility_refusals().len();
    assert_eq!(
        seated_before, 10,
        "the premise failed: the first cluster is not ten entries: {seated_before}"
    );

    // One pass of a stale desk offering eight cycles through the withdrawn
    // venue. Eight refusals on the wire; one seat.
    let ingestion =
        platform.ingest_cell_report(report_with_withdrawn_venue_refusals(CELL, FIRST, 8), now)?;
    assert_eq!(
        ingestion.feasibility_refusals.len(),
        1,
        "a pass's whole intent fan-out took a window seat each: {:?}",
        ingestion.feasibility_refusals
    );
    assert_eq!(
        ingestion.feasibility_refusals[0].venue, FIRST,
        "the seat was charged to another venue than the one refused"
    );
    assert!(
        ingestion.feasibility_refusals_unattributed.is_empty(),
        "the echo was filed as unattributable, which is the label that means a cell used a gate \
         name this build does not know: {:?}",
        ingestion.feasibility_refusals_unattributed
    );
    assert_eq!(
        ingestion.feasibility_refusals_repeated.len(),
        7,
        "the repeats were not carried, so the series under-counts what the cell refused: {:?}",
        ingestion.feasibility_refusals_repeated
    );
    assert!(
        ingestion
            .feasibility_refusals_repeated
            .iter()
            .all(|(venue, gate)| {
                venue == FIRST && gate == qip_contracts::feasibility::GATE_WITHDRAWN_VENUE
            }),
        "a repeat was counted under another venue or another gate: {:?}",
        ingestion.feasibility_refusals_repeated
    );
    assert_eq!(
        platform.feasibility_refusals().len(),
        seated_before + 1,
        "eight refusals in one report moved the window by other than one seat"
    );
    assert_eq!(
        feasibility_refusals_under(
            &platform,
            FIRST,
            qip_contracts::feasibility::GATE_WITHDRAWN_VENUE
        ),
        8,
        "the series counts something other than the eight refusals the cell made, so an \
         operator cannot see how hard the withdrawal is biting at the edge"
    );
    Ok(())
}

#[test]
fn a_venue_withdrawn_on_edge_evidence_stays_in_the_denominator_the_runner_up_is_judged_against()
-> Result<()> {
    // The cascade this refuses, from the seam it was broken at. A security
    // review of ADR 0062's edge closure found it: `venue_review::assess`
    // documents that a withdrawn venue's later refusals keep the window's
    // denominator honest, and at the desk they do — `OrderManager::submit`
    // runs the feasibility gate before the withdrawn-venue check. At a cell
    // there is no such ordering: every later refusal at the withdrawn venue
    // comes back under `feasibility_withdrawn_venue`, and the centre dropped
    // all of them. So on an edge-only fleet — which is the designed state,
    // since no execution node is deployed and the desk contributes nothing —
    // the withdrawn venue left the denominator the moment it was withdrawn,
    // the runner-up became a cluster of what remained, and the platform
    // withdrew its way down to no venue at all. The unit test named
    // `withdrawing_one_venue_does_not_make_the_runner_up_a_cluster_of_the_remainder`
    // kept passing throughout, because it is arithmetic over a synthetic
    // window and what changed was upstream of it — which is why this one
    // drives the window across a withdrawal from the edge seam instead.
    const OTHER_CELL: &str = "cell-fra-1";
    const FIRST: &str = "XLON";
    let now = start();
    let mut platform = platform_with_arbitrage(&[VENUE, FIRST])?;

    // Sixteen refusals at XLON and four at XNYS: four in five, from two
    // cells, so XLON is withdrawn and XNYS is the runner-up at one in five.
    for _ in 0..10 {
        platform.ingest_cell_report(report_with_lot_refusal(FIRST), now)?;
    }
    for _ in 0..6 {
        platform.ingest_cell_report(report_with_lot_refusal_from(OTHER_CELL, FIRST), now)?;
    }
    for _ in 0..2 {
        platform.ingest_cell_report(report_with_lot_refusal(VENUE), now)?;
    }
    for _ in 0..2 {
        platform.ingest_cell_report(report_with_lot_refusal_from(OTHER_CELL, VENUE), now)?;
    }
    platform.run_cycle(now);
    assert_eq!(
        platform.withdrawn_venues().iter().collect::<Vec<_>>(),
        vec![FIRST],
        "the premise failed: the first venue was not withdrawn, so there is no denominator \
         question to ask"
    );

    // The cells keep routing there — the stale desk ADR 0062's amendment
    // describes — and the runner-up keeps refusing on its own account. With
    // the echoes dropped, forty-eight further XNYS refusals would make it
    // fifty-two of sixty-eight, three in four of "what remains", and XNYS
    // would be withdrawn on evidence that never grew relative to the fleet's
    // whole refusal traffic. The echoes hold XLON in the denominator, so the
    // same forty-eight are fifty-two of eighty-four.
    for _ in 0..16 {
        platform.ingest_cell_report(report_with_withdrawn_venue_refusals(CELL, FIRST, 1), now)?;
    }
    for _ in 0..24 {
        platform.ingest_cell_report(report_with_lot_refusal(VENUE), now)?;
    }
    for _ in 0..24 {
        platform.ingest_cell_report(report_with_lot_refusal_from(OTHER_CELL, VENUE), now)?;
    }
    let seated = platform.feasibility_refusals().len();
    assert_eq!(
        seated, 84,
        "the premise failed: the window is not the sixteen XLON refusals, the sixteen echoes \
         and the fifty-two XNYS refusals this test reasons about: {seated}"
    );
    platform.run_cycle(now);
    assert_eq!(
        platform.withdrawn_venues().iter().collect::<Vec<_>>(),
        vec![FIRST],
        "the runner-up was withdrawn as a cluster of the remainder, so the platform withdrew \
         its way down to no venue"
    );

    // And the admitting half, without which the guard above would be
    // indistinguishable from a control that refuses every second withdrawal:
    // XNYS genuinely dominating *all* recent refusals still withdraws it.
    // A hundred against XLON's weight of thirty-two is better than three in
    // four, and it is found.
    for _ in 0..24 {
        platform.ingest_cell_report(report_with_lot_refusal(VENUE), now)?;
    }
    for _ in 0..24 {
        platform.ingest_cell_report(report_with_lot_refusal_from(OTHER_CELL, VENUE), now)?;
    }
    platform.run_cycle(now);
    assert_eq!(
        platform.withdrawn_venues().iter().collect::<Vec<_>>(),
        vec![FIRST, VENUE],
        "a venue dominating every recent refusal was not withdrawn, so the first withdrawal \
         disabled the control"
    );
    Ok(())
}

#[test]
fn a_cell_citing_a_withdrawal_the_centre_does_not_hold_is_evidence_and_not_an_echo() -> Result<()> {
    // The security finding this closes. Whether a refusal counted as "the
    // platform citing itself" — and was therefore kept out of the evidence
    // window — used to be decided by the gate string on a report arriving
    // over a wire `qip-edge/src/mesh.rs` says authenticates nobody. No
    // attacker is needed to break that: `Cell::feasibility_constraints`
    // reads slot 11 whatever its freshness, and `self.policy` is replaced
    // only when a new policy is applied, so a cell holding a stale slot
    // after a reinstatement — or after the centre simply stopped shipping
    // policy — refuses every intent at a venue *currently in use* under
    // `feasibility_withdrawn_venue`, for ever.
    //
    // Three consequences followed, and the third is the one that matters:
    // the centre charted a withdrawal that no longer existed, an operator
    // read it as one, and none of those refusals reached the window — so the
    // venue could not be withdrawn a second time on edge evidence for as
    // long as the slot stayed stale. A control that reads as protection and
    // cannot fire. The centre's own withdrawn set decides now, so a cell
    // citing a withdrawal the centre does not hold is an ordinary refusal at
    // a venue in use.
    const OTHER_CELL: &str = "cell-fra-1";
    let now = start();
    let mut platform = platform_with_arbitrage(&[VENUE])?;
    assert!(
        platform.withdrawn_venues().is_empty(),
        "the premise failed: the centre already holds a withdrawal, so the cell's claim would \
         be true: {:?}",
        platform.withdrawn_venues()
    );

    for cell in [CELL, OTHER_CELL] {
        for _ in 0..5 {
            let ingestion = platform
                .ingest_cell_report(report_with_withdrawn_venue_refusals(cell, VENUE, 1), now)?;
            assert_eq!(
                ingestion.feasibility_refusals.len(),
                1,
                "a cell's claim about a venue the centre has not withdrawn kept its own \
                 refusal out of the window: {ingestion:?}"
            );
            assert!(
                ingestion.feasibility_refusals_repeated.is_empty(),
                "the centre believed the cell's gate string over its own withdrawn set: {:?}",
                ingestion.feasibility_refusals_repeated
            );
        }
    }
    assert_eq!(
        platform.feasibility_refusals().len(),
        10,
        "the premise failed: the ten refusals are not all in the window"
    );

    platform.run_cycle(now);
    assert_eq!(
        platform.withdrawn_venues().iter().collect::<Vec<_>>(),
        vec![VENUE],
        "ten corroborated refusals at a venue the centre has not withdrawn withdrew nothing, \
         so a stale slot at one cell can hold the control shut"
    );
    Ok(())
}
/// `count` lot-gate refusals at `venue`, all on one report from `cell` —
/// one pass's whole intent fan-out arriving as a single message.
fn report_with_many_lot_refusals(cell: &str, venue: &str, count: usize) -> CellReport {
    CellReport::new(cell, start()).with_refusals(
        (0..count)
            .map(|_| qip_mesh::delta::DeltaRefusal {
                gate: "feasibility_lot".to_string(),
                reason: "10.5 is not a whole number of lots".to_string(),
                venue: Some(venue.to_string()),
                legs: Vec::new(),
            })
            .collect(),
    )
}

/// Two operators putting `venue` back, both credentials fresh at `now`.
fn reinstate(platform: &mut Platform, venue: &str, now: Timestamp) -> Result<()> {
    let first =
        qip_risk_engine::autonomy::OperatorIdentity::verified("alice", "hardware-token", now);
    let second =
        qip_risk_engine::autonomy::OperatorIdentity::verified("bram", "hardware-token", now);
    platform.reinstate_venue(
        venue,
        &first,
        "the venue's grid was corrected in the catalogue",
        now,
    )?;
    platform.reinstate_venue(
        venue,
        &second,
        "confirmed against the venue's own specification",
        now,
    )?;
    Ok(())
}

#[test]
fn one_report_cannot_be_the_whole_window_however_many_refusals_it_carries() -> Result<()> {
    // **A probe withdrew a venue for the entire platform in two messages.**
    // `venue_review::VENUE_WITHDRAWAL_MIN_CELLS` requires two distinct cells
    // before edge-only evidence can withdraw anything — but it counts
    // distinct cell *names*, not evidence per cell, so thirty refusals in
    // one report plus a single refusal from a second name cleared it, on a
    // wire `qip-edge/src/mesh.rs` says authenticates nobody. The
    // corroboration control can only mean something if one report cannot
    // fill the window, which is why `attribute_refusals` now seats the first
    // refusal per venue per gate in a report and counts the rest.
    //
    // The cap used to apply to `feasibility_withdrawn_venue` alone, and the
    // eight gates it did not cover are the ones this test uses.
    const OTHER_CELL: &str = "cell-fra-1";
    let now = start();
    let mut platform = platform_with_arbitrage(&[VENUE])?;
    let ingestion =
        platform.ingest_cell_report(report_with_many_lot_refusals(CELL, VENUE, 30), now)?;
    assert_eq!(
        ingestion.feasibility_refusals.len(),
        1,
        "a report bought more than one window seat for one venue under one gate"
    );
    assert_eq!(
        ingestion.feasibility_refusals_repeated.len(),
        29,
        "the repeats were not carried for counting: {:?}",
        ingestion.feasibility_refusals_repeated
    );
    // The series still counts every refusal the cell made — the cap is on
    // the evidence window, not on what an operator can see.
    assert_eq!(
        feasibility_refusals_under(&platform, VENUE, "feasibility_lot"),
        30,
        "the repeats were dropped from the series as well as from the window"
    );
    platform.ingest_cell_report(report_with_lot_refusal_from(OTHER_CELL, VENUE), now)?;
    assert_eq!(
        platform.feasibility_refusals().len(),
        2,
        "the premise: two reports are two seats"
    );
    platform.run_cycle(now);
    assert!(
        platform.withdrawn_venues().is_empty(),
        "two messages withdrew a venue for the whole platform: {:?}",
        platform.withdrawn_venues()
    );

    // The admitting half: the same thirty refusals, sent as a cell would
    // observe them — one report per pass — still withdraw the venue. The cap
    // bounds what one message may assert, not what a fleet may establish.
    for _ in 0..15 {
        platform.ingest_cell_report(report_with_lot_refusal(VENUE), now)?;
        platform.ingest_cell_report(report_with_lot_refusal_from(OTHER_CELL, VENUE), now)?;
    }
    platform.run_cycle(now);
    assert_eq!(
        platform.withdrawn_venues().iter().collect::<Vec<_>>(),
        vec![VENUE],
        "thirty corroborated refusals across thirty reports withdrew nothing, so the cap \
         disabled the control rather than bounding it"
    );
    Ok(())
}

#[test]
fn a_cell_that_has_not_heard_a_reinstatement_cannot_undo_it() -> Result<()> {
    // **The loop this refuses, measured before it was closed.** A
    // reinstatement makes every cell's policy slot 11 stale about that venue
    // *by construction* — a cell learns on its next policy frame, not on the
    // signature — so until the frame arrives, every intent there comes back
    // under `feasibility_withdrawn_venue`. Those are not echoes: the centre
    // no longer holds the withdrawal. Admitted as evidence about the venue,
    // they withdrew it again on the next LEARN pass, and a probe on this
    // platform did exactly that with a window of 256 entries of which not
    // one was a genuine refusal. The signatures made the cells stale, the
    // staleness withdrew the venue, and no reinstatement could ever have
    // survived a cycle while any two cells were behind.
    const OTHER_CELL: &str = "cell-fra-1";
    let now = start();
    let mut platform = platform_with_arbitrage(&[VENUE])?;
    for _ in 0..6 {
        platform.ingest_cell_report(report_with_lot_refusal(VENUE), now)?;
        platform.ingest_cell_report(report_with_lot_refusal_from(OTHER_CELL, VENUE), now)?;
    }
    platform.run_cycle(now);
    assert_eq!(
        platform.withdrawn_venues().iter().collect::<Vec<_>>(),
        vec![VENUE],
        "the premise failed: twelve corroborated refusals did not withdraw the venue"
    );
    reinstate(&mut platform, VENUE, now)?;
    assert!(
        platform.withdrawn_venues().is_empty(),
        "the premise failed: the venue is still out"
    );

    // Forty passes from each of two cells whose slot 11 never heard the
    // signatures. Interleaved, so both are still in the window at the end:
    // one cell alone would be stopped by the corroboration bar, and this
    // test is about the classification and not about that bar.
    for _ in 0..40 {
        for cell in [CELL, OTHER_CELL] {
            platform
                .ingest_cell_report(report_with_withdrawn_venue_refusals(cell, VENUE, 8), now)?;
        }
    }
    let window = platform.feasibility_refusals();
    assert!(
        window
            .iter()
            .filter(|refusal| refusal.constraint
                == qip_contracts::feasibility::GATE_WITHDRAWN_VENUE)
            .count()
            >= 60,
        "the premise failed: the stale refusals did not reach the window at all, so a pass \
         here would prove nothing about how they are weighed: {}",
        window.len()
    );
    platform.run_cycle(now);
    assert!(
        platform.withdrawn_venues().is_empty(),
        "a venue was withdrawn again because the cells had not yet heard it was back: {:?}",
        platform.withdrawn_venues()
    );

    // The admitting half, twice over. A venue the centre has *never*
    // withdrawn is not excused: a cell citing a withdrawal nobody made is
    // making an ordinary refusal at a venue in use, which is the security
    // finding this must not undo.
    const SECOND: &str = "XLON";
    let mut fresh = platform_with_arbitrage(&[SECOND])?;
    for _ in 0..5 {
        for cell in [CELL, OTHER_CELL] {
            fresh.ingest_cell_report(report_with_withdrawn_venue_refusals(cell, SECOND, 1), now)?;
        }
    }
    fresh.run_cycle(now);
    assert_eq!(
        fresh.withdrawn_venues().iter().collect::<Vec<_>>(),
        vec![SECOND],
        "a cell asserting a withdrawal the centre never made was excused as a stale cell, so \
         one stale slot can hold the control shut for ever"
    );
    // And the reinstated venue can still be withdrawn on evidence about the
    // venue rather than about the policy path.
    for _ in 0..12 {
        platform.ingest_cell_report(report_with_lot_refusal(VENUE), now)?;
        platform.ingest_cell_report(report_with_lot_refusal_from(OTHER_CELL, VENUE), now)?;
    }
    platform.run_cycle(now);
    assert_eq!(
        platform.withdrawn_venues().iter().collect::<Vec<_>>(),
        vec![VENUE],
        "a reinstated venue could never be withdrawn again, whatever its grid did"
    );
    Ok(())
}

#[test]
fn a_refusal_that_cannot_withdraw_a_venue_never_evicts_one_that_can() -> Result<()> {
    // A full window is a rate sample of *evidence*. An echo and a pardoned
    // refusal are denominator entries: neither can be a numerator,
    // corroborate a cluster, or name a constraint. If they could evict, a
    // cell reporting at a venue nobody is judging would push the evidence
    // every other venue's withdrawal rests on out of the window — until
    // fewer than `VENUE_WITHDRAWAL_MIN_SAMPLE` genuine entries survived and
    // no venue could be withdrawn at all, which is a control that cannot
    // fire arrived at by arithmetic rather than by anyone's decision.
    const OTHER_CELL: &str = "cell-fra-1";
    const SECOND: &str = "XLON";
    let now = start();
    let mut platform = platform_with_arbitrage(&[VENUE, SECOND])?;
    for _ in 0..6 {
        platform.ingest_cell_report(report_with_lot_refusal(VENUE), now)?;
        platform.ingest_cell_report(report_with_lot_refusal_from(OTHER_CELL, VENUE), now)?;
    }
    platform.run_cycle(now);
    assert_eq!(
        platform.withdrawn_venues().iter().collect::<Vec<_>>(),
        vec![VENUE],
        "the premise failed: the venue the echoes will name is not withdrawn"
    );
    // Fill the rest of the window with genuine refusals at a second venue,
    // below its own share bar, and then flood it with echoes of the first
    // venue's withdrawal — far more than the window could ever hold.
    while platform.feasibility_refusals().len() < 256 {
        platform.ingest_cell_report(report_with_lot_refusal(SECOND), now)?;
    }
    let genuine_before = platform
        .feasibility_refusals()
        .iter()
        .filter(|refusal| refusal.venue == SECOND)
        .count();
    assert!(
        genuine_before >= 200,
        "the premise failed: the window is not mostly the second venue's genuine refusals: \
         {genuine_before}"
    );
    for _ in 0..500 {
        platform.ingest_cell_report(report_with_withdrawn_venue_refusals(CELL, VENUE, 4), now)?;
    }
    assert_eq!(
        platform
            .feasibility_refusals()
            .iter()
            .filter(|refusal| refusal.venue == SECOND)
            .count(),
        genuine_before,
        "five hundred echoes evicted the evidence a second venue would be judged on"
    );
    // And the series still saw every one of them, so nothing is hidden —
    // only kept out of the window.
    assert!(
        feasibility_refusals_under(
            &platform,
            VENUE,
            qip_contracts::feasibility::GATE_WITHDRAWN_VENUE
        ) >= 2000,
        "the echoes were dropped from the series as well as from the window"
    );
    Ok(())
}

// --- blueprint rule 29: simulated against recorded data ----------------------

/// Daily bars as the foundry sees them, unwrapped from the sensed records.
fn recorded_bars(symbol: &str, count: usize) -> Vec<Bar> {
    bars(symbol, count)
        .into_iter()
        .filter_map(|record| match record {
            SensedRecord::Bar(bar) => Some(*bar),
            _ => None,
        })
        .collect()
}

#[test]
fn a_dataset_manifest_names_the_bars_by_content_so_an_edited_price_is_a_different_dataset()
-> Result<()> {
    use qip_kernel::central::foundry::recorded_manifest;

    let on = ObjectId::from_string("obj-AAA");
    let history = recorded_bars("AAA", 600);
    assert_eq!(history.len(), 600, "premise: the fixture produced the bars");

    let manifest = recorded_manifest(&on, &history)?;
    assert_eq!(manifest.bars, 600);
    assert_eq!(manifest.venue, VENUE);
    assert_eq!(manifest.first_open, history[0].open_time);
    assert_eq!(manifest.last_open, history[599].open_time);
    assert_eq!(manifest.content_hash.len(), 64);

    // The same history, manifested again, is the same dataset.
    assert_eq!(recorded_manifest(&on, &history)?, manifest);

    // One close edited by a tick is not.
    let mut edited = history.clone();
    edited[300].close += dec!("0.01");
    let other = recorded_manifest(&on, &edited)?;
    assert_ne!(other.content_hash, manifest.content_hash);
    assert_eq!(other.bars, manifest.bars, "only the content differs");

    // No history is no dataset, and a history at two venues is two.
    let error = recorded_manifest(&on, &[]).expect_err("nothing to manifest");
    assert!(
        error.message().contains("no recorded bars"),
        "{}",
        error.message()
    );
    let mut mixed = history.clone();
    mixed[10].venue = "XLON".to_string();
    let error = recorded_manifest(&on, &mixed).expect_err("two venues");
    assert!(
        error.message().contains("XNYS") && error.message().contains("XLON"),
        "{}",
        error.message()
    );
    Ok(())
}

#[test]
fn the_ladder_refuses_holdout_evidence_that_was_never_simulated_and_admits_the_foundrys()
-> Result<()> {
    use qip_evolution::grammar::Grammar;
    use qip_evolution::palette::FeaturePalette;
    use qip_kernel::central::foundry::{HoldoutInputs, StrategyFoundry, recorded_manifest};

    // The failure this guards: the holdout gate deflated whatever series it
    // was handed, so a candidate whose "holdout" was typed into a fixture
    // climbed the first rung exactly as one that a SimulationClock had
    // walked over a year of bars. Both halves are proven on one platform:
    // the foundry's evidence — the production path, which manifests the
    // bars the candidate was simulated over — is admitted, and the same
    // evidence with the manifest removed is refused.
    let mut platform = platform()?;
    let on = ObjectId::from_string("obj-AAA");
    let catalogue = family_catalogue(&on)?;
    let grammar = Grammar::over(FeaturePalette::from_catalogue(&catalogue, &on)?);
    let mut foundry = StrategyFoundry::new(catalogue, grammar, CELL, venue(), "rule-29", 29)?;
    foundry.search(8)?;
    let pending: Vec<StrategyId> = foundry
        .pending()
        .iter()
        .take(2)
        .map(|candidate| candidate.id().clone())
        .collect();
    assert_eq!(
        pending.len(),
        2,
        "premise: the search produced two candidates"
    );

    let history = recorded_bars("AAA", 1_000);
    for strategy in &pending {
        foundry.register(
            platform.central_mut().factory_mut(),
            strategy,
            // The same series `strong_holdout` admits on, so the one check
            // under test is the only one that can decide the outcome.
            HoldoutInputs {
                returns: good_returns(1, 400, 0.0018),
                in_sample_folds: (0..5).map(|f| good_returns(10 + f, 80, 0.0020)).collect(),
                out_of_sample_folds: (0..5).map(|f| good_returns(20 + f, 80, 0.0018)).collect(),
                periods_per_year: 252.0,
                cross_validation: honest_cross_validation(400)?,
                leakage: clean_leakage_audit(),
                manifest: recorded_manifest(&on, &history)?,
            },
            start(),
        )?;
    }

    // The production path is admitted: the foundry attached the manifest of
    // the bars, and the gate read it. The promotion is asserted before the
    // manifest is inspected so that a foundry which stopped attaching it
    // fails this test on the admission — the property — and not on the
    // inspection.
    let factory = platform.central_mut().factory_mut();
    let simulated = &pending[0];
    let promotion = factory.promote(simulated, None, "simulated over recorded bars", start())?;
    assert_eq!(promotion.to, GateStage::Holdout);
    let carried = factory
        .candidate(simulated)
        .and_then(|candidate| candidate.evidence().simulation.clone())
        .ok_or_else(|| qip_core::Error::not_found("the registered candidate's manifest"))?;
    assert_eq!(carried.bars, 1_000);

    // The same evidence with nothing establishing a simulation.
    let unsimulated = &pending[1];
    let mut evidence = factory
        .candidate(unsimulated)
        .map(|candidate| candidate.evidence().clone())
        .ok_or_else(|| qip_core::Error::not_found("the second candidate"))?;
    assert!(
        evidence.simulation.is_some(),
        "premise: the foundry filled it"
    );
    evidence.simulation = None;
    factory.submit_evidence(unsimulated, evidence)?;
    let error = factory
        .promote(unsimulated, None, "a series from nowhere", start())
        .expect_err("holdout evidence without a dataset manifest is refused");
    assert_eq!(error.code(), "guard", "{error:?}");
    assert!(
        error
            .message()
            .contains("holdout_simulated_against_recorded_data"),
        "the refusal names the check: {}",
        error.message()
    );
    assert_eq!(
        factory.ledger().stage_of(unsimulated),
        GateStage::Candidate,
        "a refused promotion moves nothing"
    );
    Ok(())
}

// --- ADR 0079: a dark region is the centre's word for silence -----------------
//
// Every test in this section pins one half of the ADR's invariant: *no
// quantity the centre derives from a dark reading may be smaller than the
// same quantity derived from the region's last report, and nothing may be
// created by a region going dark.* The failure they prevent is the
// `MaxExpectedShortfall` shape with the sign reversed — a region going
// silent reading at the centre as the platform having become safer.

const DARK_WINDOW: Duration = Duration::from_mins(5);
const LON_REGION: &str = "europe-west2";
const NYC_REGION: &str = "us-east1";
const SIN_REGION: &str = "asia-southeast1";
const NYC_CELL: &str = "cell-nyc-1";
const SIN_CELL: &str = "cell-sin-1";

fn plane_with_dark_window() -> Result<CentralPlane> {
    CentralPlane::new(
        &[7u8; 32],
        CentralConfig {
            region_dark_after: Some(DARK_WINDOW),
            ..CentralConfig::default()
        },
    )
}

/// A report that says only "this cell, in this region, spoke".
fn heard(cell: &str, region: &str, at: Timestamp) -> CellReport {
    CellReport::new(cell, at).with_region(region)
}

/// One second past the window: the first instant a region silent since
/// `start()` reads dark.
fn past_window() -> Timestamp {
    start()
        .saturating_add(DARK_WINDOW)
        .saturating_add(Duration::from_secs(1))
}

fn dark_set(regions: &[&str]) -> std::collections::BTreeSet<String> {
    regions.iter().map(|region| (*region).to_string()).collect()
}

fn share_plan(allocations: &[(&str, &str)]) -> AllocationPlan {
    let allocations: Vec<Allocation> = allocations
        .iter()
        .map(|(cell, notional)| Allocation {
            strategy: StrategyId::new(format!("momentum-{cell}")),
            cell: (*cell).to_string(),
            venue: venue(),
            notional: Decimal::parse(notional).expect("a decimal literal"),
            indicated: Decimal::parse(notional).expect("a decimal literal"),
            risk_adjusted_edge: 0.01,
            binding_constraints: Vec::new(),
        })
        .collect();
    let budget = allocations
        .iter()
        .fold(Decimal::ZERO, |sum, allocation| sum + allocation.notional);
    AllocationPlan {
        at: start(),
        total_budget: budget,
        drawdown: 0.0,
        drawdown_multiplier: Decimal::ONE,
        budget,
        allocations,
        refusals: Vec::new(),
    }
}

fn share_amount(shares: &qip_kernel::central::RegionShares, cell: &str) -> Option<Decimal> {
    shares.for_cell(cell).map(RegionShare::amount)
}

fn region_records<B: qip_events::EventBody>(platform: &Platform) -> Result<Vec<B>> {
    use qip_events::EventFilter;
    platform
        .replay_journal(&EventFilter::new().topic(B::TOPIC))?
        .iter()
        .map(|envelope| Ok(envelope.decode::<B>()?.body))
        .collect()
}

#[test]
fn a_region_dark_window_is_refused_at_zero_and_past_the_envelope_ceiling_and_admitted_between()
-> Result<()> {
    // Zero would derive every region dark between any two reports; a window
    // past the envelope ceiling would notice a region's silence only after
    // every grant in it had expired on its own — a control that fires after
    // the fact it exists to catch. Both are refused at construction rather
    // than clamped, and the refusal names the field so an operator knows
    // which number to change. Between the two the window is admitted, and
    // the default is *off* and says so: the ADR refuses a default on
    // purpose, because there is no measurement to pick one from.
    let with = |window| {
        CentralPlane::new(
            &[7u8; 32],
            CentralConfig {
                region_dark_after: Some(window),
                ..CentralConfig::default()
            },
        )
    };
    let zero = with(Duration::ZERO)
        .err()
        .ok_or_else(|| qip_core::Error::invalid("a zero window was admitted"))?;
    assert!(
        zero.message().contains("region_dark_after"),
        "the refusal does not name the field: {}",
        zero.message()
    );
    let past = with(Duration::from_millis(
        MAXIMUM_ENVELOPE_VALIDITY.as_millis() + 1,
    ))
    .err()
    .ok_or_else(|| qip_core::Error::invalid("a window past the ceiling was admitted"))?;
    assert!(
        past.message().contains("region_dark_after") && past.message().contains("ceiling"),
        "the refusal does not name the field and the ceiling: {}",
        past.message()
    );
    assert_eq!(
        with(MAXIMUM_ENVELOPE_VALIDITY)?.region_dark_after(),
        Some(MAXIMUM_ENVELOPE_VALIDITY),
        "a window exactly at the ceiling is the longest permitted, and was refused"
    );
    assert_eq!(
        plane_with_dark_window()?.region_dark_after(),
        Some(DARK_WINDOW)
    );
    assert_eq!(
        plane()?.region_dark_after(),
        None,
        "the default configuration must leave the derivation off, not pick a window"
    );
    Ok(())
}

#[test]
fn a_region_silent_past_the_window_is_dark_on_the_next_read_and_not_before() -> Result<()> {
    let mut plane = plane_with_dark_window()?;
    let mut switch = qip_risk_engine::autonomy::AutonomyController::new();
    plane.ingest(
        &halt_gate(),
        heard(CELL, LON_REGION, start()),
        switch.kill_switch_mut(),
        start(),
    )?;
    // A cell that names no region derives nothing, however long it is silent:
    // it is unknown, not dark, and unknown already receives nothing.
    plane.ingest(
        &halt_gate(),
        heard("cell-nowhere", "", start()),
        switch.kill_switch_mut(),
        start(),
    )?;

    assert!(plane.dark_regions(start()).is_empty());
    let at_window = start().saturating_add(DARK_WINDOW);
    assert!(
        plane.dark_regions(at_window).is_empty(),
        "silent *for* the window read as silent *past* it"
    );
    assert_eq!(
        plane.dark_regions(past_window()),
        dark_set(&[LON_REGION]),
        "a region silent past the window did not read dark on the next read"
    );
    let reading = plane
        .darkness_of(CELL, past_window())
        .ok_or_else(|| qip_core::Error::not_found("the cell's region is dark"))?;
    assert_eq!(reading.region, LON_REGION);
    assert_eq!(reading.last_heard_from, CELL);
    assert_eq!(reading.last_heard_at, start());
    assert_eq!(reading.window, DARK_WINDOW);
    assert_eq!(reading.dark_since(), at_window);
    assert!(
        plane.darkness_of("cell-nowhere", past_window()).is_none(),
        "a cell in no region was read as being in a dark one"
    );

    // Silence is measured on the centre's clock: a report whose own `at` is
    // old but arrives now is heard now, because a silent cell's clock is
    // exactly what the centre cannot read.
    plane.ingest(
        &halt_gate(),
        heard(CELL, LON_REGION, start()),
        switch.kill_switch_mut(),
        past_window(),
    )?;
    assert!(plane.dark_regions(past_window()).is_empty());

    // With no window nothing is ever dark, and the plane says why rather
    // than reporting a healthy fleet.
    let mut off = CentralPlane::new(&[7u8; 32], CentralConfig::default())?;
    off.ingest(
        &halt_gate(),
        heard(CELL, LON_REGION, start()),
        switch.kill_switch_mut(),
        start(),
    )?;
    assert!(
        off.dark_regions(start().saturating_add(Duration::from_days(30)))
            .is_empty()
    );
    assert_eq!(off.region_dark_after(), None);
    Ok(())
}

#[test]
fn a_report_from_a_dark_region_clears_it_and_each_transition_is_offered_until_announced()
-> Result<()> {
    // The transition is what is journaled, and it is offered by the plane
    // until the platform says the record is in the log — so a journal that
    // fails leaves the change pending rather than lost. The announced set
    // decides nothing: the derivation stays dark whether or not the record
    // was written.
    let mut plane = plane_with_dark_window()?;
    let mut switch = qip_risk_engine::autonomy::AutonomyController::new();
    plane.ingest(
        &halt_gate(),
        heard(CELL, LON_REGION, start()),
        switch.kill_switch_mut(),
        start(),
    )?;
    assert!(plane.region_transitions(start()).is_empty());

    let offered = plane.region_transitions(past_window());
    let [RegionTransition::WentDark(reading)] = offered.as_slice() else {
        panic!("one region went dark and the plane offered {offered:?}");
    };
    assert_eq!(reading.region, LON_REGION);
    assert_eq!(
        plane.region_transitions(past_window()),
        offered,
        "a transition nobody announced was not offered again"
    );
    plane.announce(&offered[0]);
    assert!(plane.region_transitions(past_window()).is_empty());
    assert!(plane.announced_dark().contains(LON_REGION));
    assert!(
        plane.dark_regions(past_window()).contains(LON_REGION),
        "announcing a transition changed the derivation, which must read only `last_heard`"
    );

    // Resumption is the first report from any cell of the region, through
    // the same door.
    let later = past_window().saturating_add(Duration::from_secs(1));
    plane.ingest(
        &halt_gate(),
        heard("cell-lon-2", LON_REGION, start()),
        switch.kill_switch_mut(),
        later,
    )?;
    assert!(plane.dark_regions(later).is_empty());
    let cleared = plane.region_transitions(later);
    assert_eq!(
        cleared,
        vec![RegionTransition::SpokeAgain {
            region: LON_REGION.to_string(),
            cell: "cell-lon-2".to_string(),
            heard_at: later,
        }]
    );
    plane.announce(&cleared[0]);
    assert!(plane.region_transitions(later).is_empty());
    assert!(!plane.announced_dark().contains(LON_REGION));
    Ok(())
}

#[test]
fn the_platform_journals_region_dark_from_the_act_stage_and_region_lit_at_the_report_that_cleared_it()
-> Result<()> {
    // The non-test call path: a region that went dark by the passage of
    // time is put on the record by the cycle's ACT stage, and the report
    // that clears it writes `region.lit` at the report rather than a cycle
    // later, so the two records bracket exactly the window in which grants
    // were refused. A second cycle does not write the same darkness twice.
    let config = PlatformConfig::default().with_central(CentralConfig {
        region_dark_after: Some(DARK_WINDOW),
        ..CentralConfig::default()
    });
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let mut platform = Platform::new(config, context, Telemetry::silent(), universe(), limits())?;
    platform.ingest_cell_report(heard(CELL, LON_REGION, start()), start())?;
    assert!(region_records::<RegionWentDark>(&platform)?.is_empty());

    platform.run_cycle(past_window());
    let dark = region_records::<RegionWentDark>(&platform)?;
    assert_eq!(
        dark.len(),
        1,
        "the ACT stage did not journal the region going dark: {dark:?}"
    );
    assert_eq!(dark[0].region, LON_REGION);
    assert_eq!(dark[0].last_heard_from, CELL);
    assert_eq!(dark[0].last_heard_at, start());
    assert_eq!(dark[0].window, DARK_WINDOW);
    assert_eq!(dark[0].dark_since, start().saturating_add(DARK_WINDOW));
    assert!(platform.central().announced_dark().contains(LON_REGION));

    platform.run_cycle(past_window().saturating_add(Duration::from_secs(1)));
    assert_eq!(
        region_records::<RegionWentDark>(&platform)?.len(),
        1,
        "a second cycle journaled the same darkness twice"
    );
    assert!(region_records::<RegionSpokeAgain>(&platform)?.is_empty());

    let heard_at = past_window().saturating_add(Duration::from_secs(2));
    platform.ingest_cell_report(heard(CELL, LON_REGION, start()), heard_at)?;
    let lit = region_records::<RegionSpokeAgain>(&platform)?;
    assert_eq!(
        lit.len(),
        1,
        "the clearing report did not journal `region.lit`: {lit:?}"
    );
    assert_eq!(lit[0].region, LON_REGION);
    assert_eq!(lit[0].cell, CELL);
    assert_eq!(lit[0].heard_at, heard_at);
    assert!(!platform.central().announced_dark().contains(LON_REGION));
    Ok(())
}

#[test]
fn a_grant_into_a_dark_region_is_refused_naming_the_reading_and_admitted_once_the_region_speaks()
-> Result<()> {
    let mut plane = plane_with_dark_window()?;
    let id = strategy();
    register(&mut plane, &id, CELL)?;
    walk_to(&mut plane, &id, GateStage::Pilot)?;
    let mut switch = qip_risk_engine::autonomy::AutonomyController::new();
    plane.ingest(
        &halt_gate(),
        heard(CELL, LON_REGION, start()),
        switch.kill_switch_mut(),
        start(),
    )?;

    let error = match issue(&mut plane, &id, CELL, past_window()) {
        Ok(issued) => panic!(
            "a grant was issued into a dark region: {}",
            issued.envelope().signing_payload()
        ),
        Err(error) => error,
    };
    for expected in [LON_REGION, CELL, "is dark", "window"] {
        assert!(
            error.message().contains(expected),
            "the refusal does not carry `{expected}`: {}",
            error.message()
        );
    }
    assert!(
        plane.envelope(CELL, &id).is_none(),
        "a refused grant left an envelope behind"
    );

    plane.ingest(
        &halt_gate(),
        heard(CELL, LON_REGION, start()),
        switch.kill_switch_mut(),
        past_window(),
    )?;
    let issued = issue(&mut plane, &id, CELL, past_window())?;
    assert_eq!(issued.envelope().strategy(), &id);
    assert!(plane.envelope(CELL, &id).is_some());
    Ok(())
}

#[test]
fn a_dark_regions_share_bound_is_frozen_at_its_last_lit_value_while_the_plan_moves_and_no_other_bound_moves()
-> Result<()> {
    // ADR 0079 decision four. The allocator keeps sizing while a region is
    // silent, and the plan it produces will move; a dark region's cells are
    // partitioned at the bound they last had while lit, a lit region's at
    // the plan's current figure, and a dark cell that was never partitioned
    // while lit is withheld with the reason — nothing new exists because a
    // region went quiet.
    let mut plane = plane_with_dark_window()?;
    let mut switch = qip_risk_engine::autonomy::AutonomyController::new();
    plane.ingest(
        &halt_gate(),
        heard(CELL, LON_REGION, start()),
        switch.kill_switch_mut(),
        start(),
    )?;
    plane.ingest(
        &halt_gate(),
        heard(NYC_CELL, NYC_REGION, start()),
        switch.kill_switch_mut(),
        start(),
    )?;
    let membership = RegionMembership::new(
        BTreeMap::from([
            (LON_REGION.to_string(), dec!("1000")),
            (NYC_REGION.to_string(), dec!("1000")),
        ]),
        BTreeMap::from([
            (CELL.to_string(), LON_REGION.to_string()),
            ("cell-lon-2".to_string(), LON_REGION.to_string()),
            (NYC_CELL.to_string(), NYC_REGION.to_string()),
        ]),
    )?;

    let lit = plane.region_shares(
        &share_plan(&[(CELL, "600"), (NYC_CELL, "500")]),
        &membership,
        start(),
    )?;
    assert_eq!(share_amount(&lit, CELL), Some(dec!("600")));
    assert_eq!(share_amount(&lit, NYC_CELL), Some(dec!("500")));
    assert_eq!(share_amount(&lit, "cell-lon-2"), Some(Decimal::ZERO));

    // New York speaks again; London does not.
    plane.ingest(
        &halt_gate(),
        heard(NYC_CELL, NYC_REGION, start()),
        switch.kill_switch_mut(),
        past_window(),
    )?;
    assert_eq!(plane.dark_regions(past_window()), dark_set(&[LON_REGION]));
    let moved = share_plan(&[(CELL, "300"), (NYC_CELL, "700"), ("cell-lon-2", "100")]);
    let dark = plane.region_shares(&moved, &membership, past_window())?;
    assert_eq!(
        share_amount(&dark, CELL),
        Some(dec!("600")),
        "the dark region's bound moved with the plan"
    );
    assert_eq!(
        share_amount(&dark, "cell-lon-2"),
        Some(Decimal::ZERO),
        "a dark cell was given a share the plan produced after the region went quiet"
    );
    assert_eq!(
        share_amount(&dark, NYC_CELL),
        Some(dec!("700")),
        "a lit region's bound was frozen too"
    );

    // A dark cell never partitioned while lit gets nothing, and the reason
    // travels with the withheld slot.
    let with_newcomer = RegionMembership::new(
        membership.grants().clone(),
        membership
            .cells()
            .iter()
            .map(|(cell, region)| (cell.clone(), region.clone()))
            .chain(std::iter::once((
                "cell-lon-3".to_string(),
                LON_REGION.to_string(),
            )))
            .collect(),
    )?;
    let withheld = plane.region_shares(&moved, &with_newcomer, past_window())?;
    assert!(withheld.for_cell("cell-lon-3").is_none());
    assert!(
        withheld
            .withheld()
            .get("cell-lon-3")
            .is_some_and(|reason| reason.contains("dark")),
        "the newcomer was not withheld with the reason: {:?}",
        withheld.withheld()
    );

    // Once London speaks the plan's current figure applies again.
    let later = past_window().saturating_add(Duration::from_secs(1));
    plane.ingest(
        &halt_gate(),
        heard(CELL, LON_REGION, start()),
        switch.kill_switch_mut(),
        later,
    )?;
    let lit_again = plane.region_shares(&moved, &membership, later)?;
    assert_eq!(share_amount(&lit_again, CELL), Some(dec!("300")));
    assert_eq!(share_amount(&lit_again, "cell-lon-2"), Some(dec!("100")));
    Ok(())
}

#[test]
fn after_a_region_goes_dark_no_derived_quantity_is_smaller_than_the_last_reports_and_nothing_new_exists()
-> Result<()> {
    // The invariant ADR 0079 decision seven writes out, in its own shape: a
    // book crowded across `minimum_cells_for_crowding` cells; silence one
    // past the window; every derived quantity is held and nothing new
    // exists; then the region speaks and it clears with none of the above
    // having moved. The mutation this catches is the one §36.3 row three
    // literally asks for — `positions.remove` for a silent cell — which
    // lowers the cell count `crowded` needs and withdraws a recall.
    let mut plane = plane_with_dark_window()?;
    let cells = [
        (CELL, LON_REGION),
        (NYC_CELL, NYC_REGION),
        (SIN_CELL, SIN_REGION),
    ];
    let ids: Vec<StrategyId> = cells
        .iter()
        .map(|(cell, _)| StrategyId::new(format!("momentum-{cell}")))
        .collect();
    for ((cell, _), id) in cells.iter().zip(&ids) {
        register(&mut plane, id, cell)?;
        walk_to(&mut plane, id, GateStage::Pilot)?;
        issue(&mut plane, id, cell, start())?;
    }
    let signatures_before: Vec<Option<String>> = cells
        .iter()
        .zip(&ids)
        .map(|((cell, _), id)| {
            plane
                .envelope(cell, id)
                .map(|envelope| envelope.signature().to_string())
        })
        .collect();
    assert!(signatures_before.iter().all(Option::is_some));
    let membership = RegionMembership::new(
        cells
            .iter()
            .map(|(_, region)| ((*region).to_string(), plane.config().per_cell))
            .collect(),
        cells
            .iter()
            .map(|(cell, region)| ((*cell).to_string(), (*region).to_string()))
            .collect(),
    )?;
    let report_of = |cell: &str, region: &str, id: &StrategyId, at: Timestamp| {
        heard(cell, region, at).with_positions(vec![position(cell, id, INSTRUMENT, dec!("1000"))])
    };
    let shares_at = |plane: &mut CentralPlane, at: Timestamp| -> BTreeMap<String, Decimal> {
        plane
            .grant_manifests(cells.iter().map(|(cell, _)| *cell), &membership, 0.0, at)
            .decisions()
            .iter()
            .filter_map(|(cell, decision)| match decision {
                ManifestDecision::Ship(share) => Some((cell.clone(), share.amount())),
                ManifestDecision::Withhold(_) => None,
            })
            .collect()
    };
    let findings = |findings: &[qip_capital::exposure::ConcentrationFinding]| {
        findings
            .iter()
            .map(|finding| (finding.axis, finding.bucket.clone(), finding.gross))
            .collect::<Vec<_>>()
    };

    let mut switch = qip_risk_engine::autonomy::AutonomyController::new();
    let mut last = None;
    for ((cell, region), id) in cells.iter().zip(&ids) {
        last = Some(plane.ingest(
            &halt_gate(),
            report_of(cell, region, id, start()),
            switch.kill_switch_mut(),
            start(),
        )?);
    }
    let lit = last.ok_or_else(|| qip_core::Error::not_found("three reports were ingested"))?;
    // The premise: the book is crowded across all three cells, breaches a
    // concentration, and recalls every one of them.
    assert_eq!(lit.crowded.len(), 1, "{:?}", lit.crowded);
    assert_eq!(lit.crowded[0].cells.len(), 3);
    assert!(!lit.concentrations.is_empty());
    assert_eq!(lit.recalls.len(), 3);
    let gross_lit = plane.gross_notional_by_cell();
    assert_eq!(gross_lit.len(), 3);
    let shares_lit = shares_at(&mut plane, start());
    assert_eq!(
        shares_lit.len(),
        3,
        "the premise: every cell was shipped a share"
    );

    // London falls silent past the window; the other two keep reporting.
    let now = past_window();
    let mut last = None;
    for ((cell, region), id) in cells.iter().zip(&ids).skip(1) {
        last = Some(plane.ingest(
            &halt_gate(),
            report_of(cell, region, id, now),
            switch.kill_switch_mut(),
            now,
        )?);
    }
    let dark = last.ok_or_else(|| qip_core::Error::not_found("two reports were ingested"))?;
    assert_eq!(plane.dark_regions(now), dark_set(&[LON_REGION]));

    // Held, not dropped: the same instrument, the same cells, the same
    // findings at no smaller a gross, and the silent cell still recalled.
    assert_eq!(
        dark.crowded.len(),
        1,
        "the crowding vanished: {:?}",
        dark.crowded
    );
    assert_eq!(dark.crowded[0].instrument, INSTRUMENT);
    assert_eq!(dark.crowded[0].cells, lit.crowded[0].cells);
    assert!(dark.crowded[0].cells.contains(&CELL.to_string()));
    assert_eq!(
        findings(&dark.concentrations),
        findings(&lit.concentrations)
    );
    assert!(
        dark.recalls.iter().any(|order| order.cell == CELL),
        "the silent cell was dropped from the recall set: {:?}",
        dark.recalls
    );
    assert_eq!(dark.recalls.len(), lit.recalls.len());
    assert_eq!(plane.gross_notional_by_cell(), gross_lit);
    assert!(
        plane.darkness_of(CELL, now).is_some(),
        "the held book is not marked as a dark region's"
    );

    // Nothing new: no grant, the slot names the region, the withdrawn set
    // and every region's share bound are where they were.
    assert!(issue(&mut plane, &ids[0], CELL, now).is_err());
    let constraints = plane.feasibility_constraints(now);
    assert_eq!(constraints.dark_regions, dark_set(&[LON_REGION]));
    assert!(constraints.withdrawn_venues.is_empty());
    assert_eq!(shares_at(&mut plane, now), shares_lit);
    let signatures_dark: Vec<Option<String>> = cells
        .iter()
        .zip(&ids)
        .map(|((cell, _), id)| {
            plane
                .envelope(cell, id)
                .map(|envelope| envelope.signature().to_string())
        })
        .collect();
    assert_eq!(signatures_dark, signatures_before);

    // The region speaks, through the same door, and clears — with none of
    // the above having moved in the meantime.
    let later = now.saturating_add(Duration::from_secs(1));
    let cleared = plane.ingest(
        &halt_gate(),
        report_of(CELL, LON_REGION, &ids[0], later),
        switch.kill_switch_mut(),
        later,
    )?;
    assert!(plane.dark_regions(later).is_empty());
    assert_eq!(cleared.crowded[0].cells, lit.crowded[0].cells);
    assert_eq!(
        findings(&cleared.concentrations),
        findings(&lit.concentrations)
    );
    assert_eq!(plane.gross_notional_by_cell(), gross_lit);
    assert_eq!(shares_at(&mut plane, later), shares_lit);
    assert!(plane.feasibility_constraints(later).dark_regions.is_empty());
    Ok(())
}

/// ADR 0080: the view the producer ships a cell is the schedule filtered to
/// that cell and keyed by instrument alone — so one cell never receives
/// another cell's lot, and the instrument key is the one the cell's own book
/// is keyed by rather than a `cell/instrument` string it would have to split.
#[test]
fn the_per_cell_view_of_scheduled_unwinds_names_only_that_cells_lots_keyed_by_instrument()
-> Result<()> {
    use qip_contracts::message::BookSide;

    let mut platform = platform()?;
    let id = strategy();
    register(platform.central_mut(), &id, CELL)?;
    walk_to(platform.central_mut(), &id, GateStage::Pilot)?;
    let (order, fill) = strategy_order_and_fill(
        &id,
        "ord-view-1",
        BookSide::Ask,
        dec!("100"),
        dec!("50"),
        start(),
    );
    platform.ingest_cell_report(
        CellReport::new(CELL, start())
            .with_orders(vec![order])
            .with_fills(vec![fill]),
        start(),
    )?;
    let LearningReportAt { retired_at, .. } = retire_by_decay(&mut platform, &id)?;
    // Premise: the whole schedule lists the lot, so an empty per-cell view
    // below would be the filter's doing and not an empty schedule's.
    assert_eq!(
        platform
            .central()
            .scheduled_unwinds()
            .get(&id)
            .and_then(|lots| lots.get(&format!("{CELL}/{INSTRUMENT}"))),
        Some(&dec!("-100")),
        "premise: the retirement did not schedule the lot"
    );

    let mine = platform.central().scheduled_unwinds_for(CELL);
    assert_eq!(
        mine.get(&id).and_then(|lots| lots.get(INSTRUMENT)),
        Some(&dec!("-100")),
        "the cell's own view does not name its lot by instrument: {mine:?}"
    );
    assert_eq!(
        mine.get(&id).map(BTreeMap::len),
        Some(1),
        "the view carries a key other than the instrument: {mine:?}"
    );
    assert!(
        platform
            .central()
            .scheduled_unwinds_for("a-cell-holding-nothing")
            .is_empty(),
        "a cell holding none of the strategy's lots was handed one"
    );

    // The view empties by the same arithmetic the schedule does once the
    // cell reports the flatten — no completion record, the books alone.
    let later = retired_at.saturating_add(Duration::from_hours(1));
    let (order, fill) = strategy_order_and_fill(
        &id,
        "ord-view-2",
        BookSide::Bid,
        dec!("100"),
        dec!("52"),
        later,
    );
    platform.ingest_cell_report(
        CellReport::new(CELL, later)
            .with_orders(vec![order])
            .with_fills(vec![fill]),
        later,
    )?;
    assert!(
        platform.central().scheduled_unwinds_for(CELL).is_empty(),
        "the lot was flattened and the cell's view still lists it: {:?}",
        platform.central().scheduled_unwinds_for(CELL)
    );
    Ok(())
}

// --- the operator's capital grant (ADR 0075; blueprint §36.3) ----------------

/// The producer every capital-grant signature record carries, as a literal so
/// this suite reads the log the way a replay would rather than through the
/// kernel's constant.
const CAPITAL_GRANT_PRODUCER: &str = "kernel/capital-grant";

fn grant_records(platform: &Platform) -> Result<Vec<qip_kernel::CapitalGrantEntry>> {
    platform
        .event_log()
        .records()
        .iter()
        .filter(|record| record.event.lineage.producer == CAPITAL_GRANT_PRODUCER)
        .map(|record| {
            qip_streaming::envelope::StreamEnvelope::from_frame(&record.event)
                .and_then(|envelope| envelope.decode::<qip_kernel::CapitalGrantEntry>())
                .map(|envelope| envelope.body)
        })
        .collect()
}

/// A platform with one strategy standing at pilot, sized by the allocator,
/// and no envelope — the state the operator route finds.
fn platform_at_pilot(id: &StrategyId) -> Result<Platform> {
    let config = PlatformConfig::default();
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let mut platform = Platform::new(config, context, Telemetry::silent(), universe(), limits())?;
    // R12-RISK-4096: an order on an instrument nothing has priced is refused,
    // so each listed instrument has observed its catalogue price as a close.
    platform.observe_listed_closes(start());
    register(platform.central_mut(), id, CELL)?;
    walk_to(platform.central_mut(), id, GateStage::Pilot)?;
    assert!(
        platform.central().envelope(CELL, id).is_none(),
        "premise: {id} stands at pilot and holds no envelope"
    );
    assert!(
        grant_records(&platform)?.is_empty(),
        "premise: no grant record before anyone signs"
    );
    Ok(platform)
}

#[test]
fn two_operators_present_together_issue_a_grant_through_the_platforms_intent_and_the_decision_is_logged_before_the_envelope()
-> Result<()> {
    // `CentralPlane::issue` had no production caller, and its doc forbids a
    // cycle stage being one. This is the route's intent: two people, the
    // approval naming the cell the allocator sizes at, the pair's decision
    // in the log before the plane is asked, and the envelope after.
    let id = strategy();
    let mut platform = platform_at_pilot(&id)?;
    let first_at = start();
    let second_at = start().saturating_add(Duration::from_mins(2));

    let first = platform.issue_capital(
        &id,
        &operator("alice.chen", first_at),
        first_at,
        "the pilot gate passed and the allocator sized it inside the budget",
        first_at,
    )?;
    assert_eq!(first.outcome, "awaiting_countersignature");
    assert_eq!(
        first.cell, CELL,
        "the approval names the cell the allocator sized at"
    );
    assert!(
        platform.central().envelope(CELL, &id).is_none(),
        "one signature issued an envelope"
    );
    assert_eq!(platform.pending_capital_grant(&id), Some(first_at));

    let second = platform.issue_capital(
        &id,
        &operator("bram.oduya", second_at),
        second_at,
        "reviewed the allocation and the pilot evidence independently",
        second_at,
    )?;
    assert_eq!(second.outcome, "issued", "{second:?}");
    assert_eq!(second.second_approver.as_deref(), Some("bram.oduya"));
    let envelope = platform
        .central()
        .envelope(CELL, &id)
        .ok_or_else(|| qip_core::Error::not_found("the envelope the pair issued"))?;
    assert_eq!(second.gross_limit, Some(envelope.gross_limit()));
    assert!(platform.pending_capital_grant(&id).is_none());

    // The approval the chain recorded names the request's own subject —
    // `CapitalRequest::subject`'s form, spelled by the compliance type and
    // not by this test — and the requester is the allocator, never a signer.
    let grant = platform
        .central()
        .compliance()
        .approvals()
        .grants()
        .last()
        .cloned()
        .ok_or_else(|| qip_core::Error::not_found("the chain's grant record"))?;
    let request = CapitalRequest {
        strategy: id.clone(),
        cell: CELL.to_string(),
        gross_limit: envelope.gross_limit(),
        order_limit: envelope.order_limit(),
        loss_limit: envelope.loss_limit(),
        venues: vec![venue()],
        expires_at: envelope.expires_at(),
        requested_by: grant.requested_by.clone(),
        exposure: envelope.exposure().cloned(),
        drawdown: envelope.drawdown().cloned(),
        authority: envelope.bounds().cloned(),
    };
    assert_eq!(grant.subject, request.subject());
    assert_eq!(
        grant.approvers,
        vec!["alice.chen".to_string(), "bram.oduya".to_string()]
    );
    assert!(
        !grant.approvers.contains(&grant.requested_by),
        "a signer is recorded as the requester: {}",
        grant.requested_by
    );

    // Three records, in the order the acts happened: the first signature,
    // the pair's decision, then the plane's answer. The middle one is what
    // "journalled before the plane mutates" means, and a process that died
    // between the second and third records would leave a decision with no
    // outcome — a crash to investigate, never a grant to assume.
    let records = grant_records(&platform)?;
    let outcomes: Vec<&str> = records.iter().map(|entry| entry.outcome.as_str()).collect();
    assert_eq!(
        outcomes,
        vec!["awaiting_countersignature", "countersigned", "issued"]
    );
    assert_eq!(records[2].gross_limit, Some(envelope.gross_limit()));
    Ok(())
}

/// ADR 0123, R12-LEDGER-5016: issuing a grant funds its book at the
/// authoritative ledger. The funding is the one `CapitalGrantFunded`
/// operation queued beside the desk's treasury funding; it carries the
/// grant's whole gross limit (the envelope reserves nothing, so the
/// deployable capital is the grant), the region the cell last reported, the
/// allocation's venue and the envelope's own window; its postings debit the
/// grant's book and credit the central treasury; and its id is the desk
/// chain, the kind and the grant's own identity. A restart over the same log
/// — which holds no envelope — re-queues the funding byte for byte, so the
/// resend carries the digest the first send did and the ledger answers a
/// duplicate rather than a conflict.
///
/// Mutation: in `Platform::fund_capital_grant`, journal the record but do
/// not push the operation — the first `pending_desk_operations` count stays
/// at one and the "the grant funded no book" assertion fails. Mutation: in
/// `requeue_capital_grant_operations`, extend with nothing — the restart
/// holds no funding and the re-queue assertion fails.
#[test]
fn issuing_a_grant_queues_its_funding_for_the_ledger_and_a_restart_requeues_the_same_record()
-> Result<()> {
    use qip_contracts::ledger::{Account, Direction};
    use qip_contracts::ledger_operation::OperationKind;

    let directory = std::env::temp_dir().join(format!(
        "qip-kernel-grant-funding-{}-{}",
        std::process::id(),
        start().as_nanos()
    ));
    let _ = std::fs::remove_dir_all(&directory);
    let path = directory.join("events.jsonl");
    let id = strategy();
    let first_at = start();
    let second_at = start().saturating_add(Duration::from_mins(2));
    let region = "europe-west2";

    let funding = {
        let config = PlatformConfig::default().with_event_log_file(&path);
        let (context, _clock) = Context::deterministic(start(), config.seed);
        let mut platform =
            Platform::new(config, context, Telemetry::silent(), universe(), limits())?;
        register(platform.central_mut(), &id, CELL)?;
        walk_to(platform.central_mut(), &id, GateStage::Pilot)?;
        // The cell has spoken once, so the centre holds a region for it.
        platform.ingest_cell_report(
            CellReport::new(CELL, first_at).with_region(region),
            first_at,
        )?;
        assert_eq!(
            platform.pending_desk_operations().len(),
            1,
            "premise: only the desk's treasury funding is queued before a grant"
        );
        platform.issue_capital(
            &id,
            &operator("alice.chen", first_at),
            first_at,
            "the pilot gate passed and the allocator sized it inside the budget",
            first_at,
        )?;
        assert_eq!(
            platform.pending_desk_operations().len(),
            1,
            "one signature funded a book"
        );
        let issued = platform.issue_capital(
            &id,
            &operator("bram.oduya", second_at),
            second_at,
            "reviewed the allocation and the pilot evidence independently",
            second_at,
        )?;
        assert_eq!(issued.outcome, "issued", "{issued:?}");
        let envelope = platform
            .central()
            .envelope(CELL, &id)
            .cloned()
            .ok_or_else(|| qip_core::Error::not_found("the envelope the pair issued"))?;

        let operations = platform.pending_desk_operations();
        assert_eq!(
            operations.len(),
            2,
            "the grant funded no book: {operations:?}"
        );
        let funding = operations[1].clone();
        let chain = platform.config().desk_chain.clone();
        assert_eq!(
            funding.operation_id,
            format!(
                "{chain}:capital-grant-funded:{}@{CELL}@{}",
                id.as_str(),
                second_at.as_secs()
            )
        );
        assert_eq!(funding.origin, chain, "the shipper refuses another origin");
        assert_eq!(
            funding.sequence, 1,
            "the treasury funding holds sequence zero on the same origin"
        );
        assert_eq!(funding.recorded_at, second_at);
        let OperationKind::CapitalGrantFunded {
            treasury,
            cell,
            unit,
            grant,
        } = &funding.kind
        else {
            panic!("the grant's funding is not a CapitalGrantFunded: {funding:?}");
        };
        assert_eq!(treasury, qip_kernel::platform::CENTRAL_TREASURY);
        assert_eq!(cell, CELL);
        assert_eq!(unit, qip_kernel::desk_ledger::DESK_QUOTE_UNIT);
        assert_eq!(grant.strategy, id);
        assert_eq!(grant.region, region);
        assert_eq!(grant.venue, venue());
        assert_eq!(grant.amount, envelope.gross_limit());
        assert_eq!(grant.liquidity_reserve, Decimal::ZERO);
        assert_eq!(
            grant.deployable(),
            envelope.gross_limit(),
            "the envelope reserves nothing, so the whole grant is deployable"
        );
        assert_eq!(grant.risk_budget, envelope.loss_limit());
        assert_eq!(grant.granted_at, second_at);
        assert_eq!(grant.expires_at, envelope.expires_at());
        assert!(grant.is_live(funding.recorded_at));

        let event = funding.to_event()?;
        let postings = event.postings();
        assert_eq!(postings.len(), 2, "{postings:?}");
        let debit = &postings[0];
        let credit = &postings[1];
        assert_eq!(debit.direction, Direction::Debit);
        assert_eq!(
            debit.account,
            Account::Trading {
                cell: CELL.to_string(),
                strategy: id.as_str().to_string(),
            }
        );
        assert_eq!(debit.amount, envelope.gross_limit());
        assert_eq!(credit.direction, Direction::Credit);
        assert_eq!(
            credit.account,
            Account::Treasury {
                treasury: qip_kernel::platform::CENTRAL_TREASURY.to_string(),
            }
        );
        assert_eq!(credit.amount, envelope.gross_limit());
        assert_eq!(event.source().order_id, funding.operation_id);
        funding
    };

    // The restart: a fresh process over the same log, an hour on, nothing
    // registered and no envelope in the plane — and the funding queued
    // again, byte for byte, because the record and not the grant is replayed.
    let config = PlatformConfig::default().with_event_log_file(&path);
    let (context, _clock) =
        Context::deterministic(start().saturating_add(Duration::from_hours(1)), config.seed);
    let restarted = Platform::new(config, context, Telemetry::silent(), universe(), limits())?;
    assert!(
        restarted.central().envelope(CELL, &id).is_none(),
        "premise: the plane's envelopes do not survive a restart"
    );
    let requeued: Vec<_> = restarted
        .pending_desk_operations()
        .iter()
        .filter(|operation| matches!(operation.kind, OperationKind::CapitalGrantFunded { .. }))
        .collect();
    assert_eq!(
        requeued.len(),
        1,
        "the restart did not re-queue the grant's funding: {:?}",
        restarted.pending_desk_operations()
    );
    assert_eq!(
        *requeued[0], funding,
        "the restart rebuilt the funding instead of replaying it"
    );
    assert_eq!(requeued[0].digest()?, funding.digest()?);
    let OperationKind::CapitalGrantFunded { grant, .. } = &requeued[0].kind else {
        panic!("the requeued operation is not a funding: {requeued:?}");
    };
    let internal = restarted.treasury().internal_funding();
    assert_eq!(
        internal.receivable(qip_kernel::platform::CENTRAL_TREASURY),
        grant.amount,
        "the restart did not rebuild the internal funding from the log"
    );
    assert!(internal.is_balanced());
    Ok(())
}

/// A grant sized at a cell the centre has never heard from is still funded
/// — the ledger's postings read the cell and the strategy — and its record
/// says the region is unknown rather than guessing one from the cell's name.
///
/// Mutation: in `Platform::fund_capital_grant`, fall back to the cell's name
/// as the region — the region assertion fails.
#[test]
fn a_grant_to_a_cell_the_centre_has_never_heard_from_is_funded_under_an_unknown_region()
-> Result<()> {
    use qip_contracts::ledger_operation::OperationKind;
    let id = strategy();
    let mut platform = platform_at_pilot(&id)?;
    assert!(
        platform.central().last_heard().get(CELL).is_none(),
        "premise: the centre has never heard from {CELL}"
    );
    let first_at = start();
    let second_at = start().saturating_add(Duration::from_mins(2));
    platform.issue_capital(
        &id,
        &operator("alice.chen", first_at),
        first_at,
        "the pilot gate passed and the allocator sized it inside the budget",
        first_at,
    )?;
    platform.issue_capital(
        &id,
        &operator("bram.oduya", second_at),
        second_at,
        "reviewed the allocation and the pilot evidence independently",
        second_at,
    )?;
    let funding = platform
        .pending_desk_operations()
        .iter()
        .find(|operation| matches!(operation.kind, OperationKind::CapitalGrantFunded { .. }))
        .cloned()
        .ok_or_else(|| qip_core::Error::not_found("the grant's funding"))?;
    let OperationKind::CapitalGrantFunded { grant, .. } = &funding.kind else {
        unreachable!("filtered on the kind");
    };
    assert_eq!(grant.region, "unknown");
    assert_ne!(grant.region, CELL);
    Ok(())
}

// --- a capital grant's recall (ADR 0123, Amendment 1) ------------------------

/// Two operators issue `id`'s grant through the platform's intent, signing
/// at `first_at` and `second_at`; the entry the countersignature returned.
fn issue_through_platform(
    platform: &mut Platform,
    id: &StrategyId,
    first_at: Timestamp,
    second_at: Timestamp,
) -> Result<qip_kernel::platform::CapitalGrantEntry> {
    platform.issue_capital(
        id,
        &operator("alice.chen", first_at),
        first_at,
        "the pilot gate passed and the allocator sized it inside the budget",
        first_at,
    )?;
    let issued = platform.issue_capital(
        id,
        &operator("bram.oduya", second_at),
        second_at,
        "reviewed the allocation and the pilot evidence independently",
        second_at,
    )?;
    assert_eq!(issued.outcome, "issued", "{issued:?}");
    Ok(issued)
}

/// The capital-grant operations queued for the ledger, fundings and
/// recalls, in queue order.
fn grant_operations(platform: &Platform) -> Vec<qip_contracts::ledger_operation::LedgerOperation> {
    use qip_contracts::ledger_operation::OperationKind;
    platform
        .pending_desk_operations()
        .iter()
        .filter(|operation| {
            matches!(
                operation.kind,
                OperationKind::CapitalGrantFunded { .. }
                    | OperationKind::CapitalGrantRecalled { .. }
            )
        })
        .cloned()
        .collect()
}

fn recalls_queued(platform: &Platform) -> Vec<qip_contracts::ledger_operation::LedgerOperation> {
    use qip_contracts::ledger_operation::OperationKind;
    grant_operations(platform)
        .into_iter()
        .filter(|operation| matches!(operation.kind, OperationKind::CapitalGrantRecalled { .. }))
        .collect()
}

/// The book's deployable capital at the ledger as the queued operations
/// would leave it: fundings added, recalls subtracted, for one book.
fn book_funded(platform: &Platform, cell: &str, id: &StrategyId) -> Decimal {
    use qip_contracts::ledger_operation::OperationKind;
    grant_operations(platform)
        .iter()
        .fold(Decimal::ZERO, |sum, operation| match &operation.kind {
            OperationKind::CapitalGrantFunded {
                cell: funded,
                grant,
                ..
            } if funded == cell && &grant.strategy == id => sum + grant.deployable(),
            OperationKind::CapitalGrantRecalled {
                cell: recalled,
                grant,
                ..
            } if recalled == cell && &grant.strategy == id => sum - grant.deployable(),
            _ => sum,
        })
}

/// ADR 0123, Amendment 1: the cycle that observes a grant's window has
/// ended recalls the grant's deployable capital from its book at the ledger
/// — one `CapitalGrantRecalled` operation, cause `expired`, the funding's
/// accounts swapped for the funding's own grant, under the id the grant's
/// identity alone makes and the next sequence on the chain — and a later
/// cycle recalls nothing again, because the funding is no longer
/// outstanding. A cycle before the expiry recalls nothing: the fact has not
/// happened.
///
/// Mutation: in `Platform::recall_lapsed_capital_grants`, filter on nothing
/// (`false`) — the cycle at expiry queues no recall and the first count
/// fails. Mutation: in `Platform::recall_capital_grant`, do not remove the
/// grant from `capital_grant_fundings` — the next cycle recalls it again
/// and the once-only assertion fails.
#[test]
fn a_grant_whose_window_has_ended_is_recalled_at_the_ledger_once_by_the_cycle_that_observes_it()
-> Result<()> {
    use qip_contracts::ledger::{Account, Direction};
    use qip_contracts::ledger_operation::{CapitalRecallCause, OperationKind};
    let id = strategy();
    let mut platform = platform_at_pilot(&id)?;
    let first_at = start();
    let second_at = start().saturating_add(Duration::from_mins(2));
    issue_through_platform(&mut platform, &id, first_at, second_at)?;
    let funding = grant_operations(&platform)
        .into_iter()
        .next()
        .ok_or_else(|| qip_core::Error::not_found("the grant's funding"))?;
    let OperationKind::CapitalGrantFunded { grant, .. } = funding.kind.clone() else {
        panic!("the first grant operation is not the funding: {funding:?}");
    };
    let expires_at = grant.expires_at;
    assert!(
        expires_at > second_at.saturating_add(Duration::from_hours(1)),
        "premise: the window outlasts the cycle before expiry"
    );

    // Before the window ends: nothing to recall.
    let before = second_at.saturating_add(Duration::from_hours(1));
    platform.run_cycle(before);
    assert!(
        recalls_queued(&platform).is_empty(),
        "a live grant was recalled: {:?}",
        recalls_queued(&platform)
    );
    assert_eq!(book_funded(&platform, CELL, &id), grant.deployable());

    // The cycle that observes the window has ended.
    let report = platform.run_cycle(expires_at);
    let recalls = recalls_queued(&platform);
    assert_eq!(
        recalls.len(),
        1,
        "the expired grant was not recalled: {:?}",
        platform.pending_desk_operations()
    );
    let recall = &recalls[0];
    let chain = platform.config().desk_chain.clone();
    assert_eq!(
        recall.operation_id,
        format!("{chain}:capital-grant-recalled:{}", grant.grant_id),
        "the recall's id is the grant's identity and nothing else"
    );
    assert_eq!(recall.origin, chain);
    assert_eq!(
        recall.sequence,
        funding.sequence + 1,
        "the chain's counter runs over fundings and recalls alike"
    );
    assert_eq!(recall.recorded_at, expires_at);
    let OperationKind::CapitalGrantRecalled {
        treasury,
        cell,
        unit,
        grant: recalled,
        cause,
    } = &recall.kind
    else {
        panic!("not a CapitalGrantRecalled: {recall:?}");
    };
    assert_eq!(*cause, CapitalRecallCause::Expired);
    assert_eq!(treasury, qip_kernel::platform::CENTRAL_TREASURY);
    assert_eq!(cell, CELL);
    assert_eq!(unit, qip_kernel::desk_ledger::DESK_QUOTE_UNIT);
    assert_eq!(
        *recalled, grant,
        "the recall carries the grant the funding stated, not one restated"
    );
    assert!(
        platform
            .treasury()
            .internal_funding()
            .is_extinguished(&grant.grant_id),
        "a recall did not repay the internal funding the grant created"
    );
    let postings = recall.to_event()?.postings().to_vec();
    assert_eq!(postings.len(), 2, "{postings:?}");
    assert_eq!(postings[0].direction, Direction::Debit);
    assert_eq!(
        postings[0].account,
        Account::Treasury {
            treasury: qip_kernel::platform::CENTRAL_TREASURY.to_string(),
        }
    );
    assert_eq!(postings[1].direction, Direction::Credit);
    assert_eq!(
        postings[1].account,
        Account::Trading {
            cell: CELL.to_string(),
            strategy: id.as_str().to_string(),
        }
    );
    assert_eq!(postings[1].amount, grant.deployable());
    assert_eq!(
        book_funded(&platform, CELL, &id),
        Decimal::ZERO,
        "the funding and its recall do not net the book to zero"
    );
    let act = report
        .stages
        .iter()
        .find(|stage| stage.stage == qip_kernel::cycle::Stage::Act)
        .ok_or_else(|| qip_core::Error::not_found("the ACT stage"))?;
    assert!(
        act.detail
            .contains("1 capital grant(s) recalled at the ledger at expiry"),
        "the stage record does not say what it did: {}",
        act.detail
    );
    assert!(act.problems.is_empty(), "{:?}", act.problems);

    // Once: the next cycle finds nothing outstanding.
    platform.run_cycle(expires_at.saturating_add(Duration::from_hours(1)));
    assert_eq!(
        recalls_queued(&platform).len(),
        1,
        "the expired grant was recalled twice: {:?}",
        recalls_queued(&platform)
    );
    Ok(())
}

/// ADR 0123, Amendment 1: a recall order the plane issues on a report — a
/// concentration finding — recalls the grant's funding at the ledger on the
/// same ingestion, with cause `revoked` and inside the window, and a second
/// report that recalls the same grant recalls its funding no second time.
///
/// Mutation: in `Platform::ingest_cell_report`, skip the loop over
/// `ingestion.recalls` — no recall is queued and the first count fails.
/// Mutation: in `Platform::recall_capital_grant`, do not remove the grant
/// from `capital_grant_fundings` — the second report queues a second
/// recall and the once-only assertion fails.
#[test]
fn a_recall_order_on_a_report_recalls_the_grants_funding_at_the_ledger_once() -> Result<()> {
    use qip_contracts::ledger_operation::{CapitalRecallCause, OperationKind};
    let id = strategy();
    let mut platform = platform_at_pilot(&id)?;
    let first_at = start();
    let second_at = start().saturating_add(Duration::from_mins(2));
    issue_through_platform(&mut platform, &id, first_at, second_at)?;
    let funded = book_funded(&platform, CELL, &id);
    assert!(funded.is_positive(), "premise: the grant funded the book");

    // The whole book in one name breaches the instrument concentration and
    // the plane recalls the grant.
    let reported_at = second_at.saturating_add(Duration::from_mins(5));
    let report = CellReport::new(CELL, reported_at).with_positions(vec![position(
        CELL,
        &id,
        INSTRUMENT,
        dec!("1000"),
    )]);
    let ingestion = platform.ingest_cell_report(report, reported_at)?;
    assert_eq!(
        ingestion.recalls.len(),
        1,
        "premise: the plane recalled the grant: {:?}",
        ingestion.concentrations
    );
    let recalls = recalls_queued(&platform);
    assert_eq!(
        recalls.len(),
        1,
        "the recall order did not recall the funding: {:?}",
        platform.pending_desk_operations()
    );
    let OperationKind::CapitalGrantRecalled { cause, grant, .. } = &recalls[0].kind else {
        panic!("not a CapitalGrantRecalled: {:?}", recalls[0]);
    };
    assert_eq!(*cause, CapitalRecallCause::Revoked);
    assert!(
        grant.is_live(reported_at),
        "premise: revoked inside the window"
    );
    assert_eq!(recalls[0].recorded_at, reported_at);
    assert_eq!(book_funded(&platform, CELL, &id), Decimal::ZERO);

    // The same finding on the next report: the plane issues its order
    // again, the ledger hears nothing new.
    let again_at = reported_at.saturating_add(Duration::from_mins(1));
    let report = CellReport::new(CELL, again_at).with_positions(vec![position(
        CELL,
        &id,
        INSTRUMENT,
        dec!("1000"),
    )]);
    let ingestion = platform.ingest_cell_report(report, again_at)?;
    assert_eq!(ingestion.recalls.len(), 1, "premise: recalled again");
    assert_eq!(
        recalls_queued(&platform).len(),
        1,
        "a second recall order recalled the funding twice: {:?}",
        recalls_queued(&platform)
    );
    Ok(())
}

/// A grant's id is its strategy, its cell and the second it was granted in,
/// so a pair of signatures repeated inside one second issues the same grant.
/// The platform once funded it twice: one operation id reached the ledger
/// under two digests, which the ledger refuses, and since the internal
/// funding was added (R12-CAPITAL-1098) the second issue failed after its
/// records were already in the log. It is one grant and has one funding.
///
/// Mutation: make `Platform::grant_already_funded` return `Ok(false)` — the
/// second issue fails on the internal funding it finds already recorded.
#[test]
fn a_grant_issued_twice_within_one_second_is_funded_once() -> Result<()> {
    let id = strategy();
    let mut platform = platform_at_pilot(&id)?;
    let at = start();
    issue_through_platform(&mut platform, &id, at, at)?;
    let funded = grant_operations(&platform);
    assert_eq!(funded.len(), 1, "premise: the grant funded its book once");
    let lent = platform
        .treasury()
        .internal_funding()
        .receivable(qip_kernel::platform::CENTRAL_TREASURY);
    assert!(lent.is_positive(), "premise: the treasury lent the capital");

    issue_through_platform(&mut platform, &id, at, at)?;
    assert_eq!(
        grant_operations(&platform),
        funded,
        "the same grant was funded at the ledger a second time"
    );
    assert_eq!(
        platform
            .treasury()
            .internal_funding()
            .receivable(qip_kernel::platform::CENTRAL_TREASURY),
        lent,
        "the same grant was lent a second time"
    );
    Ok(())
}

/// The other half: a grant funded and recalled inside one second cannot be
/// issued again in that second, because its id is spent at the ledger. The
/// refusal is made before the plane signs, so the recalled envelope is not
/// replaced by one no funding backs, and the next second issues normally.
///
/// Mutation: in `Platform::issue_capital`, drop the `grant_already_funded`
/// call from the pre-flight — the refusal then comes after the plane signed,
/// and the journalled outcome reads `issued` instead of `refused`.
#[test]
fn a_grant_recalled_in_the_second_it_was_funded_is_not_issued_again_until_the_next() -> Result<()> {
    let id = strategy();
    let mut platform = platform_at_pilot(&id)?;
    let at = start();
    issue_through_platform(&mut platform, &id, at, at)?;
    let ingestion = platform.ingest_cell_report(
        CellReport::new(CELL, at).with_positions(vec![position(
            CELL,
            &id,
            INSTRUMENT,
            dec!("1000"),
        )]),
        at,
    )?;
    assert_eq!(ingestion.recalls.len(), 1, "premise: the plane recalled it");
    assert_eq!(recalls_queued(&platform).len(), 1);
    let before = grant_operations(&platform);

    let refused = issue_through_platform(&mut platform, &id, at, at)
        .expect_err("a grant id already spent at the ledger was funded again");
    assert!(
        refused.message().contains("later second"),
        "refused for another reason: {}",
        refused.message()
    );
    assert_eq!(
        grant_records(&platform)?
            .last()
            .map(|entry| entry.outcome.clone())
            .as_deref(),
        Some("refused"),
        "the refusal came after the plane had already signed the grant"
    );
    assert_eq!(grant_operations(&platform), before);

    let next = at.saturating_add(Duration::from_secs(1));
    issue_through_platform(&mut platform, &id, next, next)?;
    assert!(book_funded(&platform, CELL, &id).is_positive());
    Ok(())
}

/// ADR 0123, Amendment 1: renewing a book's grant inside the old window
/// recalls the old funding (cause `superseded`) and funds the new one, in
/// that order, so the book's deployable capital at the ledger is the new
/// grant's and never the two summed; and the renewal's expiry later recalls
/// only the new grant.
///
/// Mutation: in `Platform::issue_capital`, skip
/// `recall_superseded_capital_grant` — the book reads the two grants summed
/// and the netting assertion fails.
#[test]
fn renewing_a_grant_recalls_the_old_funding_and_funds_the_new_so_the_book_nets_to_the_live_grant()
-> Result<()> {
    use qip_contracts::ledger_operation::{CapitalRecallCause, OperationKind};
    let id = strategy();
    let mut platform = platform_at_pilot(&id)?;
    let first_at = start();
    let second_at = start().saturating_add(Duration::from_mins(2));
    issue_through_platform(&mut platform, &id, first_at, second_at)?;
    let old = grant_operations(&platform)
        .into_iter()
        .next()
        .ok_or_else(|| qip_core::Error::not_found("the first funding"))?;
    let OperationKind::CapitalGrantFunded {
        grant: old_grant, ..
    } = old.kind.clone()
    else {
        panic!("not a funding: {old:?}");
    };

    let renew_first = start().saturating_add(Duration::from_hours(1));
    let renew_second = renew_first.saturating_add(Duration::from_mins(2));
    assert!(
        old_grant.is_live(renew_second),
        "premise: the renewal is inside the old window"
    );
    issue_through_platform(&mut platform, &id, renew_first, renew_second)?;
    let operations = grant_operations(&platform);
    assert_eq!(
        operations.len(),
        3,
        "funding, recall, funding: {operations:?}"
    );
    let OperationKind::CapitalGrantRecalled {
        grant: recalled,
        cause,
        ..
    } = &operations[1].kind
    else {
        panic!("the second operation is not the old grant's recall: {operations:?}");
    };
    assert_eq!(
        *recalled, old_grant,
        "the recall names the grant it recalls"
    );
    assert_eq!(*cause, CapitalRecallCause::Superseded);
    assert_eq!(operations[1].recorded_at, renew_second);
    let OperationKind::CapitalGrantFunded {
        grant: new_grant, ..
    } = &operations[2].kind
    else {
        panic!("the third operation is not the new funding: {operations:?}");
    };
    assert_ne!(new_grant.grant_id, old_grant.grant_id);
    assert_eq!(new_grant.granted_at, renew_second);
    assert_eq!(
        operations.iter().map(|o| o.sequence).collect::<Vec<_>>(),
        vec![old.sequence, old.sequence + 1, old.sequence + 2]
    );
    assert_eq!(
        book_funded(&platform, CELL, &id),
        new_grant.deployable(),
        "the book does not read as the live grant alone"
    );

    // The old window ends: nothing is left of it to recall. The new one
    // ends an hour later and is recalled then.
    platform.run_cycle(old_grant.expires_at);
    assert_eq!(
        recalls_queued(&platform).len(),
        1,
        "the old grant was recalled twice"
    );
    assert_eq!(book_funded(&platform, CELL, &id), new_grant.deployable());
    platform.run_cycle(new_grant.expires_at);
    let recalls = recalls_queued(&platform);
    assert_eq!(recalls.len(), 2, "{recalls:?}");
    let OperationKind::CapitalGrantRecalled { grant, cause, .. } = &recalls[1].kind else {
        panic!("not a recall: {:?}", recalls[1]);
    };
    assert_eq!(grant, new_grant);
    assert_eq!(*cause, CapitalRecallCause::Expired);
    assert_eq!(book_funded(&platform, CELL, &id), Decimal::ZERO);
    Ok(())
}

/// ADR 0123, Amendment 1: a restart over a log that holds a grant's funding
/// and its recall re-queues both as written — the recall byte for byte, so
/// the resend carries the digest the first send did — and recalls the grant
/// no second time on the cycles after, because the replay rebuilt the
/// outstanding set without it. A grant that lapsed while the process was
/// down is the other half: its funding is outstanding after the replay and
/// the first cycle recalls it, at that cycle's instant.
///
/// Mutation: in `Platform::requeue_capital_grant_operations`, rebuild a
/// replayed recall with `recorded_at` one second later instead of pushing
/// the record as written — the byte comparison fails. Mutation: in the same
/// function, do not remove a recalled grant from `capital_grant_fundings` —
/// the restarted platform recalls it again and the once-only assertion
/// fails.
#[test]
fn a_restart_replays_a_grants_recall_as_written_and_recalls_it_no_second_time() -> Result<()> {
    use qip_contracts::ledger_operation::{CapitalRecallCause, OperationKind};
    let directory = std::env::temp_dir().join(format!(
        "qip-kernel-grant-recall-{}-{}",
        std::process::id(),
        start().as_nanos()
    ));
    let _ = std::fs::remove_dir_all(&directory);
    let path = directory.join("events.jsonl");
    let id = strategy();
    let other = StrategyId::new("central-reversal");
    let first_at = start();
    let second_at = start().saturating_add(Duration::from_mins(2));

    let (recall, expires_at, other_grant) = {
        let config = PlatformConfig::default().with_event_log_file(&path);
        let (context, _clock) = Context::deterministic(start(), config.seed);
        let mut platform =
            Platform::new(config, context, Telemetry::silent(), universe(), limits())?;
        register(platform.central_mut(), &id, CELL)?;
        walk_to(platform.central_mut(), &id, GateStage::Pilot)?;
        register(platform.central_mut(), &other, CELL)?;
        walk_to(platform.central_mut(), &other, GateStage::Pilot)?;
        issue_through_platform(&mut platform, &id, first_at, second_at)?;
        // The second grant is issued later and so lapses later: it is the
        // one still live when the first process stops.
        let later_first = second_at.saturating_add(Duration::from_hours(2));
        let later_second = later_first.saturating_add(Duration::from_mins(2));
        issue_through_platform(&mut platform, &other, later_first, later_second)?;
        let fundings = grant_operations(&platform);
        assert_eq!(fundings.len(), 2, "premise: two fundings: {fundings:?}");
        let OperationKind::CapitalGrantFunded { grant, .. } = &fundings[0].kind else {
            panic!("{fundings:?}");
        };
        let OperationKind::CapitalGrantFunded {
            grant: other_grant, ..
        } = &fundings[1].kind
        else {
            panic!("{fundings:?}");
        };
        let expires_at = grant.expires_at;
        platform.run_cycle(expires_at);
        let recalls = recalls_queued(&platform);
        assert_eq!(recalls.len(), 1, "premise: the first grant was recalled");
        assert!(
            other_grant.is_live(expires_at),
            "premise: the second grant outlives the first process"
        );
        (recalls[0].clone(), expires_at, other_grant.clone())
    };

    // The restart, after the second grant has lapsed too.
    let resumed_at = other_grant
        .expires_at
        .saturating_add(Duration::from_mins(7));
    let config = PlatformConfig::default().with_event_log_file(&path);
    let (context, _clock) = Context::deterministic(resumed_at, config.seed);
    let mut restarted = Platform::new(config, context, Telemetry::silent(), universe(), limits())?;
    let replayed = grant_operations(&restarted);
    assert_eq!(
        replayed.len(),
        3,
        "funding, funding, recall, as written: {replayed:?}"
    );
    assert_eq!(
        replayed[2], recall,
        "the restart rebuilt the recall instead of replaying it"
    );
    assert_eq!(replayed[2].digest()?, recall.digest()?);
    assert_eq!(replayed[2].recorded_at, expires_at);

    // The cycles after: the recalled grant stays recalled, and the one
    // that lapsed while the process was down is recalled now, at this
    // cycle's instant rather than at an expiry nobody observed.
    restarted.run_cycle(resumed_at);
    let recalls = recalls_queued(&restarted);
    assert_eq!(
        recalls.len(),
        2,
        "the first cycle after the restart should recall the lapsed grant and nothing else: \
         {recalls:?}"
    );
    assert_eq!(recalls[0], recall, "the replayed recall was recalled again");
    let OperationKind::CapitalGrantRecalled { grant, cause, .. } = &recalls[1].kind else {
        panic!("{:?}", recalls[1]);
    };
    assert_eq!(*grant, other_grant);
    assert_eq!(*cause, CapitalRecallCause::Expired);
    assert_eq!(recalls[1].recorded_at, resumed_at);
    assert_eq!(
        recalls[1].sequence, 4,
        "fundings 1 and 2, recall 3, recall 4"
    );
    restarted.run_cycle(resumed_at.saturating_add(Duration::from_hours(1)));
    assert_eq!(
        recalls_queued(&restarted).len(),
        2,
        "a restart recalled a grant twice: {:?}",
        recalls_queued(&restarted)
    );
    assert_eq!(book_funded(&restarted, CELL, &id), Decimal::ZERO);
    assert_eq!(book_funded(&restarted, CELL, &other), Decimal::ZERO);
    Ok(())
}

#[test]
fn one_operator_signing_a_capital_grant_twice_is_refused_and_nothing_is_issued() -> Result<()> {
    let id = strategy();
    let mut platform = platform_at_pilot(&id)?;
    platform.issue_capital(
        &id,
        &operator("alice.chen", start()),
        start(),
        "the pilot gate passed and the allocator sized it inside the budget",
        start(),
    )?;
    let again = start().saturating_add(Duration::from_mins(1));
    let error = platform
        .issue_capital(
            &id,
            &operator("alice.chen", again),
            again,
            "signing again from a second session to complete my own approval",
            again,
        )
        .expect_err("one person completed a dual approval");
    assert!(
        error
            .message()
            .contains("a second session is not a second person"),
        "{}",
        error.message()
    );
    assert!(platform.central().envelope(CELL, &id).is_none());
    assert_eq!(
        grant_records(&platform)?.len(),
        1,
        "a refused countersignature reached the log as a decision"
    );
    // The first signature still stands for a genuine second person.
    assert_eq!(platform.pending_capital_grant(&id), Some(start()));
    Ok(())
}

#[test]
fn a_first_signature_older_than_the_credential_window_is_discarded_rather_than_completed()
-> Result<()> {
    // The chain needs both signers present at issue, so a first signature
    // held past the credential window could only ever be refused by the
    // chain. Discarded here by name instead, and both must sign again.
    let id = strategy();
    let mut platform = platform_at_pilot(&id)?;
    platform.issue_capital(
        &id,
        &operator("alice.chen", start()),
        start(),
        "the pilot gate passed and the allocator sized it inside the budget",
        start(),
    )?;
    let later = start().saturating_add(Duration::from_mins(16));
    let error = platform
        .issue_capital(
            &id,
            &operator("bram.oduya", later),
            later,
            "reviewed the allocation and the pilot evidence independently",
            later,
        )
        .expect_err("a stale first signature was completed");
    assert!(error.message().contains("discarded"), "{}", error.message());
    assert!(platform.central().envelope(CELL, &id).is_none());
    assert!(
        platform.pending_capital_grant(&id).is_none(),
        "the stale signature was left standing"
    );
    Ok(())
}
/// Blueprint §36.3's cloud-region row, on the path a deployment has.
///
/// `a_grant_into_a_dark_region_is_refused_naming_the_reading_and_admitted_
/// once_the_region_speaks` above drives `CentralPlane::issue` directly, which
/// no binary can do. This one drives `Platform::issue_capital` — the typed
/// intent `POST /strategies/:strategy/capital-grants` raises — so the
/// refusal is shown to survive the whole operator route rather than only the
/// plane's own function. The failure it prevents is specific and has a shape
/// this repository has shipped before: a control proven at the layer below
/// and swallowed at the layer that is actually called. `issue_capital`
/// journals the pair's decision *before* asking the plane, so an implementation
/// that logged "countersigned" and then dropped the plane's `Err` would read
/// in the log exactly like a grant that issued.
#[test]
fn a_capital_grant_into_a_region_the_centre_has_derived_dark_is_refused_through_the_operators_intent()
-> Result<()> {
    let id = strategy();
    let mut config = PlatformConfig::default();
    config.central.region_dark_after = Some(DARK_WINDOW);
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let mut platform = Platform::new(config, context, Telemetry::silent(), universe(), limits())?;
    register(platform.central_mut(), &id, CELL)?;
    walk_to(platform.central_mut(), &id, GateStage::Pilot)?;
    // The centre learns where the cell is the only way it ever does: from a
    // report the cell sent. Without this the region is unknown, `darkness_of`
    // answers `None`, and the test below would pass on a grant nothing
    // refused.
    platform.ingest_cell_report(heard(CELL, LON_REGION, start()), start())?;
    assert!(
        platform.central().dark_regions(start()).is_empty(),
        "premise: the region is lit at the instant it reported"
    );

    let dark_at = past_window();
    let first = platform.issue_capital(
        &id,
        &operator("alice.chen", dark_at),
        dark_at,
        "the pilot gate passed and the allocator sized it inside the budget",
        dark_at,
    )?;
    assert_eq!(
        first.outcome, "awaiting_countersignature",
        "the first signature did not stand: {first:?}"
    );
    let error = platform
        .issue_capital(
            &id,
            &operator("bram.oduya", dark_at),
            dark_at,
            "reviewed the allocation and the pilot evidence independently",
            dark_at,
        )
        .expect_err("capital was granted into a region the centre reads dark");
    // Matched on the region and the cell by name rather than on the sentence,
    // because what an operator needs from this refusal is which region went
    // quiet and which cell was about to be funded.
    for expected in [LON_REGION, CELL, "is dark", "window"] {
        assert!(
            error.message().contains(expected),
            "the refusal does not carry `{expected}`: {}",
            error.message()
        );
    }
    assert!(
        platform.central().envelope(CELL, &id).is_none(),
        "a refused grant left an envelope behind"
    );
    let records = grant_records(&platform)?;
    let outcomes: Vec<&str> = records.iter().map(|entry| entry.outcome.as_str()).collect();
    assert_eq!(
        outcomes,
        vec!["awaiting_countersignature", "countersigned", "refused"],
        "the pair's decision and the plane's refusal are two records, in that order"
    );
    assert!(
        records[2]
            .detail
            .as_deref()
            .is_some_and(|detail| detail.contains(LON_REGION)),
        "the refused record does not name the region: {:?}",
        records[2].detail
    );

    // The other half, without which this test would pass on a route that
    // refuses everything: the same pair issues once the region speaks again.
    platform.ingest_cell_report(heard(CELL, LON_REGION, dark_at), dark_at)?;
    platform.issue_capital(
        &id,
        &operator("alice.chen", dark_at),
        dark_at,
        "the pilot gate passed and the allocator sized it inside the budget",
        dark_at,
    )?;
    let issued = platform.issue_capital(
        &id,
        &operator("bram.oduya", dark_at),
        dark_at,
        "reviewed the allocation and the pilot evidence independently",
        dark_at,
    )?;
    assert_eq!(issued.outcome, "issued", "{issued:?}");
    assert!(
        platform.central().envelope(CELL, &id).is_some(),
        "the region reported and the pair still could not fund the cell"
    );
    Ok(())
}

/// Blueprint §23.1 LEVEL 1 on a corpus the *operator route* granted.
///
/// The test above this file's `the_learn_stage_measures_no_family_structure_
/// on_a_corpus_the_centre_never_granted` pins the measurement empty when the
/// plane's `issue` is never reached, and the granting test beside it reaches
/// `issue` directly, as no binary could. This one grants every session
/// through `Platform::issue_capital` — the intent the route raises — so the
/// LEARN stage's clustering is shown to be fed by the path a deployment has,
/// and not only by a test calling the plane.
#[test]
fn the_learn_stage_measures_family_structure_on_a_corpus_granted_through_the_operator_intent()
-> Result<()> {
    use qip_kernel::central::CLUSTERING_WINDOW;

    let mut config = PlatformConfig::default();
    config.central.per_cell = Decimal::from_int(9_000_000);
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let mut platform = Platform::new(config, context, Telemetry::silent(), universe(), limits())?;
    let ids = [
        StrategyId::new("granted-alpha"),
        StrategyId::new("granted-beta"),
        StrategyId::new("granted-gamma"),
    ];
    for id in &ids {
        register(platform.central_mut(), id, CELL)?;
        walk_to(platform.central_mut(), id, GateStage::Pilot)?;
    }
    // Two people, each present at the instant of issue, on every grant —
    // at the session's own instant, because the envelope is live from the
    // instant the countersignature issues it and a report at the session's
    // instant reads a grant issued a minute later as not yet held.
    let grant_through_intent = |platform: &mut Platform, id: &StrategyId, at: Timestamp| {
        platform.issue_capital(
            id,
            &operator("alice.chen", at),
            at,
            "the pilot gate passed and the allocator sized it inside the budget",
            at,
        )?;
        platform.issue_capital(
            id,
            &operator("bram.oduya", at),
            at,
            "reviewed the allocation and the pilot evidence independently",
            at,
        )
    };

    let mut grants = Vec::new();
    for id in &ids {
        let issued = grant_through_intent(&mut platform, id, start())?;
        assert_eq!(
            issued.outcome, "issued",
            "the intent did not issue {id}: {issued:?}"
        );
        grants.push(
            issued
                .gross_limit
                .ok_or_else(|| qip_core::Error::not_found("the issued grant's gross limit"))?,
        );
    }
    let quantity = grants[0]
        .checked_div(dec!("1000"))
        .ok_or_else(|| qip_core::Error::numeric("a thousand divides any grant"))?;

    for session in 0..(CLUSTERING_WINDOW as i64) {
        let at = start().saturating_add(Duration::from_days(session));
        let mut orders = Vec::new();
        let mut fills = Vec::new();
        for (index, id) in ids.iter().enumerate() {
            // Re-granted each session through the same intent: an envelope
            // lives eight hours, and a day under a lapsed one is not a day
            // under a grant.
            grant_through_intent(&mut platform, id, at)?;
            let shape = if index < 2 {
                ((session % 11) as f64 - 5.0) * 0.002
            } else {
                ((session % 7) as f64 - 3.0) * 0.002
            };
            let wobble = ((session % 3) as f64 - 1.0) * 0.0003 * ((index + 1) as f64);
            let pnl = Decimal::from_f64((shape + wobble) * grants[index].to_f64())
                .ok_or_else(|| qip_core::Error::numeric("a finite return"))?;
            let (session_orders, session_fills) =
                session_fills(id, &format!("g{session}-{index}"), quantity, pnl, at)?;
            orders.extend(session_orders);
            fills.extend(session_fills);
        }
        let ingestion = platform.ingest_cell_report(
            CellReport::new(CELL, at)
                .with_orders(orders)
                .with_fills(fills),
            at,
        )?;
        assert!(
            ingestion.settlement.refused.is_empty(),
            "premise: session {session} settled: {:?}",
            ingestion.settlement.refused
        );
    }

    let measuring_at = start().saturating_add(Duration::from_days(CLUSTERING_WINDOW as i64));
    assert_eq!(
        platform
            .central()
            .realised_calendar(measuring_at)
            .day_count(),
        CLUSTERING_WINDOW,
        "the calendar does not retain every session the intent granted"
    );
    let measured = platform
        .central()
        .family_structure(measuring_at)?
        .ok_or_else(|| {
            qip_core::Error::not_found("a clustering over a corpus the operator route granted")
        })?;
    assert_eq!(measured.strategies, 3);
    assert_eq!(measured.sessions, CLUSTERING_WINDOW);
    assert!(
        measured.mean_intra_family_correlation > measured.mean_inter_family_correlation,
        "the two strategies on one factor are filed together: intra {} inter {}",
        measured.mean_intra_family_correlation,
        measured.mean_inter_family_correlation
    );

    let report = platform.run_cycle(measuring_at);
    let learn = report
        .stage(Stage::Learn)
        .ok_or_else(|| qip_core::Error::not_found("the LEARN stage ran"))?;
    assert!(
        learn
            .detail
            .contains("3 strategy(ies) clustered into 2 family(ies)"),
        "the stage says what it measured: {}",
        learn.detail
    );
    Ok(())
}
/// Issue `id`'s grant through the platform's two-signature intent and return
/// the envelope's gross limit and the issued record.
fn issue_through_the_platform(
    platform: &mut Platform,
    id: &StrategyId,
) -> Result<(Decimal, qip_kernel::CapitalGrantEntry)> {
    let first_at = start();
    let second_at = start().saturating_add(Duration::from_mins(2));
    platform.issue_capital(
        id,
        &operator("alice.chen", first_at),
        first_at,
        "the pilot gate passed and the allocator sized it inside the budget",
        first_at,
    )?;
    let entry = platform.issue_capital(
        id,
        &operator("bram.oduya", second_at),
        second_at,
        "reviewed the allocation and the pilot evidence independently",
        second_at,
    )?;
    let envelope = platform
        .central()
        .envelope(CELL, id)
        .ok_or_else(|| qip_core::Error::not_found("the envelope the pair issued"))?;
    Ok((envelope.gross_limit(), entry))
}

/// Decision 33.439 (R12-RISK-4112): every listed instrument the cell may trade
/// counts, priced or not. After a real cycle, a cell whose venue lists AAA and
/// BBB is granted when both have been priced, and withheld when only AAA has:
/// BBB has no proposition, which is unmeasured, and unmeasured is never calm.
///
/// Mutation, restored: filter the cell's instruments to those with a price
/// history in `Platform`'s federation stage (the reading 33.439 replaced); the
/// unpriced-BBB case is then granted and the withholding assertion fails.
#[test]
fn a_listed_instrument_nobody_has_priced_withholds_the_cells_grant_after_a_cycle() -> Result<()> {
    let id = strategy();
    let grant_after = |both_priced: bool| -> Result<Result<Decimal>> {
        let mut platform = platform_at_pilot(&id)?;
        platform.observe(tape_before_the_fills(100.0));
        if both_priced {
            platform.observe(quiet_tape_of("obj-BBB"));
        }
        platform.run_cycle(start());
        Ok(issue_through_the_platform(&mut platform, &id).map(|(gross, _)| gross))
    };
    let priced = grant_after(true)?;
    assert!(
        priced.as_ref().is_ok_and(|gross| gross.is_positive()),
        "premise: with both listed instruments priced the grant is issued: {priced:?}"
    );
    let unpriced = grant_after(false)?;
    assert!(
        unpriced.is_err(),
        "a listed instrument nobody had priced was taken as calm and the grant issued: {unpriced:?}"
    );
    Ok(())
}

/// Decision 33.426 (R12-EXEC-1067): the centre's venue-to-region declaration
/// and the books it assigns. A book is owned by the cell of the region that
/// hosts its venue, a tie to the lowest cell id; a venue declared nowhere and a
/// region with no served cell are refused and named, never defaulted; a venue
/// under two regions, a region the membership does not grant and a malformed
/// entry stop the declaration.
///
/// Mutations, each restored: the tie broken to the highest cell id (the
/// ownership assertion fails); a venue declared nowhere given the first served
/// cell (the refusal assertion fails); the duplicate-venue check removed (the
/// two-regions assertion fails).
#[test]
fn a_book_is_owned_by_the_lowest_cell_of_the_region_hosting_its_venue_and_a_missing_one_is_refused()
-> Result<()> {
    use qip_contracts::policy::BookKey;
    let membership = RegionMembership::parse("eu=1000:cell-b,cell-a;us=1000:cell-c")?
        .with_venue_regions("XNYS=eu;XNAS=us")?;
    let venues: std::collections::BTreeMap<String, String> =
        [("obj-A", "XNYS"), ("obj-B", "XNAS"), ("obj-C", "XOFF")]
            .into_iter()
            .map(|(i, v)| (i.to_string(), v.to_string()))
            .collect();
    let issue = membership.assign_books(["cell-a", "cell-b", "cell-c"], &venues)?;
    let book = |venue: &str, object: &str| {
        BookKey::new(
            qip_contracts::venue::VenueId::new(venue),
            ObjectId::from_string(object),
        )
    };
    assert_eq!(
        issue.assignment.owner_of(&book("XNYS", "obj-A")),
        Some("cell-a"),
        "the tie in region eu did not go to the lowest cell id"
    );
    assert_eq!(
        issue.assignment.owner_of(&book("XNAS", "obj-B")),
        Some("cell-c")
    );
    assert_eq!(
        issue.assignment.owner_of(&book("XOFF", "obj-C")),
        None,
        "a venue declared under no region was given a cell"
    );
    assert!(
        issue
            .lines
            .iter()
            .any(|line| line.contains("XOFF") && line.contains("assigned to no cell")),
        "the refusal is not named: {:?}",
        issue.lines
    );
    // A region with no served cell refuses its books.
    let unserved = membership.assign_books(["cell-c"], &venues)?;
    assert_eq!(unserved.assignment.owner_of(&book("XNYS", "obj-A")), None);
    assert!(
        unserved
            .lines
            .iter()
            .any(|line| line.contains("region eu has no served cell")),
        "{:?}",
        unserved.lines
    );
    // The declaration stops on what 33.426 says stops it.
    let base = RegionMembership::parse("eu=1000:cell-a;us=1000:cell-c")?;
    for (declaration, expected) in [
        ("XNYS=eu;XNYS=us", "declared under both"),
        ("XNYS=asia", "does not grant"),
        ("XNYS", "is not `venue=region`"),
    ] {
        let refusal = base.clone().with_venue_regions(declaration).unwrap_err();
        assert!(
            refusal.message().contains(expected),
            "{declaration}: {}",
            refusal.message()
        );
    }
    Ok(())
}

/// The platform's side: `Platform::issue_book_assignment` assigns the
/// universe's own instruments at their own venue, so the centre's slot names
/// books the cells can place on and no others.
#[test]
fn the_platform_assigns_its_universe_instruments_at_their_venue_to_the_hosting_cell() -> Result<()>
{
    let platform = platform()?;
    let membership = RegionMembership::parse(&format!("europe-west2=1000:{CELL}"))?
        .with_venue_regions(&format!("{VENUE}=europe-west2"))?;
    let issue = platform.issue_book_assignment([CELL], &membership)?;
    let owned = issue.assignment.ownership_of(CELL);
    assert_eq!(
        owned.books.len(),
        2,
        "the universe's two instruments at {VENUE}: {:?}",
        owned.books
    );
    assert!(owned.books.iter().all(|book| book.venue.as_str() == VENUE));
    Ok(())
}

/// Decision 33.424 (R12-RISK-4112): a grant's forecast disagreement is the
/// widest spread over propositions about the instruments *its cell* may trade.
/// One platform each, one cell trading AAA; the baseline has every proposition
/// agreeing.
///
/// - disagreement on AAA, which the cell trades, narrows the grant by exactly
///   the complement of the spread;
/// - total disagreement only on BBB, which another cell trades, leaves it
///   equal to the baseline;
/// - AAA with no proposition at all is unmeasured, and unmeasured is never
///   calm (33.385): the grant is withheld, not issued at the baseline.
///
/// Mutations, each restored: the scoping put back to every proposition (the
/// BBB case narrows); a missing proposition read as calm (the unmeasured
/// case issues).
#[test]
fn a_grant_is_narrowed_by_the_disagreement_on_its_own_cells_instruments_and_only_those()
-> Result<()> {
    let id = strategy();
    let spreads = |aaa: Option<Decimal>, bbb: Decimal| {
        let mut map = std::collections::BTreeMap::new();
        if let Some(aaa) = aaa {
            map.insert("AAA".to_string(), aaa);
        }
        map.insert("BBB".to_string(), bbb);
        map
    };
    let grant = |spreads: std::collections::BTreeMap<String, Decimal>| -> Result<Decimal> {
        let mut platform = platform_at_pilot(&id)?;
        platform
            .central_mut()
            .set_cell_instruments(std::collections::BTreeMap::from([(
                CELL.to_string(),
                std::collections::BTreeSet::from([INSTRUMENT.to_string()]),
            )]));
        platform
            .central_mut()
            .set_instrument_spreads(Some(spreads))?;
        issue_through_the_platform(&mut platform, &id).map(|(gross, _)| gross)
    };
    let baseline = grant(spreads(Some(Decimal::ZERO), Decimal::ZERO))?;
    assert!(baseline.is_positive(), "premise: an agreed book is granted");

    let half = dec!("0.5");
    assert_eq!(
        grant(spreads(Some(half), Decimal::ZERO))?,
        baseline * (Decimal::ONE - half),
        "a disagreement on the cell's own instrument did not narrow the grant by its complement"
    );
    assert_eq!(
        grant(spreads(Some(Decimal::ZERO), Decimal::ONE))?,
        baseline,
        "a disagreement only on another cell's instrument narrowed this cell's grant"
    );
    let withheld = grant(spreads(None, Decimal::ZERO));
    assert!(
        withheld.is_err(),
        "an instrument the cell trades with no proposition was taken as calm: {withheld:?}"
    );
    Ok(())
}

/// R12-RISK-4111 and 4114 through the platform: the confidence governor
/// narrows the next capital grant a cell is signed, not only the desk's
/// construction budget, and the issued record names the measurement that did
/// it. Driven through the same `ConfidenceSignals` LEARN and the feature
/// statistics write. Mutations that make it fail: call `issue` instead of
/// `issue_narrowed` in `Platform::issue_capital` (the grants stay equal);
/// drop the calibration block or the OOD loop in
/// `ConfidenceSignals::decide_for_grant` (the factor is wrong).
#[test]
fn decayed_calibration_and_a_distribution_shift_narrow_the_next_capital_grant() -> Result<()> {
    use qip_cost_router::context::MarketRegime;
    use qip_kernel::confidence::{CALIBRATION_FLOOR, OOD_FLOOR};
    let id = strategy();

    // A measured, calm distribution on every platform here (decision 33.385):
    // a grant from a platform that holds no reading narrows at the floor and
    // says the shift is unmeasured, which would be the contraction this test
    // is isolating from the others.
    let measured_calm = qip_kernel::confidence::DistributionReading::measured_calm();
    let mut calm = platform_at_pilot(&id)?;
    calm.confidence_signals_mut()
        .observe_distribution(&measured_calm);
    let (full, calm_entry) = issue_through_the_platform(&mut calm, &id)?;
    assert_eq!(calm_entry.outcome, "issued");
    // A platform that has measured nothing about itself still reads its
    // causal graph, beliefs and self-model as never produced, and a grant
    // narrows on that (R12-RISK-4113). The premise here is narrower than it
    // was: none of the governor's own four triggers has fired.
    let calm_detail = calm_entry.detail.clone().unwrap_or_default();
    assert!(
        calm_detail.contains("stale or unavailable")
            && !calm_detail.contains("calibration")
            && !calm_detail.contains("recent returns"),
        "premise: only the evidence-freshness contraction bites an unmeasured platform: \
         {calm_entry:?}"
    );

    let mut decayed = platform_at_pilot(&id)?;
    decayed
        .confidence_signals_mut()
        .observe_distribution(&measured_calm);
    decayed
        .confidence_signals_mut()
        .observe_calibration(0.45, 60, [MarketRegime::Trending]);
    let (narrowed, entry) = issue_through_the_platform(&mut decayed, &id)?;
    assert_eq!(narrowed, full * CALIBRATION_FLOOR);
    let detail = entry.detail.unwrap_or_default();
    assert!(detail.contains("calibration"), "{detail}");

    let mut shifted = platform_at_pilot(&id)?;
    shifted.confidence_signals_mut().observe_distribution(
        &qip_kernel::feature_statistics::FeatureStatisticsReview {
            instruments: Vec::new(),
            unmeasured: Vec::new(),
            shifted: Vec::new(),
            quantised: vec!["obj-ANY".to_string()],
            bytes: 0,
            cycle: 1,
            at: start(),
        }
        .distribution_reading(),
    );
    let (shrunk, _) = issue_through_the_platform(&mut shifted, &id)?;
    assert_eq!(shrunk, full * OOD_FLOOR);
    assert!(
        shrunk < full && narrowed < full,
        "a contraction widened a grant"
    );
    Ok(())
}

// --- R12-RISK-4094: crowding across cells and a shared cause, in one cycle ---

/// Names the book holds, each driven by one common return, and the larger set
/// of names it does not hold, which move on their own noise. Five held against
/// twenty-five unheld makes the market factor a sixth of the held names'
/// return, so each held name loads on it at about six; the simulated venue
/// fills part of each clip, and the sum comes to about 1.6 of equity in factor
/// exposure against a shipped cap of 1.20 — while the country cap of 0.60 and
/// the leverage cap are comfortably met.
const LEANING: usize = 5;
const BALLAST: usize = 25;
const SHARED_CAUSE_BARS: usize = 120;

/// The unheld name whose lagged return the held names also follow. Sorts ahead
/// of every other name so the temporal-precedence pass, which stops after a
/// bounded number of pairs, reaches it as a cause before it stops.
const DRIVER: &str = "AAA-DRV";

fn leaning_symbol(index: usize) -> String {
    format!("LEAN{index:02}")
}

fn ballast_symbol(index: usize) -> String {
    format!("BALL{index:02}")
}

/// A platform under the shipped limit set, over a catalogue spreading the
/// held names across sectors so the sector cap does not veto the fixture's
/// orders before the shared-cause cap is ever read.
fn shared_cause_platform() -> Result<Platform> {
    let sectors = [
        Sector::Energy,
        Sector::Materials,
        Sector::Industrials,
        Sector::ConsumerDiscretionary,
        Sector::HealthCare,
    ];
    let mut universe = Universe::new();
    let names = (0..LEANING)
        .map(|i| (leaning_symbol(i), sectors[i % sectors.len()]))
        .chain((0..BALLAST).map(|i| (ballast_symbol(i), Sector::RealEstate)))
        .chain(std::iter::once((DRIVER.to_string(), Sector::Utilities)));
    for (symbol, sector) in names {
        let object = FinancialObject::builder(
            ObjectId::from_string(format!("obj-{symbol}")),
            symbol.as_str(),
            InstrumentType::CommonStock,
            fixture_liquidity(),
        )
        .venue(VENUE)
        .sector(sector)
        .price(dec!("100"))
        .provenance(DataProvenance::synthetic("test", start()))
        .build(start())?;
        universe.insert(object)?;
    }
    let config = PlatformConfig::default().with_initial_equity(Decimal::from_int(10_000_000));
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let mut platform = Platform::new(
        config,
        context,
        Telemetry::silent(),
        universe,
        LimitSet::conservative_default(),
    )?;
    // R12-RISK-4096: an order on an instrument nothing has priced is refused,
    // so each listed instrument has observed its catalogue price as a close.
    platform.observe_listed_closes(start());
    Ok(platform)
}

/// A bounded deterministic sequence in `[-scale, scale]`.
fn shared_cause_noise(seed: u64, count: usize, scale: f64) -> Vec<f64> {
    let mut state = seed;
    (0..count)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let unit = (state % 1_000_000) as f64 / 1_000_000.0;
            (unit - 0.5) * 2.0 * scale
        })
        .collect()
}

fn closes_from_returns(symbol: &str, returns: &[f64]) -> Vec<SensedRecord> {
    let mut price = 100.0_f64;
    let count = returns.len();
    returns
        .iter()
        .enumerate()
        .map(|(i, step)| {
            let open = price;
            price *= step.exp();
            let at = start().saturating_sub(Duration::from_days((count - i) as i64));
            SensedRecord::Bar(Box::new(Bar {
                object_id: ObjectId::from_string(format!("obj-{symbol}")),
                venue: VENUE.to_string(),
                interval: Interval::Day,
                open_time: at,
                open: Decimal::from_f64(open).unwrap_or_default(),
                high: Decimal::from_f64(open.max(price) * 1.002).unwrap_or_default(),
                low: Decimal::from_f64(open.min(price) * 0.998).unwrap_or_default(),
                close: Decimal::from_f64(price).unwrap_or_default(),
                volume: dec!("1000000"),
                trade_count: 5_000,
                vwap: Decimal::from_f64((open + price) / 2.0),
                quality: DataQuality::default(),
            }))
        })
        .collect()
}

/// R12-RISK-4094, the AI-model half (decision 13): the Risk Brain's fitted
/// principal component of the held book is on the cycle's discovery, emerges
/// on the first cycle, is sealed on the journal entry with its window and
/// loadings so it replays, and reaches nothing the gate reads.
///
/// Premise first: five held names that share a common return and a lagged
/// driver, so a common mode exists. Then: the first component loads on all
/// five held names (and on no unheld ballast), its window is the tape's
/// return count, it carries most of their variance, it is reported as
/// emerging on the first cycle, the journal entry carries it, and the risk
/// state the gate reads holds no level derived from it.
///
/// Mutations: drop the `principal` fit in `discover_risk` (the first
/// `expect` fails); drop the principal branch in `with_emerging_since` (the
/// emerging assertion fails); fit over every name on the tape instead of
/// the held set (an unheld name appears in the loadings).
#[test]
fn the_risk_brains_fitted_component_is_reported_journaled_and_reaches_nothing_the_gate_reads()
-> Result<()> {
    let mut platform = shared_cause_platform()?;
    warm_up(&mut platform);
    for index in 0..LEANING {
        for clip in 0..4 {
            let order = platform.order_from(
                ObjectId::from_string(format!("obj-{}", leaning_symbol(index))),
                qip_execution_engine::order::Side::Buy,
                dec!("2250"),
                dec!("100"),
                &format!("prop-pca-{index}-{clip}"),
                vec!["hyp-pca".to_string()],
                start(),
            );
            platform.submit_order(order, start())?;
        }
    }
    let common = shared_cause_noise(7, SHARED_CAUSE_BARS, 0.01);
    let driver = shared_cause_noise(3, SHARED_CAUSE_BARS, 0.01);
    platform.observe(closes_from_returns(DRIVER, &driver));
    for index in 0..LEANING {
        let idio = shared_cause_noise(100 + index as u64, SHARED_CAUSE_BARS, 0.002);
        let returns: Vec<f64> = (0..SHARED_CAUSE_BARS)
            .map(|t| {
                let lagged = if t == 0 { 0.0 } else { driver[t - 1] };
                5.0 * common[t] + 4.0 * lagged + idio[t]
            })
            .collect();
        platform.observe(closes_from_returns(&leaning_symbol(index), &returns));
    }
    for index in 0..BALLAST {
        let own = shared_cause_noise(200 + index as u64, SHARED_CAUSE_BARS, 0.005);
        platform.observe(closes_from_returns(&ballast_symbol(index), &own));
    }
    let held: Vec<String> = platform
        .risk_state_from(platform.risk_figures())
        .position_notionals
        .keys()
        .cloned()
        .collect();
    assert!(
        held.len() >= 2,
        "premise: the book holds at least two names to decompose: {held:?}"
    );

    let report = platform.run_cycle(start());
    let discovery = &report.risk_discovery;
    let principal = discovery
        .principal
        .as_ref()
        .expect("the cycle's discovery carries the fitted component");
    assert_eq!(
        principal.model_id,
        qip_kernel::risk_pca::PRINCIPAL_RISK_MODEL_ID
    );
    assert!(principal.window >= qip_risk::market_factor::MINIMUM_OVERLAP);
    for name in principal.loadings.keys() {
        assert!(held.contains(name), "{name} is not held: {held:?}");
    }
    assert!(principal.loadings.len() >= 2, "{:?}", principal.loadings);
    assert!(
        principal.variance_share > 0.5 && principal.variance_share <= 1.0,
        "a book of five names on one common mode: share {}",
        principal.variance_share
    );
    assert!(
        discovery
            .emerging
            .iter()
            .any(|e| e.axis == "principal_component"
                && e.bucket == qip_kernel::risk_pca::PRINCIPAL_RISK_MODEL_ID
                && e.previous.is_none()),
        "{:?}",
        discovery.emerging
    );
    let entry = platform
        .replay_journal(
            &qip_events::EventFilter::new().topic(qip_events::Topic::LearningCompleted),
        )?
        .last()
        .ok_or_else(|| qip_core::Error::not_found("the cycle journalled an entry"))?
        .decode::<qip_kernel::platform::CycleJournalEntry>()?
        .body;
    assert_eq!(
        entry
            .risk_discovery
            .as_ref()
            .and_then(|d| d.principal.as_ref()),
        Some(principal)
    );
    // Advice only: the state the gate reads carries the shared-cause levels
    // and nothing keyed on the component.
    let state = platform.risk_state_from(platform.risk_figures());
    assert!(
        state
            .axis_exposures
            .contains_key(qip_risk::shared_cause::FACTOR_AXIS),
        "premise: the gate's state carries the factor level"
    );
    for axis in state.axis_exposures.keys() {
        assert_ne!(axis, "principal_component");
        for bucket in state.axis_exposures[axis].keys() {
            assert_ne!(bucket, qip_kernel::risk_pca::PRINCIPAL_RISK_MODEL_ID);
        }
    }
    Ok(())
}

#[test]
fn a_cycle_reports_both_the_crowded_name_three_cells_hold_and_the_shared_cause_the_book_leans_on()
-> Result<()> {
    // R12-RISK-4094: "Crowded positions across cells and shared causal
    // drivers are reported each cycle." `CycleReport` carries neither; the two
    // surfaces are `Platform::ingest_cell_report`'s `CellIngestion::crowded`
    // (the cross-cell view) and the risk state the cycle's pre-trade veto and
    // monitor both read, whose `axis_exposures` hold the shared-cause levels
    // `shared_cause::observe` writes. Each was tested alone; nothing held that
    // a single platform, in a single pass, reports both.
    let mut platform = shared_cause_platform()?;
    // The book trades below, so it first holds the two returns the shipped
    // tail limits need (R12-RISK-4095).
    warm_up(&mut platform);

    // The book leans on the market: five held names, just under a tenth of equity each,
    // placed through the full pre-trade path while no tape exists, so no
    // shared-cause figure can yet veto the order that builds the lean.
    // Four clips of 225,000 per name: the shipped set caps one order's
    // notional at 250,000, and the simulated venue fills only part of each.
    for index in 0..LEANING {
        for clip in 0..4 {
            let order = platform.order_from(
                ObjectId::from_string(format!("obj-{}", leaning_symbol(index))),
                qip_execution_engine::order::Side::Buy,
                dec!("2250"),
                dec!("100"),
                &format!("prop-lean-{index}-{clip}"),
                vec!["hyp-lean".to_string()],
                start(),
            );
            platform.submit_order(order, start())?;
        }
    }

    // Three cells hold one name.
    let cells = ["cell-lon-1", "cell-nyc-1", "cell-sin-1"];
    let id = strategy();
    let mut last = None;
    for cell in cells {
        let report = CellReport::new(cell, start()).with_positions(vec![position(
            cell,
            &id,
            INSTRUMENT,
            dec!("1000"),
        )]);
        last = Some(platform.ingest_cell_report(report, start())?);
    }
    let ingestion = last.ok_or_else(|| qip_core::Error::not_found("three reports ingested"))?;
    // Premise, asserted first: the crowding is really there. An empty list
    // would let the shared-cause half carry a test about both.
    assert!(
        !ingestion.crowded.is_empty(),
        "three cells holding {INSTRUMENT} produced no crowded name"
    );
    assert_eq!(ingestion.crowded[0].instrument, INSTRUMENT);
    assert_eq!(ingestion.crowded[0].cells.len(), 3);

    // The tape: held names carry five times a common return, so against the
    // market factor (the mean of all thirty-one) each loads at about six;
    // they also follow the driver's return of the bar before, which is what
    // the temporal-precedence pass reads as a causal driver. The others carry
    // only their own noise.
    let common = shared_cause_noise(7, SHARED_CAUSE_BARS, 0.01);
    let driver = shared_cause_noise(3, SHARED_CAUSE_BARS, 0.01);
    platform.observe(closes_from_returns(DRIVER, &driver));
    for index in 0..LEANING {
        let idio = shared_cause_noise(100 + index as u64, SHARED_CAUSE_BARS, 0.002);
        let returns: Vec<f64> = (0..SHARED_CAUSE_BARS)
            .map(|t| {
                let lagged = if t == 0 { 0.0 } else { driver[t - 1] };
                5.0 * common[t] + 4.0 * lagged + idio[t]
            })
            .collect();
        platform.observe(closes_from_returns(&leaning_symbol(index), &returns));
    }
    for index in 0..BALLAST {
        let own = shared_cause_noise(200 + index as u64, SHARED_CAUSE_BARS, 0.005);
        platform.observe(closes_from_returns(&ballast_symbol(index), &own));
    }

    // Premise: the graph holds no claim before the cycle, so a causal driver
    // reported below was found by this cycle and not carried in.
    assert_eq!(
        platform.world().causal().len(),
        0,
        "an edge before the cycle"
    );
    let before = platform.risk_state_from(platform.risk_figures());
    assert!(
        before
            .axis_exposures
            .get(qip_risk::shared_cause::CAUSAL_DRIVER_AXIS)
            .is_some_and(|buckets| buckets.is_empty()),
        "the causal-driver level should read measured and empty before the cycle"
    );

    let report = platform.run_cycle(start());

    // The cycle's own report carries both surfaces (the gap this row kept
    // open until 2026-11-12: they were real and reached no report).
    let discovery = &report.risk_discovery;
    assert!(
        discovery
            .crowded
            .iter()
            .any(|crowd| crowd.instrument == INSTRUMENT && crowd.cells.len() == 3),
        "the cycle report names no crowded {INSTRUMENT}: {:?}",
        discovery.crowded
    );
    assert!(
        discovery.factor.as_ref().is_some_and(|f| !f.is_empty()),
        "the cycle report carries no measured factor level: {:?}",
        discovery.factor
    );
    assert!(
        discovery
            .causal_drivers
            .as_ref()
            .is_some_and(|d| d.contains_key(&format!("obj-{DRIVER}"))),
        "the cycle report names no causal driver: {:?}",
        discovery.causal_drivers
    );
    // First cycle: everything found is new, so both the crowded name and the
    // driver are reported as emerging, with no previous figure.
    let emerged = |d: &qip_kernel::cycle::RiskDiscovery, axis: &str, bucket: &str| {
        d.emerging
            .iter()
            .any(|e| e.axis == axis && e.bucket == bucket && e.previous.is_none())
    };
    assert!(
        emerged(discovery, "crowded", INSTRUMENT),
        "{:?}",
        discovery.emerging
    );
    assert!(
        emerged(
            discovery,
            qip_risk::shared_cause::CAUSAL_DRIVER_AXIS,
            &format!("obj-{DRIVER}")
        ),
        "{:?}",
        discovery.emerging
    );
    // And it replays: the journal entry sealed for this cycle carries the
    // same discovery the report did.
    let entry = platform
        .replay_journal(
            &qip_events::EventFilter::new().topic(qip_events::Topic::LearningCompleted),
        )?
        .last()
        .ok_or_else(|| qip_core::Error::not_found("the cycle journalled an entry"))?
        .decode::<qip_kernel::platform::CycleJournalEntry>()?
        .body;
    assert_eq!(entry.risk_discovery.as_ref(), Some(discovery));

    // The same pass, the second surface: the state the cycle's veto reads
    // carries the factor level, populated, and the shipped set blocks on it.
    let state = platform.risk_state_from(platform.risk_figures());
    let factor = state
        .axis_exposures
        .get(qip_risk::shared_cause::FACTOR_AXIS)
        .ok_or_else(|| {
            qip_core::Error::not_found(
                "the factor level is absent from the risk state: no producer ran",
            )
        })?;
    assert!(
        !factor.is_empty(),
        "the factor level ran and charged no held name to the market"
    );
    let drivers = state
        .axis_exposures
        .get(qip_risk::shared_cause::CAUSAL_DRIVER_AXIS)
        .ok_or_else(|| {
            qip_core::Error::not_found(
                "the causal-driver level is absent from the risk state: no producer ran",
            )
        })?;
    assert!(
        drivers.contains_key(&format!("obj-{DRIVER}")),
        "the cycle charged no held name to the driver they follow: {drivers:?}"
    );
    let blocking = LimitSet::conservative_default().check(&state);
    assert!(
        blocking
            .blocking()
            .iter()
            .any(|breach| breach.limit_name == "factor-concentration"),
        "a book loading on the market at about six times did not block under the shipped factor cap: {factor:?}"
    );

    // A second cycle over an unchanged book: the crowding is still reported,
    // and is no longer emerging, because its gross did not grow.
    let again = platform.run_cycle(start().saturating_add(Duration::from_secs(60)));
    assert!(
        again
            .risk_discovery
            .crowded
            .iter()
            .any(|crowd| crowd.instrument == INSTRUMENT),
        "the second cycle stopped reporting the crowded name"
    );
    assert!(
        !again
            .risk_discovery
            .emerging
            .iter()
            .any(|e| e.axis == "crowded" && e.bucket == INSTRUMENT),
        "an unchanged crowded name was reported as emerging: {:?}",
        again.risk_discovery.emerging
    );
    Ok(())
}

/// ADR 0149 decision 15: the live set is bounded, the bound is a refusal, and
/// retiring makes room without letting the retired id back in.
///
/// The failure this prevents: a factory that registered without limit held
/// every candidate ever proposed, and a bound that evicted to make room would
/// have dropped the record of a strategy that may hold capital. Mutation:
/// deleting the live-count refusal in `StrategyFactory::register` admits the
/// 4,097th candidate and the refusal assertion fails.
#[test]
fn a_full_desk_refuses_a_new_candidate_until_one_retires_and_a_retired_id_stays_refused()
-> Result<()> {
    let mut plane = plane()?;
    let ids: Vec<StrategyId> = (0..MAX_LIVE_STRATEGIES)
        .map(|index| StrategyId::new(format!("live-{index:05}")))
        .collect();
    for id in &ids {
        register(&mut plane, id, "cell-a")?;
    }
    // Premise: the desk is exactly full and nothing has been retired.
    assert_eq!(plane.factory().candidates().count(), MAX_LIVE_STRATEGIES);

    let extra = StrategyId::new("one-too-many");
    let error = register(&mut plane, &extra, "cell-a").expect_err("a full desk refuses");
    assert!(error.message().contains("retire one"), "{error:?}");
    assert!(plane.factory().candidate(&extra).is_none());

    // Retiring makes room: the retired strategy stops counting.
    plane
        .factory_mut()
        .retire(&ids[0], "desk", "the edge is gone", start())?;
    register(&mut plane, &extra, "cell-a")?;

    // And nothing live was evicted to make it: every other candidate is held.
    assert!(
        ids[1..]
            .iter()
            .all(|id| plane.factory().candidate(id).is_some())
    );
    // The retired id is refused from the record, not re-admitted into the
    // room it left.
    let error = register(&mut plane, &ids[0], "cell-a").expect_err("a retired id is refused");
    assert!(
        error.message().contains("already registered") || error.message().contains("retire one"),
        "{error:?}"
    );
    assert_eq!(plane.factory().stage_of(&ids[0]), GateStage::Retired);
    Ok(())
}

#[test]
fn the_live_strategy_bound_is_sized_to_the_tournament_registry() {
    assert_eq!(
        MAX_LIVE_STRATEGIES,
        qip_learning_engine::tournament::MAX_FORECASTERS
    );
}

/// ADR 0149 decision 16: a revision is a new candidate with a recorded
/// ancestor, and the ancestor buys it nothing.
///
/// The failure this prevents: a lineage field that a gate or a copy path reads
/// would turn "succeeds" into "inherits", and a retired strategy's evidence
/// would walk back onto the ladder under a new name without being re-earned.
/// Mutation: copying the ancestor's evidence into the successor in `register`
/// makes the successor's holdout evidence present and the no-evidence
/// assertion fails.
#[test]
fn a_successor_candidate_records_its_ancestor_inherits_no_evidence_and_still_needs_every_gate_and_the_dual_approval()
-> Result<()> {
    let mut plane = plane()?;
    let ancestor = StrategyId::new("momentum-v1");
    register(&mut plane, &ancestor, "cell-a")?;
    walk_to(&mut plane, &ancestor, GateStage::Scaled)?;
    plane
        .factory_mut()
        .retire(&ancestor, "desk", "the edge is gone", scaled_at())?;
    // Premise: the ancestor held full evidence and is retired.
    assert!(
        plane
            .factory()
            .candidate(&ancestor)
            .is_some_and(|c| c.evidence().holdout.is_some())
    );
    assert_eq!(plane.factory().stage_of(&ancestor), GateStage::Retired);

    let successor = StrategyId::new("momentum-v2");
    let (compiled, program) = compile(successor.as_str())?;
    let candidate = StrategyCandidate::new(
        compiled,
        program,
        StrategyFamily::new("central-tests")?,
        "cell-a",
        venue(),
        start(),
    )?
    .with_succeeds(ancestor.clone());
    plane.factory_mut().register(candidate)?;

    let registered = plane
        .factory()
        .candidate(&successor)
        .ok_or_else(|| qip_core::Error::not_found("the successor was not registered"))?;
    assert_eq!(registered.succeeds(), Some(&ancestor));
    // Nothing was inherited: no evidence, and the walk starts at candidate.
    assert!(registered.evidence().holdout.is_none());
    assert_eq!(plane.factory().stage_of(&successor), GateStage::Candidate);
    assert_eq!(plane.factory().path(&successor), vec![GateStage::Candidate]);
    let error = plane
        .factory_mut()
        .promote(&successor, None, "it used to be good", start())
        .expect_err("a successor must earn the holdout gate itself");
    assert!(!error.message().is_empty());
    assert_eq!(plane.factory().stage_of(&successor), GateStage::Candidate);

    // With its own evidence it climbs, and the capital-holding rung still
    // wants two people.
    plane
        .factory_mut()
        .submit_evidence(&successor, full_evidence(&successor, "cell-a")?)?;
    for rung in [GateStage::Holdout, GateStage::Paper, GateStage::Shadow] {
        plane
            .factory_mut()
            .promote(&successor, None, "the gate passed", start())?;
        assert_eq!(plane.factory().stage_of(&successor), rung);
    }
    let error = plane
        .factory_mut()
        .promote(&successor, None, "no approver", start())
        .expect_err("a capital-holding rung needs its dual approval");
    assert!(!error.message().is_empty());
    assert_eq!(plane.factory().stage_of(&successor), GateStage::Shadow);

    // A lineage must name something real and something else.
    let (compiled, program) = compile("orphan")?;
    let orphan = StrategyCandidate::new(
        compiled,
        program,
        StrategyFamily::new("central-tests")?,
        "cell-a",
        venue(),
        start(),
    )?
    .with_succeeds(StrategyId::new("never-registered"));
    assert!(plane.factory_mut().register(orphan).is_err());
    Ok(())
}

// --- operating eligibility at promotion (ADR 0155 section 21 to 24) ----------

fn paper_seed() -> Vec<qip_compliance::eligibility::EligibilityRecord> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../../data/datasets/paper-eligibility.json"
    );
    let text = std::fs::read_to_string(path).expect("the committed paper seed is readable");
    serde_json::from_str(&text).expect("the committed paper seed parses")
}

fn armed_plane(
    records: Vec<qip_compliance::eligibility::EligibilityRecord>,
    venues: &[&str],
) -> Result<CentralPlane> {
    let register = qip_compliance::eligibility::EligibilityRegister::from_records(records)?;
    let config = CentralConfig {
        promotion_eligibility: Some(qip_kernel::central::PromotionEligibility {
            register,
            jurisdiction: "paper".to_string(),
            venues: venues.iter().map(|v| (*v).to_string()).collect(),
            products: vec!["equity".to_string()],
        }),
        ..CentralConfig::default()
    };

    CentralPlane::new(&[7u8; 32], config)
}

/// Inside the seed's window: the seed is granted 2026-10-19 and expires a
/// year on, and a promotion judged outside it is refused by design.
fn inside_seed() -> Timestamp {
    Timestamp::from_secs(1_793_000_000)
}

#[test]
fn a_promotion_naming_a_venue_with_no_eligibility_record_is_refused_while_the_committed_paper_seed_admits_the_simulated_venues_and_only_the_paper_jurisdiction()
-> Result<()> {
    // The failure this prevents: a committed seed that quietly named a real
    // jurisdiction would make the platform look permitted somewhere it is not
    // (ADR 0003), and a gate that read a missing record as eligible would
    // promote onto a venue nobody recorded.
    let seed = paper_seed();
    assert!(!seed.is_empty(), "premise: the seed holds records");
    for record in &seed {
        assert_eq!(
            record.jurisdictions,
            std::collections::BTreeSet::from(["paper".to_string()]),
            "{} names a jurisdiction other than paper",
            record.subject
        );
    }

    // Premise: the seeded simulated venue and family promote.
    let id = strategy();
    let mut seeded = armed_plane(seed.clone(), &["XNYS"])?;
    register_declaring(
        &mut seeded,
        &id,
        CELL,
        "evo-obj-AAA",
        qip_kernel::central::factory::AlphaFamily::MomentumAndTrend,
    )?;
    seeded
        .factory_mut()
        .promote(&id, None, "the seed admits it", inside_seed())?;
    assert_eq!(seeded.factory().stage_of(&id), GateStage::Holdout);

    // A venue nobody recorded refuses, naming it.
    let mut unrecorded = armed_plane(seed.clone(), &["XNYS", "XFAKE"])?;
    register_declaring(
        &mut unrecorded,
        &id,
        CELL,
        "evo-obj-AAA",
        qip_kernel::central::factory::AlphaFamily::MomentumAndTrend,
    )?;
    let refused = unrecorded
        .factory_mut()
        .promote(&id, None, "no record for the venue", inside_seed())
        .unwrap_err()
        .to_string();
    assert!(refused.contains("XFAKE"), "{refused}");

    // The seed is fail-closed in time: past its expiry nothing promotes.
    let mut late = armed_plane(seed, &["XNYS"])?;
    register_declaring(
        &mut late,
        &id,
        CELL,
        "evo-obj-AAA",
        qip_kernel::central::factory::AlphaFamily::MomentumAndTrend,
    )?;
    let expired = late
        .factory_mut()
        .promote(
            &id,
            None,
            "seed expired",
            Timestamp::from_secs(1_830_000_000),
        )
        .unwrap_err()
        .to_string();
    assert!(expired.contains("expired"), "{expired}");
    Ok(())
}

#[test]
fn a_family_cleared_in_the_product_catalogue_but_unrecorded_in_the_compliance_register_cannot_be_promoted()
-> Result<()> {
    // The declared family is judged, and one the register holds no record
    // for is ineligible whatever a catalogue says about offering it. The seed
    // with its `volatility` record removed stands in for a register that has
    // not recorded a family.
    use qip_kernel::central::factory::AlphaFamily;
    let id = strategy();
    let without: Vec<_> = paper_seed()
        .into_iter()
        .filter(|record| record.subject.id != "volatility")
        .collect();
    assert_eq!(
        without.len() + 1,
        paper_seed().len(),
        "premise: the seed records volatility once"
    );
    let mut plane = armed_plane(without, &["XNYS"])?;
    register_declaring(
        &mut plane,
        &id,
        CELL,
        "evo-obj-AAA",
        AlphaFamily::Volatility,
    )?;
    let refused = plane
        .factory_mut()
        .promote(&id, None, "unrecorded family", inside_seed())
        .unwrap_err()
        .to_string();
    assert!(
        refused.contains("volatility") && refused.contains("no eligibility record"),
        "{refused}"
    );

    // Premise: the same declaration promotes against the committed seed, so
    // the refusal above was the register's and not something else's.
    let mut plane = armed_plane(paper_seed(), &["XNYS"])?;
    register_declaring(
        &mut plane,
        &id,
        CELL,
        "evo-obj-AAA",
        AlphaFamily::Volatility,
    )?;
    plane
        .factory_mut()
        .promote(&id, None, "recorded family", inside_seed())?;
    Ok(())
}

/// R12-GOV-6116, the owner's 2026-10-31 ruling: promotion is judged by the
/// alpha family the sweep declared, and a sweep that declares none is
/// refused. The sweep here is *named* `momentum_and_trend`, a strategy the
/// seed records, so a register that judged the sweep's name would admit it;
/// declaring nothing must refuse it all the same, and the same sweep with a
/// declared family promotes.
///
/// Mutations: default an undeclared family to `MomentumAndTrend` in
/// `StrategyFactory::promote` (the undeclared candidate is admitted); judge
/// `candidate.family()` again (the declared sweep `evo-obj-AAA` has no record
/// and the admitting halves of the two tests above fail).
#[test]
fn a_sweep_that_declares_no_alpha_family_is_refused_even_under_a_seeded_name() -> Result<()> {
    let id = strategy();
    let mut plane = armed_plane(paper_seed(), &["XNYS"])?;
    register_in_family(&mut plane, &id, CELL, "momentum_and_trend")?;
    assert_eq!(
        plane
            .factory()
            .candidate(&id)
            .and_then(|c| c.alpha_family()),
        None,
        "premise: the candidate declares no family"
    );
    let refused = plane
        .factory_mut()
        .promote(&id, None, "no declaration", inside_seed())
        .unwrap_err()
        .to_string();
    assert!(refused.contains("declares no alpha family"), "{refused}");
    assert_eq!(plane.factory().stage_of(&id), GateStage::Candidate);

    let mut declared = armed_plane(paper_seed(), &["XNYS"])?;
    register_declaring(
        &mut declared,
        &id,
        CELL,
        "momentum_and_trend",
        qip_kernel::central::factory::AlphaFamily::MomentumAndTrend,
    )?;
    declared
        .factory_mut()
        .promote(&id, None, "declared", inside_seed())?;
    assert_eq!(declared.factory().stage_of(&id), GateStage::Holdout);
    Ok(())
}

/// The arming a composition root does (R12-GOV-6116): the committed seed's
/// text becomes a register for the paper jurisdiction, and an empty seed, a
/// seed of no records, a malformed one, or an arming that names no venue is
/// refused rather than armed to admit or check nothing. The image path is
/// read unless the deployment names itself `local`.
///
/// Mutations: drop the no-records refusal in `from_seed` (`[]` arms a
/// register); read the image path under `local` too (the repository-path
/// assertion fails).
#[test]
fn a_root_arms_promotion_from_the_committed_seed_and_refuses_an_empty_one() -> Result<()> {
    use qip_kernel::central::PromotionEligibility;
    use qip_kernel::central::factory::{
        PAPER_ELIGIBILITY_IMAGE_PATH, PAPER_ELIGIBILITY_REPO_PATH, PAPER_JURISDICTION,
    };
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../../data/datasets/paper-eligibility.json"
    );
    let text = std::fs::read_to_string(path).expect("the committed paper seed is readable");
    let armed = PromotionEligibility::from_seed(
        &text,
        path,
        vec!["XNYS".to_string()],
        vec!["equity".to_string()],
    )?;
    assert_eq!(armed.jurisdiction, PAPER_JURISDICTION);
    assert_eq!(armed.register.len(), paper_seed().len());

    for empty in ["", "   \n", "[]"] {
        assert!(
            PromotionEligibility::from_seed(empty, "t", vec!["XNYS".into()], vec!["equity".into()])
                .is_err(),
            "{empty:?} armed a register"
        );
    }
    assert!(
        PromotionEligibility::from_seed("{", "t", vec!["XNYS".into()], vec!["equity".into()])
            .is_err()
    );
    assert!(
        PromotionEligibility::from_seed(&text, "t", Vec::new(), vec!["equity".into()]).is_err()
    );

    assert_eq!(
        PromotionEligibility::seed_path(None),
        PAPER_ELIGIBILITY_IMAGE_PATH
    );
    assert_eq!(
        PromotionEligibility::seed_path(Some("dev")),
        PAPER_ELIGIBILITY_IMAGE_PATH
    );
    assert_eq!(
        PromotionEligibility::seed_path(Some("local")),
        PAPER_ELIGIBILITY_REPO_PATH
    );
    Ok(())
}

/// R12-REFLEX-5047, ADR 0133 decision 4: learning takes a cell's fills from
/// the cell report and nowhere else. The fabric's copy of the same fills is
/// the ledger's input and the audit record; a learner that also read it would
/// have two inputs for one fact that disagree on timing and duplication, and
/// would have to reconcile them.
///
/// The positive half drives a fill through `ingest_cell_report` and reads it
/// back off `live_outcomes`, the path `stage_learn` reads, after asserting the
/// outcome was absent before the report. The negative half is structural: the
/// central plane's sources name none of the types the fabric carries a fill
/// in (`OutcomeRecord`, `PaperFill`, `SegmentLog`, `SpoolReader`), matched as
/// whole tokens because a substring match would pass on a longer name.
///
/// Mutations: dropping the `record_realised` call in `CentralPlane::ingest`
/// leaves the outcome absent and the positive assertion fails; adding
/// `use qip_contracts::reflex::OutcomeRecord;` to `central/realised.rs` makes
/// the token scan name the file.
#[test]
fn learning_reads_a_fill_from_the_cell_report_and_the_central_plane_names_no_fabric_fill_type()
-> Result<()> {
    let mut platform = platform()?;
    let id = StrategyId::new("single-source");
    register(platform.central_mut(), &id, CELL)?;
    walk_to(platform.central_mut(), &id, GateStage::Pilot)?;
    issue(platform.central_mut(), &id, CELL, start())?;
    let next_day = start().saturating_add(Duration::from_days(1));
    assert!(
        platform
            .central()
            .live_outcomes(next_day)
            .iter()
            .all(|outcome| outcome.strategy != id),
        "premise: no outcome exists before a report carries a fill"
    );

    let (order, fill) = order_filled_away(
        &id,
        "ord-single-source",
        qip_contracts::message::BookSide::Ask,
        dec!("100"),
        dec!("50"),
        dec!("50.25"),
        start(),
    );
    platform.ingest_cell_report(
        CellReport::new(CELL, start())
            .with_orders(vec![order])
            .with_fills(vec![fill]),
        start(),
    )?;
    assert!(
        platform
            .central()
            .live_outcomes(next_day)
            .iter()
            .any(|outcome| outcome.strategy == id),
        "the fill on the cell report did not reach the outcome learning reads"
    );

    const FABRIC_FILL_TYPES: [&str; 4] =
        ["OutcomeRecord", "PaperFill", "SegmentLog", "SpoolReader"];
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/central");
    let mut scanned = 0;
    for entry in std::fs::read_dir(&dir).expect("the central plane's source directory") {
        let path = entry.expect("a directory entry").path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        scanned += 1;
        let source = std::fs::read_to_string(&path).expect("a readable source file");
        for token in source.split(|c: char| !(c.is_alphanumeric() || c == '_')) {
            assert!(
                !FABRIC_FILL_TYPES.contains(&token),
                "{} names {token}: learning would read a fill from the fabric as well as the report",
                path.display()
            );
        }
    }
    assert!(
        scanned > 3,
        "premise: the scan read the central plane's files"
    );
    Ok(())
}
// --- R12-RES-7104: the twin diverges from a venue, the grant shrinks ----------

/// Register a candidate exactly as [`register`] does, but trading at `at`
/// rather than the suite's listing venue — the candidate and the proposal
/// the allocator sizes both name it, so the strategy depends on that venue
/// in every record that says where it trades.
fn register_at_venue(
    plane: &mut CentralPlane,
    id: &StrategyId,
    cell: &str,
    at: VenueId,
) -> Result<()> {
    let (compiled, program) = compile(id.as_str())?;
    let candidate = StrategyCandidate::new(
        compiled,
        program,
        StrategyFamily::new("central-tests")?,
        cell,
        at.clone(),
        start(),
    )?
    .with_evidence(full_evidence(id, cell)?)
    .with_model("microprice-distilled@3")
    .with_evidence_artifacts(vec![
        format!("sha256:holdout-{id}"),
        format!("sha256:shadow-{id}"),
    ]);
    plane.factory_mut().register(candidate)?;
    let mut sized = proposal(id, cell)?;
    sized.venue = at;
    plane.set_proposal(sized);
    Ok(())
}

fn daily_bar(at: Timestamp, open: f64, close: f64) -> SensedRecord {
    SensedRecord::Bar(Box::new(Bar {
        object_id: ObjectId::from_string("obj-AAA"),
        venue: VENUE.to_string(),
        interval: Interval::Day,
        open_time: at,
        open: Decimal::from_f64(open).expect("a price"),
        high: Decimal::from_f64(open.max(close) * 1.002).expect("a price"),
        low: Decimal::from_f64(open.min(close) * 0.998).expect("a price"),
        close: Decimal::from_f64(close).expect("a price"),
        volume: dec!("1000000"),
        trade_count: 5_000,
        vwap: Decimal::from_f64((open + close) / 2.0),
        quality: DataQuality::default(),
    }))
}

/// Ninety quiet days of `AAA` around 100 before `start()`, the last of them
/// opening at `last_open`. The twin enters a buy at the open of the bar
/// covering the decision; the desk's simulated venue fills it at the
/// arrival price of 100 plus its modelled cost. A `last_open` of 90 is a
/// twin entering ten per cent below where the venue filled — a thousand
/// basis points of divergence on every fill; one of 100 is a twin that
/// agrees with the venue to within its cost model.
fn tape_before_the_fills(last_open: f64) -> Vec<SensedRecord> {
    let count = 90usize;
    (0..count)
        .map(|i| {
            let at = start().saturating_sub(Duration::from_days((count - i) as i64));
            if i + 1 == count {
                daily_bar(at, last_open, last_open)
            } else {
                let price = if i % 2 == 0 { 100.3 } else { 99.7 };
                daily_bar(at, price, price)
            }
        })
        .collect()
}

/// The same ninety quiet days for another listed instrument: a cell that may
/// trade BBB has it unmeasured, and a grant withheld, until something has
/// priced it (decision 33.439). The tape is what a priced book has, and the
/// federation then holds a proposition about it.
fn quiet_tape_of(object: &str) -> Vec<SensedRecord> {
    tape_before_the_fills(100.0)
        .into_iter()
        .map(|record| match record {
            SensedRecord::Bar(mut bar) => {
                bar.object_id = ObjectId::from_string(object);
                SensedRecord::Bar(bar)
            }
            other => other,
        })
        .collect()
}

/// A flat 100 for five days after `start()`, so every fill's horizon has a
/// bar to be marked against.
fn tape_after_the_fills() -> Vec<SensedRecord> {
    (1..=5)
        .map(|day| {
            daily_bar(
                start().saturating_add(Duration::from_days(day)),
                100.0,
                100.0,
            )
        })
        .collect()
}

/// Twelve buys of `AAA` the desk's simulated venue fills at `start()`, and
/// two cycles three days later, so LEARN has priced every one of them.
fn fill_and_score_twelve(platform: &mut Platform) -> Result<Timestamp> {
    for n in 0..12 {
        let fills_before = platform.orders().fills().len();
        let proposal = format!("prop-replay-{n}");
        let order = platform.order_from(
            ObjectId::from_string("obj-AAA"),
            qip_execution_engine::order::Side::Buy,
            dec!("700"),
            dec!("100"),
            &proposal,
            vec![format!("hyp-{proposal}")],
            start(),
        );
        platform.submit_order(order, start())?;
        assert!(
            platform.orders().fills().len() > fills_before,
            "premise: the desk's venue did not fill the buy"
        );
    }
    platform.observe(tape_after_the_fills());
    let scoring = start().saturating_add(Duration::from_days(3));
    platform.run_cycle(scoring);
    platform.run_cycle(scoring);
    assert_eq!(
        platform.fill_scores().len(),
        12,
        "premise: LEARN did not price every fill"
    );
    Ok(scoring)
}

/// Both operators' signatures on a grant, two minutes apart; the issued
/// entry.
fn grant_pair(
    platform: &mut Platform,
    id: &StrategyId,
    at: Timestamp,
) -> Result<qip_kernel::CapitalGrantEntry> {
    platform.issue_capital(
        id,
        &operator("alice.chen", at),
        at,
        "the pilot gate passed and the allocator sized it inside the budget",
        at,
    )?;
    let second = at.saturating_add(Duration::from_mins(2));
    let issued = platform.issue_capital(
        id,
        &operator("bram.oduya", second),
        second,
        "reviewed the allocation and the pilot evidence independently",
        second,
    )?;
    assert_eq!(issued.outcome, "issued", "{issued:?}");
    Ok(issued)
}

fn replay_divergence_records(
    platform: &Platform,
) -> Result<Vec<qip_kernel::replay_divergence::ReplayDivergenceEntry>> {
    platform
        .event_log()
        .records()
        .iter()
        .filter(|record| {
            record.event.lineage.producer == qip_kernel::replay_divergence::REPLAY_DIVERGENCE_ORIGIN
        })
        .map(|record| {
            qip_streaming::envelope::StreamEnvelope::from_frame(&record.event)
                .and_then(|envelope| {
                    envelope.decode::<qip_kernel::replay_divergence::ReplayDivergenceEntry>()
                })
                .map(|envelope| envelope.body)
        })
        .collect()
}

/// Mutations: in `Platform::review_replay_divergence`, never inserting the
/// hold — fails at "did not hold its grant"; in
/// `Platform::narrow_for_replay_divergence`, returning `decision` untouched —
/// fails at "was granted … against the control's"; in
/// `replay_divergence::repromotion_after`, dropping the `is_escalation`
/// test — fails at "a demotion released the hold"; in
/// `Platform::review_replay_divergence`, never removing a released hold —
/// fails at "a re-promotion recorded after the hold did not release it".
#[test]
fn a_twin_that_diverges_from_a_venue_halves_the_grant_of_the_strategy_trading_there_until_it_is_promoted_again()
-> Result<()> {
    // R12-RES-7104. The twin re-prices every fill and its replays are the
    // evidence strategies are promoted on; until this, a twin a thousand
    // basis points wrong about a venue changed nobody's capital. Two pilot
    // strategies, identical but for where they trade: `dependent` at the
    // desk's own venue, which the twin is about to misprice, and `control`
    // at the listing venue, which it never measures. The control is what
    // makes "halved" a measurement rather than an inference: both are
    // granted at the same instant under the same governor, so the only
    // thing that can separate their grants is the hold.
    let mut platform = platform()?;
    let desk = VenueId::new(platform.desk_venue());
    let dependent = StrategyId::new("replay-dependent");
    let control = StrategyId::new("replay-control");
    register_at_venue(platform.central_mut(), &dependent, CELL, desk.clone())?;
    walk_to(platform.central_mut(), &dependent, GateStage::Pilot)?;
    register_at_venue(platform.central_mut(), &control, CELL, venue())?;
    walk_to(platform.central_mut(), &control, GateStage::Pilot)?;
    assert_ne!(desk, venue(), "premise: the two strategies trade apart");

    platform.observe(tape_before_the_fills(90.0));

    platform.observe(quiet_tape_of("obj-BBB"));
    assert!(platform.replay_divergence_holds().is_empty());
    let scoring = fill_and_score_twelve(&mut platform)?;
    let errors: Vec<f64> = platform
        .fill_scores()
        .iter()
        .filter_map(|score| score.trade_error_bps)
        .collect();
    assert!(
        errors.len() >= qip_kernel::replay_divergence::REPLAY_DIVERGENCE_MIN_SAMPLE
            && errors.iter().all(|error| {
                error.abs() > qip_kernel::replay_divergence::REPLAY_DIVERGENCE_THRESHOLD_BPS
            }),
        "premise: the twin was not past the threshold on a full sample: {errors:?}"
    );

    // The hold: on the dependent strategy, at half, and on nothing else.
    assert_eq!(
        platform.replay_divergence_multiplier(&dependent),
        dec!("0.5"),
        "a twin past the threshold at the strategy's venue did not hold its grant"
    );
    assert_eq!(
        platform.replay_divergence_multiplier(&control),
        Decimal::ONE,
        "a strategy at a venue the twin never measured was held"
    );
    let records = replay_divergence_records(&platform)?;
    assert_eq!(records.len(), 1, "{records:?}");
    assert_eq!(records[0].strategy, dependent.as_str());
    assert_eq!(records[0].outcome, "reduced");
    assert_eq!(records[0].venue, desk.as_str());
    assert_eq!(records[0].benchmark_rerun, "required before re-promotion");
    assert!(
        records[0].calibration_observations >= 12,
        "the hold does not show the twin being recalibrated on the live fills: {:?}",
        records[0]
    );
    assert!(
        platform.withdrawn_venues().is_empty(),
        "a divergence withdrew a venue, which ADR 0062 reserves for feasibility evidence"
    );

    // The size: the dependent strategy's grant is half the control's.
    let granted_at = scoring.saturating_add(Duration::from_hours(1));
    let held = grant_pair(&mut platform, &dependent, granted_at)?;
    let full = grant_pair(&mut platform, &control, granted_at)?;
    let held_gross = held.gross_limit.expect("an issued grant carries its size");
    let full_gross = full.gross_limit.expect("an issued grant carries its size");
    assert_eq!(
        held_gross * dec!("2"),
        full_gross,
        "the held strategy was granted {held_gross} against the control's {full_gross}"
    );
    assert!(
        held.detail
            .as_deref()
            .is_some_and(|detail| detail.contains("diverged from the venue")),
        "the grant does not say why it is smaller: {:?}",
        held.detail
    );

    // Across cycles, and across a renewal, the size does not come back on
    // its own: the twin's error is not re-read as a release.
    let mut later = granted_at;
    for _ in 0..3 {
        later = later.saturating_add(Duration::from_days(1));
        platform.run_cycle(later);
        assert_eq!(
            platform.replay_divergence_multiplier(&dependent),
            dec!("0.5")
        );
    }
    let renewed_at = later.saturating_add(Duration::from_hours(1));
    let renewed = grant_pair(&mut platform, &dependent, renewed_at)?;
    let control_renewed = grant_pair(&mut platform, &control, renewed_at)?;
    assert_eq!(
        renewed.gross_limit.expect("sized") * dec!("2"),
        control_renewed.gross_limit.expect("sized"),
        "a renewal signed while the hold stood came back at full size"
    );

    // A demotion is not a re-promotion: pushed down, the strategy is still
    // held when LEARN next runs.
    let demoted_at = renewed_at.saturating_add(Duration::from_hours(1));
    platform.central_mut().factory_mut().demote(
        &dependent,
        GateStage::Shadow,
        "research.desk",
        "re-benchmarking on the recalibrated twin",
        demoted_at,
    )?;
    platform.run_cycle(demoted_at);
    assert_eq!(
        platform.replay_divergence_multiplier(&dependent),
        dec!("0.5"),
        "a demotion released the hold"
    );

    // The re-promotion, through the operator route the ladder already has.
    // Until LEARN reads it the hold stands; once it has, the hold is
    // released, on the record, and the next grant is the control's size.
    let repromoted_at = demoted_at.saturating_add(Duration::from_hours(1));
    platform.approve_promotion(
        &dependent,
        &operator("alice.chen", repromoted_at),
        "re-benchmarked on the recalibrated twin and the shadow record still holds",
        repromoted_at,
    )?;
    let countersigned_at = repromoted_at.saturating_add(Duration::from_mins(2));
    platform.approve_promotion(
        &dependent,
        &operator("bram.oduya", countersigned_at),
        "the rerun benchmark was read independently against the shadow record",
        countersigned_at,
    )?;
    assert_eq!(
        platform.central().factory().stage_of(&dependent),
        GateStage::Pilot,
        "premise: the pair did not re-promote the strategy"
    );
    assert_eq!(
        platform.replay_divergence_multiplier(&dependent),
        dec!("0.5"),
        "the hold was released before LEARN read the re-promotion"
    );
    let released_at = countersigned_at.saturating_add(Duration::from_hours(1));
    platform.run_cycle(released_at);
    assert_eq!(
        platform.replay_divergence_multiplier(&dependent),
        Decimal::ONE,
        "a re-promotion recorded after the hold did not release it"
    );
    let records = replay_divergence_records(&platform)?;
    assert_eq!(
        records
            .iter()
            .map(|record| record.outcome.as_str())
            .collect::<Vec<_>>(),
        vec!["reduced", "restored"],
        "{records:?}"
    );
    assert_eq!(records[1].repromoted_to.as_deref(), Some("pilot"));
    assert_eq!(records[1].repromoted_at, Some(countersigned_at));

    let restored_at = released_at.saturating_add(Duration::from_hours(1));
    let restored = grant_pair(&mut platform, &dependent, restored_at)?;
    let control_now = grant_pair(&mut platform, &control, restored_at)?;
    assert_eq!(
        restored.gross_limit, control_now.gross_limit,
        "the re-promoted strategy's grant did not return to the control's size"
    );

    // And the log alone says where every hold stands.
    let (holds, windows) = qip_kernel::replay_divergence::resume(platform.event_log())?;
    assert!(
        holds.is_empty(),
        "the log resumes a released hold: {holds:?}"
    );
    assert_eq!(windows.get(&dependent), Some(&countersigned_at));
    Ok(())
}

/// ADR 0226, R12-CONTRACT-7074: a concluded tick campaign's
/// MicrostructureDelta keeps a venue's divergence hold past a re-promotion
/// while its slippage residual is still past the threshold on a full sample,
/// and a later delta inside the threshold lets the re-promotion release it.
/// A residual only keeps: it never lifts a hold by itself and never sizes.
///
/// The failure this prevents: a cell's residuals reached the deep brain's
/// ambient journal and nothing read them, so a strategy re-promoted on the
/// twin's replays got its full size back while the venue's own residuals
/// said the twin was still wrong there. Mutations: drop the
/// `microstructure_deltas` lookup in `Platform::review_replay_divergence` —
/// the hold releases under the diverging delta; key the deltas by venue
/// alone — cell-b's clean delta displaces this cell's and releases it; let a
/// silent delta pass in `residual_keeps_hold` — the LeadLag-only delta
/// releases it.
#[test]
fn a_concluded_tick_campaigns_delta_keeps_the_venues_divergence_hold() -> Result<()> {
    let mut platform = platform()?;
    let desk = VenueId::new(platform.desk_venue());
    let dependent = StrategyId::new("replay-dependent");
    let control = StrategyId::new("replay-control");
    register_at_venue(platform.central_mut(), &dependent, CELL, desk.clone())?;
    walk_to(platform.central_mut(), &dependent, GateStage::Pilot)?;
    register_at_venue(platform.central_mut(), &control, CELL, venue())?;
    walk_to(platform.central_mut(), &control, GateStage::Pilot)?;
    assert_ne!(desk, venue(), "premise: the two strategies trade apart");

    platform.observe(tape_before_the_fills(90.0));

    platform.observe(quiet_tape_of("obj-BBB"));
    assert!(platform.replay_divergence_holds().is_empty());
    let scoring = fill_and_score_twelve(&mut platform)?;
    let errors: Vec<f64> = platform
        .fill_scores()
        .iter()
        .filter_map(|score| score.trade_error_bps)
        .collect();
    assert!(
        errors.len() >= qip_kernel::replay_divergence::REPLAY_DIVERGENCE_MIN_SAMPLE
            && errors.iter().all(|error| {
                error.abs() > qip_kernel::replay_divergence::REPLAY_DIVERGENCE_THRESHOLD_BPS
            }),
        "premise: the twin was not past the threshold on a full sample: {errors:?}"
    );

    // The hold: on the dependent strategy, at half, and on nothing else.
    assert_eq!(
        platform.replay_divergence_multiplier(&dependent),
        dec!("0.5"),
        "a twin past the threshold at the strategy's venue did not hold its grant"
    );
    assert_eq!(
        platform.replay_divergence_multiplier(&control),
        Decimal::ONE,
        "a strategy at a venue the twin never measured was held"
    );
    let records = replay_divergence_records(&platform)?;
    assert_eq!(records.len(), 1, "{records:?}");
    assert_eq!(records[0].strategy, dependent.as_str());
    assert_eq!(records[0].outcome, "reduced");
    assert_eq!(records[0].venue, desk.as_str());
    assert_eq!(records[0].benchmark_rerun, "required before re-promotion");
    assert!(
        records[0].calibration_observations >= 12,
        "the hold does not show the twin being recalibrated on the live fills: {:?}",
        records[0]
    );
    assert!(
        platform.withdrawn_venues().is_empty(),
        "a divergence withdrew a venue, which ADR 0062 reserves for feasibility evidence"
    );

    // The size: the dependent strategy's grant is half the control's.
    let granted_at = scoring.saturating_add(Duration::from_hours(1));
    let held = grant_pair(&mut platform, &dependent, granted_at)?;
    let full = grant_pair(&mut platform, &control, granted_at)?;
    let held_gross = held.gross_limit.expect("an issued grant carries its size");
    let full_gross = full.gross_limit.expect("an issued grant carries its size");
    assert_eq!(
        held_gross * dec!("2"),
        full_gross,
        "the held strategy was granted {held_gross} against the control's {full_gross}"
    );
    assert!(
        held.detail
            .as_deref()
            .is_some_and(|detail| detail.contains("diverged from the venue")),
        "the grant does not say why it is smaller: {:?}",
        held.detail
    );

    // Across cycles, and across a renewal, the size does not come back on
    // its own: the twin's error is not re-read as a release.
    let mut later = granted_at;
    for _ in 0..3 {
        later = later.saturating_add(Duration::from_days(1));
        platform.run_cycle(later);
        assert_eq!(
            platform.replay_divergence_multiplier(&dependent),
            dec!("0.5")
        );
    }
    let renewed_at = later.saturating_add(Duration::from_hours(1));
    let renewed = grant_pair(&mut platform, &dependent, renewed_at)?;
    let control_renewed = grant_pair(&mut platform, &control, renewed_at)?;
    assert_eq!(
        renewed.gross_limit.expect("sized") * dec!("2"),
        control_renewed.gross_limit.expect("sized"),
        "a renewal signed while the hold stood came back at full size"
    );

    // A demotion is not a re-promotion: pushed down, the strategy is still
    // held when LEARN next runs.
    let demoted_at = renewed_at.saturating_add(Duration::from_hours(1));
    platform.central_mut().factory_mut().demote(
        &dependent,
        GateStage::Shadow,
        "research.desk",
        "re-benchmarking on the recalibrated twin",
        demoted_at,
    )?;
    platform.run_cycle(demoted_at);
    assert_eq!(
        platform.replay_divergence_multiplier(&dependent),
        dec!("0.5"),
        "a demotion released the hold"
    );

    // The re-promotion, through the operator route the ladder already has.
    // Until LEARN reads it the hold stands; once it has, the hold is
    // released, on the record, and the next grant is the control's size.
    let repromoted_at = demoted_at.saturating_add(Duration::from_hours(1));
    platform.approve_promotion(
        &dependent,
        &operator("alice.chen", repromoted_at),
        "re-benchmarked on the recalibrated twin and the shadow record still holds",
        repromoted_at,
    )?;
    let countersigned_at = repromoted_at.saturating_add(Duration::from_mins(2));
    platform.approve_promotion(
        &dependent,
        &operator("bram.oduya", countersigned_at),
        "the rerun benchmark was read independently against the shadow record",
        countersigned_at,
    )?;
    assert_eq!(
        platform.central().factory().stage_of(&dependent),
        GateStage::Pilot,
        "premise: the pair did not re-promote the strategy"
    );
    assert_eq!(
        platform.replay_divergence_multiplier(&dependent),
        dec!("0.5"),
        "the hold was released before LEARN read the re-promotion"
    );
    let delta = |id: &str, cell: &str, ends: Timestamp, kind, observed: i64, samples: u64| {
        qip_contracts::microstructure_delta::MicrostructureDeltaFields {
            schema_version: 1,
            delta_id: id.to_string(),
            cell: cell.to_string(),
            venue: desk.clone(),
            model_version: "twin-fill-v1".to_string(),
            window_start: ends.saturating_sub(Duration::from_days(1)),
            window_end: ends,
            residuals: vec![qip_contracts::microstructure_delta::Residual {
                kind,
                instrument: "AAA".to_string(),
                modelled: dec!("5"),
                observed: Decimal::from_int(observed),
                samples,
            }],
        }
    };
    use qip_contracts::microstructure_delta::ResidualKind::{LeadLag, Slippage};
    let full = qip_kernel::replay_divergence::REPLAY_DIVERGENCE_MIN_SAMPLE as u64;

    // A venue no registered strategy trades at takes no slot.
    let mut stray = delta("delta-x", CELL, countersigned_at, Slippage, 5, full);
    stray.venue = VenueId::new("XNOWHERE");
    assert!(platform.admit_microstructure_delta(stray).is_err());

    // The campaign concluded the venue is still 150 bps off the model.
    assert!(platform.admit_microstructure_delta(delta(
        "delta-1",
        CELL,
        countersigned_at,
        Slippage,
        155,
        full
    ))?);
    let released_at = countersigned_at.saturating_add(Duration::from_hours(1));
    let report = platform.run_cycle(released_at);
    assert_eq!(
        platform.replay_divergence_multiplier(&dependent),
        dec!("0.5"),
        "a re-promotion released the hold while the venue's own residual was past the threshold"
    );
    assert!(
        report
            .summarise()
            .contains("hold stands past its re-promotion"),
        "the kept hold is not on the record:\n{}",
        report.summarise()
    );

    // An older delta read late does not displace the newer one, and another
    // cell's clean delta does not stand in for this cell's.
    assert!(!platform.admit_microstructure_delta(delta(
        "delta-0",
        CELL,
        countersigned_at.saturating_sub(Duration::from_days(2)),
        Slippage,
        5,
        full
    ))?);
    assert!(platform.admit_microstructure_delta(delta(
        "delta-b",
        "cell-b",
        released_at,
        Slippage,
        25,
        full
    ))?);
    let mut later = released_at.saturating_add(Duration::from_hours(1));
    platform.run_cycle(later);
    assert_eq!(
        platform.replay_divergence_multiplier(&dependent),
        dec!("0.5"),
        "one cell's clean delta released a hold another cell's residual still keeps"
    );

    // This cell's next campaign clears the venue, but a third cell's latest
    // delta says nothing about slippage at a full sample: silence keeps it.
    assert!(platform.admit_microstructure_delta(delta(
        "delta-2",
        CELL,
        released_at,
        Slippage,
        25,
        full
    ))?);
    assert!(platform.admit_microstructure_delta(delta(
        "delta-c",
        "cell-c",
        released_at,
        LeadLag,
        25,
        full
    ))?);
    later = later.saturating_add(Duration::from_hours(1));
    platform.run_cycle(later);
    assert_eq!(
        platform.replay_divergence_multiplier(&dependent),
        dec!("0.5"),
        "a delta silent on slippage released the hold as if it had cleared the venue"
    );

    // Every cell's latest delta inside the threshold: the re-promotion releases it.
    assert!(
        platform
            .admit_microstructure_delta(delta("delta-c2", "cell-c", later, Slippage, 25, full))?
    );
    later = later.saturating_add(Duration::from_hours(1));
    platform.run_cycle(later);
    assert_eq!(
        platform.replay_divergence_multiplier(&dependent),
        Decimal::ONE,
        "residuals inside the threshold kept the hold the re-promotion answered"
    );
    Ok(())
}

/// Mutation: `Divergence::exceeds_threshold` returning `true` — fails at
/// "an agreeing twin held the strategy".
#[test]
fn a_twin_that_agrees_with_the_venue_holds_no_strategy_trading_there() -> Result<()> {
    // The premise of the test above, run on its own: the same twelve fills
    // at the same venue, on a tape whose last open agrees with the venue's
    // arrival price, leave the twin inside the threshold — and then nothing
    // is held, nothing is journaled and the grant carries no divergence
    // contraction. Without this, a hold raised on every scored sample would
    // pass the test above.
    let mut platform = platform()?;
    let desk = VenueId::new(platform.desk_venue());
    let dependent = StrategyId::new("replay-dependent");
    register_at_venue(platform.central_mut(), &dependent, CELL, desk)?;
    walk_to(platform.central_mut(), &dependent, GateStage::Pilot)?;

    platform.observe(tape_before_the_fills(100.0));

    platform.observe(quiet_tape_of("obj-BBB"));
    let scoring = fill_and_score_twelve(&mut platform)?;
    let errors: Vec<f64> = platform
        .fill_scores()
        .iter()
        .filter_map(|score| score.trade_error_bps)
        .collect();
    assert!(
        errors.len() >= qip_kernel::replay_divergence::REPLAY_DIVERGENCE_MIN_SAMPLE,
        "premise: fewer than a sample of fills carried an error: {errors:?}"
    );
    let mean = errors.iter().map(|error| error.abs()).sum::<f64>() / errors.len() as f64;
    assert!(
        mean < qip_kernel::replay_divergence::REPLAY_DIVERGENCE_THRESHOLD_BPS,
        "premise: the agreeing twin is past the threshold, mean {mean} bps"
    );

    assert!(
        platform.replay_divergence_holds().is_empty(),
        "an agreeing twin held the strategy: {:?}",
        platform.replay_divergence_holds()
    );
    assert_eq!(
        platform.replay_divergence_multiplier(&dependent),
        Decimal::ONE
    );
    assert!(replay_divergence_records(&platform)?.is_empty());
    let granted = grant_pair(
        &mut platform,
        &dependent,
        scoring.saturating_add(Duration::from_hours(1)),
    )?;
    assert!(
        !granted
            .detail
            .as_deref()
            .is_some_and(|detail| detail.contains("diverged from the venue")),
        "an agreeing twin narrowed the grant: {:?}",
        granted.detail
    );
    Ok(())
}
// --- R12-RES-7104: the twin scores the fills a cell reports ------------------

/// Twelve buys of `obj-AAA` that `CELL` sent and `at` filled at 100 at
/// `start()`, each attributed wholly to `id` — one cell report, as a cell's
/// delta carries them.
///
/// `id` is a strategy apart from the one whose grant is read: a strategy's
/// own fills feed its live record and so the allocator's view of its edge,
/// and a grant moved by that could not be told apart from one moved by the
/// hold. The hold is on every strategy registered at the venue, which is the
/// requirement's "dependent strategies", not only the one that traded.
fn twelve_cell_fills(id: &StrategyId, at: &VenueId) -> CellReport {
    use qip_contracts::message::BookSide;
    let (orders, fills): (Vec<_>, Vec<_>) = (0..12)
        .map(|n| {
            let order_id = format!("cell-replay-{n}");
            let order = qip_mesh::delta::DeltaOrder {
                order_id: order_id.clone(),
                strategy: id.clone(),
                object_id: ObjectId::from_string("obj-AAA"),
                venue: at.clone(),
                side: BookSide::Ask,
                quantity: dec!("700"),
                price: dec!("100"),
                simulated: true,
                contributors: vec![qip_contracts::intent::Contributor {
                    strategy: id.clone(),
                    signed_size: dec!("700"),
                    inputs: vec![("book_pressure".to_string(), 1)],
                }],
            };
            let fill = qip_contracts::wire::FillRecord {
                order_id,
                object_id: ObjectId::from_string("obj-AAA"),
                venue: at.clone(),
                side: BookSide::Ask,
                quantity: dec!("700"),
                price: dec!("100"),
                simulated: true,
                at: start(),
                shares: vec![qip_contracts::wire::FillShare {
                    strategy: id.clone(),
                    quantity: dec!("700"),
                }],
            };
            (order, fill)
        })
        .unzip();
    CellReport::new(CELL, start())
        .with_orders(orders)
        .with_fills(fills)
}

/// Ingest `report`, assert every fill settled and nothing was scored before
/// LEARN, then run two cycles three days on so LEARN has priced every fill.
fn settle_and_score_cell_fills(platform: &mut Platform, report: CellReport) -> Result<Timestamp> {
    let ingestion = platform.ingest_cell_report(report, start())?;
    assert_eq!(
        ingestion.settlement.fills_settled, 12,
        "premise: the centre did not settle every cell fill: refused {:?}, breaks {:?}",
        ingestion.settlement.refused, ingestion.settlement.breaks
    );
    assert!(
        platform.fill_scores().is_empty(),
        "premise: something was scored before LEARN ran"
    );
    platform.observe(tape_after_the_fills());
    let scoring = start().saturating_add(Duration::from_days(3));
    platform.run_cycle(scoring);
    platform.run_cycle(scoring);
    Ok(scoring)
}

/// Mutations: in `Platform::ingest_cell_report`, deleting the
/// `queue_cell_fills` call — the state before cell fills reached the twin —
/// fails at "LEARN priced 0 of the cell's 12 fills"; in
/// `Platform::queue_cell_fills`, pushing each path twice — fails at "LEARN
/// priced 16 of the cell's 12 fills" (two cycles at the per-cycle cap of
/// eight); in `Platform::queue_cell_fills`,
/// ignoring `CellFillsQueued::admit`'s answer — fails at "a replayed cell
/// report's fills were scored again".
#[test]
fn a_strategy_trading_at_a_cell_venue_whose_twin_misprices_its_fills_is_held() -> Result<()> {
    // R12-RES-7104's gap at the edge. The twin used to score only the desk's
    // fills, so a strategy trading at a venue only a cell reaches was never
    // held however wrong the twin was there: `replay_divergence::measure`
    // had no fill at that venue to read. `dependent` trades at the cell's
    // venue; `control` at the desk's, where nothing fills in this test, so
    // the only thing that can separate their grants is a hold raised on the
    // cell's fills.
    let mut platform = platform()?;
    let desk = VenueId::new(platform.desk_venue());
    let dependent = StrategyId::new("cell-replay-dependent");
    let control = StrategyId::new("cell-replay-control");
    register_at_venue(platform.central_mut(), &dependent, CELL, venue())?;
    walk_to(platform.central_mut(), &dependent, GateStage::Pilot)?;
    register_at_venue(platform.central_mut(), &control, CELL, desk.clone())?;
    walk_to(platform.central_mut(), &control, GateStage::Pilot)?;
    assert_ne!(desk, venue(), "premise: the two strategies trade apart");

    platform.observe(tape_before_the_fills(90.0));

    platform.observe(quiet_tape_of("obj-BBB"));
    assert!(platform.replay_divergence_holds().is_empty());
    let report = twelve_cell_fills(&StrategyId::new("cell-replay-trader"), &venue());
    let scoring = settle_and_score_cell_fills(&mut platform, report.clone())?;

    let scored = platform.fill_scores().len();
    assert_eq!(scored, 12, "LEARN priced {scored} of the cell's 12 fills");
    assert!(
        platform
            .fill_scores()
            .iter()
            .all(|score| score.venue == VENUE
                && score.order_id.as_str().starts_with(&format!("{CELL}/"))),
        "a cell fill was scored under another venue or another origin: {:?}",
        platform.fill_scores()
    );
    let errors: Vec<f64> = platform
        .fill_scores()
        .iter()
        .filter_map(|score| score.trade_error_bps)
        .collect();
    assert!(
        errors.len() >= qip_kernel::replay_divergence::REPLAY_DIVERGENCE_MIN_SAMPLE
            && errors.iter().all(|error| {
                error.abs() > qip_kernel::replay_divergence::REPLAY_DIVERGENCE_THRESHOLD_BPS
            }),
        "premise: the twin was not past the threshold on a full sample: {errors:?}"
    );

    assert_eq!(
        platform.replay_divergence_multiplier(&dependent),
        dec!("0.5"),
        "a twin past the threshold at the cell's venue did not hold its strategy's grant"
    );
    assert_eq!(
        platform.replay_divergence_multiplier(&control),
        Decimal::ONE,
        "a strategy at a venue the twin never measured was held"
    );
    let records = replay_divergence_records(&platform)?;
    assert_eq!(records.len(), 1, "{records:?}");
    assert_eq!(records[0].strategy, dependent.as_str());
    assert_eq!(records[0].venue, VENUE);
    assert_eq!(records[0].outcome, "reduced");
    assert!(
        records[0].calibration_observations >= 12,
        "the hold does not show the twin being recalibrated on the cell's live fills: {:?}",
        records[0]
    );
    assert!(
        platform.withdrawn_venues().is_empty(),
        "a fill score withdrew a venue, which ADR 0062 reserves for feasibility evidence"
    );

    let granted_at = scoring.saturating_add(Duration::from_hours(1));
    let held = grant_pair(&mut platform, &dependent, granted_at)?;
    let full = grant_pair(&mut platform, &control, granted_at)?;
    let held_gross = held.gross_limit.expect("an issued grant carries its size");
    let full_gross = full.gross_limit.expect("an issued grant carries its size");
    assert_eq!(
        held_gross * dec!("2"),
        full_gross,
        "the held strategy was granted {held_gross} against the control's {full_gross}"
    );
    assert!(
        held.detail
            .as_deref()
            .is_some_and(|detail| detail.contains("diverged from the venue")),
        "the grant does not say why it is smaller: {:?}",
        held.detail
    );

    // The same report again — a retry, a replayed spool. The centre
    // recognises it and settles nothing (until 2026-10-25 a completed order
    // left the sent register, its re-send was admitted as new, and every
    // fill settled twice). The twin's own memory of what it queued stays as
    // a second guard; this leg proves the first one.
    let replayed_at = granted_at.saturating_add(Duration::from_hours(1));
    let replay = platform.ingest_cell_report(report, replayed_at)?;
    assert!(
        replay.replayed && replay.settlement.fills_settled == 0,
        "a replayed cell report was settled again: replayed {}, {} fills settled",
        replay.replayed,
        replay.settlement.fills_settled
    );
    let later = replayed_at.saturating_add(Duration::from_days(4));
    platform.run_cycle(later);
    platform.run_cycle(later);
    assert_eq!(
        platform.fill_scores().len(),
        12,
        "a replayed cell report's fills were scored again"
    );
    Ok(())
}

/// R12-EXPAND-6050: a fill-bias correction installed in the paper fill model
/// shifts the venue's scored paper fills by the fitted bias, and withdrawing it
/// reverts them. Three platforms run the identical twelve cell fills at
/// [`VENUE`]: one with no correction (the baseline), one with a correction
/// installed before scoring, and one that installs then withdraws the
/// correction before scoring. The installed run's residuals are the baseline
/// minus the bias; the install-then-withdraw run's are the baseline again,
/// proving the withdrawal removed the correction from the live model. Both
/// install and withdraw are journaled, so the installed set the third run reads
/// is the left fold of its own log records.
///
/// This is the act the row was missing: before it the installation was a record
/// on a campaign result and the platform's paper fills were scored raw, so
/// "installed in the paper fill model" named the instant a window opened rather
/// than a correction the model applied.
///
/// Mutation A: delete the `raw - self.installed_fill_bias(..)` map in
/// `Platform::score_filled` — the installed run equals the baseline and the
/// "shifted by the bias" assertion fails. Mutation B: make the
/// `installed == false` arm of `InstalledFillBiases::apply` a no-op — the
/// install-then-withdraw run stays shifted and the "reverted" assertion fails.
#[test]
fn a_fill_bias_correction_installed_in_the_paper_model_shifts_the_scored_fills_and_a_withdrawal_reverts_them()
-> Result<()> {
    const BIAS: f64 = 10.0;
    let scored_errors = |install: bool, withdraw: bool| -> Result<Vec<f64>> {
        let mut platform = platform()?;
        let trader = StrategyId::new("fill-bias-trader");
        register_at_venue(platform.central_mut(), &trader, CELL, venue())?;
        walk_to(platform.central_mut(), &trader, GateStage::Pilot)?;
        if install {
            assert!(
                platform.install_fill_bias(VENUE, BIAS, "fill bias at XNYS", start())?,
                "premise: the correction installed"
            );
            assert_eq!(platform.installed_fill_bias(VENUE), Some(BIAS));
        }
        if withdraw {
            assert!(
                platform.withdraw_fill_bias(VENUE, start())?,
                "premise: the correction withdrew"
            );
            assert_eq!(
                platform.installed_fill_bias(VENUE),
                None,
                "the withdrawal left the correction in force"
            );
        }
        platform.observe(tape_before_the_fills(90.0));
        platform.observe(quiet_tape_of("obj-BBB"));
        let report = twelve_cell_fills(&StrategyId::new("fill-bias-source"), &venue());
        settle_and_score_cell_fills(&mut platform, report)?;
        let mut errors: Vec<f64> = platform
            .fill_scores()
            .iter()
            .filter_map(|score| score.trade_error_bps)
            .collect();
        errors.sort_by(f64::total_cmp);
        Ok(errors)
    };

    let baseline = scored_errors(false, false)?;
    assert_eq!(
        baseline.len(),
        12,
        "premise: the twelve paper fills were scored on the raw run"
    );

    let installed = scored_errors(true, false)?;
    assert_eq!(
        installed.len(),
        baseline.len(),
        "the installed correction changed how many fills scored"
    );
    for (corrected, raw) in installed.iter().zip(&baseline) {
        assert!(
            (corrected - (raw - BIAS)).abs() < 1e-9,
            "a paper fill was not scored under the installed correction: {corrected} is not \
             {raw} - {BIAS}"
        );
    }

    let reverted = scored_errors(true, true)?;
    assert_eq!(
        reverted, baseline,
        "the withdrawal did not revert the paper fills to the raw residual"
    );
    Ok(())
}

/// Mutation: `Divergence::exceeds_threshold` returning `true` — fails at
/// "an agreeing twin held the cell's strategy".
#[test]
fn a_twin_that_agrees_with_a_cell_venue_holds_no_strategy_trading_there() -> Result<()> {
    // The premise of the test above: the same twelve cell fills, scored on a
    // tape that agrees with the venue, hold nothing. Without it a hold raised
    // on any scored sample at a cell venue would pass the test above.
    let mut platform = platform()?;
    let dependent = StrategyId::new("cell-replay-dependent");
    register_at_venue(platform.central_mut(), &dependent, CELL, venue())?;
    walk_to(platform.central_mut(), &dependent, GateStage::Pilot)?;

    platform.observe(tape_before_the_fills(100.0));

    platform.observe(quiet_tape_of("obj-BBB"));
    let scoring = settle_and_score_cell_fills(
        &mut platform,
        twelve_cell_fills(&StrategyId::new("cell-replay-trader"), &venue()),
    )?;
    let errors: Vec<f64> = platform
        .fill_scores()
        .iter()
        .filter_map(|score| score.trade_error_bps)
        .collect();
    assert!(
        errors.len() >= qip_kernel::replay_divergence::REPLAY_DIVERGENCE_MIN_SAMPLE,
        "premise: fewer than a sample of cell fills carried an error: {errors:?}"
    );
    let mean = errors.iter().map(|error| error.abs()).sum::<f64>() / errors.len() as f64;
    assert!(
        mean < qip_kernel::replay_divergence::REPLAY_DIVERGENCE_THRESHOLD_BPS,
        "premise: the agreeing twin is past the threshold, mean {mean} bps"
    );
    assert!(
        platform.replay_divergence_holds().is_empty(),
        "an agreeing twin held the cell's strategy: {:?}",
        platform.replay_divergence_holds()
    );
    assert!(replay_divergence_records(&platform)?.is_empty());
    let granted = grant_pair(
        &mut platform,
        &dependent,
        scoring.saturating_add(Duration::from_hours(1)),
    )?;
    assert!(
        !granted
            .detail
            .as_deref()
            .is_some_and(|detail| detail.contains("diverged from the venue")),
        "an agreeing twin narrowed the grant: {:?}",
        granted.detail
    );
    Ok(())
}

// --- ADR 0154 decision 3: costs required, fill lowered by measurement ----------

/// [`arbitrage_policy`] with `costs` stated on every market, at a venue
/// stated simulated or not.
fn arbitrage_policy_with_costs(
    venues: &[&str],
    fill_probability: Option<Decimal>,
    simulated: bool,
) -> ArbitragePolicy {
    let mut policy = arbitrage_policy(venues);
    for terms in policy.venues.values_mut() {
        terms.simulated = simulated;
    }
    for market in &mut policy.markets {
        market.costs =
            fill_probability.map(|fill_probability| qip_contracts::policy::WhitelistedCosts {
                tax_duty_fraction: Decimal::ZERO,
                logistics_fraction: Decimal::ZERO,
                settlement_risk_fraction: Decimal::ZERO,
                fill_probability,
                borrow_rate_annual: Decimal::ZERO,
            });
    }
    policy
}

/// Ingest `sent` one-unit orders at [`VENUE`], the first `filled` of them
/// filled in full, as one report.
fn ingest_orders(
    plane: &mut CentralPlane,
    id: &StrategyId,
    prefix: &str,
    sent: usize,
    filled: usize,
) -> Result<()> {
    ingest_orders_at(plane, id, VENUE, prefix, sent, filled)
}

/// [`ingest_orders`] at a named venue.
fn ingest_orders_at(
    plane: &mut CentralPlane,
    id: &StrategyId,
    at: &str,
    prefix: &str,
    sent: usize,
    filled: usize,
) -> Result<()> {
    let mut orders = Vec::new();
    let mut fills = Vec::new();
    for n in 0..sent {
        let (order, fill) = strategy_order_and_fill(
            id,
            &format!("{prefix}-{n}"),
            qip_contracts::message::BookSide::Ask,
            dec!("1"),
            dec!("50"),
            start(),
        );
        let (mut order, mut fill) = (order, fill);
        order.venue = VenueId::new(at);
        fill.venue = VenueId::new(at);
        orders.push(order);
        if n < filled {
            fills.push(fill);
        }
    }
    let mut switch = qip_risk_engine::autonomy::AutonomyController::new();
    plane.ingest(
        &halt_gate(),
        CellReport::new(CELL, start())
            .with_orders(orders)
            .with_fills(fills),
        switch.kill_switch_mut(),
        start(),
    )?;
    Ok(())
}

/// Every conversion's fill probability in the whitelist issued to [`CELL`].
fn issued_fill_probabilities(plane: &CentralPlane) -> Result<Vec<Decimal>> {
    Ok(plane
        .cycle_whitelist_for(CELL, start())?
        .whitelist
        .conversions
        .iter()
        .filter_map(|conversion| conversion.costs.as_ref())
        .map(|costs| costs.fill_probability)
        .collect())
}

#[test]
fn a_measured_fill_rate_lowers_a_stated_fill_probability_and_never_raises_it() -> Result<()> {
    // The failure this prevents: an operator states 0.9 at a venue that
    // fills a quarter of what it is sent, and every cycle through it is
    // priced as near-certain for as long as nobody re-reads the policy.
    let id = strategy();
    let minimum = qip_kernel::central::plane::MIN_FILL_SAMPLE as usize;

    // Below the minimum sample the stated figure stands, however poor the
    // fills so far.
    let mut plane = plane_with_arbitrage(arbitrage_policy_with_costs(
        &[VENUE],
        Some(dec!("0.9")),
        true,
    ))?;
    register(&mut plane, &id, CELL)?;
    walk_to(&mut plane, &id, GateStage::Pilot)?;
    issue(&mut plane, &id, CELL, start())?;
    ingest_orders(&mut plane, &id, "few", minimum - 1, 0)?;
    assert_eq!(plane.measured_fill_bound(VENUE), None);
    assert_eq!(issued_fill_probabilities(&plane)?, vec![dec!("0.9"); 2]);

    // Past it, a quarter filled lowers 0.9 to the bound, on both of the
    // book's conversions, and the bound is below the observed rate.
    ingest_orders(&mut plane, &id, "many", 4 * minimum, minimum)?;
    let bound = plane
        .measured_fill_bound(VENUE)
        .ok_or_else(|| qip_core::Error::not_found("a bound past the minimum sample"))?;
    assert!(
        bound.is_positive() && bound < dec!("0.25"),
        "{minimum} of {} filled at all; the lower bound sits below that rate: {bound}",
        5 * minimum - 1
    );
    assert_eq!(issued_fill_probabilities(&plane)?, vec![bound; 2]);

    // A venue the policy does not name is never tallied, however many
    // orders a report says went there: the venue is a string off the wire,
    // and a map keyed by it would grow with whatever a cell sent.
    ingest_orders_at(&mut plane, &id, "XUNNAMED", "unnamed", 4 * minimum, 0)?;
    assert_eq!(plane.measured_fill_bound("XUNNAMED"), None);

    // And a venue that fills everything never raises a stated 0.1.
    let mut plane = plane_with_arbitrage(arbitrage_policy_with_costs(
        &[VENUE],
        Some(dec!("0.1")),
        true,
    ))?;
    register(&mut plane, &id, CELL)?;
    walk_to(&mut plane, &id, GateStage::Pilot)?;
    issue(&mut plane, &id, CELL, start())?;
    ingest_orders(&mut plane, &id, "all", 2 * minimum, 2 * minimum)?;
    let bound = plane
        .measured_fill_bound(VENUE)
        .ok_or_else(|| qip_core::Error::not_found("a bound past the minimum sample"))?;
    assert!(
        bound > dec!("0.1"),
        "premise: the venue measures well: {bound}"
    );
    assert_eq!(issued_fill_probabilities(&plane)?, vec![dec!("0.1"); 2]);
    Ok(())
}

#[test]
fn a_market_at_a_venue_not_stated_simulated_must_state_its_costs() -> Result<()> {
    // The failure this prevents: `costs: None` at a real venue, which the
    // cell prices as a certain and free fill.
    assert!(
        arbitrage_policy_with_costs(&[VENUE], None, true)
            .validate()
            .is_ok(),
        "premise: the simulator may leave its costs unstated"
    );
    assert!(
        arbitrage_policy_with_costs(&[VENUE], Some(dec!("0.9")), false)
            .validate()
            .is_ok(),
        "premise: a venue not simulated with its costs stated is accepted"
    );
    let refused = arbitrage_policy_with_costs(&[VENUE], None, false)
        .validate()
        .expect_err("no costs at a venue not stated simulated must be refused");
    assert!(
        refused.message().contains("states no costs"),
        "{}",
        refused.message()
    );
    // And it is the restrictive reading when the field is absent from the
    // operator's file.
    let venue: WhitelistedVenue =
        serde_json::from_str(r#"{"class":"Exchange","taker_cost":"0.0005"}"#)
            .map_err(|error| qip_core::Error::invalid(error.to_string()))?;
    assert!(!venue.simulated);
    Ok(())
}

/// R12-CAPITAL-4085 (ADR 0229): every one of the ten named agents submits a
/// plan on every allocation, and the plane records all ten before the plan it
/// acts on is chosen. With no figure handed over, the plan acted on is the
/// allocator's; given a survival budget below the line, the line is
/// narrowed to it and names the survival agent.
///
/// Mutation: make `society::settle` keep the larger of the two figures
/// instead of the smaller, and the narrowed line stays at the allocator's.
#[test]
fn every_capital_agent_plan_is_recorded_before_the_choice_and_only_narrows_the_allocators_line()
-> Result<()> {
    use qip_capital::society::{CapitalAgent, Proposal, SocietyInputs};
    let mut plane = plane()?;
    let id = strategy();
    register(&mut plane, &id, CELL)?;
    walk_to(&mut plane, &id, GateStage::Pilot)?;

    let baseline = plane.allocate(0.0, start())?;
    let line = baseline
        .allocations
        .iter()
        .find(|allocation| allocation.strategy == id)
        .map(|allocation| allocation.notional)
        .expect("premise: the piloted strategy holds an allocation line");
    assert!(line.is_positive(), "premise: the line is sized");
    let recorded = plane.society();
    assert_eq!(
        recorded.iter().map(|plan| plan.agent).collect::<Vec<_>>(),
        CapitalAgent::ALL.to_vec(),
        "all ten agents' plans are recorded, in order"
    );
    assert!(
        recorded.iter().any(|plan| plan.agent == CapitalAgent::TaxAware
            && matches!(&plan.proposal, Proposal::Abstain { missing } if missing.contains("holding-period test"))),
        "the tax-aware agent abstains naming its missing input"
    );

    let half = line
        .checked_div(qip_core::Decimal::from_int(2))
        .expect("halvable");
    plane.set_society_inputs(SocietyInputs {
        survival_budget: Some(half),
        ..SocietyInputs::default()
    });
    let narrowed = plane.allocate(0.0, start())?;
    let narrowed_line = narrowed
        .allocations
        .iter()
        .find(|allocation| allocation.strategy == id)
        .expect("the line is still there");
    assert_eq!(
        narrowed_line.notional, half,
        "the survival agent's line was not acted on"
    );
    assert!(
        narrowed_line
            .binding_constraints
            .iter()
            .any(|constraint| constraint == "capital-society:survival"),
        "{:?}",
        narrowed_line.binding_constraints
    );
    assert!(
        narrowed.allocated() <= baseline.allocated(),
        "an agent widened the plan"
    );
    Ok(())
}

#[test]
fn competing_proposals_never_sum_past_the_grant() -> Result<()> {
    // R12-CAPITAL-9047 (ADR 0230): liquidity, collateral and funding claims
    // each sized against a cell's share, beside the plan's own allocation
    // line, together ask for more than the share. Settled independently
    // they over-commit it; the coordinator settles them in waterfall order
    // and cuts from the bottom, so what is granted sums to the share and
    // never past it, and the allocation line is the one cut.
    use qip_capital::coordinator::{CapitalProposal, Claim, granted_total};
    let mut plane = plane()?;
    let id = strategy();
    register(&mut plane, &id, CELL)?;
    walk_to(&mut plane, &id, GateStage::Pilot)?;
    let envelope = issue(&mut plane, &id, CELL, start())?.envelope().clone();
    let share = plane.allocate(0.0, start())?.for_cell(CELL);
    assert!(
        share.is_positive(),
        "the premise: the plan allocates to the cell"
    );
    let membership =
        qip_kernel::central::RegionMembership::parse(&format!("europe-west2={share}:{CELL}"))?;
    // A quarter each, so the three claims fit the share exactly with room
    // left and only the allocation line can overflow it; a third each would
    // round past the share and cut a funding claim on rounding alone.
    let quarter = |amount: Decimal| {
        amount
            .checked_div(Decimal::from(4_i64))
            .expect("a quarter of a positive share")
    };
    let claims = vec![
        CapitalProposal {
            claim: Claim::Funding,
            source: "funding-plan".to_string(),
            amount: quarter(share),
        },
        CapitalProposal {
            claim: Claim::Liquidity,
            source: "liquidity-ladder".to_string(),
            amount: quarter(share),
        },
        CapitalProposal {
            claim: Claim::Collateral,
            source: "collateral-graph".to_string(),
            amount: quarter(share),
        },
    ];
    let asked = claims.iter().fold(share, |sum, claim| sum + claim.amount);
    assert!(
        asked > share,
        "the premise: the claims and the allocation line together ask for {asked}, past the \
         share of {share}"
    );
    plane.set_coordinator_claims(BTreeMap::from([(CELL.to_string(), claims)]))?;

    let manifests = plane.grant_manifests([CELL], &membership, 0.0, start());
    assert!(
        matches!(
            manifests.for_cell(CELL),
            Some(qip_kernel::central::ManifestDecision::Ship(_))
        ),
        "the premise: the cell was shipped its share"
    );
    let settled = match plane.coordination().get(CELL) {
        Some(Ok(settled)) => settled.clone(),
        other => panic!("the cell's claims were not settled: {other:?}"),
    };
    assert_eq!(settled.len(), 4, "every claim is settled, none dropped");
    let granted = granted_total(&settled);
    assert!(
        granted <= share,
        "the coordinator granted {granted} against a share of {share}"
    );
    let order: Vec<Claim> = settled.iter().map(|line| line.proposal.claim).collect();
    assert_eq!(
        order,
        [
            Claim::Liquidity,
            Claim::Collateral,
            Claim::Funding,
            Claim::Allocation
        ],
        "claims are settled in the survival waterfall's order"
    );
    for line in &settled[..3] {
        assert!(
            !line.cut(),
            "{} was cut ahead of the allocation line",
            line.proposal.source
        );
    }
    assert!(
        settled[3].cut(),
        "the allocation line, last in the waterfall, is the one cut"
    );

    // A cell the partition withheld has no share, so every claim on it is
    // cut to nothing rather than paid from a share it was not given.
    let short = qip_kernel::central::RegionMembership::parse(&format!(
        "europe-west2={}:{CELL}",
        share - Decimal::ONE
    ))?;
    plane.grant_manifests([CELL], &short, 0.0, start());
    match plane.coordination().get(CELL) {
        Some(Ok(settled)) => assert_eq!(granted_total(settled), Decimal::ZERO),
        other => panic!("the withheld cell's claims were not settled: {other:?}"),
    }

    // The grant ledger, not the plan: once the cell's envelope has expired
    // its manifest names no live grant, so there is nothing to pay any claim
    // from even though the plan still gives the cell a share. An
    // independent review found the coordinator settling against the plan's
    // figure here, granting capital no envelope stood behind.
    let later = envelope.expires_at();
    let manifests = plane.grant_manifests([CELL], &membership, 0.0, later);
    let shipped = match manifests.for_cell(CELL) {
        Some(qip_kernel::central::ManifestDecision::Ship(shipped)) => shipped.clone(),
        other => panic!("the cell was not shipped a share after its grant expired: {other:?}"),
    };
    assert!(
        shipped.amount().is_positive() && shipped.named_gross() == Decimal::ZERO,
        "the premise: the plan still shares {} with the cell and its manifest names {} of live \
         grants",
        shipped.amount(),
        shipped.named_gross()
    );
    match plane.coordination().get(CELL) {
        Some(Ok(settled)) => assert_eq!(
            granted_total(settled),
            Decimal::ZERO,
            "claims were paid from a share no live grant stands behind"
        ),
        other => panic!("the expired cell's claims were not settled: {other:?}"),
    }
    Ok(())
}

/// One cell, one pilot strategy with a live grant, and the membership that
/// gives its region exactly the plan's share of it. Returns the share too.
fn one_granted_cell(
    plane: &mut CentralPlane,
) -> Result<(qip_kernel::central::RegionMembership, Decimal)> {
    let id = strategy();
    register(plane, &id, CELL)?;
    walk_to(plane, &id, GateStage::Pilot)?;
    issue(plane, &id, CELL, start())?;
    let share = plane.allocate(0.0, start())?.for_cell(CELL);
    assert!(
        share.is_positive(),
        "the premise: the plan allocates to the cell"
    );
    let membership =
        qip_kernel::central::RegionMembership::parse(&format!("europe-west2={share}:{CELL}"))?;
    Ok((membership, share))
}

#[test]
fn a_declared_reserve_floor_narrows_the_manifest_the_cell_is_shipped() -> Result<()> {
    // R12-CAPITAL-9047 (ADR 0230): the liquidity floor is the coordinator's
    // first claim, and what ships reads the settlement. A grant that no
    // longer fits in what the floor left is not named, so the cell cannot
    // size against liquidity the treasury declared must stay uncommitted.
    use qip_capital::coordinator::Claim;
    let mut plane = plane()?;
    let (membership, _share) = one_granted_cell(&mut plane)?;
    let shipped = |manifests: &qip_kernel::central::GrantManifests| match manifests.for_cell(CELL) {
        Some(qip_kernel::central::ManifestDecision::Ship(share)) => share.clone(),
        other => panic!("the cell was not shipped a share: {other:?}"),
    };

    // No floor declared: nothing is claimed and the manifest names the grant.
    let open = shipped(&plane.grant_manifests([CELL], &membership, 0.0, start()));
    assert_eq!(
        open.live_grants().len(),
        1,
        "the premise: one live grant is named"
    );
    let gross = open.named_gross();
    assert!(gross.is_positive());
    match plane.coordination().get(CELL) {
        Some(Ok(settled)) => assert!(
            settled
                .iter()
                .all(|line| line.proposal.claim != Claim::Liquidity),
            "an undeclared floor claimed liquidity"
        ),
        other => panic!("not settled: {other:?}"),
    }

    // A floor of the whole gross leaves nothing: no grant is named.
    plane.set_reserve_floor(Some(gross))?;
    let held = shipped(&plane.grant_manifests([CELL], &membership, 0.0, start()));
    assert!(
        held.live_grants().is_empty(),
        "a grant was named past the floor"
    );
    assert_eq!(held.named_gross(), Decimal::ZERO);
    match plane.coordination().get(CELL) {
        Some(Ok(settled)) => {
            let liquidity = settled
                .iter()
                .find(|line| line.proposal.claim == Claim::Liquidity)
                .expect("the floor was claimed as liquidity");
            assert_eq!(
                liquidity.granted, gross,
                "the floor was paid first, in full"
            );
        }
        other => panic!("not settled: {other:?}"),
    }

    // A floor of zero claims nothing and narrows nothing.
    plane.set_reserve_floor(Some(Decimal::ZERO))?;
    let zero = shipped(&plane.grant_manifests([CELL], &membership, 0.0, start()));
    assert_eq!(zero.live_grants(), open.live_grants());

    // A negative floor is refused and the last good one stands.
    plane.set_reserve_floor(Some(gross))?;
    assert!(
        plane
            .set_reserve_floor(Some(Decimal::ZERO - Decimal::ONE))
            .is_err()
    );
    let still = shipped(&plane.grant_manifests([CELL], &membership, 0.0, start()));
    assert!(
        still.live_grants().is_empty(),
        "a refused floor replaced the good one"
    );
    Ok(())
}

#[test]
fn the_treasurys_declared_floor_reaches_the_manifest_through_the_platform() -> Result<()> {
    // The production caller: `Platform::issue_region_shares`, which
    // `qip_api::mesh` drives, reads the treasury's floor itself. The test
    // hands the plane no floor; only the platform's declaration can narrow.
    let mut platform = platform()?;
    let id = strategy();
    register(platform.central_mut(), &id, CELL)?;
    walk_to(platform.central_mut(), &id, GateStage::Pilot)?;
    issue(platform.central_mut(), &id, CELL, start())?;
    let share = platform
        .central_mut()
        .allocate(0.0, start())?
        .for_cell(CELL);
    let membership =
        qip_kernel::central::RegionMembership::parse(&format!("europe-west2={share}:{CELL}"))?;
    let named = |platform: &mut Platform| match platform
        .issue_region_shares([CELL], &membership, start())
        .for_cell(CELL)
    {
        Some(qip_kernel::central::ManifestDecision::Ship(share)) => share.live_grants().len(),
        other => panic!("the cell was not shipped a share: {other:?}"),
    };
    assert_eq!(
        named(&mut platform),
        1,
        "the premise: an undeclared treasury names the grant"
    );
    platform.declare_treasury(qip_kernel::treasury::TreasuryDeclaration {
        reserve_floor: Some(share),
        ..qip_kernel::treasury::TreasuryDeclaration::default()
    })?;
    assert_eq!(
        named(&mut platform),
        0,
        "the declared floor did not reach the manifest"
    );
    Ok(())
}

#[test]
fn funding_and_collateral_claims_are_paid_in_waterfall_order_and_narrow_the_manifest() -> Result<()>
{
    // R12-CAPITAL-9047, decision 33.363: the treasury's unfunded requirement
    // and the collateral calls' shortfall are claimed from the shipped shares
    // beside the reserve floor. Each is paid, in the survival waterfall's
    // order, from the grant before the allocation line, and what the cell is
    // shipped reads the remainder.
    use qip_capital::coordinator::Claim;
    let mut plane = plane()?;
    let (membership, _share) = one_granted_cell(&mut plane)?;
    let shipped = |manifests: &qip_kernel::central::GrantManifests| match manifests.for_cell(CELL) {
        Some(qip_kernel::central::ManifestDecision::Ship(share)) => share.clone(),
        other => panic!("the cell was not shipped a share: {other:?}"),
    };
    let open = shipped(&plane.grant_manifests([CELL], &membership, 0.0, start()));
    let gross = open.named_gross();
    assert_eq!(open.live_grants().len(), 1, "premise: the grant is named");

    // A collateral shortfall of a quarter and a funding requirement of an
    // eighth (different, so a swapped source is seen) leave five eighths:
    // the single grant no longer fits, so it is dropped.
    let quarter = gross.checked_div(Decimal::from(4_i64)).expect("a quarter");
    let eighth = gross.checked_div(Decimal::from(8_i64)).expect("an eighth");
    plane.set_collateral_shortfall(Some(quarter))?;
    plane.set_funding_requirement(Some(eighth))?;
    let narrowed = shipped(&plane.grant_manifests([CELL], &membership, 0.0, start()));
    assert!(
        narrowed.live_grants().is_empty(),
        "the grant was named past two claims"
    );
    let settled = match plane.coordination().get(CELL) {
        Some(Ok(settled)) => settled.clone(),
        other => panic!("not settled: {other:?}"),
    };
    let order: Vec<Claim> = settled.iter().map(|line| line.proposal.claim).collect();
    assert_eq!(
        order,
        [Claim::Collateral, Claim::Funding, Claim::Allocation]
    );
    assert!(
        settled[..2].iter().all(|line| !line.cut()),
        "a claim was cut ahead of allocation"
    );
    assert_eq!(settled[0].granted, quarter);
    assert_eq!(settled[1].granted, eighth);

    // Withdrawn, they claim nothing, and zero claims nothing either.
    plane.set_collateral_shortfall(None)?;
    plane.set_funding_requirement(Some(Decimal::ZERO))?;
    let clear = shipped(&plane.grant_manifests([CELL], &membership, 0.0, start()));
    assert_eq!(clear.live_grants(), open.live_grants());

    // A negative figure is refused and the last good one stands.
    plane.set_funding_requirement(Some(gross))?;
    assert!(
        plane
            .set_funding_requirement(Some(Decimal::ZERO - Decimal::ONE))
            .is_err()
    );
    assert!(
        plane
            .set_collateral_shortfall(Some(Decimal::ZERO - Decimal::ONE))
            .is_err()
    );
    let held = shipped(&plane.grant_manifests([CELL], &membership, 0.0, start()));
    assert!(
        held.live_grants().is_empty(),
        "a refused figure replaced the good one"
    );
    Ok(())
}

// --- R12-MODEL-1198: the tick/microstructure model LEARN updates ---------

fn platform_under_the_misfit_cap_at(path: Option<&std::path::Path>) -> Result<Platform> {
    let shipped = LimitSet::conservative_default()
        .limits
        .into_iter()
        .find(|limit| limit.name == "twin-misfit-venue-gross")
        .expect("the shipped set carries the misfit-venue cap");
    let mut config = PlatformConfig::default().with_initial_equity(dec!("1000000"));
    if let Some(path) = path {
        config = config.with_event_log_file(path);
    }
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let mut platform = Platform::new(
        config,
        context,
        Telemetry::silent(),
        universe(),
        LimitSet::new("misfit-only").with(shipped),
    )?;
    // R12-RISK-4096: an order on an instrument nothing has priced is refused,
    // so each listed instrument has observed its catalogue price as a close.
    platform.observe_listed_closes(start());
    Ok(platform)
}

fn slippage_delta(
    id: &str,
    venue: &VenueId,
    ends: Timestamp,
    observed: i64,
) -> qip_contracts::microstructure_delta::MicrostructureDeltaFields {
    qip_contracts::microstructure_delta::MicrostructureDeltaFields {
        schema_version: 1,
        delta_id: id.to_string(),
        cell: CELL.to_string(),
        venue: venue.clone(),
        model_version: "twin-fill-v1".to_string(),
        window_start: ends.saturating_sub(Duration::from_days(1)),
        window_end: ends,
        residuals: vec![qip_contracts::microstructure_delta::Residual {
            kind: qip_contracts::microstructure_delta::ResidualKind::Slippage,
            instrument: "AAA".to_string(),
            modelled: dec!("5"),
            observed: Decimal::from_int(observed),
            samples: qip_kernel::replay_divergence::REPLAY_DIVERGENCE_MIN_SAMPLE as u64,
        }],
    }
}

/// Four buys of 70,000 at the desk venue: the fourth takes its gross past a
/// quarter of a million of equity, which the misfit cap refuses only where
/// the venue is charged to the misfit axis.
fn four_buys(platform: &mut Platform, at: Timestamp) -> Result<()> {
    for n in 0..4 {
        let order = platform.order_from(
            ObjectId::from_string("obj-AAA"),
            qip_execution_engine::order::Side::Buy,
            dec!("700"),
            dec!("100"),
            &format!("prop-micro-{n}"),
            vec![format!("hyp-prop-micro-{n}")],
            at,
        );
        platform.submit_order(order, at)?;
    }
    Ok(())
}

fn microstructure_folds(platform: &Platform) -> Result<usize> {
    let mut folds = 0;
    for event in platform.event_log().events() {
        if event.lineage.producer == qip_kernel::microstructure_model::MICROSTRUCTURE_MODEL_ORIGIN {
            qip_streaming::envelope::StreamEnvelope::from_frame(event)?
                .decode::<qip_kernel::microstructure_model::MicrostructureFold>()?;
            folds += 1;
        }
    }
    Ok(folds)
}

/// Mutation: delete the `learn_microstructure` call from `stage_learn` —
/// fails at "LEARN did not fold"; make `venue_misfit` read only
/// `twin_misfit` — fails at "the model's misfit did not charge the venue".
#[test]
fn a_concluded_delta_updates_the_microstructure_model_in_learn_and_narrows_its_venue() -> Result<()>
{
    let mut platform = platform_under_the_misfit_cap_at(None)?;
    let desk = VenueId::new(platform.desk_venue());
    register_at_venue(
        platform.central_mut(),
        &StrategyId::new("micro-a"),
        CELL,
        desk.clone(),
    )?;
    let concluded = start().saturating_add(Duration::from_hours(1));
    assert!(platform.admit_microstructure_delta(slippage_delta("delta-1", &desk, concluded, 155))?);
    assert!(
        platform
            .microstructure_model()
            .venue(desk.as_str())
            .is_none(),
        "premise: admission alone updates no model; LEARN does"
    );
    assert!(
        !platform.venue_misfit(desk.as_str()),
        "premise: no misfit before LEARN"
    );

    let learned = concluded.saturating_add(Duration::from_mins(5));
    let report = platform.run_cycle(learned);
    let slippage = platform
        .microstructure_model()
        .venue(desk.as_str())
        .and_then(|venue| venue.slippage.clone())
        .expect("LEARN did not fold the concluded delta into the model");
    assert_eq!(slippage.error, dec!("150"));
    assert_eq!(slippage.deltas, 1);
    assert_eq!(
        microstructure_folds(&platform)?,
        1,
        "the fold is not on the log"
    );
    assert!(
        report
            .summarise()
            .contains("microstructure model: 1 delta(s) folded"),
        "the fold is not in LEARN's detail:\n{}",
        report.summarise()
    );
    assert!(
        !platform.twin_misfit(desk.as_str()),
        "premise: the twin itself is not misfit, so the narrowing is the model's"
    );
    assert!(
        platform.venue_misfit(desk.as_str()),
        "the model's misfit did not charge the venue to the misfit cap"
    );

    // A second cycle folds nothing again: a delta counts once.
    platform.run_cycle(learned.saturating_add(Duration::from_mins(5)));
    assert_eq!(
        microstructure_folds(&platform)?,
        1,
        "the same delta was folded twice"
    );

    let error = four_buys(
        &mut platform,
        learned.saturating_add(Duration::from_mins(10)),
    )
    .expect_err("the fourth buy was admitted at a venue the model says is misfit");
    assert!(
        error.message().contains("twin-misfit-venue-gross"),
        "refused for another reason: {}",
        error.message()
    );
    Ok(())
}

/// Mutation: `misfit` returning `Some` for any held estimate — fails at
/// "a delta inside the threshold narrowed the venue".
#[test]
fn a_delta_inside_the_threshold_is_folded_and_narrows_nothing() -> Result<()> {
    let mut platform = platform_under_the_misfit_cap_at(None)?;
    let desk = VenueId::new(platform.desk_venue());
    register_at_venue(
        platform.central_mut(),
        &StrategyId::new("micro-a"),
        CELL,
        desk.clone(),
    )?;
    let concluded = start().saturating_add(Duration::from_hours(1));
    assert!(platform.admit_microstructure_delta(slippage_delta("delta-1", &desk, concluded, 25))?);
    let learned = concluded.saturating_add(Duration::from_mins(5));
    platform.run_cycle(learned);
    assert_eq!(
        platform
            .microstructure_model()
            .venue(desk.as_str())
            .and_then(|venue| venue.slippage.as_ref().map(|e| e.error)),
        Some(dec!("20")),
        "premise: the delta was folded"
    );
    assert!(
        !platform.venue_misfit(desk.as_str()),
        "a delta inside the threshold narrowed the venue"
    );
    four_buys(
        &mut platform,
        learned.saturating_add(Duration::from_mins(10)),
    )
    .map_err(|error| {
        qip_core::error::Error::invalid(format!(
            "a delta inside the threshold narrowed the venue: {}",
            error.message()
        ))
    })
}

/// Mutation: make `microstructure_model::resume` return the default model —
/// fails at "the restarted platform lost the model".
#[test]
fn the_microstructure_model_is_rebuilt_from_the_log_on_a_restart() -> Result<()> {
    let directory = std::env::temp_dir().join(format!(
        "qip-kernel-microstructure-{}-{}",
        std::process::id(),
        start().as_nanos()
    ));
    let _ = std::fs::remove_dir_all(&directory);
    let path = directory.join("events.jsonl");
    let concluded = start().saturating_add(Duration::from_hours(1));
    let learned = concluded.saturating_add(Duration::from_mins(5));
    let before = {
        let mut platform = platform_under_the_misfit_cap_at(Some(&path))?;
        let desk = VenueId::new(platform.desk_venue());
        register_at_venue(
            platform.central_mut(),
            &StrategyId::new("micro-a"),
            CELL,
            desk.clone(),
        )?;
        assert!(
            platform
                .admit_microstructure_delta(slippage_delta("delta-1", &desk, concluded, 155))?
        );
        platform.run_cycle(learned);
        let later = concluded.saturating_add(Duration::from_hours(1));
        assert!(platform.admit_microstructure_delta(slippage_delta("delta-2", &desk, later, 5))?);
        platform.run_cycle(later.saturating_add(Duration::from_mins(5)));
        let model = platform.microstructure_model().clone();
        assert_eq!(
            model
                .venue(desk.as_str())
                .and_then(|v| v.slippage.as_ref().map(|e| e.error)),
            Some(dec!("120")),
            "premise: two deltas folded, the second a fifth of the way toward zero"
        );
        model
    };
    let mut restarted = platform_under_the_misfit_cap_at(Some(&path))?;
    assert_eq!(
        restarted.microstructure_model(),
        &before,
        "the restarted platform lost the model"
    );
    let desk = VenueId::new(restarted.desk_venue());
    assert!(
        restarted.venue_misfit(desk.as_str()),
        "the resumed model narrows nothing"
    );
    // The same delta re-sent after the restart is not folded a second time.
    register_at_venue(
        restarted.central_mut(),
        &StrategyId::new("micro-a"),
        CELL,
        desk.clone(),
    )?;
    let later = concluded.saturating_add(Duration::from_hours(1));
    assert!(restarted.admit_microstructure_delta(slippage_delta("delta-2", &desk, later, 5))?);
    restarted.run_cycle(later.saturating_add(Duration::from_hours(1)));
    assert_eq!(
        restarted.microstructure_model(),
        &before,
        "a re-sent delta was folded again"
    );
    let _ = std::fs::remove_dir_all(&directory);
    Ok(())
}

/// R12-MODEL-1198: a concluded microstructure delta a cell carries on its
/// report reaches the centre and the next LEARN folds it into the
/// tick/microstructure model. No registered strategy trades at the desk's
/// venue in this fixture, so the admission also proves the desk's own venue
/// is configured even with an empty factory (the deep brain's campaigns
/// conclude on the desk venue's scored fills while its foundry registers at
/// XSIM).
///
/// Mutations: remove the carried-delta admission loop in
/// `Platform::ingest_cell_report` — the delta never reaches the platform and
/// the fold assertion fails; remove the desk-venue arm in
/// `Platform::admit_microstructure_delta` — admission refuses the desk venue
/// and the same assertion fails.
#[test]
fn a_cell_report_carries_a_concluded_microstructure_delta_to_the_centre_and_learn_folds_it()
-> Result<()> {
    let mut platform = platform_under_the_misfit_cap_at(None)?;
    let desk = VenueId::new(platform.desk_venue());
    assert_eq!(
        platform.central().factory().candidates().count(),
        0,
        "premise: no registered strategy trades at the desk's venue"
    );
    let concluded = start().saturating_add(Duration::from_hours(1));
    let delta = qip_contracts::microstructure_delta::MicrostructureDelta::new(slippage_delta(
        "delta-reported",
        &desk,
        concluded,
        155,
    ))?;
    platform.ingest_cell_report(
        CellReport::new(CELL, start()).with_microstructure_deltas(vec![delta]),
        start(),
    )?;
    assert!(
        platform.microstructure_delta(desk.as_str(), CELL).is_some(),
        "the delta the report carried did not reach the platform"
    );
    assert!(
        platform
            .microstructure_model()
            .venue(desk.as_str())
            .is_none(),
        "premise: admission alone updates no model; LEARN does"
    );
    let learned = concluded.saturating_add(Duration::from_mins(5));
    platform.run_cycle(learned);
    let slippage = platform
        .microstructure_model()
        .venue(desk.as_str())
        .and_then(|venue| venue.slippage.clone())
        .expect("LEARN did not fold the reported delta into the model");
    assert_eq!(slippage.error, dec!("150"));
    assert_eq!(slippage.deltas, 1);
    Ok(())
}

/// R12-MODEL-1198: a carried delta the platform refuses is a capture problem
/// on the record and not a lost report; and a report carrying a delta that
/// names another cell is refused whole, so one cell cannot submit a delta
/// under another cell's name.
///
/// Mutations: drop the venue check in `admit_microstructure_delta` (the
/// stray delta is admitted and the assertion fires); remove the
/// `delta.cell != report.cell` refusal in `CentralPlane::ingest` (the
/// wrong-cell report is accepted and the assertion fires).
#[test]
fn a_refused_carried_delta_is_a_problem_and_a_delta_naming_another_cell_refuses_its_report()
-> Result<()> {
    let mut platform = platform()?;
    let concluded = start().saturating_add(Duration::from_hours(1));
    let stray = qip_contracts::microstructure_delta::MicrostructureDelta::new(slippage_delta(
        "delta-stray",
        &VenueId::new("XNOWHERE"),
        concluded,
        155,
    ))?;
    platform.ingest_cell_report(
        CellReport::new(CELL, start()).with_microstructure_deltas(vec![stray]),
        start(),
    )?;
    assert!(
        platform.microstructure_delta("XNOWHERE", CELL).is_none(),
        "a delta for an unconfigured venue was admitted"
    );
    let report = platform.run_cycle(concluded.saturating_add(Duration::from_mins(5)));
    assert!(
        report.problems().iter().any(|(_, problem)| {
            problem.contains("delta-stray")
                && problem.contains("carried by the report and not admitted")
        }),
        "the refused delta was swallowed: {:?}",
        report.problems()
    );

    let mut other = platform_under_the_misfit_cap_at(None)?;
    let desk = VenueId::new(other.desk_venue());
    let mut fields = slippage_delta("delta-other", &desk, concluded, 155);
    fields.cell = "cell-other".to_string();
    let foreign = qip_contracts::microstructure_delta::MicrostructureDelta::new(fields)?;
    let error = other
        .ingest_cell_report(
            CellReport::new(CELL, start()).with_microstructure_deltas(vec![foreign]),
            start(),
        )
        .expect_err("a report carrying another cell's delta was accepted");
    assert!(
        error.message().contains("naming cell cell-other"),
        "refused for another reason: {}",
        error.message()
    );
    assert!(
        other.microstructure_delta(desk.as_str(), CELL).is_none(),
        "the wrong-cell delta was admitted"
    );
    Ok(())
}

/// R12-CAPITAL-10122: a wider forecast disagreement emits a smaller grant, a
/// spread outside [0, 1] is refused rather than clamped, and no disagreement
/// leaves the allocator's line alone.
///
/// Mutation: replace `1 - spread` with `1 + spread` in
/// `society::narrow_for_disagreement` (or drop the call in `allocate`) and the
/// narrower line is not smaller than the wider's.
#[test]
fn wider_forecast_disagreement_reduces_the_emitted_grant() -> Result<()> {
    let mut plane = plane()?;
    let id = strategy();
    register(&mut plane, &id, CELL)?;
    walk_to(&mut plane, &id, GateStage::Pilot)?;
    let line = |plane: &mut CentralPlane| -> Result<qip_core::Decimal> {
        Ok(plane
            .allocate(0.0, start())?
            .allocations
            .iter()
            .find(|a| a.strategy == id)
            .map(|a| a.notional)
            .expect("premise: the piloted strategy holds a line"))
    };
    let agreed = line(&mut plane)?;
    assert!(agreed.is_positive(), "premise: the line is sized");

    plane.set_forecast_spread(Some(qip_core::Decimal::ZERO))?;
    assert_eq!(line(&mut plane)?, agreed, "no disagreement narrows nothing");

    let quarter = qip_core::Decimal::from_raw(250_000_000);
    let half = qip_core::Decimal::from_raw(500_000_000);
    plane.set_forecast_spread(Some(quarter))?;
    let narrow = line(&mut plane)?;
    plane.set_forecast_spread(Some(half))?;
    let wide = line(&mut plane)?;
    assert!(narrow < agreed, "a quarter spread did not narrow the grant");
    assert!(
        wide < narrow,
        "a wider spread did not narrow the grant further"
    );

    let refused = plane.set_forecast_spread(Some(qip_core::Decimal::from_raw(1_500_000_000)));
    assert!(refused.is_err(), "a spread above one was admitted");
    assert_eq!(
        line(&mut plane)?,
        wide,
        "a refused spread replaced the good one"
    );

    plane.set_forecast_spread(None)?;
    assert_eq!(
        line(&mut plane)?,
        agreed,
        "withdrawing the reading restores the line"
    );
    Ok(())
}

/// R12-CAPITAL-3020: the plane records what the last allocation granted beside
/// the allocator's own total, so the desk can report what narrowing took off.
///
/// Mutation: record `plan.allocated()` for `granted_total` in
/// `CentralPlane::allocate` and the narrowed total equals the allocator's.
#[test]
fn the_plane_records_the_grant_beside_the_allocators_total() -> Result<()> {
    let mut plane = plane()?;
    let id = strategy();
    register(&mut plane, &id, CELL)?;
    walk_to(&mut plane, &id, GateStage::Pilot)?;
    assert!(
        plane.last_grants().is_none(),
        "premise: nothing allocated yet"
    );
    plane.allocate(0.0, start())?;
    let open = plane.last_grants().expect("an allocation ran");
    assert_eq!(open.allocator_total, open.granted_total);
    assert!(
        open.granted_total.is_positive(),
        "premise: a grant was made"
    );

    plane.set_forecast_spread(Some(qip_core::Decimal::from_raw(500_000_000)))?;
    plane.allocate(0.0, start())?;
    let narrowed = plane.last_grants().expect("an allocation ran");
    assert_eq!(narrowed.allocator_total, open.allocator_total);
    assert!(narrowed.granted_total < narrowed.allocator_total);
    assert_eq!(
        narrowed
            .by_cell
            .values()
            .copied()
            .sum::<qip_core::Decimal>(),
        narrowed.granted_total,
        "the per-cell grants do not sum to the granted total"
    );
    Ok(())
}

/// R12-GOV-6120, ADR 0155 section 6 step one: a plane configured with an
/// authority block states it on the envelope it signs, and the approval
/// chain's own record carries the same block — the payload comparison inside
/// `issue_narrowed` passed, so the claim is covered by both signatures. An
/// unconfigured plane states none, so nothing arms by accident.
#[test]
fn a_plane_configured_with_an_authority_block_states_it_on_the_grant_it_issues() -> Result<()> {
    use qip_contracts::capital::AuthorityBounds;
    let id = strategy();

    let mut plain = plane()?;
    register(&mut plain, &id, CELL)?;
    walk_to(&mut plain, &id, GateStage::Pilot)?;
    let unstated = issue(&mut plain, &id, CELL, start())?;
    assert!(
        unstated.envelope().bounds().is_none(),
        "premise: an unconfigured plane states no block"
    );

    let mut stating = plane()?;
    let leverage = unstated
        .envelope()
        .exposure()
        .map(|e| e.max_leverage)
        .ok_or_else(|| qip_core::Error::not_found("the exposure bounds"))?;
    let bounds = AuthorityBounds::new(
        leverage,
        vec!["equity".to_string()],
        vec!["agency".to_string()],
    )?;
    stating.set_authority_bounds(Some(bounds.clone()));
    register(&mut stating, &id, CELL)?;
    walk_to(&mut stating, &id, GateStage::Pilot)?;
    let stated = issue(&mut stating, &id, CELL, start())?;
    assert_eq!(stated.envelope().bounds(), Some(&bounds));
    assert_eq!(stated.approved().envelope().bounds(), Some(&bounds));
    Ok(())
}

/// A gate minted by hand for a test that drives the central plane directly.
/// Production obtains it from `Platform::determine_book_decision`; a test of
/// the plane is not a path an order takes (R12-RISK-3022).
fn halt_gate() -> qip_risk::gate::DeterministicGate {
    qip_risk::gate::DeterministicGate::minted_by_router_determination("test: reconciliation halt")
}

/// R12-CAPITAL-3020, ADR 0092: the desk's compounding fact is the trailing
/// realised growth of granted capital over the declared window of sessions,
/// read from the central plane's own realised calendar into the desk's risk
/// view at REASON — and absent until the window is held, never a zero.
///
/// The failure this prevents is the one the register recorded: a Capital
/// Brain scope naming compounding with no compounding fact anywhere, so the
/// desk could not see whether granted capital was growing.
#[test]
fn reason_reads_the_trailing_realised_compounding_rate_into_the_desk_once_its_window_is_held()
-> Result<()> {
    use qip_kernel::platform::COMPOUNDING_WINDOW_SESSIONS;

    // A platform whose one strategy held a grant and realised a little under
    // one per cent of it on each of `sessions` consecutive days.
    let with_sessions = |sessions: i64| -> Result<Platform> {
        let (context, _clock) = Context::deterministic(start(), PlatformConfig::default().seed);
        let mut platform = Platform::new(
            PlatformConfig::default(),
            context,
            Telemetry::silent(),
            universe(),
            limits(),
        )?;
        let id = StrategyId::new("compounding-alpha");
        register(platform.central_mut(), &id, CELL)?;
        walk_to(platform.central_mut(), &id, GateStage::Pilot)?;
        let grant = issue(platform.central_mut(), &id, CELL, start())?
            .envelope()
            .gross_limit();
        let quantity = grant
            .checked_div(dec!("1000"))
            .ok_or_else(|| qip_core::Error::numeric("a thousand divides any grant"))?;
        for index in 0..sessions {
            let at = start().saturating_add(Duration::from_days(index));
            issue(platform.central_mut(), &id, CELL, at)?;
            let pnl = Decimal::from_f64(0.009 * grant.to_f64())
                .ok_or_else(|| qip_core::Error::numeric("a finite return"))?;
            let (orders, fills) = session_fills(&id, &format!("c{index}"), quantity, pnl, at)?;
            let ingestion = platform.ingest_cell_report(
                CellReport::new(CELL, at)
                    .with_orders(orders)
                    .with_fills(fills),
                at,
            )?;
            assert!(
                ingestion.settlement.refused.is_empty(),
                "premise: session {index} settled: {:?}",
                ingestion.settlement.refused
            );
        }
        Ok(platform)
    };
    let window = COMPOUNDING_WINDOW_SESSIONS as i64;

    // One session short of the window: the calendar holds them, and REASON
    // tells the desk no rate.
    let mut short = with_sessions(window - 1)?;
    let early = start().saturating_add(Duration::from_days(window - 1));
    assert_eq!(
        short.central().realised_calendar(early).day_count(),
        COMPOUNDING_WINDOW_SESSIONS - 1,
        "premise: every session is a day of the calendar"
    );
    let _ = short.run_cycle(early);
    assert!(
        short.desk_risk_view().compounding.is_none(),
        "a compounding rate was reported over fewer sessions than the window"
    );

    // The whole window: REASON reads the calendar's compounded growth in.
    let mut held = with_sessions(window)?;
    let measuring_at = start().saturating_add(Duration::from_days(window));
    let calendar = held.central().realised_calendar(measuring_at);
    assert_eq!(calendar.day_count(), COMPOUNDING_WINDOW_SESSIONS, "premise");
    let expected = calendar
        .days()
        .filter_map(|day| calendar.desk(day))
        .filter_map(|day| day.fraction())
        .fold(1.0_f64, |grown, fraction| grown * (1.0 + fraction))
        - 1.0;
    assert!(
        expected > 0.1,
        "premise: the fixture grew the book: {expected}"
    );
    assert!(
        held.desk_risk_view().compounding.is_none(),
        "premise: nothing reads the rate in before REASON runs"
    );
    let _ = held.run_cycle(measuring_at);
    let reading = held
        .desk_risk_view()
        .compounding
        .expect("REASON did not read the trailing rate into the desk once the window was held");
    assert_eq!(reading.sessions, COMPOUNDING_WINDOW_SESSIONS);
    assert!(
        (reading.rate - expected).abs() < 1e-9,
        "the desk's rate {} is not the calendar's compounded growth {expected}",
        reading.rate
    );
    Ok(())
}

/// Three quiet cycles before the book trades, so its equity series holds the
/// two returns the shipped tail limits need (R12-RISK-4095, owner decision
/// 33.286): a book with fewer is refused as unmeasured. Each sample is the
/// equity `run_cycle` itself records; nothing is seeded.
fn warm_up(platform: &mut Platform) {
    for _ in 0..3 {
        platform.run_cycle(start());
    }
}

/// R12-CAPITAL-4085: the capital society convenes on every DECIDE, through
/// the cycle, not only when a funding lane is forecast — so every named
/// agent's plan is recorded before the plan acted on is chosen on a quiet
/// cycle too. The survival agent reads this cycle's released budget when the
/// cycle built one and abstains by name when it did not; the agents with no
/// figure on record abstain by name.
///
/// The failure this prevents: `CentralPlane::allocate` reached per cycle
/// only through pre-positioning, which returns before it when no lane is
/// forecast, so on the default path no agent's plan was ever recorded.
#[test]
fn the_capital_society_convenes_on_every_cycle_and_records_every_plan_before_the_choice()
-> Result<()> {
    use qip_capital::society::{CapitalAgent, Proposal};
    let mut platform = platform()?;
    let id = strategy();
    register(platform.central_mut(), &id, CELL)?;
    walk_to(platform.central_mut(), &id, GateStage::Pilot)?;
    assert!(
        platform.central().society().is_empty(),
        "premise: nothing recorded before a cycle"
    );

    let report = platform.run_cycle(start());
    let decide = report
        .stages
        .iter()
        .find(|stage| stage.stage == Stage::Decide)
        .expect("the cycle ran DECIDE");
    assert!(
        decide
            .detail
            .contains("nothing to pre-position: no lane is forecast"),
        "premise: a quiet cycle with no lane forecast: {}",
        decide.detail
    );
    assert!(
        decide
            .detail
            .contains("capital society: 10 plan(s) recorded"),
        "{}",
        decide.detail
    );
    let recorded = platform.central().society();
    assert_eq!(
        recorded.iter().map(|plan| plan.agent).collect::<Vec<_>>(),
        CapitalAgent::ALL.to_vec(),
        "all ten agents' plans are recorded, in order"
    );
    let survival = recorded
        .iter()
        .find(|plan| plan.agent == CapitalAgent::Survival)
        .expect("the survival agent submitted");
    let released = platform
        .sizing_budget()
        .filter(|budget| budget.at == start())
        .map(|budget| budget.released);
    assert_eq!(
        platform.central().society_inputs().survival_budget,
        released,
        "the survival agent reads exactly this cycle's released budget"
    );
    match released {
        Some(_) => assert!(
            matches!(survival.proposal, Proposal::Lines(_)),
            "{survival:?}"
        ),
        None => assert!(
            matches!(&survival.proposal, Proposal::Abstain { missing } if missing.contains("survival waterfall")),
            "{survival:?}"
        ),
    }
    // Every agent's outcome is asserted by
    // `the_capital_society_reads_treasury_liquidity_..._on_the_default_cycle`.
    Ok(())
}

/// R12-CAPITAL-4085: the region-allocation agent reads a ceiling for every
/// cell. With no mesh, that is the configured per-cell ceiling, which every
/// deployment states; once the region partition has computed a share bound
/// for a cell while its region was lit, it is that bound.
///
/// The failure this prevents: the region agent abstaining on every
/// deployment that sets no mesh, because its only source was the mesh's
/// share bounds.
#[test]
fn the_region_agent_reads_each_cells_configured_ceiling_and_then_its_share_bound() -> Result<()> {
    use qip_capital::society::{CapitalAgent, Proposal};
    use qip_kernel::central::DeskFigures;
    let mut plane = plane()?;
    let id = strategy();
    register(&mut plane, &id, CELL)?;
    walk_to(&mut plane, &id, GateStage::Pilot)?;
    plane.refresh_society_figures(None, DeskFigures::default());
    let configured = CentralConfig::default().per_cell;
    assert_eq!(
        plane.society_inputs().cell_ceilings,
        BTreeMap::from([(CELL.to_string(), configured)]),
        "with no share bound on record, the cell's ceiling is the configured one"
    );
    plane.allocate(0.0, start())?;
    assert!(
        plane
            .society()
            .iter()
            .any(|plan| plan.agent == CapitalAgent::RegionAllocation
                && matches!(plan.proposal, Proposal::Lines(_))),
        "{:?}",
        plane.society()
    );
    let plan = plane.allocate(0.0, start())?;
    let region = "europe-west2".to_string();
    let membership = qip_kernel::central::RegionMembership::new(
        BTreeMap::from([(region.clone(), plan.for_cell(CELL))]),
        BTreeMap::from([(CELL.to_string(), region)]),
    )?;
    let shares = plane.region_shares(&plan, &membership, start())?;
    let share = shares
        .for_cell(CELL)
        .expect("the cell has a share")
        .amount();
    assert_ne!(
        share, configured,
        "premise: the share bound differs from the configured ceiling"
    );
    plane.refresh_society_figures(None, DeskFigures::default());
    assert_eq!(
        plane.society_inputs().cell_ceilings,
        BTreeMap::from([(CELL.to_string(), share)])
    );
    Ok(())
}

/// R12-CAPITAL-4085: the horizon gate budgets the pools against the plan the
/// capital society settled, not the allocator's figures before it, so the
/// gate and the deployed plan cannot read two numbers for one line.
#[test]
fn the_horizon_gate_budgets_against_the_plan_the_society_settled() -> Result<()> {
    use qip_capital::society::SocietyInputs;
    let first = StrategyId::new("horizon-first");
    let second = StrategyId::new("horizon-second");
    let mut platform =
        platform_with_horizons(horizon_policy(&[&first, &second], dec!("4000000"))?)?;
    register(platform.central_mut(), &first, CELL)?;
    register(platform.central_mut(), &second, CELL)?;
    let unnarrowed = platform
        .central_mut()
        .arm_horizons(Decimal::ZERO, 0.0, start())?
        .expect("an arming");
    let cap = dec!("1000");
    assert!(
        unnarrowed.budgeted > cap,
        "premise: the allocator budgets more than the survival figure: {}",
        unnarrowed.describe()
    );
    platform.central_mut().set_society_inputs(SocietyInputs {
        survival_budget: Some(cap),
        ..SocietyInputs::default()
    });
    let settled = platform
        .central_mut()
        .arm_horizons(Decimal::ZERO, 0.0, start())?
        .expect("an arming");
    assert!(
        settled.budgeted <= cap,
        "the gate budgeted past the settled plan: {}",
        settled.describe()
    );
    Ok(())
}

/// R12-CAPITAL-4085, decision 33.340: on the default cycle, with no mesh
/// configured, the treasury, liquidity, funding, leverage, collateral and
/// venue-allocation agents each read a figure the cycle holds and submit
/// lines, rather than abstaining every cycle. Only the tax-aware agent, for
/// which no tax figure exists anywhere in the tree, abstains by name.
///
/// The failure this prevents: a society of ten in which eight or nine
/// abstained on every committed configuration, which a reader refuted as
/// no competition at all.
///
/// r67: the figures are asserted by value. Mutations, each restored
/// byte-for-byte: the venue ceiling written as zero in
/// `CentralPlane::refresh_society_figures` fails the venue assertion; exit
/// capacity read at no uncertainty fails the exit assertion. Treasury read
/// as equity survives here, because an empty book's cash is its equity;
/// the lib test `every_desk_figure_the_society_reads_is_the_platforms_own_fact_by_value`
/// holds a book where the two differ and fails on it.
#[test]
fn the_capital_society_reads_treasury_liquidity_funding_leverage_collateral_and_venue_figures_on_the_default_cycle()
-> Result<()> {
    use qip_capital::society::{CapitalAgent, Proposal};
    let mut platform = platform()?;
    let id = strategy();
    register(platform.central_mut(), &id, CELL)?;
    walk_to(platform.central_mut(), &id, GateStage::Pilot)?;
    platform.run_cycle(start());
    let recorded = platform.central().society();
    assert_eq!(
        recorded.len(),
        10,
        "premise: all ten agents recorded: {recorded:?}"
    );
    // r67: each figure by value, not by presence. A figure read from the
    // wrong fact was `Some` all the same. This cycle trades nothing, so the
    // book's cash and equity are what they were when DECIDE read them.
    let inputs = platform.central().society_inputs();
    assert!(
        platform.orders().fills().is_empty(),
        "premise: the cycle traded nothing, so cash and equity did not move after DECIDE"
    );
    assert_eq!(inputs.treasury_funding, Some(platform.cash()), "{inputs:?}");
    assert_eq!(
        inputs.funding_obligations,
        Some(Decimal::ZERO),
        "this universe commits to no private fund: {inputs:?}"
    );
    assert_eq!(
        inputs.leverage_ceiling,
        Some(platform.equity() * Decimal::from_int(2)),
        "the limit set's MaxLeverage is 2.0: {inputs:?}"
    );
    assert_eq!(
        inputs.collateral_committed,
        Some(Decimal::ZERO),
        "an empty book requires no maintenance: {inputs:?}"
    );
    let piloted = proposal(&id, CELL)?;
    let exit = piloted
        .capacity
        .conservative_capacity(piloted.capacity_uncertainty)
        .notional;
    assert!(
        exit.is_positive(),
        "premise: the proposal has exit capacity"
    );
    assert_eq!(
        inputs.exit_capacity,
        std::collections::BTreeMap::from([(id.as_str().to_string(), exit)]),
        "{inputs:?}"
    );
    let per_venue = platform.central().config().per_venue;
    assert!(
        per_venue.is_positive(),
        "premise: a venue ceiling is configured"
    );
    assert_eq!(
        inputs.venue_ceilings,
        std::collections::BTreeMap::from([(VENUE.to_string(), per_venue)]),
        "{inputs:?}"
    );
    for agent in [
        CapitalAgent::Treasury,
        CapitalAgent::Liquidity,
        CapitalAgent::Funding,
        CapitalAgent::Leverage,
        CapitalAgent::Collateral,
        CapitalAgent::VenueAllocation,
        CapitalAgent::RegionAllocation,
        CapitalAgent::StrategyAllocation,
    ] {
        let plan = recorded
            .iter()
            .find(|plan| plan.agent == agent)
            .expect("every agent submitted");
        match &plan.proposal {
            Proposal::Lines(lines) => assert!(
                lines.contains_key(id.as_str()),
                "{agent:?} submitted no line for the piloted strategy: {lines:?}"
            ),
            Proposal::Abstain { missing } => {
                panic!("{agent:?} abstained on the default cycle: {missing}")
            }
        }
    }
    // Decision 33.344: the default desk declares a holding-period test, so
    // the tax-aware agent submits lines on the default cycle.
    let tax = recorded
        .iter()
        .find(|plan| plan.agent == CapitalAgent::TaxAware)
        .expect("the tax-aware agent submitted");
    assert!(
        matches!(&tax.proposal, Proposal::Lines(lines) if lines.contains_key(id.as_str())),
        "{tax:?}"
    );
    assert_eq!(
        inputs.short_term_gain,
        Some(Decimal::ZERO),
        "an empty book holds no gain"
    );
    // Survival reads this cycle's released budget. This fixture's cycle sizes
    // nothing, so it builds no budget, and the survival agent abstains naming
    // the waterfall; the lib test `the_capital_society_reads_the_budget_this_cycle_released`
    // is the arm that submits lines.
    let survival = recorded
        .iter()
        .find(|plan| plan.agent == CapitalAgent::Survival)
        .expect("the survival agent submitted");
    // r67: this is the abstain case only. The lines case is its own test,
    // `the_survival_agent_submits_lines_on_a_default_cycle_that_sized_a_book`,
    // so neither branch passes by the other's arm.
    let released = platform
        .sizing_budget()
        .filter(|budget| budget.at == start())
        .map(|budget| budget.released);
    assert_eq!(released, None, "premise: this quiet cycle sized nothing");
    assert!(
        matches!(&survival.proposal, Proposal::Abstain { missing } if missing.contains("survival waterfall")),
        "{survival:?}"
    );
    assert_eq!(recorded.len(), 10);
    Ok(())
}

/// r67 tests reader, R12-CAPITAL-4085: the survival agent's lines branch on
/// a whole default cycle, not a stage called directly. The tape drops nine
/// percent on its last bar, which the panel reads as a long the mandate
/// permits, so DECIDE constructs and the waterfall releases this cycle's
/// budget; the survival agent then submits lines for the piloted strategy,
/// and the society read exactly that release.
///
/// Mutations, each restored byte-for-byte: hand the society no survival
/// figure in `Platform::convene_capital_society` — the society-read
/// assertion fails (left `None`); make the society's Survival arm abstain
/// with a budget on record — the lines assertion fails.
#[test]
fn the_survival_agent_submits_lines_on_a_default_cycle_that_sized_a_book() -> Result<()> {
    use qip_capital::society::{CapitalAgent, Proposal};
    use qip_reasoning_engine::redteam::ReviewPolicy;
    let config = PlatformConfig {
        initial_equity: dec!("1000000"),
        review: ReviewPolicy {
            minimum_surviving_confidence: 0.10,
            ..ReviewPolicy::default()
        },
        ..PlatformConfig::default()
    };
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let mut platform = Platform::new(config, context, Telemetry::silent(), universe(), limits())?;
    const BARS: usize = 120;
    let mut price = 100.0_f64;
    let tape: Vec<SensedRecord> = (0..BARS)
        .map(|i| {
            let noise = ((i as f64 * 0.754_877_666_2) % 1.0 - 0.5) * 0.008;
            let drop = if i == BARS - 1 { -0.09 } else { 0.0 };
            let open = price;
            price *= 1.0 + noise + drop;
            let to = |value: f64| Decimal::from_f64(value).expect("a price");
            SensedRecord::Bar(Box::new(Bar {
                object_id: ObjectId::from_string("obj-AAA"),
                venue: VENUE.to_string(),
                interval: Interval::Day,
                open_time: start().saturating_sub(Duration::from_days((BARS - i) as i64)),
                open: to(open),
                high: to(open.max(price) * 1.002),
                low: to(open.min(price) * 0.998),
                close: to(price),
                volume: dec!("1000000"),
                trade_count: 5_000,
                vwap: Decimal::from_f64((open + price) / 2.0),
                quality: DataQuality::default(),
            }))
        })
        .collect();
    platform.observe(tape);
    let id = strategy();
    register(platform.central_mut(), &id, CELL)?;
    walk_to(platform.central_mut(), &id, GateStage::Pilot)?;
    let report = platform.run_cycle(start());
    assert!(report.traversed_every_stage(), "{}", report.summarise());
    let released = platform
        .sizing_budget()
        .filter(|budget| budget.at == start())
        .map(|budget| budget.released);
    assert!(
        released.is_some_and(|released| released.is_positive()),
        "premise: the cycle sized a book and released capital: {released:?}"
    );
    assert_eq!(
        platform.central().society_inputs().survival_budget,
        released,
        "the society read exactly this cycle's release"
    );
    let survival = platform
        .central()
        .society()
        .into_iter()
        .find(|plan| plan.agent == CapitalAgent::Survival)
        .expect("the survival agent submitted");
    assert!(
        matches!(&survival.proposal, Proposal::Lines(lines) if lines.contains_key(id.as_str())),
        "the survival agent did not submit a line on a cycle that released capital: {survival:?}"
    );
    Ok(())
}

/// Decision 33.344, the arithmetic at the plane: with a short-term gain on
/// record the tax-aware agent's lines sum to the allocation less exactly that
/// gain, so the plan the desk deploys is not raised by realising it.
///
/// Mutation: drop the gain subtraction in society.rs's TaxAware arm and the
/// sum equals the allocation.
#[test]
fn the_tax_aware_agents_lines_sum_to_the_allocation_less_the_short_term_gain() -> Result<()> {
    use qip_capital::society::{CapitalAgent, Proposal, SocietyInputs};
    let mut plane = plane()?;
    let id = strategy();
    register(&mut plane, &id, CELL)?;
    walk_to(&mut plane, &id, GateStage::Pilot)?;
    let allocated = plane.allocate(0.0, start())?.allocated();
    assert!(allocated.is_positive(), "premise: the plan allocates");
    let gain = allocated / Decimal::from_int(4);
    plane.set_society_inputs(SocietyInputs {
        short_term_gain: Some(gain),
        ..SocietyInputs::default()
    });
    plane.allocate(0.0, start())?;
    let lines = plane
        .society()
        .into_iter()
        .find_map(|plan| match plan.proposal {
            Proposal::Lines(lines) if plan.agent == CapitalAgent::TaxAware => Some(lines),
            _ => None,
        })
        .expect("the tax-aware agent submitted lines");
    let sum = lines.values().fold(Decimal::ZERO, |sum, line| sum + *line);
    assert_eq!(sum, allocated - gain);
    Ok(())
}

#[test]
fn every_grant_the_platform_issues_states_the_authority_block_of_its_universe() -> Result<()> {
    // R12-GOV-6120 (ADR 0155 section 6, step one). A grant signed without the
    // block cannot later be refused product or function it does not name, so
    // the issuer states it before any cell is armed to require it. The
    // classes are the universe's own, the functions the paper cell's two, and
    // the leverage the exposure terms' default: one figure, not two.
    let mut platform = platform()?;
    let id = strategy();
    register(platform.central_mut(), &id, CELL)?;
    walk_to(platform.central_mut(), &id, GateStage::Pilot)?;
    let issued = issue(platform.central_mut(), &id, CELL, start())?;
    let bounds = issued
        .envelope()
        .bounds()
        .expect("the grant states no authority block");
    assert_eq!(bounds.product_classes, vec!["equity".to_string()]);
    assert_eq!(
        bounds.regulated_functions,
        vec!["order_taking".to_string(), "routing".to_string()]
    );
    assert_eq!(
        bounds.max_leverage,
        qip_capital::envelope::ExposureTerms::default().max_leverage
    );
    // No instrument, no class: an empty universe states nothing, not an
    // empty list that the constructor would refuse.
    assert!(Platform::authority_bounds_for(&Universe::new())?.is_none());
    Ok(())
}

// --- R12-CAPITAL-1098: a grant names its source from a read treasury balance --

/// A platform with the centre's strategy registered at pilot and its cell
/// heard, ready for the two signatures a grant takes.
fn platform_ready_for_a_grant(id: &StrategyId) -> Result<Platform> {
    let config = PlatformConfig::default();
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let mut platform = Platform::new(config, context, Telemetry::silent(), universe(), limits())?;
    // R12-RISK-4096: an order on an instrument nothing has priced is refused,
    // so each listed instrument has observed its catalogue price as a close.
    platform.observe_listed_closes(start());
    register(platform.central_mut(), id, CELL)?;
    walk_to(platform.central_mut(), id, GateStage::Pilot)?;
    platform.ingest_cell_report(
        CellReport::new(CELL, start()).with_region("europe-west2"),
        start(),
    )?;
    Ok(platform)
}

/// Both signatures; the first never funds, so the result is the second's.
fn sign_the_grant(
    platform: &mut Platform,
    id: &StrategyId,
) -> Result<qip_kernel::platform::CapitalGrantEntry> {
    let second_at = start().saturating_add(Duration::from_mins(2));
    platform.issue_capital(
        id,
        &operator("alice.chen", start()),
        start(),
        "the pilot gate passed and the allocator sized it inside the budget",
        start(),
    )?;
    platform.issue_capital(
        id,
        &operator("bram.oduya", second_at),
        second_at,
        "reviewed the allocation and the pilot evidence independently",
        second_at,
    )
}

/// R12-CAPITAL-1098, decision 33.33. Once funded grants are required, a grant
/// with no central-treasury balance read from the ledger is refused as unfunded
/// financing and queues no funding for the ledger; the unread ledger counts as
/// zero. A grant is spoken for by one balance reading: the first draws it down
/// and a second that no longer fits is refused.
///
/// Mutation: make `name_grant_source` return `Ok(())` when `central_treasury_reading`
/// is `None` — the first assertion's `expect_err` fails; delete the
/// `central_treasury_reading = Some(..remaining..)` write — the balance
/// assertion fails.
#[test]
fn a_required_grant_with_no_balance_read_is_refused_and_one_that_fits_draws_the_balance_down()
-> Result<()> {
    let id = strategy();
    let mut platform = platform_ready_for_a_grant(&id)?;
    platform.require_funded_grants();
    let before = platform.pending_desk_operations().len();
    let refused = sign_the_grant(&mut platform, &id)
        .expect_err("a grant was issued with no central treasury balance read");
    assert!(
        refused.message().contains("NOT READ") && refused.message().contains("unfunded"),
        "{}",
        refused.message()
    );
    assert_eq!(
        platform.pending_desk_operations().len(),
        before,
        "a refused grant queued a funding for the ledger"
    );
    assert!(
        platform.central().envelope(CELL, &id).is_none(),
        "a grant refused for want of a balance read left an envelope in force"
    );

    // A balance too small for the envelope is refused by the treasury.
    let mut small = platform_ready_for_a_grant(&id)?;
    small.require_funded_grants();
    small.observe_central_treasury_balance(Decimal::from_int(1), start(), None)?;
    let short = sign_the_grant(&mut small, &id).expect_err("a grant larger than the balance");
    assert!(short.message().contains("unfunded"), "{}", short.message());
    assert_eq!(small.pending_desk_operations().len(), before);
    assert!(
        small.central().envelope(CELL, &id).is_none(),
        "a grant refused at the funding pre-flight left an envelope in force"
    );
    assert_eq!(
        small
            .central_treasury_balance()
            .map(|reading| reading.available),
        Some(Decimal::from_int(1)),
        "a refused grant spent the balance it could not fund"
    );

    // A balance that covers it funds it and is drawn down by exactly it.
    let mut funded = platform_ready_for_a_grant(&id)?;
    funded.require_funded_grants();
    let held = Decimal::from_int(1_000_000_000_000);
    funded.observe_central_treasury_balance(held, start(), None)?;
    let issued = sign_the_grant(&mut funded, &id)?;
    assert_eq!(issued.outcome, "issued", "{issued:?}");
    let envelope = funded
        .central()
        .envelope(CELL, &id)
        .cloned()
        .ok_or_else(|| qip_core::Error::not_found("the envelope the pair issued"))?;
    assert_eq!(funded.pending_desk_operations().len(), before + 1);
    assert_eq!(
        funded
            .central_treasury_balance()
            .map(|reading| reading.available),
        Some(held - envelope.gross_limit()),
        "the grant did not draw the balance down by its amount"
    );
    // The funding between the platform's own books is recorded as an internal
    // funding: a receivable on the central treasury and a payable on the
    // strategy's trading book, of the grant's own amount (R12-CAPITAL-1098).
    let trading_book = format!("trading:{CELL}/{}", id.as_str());
    let internal = funded.treasury().internal_funding();
    assert_eq!(
        internal.receivable(qip_kernel::platform::CENTRAL_TREASURY),
        envelope.gross_limit(),
        "the funded grant recorded no receivable on the central treasury"
    );
    assert_eq!(
        internal.payable(&trading_book),
        envelope.gross_limit(),
        "the funded grant recorded no payable on the strategy's trading book"
    );
    assert!(internal.is_balanced());
    Ok(())
}

/// A grant on a platform that never armed funded grants is unchanged: the
/// existing path funds it with no balance read, so arming is the only change.
#[test]
fn a_grant_on_a_platform_that_never_required_funded_grants_is_funded_as_before() -> Result<()> {
    let id = strategy();
    let mut platform = platform_ready_for_a_grant(&id)?;
    let before = platform.pending_desk_operations().len();
    let issued = sign_the_grant(&mut platform, &id)?;
    assert_eq!(issued.outcome, "issued", "{issued:?}");
    assert_eq!(platform.pending_desk_operations().len(), before + 1);
    assert!(platform.central_treasury_balance().is_none());
    Ok(())
}

/// R12-RISK-4101: a declared build set and credential schedule become produced
/// policy slots at the issue instant; before either is declared the slots ship
/// unproduced, which changes nothing at a cell.
///
/// Mutation: make `Platform::acceptable_builds_slot` return
/// `Slot::unproduced()` — the produced assertion fails; make
/// `Platform::venue_credentials_slot` return `Slot::unproduced()` — the
/// credential assertion fails.
#[test]
fn declared_build_and_credential_schedules_produce_the_slots_and_undeclared_ones_ship_unproduced()
-> Result<()> {
    let mut platform = platform()?;
    let at = start();
    assert!(platform.acceptable_builds_slot(at).is_unproduced());
    assert!(platform.venue_credentials_slot(at).is_unproduced());
    assert!(platform.acceptable_builds().is_none());
    assert!(platform.venue_credentials().is_none());

    let digest = "a".repeat(64);
    let builds = qip_kernel::acceptable_builds::parse(&format!("{digest}\n"))?;
    let schedule = qip_kernel::venue_credentials::parse(
        r#"{"lead_secs": 3600, "not_after": {"XNYS": 1767225600}}"#,
    )?;
    platform.declare_acceptable_builds(builds.clone());
    platform.declare_venue_credentials(schedule.clone());
    assert_eq!(platform.acceptable_builds(), Some(&builds));
    assert_eq!(platform.venue_credentials(), Some(&schedule));
    let builds_slot = platform.acceptable_builds_slot(at);
    assert_eq!(builds_slot.value(), Some(&builds));
    assert_eq!(builds_slot.produced_at(), Some(at));
    let credentials_slot = platform.venue_credentials_slot(at);
    assert_eq!(credentials_slot.value(), Some(&schedule));
    assert_eq!(credentials_slot.produced_at(), Some(at));
    Ok(())
}
