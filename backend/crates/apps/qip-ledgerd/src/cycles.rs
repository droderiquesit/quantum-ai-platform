//! A multi-region cycle's legs, grouped and judged from the order register
//! (R12-LEDGER-10114, ADR 0652).
//!
//! The register (ADR 0490) holds one row per order; since ADR 0652 a cycle
//! leg's row names its cycle. This module is the replay that reads those rows
//! and says what became of each cycle, so a cycle that filled one leg and lost
//! the other is a finding instead of two unrelated orders. It reads the
//! register only and moves no balance: a verdict is a report, never a posting.

use crate::store::{OrderRow, OrderState};
use qip_core::Decimal;
use std::collections::BTreeMap;

/// What became of one cycle, judged from its legs' register rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CycleVerdict {
    /// At least one leg is still open: no verdict yet.
    Open,
    /// Every leg filled in full.
    Complete,
    /// Something filled and something did not: the books hold a leg whose
    /// offset never arrived. The finding a replay exists to raise.
    Partial,
    /// Nothing filled and every leg closed: the cycle was lost whole.
    Failed,
    /// The cell admitted the cycle and the chain moved past it with no leg
    /// of it ever sent: a new session began, or the cell abandoned it. A
    /// missed cycle opens no register row, so only the admission record can
    /// show it was ever a cycle (R12-LEDGER-10114).
    Missed,
}

/// One cycle as the ledger saw it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CycleReport {
    pub cell: String,
    pub cycle_id: String,
    /// Order ids of the legs the ledger saw sent, in order-id order.
    pub orders: Vec<String>,
    pub verdict: CycleVerdict,
    /// The orders the cell's `CycleCommitted` named that the register never
    /// saw sent: a leg the cell says went out and the books never opened.
    /// Empty when the commitment is unknown or every leg arrived.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unseen: Vec<String>,
    /// Whether the ledger holds the cell's own record of the cycle — its
    /// admission or its commitment — so the verdict was judged against what
    /// the cell intended and not only against the legs that happened to
    /// arrive. `false` is the sent-legs-only judgement ADR 0652 shipped,
    /// under which a lone filled leg reads `Complete`; a reader must not
    /// take such a `Complete` for a finished cycle.
    pub intended_known: bool,
}

/// The cell's own record of one cycle, kept beside the register
/// (R12-LEDGER-10114): what was admitted, what the cell said it sent, and
/// whether it gave the cycle up. A memo, like the register; it moves no
/// balance.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CycleManifest {
    pub cell: String,
    pub cycle_id: String,
    /// The session of the `CyclePathAssigned` that admitted the cycle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub admitted_session: Option<u64>,
    /// The order ids `CycleCommitted` named: every leg the cell sent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub committed: Option<Vec<String>>,
    /// Why the cell abandoned the cycle, from `CycleAbandoned`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub abandoned: Option<String>,
}

use serde::{Deserialize, Serialize};

/// One cycle's register rows and its manifest, while they are grouped.
type CycleGroup<'a> = (Vec<&'a OrderRow>, Option<&'a CycleManifest>);

/// Group `rows` by `(cell, cycle_id)` and judge each group against the
/// cell's own record of the cycle in `manifests`, and against `sessions`,
/// the latest session the ledger has seen from each cell. Rows naming no
/// cycle are not a cycle's and are left out.
///
/// With a manifest, the cycle is judged against what the cell intended:
/// a leg its `CycleCommitted` named that the register never saw is a leg
/// lost, so the cycle cannot be `Complete`; an admitted cycle that was
/// never committed is not finished while it could still be, and is
/// `Missed` once nothing of it was sent and the chain moved past it — a new
/// session, or the cell's own `CycleAbandoned`. Without one, the
/// sent-legs-only judgement of ADR 0652 stands and the report says so in
/// `intended_known`.
pub fn evaluate(
    rows: &[OrderRow],
    manifests: &[CycleManifest],
    sessions: &BTreeMap<String, u64>,
) -> Vec<CycleReport> {
    let mut groups: BTreeMap<(String, String), CycleGroup<'_>> = BTreeMap::new();
    for row in rows {
        if let Some(cycle) = &row.cycle_id {
            groups
                .entry((row.cell.clone(), cycle.clone()))
                .or_default()
                .0
                .push(row);
        }
    }
    for manifest in manifests {
        groups
            .entry((manifest.cell.clone(), manifest.cycle_id.clone()))
            .or_default()
            .1 = Some(manifest);
    }
    groups
        .into_iter()
        .map(|((cell, cycle_id), (mut legs, manifest))| {
            legs.sort_by(|a, b| a.order_id.cmp(&b.order_id));
            let unseen: Vec<String> = manifest
                .and_then(|m| m.committed.as_ref())
                .map(|committed| {
                    committed
                        .iter()
                        .filter(|order| !legs.iter().any(|l| &l.order_id == *order))
                        .cloned()
                        .collect()
                })
                .unwrap_or_default();
            let any_open = legs.iter().any(|l| l.state == OrderState::Open);
            let any_filled = legs.iter().any(|l| l.filled > Decimal::ZERO);
            let all_filled = !legs.is_empty() && legs.iter().all(|l| l.state == OrderState::Filled);
            let verdict = match manifest {
                // The sent-legs-only judgement (ADR 0652): nothing the cell
                // intended reached the ledger.
                None => {
                    if any_open {
                        CycleVerdict::Open
                    } else if all_filled {
                        CycleVerdict::Complete
                    } else if any_filled {
                        CycleVerdict::Partial
                    } else {
                        CycleVerdict::Failed
                    }
                }
                Some(m) => {
                    let moved_past = m.abandoned.is_some()
                        || m.admitted_session
                            .zip(sessions.get(&cell))
                            .is_some_and(|(admitted, latest)| *latest > admitted);
                    if any_open {
                        CycleVerdict::Open
                    } else if legs.is_empty() && m.committed.is_none() {
                        if moved_past {
                            CycleVerdict::Missed
                        } else {
                            CycleVerdict::Open
                        }
                    } else if m.committed.is_none() && !moved_past {
                        // Admitted, some legs sent and closed, the rest not
                        // yet: the cycle can still send them.
                        CycleVerdict::Open
                    } else if all_filled && unseen.is_empty() && m.committed.is_some() {
                        CycleVerdict::Complete
                    } else if any_filled {
                        CycleVerdict::Partial
                    } else {
                        CycleVerdict::Failed
                    }
                }
            };
            CycleReport {
                cell,
                cycle_id,
                orders: legs.iter().map(|l| l.order_id.clone()).collect(),
                verdict,
                unseen,
                intended_known: manifest.is_some(),
            }
        })
        .collect()
}
