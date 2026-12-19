//! Every input a reflex cell reads has a declared degradation envelope — a
//! freshness bound and what its stale and lost readings do to size — and a
//! table missing one is refused at configuration (R12-RES-8026).
//!
//! The failure these prevent: a cell depending on an input whose loss nobody
//! decided behaves however the surrounding code happens to fall. Until this
//! suite the envelope was spread across four configuration fields and a
//! contract table, and nothing refused a cell for which one of them said
//! nothing.

#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_contracts::degradation::{Capability, DegradationState, Freshness};
use qip_contracts::policy::PolicyItem;
use qip_contracts::venue::VenueId;
use qip_core::error::Result;
use qip_core::{Decimal, Duration, dec};
use qip_edge::cell::{Cell, CellConfig};
use qip_edge::degradation::{DegradationEnvelope, EnvelopeRow, FreshnessBound};
use qip_feature_dag::engine::FeatureEngine;
use qip_feature_dag::state::MarketState;
use qip_routing::health::HealthPolicy;
use std::collections::BTreeSet;

fn features() -> FeatureEngine {
    FeatureEngine::new(MarketState::default(), Duration::from_secs(5))
}

/// A cell configuration that reads every input a cell can: the journal wire,
/// armed with the spool heartbeat bound the node states, adds the ledger row
/// and venue health the session row.
fn full_config() -> CellConfig {
    CellConfig::new("london-1", "europe-west2")
        .with_venue(VenueId::new("XLON"))
        .with_journal_heartbeat(Duration::from_secs(2))
        .expect("a positive heartbeat bound")
        .with_venue_health(HealthPolicy::default())
        .with_drop_copy_reconciliation()
}

/// A configuration reading every input a cell can: [`full_config`] plus the
/// custody reading a node arms with `CellConfig::with_custody_statements`
/// (ADR 0242), which adds the one row whose bound is the node's statement
/// reading. Kept apart from [`full_config`] because the stray-row test below
/// offers custody as the row a cell does not read.
fn every_input_config() -> CellConfig {
    full_config()
        .with_custody_statements(Duration::from_secs(300))
        .expect("a positive statement period")
}

/// The capabilities that are never a cell's input, by the module's own
/// statement: counterfactual scoring never ships and the self-model is the
/// centre's alone.
const NEVER_A_CELL_INPUT: [Capability; 2] =
    [Capability::CounterfactualScoring, Capability::SelfModel];

/// What a row's two multipliers must be: the contract's own sizing with that
/// row alone narrowed — the cognitive rows through
/// `DegradationState::sizing_multiplier`, the dependency rows through
/// `dependency_row_multiplier`, ingestion one because the `stale_book` gate
/// refuses the stale book whole.
fn contract_multipliers(capability: Capability) -> (Decimal, Decimal) {
    if capability == Capability::Ingestion {
        return (Decimal::ONE, Decimal::ONE);
    }
    let at = |freshness: Freshness| {
        let mut state = DegradationState::fully_available();
        state.observe(capability, freshness);
        if capability.is_dependency() {
            state.dependency_row_multiplier(capability)
        } else {
            state.sizing_multiplier()
        }
    };
    (at(Freshness::Stale), at(Freshness::Unavailable))
}

/// Every input a cell can read has a row, and each row's bound and
/// multipliers are the configuration's and the contract's own values — not
/// re-validated here, which `DegradationEnvelope::new` already does, but
/// stated, so a table that derives a wrong bound or swaps a row's multipliers
/// fails. Premise: the configuration reads every input a cell can (twelve
/// capabilities less the two that are never a cell's), so the comparison is
/// over every row and not a convenient subset; until 2026-11-29 this premise
/// said nine and left custody, which no test built, out of it.
///
/// Mutations: give the feed row the clock's bound in `rows_for`; swap the
/// clock row's multipliers; drop the custody row; each fails here.
#[test]
fn every_input_a_cell_reads_has_a_row_with_a_freshness_bound_and_a_multiplier() -> Result<()> {
    let config = every_input_config();
    let required = DegradationEnvelope::dependencies_of(&config);
    // The drop copy is a cell's input and not one of the contract's sizing
    // dependencies: its loss halts rather than narrows (round 9).
    let every: BTreeSet<Capability> = Capability::all()
        .into_iter()
        .chain(Capability::dependencies())
        .chain([Capability::DropCopy])
        .collect();
    assert_eq!(
        every.len(),
        13,
        "premise: the contract names thirteen capabilities"
    );
    let expected: BTreeSet<Capability> = every
        .iter()
        .copied()
        .filter(|c| !NEVER_A_CELL_INPUT.contains(c))
        .collect();
    assert_eq!(
        required, expected,
        "the premise failed: this configuration does not read every input a cell can"
    );
    let cell = Cell::new(config.clone(), features())?;
    let envelope = cell.degradation_envelope();
    assert_eq!(
        envelope.rows().keys().copied().collect::<BTreeSet<_>>(),
        required,
        "the assembled cell's table and its dependencies disagree"
    );
    let ttl = |capability: Capability| {
        PolicyItem::all()
            .into_iter()
            .find(|item| item.capability() == Some(capability))
            .map(|item| item.time_to_live())
            .expect("a payload slot feeds every cognitive row a cell reads")
    };
    let shortest = [
        Capability::CausalGraph,
        Capability::EpisodicMemory,
        Capability::BeliefState,
    ]
    .into_iter()
    .map(ttl)
    .min()
    .expect("three slots");
    let quarantine = HealthPolicy::default().quarantine_for;
    for (capability, row) in envelope.rows() {
        let bound = match capability {
            Capability::CausalGraph | Capability::EpisodicMemory | Capability::BeliefState => {
                FreshnessBound::Age(ttl(*capability))
            }
            Capability::Fabric => FreshnessBound::DerivedFromPayload(shortest),
            Capability::Ingestion => FreshnessBound::PerBook {
                on_sequence_gap: qip_edge::cell::GATE_STALE_BOOK,
                silent_after: config.max_staleness,
                on_silent_feed: qip_edge::cell::GATE_SILENT_FEED,
            },
            Capability::Feed => FreshnessBound::Age(config.max_staleness),
            Capability::Clock => FreshnessBound::Lead(config.max_clock_skew),
            Capability::Ledger => FreshnessBound::SpoolHeartbeat(Duration::from_secs(2)),
            Capability::Custody => FreshnessBound::StatementPeriods {
                stale_after: Duration::from_secs(2 * 300),
                unavailable_after: Duration::from_secs(4 * 300),
            },
            Capability::VenueSession => FreshnessBound::Quarantine(quarantine),
            Capability::DropCopy => FreshnessBound::Agreement,
            other => panic!("{} has a row and is never a cell's input", other.as_str()),
        };
        assert_eq!(row.bound, bound, "{}'s bound", capability.as_str());
        assert_eq!(
            (row.stale, row.unavailable),
            contract_multipliers(*capability),
            "{}'s multipliers are not the contract's",
            capability.as_str()
        );
    }
    // Spot values, so a contract change that moved them is seen here too.
    let feed = envelope.row(Capability::Feed).expect("a feed row");
    assert_eq!(feed.bound, FreshnessBound::Age(Duration::from_secs(5)));
    assert_eq!((feed.stale, feed.unavailable), (dec!("1"), dec!("0")));
    let clock = envelope.row(Capability::Clock).expect("a clock row");
    assert_eq!(
        (clock.stale, clock.unavailable),
        (dec!("0.75"), dec!("0.5"))
    );
    Ok(())
}

/// A multiplier above one widens a degraded pass beyond a healthy one, and a
/// negative one inverts its side; each is refused, and on its own disjunct:
/// the widened feed row keeps `unavailable <= stale`, and the negative clock
/// row keeps `stale <= 1`. Until 2026-11-29 no test offered either value, so
/// deleting both disjuncts left the suite green.
///
/// Mutations: delete `row.stale > Decimal::ONE ||`, or
/// `row.unavailable.is_negative() ||`, in `DegradationEnvelope::new`; each
/// fails here.
#[test]
fn a_row_that_widens_a_stale_input_or_sizes_a_lost_one_below_zero_is_refused() {
    let config = full_config();
    let required = DegradationEnvelope::dependencies_of(&config);
    assert!(
        DegradationEnvelope::new(&required, DegradationEnvelope::rows_for(&config)).is_ok(),
        "premise: the unaltered table is admitted"
    );
    for (capability, stale, unavailable) in [
        (Capability::Feed, dec!("1.5"), dec!("0")),
        (Capability::Clock, dec!("0.75"), dec!("-0.5")),
    ] {
        let mut rows = DegradationEnvelope::rows_for(&config);
        let row = rows.get_mut(&capability).expect("premise: the row exists");
        row.stale = stale;
        row.unavailable = unavailable;
        assert!(
            unavailable <= stale,
            "premise: only the tested disjunct is broken"
        );
        let error = DegradationEnvelope::new(&required, rows).expect_err(&format!(
            "{} sized stale at {stale} and lost at {unavailable} was admitted",
            capability.as_str()
        ));
        assert!(
            error
                .message()
                .contains(&format!("row for {} sizes", capability.as_str())),
            "{}",
            error.message()
        );
    }
}

#[test]
fn a_cell_without_the_journal_wire_or_venue_health_declares_no_row_for_what_it_cannot_read()
-> Result<()> {
    let config = CellConfig::new("london-1", "europe-west2").with_venue(VenueId::new("XLON"));
    let cell = Cell::new(config, features())?;
    let envelope = cell.degradation_envelope();
    assert!(envelope.row(Capability::Feed).is_some(), "premise");
    assert_eq!(envelope.row(Capability::Ledger), None);
    assert_eq!(envelope.row(Capability::VenueSession), None);
    Ok(())
}

/// Mutation: make `DegradationEnvelope::new`'s missing-row loop `continue`
/// unconditionally — every removal below then assembles and the assertion
/// naming the dropped row fires.
#[test]
fn a_table_missing_the_row_for_any_input_the_cell_reads_is_refused_naming_it() {
    let config = every_input_config();
    let required = DegradationEnvelope::dependencies_of(&config);
    let complete = DegradationEnvelope::rows_for(&config);
    // Premise: the complete table is admitted, so each refusal below is
    // about the row removed and not about a table that never assembles.
    assert!(DegradationEnvelope::new(&required, complete.clone()).is_ok());
    assert!(
        required.contains(&Capability::Custody),
        "premise: the custody row is among those removed"
    );
    for capability in &required {
        let mut rows = complete.clone();
        rows.remove(capability);
        let error = DegradationEnvelope::new(&required, rows).expect_err(&format!(
            "a table with no row for {} was admitted",
            capability.as_str()
        ));
        // The delimited token: `feed` would also match inside a longer word.
        assert!(
            error
                .message()
                .contains(&format!(" {} ", capability.as_str())),
            "the refusal for {} did not name it: {}",
            capability.as_str(),
            error.message()
        );
    }
}

/// Mutation: drop the `Capability::Ingestion` arm's message in
/// `DegradationEnvelope::new` so ingestion gets the generic refusal — the
/// `stale_book` assertion fires. Mutation: delete the per-book bound check —
/// the `Age` row is admitted and the second assertion fires.
#[test]
fn ingestion_omitted_or_stated_as_an_age_is_refused_as_covered_per_book_by_the_stale_book_gate() {
    let config = full_config();
    let required = DegradationEnvelope::dependencies_of(&config);
    assert!(required.contains(&Capability::Ingestion), "premise");

    let mut rows = DegradationEnvelope::rows_for(&config);
    rows.remove(&Capability::Ingestion);
    let omitted = DegradationEnvelope::new(&required, rows).expect_err("no ingestion row admitted");
    assert!(
        omitted.message().contains("stale_book gate") && omitted.message().contains("per book"),
        "the refusal did not say where ingestion's envelope lives: {}",
        omitted.message()
    );

    let mut rows = DegradationEnvelope::rows_for(&config);
    rows.insert(
        Capability::Ingestion,
        EnvelopeRow {
            bound: FreshnessBound::Age(Duration::from_secs(5)),
            stale: Decimal::ONE,
            unavailable: Decimal::ONE,
            pauses: qip_edge::degradation::declared_pauses(Capability::Ingestion),
            pauses_every_pass: true,
            actions: &[],
        },
    );
    let as_age = DegradationEnvelope::new(&required, rows)
        .expect_err("ingestion as a cell-wide age was admitted");
    assert!(
        as_age.message().contains("per-book bound"),
        "{}",
        as_age.message()
    );
}

/// Mutation: delete the `!required.contains(capability)` refusal — the
/// custody row is admitted and the assertion fires.
#[test]
fn a_row_for_an_input_the_cell_does_not_read_is_refused() {
    let config = full_config();
    let required = DegradationEnvelope::dependencies_of(&config);
    assert!(!required.contains(&Capability::Custody), "premise");
    let mut rows = DegradationEnvelope::rows_for(&config);
    rows.insert(
        Capability::Custody,
        EnvelopeRow {
            bound: FreshnessBound::Age(Duration::from_secs(60)),
            stale: dec!("0.75"),
            unavailable: dec!("0.5"),
            pauses: &[],
            pauses_every_pass: false,
            actions: &[],
        },
    );
    let error = DegradationEnvelope::new(&required, rows).expect_err("a stray row was admitted");
    assert!(
        error.message().contains("row for custody"),
        "{}",
        error.message()
    );
}

/// Mutation: change `row.unavailable > row.stale` to `false` in
/// `DegradationEnvelope::new` — the inverted clock row is admitted and the
/// assertion fires.
#[test]
fn a_row_whose_total_loss_narrows_less_than_its_partial_loss_is_refused() {
    let config = full_config();
    let required = DegradationEnvelope::dependencies_of(&config);
    let mut rows = DegradationEnvelope::rows_for(&config);
    rows.insert(
        Capability::Clock,
        EnvelopeRow {
            bound: FreshnessBound::Lead(Duration::from_millis(500)),
            stale: dec!("0.5"),
            unavailable: dec!("0.75"),
            pauses: qip_edge::degradation::declared_pauses(Capability::Clock),
            pauses_every_pass: false,
            actions: &[],
        },
    );
    let error =
        DegradationEnvelope::new(&required, rows).expect_err("an inverted row was admitted");
    assert!(
        error.message().contains("rewards the worse case"),
        "{}",
        error.message()
    );
}

/// The refusal reached through configuration rather than through a hand-built
/// table: a feed bound of zero gives the feed and ingestion rows a bound under
/// which nothing is ever fresh, and the cell does not assemble.
///
/// Mutation: delete the `duration <= Duration::ZERO` refusal in
/// `DegradationEnvelope::new` — the cell assembles and `expect_err` fires.
#[test]
fn a_cell_configured_with_a_zero_feed_bound_is_refused_at_assembly() {
    let mut config = CellConfig::new("london-1", "europe-west2").with_venue(VenueId::new("XLON"));
    // Premise: the same configuration with its default bound assembles.
    assert!(Cell::new(config.clone(), features()).is_ok());
    config.max_staleness = Duration::ZERO;
    let error = Cell::new(config, features()).expect_err("a zero feed bound assembled a cell");
    assert!(
        error.message().contains("freshness bound of 0 ms"),
        "{}",
        error.message()
    );
}

#[test]
fn the_multiplier_an_unobserved_row_applies_is_one_and_an_undeclared_one_is_zero() -> Result<()> {
    let cell = Cell::new(
        CellConfig::new("london-1", "europe-west2").with_venue(VenueId::new("XLON")),
        features(),
    )?;
    let envelope = cell.degradation_envelope();
    assert_eq!(envelope.multiplier(Capability::Clock, None), Decimal::ONE);
    assert_eq!(
        envelope.multiplier(Capability::Clock, Some(Freshness::Stale)),
        dec!("0.75")
    );
    assert_eq!(
        envelope.multiplier(Capability::Custody, Some(Freshness::Fresh)),
        Decimal::ZERO,
        "an input the cell never declared sized at something"
    );
    Ok(())
}

// --- payload slots: the inputs a cell reads that narrow no capability --------

const POLICY_KEY: &[u8] = b"a-degradation-envelope-test-policy-key";

/// A payload whose three capability-bearing slots were produced at `fresh`
/// and whose ten operating slots — every slot in `PAYLOAD_READS` — were
/// produced at `operating`, or are unproduced when `operating` is `None`.
fn payload(
    fresh: qip_core::Timestamp,
    operating: Option<qip_core::Timestamp>,
) -> qip_contracts::policy::PolicyPayload {
    use qip_contracts::policy::{
        BeliefPriors, CausalDigest, CycleWhitelist, Dispositions, EpisodicDigest, InventoryTargets,
        OpportunityManifest, PlanDigest, PolicyPayload, Slot,
    };
    use std::collections::BTreeMap;
    let mut payload = PolicyPayload::unproduced(1, "london-1", fresh);
    payload.belief_priors = Slot::produced(
        BeliefPriors {
            priors: BTreeMap::new(),
        },
        fresh,
    );
    payload.causal_digest = Slot::produced(
        CausalDigest {
            active_edges: Vec::new(),
        },
        fresh,
    );
    payload.episodic_digest = Slot::produced(
        EpisodicDigest {
            digest: "d".to_string(),
            episodes: 0,
        },
        fresh,
    );
    if let Some(at) = operating {
        payload.cycle_whitelist = Slot::produced(
            CycleWhitelist {
                cycles: BTreeMap::new(),
                conversions: Vec::new(),
                start_sizes: BTreeMap::new(),
                market_reference: Vec::new(),
            },
            at,
        );
        payload.compiled_plan = Slot::produced(
            PlanDigest {
                digest: "plan".to_string(),
                strategies: 0,
            },
            at,
        );
        payload.inventory_targets = Slot::produced(
            InventoryTargets {
                targets: BTreeMap::new(),
                reference_prices: BTreeMap::new(),
            },
            at,
        );
        payload.opportunity_definitions = Slot::produced(
            OpportunityManifest {
                opportunities: BTreeMap::new(),
            },
            at,
        );
        payload.dispositions = Slot::produced(Dispositions::default(), at);
        payload.trained_models = Slot::produced(
            qip_contracts::policy::ModelManifest::unreleased(BTreeMap::new()),
            at,
        );
        payload.capital_grants = Slot::produced(
            qip_contracts::policy::GrantManifest {
                live_grants: Vec::new(),
            },
            at,
        );
        payload.feasibility_constraints = Slot::produced(
            serde_json::from_value(serde_json::json!({
                "minimum_order": {}, "fee_floor": {}, "tick": {}
            }))
            .expect("an empty feasibility table"),
            at,
        );
        payload.adversary_profiles = Slot::produced(
            qip_contracts::policy::AdversaryProfiles {
                venues: BTreeMap::new(),
            },
            at,
        );
        payload.acceptable_builds = Slot::produced(
            qip_contracts::policy::BuildSet {
                builds: std::collections::BTreeSet::new(),
            },
            at,
        );
        payload.venue_credentials = Slot::produced(
            qip_contracts::policy::CredentialSchedule {
                lead_secs: 3_600,
                not_after: std::collections::BTreeMap::new(),
            },
            at,
        );
        payload.books = Slot::produced(
            qip_contracts::policy::BookOwnership {
                books: std::collections::BTreeSet::new(),
            },
            at,
        );
    }
    payload
}

fn applied(payload: qip_contracts::policy::PolicyPayload, at: qip_core::Timestamp) -> Cell {
    let mut cell = Cell::new(full_config(), features()).expect("the cell assembles");
    let verified = qip_edge::policy::VerifiedPolicy::verify(
        payload.signed(POLICY_KEY).expect("signs"),
        POLICY_KEY,
        "london-1",
        at,
    )
    .expect("verifies");
    cell.apply_policy(verified, at).expect("applies");
    cell
}

/// R12-RES-8026: every policy payload slot the cell reads, beside the three
/// that narrow a capability, has a row stating its time to live, what the
/// cell does with it as it ages, and what its stale and absent readings do to
/// a pass's size. The pass sizes only on capabilities
/// (`PolicyPayload::narrowing` observes an item only through
/// `PolicyItem::capability`), and none of these slots has one, so a stated
/// multiplier other than one would be a table claiming a narrowing the pass
/// does not apply; the assertion is on the stated value itself. (Until the
/// readers' third round this test also compared a stale-slot payload's sizing
/// with an absent-slot payload's; narrowing skips both, so that comparison
/// held whatever the rows said and is removed.) Premise: the cell reads slots
/// that narrow no capability. Until 2026-11-29 these slots had no rows.
///
/// Mutations: return one half from `slot_multiplier` for a slot with no
/// capability; give the whitelist the plan's time to live; drop a slot from
/// `slot_rows`; each fails here (the last at `Cell::new`).
#[test]
fn every_policy_slot_the_cell_reads_has_a_row_stating_its_time_to_live_reading_and_multipliers()
-> Result<()> {
    let read = DegradationEnvelope::slot_dependencies();
    assert!(!read.is_empty(), "premise: the cell reads operating slots");
    assert!(
        read.iter().all(|item| item.capability().is_none()),
        "premise: no capability-bearing slot is a slot row: {read:?}"
    );
    let cell = Cell::new(full_config(), features())?;
    let envelope = cell.degradation_envelope();
    assert_eq!(
        envelope.slots().keys().copied().collect::<BTreeSet<_>>(),
        read,
        "the assembled cell's slot rows and the slots it reads disagree"
    );
    for (item, row) in envelope.slots() {
        assert_eq!(
            row.bound,
            item.time_to_live(),
            "{}'s bound is not its time to live",
            item.as_str()
        );
        assert_eq!(
            (row.stale, row.unavailable),
            (Decimal::ONE, Decimal::ONE),
            "{}'s multipliers are not what the contract's narrowing does with it",
            item.as_str()
        );
    }
    Ok(())
}

/// R12-RES-8026: each slot row's stated reading is what the cell's accessor
/// actually does, checked against the accessors on a cell holding the slot
/// fresh, stale and absent. The failure this prevents: a table that says a
/// slot is read only while fresh beside an accessor that reads it whatever
/// its age, which is a table describing a cell that does not exist. Premise:
/// fresh, every accessor returns the slot.
///
/// Mutations: state the whitelist as `AsServed` in `slot_reading`; make
/// `Cell::cycle_whitelist` skip its freshness check; state any of the five
/// as-served slots (trained models, capital grants, feasibility constraints,
/// adversary profiles, acceptable builds) as `FreshOnly`; each fails here.
#[test]
fn each_slot_rows_stated_reading_is_what_the_cells_accessor_does_as_the_slot_ages_or_goes_absent() {
    use qip_contracts::policy::PolicyItem;
    use qip_edge::degradation::SlotReading;
    let t0 = qip_core::Timestamp::from_secs(1_800_000_000);
    let envelope = Cell::new(full_config(), features())
        .expect("assembles")
        .degradation_envelope()
        .clone();
    let reading = |item: PolicyItem| envelope.slot(item).expect("a row").reading;
    // What each accessor returned: whether it handed back the slot's value,
    // and, for the opportunity manifest, whether it said "names nothing".
    #[derive(Debug, PartialEq)]
    enum Seen {
        Value,
        Nothing,
        NamesNothing,
    }
    let seen = |cell: &Cell, item: PolicyItem, now| match item {
        PolicyItem::CycleWhitelist => cell
            .cycle_whitelist(now)
            .map_or(Seen::Nothing, |_| Seen::Value),
        PolicyItem::CompiledPlan => cell
            .compiled_plan(now)
            .map_or(Seen::Nothing, |_| Seen::Value),
        PolicyItem::InventoryTargets => cell
            .inventory_targets()
            .map_or(Seen::Nothing, |_| Seen::Value),
        PolicyItem::Dispositions => cell.dispositions().map_or(Seen::Nothing, |_| Seen::Value),
        PolicyItem::OpportunityDefinitions => match cell.opportunity_manifest(now) {
            None => Seen::Nothing,
            Some(None) => Seen::NamesNothing,
            Some(Some(_)) => Seen::Value,
        },
        PolicyItem::TrainedModels => cell.trained_models().map_or(Seen::Nothing, |_| Seen::Value),
        PolicyItem::CapitalGrants => cell.capital_grants().map_or(Seen::Nothing, |_| Seen::Value),
        PolicyItem::FeasibilityConstraints => cell
            .feasibility_constraints()
            .map_or(Seen::Nothing, |_| Seen::Value),
        PolicyItem::AdversaryProfiles => cell
            .adversary_profiles()
            .map_or(Seen::Nothing, |_| Seen::Value),
        PolicyItem::AcceptableBuilds => cell
            .acceptable_builds()
            .map_or(Seen::Nothing, |_| Seen::Value),
        PolicyItem::Books => cell.books(now).map_or(Seen::Nothing, |_| Seen::Value),
        PolicyItem::VenueCredentials => cell
            .venue_credentials()
            .map_or(Seen::Nothing, |_| Seen::Value),
        other => panic!("{} has no accessor this test reads", other.as_str()),
    };
    let held = applied(payload(t0, Some(t0)), t0);
    let absent = applied(payload(t0, None), t0);
    // Every slot the cell reads, so a slot added to `PAYLOAD_READS` with no
    // accessor here panics rather than going undriven.
    assert_eq!(
        DegradationEnvelope::slot_dependencies().len(),
        12,
        "premise: this test drives every slot the cell reads"
    );
    for item in DegradationEnvelope::slot_dependencies() {
        assert_eq!(
            seen(&held, item, t0),
            Seen::Value,
            "premise: fresh {} is read",
            item.as_str()
        );
        let aged = t0.saturating_add(item.time_to_live() + Duration::from_secs(1));
        let (when_stale, when_absent) = match reading(item) {
            SlotReading::FreshOnly => (Seen::Nothing, Seen::Nothing),
            SlotReading::FreshOrNamesNothing => (Seen::NamesNothing, Seen::Nothing),
            SlotReading::AsServed => (Seen::Value, Seen::Nothing),
        };
        assert_eq!(
            seen(&held, item, aged),
            when_stale,
            "stale {} is not read the way its row states ({:?})",
            item.as_str(),
            reading(item)
        );
        assert_eq!(
            seen(&absent, item, t0),
            when_absent,
            "absent {} is not read the way its row states ({:?})",
            item.as_str(),
            reading(item)
        );
    }
}

/// R12-RES-8026: a cell that keeps its own custody watch — the node's
/// committed configuration, `qip_edge_node::pass::arm_custody_watch` — states
/// custody's bound in statement periods: stale past two, unavailable past
/// four (ADR 0242). And the cell's narrowing turns at exactly those instants,
/// so the row describes what `CustodyWatch::freshness` does. Premise: the
/// watch has a statement, so the reading is an age and not "never stated".
///
/// Mutations: change `STALE_AFTER_PERIODS` or `UNAVAILABLE_AFTER_PERIODS`;
/// make `rows_for` multiply a period other than the watch's; each fails here.
#[test]
fn a_cell_keeping_the_custody_watch_states_custodys_bound_in_the_periods_it_ages_by() -> Result<()>
{
    let period = Duration::from_secs(300);
    let config = CellConfig::new("london-1", "europe-west2")
        .with_venue(VenueId::new("XLON"))
        .with_custody_watch(period)?;
    let mut cell = Cell::new(config, features())?;
    let row = *cell
        .degradation_envelope()
        .row(Capability::Custody)
        .expect("a custody row");
    // Two and four are ADR 0242's numbers, written here rather than read from
    // the constants, so a change to either is a change this test refuses.
    let (stale_after, unavailable_after) =
        (Duration::from_secs(2 * 300), Duration::from_secs(4 * 300));
    assert_eq!(
        row.bound,
        FreshnessBound::StatementPeriods {
            stale_after,
            unavailable_after
        },
        "custody's bound is not two and four statement periods"
    );
    let t0 = qip_core::Timestamp::from_secs(1_800_000_000);
    cell.observe_custody_statement(&qip_edge::custody::CustodyStatement {
        venue: VenueId::new("XLON"),
        as_of: t0,
    })?;
    let custody = |cell: &Cell, at| cell.narrowing(at).observed(Capability::Custody);
    assert_eq!(
        custody(&cell, t0),
        Some(Freshness::Fresh),
        "premise: a statement is held"
    );
    let nano = Duration::from_nanos(1);
    for (at, want) in [
        (t0.saturating_add(stale_after), Freshness::Fresh),
        (t0.saturating_add(stale_after + nano), Freshness::Stale),
        (t0.saturating_add(unavailable_after), Freshness::Stale),
        (
            t0.saturating_add(unavailable_after + nano),
            Freshness::Unavailable,
        ),
    ] {
        assert_eq!(
            custody(&cell, at),
            Some(want),
            "the cell's custody reading at {at:?} is not what its row states"
        );
    }
    Ok(())
}

/// R12-RES-8026: the slots the table requires are the slots the cell reads.
/// `qip_edge::cell::PAYLOAD_READS` is what `DegradationEnvelope::for_cell`
/// requires a row for, and this scans the crate's production source for
/// every payload slot it names — `payload().<slot>`, `payload.<slot>` and
/// `PolicyItem::<Slot>` — so a read added without entering the list fails
/// here, and a listed slot with no stated reading fails `Cell::new`. The
/// failure this prevents: the missing-row refusal compared two lists both
/// derived from one configuration, so it could only fire on a test's own
/// hand-edited table, never on a cell that started reading something new.
/// Premise: the scan finds reads, in more than one file.
///
/// Mutations: add `let _ = policy.payload().regime_state.value();` to a cell
/// accessor — this fails; add `PolicyItem::RegimeState` to `PAYLOAD_READS` —
/// `Cell::new` refuses naming `regime_state` and this fails too.
#[test]
fn the_slots_the_envelope_requires_are_exactly_the_slots_the_cells_source_reads() {
    use qip_contracts::policy::PolicyItem;
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut read: BTreeSet<PolicyItem> = BTreeSet::new();
    let mut files_reading = BTreeSet::new();
    for entry in std::fs::read_dir(&src).expect("the crate's source") {
        let path = entry.expect("an entry").path();
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_string();
        // The table itself names every slot on purpose.
        if name == "degradation.rs" || !name.ends_with(".rs") {
            continue;
        }
        let text = production(&std::fs::read_to_string(&path).expect("readable"));
        for item in PolicyItem::all() {
            if item.capability().is_some() {
                continue;
            }
            let field = item.as_str();
            let variant = format!("{item:?}");
            let named = [
                format!("payload().{field}"),
                format!("payload.{field}"),
                format!("PolicyItem::{variant}"),
            ]
            .iter()
            .any(|needle| mentions(&text, needle));
            if named {
                read.insert(item);
                files_reading.insert(name.clone());
            }
        }
    }
    assert!(
        files_reading.len() > 1,
        "premise: the scan found slot reads in more than one file: {files_reading:?}"
    );
    assert_eq!(
        read,
        DegradationEnvelope::slot_dependencies(),
        "the slots qip-edge's source reads and PAYLOAD_READS disagree"
    );
    // And every listed slot has a row, or no cell assembles at all.
    assert!(Cell::new(full_config(), features()).is_ok());
}

/// `needle` followed by something that cannot continue an identifier, so
/// `payload.dispositions` does not count inside `payload.dispositions_x`.
fn mentions(text: &str, needle: &str) -> bool {
    text.match_indices(needle).any(|(at, _)| {
        text[at + needle.len()..]
            .chars()
            .next()
            .is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '_'))
    })
}

/// The source with its `#[cfg(test)]` modules and the `PAYLOAD_READS` list
/// removed, so test code and the list under test do not count as reads.
fn production(text: &str) -> String {
    let mut out = String::new();
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        if line.trim() == "#[cfg(test)]"
            && lines
                .peek()
                .is_some_and(|next| next.trim_start().starts_with("mod "))
        {
            let mut depth = 0i64;
            for inner in lines.by_ref() {
                depth += inner.matches('{').count() as i64;
                depth -= inner.matches('}').count() as i64;
                if depth <= 0 && inner.contains('}') {
                    break;
                }
            }
            continue;
        }
        if line.starts_with("pub const PAYLOAD_READS") {
            for inner in lines.by_ref() {
                if inner.trim() == "];" {
                    break;
                }
            }
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

// --- decision 26: the derivation covers the set, and the refusals backstop it

/// R12-RES-8026 under decision 26 (2026-11-29), criterion 2: the rows
/// `rows_for` derives and the dependencies `dependencies_of` derives come
/// from the same `CellConfig`, and they cover the same inputs under every
/// combination of the configuration that changes the set — the journal wire,
/// custody (absent, handed in, or watched), venue health, and drop-copy
/// reconciliation. A derivation
/// that forgets one input under one flag would build a cell that depends on
/// an input with no envelope; this test is what makes the missing-row clause
/// structural rather than a check nothing can reach. Premise: the
/// combinations produce more than one distinct dependency set, so the flags
/// are really varied.
///
/// Mutation: drop the venue-session arm from `rows_for` (only it, not the
/// dependency); the venue-health combinations fail here. The same for the
/// drop-copy arm and the drop-copy combinations.
#[test]
fn the_rows_derived_from_a_configuration_cover_its_dependencies_under_every_combination_of_flags()
-> Result<()> {
    let mut distinct: BTreeSet<Vec<Capability>> = BTreeSet::new();
    let mut combinations = 0;
    for journal in [false, true] {
        for custody in ["none", "statements", "watch"] {
            for health in [false, true] {
                for drop_copy in [false, true] {
                    let mut config = CellConfig::new("london-1", "europe-west2")
                        .with_venue(VenueId::new("XLON"));
                    if journal {
                        config = config.with_journal_heartbeat(Duration::from_secs(2))?;
                    }
                    config = match custody {
                        "statements" => config.with_custody_statements(Duration::from_secs(300))?,
                        "watch" => config.with_custody_watch(Duration::from_secs(300))?,
                        _ => config,
                    };
                    if health {
                        config = config.with_venue_health(HealthPolicy::default());
                    }
                    if drop_copy {
                        config = config.with_drop_copy_reconciliation();
                    }
                    let required = DegradationEnvelope::dependencies_of(&config);
                    let rows = DegradationEnvelope::rows_for(&config);
                    assert_eq!(
                        rows.keys().copied().collect::<BTreeSet<_>>(),
                        required,
                        "journal {journal}, custody {custody}, venue health {health}, drop copy \
                     {drop_copy}: the rows and the dependencies disagree"
                    );
                    distinct.insert(required.into_iter().collect());
                    combinations += 1;
                }
            }
        }
    }
    assert_eq!(combinations, 24, "premise: every combination was built");
    assert_eq!(
        distinct.len(),
        16,
        "premise: the flags produce sixteen distinct dependency sets (custody handed in and \
         watched share one)"
    );
    Ok(())
}

/// A table of slot rows as `for_cell` builds it, with `doctor` applied, offered
/// to `with_slots` against `required`.
fn with_doctored_slots(
    required: BTreeSet<qip_contracts::policy::PolicyItem>,
    doctor: impl FnOnce(
        &mut std::collections::BTreeMap<
            qip_contracts::policy::PolicyItem,
            qip_edge::degradation::SlotRow,
        >,
    ),
) -> qip_core::Result<DegradationEnvelope> {
    let config = full_config();
    let mut slots = DegradationEnvelope::slot_rows();
    doctor(&mut slots);
    DegradationEnvelope::new(
        &DegradationEnvelope::dependencies_of(&config),
        DegradationEnvelope::rows_for(&config),
    )?
    .with_slots(&required, slots)
}

/// R12-RES-8026 under decision 26, criterion 3: the runtime refusal stays a
/// backstop against a later source change, so `with_slots` is driven here with
/// hand-built tables. Each doctored table — a read slot with no row, a row
/// for a slot the cell does not read, a capability-bearing slot given a slot
/// row, a zero time to live, a multiplier above one — is refused, and the
/// refusal names the slot as a delimited token. Premise: the undoctored table
/// is admitted.
///
/// Mutations: delete each of the five refusals in `with_slots` in turn; the
/// matching case fails here.
#[test]
fn a_hand_built_slot_table_with_a_missing_stray_misplaced_unbounded_or_widening_row_is_refused_naming_the_slot()
 {
    use qip_contracts::policy::PolicyItem;
    let read = DegradationEnvelope::slot_dependencies();
    assert!(
        with_doctored_slots(read.clone(), |_| {}).is_ok(),
        "premise: the table for_cell builds is admitted"
    );
    let named = |result: qip_core::Result<DegradationEnvelope>, item: PolicyItem, why: &str| {
        let error = result.expect_err(&format!("{why} was admitted"));
        // The name as a delimited token: `dispositions` must not be satisfied
        // by a longer name holding it.
        assert!(
            mentions(error.message(), &format!("policy slot {}", item.as_str())),
            "{why}: the refusal did not name {}: {}",
            item.as_str(),
            error.message()
        );
        error.message().to_string()
    };
    let missing = named(
        with_doctored_slots(read.clone(), |slots| {
            slots.remove(&PolicyItem::CycleWhitelist);
        }),
        PolicyItem::CycleWhitelist,
        "a read slot with no row",
    );
    assert!(missing.contains("has no row"), "{missing}");

    let stray_row = *DegradationEnvelope::slot_rows()
        .get(&PolicyItem::CompiledPlan)
        .expect("a row to copy");
    let stray = named(
        with_doctored_slots(read.clone(), |slots| {
            slots.insert(PolicyItem::RegimeState, stray_row);
        }),
        PolicyItem::RegimeState,
        "a row for a slot the cell does not read",
    );
    assert!(stray.contains("does not read"), "{stray}");

    let mut with_capability = read.clone();
    with_capability.insert(PolicyItem::BeliefPriors);
    let misplaced = named(
        with_doctored_slots(with_capability, |slots| {
            slots.insert(PolicyItem::BeliefPriors, stray_row);
        }),
        PolicyItem::BeliefPriors,
        "a capability-bearing slot given a slot row",
    );
    assert!(misplaced.contains("narrows a capability"), "{misplaced}");

    let unbounded = named(
        with_doctored_slots(read.clone(), |slots| {
            if let Some(row) = slots.get_mut(&PolicyItem::Dispositions) {
                row.bound = Duration::ZERO;
            }
        }),
        PolicyItem::Dispositions,
        "a zero time to live",
    );
    assert!(unbounded.contains("never fresh"), "{unbounded}");

    let widening = named(
        with_doctored_slots(read, |slots| {
            if let Some(row) = slots.get_mut(&PolicyItem::InventoryTargets) {
                row.stale = dec!("1.5");
            }
        }),
        PolicyItem::InventoryTargets,
        "a multiplier above one",
    );
    assert!(widening.contains("0 <= unavailable"), "{widening}");

    // The other two disjuncts, each offered on its own: a negative absent
    // multiplier with a stale one still in range, and an absent multiplier
    // above a stale one with both in [0, 1].
    for (item, stale, unavailable, why) in [
        (
            PolicyItem::Dispositions,
            dec!("1"),
            dec!("-0.25"),
            "a negative absent multiplier",
        ),
        (
            PolicyItem::CapitalGrants,
            dec!("0.5"),
            dec!("0.75"),
            "an absent multiplier above the stale one",
        ),
    ] {
        let refused = named(
            with_doctored_slots(DegradationEnvelope::slot_dependencies(), |slots| {
                if let Some(row) = slots.get_mut(&item) {
                    row.stale = stale;
                    row.unavailable = unavailable;
                }
            }),
            item,
            why,
        );
        assert!(refused.contains("0 <= unavailable"), "{why}: {refused}");
    }
}

/// R12-RES-8026: a cell whose node states the spool heartbeat bound
/// (`CellConfig::with_journal_heartbeat`, which the node's committed
/// configuration arms with `HEARTBEAT_BOUND`) states that bound in its ledger
/// row, as a duration; the same cell armed with the bare wire derives a row
/// with no duration, and `Cell::new` refuses it naming the ledger. A zero
/// bound is refused at configuration.
/// The failure this prevents: the ledger row was `SpoolReading` with no
/// duration on the node's own configuration, though the node judges the
/// heartbeat against a stated two seconds — the defect custody had.
///
/// Mutation: make `rows_for` state `SpoolReading` whatever the configuration
/// — the row loses its duration and both assertions on it fail.
#[test]
fn a_cell_told_the_spool_heartbeat_bound_states_it_as_its_ledger_rows_duration() -> Result<()> {
    let bound = Duration::from_secs(3);
    let base = CellConfig::new("london-1", "europe-west2").with_venue(VenueId::new("XLON"));
    let bare = base.clone().with_journal_wire();
    assert_eq!(
        DegradationEnvelope::rows_for(&bare)
            .get(&Capability::Ledger)
            .map(|row| row.bound),
        Some(FreshnessBound::SpoolReading),
        "premise: the bare wire states no bound of its own"
    );
    let refused = Cell::new(bare, features())
        .err()
        .map(|error| error.message().to_string())
        .unwrap_or_default();
    assert!(
        refused.contains("row for ledger states no freshness bound"),
        "a cell on the bare wire assembled: {refused:?}"
    );
    let told = Cell::new(base.clone().with_journal_heartbeat(bound)?, features())?;
    let row = told
        .degradation_envelope()
        .row(Capability::Ledger)
        .expect("a ledger row");
    assert_eq!(row.bound, FreshnessBound::SpoolHeartbeat(bound));
    assert_eq!(
        row.bound.duration(),
        Some(bound),
        "the ledger row has no duration though the node stated one"
    );
    assert!(
        base.with_journal_heartbeat(Duration::ZERO).is_err(),
        "a zero heartbeat bound was accepted"
    );
    Ok(())
}

/// R12-RES-8026: a custody row whose statement-period bound reads custody
/// unavailable no later than stale is refused, because a lost reading that
/// arrives before or with a stale one skips the narrowing that is meant to
/// come first. Premise: the watched cell's own row is admitted.
///
/// Mutation: delete the `unavailable_after <= stale_after` refusal in
/// `DegradationEnvelope::new`; the inverted row is admitted and this fails.
#[test]
fn a_custody_row_reading_unavailable_no_later_than_stale_is_refused() -> Result<()> {
    let config = CellConfig::new("london-1", "europe-west2")
        .with_venue(VenueId::new("XLON"))
        .with_custody_watch(Duration::from_secs(300))?;
    let required = DegradationEnvelope::dependencies_of(&config);
    assert!(
        DegradationEnvelope::new(&required, DegradationEnvelope::rows_for(&config)).is_ok(),
        "premise: the watched cell's own table is admitted"
    );
    for (stale_after, unavailable_after) in [(600, 600), (1_200, 600)] {
        let mut rows = DegradationEnvelope::rows_for(&config);
        let row = rows.get_mut(&Capability::Custody).expect("a custody row");
        row.bound = FreshnessBound::StatementPeriods {
            stale_after: Duration::from_secs(stale_after),
            unavailable_after: Duration::from_secs(unavailable_after),
        };
        let error = DegradationEnvelope::new(&required, rows).expect_err(&format!(
            "custody stale at {stale_after}s and lost at {unavailable_after}s was admitted"
        ));
        assert!(
            error
                .message()
                .contains("row for custody reads custody unavailable"),
            "{}",
            error.message()
        );
    }
    Ok(())
}

/// R12-RES-8026 under decision 26, criterion 3: a row that states no
/// duration is refused by `DegradationEnvelope::new`, naming the input, so a
/// wiring that drifts back to the bare journal wire or to a custody reading
/// with no period stops at assembly rather than declaring an input's age
/// undecided. Driven with hand-built rows, since no committed configuration
/// builds one. No input is legitimately without a bound: the node states the
/// spool heartbeat and the custody period, and every other row's bound is a
/// stated duration. Premise: the table with stated bounds is admitted.
///
/// Mutation: delete the "states no freshness bound" refusal in
/// `DegradationEnvelope::new` (so `duration()` of `None` passes); both cases
/// are admitted and this fails.
#[test]
fn a_row_that_states_no_duration_is_refused_naming_its_input() {
    let config = every_input_config();
    let required = DegradationEnvelope::dependencies_of(&config);
    assert!(
        DegradationEnvelope::new(&required, DegradationEnvelope::rows_for(&config)).is_ok(),
        "premise: the table with stated bounds is admitted"
    );
    for (capability, bound) in [
        (Capability::Ledger, FreshnessBound::SpoolReading),
        (Capability::Custody, FreshnessBound::StatementReading),
    ] {
        assert_eq!(
            bound.duration(),
            None,
            "premise: the bound states no duration"
        );
        let mut rows = DegradationEnvelope::rows_for(&config);
        rows.get_mut(&capability).expect("the row exists").bound = bound;
        let error = DegradationEnvelope::new(&required, rows).expect_err(&format!(
            "a {} row with no duration was admitted",
            capability.as_str()
        ));
        assert!(
            error.message().contains(&format!(
                "row for {} states no freshness bound",
                capability.as_str()
            )),
            "{}",
            error.message()
        );
    }
}

// --- what a degraded input pauses -------------------------------------------

/// What the contract pauses in `state`: every strategy class
/// `DegradationState::pauses` stops, and cross-venue ordering where
/// `pauses_cross_venue_ordering` does — the two predicates `Cell::work`
/// refuses on (`degradation_pause`, `GATE_CLOCK_SKEW`).
fn paused_by(
    state: &qip_contracts::degradation::DegradationState,
) -> BTreeSet<qip_edge::degradation::Pause> {
    use qip_contracts::degradation::StrategyClass;
    use qip_edge::degradation::Pause;
    let mut paused: BTreeSet<Pause> = StrategyClass::all()
        .into_iter()
        .filter(|class| state.pauses(*class))
        .map(Pause::Strategies)
        .collect();
    if state.pauses_cross_venue_ordering() {
        paused.insert(Pause::CrossVenueOrdering);
    }
    paused
}

/// R12-RES-8026: each row declares what its input pauses while stale or
/// lost, and the declaration is what the contract does. For every input a
/// cell reads, a state with that input alone degraded — stale, then
/// unavailable — must pause exactly the row's declared set. The failure this
/// prevents: the table stated only size multipliers, so the episodic-memory
/// row read "changes nothing" while the pass refused every
/// situational-recognition strategy on it, and the clock row said nothing of
/// the desk's cross-venue pause. Premise: with every input fresh nothing
/// pauses, and some input does pause something, so the comparison is not
/// over empty sets alone.
///
/// Mutations: make `DegradationState::pauses` pause situational recognition
/// on ingestion instead of episodic memory; drop `Pause::CrossVenueOrdering`
/// from the clock row in `declared_pauses`; each fails here.
#[test]
fn each_rows_declared_pauses_are_what_the_contract_pauses_when_that_input_alone_degrades()
-> Result<()> {
    use qip_contracts::degradation::DegradationState;
    let healthy = DegradationState::fully_available();
    assert!(
        paused_by(&healthy).is_empty(),
        "premise: with every input fresh nothing pauses"
    );
    let cell = Cell::new(every_input_config(), features())?;
    let mut pausing = 0;
    for (capability, row) in cell.degradation_envelope().rows() {
        let declared: BTreeSet<_> = row.pauses.iter().copied().collect();
        if !declared.is_empty() {
            pausing += 1;
        }
        for freshness in [Freshness::Stale, Freshness::Unavailable] {
            let mut state = DegradationState::fully_available();
            state.observe(*capability, freshness);
            assert_eq!(
                paused_by(&state),
                declared,
                "{} {freshness:?}: the contract pauses something other than the row declares",
                capability.as_str()
            );
        }
    }
    assert_eq!(
        pausing, 3,
        "premise: ingestion, episodic memory and the clock pause something"
    );
    Ok(())
}

/// R12-RES-8026: the ingestion row's pauses hold on every pass, and no other
/// row's do on a cell whose inputs are fresh. `Cell::narrowing` never
/// observes ingestion (its envelope is the per-book `stale_book` gate, as the
/// observability rule states), so the contract reads it as unavailable and
/// event-driven and prediction-market strategies stay paused; the row says
/// so (`pauses_every_pass`) rather than the cell inventing an ingestion
/// reading, which would lift that pause. Premise: the cell holds a fresh
/// policy, and ingestion is unobserved.
///
/// Mutations: mark the ingestion row `pauses_every_pass: false` in
/// `rows_for`; make `Cell::narrowing` observe ingestion as fresh; each fails
/// here.
#[test]
fn the_ingestion_rows_pauses_hold_on_every_pass_and_no_other_rows_do_on_a_fresh_cell() {
    use qip_edge::degradation::Pause;
    let t0 = qip_core::Timestamp::from_secs(1_800_000_000);
    let cell = applied(payload(t0, Some(t0)), t0);
    let state = cell.narrowing(t0);
    assert_eq!(
        state.observed(Capability::EpisodicMemory),
        Some(Freshness::Fresh),
        "premise: the policy is fresh"
    );
    assert_eq!(
        state.observed(Capability::Ingestion),
        None,
        "premise: the cell does not observe ingestion"
    );
    let in_force = paused_by(&state);
    let mut every_pass = 0;
    for (capability, row) in cell.degradation_envelope().rows() {
        for pause in row.pauses {
            assert_eq!(
                in_force.contains(pause),
                row.pauses_every_pass,
                "{}: {pause:?} is {} on a fresh cell, but the row says pauses_every_pass = {}",
                capability.as_str(),
                if in_force.contains(pause) {
                    "in force"
                } else {
                    "lifted"
                },
                row.pauses_every_pass
            );
        }
        if row.pauses_every_pass {
            every_pass += 1;
            assert_eq!(
                *capability,
                Capability::Ingestion,
                "only ingestion pauses every pass"
            );
        }
    }
    assert_eq!(
        every_pass, 1,
        "premise: the ingestion row is the one that pauses every pass"
    );
    assert!(
        in_force.contains(&Pause::Strategies(
            qip_contracts::degradation::StrategyClass::EventDriven
        )),
        "event-driven strategies were not paused on a fresh cell"
    );
}
