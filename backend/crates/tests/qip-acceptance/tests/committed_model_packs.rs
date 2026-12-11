//! R12-MODEL-10084 (decision 33.297): every model pack committed under
//! `data/model-packs/` parses under `qip model-pack`.
//!
//! No agent authors a pack. The first one is written by the ADR 0110
//! model-pack author and committed by reviewed pull request at the release
//! step, and `model-pack-publish.yml` then signs it by path. A pack that does
//! not parse would fail that run after two people had approved it, at the
//! signing step; this refuses it in CI, at the pull request that adds it.
//!
//! The check is the publish workflow's own first call,
//! `qip model-pack signing-message --pack <path> --key-version <v>`, run
//! through `qip_cli::model_pack::run`, so it reads the file exactly as the
//! workflow will. No pack is committed today; the premises prove the check
//! admits a well-formed pack and refuses a malformed one.

#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_acceptance::repository_root;
use qip_contracts::policy::ModelPack;
use qip_contracts::trust::Publication;
use qip_core::Timestamp;
use std::path::Path;

const NOW: Timestamp = Timestamp::from_secs(1_800_000_000);
const KEY_VERSION: &str =
    "projects/p/locations/r/keyRings/k/cryptoKeys/qip-dev-model-pack/cryptoKeyVersions/1";

/// Whether `qip model-pack signing-message` reads the pack at `path`, or why not.
fn parses(path: &Path) -> Result<(), String> {
    let arguments: Vec<String> = [
        "signing-message",
        "--pack",
        &path.display().to_string(),
        "--key-version",
        KEY_VERSION,
    ]
    .iter()
    .map(|part| (*part).to_string())
    .collect();
    match qip_cli::model_pack::run(&arguments, NOW) {
        Ok((_, 0)) => Ok(()),
        Ok((lines, code)) => Err(format!("exit {code}: {lines:?}")),
        Err(error) => Err(error.message().to_string()),
    }
}

fn scratch(name: &str, text: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("qip-committed-packs-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch dir");
    let path = dir.join(name);
    std::fs::write(&path, text).expect("write the fixture");
    path
}

#[test]
fn every_committed_model_pack_parses_under_qip_model_pack() {
    // Premise, admitting: a well-formed unsigned pack, as the author commits
    // one, parses.
    let draft = ModelPack {
        artifact_digest: "ab".repeat(32),
        signature: "unsigned".to_string(),
        features: vec!["mid".to_string(), "spread".to_string()],
        calibration: 0.8,
        allowed_universes: ["ACME".to_string()].into_iter().collect(),
        budget_microseconds: 500,
        expires_at: 1_900_000_000,
        rollback_parent: String::new(),
        publication: Publication {
            author: "author@example.com".to_string(),
            approver: "approver@example.com".to_string(),
            approved_at: Timestamp::from_secs(1_799_000_000),
        },
        provenance: None,
        inline_model: None,
    };
    let good = scratch("good.json", &serde_json::to_string(&draft).expect("json"));
    assert_eq!(parses(&good), Ok(()), "premise: a well-formed pack parses");

    // Premise, refusing: a malformed one does not, for each of three ways.
    for (name, text) in [
        ("not-json.json", "{ this is not json"),
        ("empty-object.json", "{}"),
        (
            "wrong-type.json",
            &serde_json::to_string(&draft).expect("json").replace(
                "\"budget_microseconds\":500",
                "\"budget_microseconds\":\"500\"",
            ),
        ),
    ] {
        assert!(
            parses(&scratch(name, text)).is_err(),
            "premise: the malformed fixture {name} parsed"
        );
    }

    // The committed packs, however many there are.
    let dir = repository_root().join("data/model-packs");
    let mut checked = 0usize;
    if dir.is_dir() {
        for entry in std::fs::read_dir(&dir).expect("read data/model-packs") {
            let path = entry.expect("an entry").path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            if let Err(why) = parses(&path) {
                panic!(
                    "{} does not parse under qip model-pack, so model-pack-publish.yml would \
                     fail at signing after two people approved it: {why}",
                    path.display()
                );
            }
            checked += 1;
        }
    }
    println!("committed model packs checked: {checked}");
}
