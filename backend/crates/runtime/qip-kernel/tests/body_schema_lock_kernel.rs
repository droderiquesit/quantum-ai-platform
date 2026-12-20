//! The kernel's other hash-chained bodies keep the shape their version says
//! (R12-CICD-10203: "schemas versioned and locked"), in batches.
//!
//! `body_schema_lock.rs` locks the records the kernel seals from `platform.rs`,
//! the cycle journal and `central/`. This file holds the rest, one module of
//! `src/` at a time, each body by the full recursive shape of a sample that
//! fills every collection and every optional field, and its version: changing
//! the shape without bumping the version fails, naming the new id to commit.
//! A body not listed here is not locked, and this list is the record of which.
#![allow(clippy::unwrap_used, clippy::expect_used)] // a panic is the failure report

use qip_core::Decimal;
use qip_core::Timestamp;
use qip_data_finder::{LifecycleAction, LifecycleTransition, RoutingClass};
use qip_events::EventBody;
use qip_events::event_fabric::schema_id::{SchemaId, Shape};
use qip_kernel::decision_record::DecisionVersions;
use qip_kernel::executable_scope::OpportunityShadowed;
use qip_kernel::queue_discipline::{EvidenceStamp, QueueAction, QueueDiscipline};
use qip_kernel::reconciliation_breaks::ReconciliationBreakRecord;
use qip_kernel::saga_outcomes::SagaOutcomeRecord;
use qip_kernel::source_lifecycle::SourceLifecycleChanged;

/// (type, version, schema id) as committed. Bump the version with the id.
const LOCKED: &[(&str, u32, &str)] = &[
    (
        "OpportunityShadowed",
        1,
        "fa235740ec29812ceb19cc793d086350244c394d8902021b94cc594d982e84a8",
    ),
    (
        "ReconciliationBreakRecord",
        1,
        "e4b0a0c4b5521f22095cde5fde878ba8d14e8cdc6150eb871bc19633b35485bb",
    ),
    (
        "SagaOutcomeRecord",
        1,
        "5d70ee49a25b81abf8436add20e4e3c166f7f73b98f5f1b259bb9cfe49efd1d7",
    ),
    (
        "DecisionVersions",
        1,
        "d946ee10f2146fc17cbea6794291d411611e0ce7fead98e452e6d38e7046ef79",
    ),
    (
        "SourceLifecycleChanged",
        1,
        "81869df0ef7230641e1d47428f6ef38bc0d55a24a375090a622964d3dd6ddb6f",
    ),
    (
        "QueueDiscipline",
        1,
        "01b65d167ef7cefeb7865090363b2404063b9bc95dd3afcc331c928f6806afcb",
    ),
];

fn id_of<T: EventBody>(sample: &T) -> String {
    let shape = Shape::of(sample).expect("a sample serialises to a shape");
    SchemaId::new(T::TOPIC.name(), T::SCHEMA_VERSION, &shape)
        .as_str()
        .to_string()
}

fn at() -> Timestamp {
    Timestamp::from_secs(1_700_000_000)
}

fn computed() -> Vec<(&'static str, u32, String)> {
    vec![
        (
            "OpportunityShadowed",
            OpportunityShadowed::SCHEMA_VERSION,
            id_of(&OpportunityShadowed {
                opportunity_id: "opp-1".to_string(),
                instrument: "AAA".to_string(),
                headline: "a headline".to_string(),
                detected_at: at(),
                shadowed_at: at(),
            }),
        ),
        (
            "ReconciliationBreakRecord",
            ReconciliationBreakRecord::SCHEMA_VERSION,
            id_of(&ReconciliationBreakRecord {
                record_id: "rec-1".to_string(),
                cell: "london-1".to_string(),
                instrument: "AAA".to_string(),
                direction: "cell_over_venue".to_string(),
                detail: "a detail".to_string(),
                at: at(),
            }),
        ),
        (
            "SagaOutcomeRecord",
            SagaOutcomeRecord::SCHEMA_VERSION,
            id_of(&SagaOutcomeRecord {
                record_id: "saga-1".to_string(),
                venue: "XNYS".to_string(),
                group_id: "grp-1".to_string(),
                legs_placed: 3,
                legs_filled: 2,
                failed_leg: Some("leg-3".to_string()),
                unwind_orders: 1,
                end: "unwound".to_string(),
                reason: "a leg was refused".to_string(),
                residual_quantity: Decimal::from_int(1),
                at: at(),
            }),
        ),
        (
            "DecisionVersions",
            DecisionVersions::SCHEMA_VERSION,
            id_of(&DecisionVersions {
                cycle: 9,
                code_version: "code".to_string(),
                policy_version: "policy".to_string(),
                model_version: "model".to_string(),
                data_version: "data".to_string(),
                control_version: "control".to_string(),
            }),
        ),
        (
            "SourceLifecycleChanged",
            SourceLifecycleChanged::SCHEMA_VERSION,
            id_of(&SourceLifecycleChanged {
                transition: LifecycleTransition {
                    source_id: "src-1".to_string(),
                    action: LifecycleAction::Promoted,
                    from: RoutingClass::Warm,
                    to: RoutingClass::Hot,
                    reason: "a reason".to_string(),
                    at: at(),
                },
            }),
        ),
        (
            "QueueDiscipline",
            QueueDiscipline::SCHEMA_VERSION,
            id_of(&QueueDiscipline {
                cycle: 4,
                opportunity_id: "opp-1".to_string(),
                subject: "AAA".to_string(),
                action: QueueAction::Refreshed,
                evidence: vec![EvidenceStamp {
                    detector: "zscore".to_string(),
                    kind: "spike".to_string(),
                    z_score: 3.5,
                    sample_size: 40,
                }],
                at: at(),
            }),
        ),
    ]
}

#[test]
fn each_listed_kernel_body_has_the_shape_its_version_locks() {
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
