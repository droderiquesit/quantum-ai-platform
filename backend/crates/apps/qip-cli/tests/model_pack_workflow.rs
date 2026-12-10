//! `qip model-pack` accepts the calls `.github/workflows/model-pack-publish.yml`
//! makes (R12-CICD-8032).
//!
//! The workflow is a protected path and was written before the verbs existed,
//! so its flags (`--pack`, `--author`, `--approver`, `--approved-at`, `--out`,
//! `--signature-der`) were never checked against the CLI that has to take
//! them. The first run of the workflow would have found out. This test reads
//! the workflow's own `qip model-pack` lines, so a flag renamed on either
//! side fails here rather than in a protected-environment run that needs two
//! people to dispatch.

#![allow(clippy::panic_in_result_fn)]

use qip_cli::model_pack;
use qip_contracts::policy::ModelPack;
use qip_contracts::trust::{ArtefactClass, ArtefactSigner, Publication, TrustBundle, TrustedKey};
use qip_core::Timestamp;
use qip_core::error::{Error, Result};
use qip_transport::trust::LocalSigner;
use std::collections::BTreeSet;
use std::path::PathBuf;

const NOW: Timestamp = Timestamp::from_secs(1_800_000_000);
const KEY_VERSION: &str = "local/model-pack/1";

fn io<T>(result: std::io::Result<T>) -> Result<T> {
    result.map_err(|error| Error::io(error.to_string()))
}

fn scratch() -> Result<PathBuf> {
    let dir = std::env::temp_dir().join(format!("qip-model-pack-wf-{}", std::process::id()));
    io(std::fs::create_dir_all(&dir))?;
    Ok(dir)
}

/// Every `qip model-pack <step> ...` command in the workflow, continuation
/// lines joined, as `(step, tokens after the step)`.
fn workflow_calls() -> Result<Vec<(String, Vec<String>)>> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../../.github/workflows/model-pack-publish.yml");
    let text = io(std::fs::read_to_string(&path))?;
    let mut calls = Vec::new();
    let mut current: Option<String> = None;
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(joined) = current.as_mut() {
            joined.push(' ');
            joined.push_str(trimmed.trim_end_matches('\\'));
            if !trimmed.ends_with('\\') {
                calls.push(current.take().unwrap_or_default());
            }
        } else if trimmed.starts_with("./target/release/qip model-pack ") {
            if trimmed.ends_with('\\') {
                current = Some(trimmed.trim_end_matches('\\').to_string());
            } else {
                calls.push(trimmed.to_string());
            }
        }
    }
    Ok(calls
        .into_iter()
        .map(|call| {
            let mut tokens = call.split_whitespace().skip(2).map(str::to_string);
            let step = tokens.next().unwrap_or_default();
            (step, tokens.collect())
        })
        .collect())
}

/// What the workflow's shell would expand each token to. A variable this
/// table does not know panics, so a new one cannot be silently passed on as
/// literal text.
fn expand(token: &str, dir: &std::path::Path, pack: &str, bundle: &str) -> String {
    let token = token.trim_matches('"');
    let runner = dir.to_string_lossy();
    let value = match token {
        "../${PACK}" => pack.to_string(),
        "../${BUNDLE}" => bundle.to_string(),
        "$AUTHOR" => "author@example.com".to_string(),
        "$APPROVER" => "approver@example.com".to_string(),
        "$APPROVED_AT" => "2026-12-05T10:00:00Z".to_string(),
        "$KEY_VERSION" => KEY_VERSION.to_string(),
        other => other.replace("${RUNNER_TEMP}", &runner),
    };
    assert!(
        !value.contains('$'),
        "the workflow passes {token}, which this test does not know how to expand"
    );
    value
}

#[test]
fn the_publish_workflows_own_model_pack_calls_sign_and_verify_a_pack() -> Result<()> {
    let dir = scratch()?;
    let signer = LocalSigner::generate(ArtefactClass::ModelPack, KEY_VERSION)?;
    let bundle = TrustBundle::new(
        vec![TrustedKey {
            class: ArtefactClass::ModelPack,
            key_version: KEY_VERSION.to_string(),
            public_key: signer.public_key_hex(),
            not_after: Timestamp::from_secs(4_000_000_000),
        }],
        BTreeSet::new(),
    )?;
    let bundle_path = dir.join("bundle.json");
    io(std::fs::write(
        &bundle_path,
        serde_json::to_string(&bundle).map_err(|error| Error::invalid(error.to_string()))?,
    ))?;
    // The reviewed draft carries no real publication: the run fills it.
    let draft = ModelPack {
        artifact_digest: "ab".repeat(32),
        signature: "unsigned".to_string(),
        features: vec!["mid".to_string()],
        calibration: 0.8,
        allowed_universes: ["ACME".to_string()].into_iter().collect(),
        budget_microseconds: 500,
        expires_at: 1_900_000_000,
        rollback_parent: String::new(),
        publication: Publication {
            author: "placeholder".to_string(),
            approver: "placeholder-two".to_string(),
            approved_at: Timestamp::from_secs(1),
        },
        provenance: None,
        inline_model: None,
    };
    let pack_path = dir.join("draft.json");
    io(std::fs::write(
        &pack_path,
        serde_json::to_string(&draft).map_err(|error| Error::invalid(error.to_string()))?,
    ))?;
    let pack = pack_path.to_string_lossy().to_string();
    let bundle_arg = bundle_path.to_string_lossy().to_string();

    let calls = workflow_calls()?;
    let steps: Vec<&str> = calls.iter().map(|(step, _)| step.as_str()).collect();
    // The premise: all three steps are in the workflow, in this order. A
    // parser that found none would pass every assertion below by running none.
    assert_eq!(
        steps,
        ["signing-message", "attach-signature", "verify"],
        "the workflow's model-pack calls were not found as expected"
    );

    let mut verdict = None;
    for (step, tokens) in &calls {
        let mut arguments = vec![step.clone()];
        arguments.extend(tokens.iter().map(|t| expand(t, &dir, &pack, &bundle_arg)));
        let (lines, code) = model_pack::run(&arguments, NOW)?;
        assert_eq!(code, 0, "{step} with the workflow's flags: {lines:?}");
        if step == "signing-message" {
            // The workflow's next step signs this file, as KMS would.
            let message = io(std::fs::read(dir.join("signing-message.bin")))?;
            assert!(!message.is_empty(), "--out wrote an empty signing message");
            io(std::fs::write(
                dir.join("signature.der"),
                signer.sign_message(&message)?,
            ))?;
        }
        if step == "verify" {
            verdict = Some(lines);
        }
    }
    let verdict = verdict.ok_or_else(|| Error::invalid("verify never ran"))?;
    assert!(verdict[0].contains("verified"), "{verdict:?}");

    // What the run filled in is what was signed: the pack carries the two
    // names the workflow passed, not the draft's placeholders.
    let signed: ModelPack =
        serde_json::from_str(&io(std::fs::read_to_string(dir.join("signed-pack.json")))?)
            .map_err(|error| Error::invalid(error.to_string()))?;
    assert_eq!(signed.publication.author, "author@example.com");
    assert_eq!(signed.publication.approver, "approver@example.com");

    // A signing-message built for other names signs different bytes, so a
    // signature obtained for them does not verify this pack.
    let other = dir.join("other.bin");
    let other_arg = other.to_string_lossy().to_string();
    let (_, code) = model_pack::run(
        &[
            "signing-message".to_string(),
            "--pack".to_string(),
            pack.clone(),
            "--author".to_string(),
            "someone@example.com".to_string(),
            "--approver".to_string(),
            "approver@example.com".to_string(),
            "--approved-at".to_string(),
            "2026-12-05T10:00:00Z".to_string(),
            "--key-version".to_string(),
            KEY_VERSION.to_string(),
            "--out".to_string(),
            other_arg,
        ],
        NOW,
    )?;
    assert_eq!(code, 0);
    assert_ne!(
        io(std::fs::read(&other))?,
        io(std::fs::read(dir.join("signing-message.bin")))?,
        "the author is not in the signed bytes"
    );
    Ok(())
}

#[test]
fn a_publication_naming_one_person_twice_or_fewer_than_three_flags_is_refused() -> Result<()> {
    let dir = scratch()?;
    let pack = dir.join("draft2.json");
    let base = ModelPack {
        artifact_digest: "cd".repeat(32),
        signature: "unsigned".to_string(),
        features: vec!["mid".to_string()],
        calibration: 0.8,
        allowed_universes: ["ACME".to_string()].into_iter().collect(),
        budget_microseconds: 500,
        expires_at: 1_900_000_000,
        rollback_parent: String::new(),
        publication: Publication {
            author: "a".to_string(),
            approver: "b".to_string(),
            approved_at: Timestamp::from_secs(1),
        },
        provenance: None,
        inline_model: None,
    };
    io(std::fs::write(
        &pack,
        serde_json::to_string(&base).map_err(|error| Error::invalid(error.to_string()))?,
    ))?;
    let call = |extra: &[&str]| {
        let mut arguments: Vec<String> = [
            "signing-message",
            "--pack",
            &pack.to_string_lossy(),
            "--key-version",
            KEY_VERSION,
        ]
        .iter()
        .map(|s| (*s).to_string())
        .collect();
        arguments.extend(extra.iter().map(|s| (*s).to_string()));
        model_pack::run(&arguments, NOW)
    };
    // The premise: the same call with a valid pair succeeds.
    let (_, code) = call(&[
        "--author",
        "x@example.com",
        "--approver",
        "y@example.com",
        "--approved-at",
        "2026-12-05T10:00:00Z",
    ])?;
    assert_eq!(code, 0);
    // One person in both roles (case-folded, as `Publication::validate` does).
    assert!(
        call(&[
            "--author",
            "x@example.com",
            "--approver",
            "X@Example.com",
            "--approved-at",
            "2026-12-05T10:00:00Z",
        ])
        .is_err()
    );
    // Two of three flags.
    assert!(call(&["--author", "x@example.com", "--approver", "y@example.com"]).is_err());
    Ok(())
}
