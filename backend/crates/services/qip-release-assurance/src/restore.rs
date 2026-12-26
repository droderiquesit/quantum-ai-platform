//! Backup and restore for the durable v13.0 stores
//! (R13-RES-11048, blueprint v13.0 §42.4).
//!
//! A store whose restore has never been proven cannot be relied on after a
//! loss. Each store carries a canonical SHA-256 digest; a restore recomputes
//! every digest and compares it with the manifest taken at backup time. A
//! store missing from the backup, or a record changed after the manifest was
//! taken, is refused.

use qip_core::{Error, Result, sha256_hex};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// The durable v13.0 stores named by blueprint v13.0 §42.4.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DurableStoreKind {
    ProfitCentreSubledgers,
    EvidenceManifestsAndHashes,
    SourceLicenceAndLegality,
    ModelRegistry,
    CrawlCursors,
}

impl DurableStoreKind {
    /// Every durable v13.0 store a backup must cover.
    pub const ALL: [Self; 5] = [
        Self::ProfitCentreSubledgers,
        Self::EvidenceManifestsAndHashes,
        Self::SourceLicenceAndLegality,
        Self::ModelRegistry,
        Self::CrawlCursors,
    ];

    /// Stable name used in digests and reports.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ProfitCentreSubledgers => "profit_centre_subledgers",
            Self::EvidenceManifestsAndHashes => "evidence_manifests_and_hashes",
            Self::SourceLicenceAndLegality => "source_licence_and_legality",
            Self::ModelRegistry => "model_registry",
            Self::CrawlCursors => "crawl_cursors",
        }
    }
}

/// One durable store: a bounded key/value snapshot and its canonical digest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DurableStore {
    pub kind: DurableStoreKind,
    pub records: std::collections::BTreeMap<String, String>,
}

impl DurableStore {
    /// An empty store of one kind.
    pub fn new(kind: DurableStoreKind) -> Self {
        Self {
            kind,
            records: std::collections::BTreeMap::new(),
        }
    }

    /// Insert or replace a record. An empty key is refused; a store keyed by
    /// nothing cannot be restored by key.
    pub fn put(&mut self, key: &str, value: &str) -> Result<()> {
        if key.trim().is_empty() {
            return Err(Error::invalid(format!(
                "store {} records an empty key; every durable record needs a stable key",
                self.kind.as_str()
            )));
        }
        self.records.insert(key.to_string(), value.to_string());
        Ok(())
    }

    /// Read a record by key.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.records.get(key).map(String::as_str)
    }

    /// Canonical SHA-256 digest of the store kind and every key/value pair,
    /// in `BTreeMap` order with length prefixes so no two states collide.
    pub fn digest(&self) -> String {
        let mut bytes: Vec<u8> = Vec::new();
        bytes.extend_from_slice(self.kind.as_str().as_bytes());
        bytes.push(0);
        for (key, value) in &self.records {
            bytes.extend_from_slice(&(key.len() as u64).to_be_bytes());
            bytes.extend_from_slice(key.as_bytes());
            bytes.extend_from_slice(&(value.len() as u64).to_be_bytes());
            bytes.extend_from_slice(value.as_bytes());
        }
        sha256_hex(&bytes)
    }
}

/// The digest of one store in a backup manifest or restore record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoreDigest {
    pub kind: DurableStoreKind,
    pub digest: String,
    pub records: usize,
}

/// A backup of the durable v13.0 stores.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Backup {
    pub backup_id: String,
    pub stores: Vec<DurableStore>,
}

/// The manifest taken when the backup was made; a restore compares against
/// it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupManifest {
    pub backup_id: String,
    pub digests: Vec<StoreDigest>,
}

/// The record of a restore: every store's digest and whether the restore
/// verified against the manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestoreRecord {
    pub backup_id: String,
    pub restored: Vec<StoreDigest>,
    pub verified: bool,
}

/// What a restore produced: the reproduced stores and the audit record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestoredState {
    pub stores: Vec<DurableStore>,
    pub record: RestoreRecord,
}

impl Backup {
    /// Build a backup. The id must be non-empty and no store kind may appear
    /// twice.
    pub fn new(backup_id: impl Into<String>, stores: Vec<DurableStore>) -> Result<Self> {
        let backup_id = backup_id.into();
        if backup_id.trim().is_empty() {
            return Err(Error::invalid(
                "backup id is empty; a restore record names the backup it came from",
            ));
        }
        let mut seen: BTreeSet<DurableStoreKind> = BTreeSet::new();
        for store in &stores {
            if !seen.insert(store.kind) {
                return Err(Error::invalid(format!(
                    "backup holds two stores of kind {}; one durable store per kind",
                    store.kind.as_str()
                )));
            }
        }
        Ok(Self { backup_id, stores })
    }

    /// The store of one kind, if present.
    pub fn store(&self, kind: DurableStoreKind) -> Option<&DurableStore> {
        self.stores.iter().find(|store| store.kind == kind)
    }

    /// Take the digest manifest of the backup as it stands now.
    pub fn manifest(&self) -> BackupManifest {
        let mut digests: Vec<StoreDigest> = self
            .stores
            .iter()
            .map(|store| StoreDigest {
                kind: store.kind,
                digest: store.digest(),
                records: store.records.len(),
            })
            .collect();
        digests.sort_by_key(|digest| digest.kind);
        BackupManifest {
            backup_id: self.backup_id.clone(),
            digests,
        }
    }

    /// Restore against a manifest taken at backup time. Every durable store
    /// kind must be present in both the backup and the manifest, and every
    /// recomputed digest must match; otherwise the restore is refused.
    pub fn restore_against(&self, manifest: &BackupManifest) -> Result<RestoredState> {
        if manifest.backup_id != self.backup_id {
            return Err(Error::invalid(format!(
                "restore manifest names backup {:?} but the backup is {:?}",
                manifest.backup_id, self.backup_id
            )));
        }
        let mut manifest_digests: std::collections::BTreeMap<DurableStoreKind, &StoreDigest> =
            std::collections::BTreeMap::new();
        for digest in &manifest.digests {
            if manifest_digests.insert(digest.kind, digest).is_some() {
                return Err(Error::invalid(format!(
                    "restore manifest lists store {} more than once",
                    digest.kind.as_str()
                )));
            }
        }
        let mut restored = Vec::with_capacity(DurableStoreKind::ALL.len());
        let mut record_digests = Vec::with_capacity(DurableStoreKind::ALL.len());
        for kind in DurableStoreKind::ALL {
            let Some(store) = self.store(kind) else {
                return Err(Error::invalid(format!(
                    "backup {} has no store of kind {}; an unrestored store is refused",
                    self.backup_id,
                    kind.as_str()
                )));
            };
            let Some(expected) = manifest_digests.get(&kind) else {
                return Err(Error::invalid(format!(
                    "restore manifest for {} names no digest for store {}; the restore cannot \
                     verify a store the manifest does not cover",
                    self.backup_id,
                    kind.as_str()
                )));
            };
            let digest = store.digest();
            if digest != expected.digest || store.records.len() != expected.records {
                return Err(Error::invalid(format!(
                    "restored store {} digests to {digest} ({} records) but the manifest records \
                     {} ({} records); the restore is refused",
                    kind.as_str(),
                    store.records.len(),
                    expected.digest,
                    expected.records
                )));
            }
            record_digests.push(StoreDigest {
                kind,
                digest,
                records: store.records.len(),
            });
            restored.push(store.clone());
        }
        if manifest_digests.len() != DurableStoreKind::ALL.len() {
            return Err(Error::invalid(
                "restore manifest names a store that is not a v13.0 durable store",
            ));
        }
        let record = RestoreRecord {
            backup_id: self.backup_id.clone(),
            restored: record_digests,
            verified: true,
        };
        Ok(RestoredState {
            stores: restored,
            record,
        })
    }

    /// Restore and verify against a manifest taken from this backup now.
    pub fn restore(&self) -> Result<RestoredState> {
        let manifest = self.manifest();
        self.restore_against(&manifest)
    }
}
