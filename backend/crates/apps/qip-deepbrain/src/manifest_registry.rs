//! The Source Manifest Registry as the deep brain's ingestion step uses it
//! (R12-DATA-8014, GCP v2.1 p2 §2.1 Knowledge Persistence Invariant).
//!
//! `qip_storage::gcp::manifest_registry::SourceManifestRegistry` held a
//! queryable row per original and had no caller: every manifest a connector
//! arm accepted lived only in the bounded in-memory queue
//! `EvolutionEngine::document_manifests`, so "what do we hold about this
//! document" was answerable only until 256 later fetches pushed it out, and
//! never after a restart. This module is the seam between that queue's
//! producer and the registry.
//!
//! Off unless a deployment names a Spanner database, as the warehouse is: an
//! environment with `enable_spanner` false has no database, and a registry
//! configured against nothing would be a process that fails at its first
//! fetch. A half-named target is refused rather than read as "off".

use qip_core::error::{Error, Result};
use qip_financial::manifest::SourceManifest;
use qip_storage::gcp::manifest_registry::SourceManifestRegistry;
use std::sync::Arc;

/// What registering one manifest did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Registration {
    /// A new row was written.
    Written,
    /// The registry already held this manifest.
    Held,
    /// The registry holds a different manifest for the same original: the
    /// bytes at that address changed. The registry keeps what was first read
    /// and the revision is journaled elsewhere (`SourceRevisionDetected`), so
    /// ingestion goes on; the refusal's text is kept for the caller to count.
    Revised(String),
}

/// Where accepted manifests are kept. A trait so the engine is tested without
/// a database, as `Registration` is the same for the real registry.
pub trait ManifestSink: Send + std::fmt::Debug {
    fn register(&self, manifest: &SourceManifest) -> Result<Registration>;
}

impl ManifestSink for SourceManifestRegistry {
    fn register(&self, manifest: &SourceManifest) -> Result<Registration> {
        match SourceManifestRegistry::register(self, manifest) {
            Ok(true) => Ok(Registration::Written),
            Ok(false) => Ok(Registration::Held),
            Err(Error::Denied(why)) => Ok(Registration::Revised(why)),
            // Anything else — the store unreachable, a row that will not
            // decode — is not a revision and is not swallowed: a manifest the
            // platform could not keep is a Knowledge Persistence breach.
            Err(other) => Err(other),
        }
    }
}

/// The sink a deployment asked for, or `None` when it asked for none; see
/// [`qip_storage::gcp::manifest_registry::from_lookup`] for the variables.
pub fn from_lookup(
    lookup: &dyn Fn(&str) -> Option<String>,
    clock: Arc<dyn qip_core::Clock>,
) -> Result<Option<Arc<dyn ManifestSink>>> {
    Ok(
        qip_storage::gcp::manifest_registry::from_lookup(lookup, clock)?
            .map(|registry| Arc::new(registry) as Arc<dyn ManifestSink>),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use qip_core::Timestamp;
    use qip_storage::gcp::manifest_registry::{
        DATABASE_VARIABLE, INSTANCE_VARIABLE, PROJECT_VARIABLE,
    };
    use std::collections::BTreeMap;
    use std::sync::Mutex;

    fn lookup(map: BTreeMap<&'static str, &'static str>) -> impl Fn(&str) -> Option<String> {
        move |name| map.get(name).map(|v| (*v).to_string())
    }

    fn clock() -> Arc<dyn qip_core::Clock> {
        Arc::new(qip_core::SystemClock)
    }

    /// The committed dev configuration names none of these variables
    /// (`enable_spanner` is false), so the registry must be off and the
    /// process must start. Premise first: the same lookup with the three set
    /// is not `None`, so the `None` is the absence and not a reader that
    /// always answers it.
    #[test]
    fn a_deployment_naming_no_database_runs_with_no_registry_and_a_half_named_one_is_refused() {
        assert!(from_lookup(&|_| None, clock()).unwrap().is_none());
        let half = lookup([(PROJECT_VARIABLE, "p")].into());
        let error = from_lookup(&half, clock()).expect_err("half a target is refused");
        assert!(
            error.message().contains(INSTANCE_VARIABLE),
            "{}",
            error.message()
        );
        assert!(error.message().contains(DATABASE_VARIABLE));
        let blank = lookup(
            [
                (PROJECT_VARIABLE, "p"),
                (INSTANCE_VARIABLE, "  "),
                (DATABASE_VARIABLE, "d"),
            ]
            .into(),
        );
        assert!(from_lookup(&blank, clock()).is_err(), "blank is not set");
    }

    fn v2() -> qip_financial::manifest::ManifestV2 {
        qip_financial::manifest::ManifestV2::new(
            None,
            qip_contracts::governance::Entitlement::Granted {
                dataset: "test".to_string(),
                usage: qip_contracts::governance::Usage::Research,
                expires_at: Timestamp::from_secs(4_000_000_000),
            },
            None,
            Timestamp::from_secs(4_000_000_000),
            "test-parser",
            "1",
            qip_financial::manifest::Refetch::Locator,
        )
        .expect("six well-formed fields")
    }

    pub(crate) fn manifest(locator: &str, bytes: &[u8]) -> SourceManifest {
        SourceManifest::of(
            "edgar",
            locator,
            Timestamp::from_secs(1_760_000_000),
            bytes,
            v2(),
        )
        .expect("a manifest")
    }

    /// A stand-in sink keyed like the registry: one row per original, a
    /// different hash for the same original is a revision.
    #[derive(Debug, Default)]
    pub(crate) struct Recording(pub Mutex<BTreeMap<String, String>>);

    impl ManifestSink for Recording {
        fn register(&self, m: &SourceManifest) -> Result<Registration> {
            let mut held = self.0.lock().unwrap();
            let key = format!("{}|{}", m.source(), m.locator());
            match held.get(&key) {
                Some(hash) if hash == m.sha256() => Ok(Registration::Held),
                Some(_) => Ok(Registration::Revised("changed".to_string())),
                None => {
                    held.insert(key, m.sha256().to_string());
                    Ok(Registration::Written)
                }
            }
        }
    }

    #[test]
    fn a_sink_answers_written_then_held_then_revised() {
        let sink = Recording::default();
        let first = manifest("https://sec.example/1", b"one");
        assert_eq!(sink.register(&first).unwrap(), Registration::Written);
        assert_eq!(sink.register(&first).unwrap(), Registration::Held);
        let changed = manifest("https://sec.example/1", b"two");
        assert!(matches!(
            sink.register(&changed).unwrap(),
            Registration::Revised(_)
        ));
    }

    /// The engine's keep step is what `sense` runs for every manifest a
    /// connector arm drains: a manifest the platform accepted reaches the
    /// registry as well as the bounded queue, a repeat is held, a revision is
    /// counted and does not stop ingestion, and a registry that cannot take
    /// one stops it and leaves the queue without it.
    ///
    /// The failure prevented: manifests that lived only in the 256-entry
    /// queue, gone after 256 later fetches or a restart.
    ///
    /// Mutation: delete the `sink.register` call in `keep_manifest` — the
    /// registry holds nothing and the first assertion fails.
    #[test]
    fn an_accepted_manifest_reaches_the_registry_and_a_registry_failure_stops_ingestion() {
        use crate::evolution::EvolutionEngine;
        let sink = Recording::default();
        let mut queue = std::collections::VecDeque::new();
        let mut revisions = 0u64;
        let one = manifest("https://sec.example/1", b"one");
        EvolutionEngine::keep_manifest(&mut queue, Some(&sink), &mut revisions, one.clone())
            .unwrap();
        assert_eq!(
            sink.0.lock().unwrap().len(),
            1,
            "the registry holds the manifest"
        );
        assert_eq!(queue.len(), 1);
        EvolutionEngine::keep_manifest(&mut queue, Some(&sink), &mut revisions, one).unwrap();
        assert_eq!(
            sink.0.lock().unwrap().len(),
            1,
            "a repeat writes no second row"
        );
        assert_eq!(revisions, 0);
        let changed = manifest("https://sec.example/1", b"two");
        EvolutionEngine::keep_manifest(&mut queue, Some(&sink), &mut revisions, changed).unwrap();
        assert_eq!(revisions, 1, "a changed original is counted, not fatal");

        #[derive(Debug)]
        struct Down;
        impl ManifestSink for Down {
            fn register(&self, _: &SourceManifest) -> Result<Registration> {
                Err(Error::unavailable("spanner is unreachable"))
            }
        }
        let before = queue.len();
        let refused = EvolutionEngine::keep_manifest(
            &mut queue,
            Some(&Down),
            &mut revisions,
            manifest("https://sec.example/2", b"x"),
        );
        assert!(refused.is_err());
        assert_eq!(queue.len(), before, "an unpersisted manifest is not queued");
        // No sink: the queue alone, as every environment without a database.
        EvolutionEngine::keep_manifest(&mut queue, None, &mut revisions, manifest("u", b"y"))
            .unwrap();
        assert_eq!(queue.len(), before + 1);
    }
}
