//! The expansion loop end to end as a library: detectors over readings, the
//! desk's admission and lifecycle, the plan and derivation each item carries,
//! and the promotion road (EXPAND-011, 025, 046..051, 063..069; REASON-3061,
//! 3062).
//!
//! Every test asserts its premise before its property: a detector test first
//! shows the reading would be read, then that the gap was raised.

use qip_agents::tools::{ToolKind, ToolName, ToolRegistry};
use qip_contracts::expansion::{CapabilityVerb, CrossDomainHypothesis, GapClass, TheoryDelta};
use qip_core::{Decimal, Duration, Timestamp};
use qip_expansion::campaigns::{self, TickCampaignDetector, TickCampaignTrigger};
use qip_expansion::curriculum::{Budget, State, TaskKind};
use qip_expansion::desk::{
    Admission, CloseReason, DeskConfig, ExpansionDesk, Lineage, question_for,
};
use qip_expansion::detectors::{
    ContestedKey, Decline, Origin, PersistenceTracker, Reading, Refusal, Residual,
    anomaly_clusters, contested_evidence, contradictions, coverage, cross_domain_links,
    incompetent_specialists, low_confidence, missing_causal_links, model_drift, refusal_clusters,
    repeated_vetoes, split_by_wanting, theory_contradictions, unexplained_residuals,
};
use qip_expansion::executor::{CampaignPolicy, FillResidual, run_fill_bias_campaign};
use qip_expansion::gap::{GapTrigger, Observation, Wanting, classify, raise};
use qip_expansion::plan::{AcquisitionAction, Environment, ResearchPlan, Step};
use qip_expansion::promotion::{
    Criterion, EvaluationRecord, Finding, Provenance, ResearchCampaign,
};
use std::collections::{BTreeMap, BTreeSet};

fn set(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|n| (*n).to_string()).collect()
}

fn rates(pairs: &[(&str, f64)]) -> BTreeMap<String, f64> {
    pairs.iter().map(|(k, v)| ((*k).to_string(), *v)).collect()
}

fn class_of(observation: &Observation) -> GapClass {
    match classify(&observation.wanting) {
        Ok(class) => class,
        Err(e) => panic!("a detector produced an unclassifiable observation: {e}"),
    }
}

fn origin_of(observation: &Observation) -> &str {
    observation.evidence.first().map_or("", String::as_str)
}

// --- the six gap kinds of EXPAND-011 ----------------------------------------

/// Mutation-verified 2026-12-06 (R12-EXPAND-6011): dropping the
/// `min_evaluated` guard, `<` to `<=` on the floor or on `min_evaluated`, and
/// `Wanting::Model` to `Source` each fail this; the first two boundary
/// mutations survived until the two boundary assertions were added.
#[test]
fn a_belief_class_resolving_below_the_floor_is_a_low_confidence_model_gap() {
    let read = rates(&[("momentum", 0.30), ("carry", 0.70)]);
    let raised = low_confidence(&read, 40, 20, 0.5).unwrap_or_default();
    assert_eq!(
        raised.len(),
        1,
        "only the class below the floor: {raised:?}"
    );
    assert_eq!(raised[0].trigger, GapTrigger::LowConfidence);
    assert_eq!(class_of(&raised[0]), GapClass::Model);
    assert_eq!(origin_of(&raised[0]), Origin::LowConfidence.as_str());
    // Too few resolutions to say anything: nothing raised.
    assert!(
        low_confidence(&read, 5, 20, 0.5)
            .unwrap_or_default()
            .is_empty()
    );
    // Boundaries: a rate exactly at the floor is not below it, and exactly
    // `min_evaluated` resolutions is enough to speak.
    let at_floor = rates(&[("momentum", 0.50)]);
    assert!(
        low_confidence(&at_floor, 40, 20, 0.5)
            .unwrap_or_default()
            .is_empty(),
        "a class exactly at the floor is not below it"
    );
    assert_eq!(
        low_confidence(&read, 20, 20, 0.5).unwrap_or_default().len(),
        1,
        "exactly min_evaluated resolutions is enough"
    );
}

/// Mutation-verified 2026-12-06 (R12-EXPAND-6011): `Wanting::Specialist` to
/// `Model` and `<` to `<=` on the floor each fail this.
#[test]
fn an_agent_below_the_floor_is_a_capability_with_no_competent_specialist() {
    let read = rates(&[("macro-agent", 0.20), ("value-agent", 0.80)]);
    let raised = incompetent_specialists(&read, 50, 20, 0.5).unwrap_or_default();
    assert_eq!(raised.len(), 1, "{raised:?}");
    assert_eq!(class_of(&raised[0]), GapClass::Specialist);
    assert!(raised[0].observation.contains("`macro-agent`"));
    // Boundaries, as for belief classes.
    let at_floor = rates(&[("macro-agent", 0.50)]);
    assert!(
        incompetent_specialists(&at_floor, 50, 20, 0.5)
            .unwrap_or_default()
            .is_empty()
    );
    assert_eq!(
        incompetent_specialists(&read, 20, 20, 0.5)
            .unwrap_or_default()
            .len(),
        1
    );
}

/// Mutation-verified 2026-12-06 (R12-EXPAND-6011): summing signed rather than
/// absolute misses, and `>` to `>=` on the threshold, each fail this.
#[test]
fn a_twin_missing_fills_past_its_threshold_is_an_unexplained_residual() {
    let residuals = vec![
        Residual {
            subject: "XNYS".into(),
            error_bps: 40.0,
        },
        Residual {
            subject: "XNYS".into(),
            error_bps: -60.0,
        },
        Residual {
            subject: "XLON".into(),
            error_bps: 2.0,
        },
    ];
    let raised = unexplained_residuals(&residuals, 25.0).unwrap_or_default();
    assert_eq!(
        raised.len(),
        1,
        "only XNYS's mean miss of 50 bps: {raised:?}"
    );
    assert_eq!(raised[0].trigger, GapTrigger::UnexplainedPnl);
    assert!(raised[0].observation.contains("`XNYS`"));
    // Boundary: a mean miss exactly at the threshold is not past it.
    let at_threshold = vec![Residual {
        subject: "XLON".into(),
        error_bps: -25.0,
    }];
    assert!(
        unexplained_residuals(&at_threshold, 25.0)
            .unwrap_or_default()
            .is_empty()
    );
}

#[test]
fn two_sources_reading_one_subject_in_opposite_directions_is_a_missing_causal_link() {
    let readings = vec![
        Reading {
            subject: "ACME".into(),
            source: "return".into(),
            up: true,
        },
        Reading {
            subject: "ACME".into(),
            source: "break".into(),
            up: false,
        },
        Reading {
            subject: "BETA".into(),
            source: "return".into(),
            up: true,
        },
    ];
    let raised = contradictions(&readings);
    assert_eq!(raised.len(), 1, "BETA is read one way only: {raised:?}");
    assert_eq!(raised[0].trigger, GapTrigger::Contradiction);
    assert_eq!(class_of(&raised[0]), GapClass::Causal);
    // An even split is the strongest contradiction.
    assert!((raised[0].severity - 1.0).abs() < 1e-12);
}

/// Until 2026-10-25 the sweep read "contradictory evidence" and "missing
/// causal link" off one split of price-direction readings, and a
/// disagreement between two *sources* about a *fact* raised nothing. The two
/// are now two detectors over the fabric's contests (R12-EXPAND-6011): a
/// contest is a data gap whichever subject it is on, and the causal gap is
/// raised only for a subject the causal graph holds no live claim into.
/// Mutation: make `missing_causal_links` ignore `explained` — the graph-
/// explained subject is then raised too and the `len() == 1` assertion fails;
/// or make `contested_evidence` want a `CausalLink` — the two classes
/// collapse and the class assertions fail.
#[test]
fn a_contested_claim_raises_a_contradiction_gap_distinct_from_a_missing_causal_link() {
    let key = |subject: &str, values: &[(&str, &[&str])], deltas: &[&str]| ContestedKey {
        subject: subject.into(),
        attribute: "rate".into(),
        hypotheses: values
            .iter()
            .map(|(value, claims)| ((*value).to_string(), set(claims)))
            .collect(),
        deltas: deltas.iter().map(|d| (*d).to_string()).collect(),
    };
    // EURUSD: an even split, one claim each; obj-A: nine against one.
    let contested = vec![
        key(
            "EURUSD",
            &[("1.10", &["a1"]), ("1.20", &["b1"])],
            &["kd-b1"],
        ),
        key(
            "obj-A",
            &[
                (
                    "100",
                    &["c1", "c2", "c3", "c4", "c5", "c6", "c7", "c8", "c9"],
                ),
                ("90", &["d1"]),
            ],
            &[],
        ),
    ];
    assert!(
        contested.iter().all(|k| k.hypotheses.len() == 2),
        "premise: both keys are contested"
    );

    let data = contested_evidence(&contested);
    assert_eq!(data.len(), 2, "one data gap per contested key: {data:?}");
    for observation in &data {
        assert_eq!(observation.trigger, GapTrigger::Contradiction);
        assert_eq!(class_of(observation), GapClass::Data);
        assert_eq!(observation.evidence[0], Origin::ContestedEvidence.as_str());
    }
    assert!(
        (data[0].severity - 1.0).abs() < 1e-12,
        "an even split: {data:?}"
    );
    assert!(
        (data[1].severity - 0.2).abs() < 1e-12,
        "one against nine: {data:?}"
    );
    assert!(
        data[0].evidence.iter().any(|e| e == "delta:kd-b1"),
        "the knowledge delta that recorded the conflict is cited: {:?}",
        data[0].evidence
    );
    assert!(
        data[0].evidence.iter().any(|e| e == "claim:b1=1.20"),
        "each asserting claim is cited with its value: {:?}",
        data[0].evidence
    );

    // The causal graph explains obj-A and not EURUSD.
    let causal = missing_causal_links(&contested, &set(&["obj-A"]));
    assert_eq!(causal.len(), 1, "only the unexplained subject: {causal:?}");
    assert_eq!(causal[0].trigger, GapTrigger::Contradiction);
    assert_eq!(class_of(&causal[0]), GapClass::Causal);
    assert_eq!(causal[0].evidence[0], Origin::MissingCausalLink.as_str());
    assert!(causal[0].observation.contains("`EURUSD`"), "{causal:?}");
    assert!(
        (causal[0].severity - 0.5).abs() < 1e-12,
        "one of two contested keys: {causal:?}"
    );
    assert_ne!(
        class_of(&data[0]),
        class_of(&causal[0]),
        "the two gaps go to different desks"
    );
    // Nothing contested raises nothing, whatever the graph holds.
    assert!(missing_causal_links(&[], &set(&[])).is_empty());
    assert!(contested_evidence(&[]).is_empty());
}

/// Mutation-verified 2026-12-06 (R12-EXPAND-6011): skipping a class with no
/// covered instrument, and `<` to `<=` on the floor, each fail this.
#[test]
fn an_asset_class_with_no_history_is_raised_as_unsupported_and_a_covered_one_is_not() {
    let universe: BTreeMap<String, BTreeSet<String>> = BTreeMap::from([
        ("equity".to_string(), set(&["A", "B"])),
        ("rates".to_string(), set(&["R1", "R2"])),
    ]);
    let covered = set(&["A", "B"]);
    let raised = coverage(&universe, &covered, 0.5).unwrap_or_default();
    assert_eq!(raised.len(), 1, "{raised:?}");
    assert!(raised[0].observation.contains("`rates` is unsupported"));
    assert_eq!(class_of(&raised[0]), GapClass::Data);
    assert!((raised[0].severity - 1.0).abs() < 1e-12);
    // Boundary: a class whose covered share equals the floor is not below it.
    let half = coverage(&universe, &set(&["A", "B", "R1"]), 0.5).unwrap_or_default();
    assert!(half.is_empty(), "half covered at a 0.5 floor: {half:?}");
}

/// R12-EXPAND-6065: coverage is measured per venue and geography too, not
/// only per asset class. Two equities share the asset class, so the class is
/// half covered and above a 0.4 floor; one trades on a venue with no history
/// at all. The failure prevented: that venue hid inside a class that looked
/// covered on average, and no work was ever raised for it.
///
/// Mutation: in `coverage_universe`, drop the `CoverageDimension::Venue`
/// row, and the venue gap disappears.
#[test]
fn a_venue_with_no_history_becomes_one_coverage_gap_naming_its_dimension() {
    use qip_core::{Decimal, ObjectId, Timestamp};
    use qip_expansion::detectors::coverage_universe;
    use qip_financial::asset_class::InstrumentType;
    use qip_financial::costs::LiquidityProfile;
    use qip_financial::object::FinancialObject;
    use qip_financial::quality::Provenance;
    use qip_financial::universe::Universe;

    let t0 = Timestamp::from_secs(1_800_000_000);
    let mut universe = Universe::new();
    for (id, venue) in [("obj-A", "XNYS"), ("obj-B", "XLON")] {
        let object = FinancialObject::builder(
            ObjectId::from_string(id.to_string()),
            id,
            InstrumentType::CommonStock,
            LiquidityProfile::listed(Decimal::from_int(5_000_000), 3.0),
        )
        .venue(venue)
        .geography("US")
        .price(Decimal::from_int(100))
        .provenance(Provenance::synthetic("test", t0))
        .build(t0)
        .unwrap_or_else(|e| panic!("{e}"));
        universe.insert(object).unwrap_or_else(|e| panic!("{e}"));
    }
    let map = coverage_universe(&universe);
    assert!(
        map.contains_key("venue:XLON"),
        "premise: venues are keys: {map:?}"
    );
    let covered = set(&["obj-A"]);

    let raised = coverage(&map, &covered, 0.4).unwrap_or_else(|e| panic!("{e}"));
    let [gap] = raised.as_slice() else {
        panic!("expected exactly one coverage gap, found {raised:?}");
    };
    assert_eq!(
        gap.observation,
        "venue `XLON` is unsupported: none of its 1 instrument(s) has history"
    );
    assert!(
        gap.evidence.iter().any(|e| e == "universe:venue:XLON"),
        "{:?}",
        gap.evidence
    );
    assert_eq!(class_of(gap), GapClass::Data);
}

/// A key naming a dimension the detector does not measure is refused, not
/// read as an asset class called `language:en`. Mutation: return
/// `AssetClass` for an unknown prefix and the refusal disappears.
#[test]
fn a_coverage_key_naming_an_unmeasured_dimension_is_refused() {
    let universe = BTreeMap::from([("language:en".to_string(), set(&["A"]))]);
    match coverage(&universe, &set(&[]), 0.5) {
        Err(e) => assert!(e.to_string().contains("`language:en`"), "{e}"),
        Ok(raised) => panic!("an unmeasured dimension raised {raised:?}"),
    }
}

/// R12-EXPAND-6042: a campaign that re-measured its venue leaves a record a
/// learner can read, not only the counter that it opened. The failure
/// prevented: the replay's finding went nowhere, and a residual nobody can
/// weight or trace is noise that looks like signal.
///
/// Mutation: in `TickCampaignDetector::conclude`, set `delta_id` to the
/// cell's name instead of the campaign's id, and the lineage assertion fails.
#[test]
fn a_concluded_tick_campaign_yields_one_microstructure_delta_naming_its_campaign() {
    use qip_contracts::microstructure_delta::ResidualKind;
    use qip_core::Timestamp;
    use qip_expansion::campaigns::Remeasured;

    let mut detector = TickCampaignDetector::new().unwrap_or_else(|e| panic!("{e}"));
    let campaign = detector
        .observe_slippage(Decimal::from_raw(20_000_000), Some("XNYS"), set(&["obj-A"]))
        .unwrap_or_else(|| panic!("premise: a 2% residual opens a campaign"));
    let remeasured = |instrument: &str| Remeasured {
        instrument: instrument.to_string(),
        modelled: Decimal::from_int(5),
        observed: Decimal::from_int(7),
        samples: 40,
    };
    let window = (Timestamp::from_secs(1_000), Timestamp::from_secs(2_000));

    let delta = TickCampaignDetector::conclude(
        &campaign,
        "cell-newyork-1",
        "twin-v3",
        window,
        vec![remeasured("obj-A")],
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(delta.delta_id, campaign.campaign_id);
    assert_eq!(delta.venue.as_str(), "XNYS");
    let [residual] = delta.residuals.as_slice() else {
        panic!("expected one residual, found {:?}", delta.residuals);
    };
    assert_eq!(residual.kind, ResidualKind::Slippage);
    assert_eq!(residual.error(), Decimal::from_int(2));
    assert_eq!(residual.samples, 40);

    // A residual for an instrument the campaign never studied is refused.
    match TickCampaignDetector::conclude(
        &campaign,
        "cell-newyork-1",
        "twin-v3",
        window,
        vec![remeasured("obj-Z")],
    ) {
        Err(e) => assert!(e.to_string().contains("`obj-Z`"), "{e}"),
        Ok(d) => panic!("a residual the campaign never measured was attributed to it: {d:?}"),
    }
}

// --- failure-, opportunity- and anomaly-driven curriculum -------------------

#[test]
fn a_gate_whose_declines_repeatedly_would_have_earned_becomes_one_learning_objective() {
    let declines = vec![
        Decline {
            gate: "max_position".into(),
            regret: true,
        },
        Decline {
            gate: "max_position".into(),
            regret: true,
        },
        Decline {
            gate: "max_position".into(),
            regret: false,
        },
        Decline {
            gate: "liquidity".into(),
            regret: true,
        },
    ];
    let raised = repeated_vetoes(&declines, 2).unwrap_or_default();
    assert_eq!(raised.len(), 1, "{raised:?}");
    assert_eq!(origin_of(&raised[0]), Origin::RepeatedVeto.as_str());
    assert!((raised[0].severity - 2.0 / 3.0).abs() < 1e-12);
}

#[test]
fn a_venue_refusing_one_constraint_repeatedly_becomes_an_execution_gap() {
    let refusals = vec![
        Refusal {
            venue: "XNYS".into(),
            constraint: "lot_size".into(),
        },
        Refusal {
            venue: "XNYS".into(),
            constraint: "lot_size".into(),
        },
        Refusal {
            venue: "XLON".into(),
            constraint: "tick".into(),
        },
    ];
    let raised = refusal_clusters(&refusals, 2).unwrap_or_default();
    assert_eq!(raised.len(), 1);
    assert_eq!(class_of(&raised[0]), GapClass::Execution);
}

#[test]
fn a_discrepancy_persisting_for_the_stated_sweeps_raises_exactly_once_and_resets_on_absence() {
    let mut tracker = match PersistenceTracker::new(3) {
        Ok(t) => t,
        Err(e) => panic!("{e}"),
    };
    let acme = set(&["ACME"]);
    assert!(tracker.observe(&acme).is_empty());
    assert!(tracker.observe(&acme).is_empty());
    let third = tracker.observe(&acme);
    assert_eq!(third.len(), 1, "raised on the third consecutive sweep");
    assert_eq!(origin_of(&third[0]), Origin::PersistentDiscrepancy.as_str());
    assert!(
        tracker.observe(&acme).is_empty(),
        "a standing discrepancy is one task"
    );
    assert!(tracker.observe(&set(&[])).is_empty());
    assert_eq!(tracker.tracked(), 0, "absence resets the run");
}

#[test]
fn several_subjects_showing_one_symptom_surface_one_investigation_nobody_asked_for() {
    let symptom = |subject: &str| Observation {
        trigger: GapTrigger::Surprise,
        wanting: vec![Wanting::Unknown],
        observation: format!("price move in {subject}"),
        affected_domains: vec!["market".into()],
        evidence: vec!["price_move_detector".into()],
        severity: 0.6,
        economic_value: Decimal::ZERO,
        risk_value: Decimal::ZERO,
    };
    let members: Vec<(String, Observation)> = ["A", "B", "C"]
        .iter()
        .map(|s| ((*s).to_string(), symptom(s)))
        .collect();
    // Premise: alone, each member cannot be classified.
    assert!(classify(&members[0].1.wanting).is_err());
    let clusters = anomaly_clusters(&members, 3).unwrap_or_default();
    assert_eq!(clusters.len(), 1, "{clusters:?}");
    assert_eq!(class_of(&clusters[0]), GapClass::Causal);
    assert_eq!(origin_of(&clusters[0]), Origin::AnomalyCluster.as_str());
    assert!(
        anomaly_clusters(&members[..2], 3)
            .unwrap_or_default()
            .is_empty()
    );
}

#[test]
fn an_observation_naming_two_lacks_becomes_two_classifiable_observations() {
    let mixed = Observation {
        trigger: GapTrigger::Surprise,
        wanting: vec![Wanting::CausalLink, Wanting::Source],
        observation: "unexplained move".into(),
        affected_domains: vec!["market".into()],
        evidence: vec!["d".into()],
        severity: 0.5,
        economic_value: Decimal::ZERO,
        risk_value: Decimal::ZERO,
    };
    assert!(
        classify(&mixed.wanting).is_err(),
        "premise: mixed is refused"
    );
    let split = split_by_wanting(mixed);
    let classes: Vec<GapClass> = split.iter().map(class_of).collect();
    assert_eq!(classes, vec![GapClass::Data, GapClass::Causal]);
}

#[test]
fn lead_lag_and_reaction_residuals_open_a_campaign_past_their_threshold() {
    let mut detector = match TickCampaignDetector::new() {
        Ok(d) => d,
        Err(e) => panic!("{e}"),
    };
    let threshold = Decimal::from_int(5);
    let below = detector.observe_residual(
        TickCampaignTrigger::AbnormalLeadLag,
        Decimal::from_int(5),
        threshold,
        None,
        set(&["A"]),
    );
    assert!(matches!(below, Ok(None)));
    let above = detector.observe_residual(
        TickCampaignTrigger::WorldEventReaction,
        Decimal::from_int(-6),
        threshold,
        Some("XNYS"),
        set(&["A"]),
    );
    match above {
        Ok(Some(c)) => assert_eq!(c.trigger, TickCampaignTrigger::WorldEventReaction),
        other => panic!("expected a campaign, got {other:?}"),
    }
    assert!(
        detector
            .observe_residual(
                TickCampaignTrigger::NewVenue,
                Decimal::ONE,
                threshold,
                None,
                set(&[])
            )
            .is_err()
    );
}

/// RM-P9-08. A residual between what the twin replayed and what the venue
/// filled — "live" read as paper, as the roadmap reads it — past its
/// threshold opens a tick campaign, and the campaign becomes a curriculum
/// item the desk queues with the tick-replay plan rather than a number on a
/// counter nobody reads. Asserted through `raise` and `ExpansionDesk::offer`,
/// the road every other observation takes, so the item is the desk's and not
/// a list kept on the side.
///
/// Mutation: make `campaigns::observations` state nothing, so the campaign is
/// opened and dropped — the count fails and nothing is queued.
#[test]
fn a_residual_above_threshold_between_replay_and_live_opens_a_curriculum_item() {
    let mut detector = match TickCampaignDetector::new() {
        Ok(d) => d,
        Err(e) => panic!("{e}"),
    };
    let threshold = Decimal::from_int(25);
    // Premise: at its threshold the residual opens nothing, so the item below
    // is the residual's doing and not the detector's default.
    assert!(matches!(
        detector.observe_residual(
            TickCampaignTrigger::FillPredictionError,
            threshold,
            threshold,
            Some("XNYS"),
            set(&["AAPL"]),
        ),
        Ok(None)
    ));
    let campaign = match detector.observe_residual(
        TickCampaignTrigger::FillPredictionError,
        Decimal::from_int(40),
        threshold,
        Some("XNYS"),
        set(&["AAPL"]),
    ) {
        Ok(Some(c)) => c,
        other => panic!("premise: 40 past 25 opens a campaign: {other:?}"),
    };

    let mut stated = match campaigns::observations(std::slice::from_ref(&campaign)) {
        Ok(stated) => stated,
        Err(e) => panic!("{e}"),
    };
    assert_eq!(stated.len(), 1, "one campaign, one observation: {stated:?}");
    let raised = match raise(stated.remove(0)) {
        Ok(r) => r,
        Err(e) => panic!("a stated campaign must classify: {e}"),
    };
    let question = question_for(&raised);

    // The tools are registered so the admission is decided by the item, not
    // by a missing tool; that path has its own test below.
    let mut desk = desk_with(&[
        ("tick-replay", ToolKind::Simulator),
        ("venue-adapter", ToolKind::VenueAdapter),
    ]);
    assert!(desk.queue().is_empty(), "premise: an empty desk");
    assert_eq!(
        desk.offer(raised, &set(&[]), &set(&["US"])),
        Admission::Queued
    );
    let entry = desk
        .queue()
        .entry(&question)
        .unwrap_or_else(|| panic!("the campaign's question is queued: {question}"));
    assert_eq!(entry.kind(), TaskKind::Campaign);
    let lineage = desk
        .lineage(&question)
        .unwrap_or_else(|| panic!("a queued item keeps its lineage"));
    assert_eq!(lineage.class, GapClass::Execution);
    assert_eq!(lineage.action, AcquisitionAction::ReplayTicks);
    assert_eq!(lineage.derivation.rule, campaigns::ORIGIN);
    let cited = format!("tick_campaign:{}:40/25", campaign.campaign_id);
    assert!(
        lineage.derivation.evidence.contains(&cited),
        "the item cites the campaign that opened it: {:?}",
        lineage.derivation.evidence
    );
}

// --- the desk ---------------------------------------------------------------

fn desk_with(tools: &[(&str, ToolKind)]) -> ExpansionDesk {
    let mut registry = ToolRegistry::new();
    for (name, kind) in tools {
        if let Err(e) =
            ToolName::parse(name).and_then(|name| registry.register(name, *kind).map(drop))
        {
            panic!("{e}");
        }
    }
    match ExpansionDesk::new(
        DeskConfig {
            quiet_sweeps: 2,
            max_started_sweeps: 5,
            jurisdiction: "US".into(),
            owner: "test".into(),
        },
        registry,
    ) {
        Ok(d) => d,
        Err(e) => panic!("{e}"),
    }
}

fn low_confidence_gap() -> qip_expansion::gap::RaisedGap {
    let read = rates(&[("momentum", 0.2)]);
    let observation = low_confidence(&read, 40, 20, 0.5)
        .unwrap_or_default()
        .pop()
        .unwrap_or_else(|| panic!("premise: the reading raises a gap"));
    match raise(observation) {
        Ok(r) => r,
        Err(e) => panic!("{e}"),
    }
}

fn budget(units: i64) -> Budget {
    Budget {
        compute: Decimal::from_int(units),
        capital: Decimal::from_int(units),
    }
}

#[test]
fn a_raised_gap_is_queued_once_with_its_derivation_and_plan_and_a_repeat_is_a_duplicate() {
    let mut desk = desk_with(&[("model-fit", ToolKind::ModelEndpoint)]);
    let us = set(&["US"]);
    let raised = low_confidence_gap();
    let question = question_for(&raised);
    assert_eq!(
        desk.offer(raised.clone(), &set(&[]), &us),
        Admission::Queued
    );
    assert_eq!(desk.offer(raised, &set(&[]), &us), Admission::Duplicate);
    assert_eq!(desk.queue().len(), 1);
    let lineage = desk
        .lineage(&question)
        .unwrap_or_else(|| panic!("a queued item keeps its lineage"));
    assert_eq!(lineage.derivation.rule, Origin::LowConfidence.as_str());
    assert_eq!(lineage.derivation.violated_assumptions.len(), 1);
    assert_eq!(
        lineage.plan.steps.first(),
        Some(&Step::Acquire {
            action: lineage.action
        })
    );
}

#[test]
fn a_gap_in_an_ineligible_jurisdiction_is_refused_rather_than_ranked_low() {
    let mut desk = desk_with(&[("model-fit", ToolKind::ModelEndpoint)]);
    let admission = desk.offer(low_confidence_gap(), &set(&[]), &set(&["EU"]));
    assert!(
        matches!(admission, Admission::Refused { .. }),
        "{admission:?}"
    );
    assert!(desk.queue().is_empty());
}

#[test]
fn a_gap_whose_tool_is_missing_is_blocked_and_the_tool_becomes_a_build_task_of_its_own() {
    let mut desk = desk_with(&[]);
    let admission = desk.offer(low_confidence_gap(), &set(&[]), &set(&["US"]));
    assert_eq!(
        admission,
        Admission::Blocked {
            tools: vec!["model-fit".to_string()]
        }
    );
    let kinds: Vec<TaskKind> = desk.queue().ranked().iter().map(|e| e.kind()).collect();
    assert!(kinds.contains(&TaskKind::ToolBuild), "{kinds:?}");
    assert_eq!(desk.queue().proposals().len(), 1);
}

/// R12-EXPAND-1021: a tool gap's proposal becomes a registered tool only
/// through `adopt_proposed_tool`, read-only and carrying the gap that asked
/// and the record that the process runs it. Mutation: delete the
/// `self.tools.adopt(..)` call and `get` finds nothing; widen the
/// `proposals()` lookup to accept any name and the unproposed refusal fails.
#[test]
fn a_proposed_tool_is_adopted_read_only_with_its_gap_and_only_when_a_gap_proposed_it() {
    use qip_agents::tools::ToolPermission;
    let mut desk = desk_with(&[]);
    desk.offer(low_confidence_gap(), &set(&[]), &set(&["US"]));
    let name = ToolName::parse("model-fit").unwrap();
    // Premise: the gap proposed the tool and the desk does not hold it.
    assert_eq!(desk.queue().proposals().len(), 1);
    assert!(desk.tools().get(&name).is_none());

    assert!(
        desk.adopt_proposed_tool("never-proposed", "mounted by operator")
            .is_err(),
        "a tool no gap asked for was adopted"
    );
    assert!(desk.adopt_proposed_tool("model-fit", "  ").is_err());
    assert!(desk.tools().get(&name).is_none());

    desk.adopt_proposed_tool("model-fit", "mounted: deepbrain fit desk")
        .unwrap();
    let held = desk.tools().get(&name).unwrap();
    assert_eq!(
        held.scope().iter().copied().collect::<Vec<_>>(),
        vec![ToolPermission::Read]
    );
    let adoption = desk.tools().adoption(&name).unwrap();
    assert_eq!(adoption.mounted(), "mounted: deepbrain fit desk");
    assert!(!adoption.gap().is_empty());
    assert!(
        desk.adopt_proposed_tool("model-fit", "mounted again")
            .is_err(),
        "an adopted tool was adopted twice"
    );
}

#[test]
fn a_started_item_whose_gap_goes_quiet_closes_and_an_unstarted_one_is_withdrawn() {
    let mut desk = desk_with(&[("model-fit", ToolKind::ModelEndpoint)]);
    let us = set(&["US"]);
    let raised = low_confidence_gap();
    let question = question_for(&raised);
    desk.offer(raised, &set(&[]), &us);
    let first = desk.finish_sweep(budget(10)).unwrap_or_default();
    assert_eq!(first.started, vec![question.clone()]);
    // Two sweeps with nothing raised.
    let second = desk.finish_sweep(budget(10)).unwrap_or_default();
    assert!(second.closed.is_empty(), "one quiet sweep is not two");
    let third = desk.finish_sweep(budget(10)).unwrap_or_default();
    assert_eq!(third.closed.len(), 1, "{third:?}");
    assert_eq!(third.closed[0].reason, CloseReason::GapQuiet);
    assert!(desk.queue().is_empty());

    // Unstarted: a zero budget starts nothing, and quiet withdraws it.
    let mut desk = desk_with(&[("model-fit", ToolKind::ModelEndpoint)]);
    desk.offer(low_confidence_gap(), &set(&[]), &us);
    for _ in 0..2 {
        let _ = desk.finish_sweep(budget(0));
    }
    let r = desk.finish_sweep(budget(0)).unwrap_or_default();
    assert_eq!(r.withdrawn.len(), 1, "{r:?}");
    assert!(desk.queue().is_empty());
}

// --- plan, campaign, evaluation, promotion ----------------------------------

#[test]
fn a_synthesised_plan_builds_a_missing_tool_first_and_runs_the_four_environments_in_order() {
    let plan = ResearchPlan::synthesise("q", GapClass::Execution, false);
    assert!(matches!(plan.steps.first(), Some(Step::BuildTool { tool }) if tool == "tick-replay"));
    let environments: Vec<Environment> = plan
        .steps
        .iter()
        .filter_map(|s| match s {
            Step::Run { environment } => Some(*environment),
            _ => None,
        })
        .collect();
    assert_eq!(environments, Environment::ORDER.to_vec());
    assert_eq!(plan.steps.last(), Some(&Step::Decide));
    let ready = ResearchPlan::synthesise("q", GapClass::Execution, true);
    assert!(matches!(ready.steps.first(), Some(Step::Acquire { .. })));
}

fn provenance() -> Provenance {
    Provenance {
        dataset_digest: "sha256:abc".into(),
        lineage: vec!["tape:1".into()],
        seed: 7,
    }
}

fn complete_campaign(question: &str) -> ResearchCampaign {
    let mut c = ResearchCampaign::open(question).unwrap_or_else(|e| panic!("{e}"));
    for env in Environment::ORDER {
        c.record(env, provenance())
            .unwrap_or_else(|e| panic!("{e}"));
    }
    c
}

fn evaluation(question: &str, failing: Option<Criterion>) -> EvaluationRecord {
    let findings = Criterion::ALL
        .iter()
        .map(|c| {
            (
                *c,
                Finding {
                    passed: Some(*c) != failing,
                    evidence: format!("eval:{c:?}"),
                },
            )
        })
        .collect();
    EvaluationRecord::new(question, findings).unwrap_or_else(|e| panic!("{e}"))
}

/// ADR 0142 d3 and d4: the campaign's order is Historical, Simulated,
/// Shadow, Paper, and a paper stage recorded before shadow is refused as out
/// of order. Mutation: restore the old `ORDER` (Paper before Shadow) — the
/// third assertion admits Paper and fails.
#[test]
fn shadow_is_scored_before_paper_and_a_paper_stage_recorded_first_is_refused() {
    assert_eq!(
        Environment::ORDER,
        [
            Environment::Historical,
            Environment::Simulated,
            Environment::Shadow,
            Environment::Paper,
        ]
    );
    let mut c = ResearchCampaign::open("q").unwrap_or_else(|e| panic!("{e}"));
    c.record(Environment::Historical, provenance()).unwrap();
    c.record(Environment::Simulated, provenance()).unwrap();
    assert!(
        c.record(Environment::Paper, provenance()).is_err(),
        "paper before shadow is a candidate acting before it was scored forward"
    );
    assert!(c.ran(Environment::Simulated) && !c.ran(Environment::Shadow));
    c.record(Environment::Shadow, provenance()).unwrap();
    assert!(!c.is_complete(), "three stages are not a complete campaign");
    c.record(Environment::Paper, provenance()).unwrap();
    assert!(c.is_complete());
}

fn fill(at_minutes: i64, error_bps: f64) -> FillResidual {
    FillResidual {
        venue: "XSIM".to_string(),
        at: t0().saturating_add(Duration::from_mins(at_minutes)),
        error_bps,
    }
}

/// Ten historical fills with a 40 bp bias, then `post` fills after the start
/// at `error`, one a minute, each at its own instant.
fn biased_fills(post: usize, error: f64) -> Vec<FillResidual> {
    let mut out: Vec<FillResidual> = (0..10)
        .map(|i| fill(i - 60, if i % 2 == 0 { 35.0 } else { 45.0 }))
        .collect();
    out.extend((0..post).map(|i| fill(i as i64 + 1, error + if i % 2 == 0 { -2.0 } else { 2.0 })));
    out
}

/// A desk with one started fill-residual item at XSIM, and that item's
/// question and lineage, the way the deep brain's loop hands them to the
/// campaign.
fn started_fill_item() -> (String, Lineage) {
    let mut desk = desk_with(&[("model-fit", ToolKind::ModelEndpoint)]);
    let observation = unexplained_residuals(
        &[Residual {
            subject: "XSIM".into(),
            error_bps: 50.0,
        }],
        25.0,
    )
    .unwrap_or_else(|e| panic!("{e}"))
    .remove(0);
    let raised = raise(observation).unwrap_or_else(|e| panic!("{e}"));
    desk.offer(raised, &BTreeSet::new(), &set(&["US"]));
    let report = desk
        .finish_sweep(Budget {
            compute: Decimal::from_int(10),
            capital: Decimal::from_int(10),
        })
        .unwrap_or_else(|e| panic!("{e}"));
    let Some(question) = report.started.first().cloned() else {
        panic!("premise: the residual gap started: {report:?}");
    };
    let Some(lineage) = desk.lineage(&question).cloned() else {
        panic!("premise: a started item has a lineage");
    };
    (question, lineage)
}

fn t0() -> Timestamp {
    Timestamp::from_secs(1_800_000_000)
}

/// ADR 0142 d4 and d5 at the fill-bias campaign. A candidate whose shadow
/// window clears is installed, carries an installation record naming both
/// windows with paper opening after shadow closed, and is scored in paper;
/// one whose paper window then fails carries a withdrawal; one whose shadow
/// does not clear is never installed and has no paper stage; and a campaign
/// whose paper window shares an instant with its shadow window is refused.
/// Mutations: delete the `disjoint_windows(shadow, paper)?` call — the
/// overlapping campaign runs and the `is_err` assertion fails; record the
/// Paper stage unconditionally — the never-installed candidate has four
/// stages and the `is_complete` assertion fails.
#[test]
fn a_campaign_whose_paper_window_overlaps_its_shadow_window_is_refused() {
    let policy = CampaignPolicy::default();
    let (question, lineage) = started_fill_item();
    let run = |fills: &[FillResidual]| {
        run_fill_bias_campaign(
            &question,
            &lineage,
            fills,
            t0(),
            &policy,
            true,
            Decimal::from_int(4),
            Decimal::from_int(48),
        )
    };

    // Installed and promoted: the bias holds in both windows.
    let held = run(&biased_fills(8, 40.0))
        .unwrap_or_else(|e| panic!("{e}"))
        .expect("premise: enough fills on both sides of the start");
    assert!(held.campaign.is_complete(), "{:?}", held.campaign);
    let installation = held
        .installation
        .as_ref()
        .expect("shadow cleared, so the correction was installed");
    assert!(
        installation.shadow_window.1 < installation.paper_window.0,
        "paper opens after shadow closes: {installation:?}"
    );
    assert_eq!(installation.installed_at, installation.shadow_window.1);
    assert!(held.withdrawal.is_none(), "{:?}", held.withdrawal);
    assert_eq!(
        held.campaign
            .stages()
            .iter()
            .map(|(e, _)| *e)
            .collect::<Vec<_>>(),
        Environment::ORDER.to_vec()
    );

    // Installed and withdrawn: the bias holds in shadow and reverses in paper.
    let mut reversing = biased_fills(4, 40.0);
    reversing.extend((0..4).map(|i| fill(i + 5, -40.0)));
    let withdrawn = run(&reversing)
        .unwrap_or_else(|e| panic!("{e}"))
        .expect("premise: enough fills");
    assert!(
        withdrawn.installation.is_some(),
        "shadow cleared: {withdrawn:?}"
    );
    let withdrawal = withdrawn
        .withdrawal
        .as_ref()
        .expect("paper did not clear, so the correction was withdrawn");
    assert!(withdrawal.reason.contains("withdrawn"), "{withdrawal:?}");
    assert!(
        withdrawn
            .evaluation
            .failed()
            .contains(&Criterion::RegimeSensitivity)
    );

    // Never installed: no bias out of sample, so shadow refuses it and there
    // is no paper stage to score.
    let refused = run(&biased_fills(8, 0.0))
        .unwrap_or_else(|e| panic!("{e}"))
        .expect("premise: enough fills");
    assert!(refused.installation.is_none(), "{refused:?}");
    assert!(refused.withdrawal.is_none());
    assert!(
        !refused.campaign.is_complete(),
        "a never-installed candidate has no paper stage"
    );
    assert!(refused.campaign.ran(Environment::Shadow));
    assert!(!refused.campaign.ran(Environment::Paper));
    assert!(
        refused
            .evaluation
            .failed()
            .contains(&Criterion::IncrementalValue)
    );

    // Overlapping: the last shadow fill and the first paper fill share an
    // instant, so the windows are not disjoint and the campaign is refused.
    let mut overlapping = biased_fills(8, 40.0);
    overlapping[13].at = overlapping[14].at;
    assert_eq!(
        overlapping[13].at, overlapping[14].at,
        "premise: the split instant is shared"
    );
    let error = run(&overlapping).expect_err("overlapping windows are refused");
    assert!(error.to_string().contains("disjoint"), "{error}");
}

#[test]
fn a_campaign_refuses_a_stage_out_of_order_and_one_with_no_provenance() {
    let mut c = ResearchCampaign::open("q").unwrap_or_else(|e| panic!("{e}"));
    assert!(c.record(Environment::Paper, provenance()).is_err());
    let blank = Provenance {
        dataset_digest: String::new(),
        ..provenance()
    };
    assert!(c.record(Environment::Historical, blank).is_err());
    assert!(c.record(Environment::Historical, provenance()).is_ok());
    assert!(!c.is_complete());
}

#[test]
fn an_evaluation_missing_any_of_the_nine_criteria_is_refused_by_name() {
    let mut findings: BTreeMap<Criterion, Finding> = Criterion::ALL
        .iter()
        .map(|c| {
            (
                *c,
                Finding {
                    passed: true,
                    evidence: "e".into(),
                },
            )
        })
        .collect();
    assert!(
        EvaluationRecord::new("q", findings.clone()).is_ok(),
        "premise: nine is whole"
    );
    findings.remove(&Criterion::Leakage);
    match EvaluationRecord::new("q", findings) {
        Err(e) => assert!(e.to_string().contains("Leakage"), "{e}"),
        Ok(r) => panic!("an eight-criterion evaluation was admitted: {r:?}"),
    }
}

#[test]
fn proven_research_becomes_a_capability_and_failed_research_records_its_null() {
    let mut desk = desk_with(&[("model-fit", ToolKind::ModelEndpoint)]);
    let us = set(&["US"]);
    let raised = low_confidence_gap();
    let question = question_for(&raised);
    desk.offer(raised.clone(), &set(&[]), &us);
    let _ = desk.finish_sweep(budget(10));
    assert_eq!(
        desk.queue().entry(&question).map(|e| e.state().clone()),
        Some(State::Started)
    );
    let capability = desk
        .conclude(&complete_campaign(&question), &evaluation(&question, None))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(capability.verb, CapabilityVerb::Reason);
    assert!(desk.queue().is_empty());

    // Failure: the null is recorded and the same question is refused next time.
    let mut desk = desk_with(&[("model-fit", ToolKind::ModelEndpoint)]);
    desk.offer(raised.clone(), &set(&[]), &us);
    let _ = desk.finish_sweep(budget(10));
    let refused = desk.conclude(
        &complete_campaign(&question),
        &evaluation(&question, Some(Criterion::Safety)),
    );
    assert!(refused.is_err());
    assert!(matches!(
        desk.offer(raised, &set(&[]), &us),
        Admission::Refused { .. }
    ));
}

fn quantum_research_gap() -> qip_expansion::gap::RaisedGap {
    let observation = Observation {
        trigger: GapTrigger::UnsupportedRequest,
        wanting: vec![Wanting::Compute],
        observation: "a 40-asset allocation the classical solver bounds but does not close".into(),
        affected_domains: vec!["optimization".into()],
        evidence: vec!["solver-gap:portfolio-40".into()],
        severity: 0.6,
        economic_value: Decimal::from_int(5),
        risk_value: Decimal::ZERO,
    };
    let raised = raise(observation).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        raised.signal.gap_class,
        GapClass::ComputeQuantumResearch,
        "premise: this is quantum research"
    );
    raised
}

/// R12-COVERAGE-7175: quantum-assisted research stays a research path. The
/// only road from a quantum-research gap to a capability is the desk's
/// `conclude`, which is `promotion::promote`: all four environments in
/// order, all nine criteria — `IncrementalValue` being the one that asks
/// whether it beat its classical baseline — and even then the capability is
/// `Simulate`, paper and shadow only, never a verb that moves money.
///
/// The failure prevented: a "we used a quantum computer" result that skipped
/// shadow, or that lost to the classical baseline, arriving as capability
/// because the class was exotic enough that nobody wired the gate to it.
///
/// Mutation: in `promote`, drop the `campaign.is_complete()` check and the
/// three-environment campaign is promoted; drop the failed-criteria check and
/// the run that lost to its baseline is promoted.
#[test]
fn quantum_research_reaches_capability_only_through_every_environment_and_criterion() {
    let us = set(&["US"]);
    let started = |raised: &qip_expansion::gap::RaisedGap| {
        let mut desk = desk_with(&[
            ("quantum-backend", ToolKind::QuantumBackend),
            ("classical-solver", ToolKind::Solver),
        ]);
        let admission = desk.offer(raised.clone(), &set(&[]), &us);
        assert!(
            !matches!(admission, Admission::Refused { .. }),
            "premise: the desk admits quantum research: {admission:?}"
        );
        let _ = desk.finish_sweep(budget(10));
        assert_eq!(
            desk.queue()
                .entry(&question_for(raised))
                .map(|e| e.state().clone()),
            Some(State::Started),
            "premise: the research ran"
        );
        desk
    };
    let raised = quantum_research_gap();
    let question = question_for(&raised);

    // Stopped before shadow: refused, whatever the evaluation says.
    let mut three = ResearchCampaign::open(&question).unwrap_or_else(|e| panic!("{e}"));
    for env in &Environment::ORDER[..3] {
        three
            .record(*env, provenance())
            .unwrap_or_else(|e| panic!("{e}"));
    }
    let mut desk = started(&raised);
    match desk.conclude(&three, &evaluation(&question, None)) {
        Err(e) => assert!(e.to_string().contains("3 of 4"), "{e}"),
        Ok(c) => panic!("quantum research promoted without shadow: {c:?}"),
    }

    // Lost to the classical baseline: refused, and the null is recorded.
    let mut desk = started(&raised);
    match desk.conclude(
        &complete_campaign(&question),
        &evaluation(&question, Some(Criterion::IncrementalValue)),
    ) {
        Err(e) => assert!(e.to_string().contains("IncrementalValue"), "{e}"),
        Ok(c) => panic!("quantum research that lost to its baseline was promoted: {c:?}"),
    }

    // All four environments and all nine criteria: a simulation capability,
    // paper and shadow only.
    let mut desk = started(&raised);
    let capability = desk
        .conclude(&complete_campaign(&question), &evaluation(&question, None))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(capability.verb, CapabilityVerb::Simulate);
    assert_eq!(capability.eligibility, "paper and shadow only");
}

fn model_gap(trigger: GapTrigger, observation: &str) -> qip_expansion::gap::RaisedGap {
    raise(Observation {
        trigger,
        wanting: vec![Wanting::Model],
        observation: observation.into(),
        affected_domains: vec!["equities".into()],
        evidence: vec![format!("reading:{observation}")],
        severity: 0.5,
        // Priority multiplies by value per cost, so a zero here zeroes both
        // gaps and the comparison below would be between two zeros.
        economic_value: Decimal::from_int(5),
        risk_value: Decimal::ZERO,
    })
    .unwrap_or_else(|e| panic!("{e}"))
}

/// R12-COVERAGE-7169: the expansion engine ranks what it learns from failure
/// above what merely surprised it. Two model gaps identical in severity,
/// value and reach, one raised by a model drifting (a failure the platform
/// is running) and one by a surprise, are ranked failure first — and the
/// failure is offered second, so it wins while carrying the coverage
/// handicap of being the class's second item.
///
/// A mutation that scored every gap as a non-failure (`criteria_for` with
/// `failure = false`) survived every test in this crate and in the deep
/// brain before this one: ranking from live failure signals was asserted
/// nowhere. Mutation: that one, and the drift ranks below the surprise.
#[test]
fn a_failure_signal_outranks_an_otherwise_identical_surprise_on_the_desk() {
    let surprise = model_gap(GapTrigger::Surprise, "momentum surprised the forecast");
    let drift = model_gap(GapTrigger::ModelDrift, "momentum model drifted");
    assert_eq!(
        surprise.signal.gap_class, drift.signal.gap_class,
        "premise: one class, so only the trigger differs"
    );
    let mut desk = desk_with(&[("model-fit", ToolKind::ModelEndpoint)]);
    let us = set(&["US"]);
    for raised in [surprise.clone(), drift.clone()] {
        let admission = desk.offer(raised, &set(&[]), &us);
        assert!(
            !matches!(admission, Admission::Refused { .. } | Admission::Duplicate),
            "premise: both are queued: {admission:?}"
        );
    }
    let ranked: Vec<&str> = desk
        .queue()
        .ranked()
        .iter()
        .map(|e| e.item().research_question.as_str())
        .collect();
    assert_eq!(ranked.len(), 2, "{ranked:?}");
    assert_eq!(
        ranked[0],
        question_for(&drift),
        "the drifting model was not ranked first: {ranked:?}"
    );
    let priority = |raised: &qip_expansion::gap::RaisedGap| {
        desk.queue()
            .entry(&question_for(raised))
            .map(|e| e.score().priority())
            .unwrap_or_else(|| panic!("queued"))
    };
    assert!(
        priority(&surprise) > 0.0,
        "premise: the surprise has a priority to be outranked"
    );
    assert!(priority(&drift) > priority(&surprise));
}

/// R12-EXPAND-6046: a drifted model raises a `ModelDrift` gap wanting a
/// model, one per reference however many times the learning round listed it,
/// and no drift raises none. Without the detector the trigger had no
/// producer and a retired model's empty slot never reached the curriculum.
///
/// Mutation: return one observation per listed reference (no dedup) and the
/// repeated reference raises two.
#[test]
fn a_drifted_model_raises_one_model_drift_gap_per_reference() {
    assert!(model_drift(&[]).is_empty());
    let raised = model_drift(&[
        "m-a@1".to_string(),
        "m-a@1".to_string(),
        "m-b@2".to_string(),
    ]);
    assert_eq!(raised.len(), 2, "{raised:?}");
    for (observation, reference) in raised.iter().zip(["m-a@1", "m-b@2"]) {
        assert_eq!(observation.trigger, GapTrigger::ModelDrift);
        assert_eq!(observation.wanting, vec![Wanting::Model]);
        assert_eq!(origin_of(observation), "detector:model_drift");
        assert!(
            observation
                .evidence
                .iter()
                .any(|e| *e == format!("model:{reference}"))
        );
    }
}

/// R12-EXPAND-6044: theory deltas are read as revision tasks, one per rule
/// the deltas name, wanting the model and never a source or a link; two
/// deltas against one rule are one task twice as severe as one. Mutation:
/// make `theory_contradictions` group by delta rather than by rule — the
/// shared rule is raised twice and the `len() == 2` assertion fails; or make
/// it want a `Source` — the class assertion fails.
#[test]
fn a_theory_delta_is_a_revision_task_naming_the_rule_and_wanting_the_model() {
    let delta = |hypothesis: &str, rules: &[&str]| TheoryDelta {
        pack: "kernel-hypothesis-rules".into(),
        version: 3,
        rules: rules.iter().map(|r| (*r).to_string()).collect(),
        hypothesis_id: hypothesis.into(),
        proposed_change: format!("review {}", rules.join(", ")),
        contradicting_evidence: vec![
            format!("hypothesis:{hypothesis}"),
            "verdict:vindicated".into(),
        ],
        proposed_at: Timestamp::from_secs(1_760_000_000),
    };
    let deltas = vec![
        delta("HYP-1", &["r61-cash-short-of-one-lot"]),
        delta(
            "HYP-2",
            &[
                "r60-lot-exceeds-position-budget",
                "r61-cash-short-of-one-lot",
            ],
        ),
    ];
    assert!(
        deltas.iter().all(|d| d.validate().is_ok()),
        "premise: both deltas are well-formed"
    );

    let tasks = theory_contradictions(&deltas);
    assert_eq!(tasks.len(), 2, "one task per rule named: {tasks:?}");
    for task in &tasks {
        assert_eq!(task.trigger, GapTrigger::Contradiction);
        assert_eq!(class_of(task), GapClass::Model);
        assert_eq!(task.evidence[0], Origin::TheoryContradiction.as_str());
        assert!(
            task.evidence
                .iter()
                .any(|e| e == "pack:kernel-hypothesis-rules@v3"),
            "{:?}",
            task.evidence
        );
    }
    let cash = tasks
        .iter()
        .find(|t| {
            t.evidence
                .iter()
                .any(|e| e == "rule:r61-cash-short-of-one-lot")
        })
        .expect("the shared rule is one task");
    assert!(
        (cash.severity - 2.0 / 3.0).abs() < 1e-12,
        "two of three contradictions: {cash:?}"
    );
    assert!(
        cash.evidence.iter().any(|e| e == "hypothesis:HYP-1")
            && cash.evidence.iter().any(|e| e == "hypothesis:HYP-2"),
        "both contradicted theses are cited: {:?}",
        cash.evidence
    );
    let lot = tasks
        .iter()
        .find(|t| {
            t.evidence
                .iter()
                .any(|e| e == "rule:r60-lot-exceeds-position-budget")
        })
        .expect("the other rule is its own task");
    assert!((lot.severity - 1.0 / 3.0).abs() < 1e-12, "{lot:?}");
    assert!(
        lot.observation.contains("is not moved"),
        "{}",
        lot.observation
    );
}

/// R12-EXPAND-6031: a synthesised chain is a causal gap carrying its path,
/// hops and sources, severe in proportion to the hops the causal graph does
/// not claim, and a chain claimed end to end is not raised at all. Mutation:
/// drop the `unclaimed_hops() > 0` filter — the claimed chain is raised and
/// the `len() == 2` assertion fails; or want a `Source` — the class fails.
#[test]
fn a_cross_domain_chain_is_a_causal_gap_severe_by_its_unclaimed_hops_and_a_claimed_chain_is_not() {
    let chain = |path: &[&str], claimed: usize| CrossDomainHypothesis {
        subject: path[0].into(),
        path: path.iter().map(|p| (*p).to_string()).collect(),
        edges: vec!["in_industry".into(), "produces_commodity".into()],
        domains: vec!["companies".into(), "industry".into(), "commodities".into()],
        strength: 0.7,
        sources: vec!["reference".into(), "research".into()],
        causally_claimed_hops: claimed,
        synthesised_at: Timestamp::from_secs(1_760_000_000),
    };
    let chains = vec![
        chain(&["ent-a", "ind-x", "cmdty-1"], 0),
        chain(&["ent-b", "ind-y", "cmdty-2"], 1),
        chain(&["ent-c", "ind-z", "cmdty-3"], 2),
    ];
    assert!(
        chains.iter().all(|c| c.validate().is_ok()),
        "premise: every chain is well-formed"
    );

    let gaps = cross_domain_links(&chains);
    assert_eq!(
        gaps.len(),
        2,
        "the fully claimed chain is not raised: {gaps:?}"
    );
    for gap in &gaps {
        assert_eq!(gap.trigger, GapTrigger::LowConfidence);
        assert_eq!(class_of(gap), GapClass::Causal);
        assert_eq!(gap.evidence[0], Origin::CrossDomainSynthesis.as_str());
        assert!(
            gap.evidence
                .iter()
                .any(|e| e == "edges:in_industry,produces_commodity"),
            "{:?}",
            gap.evidence
        );
        assert!(
            gap.evidence.iter().any(|e| e == "source:research"),
            "{:?}",
            gap.evidence
        );
    }
    assert!(
        (gaps[0].severity - 1.0).abs() < 1e-12,
        "nothing claimed: {:?}",
        gaps[0]
    );
    assert!(
        gaps[0]
            .evidence
            .iter()
            .any(|e| e == "path:ent-a>ind-x>cmdty-1"),
        "{:?}",
        gaps[0].evidence
    );
    assert!(
        (gaps[1].severity - 0.5).abs() < 1e-12,
        "one of two hops claimed: {:?}",
        gaps[1]
    );
}

/// R12-EXPAND-6035: a campaign that ran leaves a validated experiment pack
/// naming its hypothesis, the feature it built, the backtest it was fitted
/// on (the Historical stage's digest and sample count, the Shadow window's
/// forward improvement), every criterion's finding, the experiment
/// references and what it proposes; a campaign whose shadow failed packs
/// its failure and proposes nothing. Mutation: in
/// `CampaignResult::experiment_pack` take `backtest_samples` from
/// `self.correction.ops` (one) rather than `fitted_on` — the sample
/// assertion fails; skip `pack.validate()` and return a zero-sample pack —
/// the `validate` assertion fails.
#[test]
fn a_campaign_produces_a_validated_experiment_pack_with_its_backtest_result() {
    let policy = CampaignPolicy::default();
    let (question, lineage) = started_fill_item();
    let run = |fills: &[FillResidual]| {
        run_fill_bias_campaign(
            &question,
            &lineage,
            fills,
            t0(),
            &policy,
            true,
            Decimal::from_int(4),
            Decimal::from_int(48),
        )
        .unwrap_or_else(|e| panic!("{e}"))
        .expect("premise: enough fills on both sides of the start")
    };
    let held = run(&biased_fills(8, 40.0));
    assert!(
        held.installation.is_some() && held.campaign.is_complete(),
        "premise: the bias held and the campaign ran every stage"
    );

    let pack = held.experiment_pack(t0()).unwrap_or_else(|e| panic!("{e}"));
    pack.validate().unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(pack.campaign_id, held.campaign.id().unwrap());
    assert_eq!(pack.hypothesis, question);
    assert!(
        pack.feature.contains("`XSIM`") && pack.feature.contains("40.0 bp"),
        "the feature names the venue and the fitted bias: {}",
        pack.feature
    );
    let historical_digest = &held.campaign.stages()[0].1.dataset_digest;
    assert_eq!(held.campaign.stages()[0].0, Environment::Historical);
    assert_eq!(
        &pack.backtest_digest, historical_digest,
        "the backtest is the dataset the correction was fitted on"
    );
    assert_eq!(pack.backtest_samples, 10, "the ten historical fills");
    assert!(
        (pack.backtest_improvement_bps - held.shadow_improvement_bps).abs() < 1e-12,
        "the forward improvement is the shadow window's"
    );
    assert_eq!(
        pack.findings.len(),
        9,
        "one finding per criterion: {:?}",
        pack.findings
    );
    assert!(
        pack.findings
            .iter()
            .any(|f| f.starts_with("calibration: passed")),
        "{:?}",
        pack.findings
    );
    assert_eq!(pack.failures().count(), 0, "{:?}", pack.findings);
    assert_eq!(
        pack.experiments,
        held.campaign.experiment_refs().unwrap(),
        "the experiment references are the campaign's"
    );
    assert!(
        pack.proposal.starts_with("install a 40.0 bp"),
        "{}",
        pack.proposal
    );

    // The bias vanishes after the start: shadow does not clear, nothing is
    // installed, and the pack says so.
    let failed = run(&biased_fills(8, 0.0));
    assert!(
        failed.installation.is_none(),
        "premise: a vanished bias clears no shadow window"
    );
    let pack = failed
        .experiment_pack(t0())
        .unwrap_or_else(|e| panic!("{e}"));
    pack.validate().unwrap_or_else(|e| panic!("{e}"));
    assert!(pack.proposal.starts_with("none:"), "{}", pack.proposal);
    assert!(
        pack.backtest_improvement_bps < policy.min_improvement_bps,
        "{}",
        pack.backtest_improvement_bps
    );
    assert!(
        pack.failures().count() > 0,
        "a campaign that cleared no bar packs at least one failed criterion: {:?}",
        pack.findings
    );
}

/// R12-EXPAND-6066: failed sagas at one venue are one execution gap naming
/// the venue and every record, and a venue with none raises nothing.
/// Mutation: group by record instead of venue; the `len() == 2` assertion
/// fails.
#[test]
fn failed_sagas_at_one_venue_are_one_execution_gap_citing_every_record() {
    use qip_expansion::detectors::failed_sagas;
    let sagas: Vec<(String, String)> = [
        ("XNYS", "XNYS:g1"),
        ("XNYS", "XNYS:g2"),
        ("XLON", "XLON:g3"),
    ]
    .iter()
    .map(|(v, r)| (v.to_string(), r.to_string()))
    .collect();
    let observations = failed_sagas(&sagas);
    assert_eq!(observations.len(), 2, "{observations:#?}");
    assert!(failed_sagas(&[]).is_empty());
}
