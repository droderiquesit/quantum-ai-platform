//! Custody halts, pulled from `qip-ledgerd` and carried to the one cell each
//! names (R12-LEDGER-10185, decision 33.341).
//!
//! `qip-ledgerd`'s custody reconciliation journals a break and keeps an
//! unsigned [`HaltCommand`] for the cell in its outbox. Signing and sending
//! are the centre's (ADR 0110). Until this path existed nothing carried the
//! halt, so a venue whose stated cash disagreed with the cell's books was
//! journaled as a break and halted nothing.
//!
//! The direction is a pull, not a push. `qip-api` runs on Cloud Run, whose
//! front end terminates TLS and exposes one port, so the ledger cannot reach
//! a mutual-TLS listener in this process. Instead, before every cycle,
//! `qip-api` reads the ledger's outbox over the link decision 33.339 already
//! authenticates (this process's CA Service certificate, the ledger's
//! listener admitting this process's name alone). It signs each halt here
//! with [`MeshBackbone::halt_cell`], and acknowledges it only once the mesh
//! answered carried. The acknowledgement is the one write `qip-api` makes to
//! the ledger. The ledger appends it beside the halt and deletes nothing;
//! every halt not acknowledged keeps being offered.
//!
//! What is carried is narrow on purpose. [`accept`] admits only the ledger's
//! command as `custody::halt_for` builds it: unsigned, naming a cell, with
//! the custody reason. A halt can only stop trading, so a wrong one fails
//! closed. But a path that halts any cell for any reason is a stop button,
//! and this one is scoped to the one fact the ledger is the authority for.
//! A halt [`accept`] refuses is reported every cycle and never acknowledged,
//! so the ledger's age gauge keeps growing on it.

use crate::ledger_obligations::{LedgerObligationsReader, PendingHalt};
use crate::mesh::MeshBackbone;
use qip_contracts::policy::HaltCommand;
use qip_core::Timestamp;

/// The reason every custody halt carries, as `custody::halt_for` writes it.
pub const CUSTODY_REASON_PREFIX: &str = "custody reconciliation break at ";
/// The longest reason admitted. `halt_for` writes a venue, a session, a
/// sequence and a one-line detail; anything near this is not one.
pub const MAX_REASON_BYTES: usize = 2048;

/// Why a halt the ledger offered is not carried.
#[derive(Debug, PartialEq, Eq)]
pub struct Refusal(pub String);

/// Decide whether `command` is a custody halt this path carries.
pub fn accept(command: &HaltCommand) -> std::result::Result<(), Refusal> {
    if !command.signature.is_empty() {
        return Err(Refusal(
            "the halt arrived signed; the centre signs halts, and a signature from the ledger \
             is one nobody here made"
                .to_string(),
        ));
    }
    if command.cell.trim().is_empty() || command.cell.trim() != command.cell {
        return Err(Refusal(format!(
            "the halt names no cell, or one with surrounding whitespace: {:?}",
            command.cell
        )));
    }
    if !command.reason.starts_with(CUSTODY_REASON_PREFIX) {
        return Err(Refusal(format!(
            "the reason does not start {CUSTODY_REASON_PREFIX:?}; this path carries custody \
             reconciliation halts and nothing else"
        )));
    }
    if command.reason.len() > MAX_REASON_BYTES {
        return Err(Refusal(format!(
            "the reason is {} bytes, over the {MAX_REASON_BYTES} a custody halt can need",
            command.reason.len()
        )));
    }
    Ok(())
}

/// What one pull did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CarrySummary {
    /// Halts the ledger offered.
    pub offered: usize,
    /// Halts the mesh carried and the ledger acknowledged.
    pub acknowledged: usize,
    /// Everything that did not go to plan, one line each, for the cycle's
    /// problems: an outbox that could not be read, a halt refused, a halt
    /// the mesh did not carry, an acknowledgement the ledger did not take.
    pub problems: Vec<String>,
}

/// Pull the ledger's unacknowledged custody halts, send each to its cell,
/// and acknowledge each one the mesh carried.
///
/// Nothing is acknowledged when the outbox could not be read. A halt is
/// acknowledged only when [`MeshBackbone::halt_cell`] answered `sent == 1`.
pub fn carry(
    reader: &LedgerObligationsReader,
    mesh: &mut MeshBackbone,
    now: Timestamp,
) -> CarrySummary {
    let mut summary = CarrySummary::default();
    let halts: Vec<PendingHalt> = match reader.pending_custody_halts() {
        Ok(None) => return summary,
        Ok(Some(halts)) => halts,
        Err(problem) => {
            summary.problems.push(problem);
            return summary;
        }
    };
    summary.offered = halts.len();
    for PendingHalt { key, halt } in halts {
        if let Err(Refusal(reason)) = accept(&halt) {
            summary.problems.push(format!(
                "custody halt {key} refused and not acknowledged: {reason}"
            ));
            continue;
        }
        let sent = mesh.halt_cell(&halt, now);
        if sent.sent != 1 {
            summary.problems.push(format!(
                "custody halt {key} for {} not sent; it stays in the ledger's outbox: {}",
                halt.cell,
                serde_json::to_string(&sent).unwrap_or_else(|_| "null".to_string())
            ));
            continue;
        }
        match reader.acknowledge_custody_halt(&key, halt.issued_at) {
            Ok(()) => summary.acknowledged += 1,
            Err(problem) => summary.problems.push(format!(
                "custody halt {key} was sent and not acknowledged, so the ledger will offer it \
                 again: {problem}"
            )),
        }
    }
    summary
}

#[cfg(test)]
mod tests {
    use super::*;

    fn halt(reason: &str) -> HaltCommand {
        HaltCommand::new(
            "cell-local".to_string(),
            Timestamp::from_secs(1_760_000_000),
            reason,
        )
    }

    fn custody() -> HaltCommand {
        halt(
            "custody reconciliation break at XSIM for session s-1 sequence 7: cash:USD venue over \
             cell",
        )
    }

    /// The admitting half: the ledger's own command is accepted.
    #[test]
    fn the_ledgers_custody_halt_is_accepted() {
        assert_eq!(accept(&custody()), Ok(()));
    }

    /// Mutations: drop the signature check (a pre-signed halt is accepted);
    /// drop the reason-prefix check (an arbitrary halt is accepted); drop
    /// the cell check (a halt naming no cell is accepted).
    #[test]
    fn a_signed_halt_one_naming_no_cell_or_one_that_is_not_a_custody_break_is_refused() {
        let mut signed = custody();
        signed.signature = "00".repeat(32);
        assert!(matches!(
            accept(&signed),
            Err(Refusal(reason)) if reason.contains("arrived signed")
        ));
        let other = halt("operator drill");
        assert!(matches!(
            accept(&other),
            Err(Refusal(reason)) if reason.contains(CUSTODY_REASON_PREFIX)
        ));
        let mut nameless = custody();
        nameless.cell = " ".to_string();
        assert!(matches!(
            accept(&nameless),
            Err(Refusal(reason)) if reason.contains("names no cell")
        ));
    }
}
