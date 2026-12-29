//! The centre's producer of the venue-credential expiry schedule (R12-RISK-4101,
//! ADR 0155 section 15, decision 33.445).
//!
//! The policy slot `venue_credentials` carries a [`CredentialSchedule`]: how
//! many seconds before a venue's credential expires a cell stops taking new
//! exposure there (`lead_secs`), and each venue's expiry instant
//! (`not_after`). ADR 0155 section 15 leaves credential expiry unreachable on
//! paper — no credential is minted to measure it, because a real venue
//! credential is a live surface ADR 0003 refuses — and decision 33.445 accepts
//! the slot and names the centre's producer of the schedule as qip-kernel
//! work.
//!
//! The operator's own record is a declared JSON file:
//!
//! ```json
//! { "lead_secs": 3600, "not_after": { "XNYS": 1767225600 } }
//! ```
//!
//! Unset, the slot ships unproduced and changes nothing at a cell, the state
//! every paper deployment is in. Named but unreadable, undecodable, empty of
//! venues, or carrying a zero lead or a negative or blank value, it stops the
//! centre: a schedule silently dropped would leave a venue trading past the
//! expiry the operator believes is guarded.

use qip_contracts::policy::{CredentialSchedule, Slot};
use qip_core::Timestamp;
use qip_core::error::{Error, Result};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DeclaredSchedule {
    lead_secs: u64,
    not_after: BTreeMap<String, i64>,
}

/// Parse the JSON text of a declared credential-schedule file.
///
/// The map holds one or more venues, each a whole unix-second expiry (zero or
/// more; a negative instant is refused). `lead_secs` must be positive and is
/// checked by [`CredentialSchedule::new`], with a blank venue name refused the
/// same way.
pub fn parse(text: &str) -> Result<CredentialSchedule> {
    let declared: DeclaredSchedule = serde_json::from_str(text).map_err(|error| {
        Error::invalid(format!(
            "the declared credential schedule did not decode: {error}; write \
             {{\"lead_secs\": <seconds>, \"not_after\": {{\"<venue>\": <unix seconds>}}"
        ))
    })?;
    if declared.not_after.is_empty() {
        return Err(Error::invalid(
            "the declared credential schedule names no venue; unset the variable to leave \
             venue_credentials unproduced, or state at least one venue's expiry",
        ));
    }
    let mut not_after = BTreeMap::new();
    for (venue, secs) in declared.not_after {
        if secs < 0 {
            return Err(Error::invalid(format!(
                "venue {venue:?} has a credential expiry of {secs} unix seconds; a negative \
                 instant is not a date, state the expiry as whole unix seconds"
            )));
        }
        not_after.insert(venue, Timestamp::from_secs(secs));
    }
    CredentialSchedule::new(declared.lead_secs, not_after)
}

/// Read and parse the declared credential-schedule file at `path`.
pub fn read_file(path: &Path) -> Result<CredentialSchedule> {
    let text = std::fs::read_to_string(path).map_err(|error| {
        Error::invalid(format!(
            "the declared credential schedule at {} cannot be read: {error}; a declared file \
             that is unreadable stops the centre rather than leaving the item unproduced",
            path.display()
        ))
    })?;
    parse(&text).map_err(|error| {
        Error::invalid(format!(
            "the declared credential schedule at {}: {}",
            path.display(),
            error.message()
        ))
    })
}

/// The policy slot the centre ships: produced with the declared schedule at
/// `now`, or unproduced while no file is declared.
pub fn slot(schedule: &CredentialSchedule, now: Timestamp) -> Slot<CredentialSchedule> {
    Slot::produced(schedule.clone(), now)
}

#[cfg(test)]
// The workspace denies `panic_in_result_fn` for production code; in a test an
// assertion is the failure report, and `?` keeps the fixture readable.
#[allow(clippy::panic_in_result_fn)]
mod tests {
    use super::*;

    #[test]
    fn a_declared_schedule_parses_and_its_venues_hold_their_instants() -> Result<()> {
        let text = r#"{"lead_secs": 3600, "not_after": {"XNYS": 1767225600}}"#;
        let schedule = parse(text)?;
        assert_eq!(schedule.lead_secs, 3600);
        assert_eq!(
            schedule.not_after.get("XNYS"),
            Some(&Timestamp::from_secs(1_767_225_600))
        );
        Ok(())
    }

    #[test]
    fn a_zero_lead_a_blank_venue_an_empty_map_or_a_negative_instant_is_refused() {
        for (text, expected) in [
            (
                r#"{"lead_secs": 0, "not_after": {"XNYS": 1767225600}}"#,
                "lead of zero",
            ),
            (
                r#"{"lead_secs": 3600, "not_after": {" ": 1767225600}}"#,
                "names no venue",
            ),
            (r#"{"lead_secs": 3600, "not_after": {}}"#, "names no venue"),
            (
                r#"{"lead_secs": 3600, "not_after": {"XNYS": -1}}"#,
                "negative",
            ),
        ] {
            let error = parse(text).expect_err(text);
            assert!(
                error.message().contains(expected),
                "{text}: {}",
                error.message()
            );
        }
    }

    #[test]
    fn an_unknown_field_or_malformed_json_is_refused() {
        for text in [
            r#"{"lead_secs": 3600, "not_after": {"XNYS": 1767225600}, "extra": 1}"#,
            r#"{"lead_secs": "3600", "not_after": {"XNYS": 1767225600}}"#,
            "not json",
        ] {
            let error = parse(text).expect_err(text);
            assert!(
                error.message().contains("did not decode"),
                "{text}: {}",
                error.message()
            );
        }
    }

    #[test]
    fn an_unreadable_file_is_refused_and_its_path_is_named() {
        // A name inside this crate that nothing creates, so the test reads no
        // process environment to find somewhere to look.
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("qip-credential-schedule-missing");
        let error = read_file(&path).expect_err("a missing file");
        assert!(
            error.message().contains("cannot be read") && error.message().contains("missing"),
            "{}",
            error.message()
        );
    }

    #[test]
    fn a_parsed_schedule_is_produced_into_the_slot_at_the_issues_instant() -> Result<()> {
        let schedule = parse(r#"{"lead_secs": 3600, "not_after": {"XNYS": 1767225600}}"#)?;
        let at = Timestamp::from_secs(1_790_000_000);
        let slot = slot(&schedule, at);
        assert_eq!(slot.value(), Some(&schedule));
        assert_eq!(slot.produced_at(), Some(at));
        Ok(())
    }
}
