//! The deep brain's parse of a scouted fetch (ADR 0144, R12-DATA-8120): the
//! records a scout job decoded, beside the version-2 manifest of the fetch
//! that produced them, become claims in the world fabric, one knowledge
//! delta each, and a node in the in-memory knowledge graph per key.
//!
//! ```text
//! connector -> scout record (manifest + decoded records, never the body)
//!     -> parse (here) -> world fabric -> knowledge delta + graph node
//! ```
//!
//! The scout discards its connector's checked evidence: it holds no fabric
//! and no platform, and its record carries only what was decoded. So the
//! claim is built again here from the decoded record and the manifest, and
//! re-admitted through the world fabric like any connector's claim. What
//! the fetch was is carried by reference: the delta names the scout
//! record's object (`<source>/<sha256>.json`), the body's hash and the
//! cursor the feed stood at, and nothing of the body itself.
//!
//! # What is refused
//!
//! A manifest that is not version 2 (no cursor and no parser lineage can be
//! named), and one whose entitlement is denied: a fetch the platform may not
//! use is not parsed into what it believes. Both refuse the whole fetch,
//! because every record in it rests on the same manifest.

use crate::evidence_intake::{EvidenceIntake, ScoutedFetch};
use crate::platform::Platform;
use qip_contracts::governance::Entitlement;
use qip_core::Timestamp;
use qip_core::error::{Error, Result};
use qip_financial::manifest::SourceManifest;
use qip_market_ingestion::adapter::SensedRecord;
use qip_market_ingestion::connector::evidence::{claimed_at, claimed_value};
use qip_world_model::evidence::{EvidenceRecord, META_ATTRIBUTE, META_SUBJECT, META_VALUE};

/// The prior confidence a scouted claim is admitted with. The scout record
/// carries no quality score, and the fabric weighs a claim by its source's
/// record over time; one half is the fabric's own reading of a source with
/// nothing resolved yet — unknown, not trusted — rather than a number
/// somebody would have to have measured.
pub const SCOUTED_CONFIDENCE: f64 = 0.5;

/// The id a scouted claim is admitted under: the fetch's hash and the
/// record's position in it, so the same fetch read twice is the same claims
/// and the fabric answers a duplicate.
pub fn scouted_claim_id(manifest: &SourceManifest, index: usize) -> String {
    format!("scout:{}:{}:{index}", manifest.source(), manifest.sha256())
}

/// Build the claim each decoded record makes, refusing the fetch when its
/// manifest cannot be named or may not be used.
pub fn parse_scouted(
    manifest: &SourceManifest,
    records: &[SensedRecord],
) -> Result<Vec<EvidenceRecord>> {
    let Some(v2) = manifest.v2() else {
        return Err(Error::invalid(format!(
            "the fetch of {} carries a version-1 manifest; a scouted fetch names its cursor and \
             parser, and one that cannot is not parsed",
            manifest.source()
        )));
    };
    let licence = match v2.entitlement() {
        Entitlement::Granted { dataset, usage, .. } => {
            format!("granted:{dataset}:{}", usage.as_str())
        }
        Entitlement::Denied {
            dataset, reason, ..
        } => {
            return Err(Error::denied(format!(
                "the fetch of {} is not entitled ({dataset}: {reason}); nothing of it is parsed",
                manifest.source()
            )));
        }
    };
    let (parser, version) = v2.parser();
    records
        .iter()
        .enumerate()
        .map(|(index, record)| {
            let subject = record.subject_id().map(str::to_string);
            let value = claimed_value(record);
            let statement = format!(
                "{} reports {:?} for {} at {}",
                manifest.source(),
                record.topic(),
                subject.as_deref().unwrap_or("an unnamed subject"),
                record.occurred_at().to_rfc3339(),
            );
            let mut evidence = EvidenceRecord::new(
                scouted_claim_id(manifest, index),
                manifest.source().to_string(),
                record.occurred_at(),
                manifest.retrieved_at(),
                format!("{parser}@{version}"),
                licence.clone(),
                statement,
                SCOUTED_CONFIDENCE,
            )?
            .with_claimed_at(claimed_at(record));
            if let Some(subject) = subject {
                evidence = evidence.with_metadata(META_SUBJECT.into(), subject);
                if let Some((attribute, value)) = value {
                    evidence = evidence
                        .with_metadata(META_ATTRIBUTE.into(), attribute)
                        .with_metadata(META_VALUE.into(), value);
                }
            }
            Ok(evidence)
        })
        .collect()
}

impl Platform {
    /// Parse a scouted fetch and absorb its claims through the world fabric
    /// (R12-DATA-8120). Each keyed, admissible claim leaves one journalled
    /// knowledge delta naming the scout record, the body's hash and the
    /// cursor, and writes its key's node in the knowledge graph. A refused
    /// manifest absorbs nothing.
    pub fn absorb_scouted(
        &mut self,
        manifest: &SourceManifest,
        records: &[SensedRecord],
        now: Timestamp,
    ) -> Result<EvidenceIntake> {
        let claims = parse_scouted(manifest, records)?;
        let fetch = ScoutedFetch {
            manifest: format!("{}/{}.json", manifest.source(), manifest.sha256()),
            cursor: manifest.v2().and_then(|v2| v2.cursor()).map(str::to_string),
        };
        let hash = manifest.sha256().to_string();
        Ok(self.absorb_claims(
            claims
                .into_iter()
                .map(|claim| (claim, hash.clone()))
                .collect(),
            Some(&fetch),
            now,
        ))
    }
}
