//! Incremental recrawl and change detection (R13-DATA-11018).
//!
//! Refetching unchanged pages wastes crawl budget and fills the knowledge
//! graph with duplicates. Watchers keep ETag, Last-Modified, last-seen
//! fingerprints and cursors and emit a knowledge delta only when the source
//! changed; an unchanged refetch creates no duplicate evidence.

use qip_core::{Error, Result, Timestamp, sha256_hex};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A knowledge delta emitted only when content changed. It always carries the
/// manifest hash of the changed representation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnowledgeDelta {
    pub source_id: String,
    pub locator: String,
    pub manifest_hash: String,
    pub emitted_at_millis: i64,
    pub sequence: u64,
}

/// The result of observing a fetched document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecrawlOutcome {
    Initial(KnowledgeDelta),
    Changed(KnowledgeDelta),
    Unchanged,
}

/// A fetched document's change-detection metadata and content.
#[derive(Debug, Clone)]
pub struct FetchedDocument {
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    pub body: String,
}

/// The persisted watcher state: conditional-request metadata, last-seen
/// fingerprint, cursor and the delta/evidence lineage already emitted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatcherState {
    pub source_id: String,
    pub locator: String,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    pub last_fingerprint: Option<String>,
    pub cursor: String,
    pub deltas_emitted: u64,
    pub delta_hashes: Vec<String>,
    pub evidence_hashes: Vec<String>,
}

/// A watcher that emits evidence only on change.
#[derive(Debug, Clone)]
pub struct Watcher {
    state: WatcherState,
}

impl Watcher {
    pub fn new(source_id: &str, locator: &str) -> Result<Self> {
        if source_id.trim().is_empty() || locator.trim().is_empty() {
            return Err(Error::invalid("a watcher needs a source id and locator"));
        }
        Ok(Self {
            state: WatcherState {
                source_id: source_id.to_string(),
                locator: locator.to_string(),
                etag: None,
                last_modified: None,
                last_fingerprint: None,
                cursor: String::new(),
                deltas_emitted: 0,
                delta_hashes: Vec::new(),
                evidence_hashes: Vec::new(),
            },
        })
    }

    /// Conditional-request headers for the next fetch, carrying the stored
    /// validator metadata.
    pub fn conditional_headers(&self) -> BTreeMap<String, String> {
        let mut headers = BTreeMap::new();
        if let Some(etag) = &self.state.etag {
            headers.insert("If-None-Match".to_string(), etag.clone());
        }
        if let Some(last_modified) = &self.state.last_modified {
            headers.insert("If-Modified-Since".to_string(), last_modified.clone());
        }
        headers
    }

    /// Observe one fetch. The first fetch emits the initial delta; an
    /// unchanged refetch returns `Unchanged` and adds no delta or evidence; a
    /// changed document emits exactly one new delta carrying its manifest
    /// hash.
    pub fn observe(&mut self, doc: FetchedDocument, at: Timestamp) -> Result<RecrawlOutcome> {
        let fingerprint = sha256_hex(doc.body.as_bytes());
        let previous = self.state.last_fingerprint.clone();
        if previous.as_deref() == Some(fingerprint.as_str()) {
            // Same content: keep the validator metadata current, emit nothing.
            self.state.etag = doc.etag;
            self.state.last_modified = doc.last_modified;
            return Ok(RecrawlOutcome::Unchanged);
        }
        let initial = previous.is_none();
        self.state.etag = doc.etag;
        self.state.last_modified = doc.last_modified;
        self.state.last_fingerprint = Some(fingerprint.clone());
        self.state.cursor = fingerprint.clone();
        self.state.deltas_emitted = self.state.deltas_emitted.saturating_add(1);
        let sequence = self.state.deltas_emitted;
        self.state.delta_hashes.push(fingerprint.clone());
        if !self.state.evidence_hashes.contains(&fingerprint) {
            self.state.evidence_hashes.push(fingerprint.clone());
        }
        let delta = KnowledgeDelta {
            source_id: self.state.source_id.clone(),
            locator: self.state.locator.clone(),
            manifest_hash: fingerprint,
            emitted_at_millis: at.as_millis(),
            sequence,
        };
        if initial {
            Ok(RecrawlOutcome::Initial(delta))
        } else {
            Ok(RecrawlOutcome::Changed(delta))
        }
    }

    pub fn state(&self) -> &WatcherState {
        &self.state
    }

    /// Persist the watcher state as a durable cursor.
    pub fn snapshot(&self) -> WatcherState {
        self.state.clone()
    }

    /// Restore a watcher from its persisted state.
    pub fn restore(state: WatcherState) -> Result<Self> {
        if state.source_id.trim().is_empty() || state.locator.trim().is_empty() {
            return Err(Error::schema(
                "a restored watcher state needs a source id and locator",
            ));
        }
        Ok(Self { state })
    }
}
