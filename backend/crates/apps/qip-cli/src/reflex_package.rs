//! `qip reflex-package`: the steps the two-person `model-pack` publish takes
//! to turn a reflex package draft the deep brain wrote into a package a cell
//! loads (ADR 0131 decision 1, ADR 0535, R12-REASON-7203).
//!
//! The deep brain holds no package signer: the owner's 2026-10-31 ruling is
//! that no running process signs a reflex package. So the draft leaves the
//! deep brain unsigned, and signing is split where the `model-pack` key
//! sits, exactly as `qip model-pack` splits it:
//!
//! - `signing-message <draft.json> --key-version <name> --author <a>
//!   --approver <b> --approved-at <rfc3339>` prints, as hex, the message
//!   KMS `asymmetricSign` signs: the package digest and the publication,
//!   under the `model-pack` class;
//! - `attach-signature <draft.json> --key-version <name> --author <a>
//!   --approver <b> --approved-at <rfc3339> --der <hex>` prints the
//!   published package, refusing a one-person publication;
//! - `verify <published.json> --trust-bundle <path> [--now <rfc3339>]` runs
//!   [`PublishedReflexPackage::load`] and exits [`INVALID`] on any refusal.
//!
//! The publication is named on both signing steps because it is inside the
//! signed bytes: a package attached under other names than the message was
//! printed for does not verify.

use qip_contracts::reflex_package::{PublishedReflexPackage, ReflexPackageDraft};
use qip_contracts::trust::{ArtefactClass, ArtefactSignature, Publication, signing_message};
use qip_core::Timestamp;
use qip_core::error::{Error, Result};
use qip_storage::StorageSettings;
use qip_storage::classes::REFLEX_PACKAGE_DRAFTS_NAMESPACE;
use std::path::PathBuf;

/// The exit code of a package that does not verify, distinct from a refusal
/// to run at all, as `qip model-pack` keeps it.
pub const INVALID: u8 = 3;

fn flag<'a>(arguments: &'a [String], name: &str) -> Option<&'a str> {
    arguments
        .iter()
        .position(|argument| argument == name)
        .and_then(|index| arguments.get(index + 1))
        .map(String::as_str)
}

fn required<'a>(arguments: &'a [String], name: &str) -> Result<&'a str> {
    flag(arguments, name).ok_or_else(|| Error::invalid(format!("{name} is required")))
}

fn time(text: &str, name: &str) -> Result<Timestamp> {
    Timestamp::parse_rfc3339(text)
        .ok_or_else(|| Error::invalid(format!("{name} {text} is not an RFC 3339 time")))
}

fn read(path: &str) -> Result<Vec<u8>> {
    std::fs::read(path).map_err(|error| Error::io(format!("cannot read {path}: {error}")))
}

fn publication(arguments: &[String]) -> Result<Publication> {
    let publication = Publication {
        author: required(arguments, "--author")?.to_string(),
        approver: required(arguments, "--approver")?.to_string(),
        approved_at: time(required(arguments, "--approved-at")?, "--approved-at")?,
    };
    // Refused before a message is printed, so nobody signs a one-person
    // publication and finds out at attach time.
    publication.validate()?;
    Ok(publication)
}

/// The hex message KMS signs for `draft` under `key_version` and
/// `publication`.
pub fn signing_message_hex(
    draft: &ReflexPackageDraft,
    key_version: &str,
    publication: &Publication,
) -> Result<String> {
    ArtefactSignature::new(key_version, vec![0x30; 8])?;
    Ok(qip_core::hash::to_hex(&signing_message(
        ArtefactClass::ModelPack,
        key_version,
        &draft.signing_canonical(publication),
    )))
}

/// The blob key of the draft named `package_id` in
/// [`REFLEX_PACKAGE_DRAFTS_NAMESPACE`], as the deep brain wrote it. Letters,
/// digits, `-` and `_` only: a key that is a path, a prefix or empty is not a
/// draft the deep brain writes and could step outside the namespace.
fn draft_key(package_id: &str) -> Result<String> {
    let ok = !package_id.is_empty()
        && package_id.len() <= 128
        && package_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if !ok {
        return Err(Error::invalid(format!(
            "a package id names one draft key in {REFLEX_PACKAGE_DRAFTS_NAMESPACE}: letters, \
             digits, '-' or '_' only; got {package_id:?}"
        )));
    }
    Ok(format!("{package_id}.json"))
}

/// The reviewed path a person commits a draft to: `data/reflex-packages/`
/// followed by a lowercase `[a-z0-9-]+.json` name, the exact shape
/// `model-pack-publish.yml` accepts for `kind=reflex-package`. A path
/// anywhere else is refused before anything is written, so an export cannot
/// put an unreviewed file where the workflow looks.
fn reviewed_out_path(text: &str) -> Result<PathBuf> {
    let path = PathBuf::from(text);
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| Error::invalid("--out names no file"))?;
    let stem = name.strip_suffix(".json").unwrap_or("");
    let name_ok = !stem.is_empty()
        && stem
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if !name_ok {
        return Err(Error::invalid(format!(
            "--out file name {name:?} is not a lowercase [a-z0-9-]+.json name; the publish \
             workflow reads a reflex package only from data/reflex-packages/<name>.json"
        )));
    }
    let parent = path
        .parent()
        .ok_or_else(|| Error::invalid("--out names no directory"))?;
    let folder_ok = parent.file_name().and_then(|n| n.to_str()) == Some("reflex-packages")
        && parent
            .parent()
            .and_then(|grand| grand.file_name())
            .and_then(|n| n.to_str())
            == Some("data");
    if !folder_ok {
        return Err(Error::invalid(format!(
            "--out {} is not under data/reflex-packages/; the publish workflow reads a reflex \
             package only from that reviewed path",
            path.display()
        )));
    }
    Ok(path)
}

/// `export-draft <package-id> --out <data/reflex-packages/name.json>`: the
/// missing step between the deep brain's
/// [`REFLEX_PACKAGE_DRAFTS_NAMESPACE`] and the reviewed path the two-person
/// publish reads. The draft stays unsigned; a person commits the written
/// file, so the publication's author is a person and no agent writes
/// `data/**`.
///
/// Mutation: drop the `create_new(true)` open for a plain `write` — the
/// second export silently replaces the reviewed file and the overwrite
/// refusal fails; drop the draft decode and a published package stored
/// under a draft key is exported as if it were a draft.
pub fn export_draft(
    arguments: &[String],
    lookup: &dyn Fn(&str) -> Option<String>,
) -> Result<(Vec<String>, u8)> {
    let package_id = arguments.get(1).map(String::as_str).ok_or_else(|| {
        Error::invalid(
            "qip reflex-package export-draft <package-id> --out <data/reflex-packages/name.json>",
        )
    })?;
    let key = draft_key(package_id)?;
    let out = reviewed_out_path(required(arguments, "--out")?)?;
    // A cache is refused here as in every other root (ARCH-054): a draft read
    // from one could be the copy that outlived the store it was written to.
    let settings = StorageSettings::from_env(lookup)
        .and_then(StorageSettings::require_authoritative)
        .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))?;
    let store = settings.blobs(REFLEX_PACKAGE_DRAFTS_NAMESPACE)?;
    let bytes = store.get(&key)?.ok_or_else(|| {
        Error::invalid(format!(
            "no draft {key} in {REFLEX_PACKAGE_DRAFTS_NAMESPACE}; the deep brain writes a draft \
             only when a compiled package is held unsigned"
        ))
    })?;
    // A published package is not a draft and does not decode as one, so a
    // wrong object handed to this verb is refused rather than exported.
    let draft = ReflexPackageDraft::decode(&bytes)?;
    let json = serde_json::to_string_pretty(&draft)
        .map_err(|error| Error::invalid(format!("the draft did not serialise: {error}")))?;
    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| Error::io(format!("cannot create {}: {error}", parent.display())))?;
    }
    use std::io::Write as _;
    let mut file = match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&out)
    {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            return Err(Error::invalid(format!(
                "{} already exists; a reviewed package file is never replaced by an export",
                out.display()
            )));
        }
        Err(error) => {
            return Err(Error::io(format!(
                "cannot write {}: {error}",
                out.display()
            )));
        }
    };
    file.write_all(json.as_bytes())
        .and_then(|_| file.sync_all())
        .map_err(|error| Error::io(format!("cannot write {}: {error}", out.display())))?;
    Ok((
        vec![format!(
            "exported held draft {key} to {} as an unsigned draft; review it and commit it, then \
             the two-person model-pack publish signs it",
            out.display()
        )],
        0,
    ))
}

/// Run one `qip reflex-package` step with the process environment available
/// to `export-draft`: that one step reads the configured store so it can move
/// a draft out of `REFLEX_PACKAGE_DRAFTS_NAMESPACE`; the signing steps read
/// only the files named on the command line.
pub fn run_with_lookup(
    arguments: &[String],
    now: Timestamp,
    lookup: &dyn Fn(&str) -> Option<String>,
) -> Result<(Vec<String>, u8)> {
    if arguments.first().map(String::as_str) == Some("export-draft") {
        return export_draft(arguments, lookup);
    }
    run(arguments, now)
}

/// Run one `qip reflex-package` step: the lines to print and the exit code.
pub fn run(arguments: &[String], now: Timestamp) -> Result<(Vec<String>, u8)> {
    let step = arguments.first().map(String::as_str).unwrap_or("");
    let path = || {
        arguments
            .get(1)
            .map(String::as_str)
            .ok_or_else(|| Error::invalid(format!("qip reflex-package {step} <file.json> ...")))
    };
    match step {
        "signing-message" => {
            let draft = ReflexPackageDraft::decode(&read(path()?)?)?;
            let hex = signing_message_hex(
                &draft,
                required(arguments, "--key-version")?,
                &publication(arguments)?,
            )?;
            Ok((vec![hex], 0))
        }
        "attach-signature" => {
            let draft = ReflexPackageDraft::decode(&read(path()?)?)?;
            let der = qip_core::hash::from_hex(required(arguments, "--der")?.trim()).ok_or_else(
                || Error::invalid("--der is not hex; pass the DER signature KMS returned"),
            )?;
            let signature =
                ArtefactSignature::new(required(arguments, "--key-version")?, der)?.encode();
            let published = draft.publish(publication(arguments)?, signature)?;
            let json = serde_json::to_string_pretty(&published)
                .map_err(|error| Error::invalid(format!("the published package: {error}")))?;
            Ok((vec![json], 0))
        }
        "verify" => {
            let bytes = read(path()?)?;
            let bundle = required(arguments, "--trust-bundle")?;
            let verifier =
                qip_transport::trust::BundleVerifier::from_file(std::path::Path::new(bundle))?;
            let now = match flag(arguments, "--now") {
                Some(text) => time(text, "--now")?,
                None => now,
            };
            match PublishedReflexPackage::load(&bytes, &verifier, now) {
                Ok(loaded) => Ok((
                    vec![format!(
                        "reflex package {}: verified; it loads",
                        loaded.package().package_id
                    )],
                    0,
                )),
                Err(error) => Ok((
                    vec![format!("reflex package: refused, {}", error.message())],
                    INVALID,
                )),
            }
        }
        other => Err(Error::invalid(format!(
            "qip reflex-package has no step {other:?}; the steps are signing-message, \
             attach-signature and verify"
        ))),
    }
}
