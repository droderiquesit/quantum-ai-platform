//! The deep brain's reader of the scout bucket (R12-DATA-8014, owner decision
//! 33.101, ADR 0144 decision 4).
//!
//! The scout job polls the catalogued research connectors and writes each fetch
//! as an immutable record under the scout bucket. The deep brain may only read
//! that bucket. This module lists the bucket, re-validates every object with
//! the scout's own rule (a record that does not describe itself consistently is
//! absent and counted, never half-read), and hands each valid record's
//! version-2 manifest to [`crate::evolution::EvolutionEngine::keep_manifest`],
//! so the Source Manifest Registry gets input without a direct connector arm:
//! `deepbrain_connector` stays null in every environment (decision 33.101).
//!
//! Off unless a deployment names the scout bucket. A named bucket must also be
//! reachable through the Google endpoint and credential the rest of the deep
//! brain uses; a bucket with no reachable Cloud Storage is a configuration
//! refusal rather than a reader that silently reads nothing.

use crate::scout::ScoutRecord;
use qip_core::Clock;
use qip_core::error::{Error, Result};
use qip_storage::BlobStore;
use qip_storage::gcp::{CloudStorageBlobStore, CloudStorageConfig, GcpAccess};
use std::sync::Arc;

/// The environment variable naming the scout bucket the deep brain reads.
pub const BUCKET_VARIABLE: &str = "QIP_SCOUT_BUCKET";

/// The scout module's bucket name: `qip-scout-<environment>-records-<region>`
/// (`docs/blueprint/lanes/b52-14-scout-terraform/scout/main.tf`). Computed
/// here so the deploy patch can hold the manifest value equal to it.
pub fn bucket_name(environment: &str, region: &str) -> String {
    format!("qip-scout-{environment}-records-{region}")
}

/// One pass over the scout bucket: records that validated, and objects treated
/// as absent with the reason each was refused.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct ScoutBucketRead {
    pub valid: Vec<ScoutRecord>,
    pub rejected: Vec<(String, String)>,
}

/// What one pass over the bucket kept: records whose manifest went through the
/// engine's keep step, and objects that did not validate and were absent.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ScoutBucketRound {
    pub kept: usize,
    pub rejected: usize,
}

/// Read every object in the scout bucket and re-validate each one. An object
/// that does not decode, does not pass the scout's own validation, or is not
/// named for its own source and hash is absent and counted.
pub fn read_scout_bucket(store: &dyn BlobStore) -> Result<ScoutBucketRead> {
    let mut read = ScoutBucketRead::default();
    for key in store.list("")? {
        match store.get(&key)? {
            None => read
                .rejected
                .push((key, "listed and then gone".to_string())),
            Some(bytes) => match crate::scout::decode_valid_object(&key, &bytes) {
                Ok(record) => read.valid.push(record),
                Err(error) => read.rejected.push((key, error.message().to_string())),
            },
        }
    }
    Ok(read)
}

/// A reader bound to one scout bucket through the deployment's Google access.
#[derive(Debug, Clone)]
pub struct ScoutBucketReader {
    store: Arc<dyn BlobStore>,
    bucket: String,
}

impl ScoutBucketReader {
    /// The bucket this reader lists.
    pub fn bucket(&self) -> &str {
        &self.bucket
    }

    /// List and re-validate every object in the bucket.
    pub fn read(&self) -> Result<ScoutBucketRead> {
        read_scout_bucket(self.store.as_ref())
    }
}

/// The reader a deployment asked for, or `None` when no scout bucket is named.
///
/// `lookup` is the composition root's view of the environment; this module
/// reads neither the process environment nor a clock of its own. A named
/// bucket with no reachable Cloud Storage is refused naming what is missing.
pub fn from_lookup(
    lookup: &dyn Fn(&str) -> Option<String>,
    clock: Arc<dyn Clock>,
) -> Result<Option<ScoutBucketReader>> {
    let bucket = lookup(BUCKET_VARIABLE)
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    let Some(bucket) = bucket else {
        return Ok(None);
    };
    let access = GcpAccess::from_values(
        lookup(qip_storage::gcp::ENDPOINT_VARIABLE).as_deref(),
        lookup(qip_storage::gcp::METADATA_VARIABLE).as_deref(),
        lookup(qip_storage::gcp::TOKEN_FILE_VARIABLE).as_deref(),
        lookup(qip_storage::gcp::TOKEN_VARIABLE).as_deref(),
        clock,
    )?;
    if !access.is_configured() {
        return Err(Error::invalid(format!(
            "configuration: {BUCKET_VARIABLE} names the scout bucket {bucket} and the deep brain \
             cannot reach Cloud Storage to read it: {}",
            access.missing_configuration().join("; ")
        )));
    }
    let config = CloudStorageConfig::new(bucket.clone()).with_access(access);
    let store = CloudStorageBlobStore::new(config)?;
    Ok(Some(ScoutBucketReader {
        store: Arc::new(store),
        bucket,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clock() -> Arc<dyn Clock> {
        Arc::new(qip_core::SystemClock)
    }

    /// No bucket named is off, and one bucket named with no reachable Google
    /// access is refused naming what is missing. Premise first: the same
    /// lookup with the three GCP variables set builds a reader, so the
    /// refusal is the missing access and not a lookup that always refuses.
    #[test]
    fn no_bucket_is_off_and_a_named_bucket_without_google_access_is_refused() {
        assert!(from_lookup(&|_| None, clock()).unwrap().is_none());
        let mut env = std::collections::BTreeMap::new();
        env.insert(BUCKET_VARIABLE, "qip-scout-test-records-europe-west2");
        let error = from_lookup(
            &|name| env.get(name).map(|value| (*value).to_string()),
            clock(),
        )
        .expect_err("a named bucket without GCP access is refused");
        assert!(
            error.message().contains("Cloud Storage")
                && error.message().contains("no endpoint")
                && error.message().contains("no credential"),
            "{}",
            error.message()
        );
        env.insert(qip_storage::gcp::ENDPOINT_VARIABLE, "http://127.0.0.1:9101");
        env.insert(qip_storage::gcp::METADATA_VARIABLE, "1");
        let reader = from_lookup(
            &|name| env.get(name).map(|value| (*value).to_string()),
            clock(),
        )
        .unwrap()
        .expect("premise: a reachable bucket builds a reader");
        assert_eq!(reader.bucket(), "qip-scout-test-records-europe-west2");
    }

    #[test]
    fn the_bucket_name_is_the_scout_modules_formula() {
        assert_eq!(
            bucket_name("test", "europe-west2"),
            "qip-scout-test-records-europe-west2"
        );
    }
}
