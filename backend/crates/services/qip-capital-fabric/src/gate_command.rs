//! The one gate assessment command, sealed (R12-RISK-1043, decision 26).
//!
//! Money movement is bounded by `TransferGate::assess`, and a transfer reaches
//! it only through a [`GateCommand`]. Until this module existed the type had
//! public fields, so any crate could write `GateCommand { .. }` or
//! `FabricCommand::Gate(..)` and a source scan had to prove nobody did; three
//! independent reads showed such a scan cannot be made airtight (a type alias,
//! a qualified path, `#[cfg(test)]` on a statement all slip past it).
//!
//! The guarantee is now held by the type. Every field is private to this
//! module, there is no constructor, and the only ways a value exists outside
//! it are the ones the fabric means to have:
//!
//! * **Decoding** — an operator's declaration file and the event log's
//!   replay both arrive as serialized records, and `Deserialize` builds the
//!   value from exactly the fields `assess` reads. There is no second shape.
//! * **`raise_ledger_lag`** — the platform's own restriction of an existing
//!   command: it can only raise a clear anomaly flag, never clear one.
//!
//! `FabricCommand::Gate` wraps this type, so its variant is sealed with it.
//! The only consumer is [`GateCommand::assess`], crate-private and called by
//! the journal's `execute_gate`, so a command cannot be assessed against
//! anything but the corridor and registry the journal rebuilt from its log.

use crate::corridor::{Corridor, CorridorId};
use crate::custody::{CustodyPolicy, TransferAuthority};
use crate::destination::DestinationRegistry;
use crate::gate::{
    AnomalyFlag, CorridorFunding, KillSwitchState, SourceBalances, TransferGate, TransferHistory,
    TransferIntent, VelocityState,
};
use crate::journal::GateVerdict;
use qip_core::Timestamp;
use serde::{Deserialize, Serialize};

/// One gate assessment (§37.3), as its inputs. See `journal` for how the
/// record is written and replayed; the field comments there still hold:
/// `authority` and `funding` are carried rather than validated on the way in
/// because the replay re-runs the gate over them, and `funding` is written
/// down rather than looked up so a replay does not re-decide a transfer under
/// a policy that did not exist at the time.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "GateCommandWire")]
pub struct GateCommand {
    intent: TransferIntent,
    corridor: CorridorId,
    custody: CustodyPolicy,
    authority: TransferAuthority,
    funding: CorridorFunding,
    history: TransferHistory,
    balances: SourceBalances,
    velocity: VelocityState,
    kill_switch: KillSwitchState,
    now: Timestamp,
}

/// The fields as they travel. Private, so the only way into a `GateCommand`
/// from serialized form is `TryFrom`, which checks that a decode door is open.
#[derive(Deserialize)]
struct GateCommandWire {
    intent: TransferIntent,
    corridor: CorridorId,
    custody: CustodyPolicy,
    authority: TransferAuthority,
    funding: CorridorFunding,
    history: TransferHistory,
    balances: SourceBalances,
    velocity: VelocityState,
    kill_switch: KillSwitchState,
    now: Timestamp,
}

impl TryFrom<GateCommandWire> for GateCommand {
    type Error = String;

    fn try_from(wire: GateCommandWire) -> std::result::Result<Self, String> {
        if !crate::decode_door::is_open() {
            return Err(crate::decode_door::refusal("a gate command"));
        }
        Ok(Self {
            intent: wire.intent,
            corridor: wire.corridor,
            custody: wire.custody,
            authority: wire.authority,
            funding: wire.funding,
            history: wire.history,
            balances: wire.balances,
            velocity: wire.velocity,
            kill_switch: wire.kill_switch,
            now: wire.now,
        })
    }
}

impl GateCommand {
    /// The transfer being assessed.
    pub fn intent(&self) -> &TransferIntent {
        &self.intent
    }
    /// The corridor the command names.
    pub fn corridor(&self) -> &CorridorId {
        &self.corridor
    }
    /// The custody table the command carries.
    pub fn custody(&self) -> &CustodyPolicy {
        &self.custody
    }
    /// The funding ruling the command states.
    pub fn funding(&self) -> &CorridorFunding {
        &self.funding
    }
    /// The velocity breaker and anomaly flag the command carries.
    pub fn velocity(&self) -> VelocityState {
        self.velocity
    }
    /// The kill switch the command carries.
    pub fn kill_switch(&self) -> KillSwitchState {
        self.kill_switch
    }
    /// The source balances the command carries.
    pub fn balances(&self) -> &SourceBalances {
        &self.balances
    }
    /// The transfer history the command carries.
    pub fn history(&self) -> &TransferHistory {
        &self.history
    }
    /// When the command was issued, on the caller's clock.
    pub fn now(&self) -> Timestamp {
        self.now
    }

    /// Raise a clear anomaly flag to `LedgerLagging`.
    ///
    /// This is the platform's reading of its own ledger and the only edit the
    /// type allows from outside: it can only make the gate stricter. A flag
    /// the caller already raised is left as it was.
    pub fn raise_ledger_lag(&mut self) {
        if self.velocity.anomaly == AnomalyFlag::Clear {
            self.velocity.anomaly = AnomalyFlag::LedgerLagging;
        }
    }

    /// Run the seven checks. Crate-private: the journal is the one caller.
    pub(crate) fn assess(
        &self,
        corridor: &Corridor,
        registry: &DestinationRegistry,
    ) -> GateVerdict {
        match TransferGate::assess(
            &self.intent,
            corridor,
            registry,
            &self.custody,
            &self.authority,
            &self.funding,
            &self.history,
            &self.balances,
            self.velocity,
            self.kill_switch,
            self.now,
        ) {
            Ok(approved) => GateVerdict::Admitted(Box::new(approved)),
            Err(vetoed) => GateVerdict::Vetoed(vetoed),
        }
    }
}
