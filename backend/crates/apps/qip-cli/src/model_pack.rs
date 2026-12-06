//! `qip model-pack`: the three steps the publish workflow takes to turn an
//! unsigned draft into a release pack, and the check that decides whether a
//! pack loads (R12-CONTRACT-7064, ADR 0110, ADR 0149).
//!
//! The signing key is a Cloud KMS key the workflow's identity calls; this
//! process never holds it. So signing is split where the key sits:
//!
//! - `signing-message <pack.json> --key-version <name>` prints, as hex, the
//!   exact bytes [`qip_contracts::trust::signing_message`] builds for the
//!   pack under that key version — the message KMS `asymmetricSign` signs;
//! - `attach-signature <pack.json> --key-version <name> --der <hex>` prints
//!   the pack with the DER signature KMS returned attached in the text form
//!   [`qip_contracts::trust::ArtefactSignature`] encodes;
//! - `verify <pack.json> --trust-bundle <path> [--now <rfc3339>]` runs
//!   [`ModelPack::verify`] — shape, two-person publication, expiry and the
//!   signature under a `model-pack` key the bundle trusts — and exits
//!   [`INVALID`] when any arm refuses.
//!
//! Each step is a function returning what it printed and the exit code, so
//! a test asserts on the same values the workflow reads. Nothing here can
//! widen a pack: `attach-signature` changes only the `signature` field, and
//! a pack whose other bytes moved after the message was printed fails
//! `verify` because the signature covers them.

use qip_contracts::policy::ModelPack;
use qip_contracts::trust::{
    ArtefactClass, ArtefactSignature, ArtefactVerifier, Publication, signing_message,
};
use qip_core::Timestamp;
use qip_core::error::{Error, Result};

/// The exit code of a pack that does not verify: distinct from the refusal
/// to run at all (a missing flag, a file that is not a pack), for the reason
/// `qip replay` keeps its verdict code distinct.
pub const INVALID: u8 = 3;

/// The exact bytes KMS signs for `pack` under `key_version`.
pub fn signing_message_bytes(pack: &ModelPack, key_version: &str) -> Result<Vec<u8>> {
    // Checked through the signature type so the rules for a key-version
    // name live in one place, and a name KMS would reject is refused before
    // anybody signs a message attributed to it.
    ArtefactSignature::new(key_version, vec![0x30; 8])?;
    Ok(signing_message(
        ArtefactClass::ModelPack,
        key_version,
        &pack.signing_payload(),
    ))
}

/// The hex message KMS signs for `pack` under `key_version`.
pub fn signing_message_hex(pack: &ModelPack, key_version: &str) -> Result<String> {
    Ok(qip_core::hash::to_hex(&signing_message_bytes(
        pack,
        key_version,
    )?))
}

/// `pack` with the DER signature `der_hex` attached under `key_version`.
pub fn attach_signature(pack: ModelPack, key_version: &str, der_hex: &str) -> Result<ModelPack> {
    let der = qip_core::hash::from_hex(der_hex.trim())
        .ok_or_else(|| Error::invalid("--der is not hex; pass the DER signature KMS returned"))?;
    let signature = ArtefactSignature::new(key_version, der)?.encode();
    Ok(ModelPack { signature, ..pack })
}

/// Whether `pack` loads at `now` under `verifier`.
pub fn verify(pack: &ModelPack, verifier: &dyn ArtefactVerifier, now: Timestamp) -> Result<()> {
    pack.verify(verifier, now)
}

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

fn read_pack(path: &str) -> Result<ModelPack> {
    let text = std::fs::read_to_string(path)
        .map_err(|error| Error::io(format!("cannot read the model pack at {path}: {error}")))?;
    serde_json::from_str(&text)
        .map_err(|error| Error::invalid(format!("{path} is not a model pack: {error}")))
}

/// The pack path: `--pack <path>` as `model-pack-publish.yml` passes it, or
/// the first argument after the step when it is not a flag.
fn pack_path(arguments: &[String], step: &str) -> Result<String> {
    if let Some(path) = flag(arguments, "--pack") {
        return Ok(path.to_string());
    }
    match arguments.get(1) {
        Some(path) if !path.starts_with("--") => Ok(path.clone()),
        _ => Err(Error::invalid(format!(
            "qip model-pack {step} --pack <pack.json> ..."
        ))),
    }
}

/// Fill the pack's publication from `--author`, `--approver` and
/// `--approved-at`, as the workflow does after it has checked the approval.
/// All three or none: a record naming one person is a one-person publish, and
/// a pack whose publication came from the file alone keeps it. The result
/// goes through [`Publication::validate`], so the same person in both roles
/// is refused here rather than at `verify`.
fn with_publication(pack: ModelPack, arguments: &[String]) -> Result<ModelPack> {
    let author = flag(arguments, "--author");
    let approver = flag(arguments, "--approver");
    let approved_at = flag(arguments, "--approved-at");
    if author.is_none() && approver.is_none() && approved_at.is_none() {
        return Ok(pack);
    }
    let (Some(author), Some(approver), Some(approved_at)) = (author, approver, approved_at) else {
        return Err(Error::invalid(
            "--author, --approver and --approved-at come together; a publication naming \
             fewer is a one-person publish",
        ));
    };
    let approved_at = Timestamp::parse_rfc3339(approved_at).ok_or_else(|| {
        Error::invalid(format!(
            "--approved-at {approved_at} is not an RFC 3339 time"
        ))
    })?;
    let publication = Publication {
        author: author.to_string(),
        approver: approver.to_string(),
        approved_at,
    };
    publication.validate()?;
    Ok(ModelPack {
        publication,
        ..pack
    })
}

/// The DER signature as hex: `--signature-der <file>` holds the raw bytes
/// `gcloud kms asymmetric-sign` wrote; `--der <hex>` is the older form.
fn der_hex(arguments: &[String]) -> Result<String> {
    match (flag(arguments, "--signature-der"), flag(arguments, "--der")) {
        (Some(_), Some(_)) => Err(Error::invalid(
            "--signature-der and --der both given; pass the one signature",
        )),
        (Some(path), None) => {
            let bytes = std::fs::read(path).map_err(|error| {
                Error::io(format!("cannot read the signature at {path}: {error}"))
            })?;
            if bytes.is_empty() {
                return Err(Error::invalid(format!(
                    "the signature file {path} is empty"
                )));
            }
            Ok(qip_core::hash::to_hex(&bytes))
        }
        (None, Some(hex)) => Ok(hex.to_string()),
        (None, None) => Err(Error::invalid(
            "--signature-der <file> or --der <hex> is required",
        )),
    }
}

fn write_out(path: &str, bytes: &[u8]) -> Result<()> {
    std::fs::write(path, bytes).map_err(|error| Error::io(format!("cannot write {path}: {error}")))
}

/// Run one `qip model-pack` step: the lines to print and the exit code.
///
/// Two spellings are accepted. The older one passes the pack positionally
/// and prints. The workflow's passes `--pack`, fills the publication from
/// `--author`/`--approver`/`--approved-at`, and with `--out` writes the
/// result to a file instead of printing it, which is what lets the workflow
/// hand `signing-message`'s bytes to `gcloud kms asymmetric-sign` unchanged.
pub fn run(arguments: &[String], now: Timestamp) -> Result<(Vec<String>, u8)> {
    let step = arguments.first().map(String::as_str).unwrap_or("");
    match step {
        "signing-message" => {
            let pack = with_publication(read_pack(&pack_path(arguments, step)?)?, arguments)?;
            let key_version = required(arguments, "--key-version")?;
            if let Some(out) = flag(arguments, "--out") {
                let bytes = signing_message_bytes(&pack, key_version)?;
                write_out(out, &bytes)?;
                return Ok((
                    vec![format!(
                        "signing message: {} bytes written to {out}",
                        bytes.len()
                    )],
                    0,
                ));
            }
            Ok((vec![signing_message_hex(&pack, key_version)?], 0))
        }
        "attach-signature" => {
            let pack = with_publication(read_pack(&pack_path(arguments, step)?)?, arguments)?;
            let signed = attach_signature(
                pack,
                required(arguments, "--key-version")?,
                &der_hex(arguments)?,
            )?;
            let json = serde_json::to_string_pretty(&signed)
                .map_err(|error| Error::invalid(format!("the signed pack: {error}")))?;
            if let Some(out) = flag(arguments, "--out") {
                write_out(out, json.as_bytes())?;
                return Ok((vec![format!("signed pack written to {out}")], 0));
            }
            Ok((vec![json], 0))
        }
        "verify" => {
            let pack = read_pack(&pack_path(arguments, step)?)?;
            let bundle = required(arguments, "--trust-bundle")?;
            let verifier =
                qip_transport::trust::BundleVerifier::from_file(std::path::Path::new(bundle))?;
            let now = match flag(arguments, "--now") {
                Some(text) => Timestamp::parse_rfc3339(text).ok_or_else(|| {
                    Error::invalid(format!("--now {text} is not an RFC 3339 time"))
                })?,
                None => now,
            };
            match verify(&pack, &verifier, now) {
                Ok(()) => Ok((
                    vec![format!(
                        "model pack {}: verified; it loads",
                        pack.artifact_digest
                    )],
                    0,
                )),
                Err(error) => Ok((
                    vec![format!(
                        "model pack {}: refused, {}",
                        pack.artifact_digest,
                        error.message()
                    )],
                    INVALID,
                )),
            }
        }
        other => Err(Error::invalid(format!(
            "qip model-pack has no step {other:?}; the steps are signing-message, \
             attach-signature and verify"
        ))),
    }
}
