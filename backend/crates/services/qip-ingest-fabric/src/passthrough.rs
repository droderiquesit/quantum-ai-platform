//! Raw payload pass-through; manifests, hashes and cursors persist
//! (R13-DATA-11016).
//!
//! Warehousing the world is a legal liability and a storage cost the evidence
//! does not need. Every connector discards the raw external payload after
//! distillation. Durable storage keeps only the source manifest — locator,
//! retrieval time, content hash, licence snapshot, parser lineage and cursor —
//! and the compact knowledge that was deliberately extracted.

use qip_core::{Error, Result, Timestamp, sha256_hex};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The transient raw payload handed to a connector. It is consumed by
/// [`distill`] and never stored.
#[derive(Debug, Clone)]
pub struct RawFetch {
    pub source_id: String,
    pub locator: String,
    pub retrieved_at: Timestamp,
    pub status: u16,
    pub headers: BTreeMap<String, String>,
    pub body: String,
}

/// The licence and terms snapshot in force at retrieval.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LicenceSnapshot {
    pub licence_id: String,
    pub terms_hash: String,
}

/// The parser and version that produced the extraction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParserLineage {
    pub parser: String,
    pub version: String,
}

/// The durable manifest for one retrieval.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DurableManifest {
    pub source_id: String,
    pub locator: String,
    pub retrieved_at_millis: i64,
    pub content_hash: String,
    pub licence: LicenceSnapshot,
    pub parser: ParserLineage,
    pub cursor: String,
}

/// A compact extracted claim; the only knowledge form that persists.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompactClaim {
    pub subject: String,
    pub predicate: String,
    pub object: String,
}

/// A durable record: manifest plus compact knowledge, never the raw payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DurableRecord {
    pub manifest: DurableManifest,
    pub knowledge: Vec<CompactClaim>,
}

/// Distill a raw payload into its durable record. The raw payload is consumed
/// and dropped here; only the manifest and the explicitly extracted claims
/// survive.
pub fn distill(
    raw: RawFetch,
    licence: LicenceSnapshot,
    parser: ParserLineage,
    cursor: &str,
    claims: Vec<CompactClaim>,
) -> Result<DurableRecord> {
    if raw.source_id.trim().is_empty() || raw.locator.trim().is_empty() {
        return Err(Error::invalid(
            "a fetched payload needs a source id and a locator",
        ));
    }
    if !(200..300).contains(&raw.status) {
        return Err(Error::denied(format!(
            "payload from {} returned HTTP {}; nothing durable is recorded from a failed fetch",
            raw.locator, raw.status
        )));
    }
    if licence.licence_id.trim().is_empty() || licence.terms_hash.trim().is_empty() {
        return Err(Error::invalid(
            "a durable manifest needs a licence snapshot",
        ));
    }
    if parser.parser.trim().is_empty() || parser.version.trim().is_empty() {
        return Err(Error::invalid("a durable manifest needs parser lineage"));
    }
    if cursor.trim().is_empty() {
        return Err(Error::invalid("a durable manifest needs a cursor"));
    }
    for claim in &claims {
        if claim.subject.trim().is_empty()
            || claim.predicate.trim().is_empty()
            || claim.object.trim().is_empty()
        {
            return Err(Error::invalid(
                "an extracted claim must have subject, predicate and object",
            ));
        }
    }
    let content_hash = sha256_hex(raw.body.as_bytes());
    let manifest = DurableManifest {
        source_id: raw.source_id,
        locator: raw.locator,
        retrieved_at_millis: raw.retrieved_at.as_millis(),
        content_hash: content_hash.clone(),
        licence,
        parser,
        cursor: cursor.to_string(),
    };
    // `raw` is not referenced again: the raw body and headers are dropped.
    Ok(DurableRecord {
        manifest,
        knowledge: claims,
    })
}

/// The durable store: manifests, hashes, cursors and compact knowledge only.
#[derive(Debug, Clone, Default, Serialize)]
pub struct DurableStore {
    records: BTreeMap<String, DurableRecord>,
}

impl DurableStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Store a distilled record keyed by its manifest content hash.
    pub fn store(&mut self, record: DurableRecord) -> Result<String> {
        let hash = record.manifest.content_hash.clone();
        if hash.trim().is_empty() {
            return Err(Error::invalid("a durable record needs a content hash"));
        }
        self.records.entry(hash.clone()).or_insert(record);
        Ok(hash)
    }

    pub fn get(&self, content_hash: &str) -> Option<&DurableRecord> {
        self.records.get(content_hash)
    }

    pub fn len(&self) -> usize {
        self.records.len()
    }

    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }
}
