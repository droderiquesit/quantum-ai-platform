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

use qip_contracts::capital::{CapitalGrant, CapitalGrantFields, CollateralClass, GrantMode};
use qip_contracts::ledger::Settlement;
use qip_contracts::ledger_operation::{
    Book, CapitalRecallCause, CommitmentStage, LedgerOperation, LedgerOperationFields,
    OperationKind, Phase,
};
use qip_contracts::signal::StrategyId;
use qip_contracts::validated::Validated;
use qip_contracts::venue::VenueId;
use qip_core::Decimal;
use qip_core::Timestamp;
use qip_data_finder::legal::Legality;
use qip_data_finder::source_alpha::SourceAlpha;
use qip_data_finder::{LifecycleAction, LifecycleTransition, RoutingClass};
use qip_events::EventBody;
use qip_events::event_fabric::schema_id::{SchemaId, Shape};
use qip_kernel::decision_record::DecisionVersions;
use qip_kernel::executable_scope::OpportunityShadowed;
use qip_kernel::fill_bias_installation::FillBiasInstallationRecord;
use qip_kernel::limit_narrowing::{LimitsNarrowed, NarrowedLimit};
use qip_kernel::platform::{
    CapitalGrantFunded, CapitalGrantRecalled, CommerceInventoryQueued, CorporateActionBooked,
    DeskTreasuryFunded, MandateSubscribed, PrivateCommitmentMade, RepoMatured,
};
use qip_kernel::queue_discipline::{EvidenceStamp, QueueAction, QueueDiscipline};
use qip_kernel::reconciliation_breaks::ReconciliationBreakRecord;
use qip_kernel::saga_outcomes::SagaOutcomeRecord;
use qip_kernel::scout_record::{AccessRights, ScoutVerdict, SourceScouted};
use qip_kernel::source_alpha_record::{ScoredSource, SourceAlphaScored};
use qip_kernel::source_decision_attribution::DecisionContribution;
use qip_kernel::source_lifecycle::SourceLifecycleChanged;
use qip_kernel::world_snapshot::WorldModelSnapshot;
use std::collections::BTreeMap;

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
    (
        "CapitalGrantFunded",
        1,
        "df0a3e561aefe3f58b7c512d6d15042db9c4a572149c3c0178c29d0382eb126a",
    ),
    (
        "CapitalGrantRecalled",
        1,
        "2b9d1d9906e8c1377c0475d5618ba9d8ab61d0d549a7ae599444571811665ecf",
    ),
    (
        "PrivateCommitmentMade",
        1,
        "0cdf3f033bba9eecf7b663bc8604347007799010ee5c0e825693d6b07190f80a",
    ),
    (
        "MandateSubscribed",
        1,
        "80a679c2b52c1eb7a206e83e4d6d660887489bc6caea4ea19dc8428eff34acca",
    ),
    (
        "CommerceInventoryQueued",
        1,
        "cdd0baf5e97326ac9c5b0f0cfd1460574124b22ef4b276f08690516d95c36b66",
    ),
    (
        "CorporateActionBooked",
        1,
        "2af849c7cb7da228dae169a25b09bc86c59e1535d04653c6df4261bbadc81711",
    ),
    (
        "RepoMatured",
        1,
        "8ad501aec651e3dae0c48e8f187cf04622215cece3be1ce9dd83bacc27beb721",
    ),
    (
        "DeskTreasuryFunded",
        1,
        "9dc7c741339c9c2ce800d0bb724c89556e751684e3d1b236d77215a207c3ca72",
    ),
    (
        "FillBiasInstallationRecord",
        1,
        "4a75861b571d330ffec42790aa1c5bdad1e5900d1f92f5547c764cb65d45f410",
    ),
    (
        "WorldModelSnapshot",
        1,
        "460b005f928c72cc83a2486326f3bff3d6846d2375057a9a69ad1146a3cf6315",
    ),
    (
        "LimitsNarrowed",
        1,
        "c5f12d52818a535389d98807e0afabd815f49ba984215d1dc30770bbbe750d4d",
    ),
    (
        "SourceAlphaScored/Ok",
        1,
        "60d9cf68b2c675b8cdc541da5fcdd019a6d3f2383f2c8ccb49058b89d07acc29",
    ),
    (
        "SourceAlphaScored/Err",
        1,
        "f79c60b5be50536bc07f93e57c50939f383865b36a0104ff92e3ac34be8aca8e",
    ),
    (
        "SourceScouted",
        1,
        "7df97d57a7faa21e5b8c1fd95e097156f9938cbccf414872ce239552d2c8d538",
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

/// A ledger operation of the kind a body carries, valid by construction:
/// every body below wraps one, and its shape is that of the kind the kernel
/// writes into it.
fn operation(kind: OperationKind) -> LedgerOperation {
    Validated::new(LedgerOperationFields {
        schema_version: 1,
        operation_id: "op-1".to_string(),
        origin: "kernel/lock".to_string(),
        sequence: 1,
        recorded_at: at(),
        settlement: Settlement::Simulated,
        kind,
    })
    .expect("a valid operation")
}

fn book() -> Book {
    Book {
        cell: "newyork-1".to_string(),
        strategy: "alpha".to_string(),
    }
}

fn grant() -> CapitalGrant {
    Validated::new(CapitalGrantFields {
        schema_version: 1,
        grant_id: "cg-1".to_string(),
        mode: GrantMode::Paper,
        owner: "research-desk".to_string(),
        mandate: "mandate-paper".to_string(),
        strategy: StrategyId::new("alpha"),
        region: "us-east4".to_string(),
        venue: VenueId::new("SIM-XNYS"),
        amount: Decimal::from_int(100_000),
        collateral: CollateralClass::Cash,
        max_leverage: Decimal::from_int(2),
        risk_budget: Decimal::from_int(5_000),
        max_drawdown_bp: 800,
        liquidity_reserve: Decimal::from_int(10_000),
        max_adv_share_bp: 100,
        granted_at: Timestamp::from_secs(1_699_000_000),
        expires_at: Timestamp::from_secs(1_700_086_400),
    })
    .expect("a valid grant")
}

/// The bodies on the fabric's `ledger.operation_recorded` topic, which cross
/// a wire: each wraps the operation of the kind the kernel writes into it.
fn ledger_bodies() -> Vec<(&'static str, u32, String)> {
    let amount = Decimal::from_int(10);
    vec![
        (
            "CapitalGrantFunded",
            CapitalGrantFunded::SCHEMA_VERSION,
            id_of(&CapitalGrantFunded {
                operation: operation(OperationKind::CapitalGrantFunded {
                    treasury: "desk".to_string(),
                    cell: "newyork-1".to_string(),
                    unit: "USD".to_string(),
                    grant: grant(),
                }),
            }),
        ),
        (
            "CapitalGrantRecalled",
            CapitalGrantRecalled::SCHEMA_VERSION,
            id_of(&CapitalGrantRecalled {
                operation: operation(OperationKind::CapitalGrantRecalled {
                    treasury: "desk".to_string(),
                    cell: "newyork-1".to_string(),
                    unit: "USD".to_string(),
                    grant: grant(),
                    cause: CapitalRecallCause::Revoked,
                }),
            }),
        ),
        (
            "PrivateCommitmentMade",
            PrivateCommitmentMade::SCHEMA_VERSION,
            id_of(&PrivateCommitmentMade {
                operation: operation(OperationKind::Commitment {
                    commitment: "fund-1".to_string(),
                    counterparty: "gp-1".to_string(),
                    book: book(),
                    unit: "USD".to_string(),
                    amount,
                    stage: CommitmentStage::Commit,
                }),
            }),
        ),
        (
            "MandateSubscribed",
            MandateSubscribed::SCHEMA_VERSION,
            id_of(&MandateSubscribed {
                operation: operation(OperationKind::MandateSubscription {
                    mandate: "mandate-paper".to_string(),
                    treasury: "desk".to_string(),
                    unit: "USD".to_string(),
                    amount,
                    phase: Phase::Establish,
                }),
            }),
        ),
        (
            "CommerceInventoryQueued",
            CommerceInventoryQueued::SCHEMA_VERSION,
            id_of(&CommerceInventoryQueued {
                operation: operation(OperationKind::InventoryReservation {
                    book: book(),
                    unit: "SKU-1".to_string(),
                    amount,
                    phase: Phase::Establish,
                }),
            }),
        ),
        (
            "CorporateActionBooked",
            CorporateActionBooked::SCHEMA_VERSION,
            id_of(&CorporateActionBooked {
                operation: operation(OperationKind::CorporateAction {
                    book: book(),
                    venue: "XNYS".to_string(),
                    action: "dividend".to_string(),
                    unit: "USD".to_string(),
                    amount,
                    phase: Phase::Establish,
                }),
            }),
        ),
        (
            "RepoMatured",
            RepoMatured::SCHEMA_VERSION,
            id_of(&RepoMatured {
                operation: operation(OperationKind::RepoMaturity {
                    book: book(),
                    venue: "XNYS".to_string(),
                    counterparty: "dealer-1".to_string(),
                    repo: "repo-1".to_string(),
                    units: Decimal::from_int(5),
                    cash_unit: "USD".to_string(),
                    principal: Decimal::from_int(100),
                    interest: Decimal::from_int(1),
                }),
                repurchase_price: Decimal::from_int(101),
                at: at(),
            }),
        ),
        (
            "DeskTreasuryFunded",
            DeskTreasuryFunded::SCHEMA_VERSION,
            id_of(&DeskTreasuryFunded {
                amount,
                unit: "USD".to_string(),
                at: at(),
            }),
        ),
    ]
}

fn computed() -> Vec<(&'static str, u32, String)> {
    batch_a()
        .into_iter()
        .chain(ledger_bodies())
        .chain(batch_c())
        .collect()
}

/// Batch C: records the kernel journals about its inputs and its limits.
fn batch_c() -> Vec<(&'static str, u32, String)> {
    let scored = |outcome| SourceAlphaScored {
        cycle: 3,
        at: at(),
        scores: vec![ScoredSource {
            source: "src-1".to_string(),
            subject: "AAA".to_string(),
            samples: 30,
            outcome,
        }],
        attributed: BTreeMap::from([(
            "src-1".to_string(),
            DecisionContribution {
                pnl: Decimal::from_int(2),
                positions: 3,
            },
        )]),
    };
    let permitted = || Legality::Permitted {
        basis: "licence".to_string(),
    };
    vec![
        (
            "FillBiasInstallationRecord",
            FillBiasInstallationRecord::SCHEMA_VERSION,
            id_of(&FillBiasInstallationRecord {
                venue: "XNYS".to_string(),
                bias_bps: 1.5,
                campaign: "camp-1".to_string(),
                installed: true,
                at: at(),
            }),
        ),
        (
            "WorldModelSnapshot",
            WorldModelSnapshot::SCHEMA_VERSION,
            id_of(&WorldModelSnapshot {
                domain: "causal".to_string(),
                version: 4,
                at: at(),
                counts: BTreeMap::from([("edges".to_string(), 12)]),
                digest: "d".repeat(64),
            }),
        ),
        (
            "LimitsNarrowed",
            LimitsNarrowed::SCHEMA_VERSION,
            id_of(&LimitsNarrowed {
                ceiling_set: "ceilings-1".to_string(),
                tolerance: Decimal::from_int(1),
                limits: vec![NarrowedLimit {
                    name: "max-position".to_string(),
                    kind: "notional".to_string(),
                    is_minimum: false,
                    ceiling: 10.0,
                    in_force: 8.0,
                }],
                at: at(),
            }),
        ),
        (
            "SourceAlphaScored/Ok",
            SourceAlphaScored::SCHEMA_VERSION,
            id_of(&scored(Ok(SourceAlpha {
                at: at(),
                incremental_gain: 0.1,
                realised_contribution: 0.2,
            }))),
        ),
        (
            "SourceAlphaScored/Err",
            SourceAlphaScored::SCHEMA_VERSION,
            id_of(&scored(Err("too few samples".to_string()))),
        ),
        (
            "SourceScouted",
            SourceScouted::SCHEMA_VERSION,
            id_of(&SourceScouted {
                at: at(),
                checks_access_rights: true,
                checks_novelty: true,
                verdicts: vec![ScoutVerdict {
                    source_id: "src-1".to_string(),
                    first_pass: true,
                    access: Some(AccessRights {
                        host: permitted(),
                        robots: permitted(),
                        licensing: permitted(),
                        overall: permitted(),
                        permitted: true,
                    }),
                    novelty: Some(0.4),
                }],
            }),
        ),
    ]
}

fn batch_a() -> Vec<(&'static str, u32, String)> {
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
