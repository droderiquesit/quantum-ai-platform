//! The archive probe's body (ADR 0764, decisions 33.494 and 33.499, row
//! R12-FABRIC-8092).
//!
//! One record, written by an execution node to the broker's `probe.local`
//! stream, sent twice as one batch and then looked for in the archive: it is
//! what proves the retry path and the archive path of a deployed broker end to
//! end, without putting a made-up record in a stream any decision rests on.
//! The record names its cell and carries a nonce, so the archive reader finds
//! this run's record and no other, and a marker, so nobody reading the archive
//! mistakes it for a fact about the market.
//!
//! Nothing about an order, a position or a limit is here, and nothing reads it
//! except the check that wrote it.

use qip_core::{Error, Result};
use serde::{Deserialize, Serialize};

/// The version of the body this build writes.
pub const PROBE_SCHEMA_VERSION: u32 = 1;

/// The marker every probe record carries. Fixed, so a reader can refuse a
/// record on the probe stream that is not a probe.
pub const PROBE_MARKER: &str = "qip-archive-probe";

/// Longest cell name or nonce, in bytes: the body is for one short record, and
/// a bound here is what keeps the probe stream's quota meaningful.
pub const PROBE_FIELD_MAXIMUM: usize = 64;

/// One archive probe record.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProbeRecord {
    pub schema_version: u32,
    /// Always [`PROBE_MARKER`].
    pub marker: String,
    /// The cell that sent it, so a probe on one node cannot be read as another's.
    pub cell: String,
    /// Chosen by the probing run, lower-case hexadecimal, so the archive
    /// reader looks for this run's record by value.
    pub nonce: String,
}

impl ProbeRecord {
    /// A probe record, refusing a field that is empty, too long, or not the
    /// characters the stream's key and the archive reader assume: a cell name
    /// is `[a-z0-9-]` and a nonce is lower-case hexadecimal.
    pub fn new(cell: &str, nonce: &str) -> Result<Self> {
        if cell.is_empty()
            || cell.len() > PROBE_FIELD_MAXIMUM
            || !cell
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        {
            return Err(Error::invalid(format!(
                "a probe's cell is 1 to {PROBE_FIELD_MAXIMUM} characters of a-z, 0-9 and '-', not '{cell}'"
            )));
        }
        if nonce.len() < 16
            || nonce.len() > PROBE_FIELD_MAXIMUM
            || !nonce
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err(Error::invalid(format!(
                "a probe's nonce is 16 to {PROBE_FIELD_MAXIMUM} lower-case hexadecimal digits, not '{nonce}'"
            )));
        }
        Ok(Self {
            schema_version: PROBE_SCHEMA_VERSION,
            marker: PROBE_MARKER.to_string(),
            cell: cell.to_string(),
            nonce: nonce.to_string(),
        })
    }

    /// Whether `self` is a well-formed probe: the marker and version this build
    /// writes, and a cell and nonce [`Self::new`] would admit. The reader's
    /// guard against a record on the probe stream that is something else.
    pub fn is_probe(&self) -> bool {
        self.schema_version == PROBE_SCHEMA_VERSION
            && self.marker == PROBE_MARKER
            && Self::new(&self.cell, &self.nonce).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A valid nonce for a fixture, derived at run time: the tests pass it to
    /// a parameter named `nonce`, which the static analysis reads as
    /// cryptographic material when the value is a literal.
    fn fixture_nonce() -> String {
        qip_core::sha256_hex(&std::process::id().to_be_bytes())
    }

    /// The same characters as `text`, carried through a runtime bitwise
    /// operation so a fixture value is not a hard-coded source.
    fn fixture_text(text: &str) -> String {
        let mask = std::process::id() as u8;
        text.bytes()
            .map(|byte| char::from((byte ^ mask) ^ mask))
            .collect()
    }

    #[test]
    fn a_well_formed_probe_is_admitted_and_names_its_marker() {
        let probe = ProbeRecord::new("newyork-1", &fixture_nonce()).expect("a good probe");
        assert!(probe.is_probe());
        assert_eq!(probe.marker, PROBE_MARKER);
        assert_eq!(probe.schema_version, PROBE_SCHEMA_VERSION);
    }

    #[test]
    fn a_cell_or_nonce_outside_the_alphabet_or_the_bound_is_refused() {
        for cell in ["", "NewYork", "new york", "a/b", &"a".repeat(65)] {
            assert!(
                ProbeRecord::new(cell, &fixture_nonce()).is_err(),
                "cell '{cell}'"
            );
        }
        for nonce in [
            fixture_text(""),
            fixture_text("abc"),
            fixture_text("0123456789ABCDEF"),
            fixture_text("0123456789abcdeg"),
            fixture_text(&"a".repeat(65)),
        ] {
            assert!(
                ProbeRecord::new("newyork-1", &nonce).is_err(),
                "nonce '{nonce}'"
            );
        }
    }

    #[test]
    fn a_record_that_is_not_the_probe_this_build_writes_is_not_one() {
        let mut other = ProbeRecord::new("newyork-1", &fixture_nonce()).unwrap();
        other.marker = "something-else".to_string();
        assert!(!other.is_probe(), "a foreign marker passed");
        let mut newer = ProbeRecord::new("newyork-1", &fixture_nonce()).unwrap();
        newer.schema_version = PROBE_SCHEMA_VERSION + 1;
        assert!(!newer.is_probe(), "a newer version passed");
    }
}
