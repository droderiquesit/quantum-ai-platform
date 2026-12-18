//! The Source Manifest Registry: every [`SourceManifest`] the platform holds,
//! queryable by the canonical URI of the original it points at
//! (R12-DATA-8014), on the store ADR 0113 admitted.
//!
//! A manifest used to exist only inside the record that carried it — a
//! `NewsItem`, an intelligence record — so "what do we hold about this
//! document" meant reading every event that might embed one. The registry
//! keeps one row per original, keyed by where the original lives rather than
//! by what its bytes hashed to: a lookup starts from an address a person or a
//! re-fetch has, and a content-hash key would answer only a question whose
//! answer the caller already held.
//!
//! # The canonical URI
//!
//! `source` and `locator` together, written so no two pairs share a key:
//! the source's length, the source, then the locator. A plain separator would
//! let source `a/b` with locator `c` and source `a` with locator `b/c` name one
//! row, and the second write would read as a revision of the first.
//!
//! # A revision is refused, not overwritten
//!
//! Registering the same original twice with the same hash is idempotent.
//! Registering it with a different hash is refused, naming both hashes: the
//! bytes at that address changed, and silently keeping the newer manifest
//! would erase the evidence that the platform once read something else there.
//! Revisions are detected and journaled elsewhere (`SourceRevisionDetected`);
//! the registry holds what was first read until a caller removes it on
//! purpose.

use super::spanner::{Mutation, SpannerKv};
use qip_core::error::{Error, Result};
use qip_financial::manifest::SourceManifest;

/// Every registry row's key starts with this, so the registry can share a
/// table with other users of [`SpannerKv`] without a scan reaching theirs.
pub const KEY_PREFIX: &str = "source-manifest/";

/// The canonical URI of the original `locator` names at `source`, as the
/// registry keys it. Refuses a blank source or locator: a manifest cannot be
/// built with either, so a lookup by one is a caller error.
pub fn canonical_uri(source: &str, locator: &str) -> Result<String> {
    if source.trim().is_empty() || locator.trim().is_empty() {
        return Err(Error::invalid(
            "a canonical URI needs both the source and the locator; a manifest names both",
        ));
    }
    Ok(format!("{KEY_PREFIX}{}:{source}/{locator}", source.len()))
}

pub const PROJECT_VARIABLE: &str = "QIP_MANIFEST_SPANNER_PROJECT";
pub const INSTANCE_VARIABLE: &str = "QIP_MANIFEST_SPANNER_INSTANCE";
pub const DATABASE_VARIABLE: &str = "QIP_MANIFEST_SPANNER_DATABASE";
pub const TABLE_VARIABLE: &str = "QIP_MANIFEST_SPANNER_TABLE";

/// The registry's own table, created by `modules/data` beside the ledger's
/// (`source_manifest_kv`, the `KV_TABLE_DDL` shape). The deployed deep brain
/// names no table, so this is the one it uses; the variable above exists for a
/// second registry or a test database.
pub const DEFAULT_TABLE: &str = "source_manifest_kv";

fn present(lookup: &dyn Fn(&str) -> Option<String>, name: &str) -> Option<String> {
    lookup(name)
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

/// The registry a deployment asked for, or `None` when it named no database.
///
/// Takes the lookup rather than reading the environment: a library reads no
/// environment, and the two callers (the deep brain's ingestion step and
/// `qip source-manifest round-trip`) hand in their own. All three database
/// names or none: a half-named target is refused rather than read as off, as
/// the warehouse refuses one. The endpoint and credential are
/// [`super::ENDPOINT_VARIABLE`] and its siblings, the ones `qip-ledgerd`
/// reads, so one mounted credential serves every Spanner caller.
pub fn from_lookup(
    lookup: &dyn Fn(&str) -> Option<String>,
    clock: std::sync::Arc<dyn qip_core::Clock>,
) -> Result<Option<SourceManifestRegistry>> {
    let (project, instance, database) = (
        present(lookup, PROJECT_VARIABLE),
        present(lookup, INSTANCE_VARIABLE),
        present(lookup, DATABASE_VARIABLE),
    );
    let (project, instance, database) = match (project, instance, database) {
        (None, None, None) => return Ok(None),
        (Some(p), Some(i), Some(d)) => (p, i, d),
        _ => {
            return Err(Error::invalid(format!(
                "configuration: the source manifest registry needs {PROJECT_VARIABLE}, \
                 {INSTANCE_VARIABLE} and {DATABASE_VARIABLE} together, or none of them; a \
                 half-named database is refused rather than read as off"
            )));
        }
    };
    let token = qip_core::secret::resolve_from(
        super::TOKEN_VARIABLE,
        lookup(super::TOKEN_VARIABLE),
        lookup(&format!(
            "{}{}",
            super::TOKEN_VARIABLE,
            qip_core::secret::FILE_SUFFIX
        )),
    )?;
    let access = crate::GcpAccess::from_values(
        lookup(super::ENDPOINT_VARIABLE).as_deref(),
        lookup(super::METADATA_VARIABLE).as_deref(),
        lookup(super::TOKEN_FILE_VARIABLE).as_deref(),
        token.as_deref(),
        clock,
    )?;
    let mut config = super::spanner::SpannerConfig::new(
        super::spanner::SpannerDatabase::new(&project, &instance, &database)?,
        access,
    );
    let table = present(lookup, TABLE_VARIABLE).unwrap_or_else(|| DEFAULT_TABLE.to_string());
    config = config.with_table(&table)?;
    Ok(Some(SourceManifestRegistry::new(SpannerKv::new(config)?)))
}

/// The registry over one Spanner key-value table.
#[derive(Debug)]
pub struct SourceManifestRegistry {
    kv: SpannerKv,
}

impl SourceManifestRegistry {
    pub fn new(kv: SpannerKv) -> Self {
        Self { kv }
    }

    /// Register `manifest` under its canonical URI. Returns whether a row was
    /// written: `false` when the registry already holds the same manifest.
    /// Refuses a different manifest for the same original, in one read-write
    /// transaction, so two writers cannot both pass the check.
    pub fn register(&self, manifest: &SourceManifest) -> Result<bool> {
        let key = canonical_uri(manifest.source(), manifest.locator())?;
        let value = serde_json::to_string(manifest).map_err(|error| {
            Error::schema(format!("a source manifest did not serialise: {error}"))
        })?;
        let transaction = self.kv.begin()?;
        let outcome = match self.kv.get(Some(&transaction), &key)? {
            Some(held) if held == value => Ok(false),
            Some(held) => {
                let held: SourceManifest = decode(&key, &held)?;
                Err(Error::denied(format!(
                    "the registry holds {} for {} at sha256 {} and this manifest says {}; the \
                     original changed, so record the revision rather than overwrite what was read",
                    manifest.locator(),
                    manifest.source(),
                    held.sha256(),
                    manifest.sha256()
                )))
            }
            None => {
                self.kv
                    .commit(Some(&transaction), &[Mutation::Put { key, value }])?;
                return Ok(true);
            }
        };
        self.kv.rollback(&transaction)?;
        outcome
    }

    /// The manifest the registry holds for the original `locator` names at
    /// `source`, read strongly; `None` when it holds none.
    pub fn lookup(&self, source: &str, locator: &str) -> Result<Option<SourceManifest>> {
        let key = canonical_uri(source, locator)?;
        self.kv
            .get(None, &key)?
            .map(|held| decode(&key, &held))
            .transpose()
    }

    /// Every manifest the registry holds from `source`, in key order.
    pub fn from_source(&self, source: &str) -> Result<Vec<SourceManifest>> {
        if source.trim().is_empty() {
            return Err(Error::invalid("name the source whose manifests to list"));
        }
        let prefix = format!("{KEY_PREFIX}{}:{source}/", source.len());
        self.kv
            .scan_prefix(&prefix)?
            .iter()
            .map(|(key, held)| decode(key, held))
            .collect()
    }
}

fn decode(key: &str, held: &str) -> Result<SourceManifest> {
    serde_json::from_str(held).map_err(|error| {
        Error::schema(format!(
            "the registry row {key} is not a source manifest: {error}"
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_separator_inside_the_source_cannot_make_two_originals_share_a_key() {
        let one = canonical_uri("a/b", "c").expect("a key");
        let two = canonical_uri("a", "b/c").expect("a key");
        assert_ne!(one, two);
        assert!(canonical_uri(" ", "c").is_err());
        assert!(canonical_uri("a", "").is_err());
    }
}
