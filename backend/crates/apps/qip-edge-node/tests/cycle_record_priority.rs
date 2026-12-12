//! A multi-region cycle's own record rides P1 (R12-LEDGER-10114).
//!
//! The ledger's cycle replay judges each cycle against what the cell said it
//! intended: the path it admitted, the orders it committed, and its
//! abandonment. Shed with P2, a leg the cell sent and the books never opened
//! reads as a finished cycle, and a cycle admitted and never sent leaves no
//! trace on the stream the ledger reads. `qip-acceptance`'s `cycle_ledger`
//! proves the commitment reaches the ledger end to end; this file pins each
//! of the three arms one at a time, and the per-leg diagnostics beside them
//! that stay on P2, so moving any one arm is caught.
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_contracts::reflex::Decision;
use qip_edge_node::event_fabric::writer::is_outcome;

/// Mutations: put `CycleAbandoned` back on P2 (the one `cycle_ledger` does
/// not catch) and the abandonment assertion fails; likewise
/// `CyclePathAssigned`; put `CycleDecomposed` on P1 and the last loop fails.
#[test]
fn a_cycles_admission_commitment_and_abandonment_are_outcomes_and_its_leg_diagnostics_are_not() {
    let admitted = Decision::CyclePathAssigned {
        cycle_id: "cycle-1".to_string(),
        path: 2,
        path_name: "peer".to_string(),
        eligible: vec!["newyork-1".to_string(), "chicago-1".to_string()],
        rationale: "two regions".to_string(),
    };
    let committed = Decision::CycleCommitted {
        cycle_id: "cycle-1".to_string(),
        orders: vec!["order-1".to_string(), "order-2".to_string()],
        net: "1.5".to_string(),
        token: None,
    };
    let abandoned = Decision::CycleAbandoned {
        cycle_id: "cycle-1".to_string(),
        leg: 1,
        venue: "simulated-1".to_string(),
        reason: "the second leg's venue refused".to_string(),
    };
    for (what, decision) in [
        ("admission", &admitted),
        ("commitment", &committed),
        ("abandonment", &abandoned),
    ] {
        assert!(
            is_outcome(decision),
            "a cycle's {what} is not on P1; the ledger's cycle replay never sees it"
        );
    }

    let decomposed = Decision::CycleDecomposed {
        cycle_id: "cycle-1".to_string(),
        leg: 1,
        planned: "10".to_string(),
        size: "7.5".to_string(),
        fraction: "0.75".to_string(),
    };
    let rested = Decision::CycleRested {
        cycle_id: "cycle-1".to_string(),
        leg: 1,
        venue: "simulated-1".to_string(),
        order_id: "order-2".to_string(),
        median_millis: 40,
    };
    let extension = Decision::PathExtensionChecked {
        cycle_id: "cycle-1".to_string(),
        path: 2,
        has_row: true,
        rationale: "row present".to_string(),
    };
    for (what, decision) in [
        ("decomposition", &decomposed),
        ("rest", &rested),
        ("path extension check", &extension),
    ] {
        assert!(
            !is_outcome(decision),
            "a cycle's {what} is a diagnostic and was put on P1"
        );
    }
}
