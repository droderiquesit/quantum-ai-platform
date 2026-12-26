//! `qip_contracts::replay::{PassMarker, ReplayManifest}` — the reproducibility
//! hash a replay run checks itself against, and the applied readings
//! (journal pressure, the polled halt flag, the region wire) that reach the
//! digest chain without being one of replay's exogenous inputs.

// In a test the assertion is the deliverable; the workspace denies
// `panic_in_result_fn` for production code, where it would be a bug.
#![allow(clippy::panic_in_result_fn)]

use qip_contracts::replay::{
    AppliedReadings, ControlPosition, FeatureDigest, InstrumentDigest, PassMarker, PressureRecord,
    ReplayAssumptions, ReplayManifest, ReplayScope, WireRecord,
};
use qip_core::EventId;
use qip_core::error::Result;
use std::collections::BTreeMap;

fn marker() -> PassMarker {
    PassMarker {
        cell: "nynj".to_string(),
        session: "session-2026-09-25T00".to_string(),
        pass: 7,
        now_ns: 1_760_000_000_000_000_000,
        tape_digest: "tape-digest-abc".to_string(),
        tape_from: 100,
        tape_to: 140,
        control: vec![ControlPosition::new(
            "policy",
            0,
            12,
            EventId::from_string("evt-00000000000000000000000001"),
        )],
        readings: AppliedReadings::default(),
        config_digest: "config-digest-1".to_string(),
        plan_digest: "plan-digest-1".to_string(),
        gateway_seed: 42,
        binary_version: "qip-edge-node@sha256:deadbeef".to_string(),
    }
}

#[test]
fn a_replay_manifest_hash_changes_when_any_input_seed_or_digest_changes() -> Result<()> {
    let base = marker();
    let base_manifest = ReplayManifest::new(base.clone(), assumptions(), versions())?;

    // Premise: two manifests built from an *independently cloned* but
    // identical marker agree, so a difference asserted below is attributable
    // to the field that changed rather than to nondeterminism in the hash
    // itself.
    let repeat = ReplayManifest::new(base.clone(), assumptions(), versions())?;
    assert_eq!(
        repeat.reproducibility_hash(),
        base_manifest.reproducibility_hash(),
        "hashing an identical marker twice gave two different answers"
    );

    let mut different_seed = base.clone();
    different_seed.gateway_seed += 1;
    assert_ne!(
        ReplayManifest::new(different_seed, assumptions(), versions())?.reproducibility_hash(),
        base_manifest.reproducibility_hash(),
        "changing gateway_seed did not change the reproducibility hash"
    );

    let mut different_tape = base.clone();
    different_tape.tape_digest = "a-different-tape-digest".to_string();
    assert_ne!(
        ReplayManifest::new(different_tape, assumptions(), versions())?.reproducibility_hash(),
        base_manifest.reproducibility_hash(),
        "changing tape_digest did not change the reproducibility hash"
    );

    let mut different_config = base.clone();
    different_config.config_digest = "a-different-config-digest".to_string();
    assert_ne!(
        ReplayManifest::new(different_config, assumptions(), versions())?.reproducibility_hash(),
        base_manifest.reproducibility_hash(),
        "changing config_digest did not change the reproducibility hash"
    );

    let mut different_plan = base;
    different_plan.plan_digest = "a-different-plan-digest".to_string();
    assert_ne!(
        ReplayManifest::new(different_plan, assumptions(), versions())?.reproducibility_hash(),
        base_manifest.reproducibility_hash(),
        "changing plan_digest did not change the reproducibility hash"
    );
    Ok(())
}

#[test]
fn a_pass_marker_hash_changes_when_an_applied_pressure_or_wire_reading_changes() -> Result<()> {
    let base = marker();
    let base_hash = ReplayManifest::hash_of(&base)?;

    // Premise: hashing the same marker twice agrees, so a difference below is
    // attributable to the reading that changed.
    assert_eq!(
        ReplayManifest::hash_of(&base)?,
        base_hash,
        "hashing an identical marker twice gave two different answers"
    );
    assert!(
        base.readings == AppliedReadings::default(),
        "premise: the baseline marker carries no readings, so the changes \
         below are additions rather than edits to an existing value"
    );

    let mut journal_changed = base.clone();
    journal_changed.readings.journal_pressure =
        Some(PressureRecord::new("red", "queue depth 900k events"));
    assert_ne!(
        ReplayManifest::hash_of(&journal_changed)?,
        base_hash,
        "an applied journal-pressure reading did not move the reproducibility hash"
    );

    let mut halt_changed = base.clone();
    halt_changed.readings.halt_flag =
        Some(WireRecord::new("engaged", "operator halt file present"));
    assert_ne!(
        ReplayManifest::hash_of(&halt_changed)?,
        base_hash,
        "an applied polled-halt reading did not move the reproducibility hash"
    );

    let mut region_changed = base;
    region_changed.readings.region_wire = Some(WireRecord::new("narrowed", "share capped at 0.4"));
    assert_ne!(
        ReplayManifest::hash_of(&region_changed)?,
        base_hash,
        "an applied region-wire reading did not move the reproducibility hash"
    );
    Ok(())
}

fn assumptions() -> ReplayAssumptions {
    ReplayAssumptions {
        clock: "the pass clock reading".to_string(),
        latency: "none: every offset is zero".to_string(),
        queue: "price-time priority on the simulated book".to_string(),
        fill: "the matching engine's own fills at the resting price".to_string(),
        impact: "none modelled".to_string(),
    }
}

fn versions() -> BTreeMap<String, String> {
    BTreeMap::from([("fill".to_string(), "sim-exchange-1".to_string())])
}

/// Mutation: store `assumptions: None` in `ReplayManifest::new` — a manifest
/// can be built without stating what it assumed, and the assertion fails.
/// Mutation: make `hash_with` ignore `assumptions` (hash the marker alone) —
/// two runs under different fill assumptions share a reproducibility hash.
#[test]
fn a_manifest_states_its_assumptions_and_model_versions_and_a_change_to_either_changes_the_hash()
-> Result<()> {
    let stated = ReplayManifest::new(marker(), assumptions(), versions())?;
    assert!(
        stated.assumptions().is_some(),
        "ReplayManifest::new must state the assumptions: there is no bare constructor"
    );
    let text = serde_json::to_string(&stated)?;
    assert!(
        text.contains("assumptions") && text.contains("model_versions"),
        "a manifest states its assumptions and model versions on the wire"
    );
    assert!(stated.is_consistent()?);
    assert_eq!(
        ReplayManifest::with_assumptions(marker(), assumptions(), versions())?,
        stated,
        "the two constructors build the same required-fields manifest"
    );
    let mut other_fill = assumptions();
    other_fill.fill = "every order fills in full at the touch".to_string();
    assert_ne!(
        ReplayManifest::with_assumptions(marker(), other_fill, versions())?.reproducibility_hash(),
        stated.reproducibility_hash()
    );
    let mut other_versions = versions();
    other_versions.insert("fill".to_string(), "sim-exchange-2".to_string());
    assert_ne!(
        ReplayManifest::with_assumptions(marker(), assumptions(), other_versions)?
            .reproducibility_hash(),
        stated.reproducibility_hash()
    );

    let back: ReplayManifest = serde_json::from_str(&serde_json::to_string(&stated)?)?;
    assert_eq!(back, stated);
    assert_eq!(back.assumptions(), Some(&assumptions()));
    assert_eq!(back.model_versions(), &versions());
    assert!(back.is_consistent()?);
    // Altering an assumption after the hash was taken is caught.
    let altered = serde_json::to_string(&stated)?.replace("none modelled", "linear impact");
    assert!(!serde_json::from_str::<ReplayManifest>(&altered)?.is_consistent()?);
    Ok(())
}

#[test]
fn a_blank_assumption_or_a_missing_model_version_is_refused_naming_what_is_missing() {
    // Premise: the complete statement is accepted.
    assert!(ReplayManifest::with_assumptions(marker(), assumptions(), versions()).is_ok());
    type Edit = fn(&mut ReplayAssumptions);
    let edits: [(&str, Edit); 5] = [
        ("clock", |a| a.clock = " ".to_string()),
        ("latency", |a| a.latency.clear()),
        ("queue", |a| a.queue.clear()),
        ("fill", |a| a.fill.clear()),
        ("impact", |a| a.impact.clear()),
    ];
    for (name, blank) in edits {
        let mut broken = assumptions();
        blank(&mut broken);
        let refused = ReplayManifest::with_assumptions(marker(), broken, versions())
            .expect_err("a blank assumption must be refused");
        assert!(
            refused.message().contains(&format!("no {name} assumption")),
            "{name}: {}",
            refused.message()
        );
    }
    assert!(
        ReplayManifest::with_assumptions(marker(), assumptions(), BTreeMap::new()).is_err(),
        "no model versions stated"
    );
    let blank_version = BTreeMap::from([("fill".to_string(), String::new())]);
    assert!(ReplayManifest::with_assumptions(marker(), assumptions(), blank_version).is_err());
}

/// Mutation: put `#[serde(default)]` back on the wire form's `assumptions` —
/// a manifest stripped of them reads back as one that never stated them.
#[test]
fn a_manifest_read_off_the_wire_missing_any_field_is_refused_and_a_complete_one_round_trips_every_field()
-> Result<()> {
    // The failure this prevents: until 2026-10-25 `assumptions` and
    // `model_versions` were `#[serde(default)]`, so a manifest that lost them
    // between brains was read back as one that had never stated them, and a
    // replay "reproduced" a run under a fill model nobody could name.
    let stated = ReplayManifest::with_assumptions(marker(), assumptions(), versions())?;
    let whole: serde_json::Value = serde_json::to_value(&stated)?;

    // Premise: the complete manifest round-trips, every field preserved.
    let back: ReplayManifest = serde_json::from_value(whole.clone())?;
    assert_eq!(back, stated);
    assert_eq!(back.marker(), &marker());
    assert_eq!(back.reproducibility_hash(), stated.reproducibility_hash());

    let top = whole
        .as_object()
        .ok_or_else(|| qip_core::error::Error::invalid("a manifest encodes as an object"))?;
    assert_eq!(top.len(), 4, "premise: four top-level fields: {top:?}");
    for field in top.keys() {
        let mut missing = whole.clone();
        if let Some(object) = missing.as_object_mut() {
            object.remove(field);
        }
        let refused = serde_json::from_value::<ReplayManifest>(missing);
        assert!(refused.is_err(), "a manifest missing {field} was read back");
    }
    let marker_fields: Vec<String> = whole["marker"]
        .as_object()
        .map(|object| object.keys().cloned().collect())
        .unwrap_or_default();
    assert!(marker_fields.len() >= 13, "premise: {marker_fields:?}");
    for field in &marker_fields {
        let mut missing = whole.clone();
        if let Some(object) = missing["marker"].as_object_mut() {
            object.remove(field);
        }
        assert!(
            serde_json::from_value::<ReplayManifest>(missing).is_err(),
            "a manifest whose marker is missing {field} was read back"
        );
    }

    // Nested AppliedReadings keys are required too (R12-CONTRACT-7073): an
    // absent reading is an omission, not "wire unconfigured" (which is an
    // explicit null). `custody_statement` stays optional for old markers.
    for field in ["journal_pressure", "halt_flag", "region_wire"] {
        let mut missing = whole.clone();
        if let Some(readings) = missing["marker"]["readings"].as_object_mut() {
            readings.remove(field);
        }
        let refused = serde_json::from_value::<ReplayManifest>(missing)
            .expect_err("a manifest whose readings omit an applied reading must be refused");
        assert!(
            refused.to_string().contains(field),
            "the refusal names {field}: {refused}"
        );
    }
    let mut null_readings = whole.clone();
    null_readings["marker"]["readings"] = serde_json::json!({
        "journal_pressure": null,
        "halt_flag": null,
        "region_wire": null
    });
    assert!(
        serde_json::from_value::<ReplayManifest>(null_readings).is_ok(),
        "explicit nulls are readings and must decode for markers without these wires"
    );

    // Present but empty is refused as `with_assumptions` refuses it.
    let mut blank = whole.clone();
    blank["assumptions"]["fill"] = serde_json::Value::String(String::new());
    let refused = serde_json::from_value::<ReplayManifest>(blank)
        .err()
        .map(|error| error.to_string())
        .unwrap_or_default();
    assert!(refused.contains("no fill assumption"), "{refused}");
    let mut unversioned = whole;
    unversioned["model_versions"] = serde_json::json!({});
    assert!(serde_json::from_value::<ReplayManifest>(unversioned).is_err());
    Ok(())
}

fn scope() -> ReplayScope {
    ReplayScope {
        universe: ["NWSC".to_string(), "VNTG".to_string()].into(),
        from_ns: 1_760_000_000_000_000_000,
        to_ns: 1_760_000_060_000_000_000,
    }
}

fn digest(subjects: &[&str], applied: u64, from_ns: i64, to_ns: i64) -> FeatureDigest {
    FeatureDigest {
        cell: "nynj".to_string(),
        session: "session-1".to_string(),
        pass: 1,
        now_ns: to_ns,
        instruments: subjects
            .iter()
            .map(|subject| InstrumentDigest {
                subject: (*subject).to_string(),
                features: Vec::new(),
            })
            .collect(),
        ticks: 0,
        applied,
        applied_from_ns: from_ns,
        applied_to_ns: to_ns,
        applied_digest: String::new(),
        market_state: None,
    }
}

/// R12-CONTRACT-7073, ADR 0429's additive change: a manifest can state the
/// universe and the event-time window it covered, and either is part of what
/// is reproduced.
///
/// Mutation: make `hash_scoped` ignore its `scope` argument and a run over
/// another universe or window shares the unscoped manifest's hash, failing
/// the three `assert_ne!`s below.
#[test]
fn a_manifest_states_its_universe_and_window_and_a_change_to_either_changes_the_hash() -> Result<()>
{
    let plain = ReplayManifest::with_assumptions(marker(), assumptions(), versions())?;
    assert!(
        plain.scope().is_none(),
        "premise: an unscoped manifest states none"
    );
    let text = serde_json::to_string(&plain)?;
    assert!(
        !text.contains("\"scope\""),
        "a manifest that states no scope must encode as it always did: {text}"
    );
    assert_eq!(
        plain.reproducibility_hash(),
        ReplayManifest::hash_with(&marker(), Some(&assumptions()), &versions())?,
        "premise: an unscoped manifest hashes as it did before scopes existed"
    );

    let scoped = plain.clone().with_scope(scope())?;
    assert!(scoped.is_consistent()?);
    assert_ne!(scoped.reproducibility_hash(), plain.reproducibility_hash());
    let mut other_universe = scope();
    other_universe.universe.insert("MRDN".to_string());
    assert_ne!(
        plain
            .clone()
            .with_scope(other_universe)?
            .reproducibility_hash(),
        scoped.reproducibility_hash(),
        "a wider universe is another experiment"
    );
    let mut other_window = scope();
    other_window.to_ns += 1;
    assert_ne!(
        plain.with_scope(other_window)?.reproducibility_hash(),
        scoped.reproducibility_hash(),
        "a longer window is another experiment"
    );

    let back: ReplayManifest = serde_json::from_str(&serde_json::to_string(&scoped)?)?;
    assert_eq!(back, scoped);
    assert_eq!(back.scope(), Some(&scope()));
    assert!(back.is_consistent()?);
    let altered = serde_json::to_string(&scoped)?.replace("VNTG", "ATFB");
    assert!(
        !serde_json::from_str::<ReplayManifest>(&altered)?.is_consistent()?,
        "a universe edited after the hash was taken verified"
    );
    Ok(())
}

#[test]
fn an_empty_blank_or_backwards_scope_is_refused_by_name_on_the_builder_and_on_the_wire()
-> Result<()> {
    let base = ReplayManifest::with_assumptions(marker(), assumptions(), versions())?;
    assert!(
        base.clone().with_scope(scope()).is_ok(),
        "premise: a whole scope is accepted"
    );
    let mut empty = scope();
    empty.universe.clear();
    let mut blank = scope();
    blank.universe.insert("  ".to_string());
    let mut backwards = scope();
    backwards.from_ns = backwards.to_ns + 1;
    for (name, bad, needle) in [
        ("empty", empty, "names no instrument"),
        ("blank", blank, "names no instrument"),
        ("backwards", backwards, "runs backwards"),
    ] {
        let refused = base
            .clone()
            .with_scope(bad.clone())
            .expect_err("a bad scope must be refused");
        assert!(
            refused.message().contains(needle),
            "{name}: {}",
            refused.message()
        );
        // The same scope smuggled in on the wire is refused too: building one
        // good manifest and editing its scope must not read back.
        let mut wire = serde_json::to_value(base.clone().with_scope(scope())?)?;
        wire["scope"] = serde_json::to_value(&bad)?;
        assert!(
            serde_json::from_value::<ReplayManifest>(wire).is_err(),
            "{name}: a bad scope was read off the wire"
        );
    }
    Ok(())
}

/// Mutation: let `from_digests` take every digest's window, no-tape ones
/// included, and the window starts at zero, failing the `from_ns` assertion.
#[test]
fn a_scope_is_filled_from_the_feature_digests_the_universe_united_and_the_window_taken_over_applied_passes_only()
-> Result<()> {
    let digests = [
        digest(&["NWSC", "VNTG"], 3, 200, 300),
        // A pass that applied no tape: its zero window is "no tape", not the
        // epoch, and must not drag the window's start to zero.
        digest(&["MRDN"], 0, 0, 0),
        digest(&["NWSC"], 2, 150, 250),
    ];
    let scope = ReplayScope::from_digests(&digests)?;
    assert_eq!(
        scope.universe,
        ["MRDN".to_string(), "NWSC".to_string(), "VNTG".to_string()].into()
    );
    assert_eq!((scope.from_ns, scope.to_ns), (150, 300));
    let refused = ReplayScope::from_digests(&[digest(&["NWSC"], 0, 0, 0)])
        .expect_err("a run that applied nothing has no window");
    assert!(
        refused.message().contains("no feature digest applied"),
        "{}",
        refused.message()
    );
    assert!(ReplayScope::from_digests(&[]).is_err(), "no digests at all");
    Ok(())
}

/// Mutation: delete the per-digest inversion check in `ReplayScope::from_digests`
/// and the inverted digest is folded into the union, so this test sees a scope
/// where it expects a refusal.
#[test]
fn a_feature_digest_whose_own_window_runs_backwards_is_refused_not_folded_into_the_scope()
-> Result<()> {
    let whole = [digest(&["NWSC"], 3, 100, 200)];
    assert!(
        ReplayScope::from_digests(&whole).is_ok(),
        "premise: a whole digest is accepted"
    );
    let refused = ReplayScope::from_digests(&[
        digest(&["NWSC"], 3, 100, 200),
        // From 500 to 50 would, folded, have made the union 50..200 and
        // looked like a run that started at 50.
        digest(&["VNTG"], 2, 500, 50),
    ])
    .expect_err("an inverted digest must be refused");
    assert!(
        refused.message().contains("runs backwards"),
        "{}",
        refused.message()
    );
    Ok(())
}
