//! The hash-chained bodies the kernel writes keep the shape their version
//! says (R12-CICD-10203: "schemas versioned and locked").
//!
//! `qip-events/schemas.lock.json` locks the fabric-bound bodies and qip-api's
//! `COMMITTED_SCHEMAS` the bodies it streams; neither covers the records the
//! kernel seals into its own log — a fill booked, an attribution pass — and a
//! field added to one of those changed every later record's bytes under an
//! unchanged `SCHEMA_VERSION`, so a replay of an old log decoded it as a shape
//! it never had. Each body here is locked by its full recursive shape's
//! `SchemaId` and its version: changing the shape without bumping the version
//! fails, naming the new id to commit beside the bumped version.
//!
//! Every sample fills each collection, so an element type is part of the id.
//!
//! `LedgerEntry` is a tagged enum, so each variant is locked by a sample of
//! its own (and `Booked` once per `BookingBasis`): a field added to one
//! variant changes only that variant's id. `CycleJournalEntry` is locked
//! twice: once at its top level, every optional sub-journal absent, and once
//! with its `calibration` and `counterfactuals` journals filled (every
//! collection inside them filled too) and a third time with `rule_review`,
//! `strategy_review` and `family_structure` filled (`cost_by` rides on the
//! second). The sub-journals are skipped when
//! absent, so without the second sample a field renamed inside one of them
//! changed the sealed bytes of every cycle that scored a thesis or priced a
//! declined path, and no lock saw it. A fourth sample fills `horizon_arming`,
//! `pre_positioning`, `second_order` and `solver_routing`, including its
//! `compute` decision (the compiled task, a verdict, both information-value
//! estimates, a measurement, an ensemble feature, the research domain and the
//! advantage standing), and a fifth fills `experience`, `risk_discovery` and
//! `self_model`. The central plane's four plain records are locked beside them:
//! `RegionWentDark`, `RegionSpokeAgain`, `RetirementDisposition` and
//! `DispositionRefused`. The four `*Issue` records of
//! `central/` (episodic, whitelist, causal, belief) are locked too, each
//! through its own producer, since the digest sits in a private field only the
//! producer sets, and once per outcome variant, since an enum's shape is the
//! variant written. Still not locked here, and that is stated rather than
//! implied: the other hash-chained `EventBody` types in the kernel.
#![allow(clippy::unwrap_used, clippy::expect_used)] // a panic is the failure report

use qip_ai::memory::{
    ClaimRecord, DecisionTaken, Episode, ExperienceReport, FindingsSummary, RegimeExperience,
    RegimeLabel,
};
use qip_capital::exposure::CrowdedPosition;
use qip_capital::ledger::{UserId, UserShare};
use qip_contracts::degradation::{Capability, Freshness};
use qip_contracts::message::BookSide;
use qip_contracts::policy::{
    CycleWhitelist, HoldingRepresentation, HoldingSettlement, HoldingTerms, ReferencedMarket,
    WhitelistedConversion, WhitelistedCosts,
};
use qip_contracts::signal::StrategyId;
use qip_contracts::venue::VenueClass;
use qip_core::Currency;
use qip_core::ids::{ObjectId, OrderId};
use qip_core::time::Duration;
use qip_core::{Decimal, Timestamp};
use qip_events::EventBody;
use qip_events::event_fabric::schema_id::{SchemaId, Shape};
use qip_execution_engine::order::Side;
use qip_kernel::attribution::AttributionRecorded;
use qip_kernel::central::belief::{BeliefIssue, BeliefOutcome};
use qip_kernel::central::causal::{CausalIssue, CausalOutcome};
use qip_kernel::central::darkness::{RegionSpokeAgain, RegionWentDark};
use qip_kernel::central::episodic::{EpisodicIssue, EpisodicOutcome};
use qip_kernel::central::horizon::HorizonArming;
use qip_kernel::central::learning::{
    DispositionInstruction, DispositionRefused, DispositionedPosition, PositionDiscrepancy,
    RetirementDisposition,
};
use qip_kernel::central::structure::FamilyStructureJournal;
use qip_kernel::central::whitelist::{WhitelistIssue, WhitelistOutcome};
use qip_kernel::cycle::{EmergingRisk, ExposureFinding, RiskDiscovery};
use qip_kernel::platform::SelfModelJournal;
use qip_kernel::platform::{
    BookingBasis, CalibrationJournal, CellDeclinedScore, CounterfactualJournal, CycleJournalEntry,
    DeclinedScore, FillBooked, FillScore, LedgerEntry, RuleReading, SecondOrderDriver,
    SecondOrderJournal, SensedRef, SolverRoutingJournal, StrategyReviewJournal,
};
use qip_kernel::pre_positioning::PrePositioningJournal;
use qip_kernel::risk_pca::PrincipalRisk;
use qip_kernel::rule_review::RuleReviewJournal;
use qip_learning_engine::self_model::{OperationalHealth, UncertaintyReading};
use qip_lifecycle::horizon::{HorizonBucket, HorizonStanding};
use qip_optimization_engine::{
    AdvantageStanding, CompiledTask, ComputeDecision, DeclinedFormulation, EnsembleFeature,
    Formulation, InformationValue, MeasurementOutcome, QuantumDispatch, QuantumForm,
    ResearchDomain, SolverMeasurement, Substrate, SubstrateRole, SubstrateVerdict, TaskClass,
};
use qip_twin::counterfactual::EstimationMethod;
use qip_twin::value::Simulated;
use qip_world_model::causal::{CausalEdge, Mechanism};
use std::collections::{BTreeMap, BTreeSet};

/// (type, version, schema id) as committed. Bump the version with the id.
const LOCKED: &[(&str, u32, &str)] = &[
    (
        "FillBooked",
        1,
        "84b85533a0dcdb70d33be1b2fd50e6070223b227daac7abfccd09c2e5ac44dce",
    ),
    (
        "AttributionRecorded",
        2,
        "d7d382108170778bdb8c79c9e59bf3386918015a83733458c6f4e87c4e7a0c20",
    ),
    (
        "LedgerEntry::Funded",
        1,
        "20bc012b756ab5eb602d17b086b88d13c8d17ea9a66f575d94ce474c5e9a8cc5",
    ),
    (
        "LedgerEntry::Booked/DeskWhole",
        1,
        "2a990ab839d7c8edfb4743736bcb3188e56652d2e1b541faba733217d0ae63cb",
    ),
    (
        "LedgerEntry::Booked/ProRata",
        1,
        "224be58043d1c6323d218c9206feffef44c3e12b69303c2dbf91043b09d62fc2",
    ),
    (
        "LedgerEntry::Booked/Refused",
        1,
        "ba6dcc13301570b39677f61f5c6a2a4cf0702af01e4d0c7736b233e86acc81fa",
    ),
    (
        "LedgerEntry::FundingRefused",
        1,
        "bf1a1edaf7c2974b2558d6d448f7844d70fbff4fa62de7b3b0502d2d49c2179b",
    ),
    (
        "LedgerEntry::InflowExpected",
        1,
        "de2fd7fdfe3318024f86f80b4e67171378c0651bff824a6ebdf0b3e0ccc240ea",
    ),
    (
        "LedgerEntry::InflowCancelled",
        1,
        "92c985ea45062861752244ad4d36dcaa81332f332d121b7bd22cb9bcf000a591",
    ),
    (
        "CycleJournalEntry",
        3,
        "9447db112310254b33e03876a97c1b88a15e56c05af33d30bf962ce7741942d1",
    ),
    (
        "CycleJournalEntry/calibration+counterfactuals",
        3,
        "c0a3b61ee413d5c57bee6ec7765aa86f0f622f9dbfa4d76b0445a0a0fc8fafd5",
    ),
    (
        "CycleJournalEntry/rule_review+strategy_review+family_structure",
        3,
        "5efca57a23c18b3e3653ae449d28e5cb5168e9b0bb1fda777c446f7500b06865",
    ),
    (
        "CycleJournalEntry/horizon_arming+pre_positioning+second_order+solver_routing",
        3,
        "67b2b7a8c8c376cc25e6e2477c6098a63702591f469e44bd977f2a2507de15af",
    ),
    (
        "CycleJournalEntry/experience+risk_discovery+self_model",
        3,
        "339a07d3f608518cd174a51bdb6bf4cb0718f02f39e8fcc33d152bd00d9ec6dd",
    ),
    (
        "RegionWentDark",
        1,
        "ca0f192f0a46a2dbc17d87f4a45a15a4ddda15248bd7fa5f160755d1bb759473",
    ),
    (
        "RegionSpokeAgain",
        1,
        "43e58f7f8f9e085ab972fa089697b1192c7fb70eb2c9d2d6f4f6f5e9f49e658d",
    ),
    (
        "RetirementDisposition",
        1,
        "3721eb4c3b2917183420d7b7a32d1ee19b271aaee7483c3d4e0023ae24f227cc",
    ),
    (
        "DispositionRefused",
        1,
        "55d2dd16d6d38d5b3dcaad80074a8d3fcd1b7e29616d744af3a2a37cf493ad06",
    ),
    (
        "EpisodicIssue/Produced",
        1,
        "5ef8155330cb3dd056057bed3872e7ba9dbe4c081cfd9a0703fa8b83abcdb939",
    ),
    (
        "EpisodicIssue/NothingKnowable",
        1,
        "a041e5b645b3f9c0ed7b10191e0b965cbe3054cac4a44d844ed0fe121e111d24",
    ),
    (
        "CausalIssue/Produced",
        1,
        "b064385b7fc3d0ece0977614922e79a41b8bd6d5d92059c2b62a86574abcc823",
    ),
    (
        "CausalIssue/NeverAbsorbed",
        1,
        "8fa414ea15c29e9f7030255f6d306ee7a54e2aa381bef97a92d6c1205f92b76f",
    ),
    (
        "CausalIssue/NothingActive",
        1,
        "7e89372099f2fb59d1121b41c7df6fea5e60734372a7f299636de4e04dbae338",
    ),
    (
        "BeliefIssue/Produced",
        1,
        "ccee9fb33660cc294affb56963fc785f642762bdfc03f52a51cd32ee557399f8",
    ),
    (
        "BeliefIssue/NeverFormed",
        1,
        "dd6fa0aef76b283c090537f711dbdaf13108841f23b1fd3a2f36cac442220938",
    ),
    (
        "BeliefIssue/NothingCurrent",
        1,
        "7a1070f8e4c52629fa2f6eeed456d61aba3e52e6ce76d81a55e43e7bf5d2a8c9",
    ),
    (
        "WhitelistIssue/NoPolicy",
        1,
        "d9cac25ce57e279890efb8a25dcce68537271697e8b5f4a2386ba4a0bdd9c414",
    ),
    (
        "WhitelistIssue/NoLiveGrant",
        1,
        "ce3bc7c6816c7eecc936f80f5a994f5f595461b7dfdfb169884913ac395434ea",
    ),
    (
        "WhitelistIssue/Emitted",
        1,
        "95f99726d7355dd476b807bd4738bd944e7090f42144af95a0660b510e86042c",
    ),
    (
        "WhitelistIssue/AllWithdrawn",
        1,
        "e868d302912c243f21ca6ce87e92ae704a75268a9058002a57ad1bdb8d9ed70f",
    ),
];

/// The central plane's own records, every field filled and every collection
/// non-empty, so a rename or a retyped field is part of the id. The four
/// `*Issue` records of the same directory are not here: each holds its
/// digest in a private field set only by its producer, so a sample needs the
/// producer's inputs and is a lock of its own.
fn region_went_dark() -> RegionWentDark {
    RegionWentDark {
        region: "emea".to_string(),
        last_heard_from: "london-1".to_string(),
        last_heard_at: at(),
        window: Duration::from_secs(300),
        dark_since: at(),
        cycle: 7,
    }
}

fn region_spoke_again() -> RegionSpokeAgain {
    RegionSpokeAgain {
        region: "emea".to_string(),
        cell: "london-1".to_string(),
        heard_at: at(),
        cycle: 8,
    }
}

fn retirement_disposition() -> RetirementDisposition {
    RetirementDisposition {
        strategy: strategy(),
        retired_at: at(),
        rationale: "decayed edge".to_string(),
        positions: BTreeMap::from([(
            "london-1/AAA".to_string(),
            DispositionedPosition {
                cell: "london-1".to_string(),
                instrument: "AAA".to_string(),
                quantity: Decimal::from_int(3),
                average_price: Decimal::from_int(10),
                instruction: DispositionInstruction::Unwind {
                    flatten_by: Decimal::from_int(-3),
                },
            },
        )]),
    }
}

fn disposition_refused() -> DispositionRefused {
    DispositionRefused {
        strategy: strategy(),
        retired_at: at(),
        discrepancies: BTreeMap::from([(
            "london-1/AAA".to_string(),
            PositionDiscrepancy {
                cell: "london-1".to_string(),
                instrument: "AAA".to_string(),
                attributed: Decimal::from_int(3),
                reported: Decimal::from_int(2),
            },
        )]),
    }
}

/// The four `*Issue` records of `central/`, each driven through its own
/// producer: the digest is a private field only the producer sets, so a
/// sample is what `derive` makes from a minimal input, and an `outcome` the
/// producer did not reach is written over the derived one (the field is public,
/// and the shape of an outcome is its variant's). One sample per outcome, since
/// an enum's shape is the variant that was written.
fn issue_samples() -> Vec<(&'static str, u32, String)> {
    let now = Timestamp::from_secs(2_000_000);
    let known = Timestamp::from_secs(1_900_000);
    let episode = |at: Timestamp, known_at: Timestamp| Episode {
        episode_id: "ep-1".to_string(),
        instrument: "AAA".to_string(),
        regime: RegimeLabel {
            market: "calm".to_string(),
            volatility: "low".to_string(),
        },
        state: None,
        causal_context: Vec::new(),
        findings: FindingsSummary {
            runs: 1,
            findings: 1,
            coverage: 1.0,
            contested: false,
        },
        stances: Vec::new(),
        claim: ClaimRecord {
            class: "mean_reversion".to_string(),
            claim: "reverts".to_string(),
            direction: 1.0,
            confidence: 0.6,
        },
        horizon: Duration::from_hours(24),
        decision: DecisionTaken::Approved,
        outcome: None,
        at,
        known_at,
        model_version: None,
        model_derived: false,
    };
    let held = [episode(Timestamp::from_secs(1_899_000), known)];
    let mut out: Vec<(&'static str, u32, String)> = Vec::new();

    // Episodic.
    let produced = EpisodicIssue::derive(held.iter(), 1, now).expect("an episode digest");
    assert!(
        matches!(produced.outcome, EpisodicOutcome::Produced { .. }),
        "premise: the producer made the produced outcome"
    );
    out.push((
        "EpisodicIssue/Produced",
        EpisodicIssue::SCHEMA_VERSION,
        id_of(&produced),
    ));
    let nothing = EpisodicIssue::derive(std::iter::empty(), 1, now).expect("an empty digest");
    assert!(
        matches!(nothing.outcome, EpisodicOutcome::NothingKnowable { .. }),
        "premise"
    );
    out.push((
        "EpisodicIssue/NothingKnowable",
        EpisodicIssue::SCHEMA_VERSION,
        id_of(&nothing),
    ));

    // Causal.
    let edges = [CausalEdge::new(
        "oil",
        "airlines",
        Mechanism::SupplyChain,
        0.5,
        Duration::from_days(1),
        known,
    )
    .expect("a valid edge")];
    let produced = CausalIssue::derive(edges.iter(), Some(known), now).expect("a causal digest");
    assert!(
        matches!(produced.outcome, CausalOutcome::Produced { .. }),
        "premise: the producer made the produced outcome"
    );
    out.push((
        "CausalIssue/Produced",
        CausalIssue::SCHEMA_VERSION,
        id_of(&produced),
    ));
    let never = CausalIssue::derive(std::iter::empty(), None, now).expect("a never-absorbed issue");
    assert!(
        matches!(never.outcome, CausalOutcome::NeverAbsorbed { .. }),
        "premise"
    );
    out.push((
        "CausalIssue/NeverAbsorbed",
        CausalIssue::SCHEMA_VERSION,
        id_of(&never),
    ));
    let mut inactive = never.clone();
    inactive.outcome = CausalOutcome::NothingActive {
        held: 1,
        decayed: 1,
        last_updated: known,
    };
    out.push((
        "CausalIssue/NothingActive",
        CausalIssue::SCHEMA_VERSION,
        id_of(&inactive),
    ));

    // Belief.
    let formed = Timestamp::from_secs(1_999_950);
    let open = [episode(Timestamp::from_secs(1_999_900), known)];
    let produced = BeliefIssue::derive(open.iter(), Some(formed), now).expect("a belief map");
    assert!(
        matches!(produced.outcome, BeliefOutcome::Produced { .. }),
        "premise: the producer made the produced outcome"
    );
    out.push((
        "BeliefIssue/Produced",
        BeliefIssue::SCHEMA_VERSION,
        id_of(&produced),
    ));
    let never = BeliefIssue::derive(std::iter::empty(), None, now).expect("a never-formed issue");
    assert!(
        matches!(never.outcome, BeliefOutcome::NeverFormed { .. }),
        "premise"
    );
    out.push((
        "BeliefIssue/NeverFormed",
        BeliefIssue::SCHEMA_VERSION,
        id_of(&never),
    ));
    let mut stale = never.clone();
    stale.outcome = BeliefOutcome::NothingCurrent {
        open: 1,
        aged_out: 1,
        formed_at: formed,
    };
    out.push((
        "BeliefIssue/NothingCurrent",
        BeliefIssue::SCHEMA_VERSION,
        id_of(&stale),
    ));

    // Whitelist: every field public, so a filled sample is built directly.
    let terms = HoldingTerms {
        representation: HoldingRepresentation::Wrapped,
        settlement: HoldingSettlement::Pending,
    };
    let whitelist = CycleWhitelist {
        cycles: BTreeMap::from([("cycle-1".to_string(), "path-1".to_string())]),
        conversions: vec![WhitelistedConversion {
            venue: "XNYS".to_string(),
            venue_class: VenueClass::Exchange,
            market: "USD-AAA".to_string(),
            from: "USD".to_string(),
            to: "AAA".to_string(),
            side: BookSide::Ask,
            cost_fraction: Decimal::from_int(1),
            costs: Some(WhitelistedCosts {
                tax_duty_fraction: Decimal::from_int(1),
                logistics_fraction: Decimal::from_int(2),
                settlement_risk_fraction: Decimal::from_int(3),
                fill_probability: Decimal::from_int(4),
                borrow_rate_annual: Decimal::from_int(5),
            }),
            from_terms: Some(terms),
            to_terms: Some(terms),
        }],
        start_sizes: BTreeMap::from([("USD".to_string(), Decimal::from_int(100))]),
        market_reference: vec![ReferencedMarket {
            venue: "XNYS".to_string(),
            venue_class: VenueClass::Exchange,
            market: "USD-AAA".to_string(),
            base: "AAA".to_string(),
            quote: "USD".to_string(),
            cost_fraction: Decimal::from_int(1),
        }],
    };
    let issue = |outcome| WhitelistIssue {
        cell: "london-1".to_string(),
        issued_at: now,
        whitelist: whitelist.clone(),
        outcome,
    };
    for (name, outcome) in [
        ("WhitelistIssue/NoPolicy", WhitelistOutcome::NoPolicy),
        (
            "WhitelistIssue/NoLiveGrant",
            WhitelistOutcome::NoLiveGrant {
                strategy: strategy(),
            },
        ),
        (
            "WhitelistIssue/Emitted",
            WhitelistOutcome::Emitted {
                edges: 2,
                sized_against: "limit-1".to_string(),
                withdrawn: vec!["XNAS".to_string()],
            },
        ),
        (
            "WhitelistIssue/AllWithdrawn",
            WhitelistOutcome::AllWithdrawn {
                venues: vec!["XNYS".to_string()],
            },
        ),
    ] {
        out.push((name, WhitelistIssue::SCHEMA_VERSION, id_of(&issue(outcome))));
    }
    out
}

fn id_of<T: EventBody>(sample: &T) -> String {
    let shape = Shape::of(sample).expect("a sample serialises to a shape");
    SchemaId::new(T::TOPIC.name(), T::SCHEMA_VERSION, &shape)
        .as_str()
        .to_string()
}

fn fill() -> FillBooked {
    FillBooked {
        order_id: "ord-1".to_string(),
        fill_id: "fill-1".to_string(),
        object_id: "obj-AAA".to_string(),
        venue: "XNYS".to_string(),
        side: Side::Buy,
        quantity: Decimal::from_int(10),
        price: Decimal::from_int(100),
        costs: Decimal::from_int(1),
        at: Timestamp::from_secs(1_760_000_000),
        simulated: true,
    }
}

fn attribution() -> AttributionRecorded {
    AttributionRecorded {
        cycle: 7,
        at: Timestamp::from_secs(1_760_000_000),
        fills: 1,
        total_pnl: Decimal::from_int(5),
        book_total: Decimal::from_int(5),
        unmarked: 0,
        unkeyed: 0,
        by_source: BTreeMap::from([("market".to_string(), Decimal::from_int(5))]),
        by_dimension: BTreeMap::from([(
            "strategy".to_string(),
            BTreeMap::from([("s-1".to_string(), Decimal::from_int(5))]),
        )]),
        capital_by_forecaster: BTreeMap::from([("model:m-1".to_string(), Decimal::from_int(500))]),
    }
}

fn user() -> UserId {
    UserId::new("user-1").unwrap()
}

fn strategy() -> StrategyId {
    StrategyId::new("s-1")
}

fn at() -> Timestamp {
    Timestamp::from_secs(1_760_000_000)
}

fn booked(basis: BookingBasis) -> LedgerEntry {
    LedgerEntry::Booked {
        strategy: strategy(),
        source: "market".to_string(),
        currency: Currency::USD,
        amount: Decimal::from_int(5),
        basis,
    }
}

fn ledger_entries() -> Vec<(&'static str, LedgerEntry)> {
    vec![
        (
            "LedgerEntry::Funded",
            LedgerEntry::Funded {
                user: user(),
                strategy: strategy(),
                currency: Currency::USD,
                amount: Decimal::from_int(100),
            },
        ),
        (
            "LedgerEntry::Booked/DeskWhole",
            booked(BookingBasis::DeskWhole {
                user: user(),
                reason: "no user at work".to_string(),
            }),
        ),
        (
            "LedgerEntry::Booked/ProRata",
            booked(BookingBasis::ProRata {
                shares: vec![UserShare {
                    user: user(),
                    amount: Decimal::from_int(5),
                }],
                entitlement_total: Decimal::from_int(100),
                remainder: Decimal::ZERO,
                remainder_to: user(),
            }),
        ),
        (
            "LedgerEntry::Booked/Refused",
            booked(BookingBasis::Refused {
                reason: "no entitlement".to_string(),
            }),
        ),
        (
            "LedgerEntry::FundingRefused",
            LedgerEntry::FundingRefused {
                user: user(),
                strategy: strategy(),
                amount: Decimal::from_int(100),
                gate: "mandate".to_string(),
                reason: "no mandate".to_string(),
            },
        ),
        (
            "LedgerEntry::InflowExpected",
            LedgerEntry::InflowExpected {
                user: user(),
                strategy: strategy(),
                currency: Currency::USD,
                reference: "wire-1".to_string(),
                amount: Decimal::from_int(100),
                declared_at: at(),
                declared_by: "operator".to_string(),
            },
        ),
        (
            "LedgerEntry::InflowCancelled",
            LedgerEntry::InflowCancelled {
                user: user(),
                strategy: strategy(),
                reference: "wire-1".to_string(),
                amount: Decimal::from_int(100),
                cancelled_at: at(),
                cancelled_by: "operator".to_string(),
            },
        ),
    ]
}

fn cycle_journal() -> CycleJournalEntry {
    CycleJournalEntry {
        cycle: 7,
        correlation_id: "cor-1".to_string(),
        started_at: at(),
        finished_at: at(),
        stages_ran: 8,
        produced: 3,
        problems: vec!["a problem".to_string()],
        halted: false,
        compute_cost: Decimal::from_int(1),
        cost_by: None,
        summary: "a summary".to_string(),
        calibration: None,
        counterfactuals: None,
        rule_review: None,
        strategy_review: None,
        family_structure: None,
        horizon_arming: None,
        pre_positioning: None,
        solver_routing: None,
        second_order: None,
        experience: None,
        sensed: vec![SensedRef {
            correlation_id: "cor-0".to_string(),
            event_id: "evt-1".to_string(),
            topic: "market.bar".to_string(),
        }],
        sensed_unlisted: 1,
        risk_discovery: None,
        self_model: None,
    }
}

/// The same entry with the two sub-journals LEARN writes most often filled,
/// and its per-dimension cost report,
/// and every collection inside them non-empty, so a rename or a retyped field
/// inside either is part of the id.
fn cycle_journal_filled() -> CycleJournalEntry {
    let earned = Simulated::of(Decimal::from_int(2));
    let cut = |key: &str| BTreeMap::from([(key.to_string(), Decimal::from_int(1))]);
    CycleJournalEntry {
        cost_by: Some(qip_cost_router::CostReport {
            strategy: cut("central-desk"),
            model: cut("no-model"),
            data_source: cut("unattributed"),
            region: cut("home"),
        }),
        calibration: Some(CalibrationJournal {
            evaluated_this_cycle: 2,
            evaluations_in_window: 30,
            brier_score: 0.2,
            confidence_adjustment: 0.9,
            is_overconfident: true,
            hit_rate_by_agent: BTreeMap::from([("skeptic".to_string(), 0.6)]),
        }),
        counterfactuals: Some(CounterfactualJournal {
            scored: 1,
            regrets: 1,
            deferred: 1,
            fills_scored: 1,
            fills_deferred: 1,
            declined_outcomes: vec![DeclinedScore {
                order_id: OrderId::from_string("ord-1"),
                object_id: ObjectId::from_string("obj-1"),
                gate: "pre-trade-risk".to_string(),
                declined_at: at(),
                scored_at: at(),
                would_have_earned: earned,
                regret: true,
                alternatives: 2,
                rules: vec!["max-position".to_string()],
                readings: vec![RuleReading {
                    rule: "max-position".to_string(),
                    observed: 1.5,
                    bound: 1.0,
                }],
                venue: Some("sim".to_string()),
                method: EstimationMethod::BarOpenReplay,
                models: Some(vec!["ridge@3".to_string()]),
            }],
            fill_outcomes: vec![FillScore {
                order_id: OrderId::from_string("ord-2"),
                object_id: ObjectId::from_string("obj-1"),
                venue: "sim".to_string(),
                filled_at: at(),
                scored_at: at(),
                smaller_favoured: true,
                larger_favoured: false,
                trade_error_bps: Some(1.0),
                unfilled: Decimal::from_int(1),
                realised_slippage_bps: Some(1.0),
                predicted_slippage_bps: Some(1.0),
                predicted_outcome_bps: Some(1.0),
                realised_outcome_bps: Some(1.0),
                outcome_error_bps: Some(1.0),
                models: Some(vec!["ridge@3".to_string()]),
            }],
            cell_declined_scored: 1,
            cell_declined_outcomes: vec![CellDeclinedScore {
                order_id: OrderId::from_string("ord-3"),
                cell: "newyork-1".to_string(),
                gate: "envelope".to_string(),
                object_id: ObjectId::from_string("obj-1"),
                venue: "sim".to_string(),
                declined_at: at(),
                scored_at: at(),
                would_have_earned: earned,
                regret: false,
                method: EstimationMethod::BarOpenReplay,
            }],
        }),
        ..cycle_journal()
    }
}

/// The three remaining optional sub-journals filled, every collection inside
/// them non-empty. Separate from `cycle_journal_filled` so a rename inside
/// one of these is attributed to this lock and not to the first.
fn cycle_journal_reviews() -> CycleJournalEntry {
    CycleJournalEntry {
        rule_review: Some(RuleReviewJournal {
            defended: vec!["max-position".to_string()],
            dormant: vec!["max-notional".to_string()],
            proposed: vec!["max-leverage".to_string()],
            withdrawn: vec!["max-drawdown".to_string()],
        }),
        strategy_review: Some(StrategyReviewJournal {
            reviewed: 4,
            demoted: 1,
            retired: 1,
            dispositioned: 1,
            dispositions_refused: 1,
            skipped: 1,
        }),
        family_structure: Some(FamilyStructureJournal {
            sessions: 120,
            strategies: 6,
            excluded_unaligned: 1,
            excluded_flat: 1,
            families: 2,
            stress_sessions: 12,
            calm_sessions: 108,
            mean_stress_excess: 0.1,
            mean_intra_family_correlation: 0.5,
            mean_inter_family_correlation: 0.2,
            pairs_calm_would_have_misfiled: 1,
            pairs_total: 15,
        }),
        ..cycle_journal()
    }
}

/// `horizon_arming`, `pre_positioning`, `second_order` and `solver_routing`
/// filled, every collection inside them non-empty and every optional field of
/// the quantum dispatch present, and `solver_routing.compute` filled: the
/// compiled task with its declined formulation, a verdict for every substrate,
/// both information-value estimates with every optional figure present, a
/// measurement, an ensemble feature, the research domain and the advantage
/// standing. Without it a field renamed inside the optimisation engine's
/// decision changed the sealed bytes of every cycle that routed a solver.
fn cycle_journal_computed() -> CycleJournalEntry {
    CycleJournalEntry {
        horizon_arming: Some(HorizonArming {
            strategies_budgeted: 2,
            budgeted: Decimal::from_int(3),
            liability: Decimal::from_int(1),
            standings: vec![HorizonStanding {
                bucket: HorizonBucket::new("years").unwrap(),
                treatment: "pooled".to_string(),
                pool: Decimal::from_int(10),
                committed: Decimal::from_int(4),
            }],
            unsettled: Some("the register is disputed".to_string()),
            unbudgeted: vec!["strategy-x: no budget".to_string()],
        }),
        pre_positioning: Some(PrePositioningJournal {
            planned_at: at(),
            scored_at: at(),
            moves_planned: 2,
            lanes_scored: 1,
            positioned: Decimal::from_int(5),
            covered: Decimal::from_int(4),
            shortfall: Decimal::from_int(1),
            idle_surplus: Decimal::from_int(1),
            transfer_cost: Decimal::from_int(1),
            net_value: Decimal::from_int(2),
            coverage_ratio_stat: 0.8,
            bias_stat: 0.1,
            interval_hit_rate_stat: 0.9,
        }),
        second_order: Some(SecondOrderJournal {
            positions_examined: 3,
            edges_considered: 4,
            dependencies_found: 2,
            dependencies_truncated: 1,
            drivers: vec![SecondOrderDriver {
                entity: "supplier".to_string(),
                drives: BTreeSet::from(["ACME".to_string()]),
                instruments_exposed: 1,
                unheld_instruments: BTreeSet::from(["BETA".to_string()]),
                exposure_truncated: 0,
            }],
        }),
        solver_routing: Some(SolverRoutingJournal {
            chosen: "classical".to_string(),
            ran: vec!["classical".to_string(), "annealing".to_string()],
            objective: 1.5,
            classical_objective: 1.4,
            improvement_over_classical: 0.07,
            measured_quantum_advantage: Some(0.01),
            quantum_note: "attempted".to_string(),
            quantum_dispatch: QuantumDispatch {
                harvested: Some(1),
                harvested_after_cycles: Some(2),
                submitted: Some(3),
                pending: Some(4),
                abandoned: Some(5),
                lost: Some(6),
                cost_micros: 7,
                notes: vec!["judged the pending job".to_string()],
            },
            compute: Some(compute_decision()),
        }),
        ..cycle_journal()
    }
}

/// A compute decision with every collection non-empty and every optional field
/// present, so each nested type is part of the id.
fn compute_decision() -> ComputeDecision {
    let information_value = |substrate| InformationValue {
        trials: 40,
        wins: 25,
        win_probability: 0.62,
        expected_gain: 0.03,
        cost_micros: 1_500,
        cleared: true,
        substrate,
        repeatability: Some(0.9),
        mean_latency_cycles: Some(2.0),
        calibration_brier: Some(0.2),
        expected_value_micros: 4_000,
        spent_before_micros: 500,
    };
    ComputeDecision {
        task: CompiledTask {
            class: TaskClass::CombinatorialOptimisation,
            variables: 12,
            constraints: vec!["budget".to_string()],
            objective: "minimise tracking error".to_string(),
            tolerance: 0.001,
            deadline: Duration::from_secs(30),
            verification: vec!["feasible".to_string()],
            classical: Formulation::QuadraticProgram,
            quantum: Some(Formulation::Qubo),
            declined: vec![DeclinedFormulation {
                form: QuantumForm::Kernel,
                family: "kernel".to_string(),
                reason: "no kernel family is admitted".to_string(),
            }],
            discrete: true,
        },
        verdicts: vec![SubstrateVerdict {
            substrate: Substrate::Cpu,
            role: SubstrateRole::Answered,
            reason: "the classical baseline answered".to_string(),
        }],
        information_value: Some(information_value(Substrate::Qpu)),
        inspired_information_value: Some(information_value(Substrate::QuantumInspired)),
        measurements: vec![SolverMeasurement {
            solver: "classical".to_string(),
            substrate: Substrate::Cpu,
            problem_size: 12,
            outcome: MeasurementOutcome::Answered,
            verified: true,
            beat_baseline: false,
            used: true,
            quality: 1.0,
            cost_micros: 10,
            latency_cycles: 1,
            predicted_win_probability: Some(0.5),
        }],
        ensemble: vec![EnsembleFeature {
            substrate: Substrate::QuantumInspired,
            solver: "annealing".to_string(),
            objective: 1.5,
            gap_to_baseline: 0.1,
            selection_overlap: 0.8,
            feasible: true,
        }],
        quantum_billed_micros: 2_500,
        research_domain: Some(ResearchDomain::CapitalPlacement),
        advantage: AdvantageStanding {
            counts: false,
            unmet: vec!["minimum trials".to_string()],
        },
    }
}

/// `experience`, `risk_discovery` and `self_model` filled, every collection
/// inside them non-empty, every optional field present, and the self model's
/// uncertainty map holding both a reading and an absent one (a withdrawn
/// reading is the other half of its shape).
fn cycle_journal_judgement() -> CycleJournalEntry {
    let exposure = || ExposureFinding {
        exposure: "market".to_string(),
        figure: Some(0.2),
        bound: Some(0.3),
        verdict: "within".to_string(),
        detail: "a detail".to_string(),
    };
    CycleJournalEntry {
        experience: Some(ExperienceReport {
            regimes: BTreeMap::from([(
                "calm".to_string(),
                RegimeExperience {
                    episodes: 4,
                    traded: 2,
                    last_seen: at(),
                },
            )]),
            blind_spots: BTreeSet::from(["crisis".to_string()]),
            unknown: BTreeSet::from(["mystery".to_string()]),
            episodes_examined: 4,
        }),
        risk_discovery: Some(RiskDiscovery {
            crowded: vec![CrowdedPosition {
                instrument: "ACME".to_string(),
                cells: vec!["newyork-1".to_string()],
                net: Decimal::from_int(3),
                gross: Decimal::from_int(5),
                share_of_gross: 0.4,
                cells_disagree: true,
            }],
            factor: Some(BTreeMap::from([(
                "value".to_string(),
                Decimal::from_int(1),
            )])),
            causal_drivers: Some(BTreeMap::from([(
                "rates".to_string(),
                Decimal::from_int(2),
            )])),
            emerging: vec![EmergingRisk {
                axis: "sector".to_string(),
                bucket: "energy".to_string(),
                previous: Some(Decimal::from_int(1)),
                current: Decimal::from_int(2),
            }],
            market_exposure: vec![exposure()],
            principal: Some(PrincipalRisk {
                model_id: "pca-1".to_string(),
                window: 60,
                loadings: BTreeMap::from([("ACME".to_string(), 0.5)]),
                variance_share: 0.6,
                unmodelled: vec!["BETA".to_string()],
            }),
            counterparty_exposure: vec![exposure()],
        }),
        self_model: Some(SelfModelJournal {
            uncertainty: BTreeMap::from([
                (
                    "calm".to_string(),
                    Some(UncertaintyReading {
                        resolved: 12,
                        prior_share: 0.4,
                        below_minimum_sample: false,
                    }),
                ),
                ("withdrawn".to_string(), None),
            ]),
            health: Some(OperationalHealth {
                observed_at: at(),
                halted: false,
                degraded: BTreeMap::from([(Capability::Feed, Freshness::Stale)]),
            }),
        }),
        ..cycle_journal()
    }
}

fn computed() -> Vec<(&'static str, u32, String)> {
    vec![
        ("FillBooked", FillBooked::SCHEMA_VERSION, id_of(&fill())),
        (
            "AttributionRecorded",
            AttributionRecorded::SCHEMA_VERSION,
            id_of(&attribution()),
        ),
    ]
    .into_iter()
    .chain(
        ledger_entries()
            .into_iter()
            .map(|(name, entry)| (name, LedgerEntry::SCHEMA_VERSION, id_of(&entry))),
    )
    .chain([
        (
            "CycleJournalEntry",
            CycleJournalEntry::SCHEMA_VERSION,
            id_of(&cycle_journal()),
        ),
        (
            "CycleJournalEntry/calibration+counterfactuals",
            CycleJournalEntry::SCHEMA_VERSION,
            id_of(&cycle_journal_filled()),
        ),
        (
            "CycleJournalEntry/rule_review+strategy_review+family_structure",
            CycleJournalEntry::SCHEMA_VERSION,
            id_of(&cycle_journal_reviews()),
        ),
        (
            "CycleJournalEntry/horizon_arming+pre_positioning+second_order+solver_routing",
            CycleJournalEntry::SCHEMA_VERSION,
            id_of(&cycle_journal_computed()),
        ),
        (
            "CycleJournalEntry/experience+risk_discovery+self_model",
            CycleJournalEntry::SCHEMA_VERSION,
            id_of(&cycle_journal_judgement()),
        ),
        (
            "RegionWentDark",
            RegionWentDark::SCHEMA_VERSION,
            id_of(&region_went_dark()),
        ),
        (
            "RegionSpokeAgain",
            RegionSpokeAgain::SCHEMA_VERSION,
            id_of(&region_spoke_again()),
        ),
        (
            "RetirementDisposition",
            RetirementDisposition::SCHEMA_VERSION,
            id_of(&retirement_disposition()),
        ),
        (
            "DispositionRefused",
            DispositionRefused::SCHEMA_VERSION,
            id_of(&disposition_refused()),
        ),
    ])
    .chain(issue_samples())
    .collect()
}

#[test]
fn each_hash_chained_kernel_body_has_the_shape_its_version_locks() {
    let computed = computed();
    assert_eq!(
        computed.len(),
        LOCKED.len(),
        "premise: every locked body is computed"
    );
    for ((name, version, id), (locked_name, locked_version, locked_id)) in
        computed.iter().zip(LOCKED)
    {
        assert_eq!(name, locked_name);
        assert!(
            version == locked_version && id == locked_id,
            "{name} is now version {version} with schema id {id}; the lock says version \
             {locked_version} with {locked_id}. A changed shape needs a bumped SCHEMA_VERSION \
             and both committed here together"
        );
    }
}
