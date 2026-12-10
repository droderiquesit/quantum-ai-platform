//! Admitting the node's venues and products against the eligibility register
//! before a cell is built (ADR 0155 section 23, R12-GOV-6118).
//!
//! `EligibilityRegister::admit_enablement` existed, was tested, and no
//! composition root called it, so a node enabled any venue it was handed:
//! `QIP_VENUES` named a venue nobody had recorded permission for and the cell
//! traded it. The check is here, a function of the register, the venues and
//! the clock, so a test can call it and `main.rs` — a binary no test can call —
//! only reads the environment and passes the answers in.
//!
//! The jurisdiction is [`PAPER_JURISDICTION`] and nothing else. This platform
//! never submits a live order, so a node has no second jurisdiction to be
//! admitted in; making it a parameter would be the first step toward a live
//! one.

use qip_compliance::eligibility::{EligibilityRecord, EligibilityRegister, Subject, SubjectKind};
use qip_contracts::venue::VenueId;
use qip_core::deployment::Deployment;
use qip_core::error::{Error, Result};
use qip_core::time::Timestamp;

/// The file the register is read from.
pub const ELIGIBILITY_VARIABLE: &str = "QIP_ELIGIBILITY_PATH";

/// The products the node is enabled to trade, comma-separated. Optional: unset
/// checks the venues alone, and says so in the announcement.
pub const PRODUCTS_VARIABLE: &str = "QIP_PRODUCTS";

/// The only jurisdiction a node is admitted in.
pub const PAPER_JURISDICTION: &str = "paper";

/// Parse the seed document: a JSON list of records.
///
/// Refuses an empty list. A register with nothing in it would refuse every
/// venue, which is safe but reads as "no venues" to whoever debugs the start;
/// the empty file is the misconfiguration, so it is named as one.
pub fn parse(document: &str) -> Result<EligibilityRegister> {
    let records: Vec<EligibilityRecord> = serde_json::from_str(document).map_err(|error| {
        Error::invalid(format!(
            "the eligibility register is not a list of records: {error}"
        ))
    })?;
    if records.is_empty() {
        return Err(Error::invalid(
            "the eligibility register holds no record; a node with nothing recorded may enable \
             nothing, so supply the committed seed",
        ));
    }
    EligibilityRegister::from_records(records)
}

/// Admit every venue, and every venue under every product, in the paper
/// jurisdiction at `now`. Refuses with every refusal named, so a deployment
/// fixes its register once and not once per restart.
pub fn admit(
    register: &EligibilityRegister,
    venues: &[VenueId],
    products: &[String],
    now: Timestamp,
) -> Result<()> {
    let mut refusals = Vec::new();
    for venue in venues {
        if products.is_empty() {
            let subject = Subject::new(SubjectKind::Venue, venue.as_str());
            for refusal in register.refusals([&subject], PAPER_JURISDICTION, now) {
                refusals.push(refusal.to_string());
            }
        }
        for product in products {
            if let Err(error) =
                register.admit_enablement(venue.as_str(), product, PAPER_JURISDICTION, now)
            {
                refusals.push(error.message().to_string());
            }
        }
    }
    refusals.sort();
    refusals.dedup();
    if refusals.is_empty() {
        return Ok(());
    }
    Err(Error::denied(format!(
        "configuration: the node is not eligible to enable what it was configured with: {}",
        refusals.join(" | ")
    )))
}

/// What the environment said, for [`from_environment`] to act on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// A register document read from the named path.
    Document(String),
    /// Nothing named, and the deployment is `local`: unchecked, announced.
    LocalUnchecked,
}

/// Decide where the register comes from.
///
/// Fail closed: an unset path is accepted only under `local`, where a
/// developer's node runs against no committed seed. On any deployed
/// environment an unset path stops the process, because a node that cannot
/// say what it is permitted to trade must not guess.
pub fn source(deployment: &Deployment, path: Option<&str>) -> Result<Source> {
    match path.map(str::trim).filter(|value| !value.is_empty()) {
        Some(path) => Ok(Source::Document(path.to_string())),
        None if *deployment == Deployment::Local => Ok(Source::LocalUnchecked),
        None => Err(Error::invalid(format!(
            "configuration: {ELIGIBILITY_VARIABLE} must name the eligibility register on a \
             `{}` deployment; only `local` may start without one",
            deployment.as_str()
        ))),
    }
}

/// Split [`PRODUCTS_VARIABLE`]'s value into products, refusing a blank entry
/// rather than dropping it: `equity,,bond` is a typo, and a typo in a
/// permission list is read as the permission it garbles.
pub fn products(raw: Option<&str>) -> Result<Vec<String>> {
    let Some(raw) = raw.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(Vec::new());
    };
    let mut found = Vec::new();
    for entry in raw.split(',') {
        let entry = entry.trim();
        if entry.is_empty() {
            return Err(Error::invalid(format!(
                "configuration: {PRODUCTS_VARIABLE} has a blank entry; name each product or \
                 leave the variable unset"
            )));
        }
        found.push(entry.to_string());
    }
    Ok(found)
}
