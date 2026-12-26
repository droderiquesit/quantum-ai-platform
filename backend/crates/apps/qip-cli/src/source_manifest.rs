//! `qip source-manifest round-trip`: the post-deploy proof that the Source
//! Manifest Registry round-trips through the deployed Spanner database
//! (R12-DATA-8014).
//!
//! The registry's adapter is proven against an in-process double
//! (`qip-storage/tests/manifest_registry.rs`); a double cannot show that the
//! deployed instance, the database's table and the caller's identity admit
//! the write. This registers one probe manifest and reads it back by its
//! canonical URI through the same adapter and the same variables the deep
//! brain's ingestion step uses, and exits non-zero unless the row read is the
//! row written. It writes one small row under the source
//! `qip-post-deploy-probe`, which no connector uses, so a lookup by that
//! source lists only probes. Run it where the deep brain's Spanner variables
//! and credential are set; with none set it refuses and says which.

use qip_core::Timestamp;
use qip_core::error::{Error, Result};
use qip_financial::manifest::{ManifestV2, Refetch, SourceManifest};
use qip_storage::gcp::manifest_registry::{self, SourceManifestRegistry};

/// Exit code of a row that was not read back as written.
pub const MISMATCH: u8 = 2;

pub const PROBE_SOURCE: &str = "qip-post-deploy-probe";

/// The probe: a manifest whose locator carries the instant, so each run is
/// a distinct original and a re-run never reads as a revision of the last.
pub fn probe_manifest(now: Timestamp) -> Result<SourceManifest> {
    let locator = format!("round-trip/{}", now.as_nanos());
    let v2 = ManifestV2::new(
        None,
        qip_contracts::governance::Entitlement::Granted {
            dataset: "post-deploy-probe".to_string(),
            usage: qip_contracts::governance::Usage::Research,
            expires_at: Timestamp::from_secs(now.as_secs().saturating_add(86_400)),
        },
        None,
        Timestamp::from_secs(now.as_secs().saturating_add(86_400)),
        "post-deploy-probe",
        "1",
        Refetch::Locator,
    )?;
    SourceManifest::of(
        PROBE_SOURCE,
        locator,
        now,
        locator_bytes(now).as_slice(),
        v2,
    )
}

fn locator_bytes(now: Timestamp) -> Vec<u8> {
    format!("probe-{}", now.as_nanos()).into_bytes()
}

/// Register the probe and read it back. `Ok(true)` when the row read is the
/// row written.
pub fn round_trip(registry: &SourceManifestRegistry, now: Timestamp) -> Result<bool> {
    let probe = probe_manifest(now)?;
    registry.register(&probe)?;
    let held = registry.lookup(probe.source(), probe.locator())?;
    Ok(held.as_ref() == Some(&probe))
}

pub fn run(
    arguments: &[String],
    now: Timestamp,
    lookup: &dyn Fn(&str) -> Option<String>,
    clock: std::sync::Arc<dyn qip_core::Clock>,
) -> Result<(Vec<String>, u8)> {
    if arguments.first().map(String::as_str) != Some("round-trip") || arguments.len() != 1 {
        return Err(Error::invalid(
            "usage: qip source-manifest round-trip (the Spanner variables of the deep brain's source manifest registry must be set)",
        ));
    }
    let registry = manifest_registry::from_lookup(lookup, clock)?.ok_or_else(|| {
        Error::invalid(format!(
            "no registry is configured: set {}, {} and {} (and the Google endpoint and credential) as the deployed deep brain has them",
            manifest_registry::PROJECT_VARIABLE,
            manifest_registry::INSTANCE_VARIABLE,
            manifest_registry::DATABASE_VARIABLE
        ))
    })?;
    if round_trip(&registry, now)? {
        Ok((
            vec![format!(
                "ok: a manifest registered under {PROBE_SOURCE} was read back by its canonical URI, field for field"
            )],
            0,
        ))
    } else {
        Ok((
            vec!["FAIL: the row read back is not the row written".to_string()],
            MISMATCH,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_probe_is_a_valid_manifest_and_each_instant_is_its_own_original() {
        let a = probe_manifest(Timestamp::from_secs(1_790_000_000)).unwrap();
        let b = probe_manifest(Timestamp::from_secs(1_790_000_001)).unwrap();
        assert_eq!(a.source(), PROBE_SOURCE);
        assert_ne!(
            a.locator(),
            b.locator(),
            "a re-run is not a revision of the last"
        );
    }

    #[test]
    fn with_no_registry_configured_it_refuses_and_names_the_variables() {
        let clock: std::sync::Arc<dyn qip_core::Clock> = std::sync::Arc::new(qip_core::SystemClock);
        let error = run(
            &["round-trip".to_string()],
            Timestamp::from_secs(1_790_000_000),
            &|_| None,
            clock.clone(),
        )
        .unwrap_err();
        assert!(
            error
                .message()
                .contains(manifest_registry::DATABASE_VARIABLE)
        );
        let usage = run(&[], Timestamp::from_secs(1), &|_| None, clock).unwrap_err();
        assert!(usage.message().contains("usage"));
    }
}
