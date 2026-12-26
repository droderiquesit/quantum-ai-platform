//! The published-reflex-package consumer at the deep brain's start-up
//! (R12-REASON-7203 item (a), ADR 0535, ADR 0536).
//!
//! ADR 0535 leaves the deep brain with no package signer: the two-person
//! model-pack publish signs a draft, and a cell loads only a published
//! package. This module is the one binary-side caller of
//! [`PublishedReflexPackage::load`] that the lane's decision proposed: at
//! start-up the deep brain verifies every package at the configured path
//! against the trust bundle's `model-pack` key and refuses to start on an
//! unsigned, altered, one-person or expired one. It hands nothing to a cell:
//! a cell loads packages only through a later decision that satisfies
//! ARCH-001.
//!
//! Unset path: nothing is read and the node starts as before. Set path with
//! no trust bundle: refused, because a package verifies only against the
//! bundle's model-pack key and starting as if it did not would accept a
//! directory nothing checked.

use qip_contracts::reflex_package::{LoadedReflex, PublishedReflexPackage};
use qip_contracts::trust::ArtefactVerifier;
use qip_core::Timestamp;
use qip_core::error::{Error, Result};
use qip_transport::trust::BundleVerifier;
use std::path::{Path, PathBuf};

/// The directory holding published reflex packages the publish workflow
/// placed at `data/reflex-packages/<name>.json`. Unset, the consumer is off.
pub const PACKAGES_DIR_VARIABLE: &str = "QIP_DEEPBRAIN_REFLEX_PACKAGES_DIR";
/// The committed trust bundle whose `model-pack` key verifies a package.
pub const TRUST_BUNDLE_VARIABLE: &str = "QIP_TRUST_BUNDLE_PATH";

/// Verify every `*.json` package in `dir` against `verifier` at `now`.
///
/// Files that do not end in `.json` are not packages and are ignored; a
/// directory that cannot be read, or a file that does not verify, refuses
/// with the file named. Every refusal arm of
/// [`PublishedReflexPackage::load`] stands: an unsigned draft, an altered
/// package, a one-person publication, a key the bundle does not trust and an
/// expired package are each refused rather than skipped.
pub fn verify_dir(
    dir: &Path,
    verifier: &dyn ArtefactVerifier,
    now: Timestamp,
) -> Result<Vec<LoadedReflex>> {
    let entries = std::fs::read_dir(dir).map_err(|error| {
        Error::invalid(format!(
            "configuration: {PACKAGES_DIR_VARIABLE} names {} which cannot be read as a directory: \
             {error}",
            dir.display()
        ))
    })?;
    let mut files: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "json")
        })
        .collect();
    files.sort();
    let mut loaded = Vec::new();
    for file in files {
        let bytes = std::fs::read(&file).map_err(|error| {
            Error::invalid(format!(
                "configuration: reflex package {} cannot be read: {error}",
                file.display()
            ))
        })?;
        let package = PublishedReflexPackage::load(&bytes, verifier, now).map_err(|error| {
            Error::denied(format!(
                "configuration: reflex package {} was refused at start-up: {}",
                file.display(),
                error.message()
            ))
        })?;
        loaded.push(package);
    }
    Ok(loaded)
}

/// [`verify_dir`] from a lookup: unset path is `None`, a set path requires
/// the trust bundle and verifies every package in it. The directory is read
/// once, here, so a package removed after this point changes nothing this
/// process holds.
pub fn verify_from_lookup(
    lookup: &dyn Fn(&str) -> Option<String>,
    now: Timestamp,
) -> Result<Option<(PathBuf, Vec<LoadedReflex>)>> {
    let Some(dir) = lookup(PACKAGES_DIR_VARIABLE)
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
    else {
        return Ok(None);
    };
    let Some(bundle) = lookup(TRUST_BUNDLE_VARIABLE)
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
    else {
        return Err(Error::invalid(format!(
            "configuration: {PACKAGES_DIR_VARIABLE} is set and {TRUST_BUNDLE_VARIABLE} is not; \
             a published reflex package verifies only against the trust bundle's model-pack key"
        )));
    };
    let verifier = BundleVerifier::from_file(Path::new(&bundle)).map_err(|error| {
        Error::invalid(format!(
            "configuration: {TRUST_BUNDLE_VARIABLE} names {bundle} which does not load as a trust \
             bundle: {}",
            error.message()
        ))
    })?;
    let dir = PathBuf::from(dir);
    let loaded = verify_dir(&dir, &verifier, now)?;
    Ok(Some((dir, loaded)))
}
