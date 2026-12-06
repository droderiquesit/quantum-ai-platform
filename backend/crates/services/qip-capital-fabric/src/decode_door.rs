//! The one way a gate command or an approval is decoded (R12-RISK-1043).
//!
//! `GateCommand` and `Approved` implement `Deserialize`, because the operator's
//! declaration and the event log both carry them as serialized records. A
//! public `Deserialize` is a public constructor: any crate could decode a
//! `GateCommand` from JSON it wrote, or an `Approved` for a transfer nobody
//! assessed. The two types therefore refuse to decode unless a door is open on
//! the decoding thread, and the doors are crate-private functions with a named
//! purpose each:
//!
//! * `FabricCommand::from_declaration` — the operator's declared file;
//! * `replay::decode_record` and the replay itself — the hash-chained log.
//!
//! The permit is a depth count on the thread, closed by a guard's drop, so an
//! early return or a panic cannot leave a door open behind it.

use std::cell::Cell;

thread_local! {
    static OPEN: Cell<u32> = Cell::default();
}

/// A door held open for the life of the value.
pub(crate) struct Door(());

impl Door {
    pub(crate) fn open() -> Self {
        OPEN.with(|depth| depth.set(depth.get().saturating_add(1)));
        Self(())
    }
}

impl Drop for Door {
    fn drop(&mut self) {
        OPEN.with(|depth| depth.set(depth.get().saturating_sub(1)));
    }
}

/// Whether a door is open on this thread.
pub(crate) fn is_open() -> bool {
    OPEN.with(|depth| depth.get() > 0)
}

/// The refusal a decode outside a door gets.
pub(crate) fn refusal(what: &str) -> String {
    format!(
        "{what} can be decoded only through the fabric's own doors \
         (FabricCommand::from_declaration for an operator's file, replay::decode_record for the \
         log); decoding one anywhere else would build a value the control never produced"
    )
}
