//! Manipulation risk: whether what a source serves can be trusted to be what
//! it says it is (DATA-016).
//!
//! Six of the seven things a candidate is inspected for were already read off
//! the probe — access method, terms, schema, freshness, cost, uniqueness.
//! This is the seventh, and until it existed a source whose records were
//! dated after the instant they were fetched registered like any other: the
//! freshness score *rewards* a payload stamped in the future, because its age
//! clamps to zero. A bitemporal store that admits such a record has a fact
//! "true" before it was knowable, which is point-in-time leakage arriving
//! through the front door.
//!
//! Pure over one probing's evidence. It reads nothing but what the probe
//! observed and decides nothing but whether the source may be registered.

use crate::source::Source;
use qip_core::Duration;

/// How far ahead of the probe's own clock a source's timestamp may sit before
/// it is read as a claim about the future rather than as clock skew.
///
/// Zero, by the ruling on R12-DATA-2019 (owner decisions 2026-10-31): a
/// record dated after the probe by even one second is refused. This was five
/// minutes until 2026-12-04, and a five-minute allowance is five minutes of
/// records the bitemporal store would hold as true before they were knowable.
/// The owner may set a tolerance; nothing here derives one.
pub const CLOCK_SKEW_TOLERANCE: Duration = Duration::ZERO;

/// What one probing shows about whether a source can be manipulated, or is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ManipulationRisk {
    /// Findings that stop registration.
    flagged: Vec<String>,
    /// Findings recorded and scored elsewhere, which do not stop it.
    elevated: Vec<String>,
}

impl ManipulationRisk {
    /// Inspect a probed source on this probing's evidence alone.
    ///
    /// [`Self::inspect_against`] with no earlier evidence: what a candidate
    /// the registry has never held is inspected on.
    pub fn inspect(source: &Source) -> Self {
        Self::inspect_against(source, None)
    }

    /// Inspect a probed source, against the evidence an earlier probing of
    /// the same registered source left where there is one.
    ///
    /// Two signals one probing can observe, and one only two can. A source
    /// whose newest record, or whose last-modified time, is now dated
    /// *before* what an earlier probing saw has withdrawn or re-dated records
    /// it had already served: history rewritten between two reads, which no
    /// single read can show and which the freshness score reads as nothing
    /// worse than a slightly older payload. A source that rewrites an extent
    /// after use is still caught later by the reference ledger
    /// (`ledger::LedgerOutcome::Revised`); this is the registration seam's
    /// own check, made before the next extent is collected.
    pub fn inspect_against(source: &Source, earlier: Option<&Source>) -> Self {
        let evidence = source.evidence();
        let observed = evidence.observed_at();
        let horizon = observed.saturating_add(CLOCK_SKEW_TOLERANCE);
        let mut flagged = Vec::new();
        for (what, stamp) in [
            ("its newest record", evidence.sample().payload_at()),
            ("its last-modified time", evidence.head().last_modified),
        ] {
            if let Some(stamp) = stamp
                && stamp > horizon
            {
                flagged.push(format!(
                    "{what} is dated {stamp}, after it was fetched at {observed}; a source \
                     cannot have observed an instant that has not happened"
                ));
            }
        }
        if let Some(earlier) = earlier {
            let before = earlier.evidence();
            let seen = before.observed_at();
            for (what, then, now) in [
                (
                    "its newest record",
                    before.sample().payload_at(),
                    evidence.sample().payload_at(),
                ),
                (
                    "its last-modified time",
                    before.head().last_modified,
                    evidence.head().last_modified,
                ),
            ] {
                // A stamp present before and absent now is not flagged: a
                // missing date is no evidence about the date, and the
                // freshness score already charges a payload that cannot be
                // dated.
                if let (Some(then), Some(now)) = (then, now)
                    && now < then
                {
                    flagged.push(format!(
                        "{what} is dated {now} at the probe of {observed}, before the {then} \
                         the probe of {seen} saw; records it had served were withdrawn or \
                         re-dated between the two"
                    ));
                }
            }
        }
        let mut elevated = Vec::new();
        if !source.endpoint().scheme().is_encrypted() {
            elevated
                .push("served over plaintext, so anything on the path can rewrite it".to_string());
        }
        Self { flagged, elevated }
    }

    /// False when a finding stops registration.
    pub fn permits_registration(&self) -> bool {
        self.flagged.is_empty()
    }

    pub fn flagged(&self) -> &[String] {
        &self.flagged
    }

    pub fn elevated(&self) -> &[String] {
        &self.elevated
    }

    pub fn describe(&self) -> String {
        match (self.flagged.is_empty(), self.elevated.is_empty()) {
            (true, true) => "manipulation risk low: nothing observed".to_string(),
            (true, false) => format!("manipulation risk elevated: {}", self.elevated.join("; ")),
            (false, _) => format!("manipulation risk flagged: {}", self.flagged.join("; ")),
        }
    }
}
