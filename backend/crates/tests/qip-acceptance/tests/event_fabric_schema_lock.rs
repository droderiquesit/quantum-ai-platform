//! The event-fabric schema lock (ADR 0100 §5, FABRIC-023/024, CONTRACT-046/047).
//!
//! `qip_events::event_fabric::schema_id::SchemaId` hashes a body's full
//! recursive [`Shape`](qip_events::event_fabric::schema_id::Shape) — the
//! fix for `SchemaRegistry`'s own fingerprint, which only sees the top-level
//! field names and so lets a nested field silently retype underneath an
//! unchanged field list. This suite is the control that actually uses that
//! id: it locks the shape of every body a slice stream may admit — the six
//! reflex topics `qip-events`' catalogue binds
//! (`event_fabric::bindings::ALL`) and the three P0 control frames
//! (`RiskApproved`, `PolicyDistributed`, `KillSwitchEngaged`; ADR 0100 §5's
//! `QosClass::P0Control` row: "capital grants, policy, halt") — against a
//! committed row in `qip-events/schemas.lock.json`, and fails whenever a
//! computed shape and its committed row disagree.
//!
//! **Inverted from FABRIC-025's usual direction, and recorded as a deviation
//! pending C2 rather than claimed as codegen** (see `schema_id.rs`'s own doc
//! comment): the lock file is generated from the Rust types below, by a
//! human running this suite and copying the pretty-printed mismatch into
//! `schemas.lock.json`, not the other way round. This file never opens the
//! lock for writing — only [`std::fs::read_to_string`] — so a passing run is
//! never a run that quietly rewrote the thing it was supposed to check.
//!
//! # Why every fixture is built with no field left `None` or empty
//!
//! [`Shape::of`] reads a *sample*, not a type: an `Option<T>` that happens to
//! be `None`, or a `Vec<T>` that happens to be empty, serialises to `null` or
//! `[]` and reads back as [`Shape::Null`] or an unknown-element array, which
//! hides a retype of `T` behind a shape the lock cannot see. Every fixture
//! here is deliberately built with its optional fields `Some(..)` and its
//! collections non-empty — `PassMarker::readings`'s three wire readings,
//! every `Decision::Filled` posting field, every one of
//! [`qip_contracts::policy::PolicyPayload`]'s twelve slots produced rather
//! than left at [`qip_contracts::policy::Slot::unproduced`] — so the shape
//! this lock commits is the fullest one the type can carry today, not the
//! thinnest one a sparse sample happened to produce.
//!
//! One field this cannot reach: [`qip_contracts::reflex::JournalEntry`]'s own
//! `Serialize` is hand-written, not derived, and a v1 entry writes no
//! `version` key at all while a v2 entry writes `at` as an integer and adds
//! `version` as a string (`qip_contracts::reflex`'s own doc comment). The two
//! chain versions are two different wire shapes for one Rust type, and no
//! single sample can carry both. This lock is taken over a v2 sample —
//! "every new entry is sealed under it" per that module's doc comment — and
//! a v1 entry's narrower shape is intentionally not covered: it is a
//! historical wire form nothing produces any more, not a retype this lock
//! failed to notice.
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use qip_contracts::capital::CapitalEnvelope;
use qip_contracts::governance::{Entitlement, Usage};
use qip_contracts::market_event::MarketEvent;
use qip_contracts::message::{BookSide, MarketMessage, MessageBody, TradeCondition};
use qip_contracts::policy::{
    AdversaryProfiles, BeliefPriors, CausalDigest, CycleWhitelist, Dispositions, EpisodicDigest,
    FeasibilityConstraints, GrantManifest, HaltCommand, InventoryTargets, ModelManifest,
    PlanDigest, PolicyPayload, RegimeState, RiskEnvelopeSnapshot, Slot, WhitelistedConversion,
};
use qip_contracts::reflex::{ChainSpan, ChainVersion, Decision, Gap, JournalEntry, OutcomeRecord};
use qip_contracts::replay::{
    AppliedReadings, ControlPosition, PassMarker, PressureRecord, WireRecord,
};
use qip_contracts::signal::StrategyId;
use qip_contracts::venue::{Origin, VenueClass, VenueId};
use qip_core::{Duration, EventId, ObjectId, Timestamp, dec};
use qip_events::event_fabric::bindings::{self, TopicBinding};
use qip_events::event_fabric::schema_id::{SchemaId, Shape};
use qip_events::{EventBody, Topic};
use qip_mesh::spine::{CapitalGrantFrame, HaltFrame, PolicyFrame};

/// The trust root fixtures sign with. Not a secret: this file never runs
/// against a deployed process, and a real key is read through
/// `qip_core::secret` there, never here.
const TEST_KEY: &[u8] = b"schema-lock-fixture-key-of-decent-length";

fn t(secs: i64) -> Timestamp {
    Timestamp::from_secs(1_760_000_000 + secs)
}

// --- one committed row ------------------------------------------------------

/// One row of `schemas.lock.json`: the topic and version a body is bound at,
/// the Rust type sampled to compute its shape, the [`SchemaId`] that shape
/// hashes to, and the shape itself.
///
/// The shape is committed, not only its hash, because a hash can say that a
/// body changed and never how. `qip event-fabric schema-gate` (CICD-070)
/// compares the base branch's lock with the head's, and telling a field that
/// was added from one that was removed takes both shapes.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct LockRow {
    topic: String,
    version: u32,
    type_name: String,
    schema_id: String,
    shape: Shape,
}

fn row_for<T: EventBody>(sample: &T) -> LockRow {
    let shape = Shape::of(sample).expect("an EventBody fixture serialises to compute its shape");
    let schema_id = SchemaId::new(T::TOPIC.name(), T::SCHEMA_VERSION, &shape);
    LockRow {
        topic: T::TOPIC.name().to_string(),
        version: T::SCHEMA_VERSION,
        type_name: std::any::type_name::<T>().to_string(),
        schema_id: schema_id.as_str().to_string(),
        shape,
    }
}

/// Like [`row_for`], for a reflex body: `qip-contracts` owns these types and
/// deliberately never implements `EventBody` for them (`bindings.rs`'s own
/// doc comment — the binding is a constant table `qip-events` holds about
/// its own closed set, not a dependency edge). So the topic and version come
/// from the binding `qip-events` already commits to, not from the type.
fn row_for_binding<T: serde::Serialize>(binding: TopicBinding, sample: &T) -> LockRow {
    let shape = Shape::of(sample).expect("a reflex fixture serialises to compute its shape");
    let schema_id = SchemaId::new(binding.topic.name(), binding.schema_version, &shape);
    LockRow {
        topic: binding.topic.name().to_string(),
        version: binding.schema_version,
        type_name: std::any::type_name::<T>().to_string(),
        schema_id: schema_id.as_str().to_string(),
        shape,
    }
}

// --- the six reflex fixtures -------------------------------------------------

/// Every field present and non-empty, so the locked shape is the type's.
fn feature_digest_sample() -> qip_contracts::replay::FeatureDigest {
    use qip_contracts::replay::{FeatureDigest, FeatureReading, InstrumentDigest};
    FeatureDigest {
        cell: "cell-nynj".to_string(),
        session: "session-2026-09-26T00".to_string(),
        pass: 7,
        now_ns: 1_760_000_000_000_000_000,
        instruments: vec![InstrumentDigest {
            subject: "obj-AAA".to_string(),
            features: vec![FeatureReading {
                name: "realised_vol[window=20]".to_string(),
                value: qip_contracts::FeatureValue::Statistic(0.2),
                revision: 3,
            }],
        }],
        ticks: 1_000,
        applied: 4,
        applied_from_ns: 1_760_000_000_000_000_000,
        applied_to_ns: 1_760_000_000_000_000_400,
        applied_digest: "applied-digest-abc".to_string(),
        // ADR 0428: the pack carried with a flag, so the lock sees the
        // nested `integrity` element's shape rather than an empty array.
        // Built through the pack's own validating decoder; its fields are
        // private to `qip-contracts`.
        market_state: Some(
            serde_json::from_value(serde_json::json!({
                "kind": "book",
                "from": qip_core::Timestamp::from_secs(1_760_000_000),
                "to": qip_core::Timestamp::from_secs(1_760_000_001),
                "horizon": qip_core::Duration::from_secs(1),
                "feature_lineage": ["reflex.market_event.applied@applied-digest-abc"],
                "integrity": [{"sequence_gap": {"stream": "XNYS/itch-a/0", "missing": 2}}],
            }))
            .expect("the market state pack fixture decodes"),
        ),
    }
}

fn pass_marker_sample() -> PassMarker {
    PassMarker {
        cell: "cell-nynj".to_string(),
        session: "session-2026-09-26T00".to_string(),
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
        // All three readings `Some`, not `AppliedReadings::default()`'s all
        // `None` — a sample with every reading absent would lock a shape
        // that cannot tell `Option<PressureRecord>` from a retyped field
        // that happens to serialise to `null` too.
        readings: AppliedReadings {
            journal_pressure: Some(PressureRecord::new("nominal", "spool at 12%")),
            halt_flag: Some(WireRecord::new("clear", "no halt flag set")),
            region_wire: Some(WireRecord::new("healthy", "all regions lit")),
            custody_statement: None,
        },
        config_digest: "config-digest-1".to_string(),
        plan_digest: "plan-digest-1".to_string(),
        gateway_seed: 42,
        binary_version: "qip-edge-node@sha256:deadbeef".to_string(),
    }
}

/// A v2-sealed entry with every posting field on `Decision::Filled` present
/// (`side`, `quote_unit`, `fee`) — see the module doc comment for why v2 and
/// not v1.
fn journal_entry_sample() -> JournalEntry {
    JournalEntry {
        sequence: 42,
        at: t(5),
        decision: Decision::Filled {
            order_id: "order-1".to_string(),
            venue: "XNYS".to_string(),
            object: "obj-ACME".to_string(),
            quantity: "100".to_string(),
            price: "100.25".to_string(),
            simulated: true,
            shares: vec![("alpha".to_string(), "100".to_string())],
            side: Some(BookSide::Ask),
            quote_unit: Some("USD".to_string()),
            fee: Some("0.50".to_string()),
            decision_sequence: None,
        },
        digest: "digest-1".to_string(),
        version: ChainVersion::V2,
    }
}

fn outcome_record_sample() -> OutcomeRecord {
    OutcomeRecord {
        cell: "cell-nynj".to_string(),
        session: 3,
        journal_sequence: 42,
        journal_digest: "digest-1".to_string(),
        entry: journal_entry_sample(),
    }
}

fn chain_span_sample() -> ChainSpan {
    ChainSpan {
        cell: "cell-nynj".to_string(),
        session: 3,
        first_seq: 10,
        last_seq: 41,
        tail_digest: "tail-digest-1".to_string(),
    }
}

fn gap_sample() -> Gap {
    Gap {
        stream: "itch-a/0".to_string(),
        from_seq: 100,
        to_seq: 105,
        reason: "spool pressure shed the window".to_string(),
    }
}

fn market_event_sample() -> MarketEvent {
    let origin = Origin::new(VenueId::new("XNYS"), "itch-a", 0, 1);
    let payload = MarketMessage::new(
        ObjectId::from_string("obj-ACME"),
        origin,
        MessageBody::Trade {
            price: dec!("100.25"),
            quantity: dec!("100"),
            condition: TradeCondition::Regular,
            // `Some`, not `None`: the aggressor is optional on the wire and
            // this fixture must not hide a retype of `BookSide` behind an
            // absent field.
            aggressor: Some(BookSide::Bid),
        },
        t(0),
        // The payload's capture instant is the header's receive instant
        // below: `MarketEvent::new` admits through `Admitted::admit`, which
        // refuses two accounts of one instant (R12-TICK-2053).
        t(1),
    );
    let hash = MarketEvent::hash_payload(&payload).expect("the fixture payload hashes");
    MarketEvent::new(
        payload,
        t(0),
        t(1),
        t(2),
        Duration::from_millis(5),
        hash,
        Entitlement::Granted {
            dataset: "xnys-itch".to_string(),
            usage: Usage::Trade,
            expires_at: t(10_000),
        },
    )
    .expect("the market event fixture holds together")
}

// --- the three P0 control frames ---------------------------------------------

fn capital_grant_frame_sample() -> CapitalGrantFrame {
    let envelope = CapitalEnvelope::new(
        StrategyId::new("mean-reversion-1"),
        "cell-nynj",
        dec!("1000000"),
        dec!("100000"),
        dec!("50000"),
        vec![VenueId::new("XNYS")],
        t(0),
        t(3600),
        "alice@example.com",
        "signature-placeholder",
    )
    .expect("the capital envelope fixture holds together");
    CapitalGrantFrame(envelope)
}

/// Every one of [`PolicyPayload`]'s thirteen slots produced, none left at
/// [`Slot::unproduced`] — an unproduced slot serialises absent or `null` and
/// would hide a retype of the slot's payload behind a shape this lock cannot
/// see. Every collection inside a slot is non-empty for the same reason.
fn policy_payload_sample() -> PolicyPayload {
    let mut payload = PolicyPayload::unproduced(9, "cell-nynj", t(0));
    payload.valid_for = Duration::from_secs(300);
    payload.halted = false;
    payload.trained_models = Slot::produced(
        ModelManifest::unreleased(BTreeMap::from([(
            "model-a".to_string(),
            "digest-a".to_string(),
        )])),
        t(0),
    );
    payload.compiled_plan = Slot::produced(
        PlanDigest {
            digest: "plan-digest-1".to_string(),
            strategies: 3,
        },
        t(0),
    );
    payload.belief_priors = Slot::produced(
        BeliefPriors {
            priors: BTreeMap::from([("AAPL".to_string(), 0.62)]),
        },
        t(0),
    );
    payload.episodic_digest = Slot::produced(
        EpisodicDigest {
            digest: "episodic-digest-1".to_string(),
            episodes: 5,
        },
        t(0),
    );
    payload.causal_digest = Slot::produced(
        CausalDigest {
            active_edges: vec!["edge-1".to_string()],
        },
        t(0),
    );
    payload.regime_state = Slot::produced(
        RegimeState {
            regime: "risk_on".to_string(),
            confidence: 0.8,
        },
        t(0),
    );
    payload.capital_grants = Slot::produced(
        GrantManifest {
            live_grants: vec!["sig-1".to_string()],
        },
        t(0),
    );
    payload.cycle_whitelist = Slot::produced(
        CycleWhitelist {
            cycles: BTreeMap::from([("cycle-1".to_string(), "path-3".to_string())]),
            conversions: vec![WhitelistedConversion {
                venue: "XNYS".to_string(),
                venue_class: VenueClass::Exchange,
                market: "obj-1".to_string(),
                from: "USD".to_string(),
                to: "AAPL".to_string(),
                side: BookSide::Ask,
                cost_fraction: dec!("0.001"),
                costs: None,
                from_terms: None,
                to_terms: None,
            }],
            start_sizes: BTreeMap::from([("USD".to_string(), dec!("1000"))]),
            market_reference: Vec::new(),
        },
        t(0),
    );
    payload.risk_envelope = Slot::produced(
        RiskEnvelopeSnapshot {
            limits: serde_json::json!({"max_gross": "1000000"}),
        },
        t(0),
    );
    payload.inventory_targets = Slot::produced(
        InventoryTargets {
            targets: BTreeMap::from([("AAPL".to_string(), dec!("100"))]),
            reference_prices: BTreeMap::from([("AAPL".to_string(), dec!("150.25"))]),
        },
        t(0),
    );
    payload.feasibility_constraints = Slot::produced(
        FeasibilityConstraints {
            minimum_order: BTreeMap::from([("XNYS".to_string(), dec!("1"))]),
            fee_floor: BTreeMap::from([("XNYS".to_string(), dec!("0.001"))]),
            tick: BTreeMap::from([("XNYS".to_string(), dec!("0.01"))]),
            withdrawn_venues: BTreeSet::from(["BADVENUE".to_string()]),
            dark_regions: BTreeSet::from(["eu-west".to_string()]),
        },
        t(0),
    );
    payload.adversary_profiles = Slot::produced(
        AdversaryProfiles {
            venues: BTreeMap::from([(
                "XNYS".to_string(),
                serde_json::json!({"posture": "defensive"}),
            )]),
        },
        t(0),
    );
    payload.dispositions = Slot::produced(
        Dispositions {
            unwinds: BTreeMap::from([(
                StrategyId::new("alpha"),
                BTreeMap::from([("AAPL".to_string(), dec!("-10"))]),
            )]),
        },
        t(0),
    );
    payload
        .signed(TEST_KEY)
        .expect("the policy payload fixture signs")
}

fn policy_frame_sample() -> PolicyFrame {
    PolicyFrame(policy_payload_sample())
}

/// ADR 0123's body. `OperationKind` is an enum, so one sample locks one
/// variant's shape: this is `TreasuryAllocation`, the desks' funding. The
/// kernel also produces `CapitalGrantFunded` (ADR 0123 decision 6) and
/// `CapitalGrantRecalled` (ADR 0123 Amendment 1), whose shapes are *not*
/// locked here: `the_lock_has_exactly_one_row_per_bound_body_and_version`
/// admits one row per topic and version, so a second variant's sample would
/// be a second row under the same key. Those kinds' shapes are proven by
/// `qip-contracts`' one-of-every-kind test and by
/// `vertical_slice_ship::a_capital_grants_funding_reaches_the_ledger_once_across_restarts`
/// and
/// `vertical_slice_ship::a_capital_grants_recall_returns_its_book_to_the_treasury_at_expiry_across_restarts`,
/// which book them at a real `qip-ledgerd`; the ADR's cost notes say so.
fn ledger_operation_sample() -> qip_contracts::ledger_operation::LedgerOperation {
    use qip_contracts::ledger_operation::{Book, LedgerOperationFields, OperationKind, Phase};
    qip_contracts::validated::Validated::new(LedgerOperationFields {
        schema_version: 1,
        operation_id: "desk:treasury-funding:0".to_string(),
        origin: "desk".to_string(),
        sequence: 0,
        recorded_at: t(0),
        settlement: qip_contracts::ledger::Settlement::Simulated,
        kind: OperationKind::TreasuryAllocation {
            treasury: "central".to_string(),
            book: Book {
                cell: "desk".to_string(),
                strategy: "desk".to_string(),
            },
            unit: "USD".to_string(),
            amount: qip_core::Decimal::from_int(100_000),
            phase: Phase::Establish,
        },
    })
    .expect("the ledger operation fixture validates")
}

fn halt_frame_sample() -> HaltFrame {
    let halt = HaltCommand::new("cell-nynj", t(0), "manual test halt")
        .signed(TEST_KEY)
        .expect("the halt command fixture signs");
    HaltFrame(halt)
}

/// The deep brain's ambient task record (R12-AMBIENT-10108): every field
/// present and non-empty, so the lock sees the whole wire shape.
fn research_task_sample() -> qip_deepbrain::ambient_tasks::ResearchTaskPublished {
    use qip_contracts::ambient::{
        ActivationReason, AmbientSignal, AttentionBudget, AttentionEvent, AuthorityBoundary,
        Detection, Disposition, Pathway, SignalClass, Trigger,
    };
    use qip_deepbrain::ambient_tasks::{ResearchTaskPublished, TaskKind};
    let trigger = Trigger::Event("ambient-weak-signal".to_string());
    let signal = AmbientSignal::new(
        "ambient-1",
        SignalClass::Opportunity,
        "weak-signal:breadth:up",
        6_000,
        trigger.clone(),
        t(0),
        Detection {
            observed_deviation: qip_core::Decimal::from_int(2),
            expected_baseline: qip_core::Decimal::from_int(1),
            horizon: qip_core::Duration::ZERO,
            novelty_bp: 6_000,
            affected_entities: vec!["weak-signal:breadth:up".to_string()],
            urgency_bp: 6_000,
            wake_targets: vec![Pathway::ResearchTask],
            evidence_ids: vec!["evidence:weak-signal:breadth:up".to_string()],
            expiry: t(300),
        },
    )
    .expect("the research task signal fixture validates");
    let attention = AttentionEvent {
        id: "attention-1".to_string(),
        signal_id: "ambient-1".to_string(),
        pathway: Pathway::ResearchTask,
        disposition: Disposition::Activated,
        at: t(10),
        reason: ActivationReason {
            class: SignalClass::Opportunity,
            trigger: trigger.clone(),
        },
        originating_models: vec!["ambient-weak-signal".to_string()],
        budget: AttentionBudget {
            per_window: 32,
            spent: 1,
        },
        priority_bp: 6_000,
        authority: AuthorityBoundary::AdvisoryOnly,
        feedback_link: "ambient-1".to_string(),
    };
    ResearchTaskPublished {
        task_id: "task-attention-1".to_string(),
        kind: TaskKind::Opportunity,
        subject: "weak-signal:breadth:up".to_string(),
        signal_class: SignalClass::Opportunity,
        pathway: Pathway::ResearchTask,
        severity_bp: 6_000,
        novelty_bp: 6_000,
        urgency_bp: 6_000,
        triggered_by: trigger,
        affected_entities: vec!["weak-signal:breadth:up".to_string()],
        evidence_ids: vec!["evidence:weak-signal:breadth:up".to_string()],
        originating_models: vec!["ambient-weak-signal".to_string()],
        priority_bp: 6_000,
        feedback_link: "ambient-1".to_string(),
        detected_at: t(0),
        expires_at: t(300),
        signal,
        attention,
    }
}

// --- every bound body, and the file that locks it ---------------------------

/// One row per body a slice stream may admit today: the six reflex topics
/// `event_fabric::bindings::ALL` names, plus the three P0 control frames.
///
/// The `match` on `binding.topic` has no wildcard fixture arm — only the
/// catch-all `panic!` below — so a seventh binding added to `ALL` fails this
/// suite loudly instead of silently locking eight of nine bodies.
fn computed_rows() -> Vec<LockRow> {
    let mut rows = Vec::new();
    for binding in bindings::ALL {
        let row = match binding.topic {
            Topic::ReflexPassMarked => row_for_binding(binding, &pass_marker_sample()),
            Topic::ReflexFeatureDigested => row_for_binding(binding, &feature_digest_sample()),
            Topic::ReflexJournalRecorded => row_for_binding(binding, &journal_entry_sample()),
            Topic::MarketEventApplied => row_for_binding(binding, &market_event_sample()),
            Topic::ReflexOutcomeRecorded => row_for_binding(binding, &outcome_record_sample()),
            Topic::ReflexChainSpan => row_for_binding(binding, &chain_span_sample()),
            Topic::EventFabricGap => row_for_binding(binding, &gap_sample()),
            other => panic!(
                "event_fabric::bindings::ALL now binds {other}, which this lock has no fixture \
                 for; add one in event_fabric_schema_lock.rs before this suite can cover it"
            ),
        };
        rows.push(row);
    }
    // Not in `bindings::ALL`: no cell produces it (ADR 0123).
    rows.push(row_for_binding(
        bindings::LEDGER_OPERATION_RECORDED,
        &ledger_operation_sample(),
    ));
    // Not in `bindings::ALL` either: only the node's archive probe writes it (ADR 0764).
    let probe_nonce = qip_core::sha256_hex(&std::process::id().to_be_bytes());
    rows.push(row_for_binding(
        bindings::PROBE_RECORDED,
        &qip_contracts::probe::ProbeRecord::new("newyork-1", &probe_nonce)
            .expect("the probe fixture validates"),
    ));
    // Not in `bindings::ALL`: the deep brain's ambient task publisher writes it
    // on the P3 research stream (R12-AMBIENT-10108).
    rows.push(row_for_binding(
        bindings::RESEARCH_TASK_PUBLISHED,
        &research_task_sample(),
    ));
    rows.push(row_for(&capital_grant_frame_sample()));
    rows.push(row_for(&policy_frame_sample()));
    rows.push(row_for(&halt_frame_sample()));
    rows.sort_by(|a, b| (a.topic.as_str(), a.version).cmp(&(b.topic.as_str(), b.version)));
    rows
}

/// `backend/crates/libs/qip-events/schemas.lock.json`, found relative to this
/// crate's own manifest so the suite runs the same wherever the workspace is
/// checked out.
fn lock_file_path() -> PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(std::path::Path::parent)
        .expect("qip-acceptance sits two levels below crates/")
        .join("libs")
        .join("qip-events")
        .join("schemas.lock.json")
}

/// The committed lock, read (never written) from disk.
fn committed_rows() -> Vec<LockRow> {
    let path = lock_file_path();
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("could not read {}: {error}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|error| {
        panic!(
            "{} does not parse as a lock row array: {error}",
            path.display()
        )
    })
}

/// The inventory `qip-events` commits beside the lock (CONTRACT-9121).
fn inventory_rows() -> Vec<qip_events::retirement::InventoryRow> {
    qip_events::retirement::parse_inventory(qip_events::retirement::EMBEDDED_CONSUMERS)
        .expect("the committed consumer inventory parses")
}

/// Committed rows that are not a computed body: a version the lock keeps
/// after its type moved past it (ADR 0156 §1.6). Each is allowed only while
/// its inventory row lists a consumer that decodes it and has not migrated;
/// a superseded row nobody reads is stale and the lock must drop it, so
/// "the lock may hold extra rows" never becomes "the lock may hold any row".
fn retained_rows(committed: &[LockRow], computed: &[LockRow]) -> Vec<LockRow> {
    let inventory = inventory_rows();
    let mut retained = Vec::new();
    for row in committed {
        if computed
            .iter()
            .any(|c| c.topic == row.topic && c.version == row.version)
        {
            continue;
        }
        let current = computed
            .iter()
            .filter(|c| c.topic == row.topic)
            .map(|c| c.version)
            .max()
            .unwrap_or_else(|| {
                panic!(
                    "schemas.lock.json holds topic {} which no bound body computes",
                    row.topic
                )
            });
        assert!(
            row.version < current,
            "schemas.lock.json holds topic {} version {} above the computed version {current}",
            row.topic,
            row.version
        );
        let still_read = inventory.iter().any(|entry| {
            entry.topic == row.topic
                && entry.version == row.version
                && entry
                    .consumers
                    .iter()
                    .any(|c| c.role == qip_events::retirement::ConsumerRole::Decodes && !c.migrated)
        });
        assert!(
            still_read,
            "schemas.lock.json keeps topic {} version {} but consumers.lock.json lists no \
             consumer that decodes it and has not migrated; drop the stale row",
            row.topic, row.version
        );
        retained.push(row.clone());
    }
    retained
}

/// FABRIC-023/024: every bound body's computed [`SchemaId`] must equal its
/// committed row, and a body the lock has no row for at all is named rather
/// than silently treated as compatible.
///
/// Mutation: add a field to `OutcomeRecord` without bumping
/// `event_fabric::bindings::REFLEX_OUTCOME_RECORDED`'s schema version. The
/// computed shape changes, the committed row does not, and the `assert_eq!`
/// below fails naming `qip_contracts::reflex::OutcomeRecord` — CONTRACT-046's
/// "a shape change without a version bump fails CI."
#[test]
fn every_bound_body_has_the_shape_its_lock_row_records() {
    let computed = computed_rows();
    // Premise: there is something to check, so every assertion below is
    // exercised at least once rather than vacuously true over an empty list.
    assert!(
        !computed.is_empty(),
        "no bound body was sampled; the fixture list in this file is empty"
    );

    let committed = committed_rows();
    let retained = retained_rows(&committed, &computed);
    if committed.len() - retained.len() != computed.len() {
        panic!(
            "schemas.lock.json has {} row(s) but {} bound bodies are computed today; \
             regenerate it with exactly this content:\n{}",
            committed.len(),
            computed.len(),
            serde_json::to_string_pretty(&computed).expect("lock rows serialise")
        );
    }

    for row in &computed {
        let locked = committed
            .iter()
            .find(|existing| existing.topic == row.topic && existing.version == row.version)
            .unwrap_or_else(|| {
                panic!(
                    "schemas.lock.json has no row for topic {} version {} ({}); it was never \
                     locked, or the lock has drifted out from under it",
                    row.topic, row.version, row.type_name
                )
            });
        assert_eq!(
            locked.type_name, row.type_name,
            "topic {} is locked against {} but is sampled today from {}; the topic was \
             reassigned to a different Rust type",
            row.topic, locked.type_name, row.type_name
        );
        assert_eq!(
            locked.schema_id, row.schema_id,
            "{} (topic {}) has changed shape without its schema id in schemas.lock.json moving; \
             bump the schema version if the change is deliberate",
            row.type_name, row.topic
        );
        // The committed shape is what the compatibility gate compares, so it
        // must be the shape the type really has and not merely one that was
        // true when the row was written.
        assert_eq!(
            locked.shape, row.shape,
            "{} (topic {}) is locked with a shape it no longer has",
            row.type_name, row.topic
        );
    }
}

/// CONTRACT-047: the lock names exactly one row per bound body and version —
/// no topic is locked twice under two disagreeing rows, which is a control
/// that silently uses whichever a lookup happens to find first.
///
/// Mutation: duplicate one committed row, changing only its `schema_id`
/// (so the duplicate is not a byte-for-byte copy — "under a different id").
/// The two rows still share one `(topic, version)` key, and the `assert!`
/// below fails on the second `insert`.
#[test]
fn the_lock_has_exactly_one_row_per_bound_body_and_version() {
    // Premise: the binding list this lock is meant to cover is non-empty, or
    // "no duplicate" below would hold vacuously over zero rows.
    assert!(
        !bindings::ALL.is_empty(),
        "premise: there is at least one bound reflex topic to lock"
    );

    let committed = committed_rows();
    let mut seen = BTreeSet::new();
    for row in &committed {
        let key = (row.topic.clone(), row.version);
        assert!(
            seen.insert(key.clone()),
            "schemas.lock.json carries topic {} version {} more than once; whichever row a \
             lookup happens to find first silences the other",
            key.0,
            key.1
        );
    }

    let computed = computed_rows();
    assert_eq!(
        committed.len() - retained_rows(&committed, &computed).len(),
        computed.len(),
        "schemas.lock.json does not have exactly one row per bound body; it has drifted from \
         the topics this build actually binds"
    );
}

// --- the compatibility gate (CICD-070) ---------------------------------------

/// The committed lock, with `change` applied to one row's shape and that
/// row's id recomputed — exactly what regenerating the lock in place after
/// editing the Rust type would commit. Written to a scratch file and
/// returned with the topic that was changed.
fn lock_with_one_row_changed(
    name: &str,
    change: impl Fn(&mut BTreeMap<String, Shape>),
) -> (PathBuf, String) {
    let mut rows = committed_rows();
    let row = rows
        .iter_mut()
        .find(|row| matches!(&row.shape, Shape::Object(fields) if fields.len() > 1))
        .expect("at least one locked body is an object with more than one field");
    let Shape::Object(fields) = &mut row.shape else {
        unreachable!("selected for being an object")
    };
    change(fields);
    row.schema_id = SchemaId::new(&row.topic, row.version, &row.shape)
        .as_str()
        .to_string();
    let topic = row.topic.clone();
    let path = std::env::temp_dir().join(format!(
        "qip-schema-lock-{}-{name}.json",
        std::process::id()
    ));
    std::fs::write(&path, serde_json::to_string_pretty(&rows).unwrap()).unwrap();
    (path, topic)
}

/// `qip event-fabric schema-gate --base <committed lock> --head <head>`,
/// through the family dispatcher the binary routes to.
fn schema_gate(head: &std::path::Path) -> qip_cli::event_fabric::Outcome {
    let arguments: Vec<String> = [
        qip_cli::event_fabric::schema_gate::SUBCOMMAND,
        "--base",
        lock_file_path().to_str().unwrap(),
        "--head",
        head.to_str().unwrap(),
    ]
    .iter()
    .map(|part| part.to_string())
    .collect();
    qip_cli::event_fabric::dispatch(&arguments, &qip_cli::event_fabric::Environment::process())
        .expect("the gate reads both locks")
}

/// CICD-070, on the lock this repository actually commits: a fabric body
/// that loses a field at its current version fails the gate CI runs, and the
/// same body gaining a field passes it.
///
/// The failure this prevents is the one the lock above cannot see. Remove a
/// field from `OutcomeRecord`, run this suite, paste the regenerated row into
/// `schemas.lock.json` as its failure message invites — and every test above
/// is green again, at a version every consumer already trusts.
///
/// Mutation: in `schema_gate::judge`, admit a changed id at the same version
/// without calling `check_compatible`. The removal below then exits 0.
#[test]
fn a_bound_body_that_loses_a_field_fails_the_compatibility_gate_and_one_that_gains_a_field_passes()
{
    use qip_cli::event_fabric::schema_gate::{COMPATIBLE, INCOMPATIBLE};

    // Premise: the committed lock against itself is compatible and every
    // bound body was compared, so the gate is reading the real file and the
    // verdicts below come from the seeded change alone.
    let unchanged = schema_gate(&lock_file_path());
    assert_eq!(unchanged.code, COMPATIBLE, "{:?}", unchanged.lines);
    assert_eq!(
        unchanged.lines,
        vec![format!(
            "schema gate: COMPATIBLE — {} base topic(s) compared, 0 changed and still readable",
            computed_rows().len()
        )]
    );

    let (head, topic) = lock_with_one_row_changed("gained", |fields| {
        fields.insert("added_by_the_gate_test".to_string(), Shape::String);
    });
    let gained = schema_gate(&head);
    let _ = std::fs::remove_file(&head);
    assert_eq!(gained.code, COMPATIBLE, "{:?}", gained.lines);
    assert!(
        gained.lines[0].starts_with(&format!("{topic}: version")),
        "the additive change was not reported against {topic}: {:?}",
        gained.lines
    );

    let removed_field = std::cell::RefCell::new(String::new());
    let (head, topic) = lock_with_one_row_changed("lost", |fields| {
        let (name, _) = fields.pop_first().expect("the row has a field to lose");
        *removed_field.borrow_mut() = name;
    });
    let lost = schema_gate(&head);
    let _ = std::fs::remove_file(&head);
    assert_eq!(
        lost.code, INCOMPATIBLE,
        "{topic} lost a field at its current version and the gate passed it: {:?}",
        lost.lines
    );
    assert!(
        lost.lines[0].starts_with(&format!("{topic} ("))
            && lost.lines[0].contains(&format!(
                "field '{}' is absent from the new shape",
                removed_field.borrow()
            )),
        "the finding does not name the topic and the field that went: {:?}",
        lost.lines
    );
}

/// CICD-070's other half: the gate is something the pipeline runs, against
/// the lock this suite reads, with the base taken from the commit the pull
/// request would merge into.
///
/// Mutation: delete the "schema compatibility against the base" step from
/// ci.yml. The premise assertion below fails naming it.
#[test]
fn the_pipeline_runs_the_compatibility_gate_against_the_pull_requests_base_lock() {
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(4)
        .expect("qip-acceptance sits four levels below the repository root");
    let workflow = std::fs::read_to_string(repo.join(".github/workflows/ci.yml")).unwrap();

    // The one step, from its name to the next step at the same indent.
    let step: Vec<&str> = workflow
        .lines()
        .skip_while(|line| line.trim() != "- name: schema compatibility against the base")
        .skip(1)
        .take_while(|line| !line.starts_with("      - ") && !line.starts_with("  #"))
        .map(str::trim)
        .collect();
    assert!(
        !step.is_empty(),
        "ci.yml has no step named 'schema compatibility against the base'"
    );

    // Whole lines throughout. The lock's path is checked against the file
    // this suite reads, so the step cannot be gating some other file while
    // the suite locks this one.
    let lock = "backend/crates/libs/qip-events/schemas.lock.json";
    assert!(
        lock_file_path().ends_with("crates/libs/qip-events/schemas.lock.json"),
        "premise: the path in the step below is the lock this suite reads"
    );
    for line in [
        // One partition of the matrixed test job, named, because the gate
        // needs qip-cli built and only the runtime partition builds it.
        "if: github.event_name == 'pull_request' && matrix.partition == 'runtime'".to_string(),
        "BASE_SHA: ${{ github.event.pull_request.base.sha }}".to_string(),
        "git fetch --no-tags --depth=1 origin \"$BASE_SHA\"".to_string(),
        format!("git show \"$BASE_SHA:{lock}\" > \"$RUNNER_TEMP/base.lock.json\""),
        "cargo run --quiet -p qip-cli --bin qip -- event-fabric schema-gate \\".to_string(),
        "--base \"$RUNNER_TEMP/base.lock.json\" \\".to_string(),
        "--head crates/libs/qip-events/schemas.lock.json".to_string(),
    ] {
        assert!(
            step.contains(&line.as_str()),
            "the schema compatibility step no longer has the line `{line}`: {step:?}"
        );
    }
    // The step runs in the `test` job, whose working directory is `backend`:
    // the head path above is relative to it.
    assert!(
        workflow.contains(
            "    name: test\n    runs-on: ubuntu-latest\n    defaults:\n      run:\n        \
             working-directory: backend\n"
        ),
        "ci.yml's test job no longer runs in backend/, so the step's --head path points nowhere"
    );
}

// --- the consumer inventory (CONTRACT-9121) ----------------------------------

fn consumers_file_path() -> PathBuf {
    lock_file_path().with_file_name("consumers.lock.json")
}

fn scratch(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("qip-consumers-{}-{name}.json", std::process::id()))
}

/// `schema-gate --base <committed lock> --head <head> --consumers <inventory>`.
fn schema_gate_with(
    head: &std::path::Path,
    consumers: &std::path::Path,
) -> qip_cli::event_fabric::Outcome {
    let arguments: Vec<String> = [
        qip_cli::event_fabric::schema_gate::SUBCOMMAND,
        "--base",
        lock_file_path().to_str().unwrap(),
        "--head",
        head.to_str().unwrap(),
        "--consumers",
        consumers.to_str().unwrap(),
    ]
    .iter()
    .map(|part| part.to_string())
    .collect();
    qip_cli::event_fabric::dispatch(&arguments, &qip_cli::event_fabric::Environment::process())
        .expect("the gate reads the locks and the inventory")
}

/// The committed lock with `topic` bumped to version 2 (same shape, the id
/// the new version hashes to), and version 1 kept or dropped as asked.
fn lock_with_topic_bumped(topic: &str, keep_old: bool, name: &str) -> PathBuf {
    let mut rows = committed_rows();
    let old = rows
        .iter()
        .find(|row| row.topic == topic)
        .expect("the topic is locked")
        .clone();
    let mut bumped = old.clone();
    bumped.version = 2;
    bumped.schema_id = SchemaId::new(topic, 2, &bumped.shape).as_str().to_string();
    if !keep_old {
        rows.retain(|row| row.topic != topic);
    }
    rows.push(bumped);
    let path = scratch(name);
    std::fs::write(&path, serde_json::to_string_pretty(&rows).unwrap()).unwrap();
    path
}

/// The committed inventory with every consumer of `topic` marked migrated,
/// or the topic's row removed (`None`).
fn inventory_with(topic: &str, migrate: bool, name: &str) -> PathBuf {
    let text = std::fs::read_to_string(consumers_file_path()).unwrap();
    let mut value: serde_json::Value = serde_json::from_str(&text).unwrap();
    let rows = value.as_array_mut().unwrap();
    if migrate {
        for row in rows.iter_mut().filter(|r| r["topic"] == topic) {
            for consumer in row["consumers"].as_array_mut().unwrap() {
                consumer["migrated"] = serde_json::Value::Bool(true);
            }
        }
    } else {
        rows.retain(|r| r["topic"] != topic);
    }
    let path = scratch(name);
    std::fs::write(&path, serde_json::to_string_pretty(&value).unwrap()).unwrap();
    path
}

/// R12-CONTRACT-9121. A version bump that takes the old version out of the
/// lock while an inventoried consumer still decodes it fails the gate; the
/// same change passes once that consumer is marked migrated, and a bump that
/// keeps the old row passes without it. A version nobody surveyed is refused
/// as firmly as one with a listed consumer: no record is not no consumer.
///
/// Before this the gate admitted any bump as "the producer's deliberate
/// break", so a consumer's decoder could be taken away by a version nobody
/// asked it about.
///
/// Mutation: in `schema_gate::run`, hand `judge` an empty inventory
/// (`ConsumerInventory::default()`). The unmigrated case then exits 0 and
/// the first assertion fails.
#[test]
fn a_version_bump_that_drops_the_old_version_while_an_inventoried_consumer_still_reads_it_fails_the_gate()
 {
    use qip_cli::event_fabric::schema_gate::{COMPATIBLE, INCOMPATIBLE};
    let topic = "reflex.pass_marked";

    // Premise: the committed inventory lists a consumer of the topic that has
    // not migrated, or "fails the gate" below would hold for another reason.
    let inventory = inventory_rows();
    let listed = inventory
        .iter()
        .find(|row| row.topic == topic && row.version == 1)
        .expect("premise: the topic's version 1 is surveyed");
    assert!(
        listed
            .consumers
            .iter()
            .any(|c| c.role == qip_events::retirement::ConsumerRole::Decodes && !c.migrated),
        "premise: a consumer still decodes {topic} version 1"
    );

    let dropped = lock_with_topic_bumped(topic, false, "dropped");
    let kept = lock_with_topic_bumped(topic, true, "kept");
    let migrated = inventory_with(topic, true, "migrated");
    let unsurveyed = inventory_with(topic, false, "unsurveyed");

    // The same change passes once the consumer row is migrated (premise for
    // the failure below being the inventory's and not the bump's).
    let passes = schema_gate_with(&dropped, &migrated);
    assert_eq!(passes.code, COMPATIBLE, "{:?}", passes.lines);

    let blocked = schema_gate_with(&dropped, &consumers_file_path());
    assert_eq!(
        blocked.code, INCOMPATIBLE,
        "{topic} version 1 was dropped while qip-edge-node still decodes it and the gate \
         passed it: {:?}",
        blocked.lines
    );
    assert!(
        blocked.lines[0].starts_with(&format!("{topic}: version 1 was dropped"))
            && blocked.lines[0].contains("qip-edge-node"),
        "the finding does not name the topic and the consumer: {:?}",
        blocked.lines
    );

    let silent = schema_gate_with(&dropped, &unsurveyed);
    assert_eq!(silent.code, INCOMPATIBLE, "{:?}", silent.lines);
    assert!(
        silent.lines[0].contains("has no consumer inventory"),
        "{:?}",
        silent.lines
    );

    let keeps = schema_gate_with(&kept, &consumers_file_path());
    assert_eq!(keeps.code, COMPATIBLE, "{:?}", keeps.lines);
    assert!(
        keeps.lines[0].contains("version 1 stays locked"),
        "{:?}",
        keeps.lines
    );

    for path in [dropped, kept, migrated, unsurveyed] {
        let _ = std::fs::remove_file(path);
    }
}

fn crate_sources(root: &std::path::Path, name: &str) -> String {
    fn walk(dir: &std::path::Path, out: &mut String) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        let mut paths: Vec<_> = entries.flatten().map(|e| e.path()).collect();
        paths.sort();
        for path in paths {
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs")
                && let Ok(text) = std::fs::read_to_string(&path)
            {
                out.push_str(&text);
                out.push('\n');
            }
        }
    }
    let mut out = String::new();
    for group in std::fs::read_dir(root).unwrap().flatten() {
        let candidate = group.path().join(name).join("src");
        if candidate.is_dir() {
            walk(&candidate, &mut out);
        }
    }
    out
}

fn names_word(text: &str, word: &str) -> bool {
    text.match_indices(word).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + word.len()..].chars().next();
        let edge = |c: Option<char>| !c.is_some_and(|c| c.is_alphanumeric() || c == '_');
        edge(before) && edge(after)
    })
}

/// Whether `text` names `module::Ty`, directly or inside a `module::{..}`
/// import group.
fn names_qualified(text: &str, module: &str, ty: &str) -> bool {
    if names_word(text, &format!("{module}::{ty}")) {
        return true;
    }
    let opener = format!("{module}::{{");
    text.match_indices(&opener).any(|(at, _)| {
        let rest = &text[at + opener.len()..];
        rest.find('}')
            .is_some_and(|end| names_word(&rest[..end], ty))
    })
}

/// R12-CONTRACT-9121, the lower bound. The inventory is a reviewed file and
/// this check does not compute consumers; it proves two things a stale
/// inventory would break: every inventoried consumer's source names the type
/// it is listed under, and every workspace crate whose source names a bound
/// body (as `module::Type`, or in a `module::{..}` import) other than the
/// crate that defines it is inventoried for that topic. It also holds each
/// lock row to a survey, and each surveyed `(topic, version)` to a lock row
/// unless the survey is the record of a retirement (a later version is
/// locked and nobody still decodes this one), which is what lets
/// `ConsumerInventory::retire` mean something at head.
///
/// A crate that reaches a body by an alias or a re-export is invisible here,
/// which is why this is a floor under the reviewed list and not a
/// replacement for it.
///
/// Mutation: delete `qip-ledgerd`'s `reflex.chain_span` consumer row. The
/// sweep finds ledgerd naming `reflex::ChainSpan` with no row and fails.
#[test]
fn the_consumer_inventory_names_every_crate_that_names_a_bound_body_and_every_row_names_its_type() {
    let crates = lock_file_path()
        .ancestors()
        .nth(3)
        .expect("the lock sits three levels below crates/")
        .to_path_buf();
    let inventory = inventory_rows();
    let lock = committed_rows();
    assert!(
        !inventory.is_empty() && !lock.is_empty(),
        "premise: there is something to cross-check"
    );

    // Survey and lock agree row for row.
    for row in &lock {
        assert!(
            inventory
                .iter()
                .any(|i| i.topic == row.topic && i.version == row.version),
            "schemas.lock.json holds {} version {} with no consumer survey in consumers.lock.json",
            row.topic,
            row.version
        );
    }
    // A survey with no lock row is admitted in exactly one state: the record
    // of a retirement. The lock holds a later version of the topic and no
    // listed consumer still decodes this one. That is the state
    // `schema_gate::judge` demands of the head while the base still locks the
    // old version (`ConsumerInventory::retire`), and the gate test above
    // builds it on purpose ("passes once the consumer row is migrated").
    // Until 2026-11-13 this loop refused it, so the first version a topic
    // ever left behind (`reflex.feature_digested` v1, ADR 0428) could satisfy
    // the gate or this check and never both: CI's schema gate failed on the
    // merge of ADR 0428 with "v1 has no consumer inventory". Every other
    // survey without a lock row is still refused: one whose topic holds no
    // later version, and one a consumer still decodes.
    for entry in &inventory {
        if lock
            .iter()
            .any(|r| r.topic == entry.topic && r.version == entry.version)
        {
            continue;
        }
        let superseded = lock
            .iter()
            .any(|r| r.topic == entry.topic && r.version > entry.version);
        let still_read: Vec<&str> = entry
            .consumers
            .iter()
            .filter(|c| c.role == qip_events::retirement::ConsumerRole::Decodes && !c.migrated)
            .map(|c| c.name.as_str())
            .collect();
        assert!(
            superseded && still_read.is_empty(),
            "consumers.lock.json surveys {} version {} which the lock does not hold. That is \
             only the record of a retirement: the lock must hold a later version of the topic \
             (it {}) and no consumer may still decode this one (still decoding: {:?})",
            entry.topic,
            entry.version,
            if superseded { "does" } else { "does not" },
            still_read
        );
    }

    // Every listed consumer's source names its type.
    for entry in &inventory {
        for consumer in &entry.consumers {
            let source = crate_sources(&crates, &consumer.name);
            assert!(
                !source.is_empty(),
                "consumers.lock.json lists {} which is not a crate under backend/crates",
                consumer.name
            );
            assert!(
                names_word(&source, &consumer.type_name),
                "consumers.lock.json lists {} as a consumer of {} under type {}, and its \
                 source never names that type",
                consumer.name,
                entry.topic,
                consumer.type_name
            );
        }
    }

    // Every crate naming a bound body is listed for its topic. The type's
    // defining crate is exempt: it names its own body by being it.
    let mut checked = 0usize;
    for row in &lock {
        let innermost = row
            .type_name
            .split(|c: char| !(c.is_alphanumeric() || c == '_' || c == ':'))
            .rfind(|part| !part.is_empty())
            .unwrap();
        let path: Vec<&str> = innermost.split("::").collect();
        let (definer, module, ty) = (
            path[0].replace('_', "-"),
            path[path.len() - 2],
            path[path.len() - 1],
        );
        let listed: BTreeSet<&str> = inventory
            .iter()
            .filter(|e| e.topic == row.topic && e.version == row.version)
            .flat_map(|e| e.consumers.iter().map(|c| c.name.as_str()))
            .collect();
        for group in std::fs::read_dir(&crates).unwrap().flatten() {
            for member in std::fs::read_dir(group.path())
                .into_iter()
                .flatten()
                .flatten()
            {
                let name = member.file_name().to_string_lossy().to_string();
                if name == definer || !member.path().join("src").is_dir() {
                    continue;
                }
                let source = crate_sources(&crates, &name);
                if names_qualified(&source, module, ty) {
                    checked += 1;
                    assert!(
                        listed.contains(name.as_str()),
                        "{name} names {module}::{ty} (topic {}) and consumers.lock.json does not \
                         list it; add its row with the role it plays, or the inventory is a floor \
                         somebody walked through",
                        row.topic
                    );
                }
            }
        }
    }
    assert!(
        checked > 0,
        "premise: the sweep found crates naming bound bodies, or it checked nothing"
    );
}
