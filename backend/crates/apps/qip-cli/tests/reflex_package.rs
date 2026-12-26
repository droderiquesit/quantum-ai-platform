//! `qip reflex-package` (ADR 0535, R12-REASON-7203): the publish steps a
//! reflex package draft goes through, driven as the workflow drives them.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic_in_result_fn)] // a panic is the failure report

use qip_cli::reflex_package::{self, INVALID};
use qip_contracts::policy::DistilledModelContract;
use qip_contracts::reflex_package::{
    Condition, ReflexPackage, ReflexPackageDraft, ReflexPackageFields, ReflexRule,
};
use qip_contracts::trust::{
    ArtefactClass, ArtefactSigner, Publication, TrustBundle, TrustedKey, sign_artefact,
};
use qip_core::Timestamp;
use qip_storage::StorageSettings;
use qip_storage::settings::{ROOT_VARIABLE, TARGET_VARIABLE};
use qip_transport::trust::LocalSigner;
use std::collections::BTreeSet;
use std::path::PathBuf;

const NOW: Timestamp = Timestamp::from_secs(1_800_000_000);
const KEY_VERSION: &str = "local/model-pack/1";

fn draft() -> ReflexPackageDraft {
    let package = ReflexPackage::new(ReflexPackageFields {
        schema_version: 1,
        package_id: "fill-bias-XSIM".to_string(),
        discovery_id: "fill-bias-XSIM".to_string(),
        derivation_id: "derivation-1".to_string(),
        issued_at: Timestamp::from_secs(1_799_000_000),
        expires_at: Timestamp::from_secs(1_900_000_000),
        rules: vec![ReflexRule {
            id: "fill-bias@XSIM".to_string(),
            when: vec![Condition::Equals {
                input: "venue".to_string(),
                value: "XSIM".to_string(),
            }],
            output: "twin_entry_bps".to_string(),
            add_bps: -40,
        }],
        bounds: DistilledModelContract {
            name: "fill-bias-XSIM".to_string(),
            memory_bytes: 1024,
            latency_micros: 10,
            reflex_compatible: true,
            worst_case_cost: 2,
        },
    })
    .unwrap();
    ReflexPackageDraft::new(package).unwrap()
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("qip-reflex-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn args(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|part| (*part).to_string()).collect()
}

/// The deep brain holds no signer, so these verbs are the only path from a
/// draft to a package a cell loads. A package attached under the
/// publication its message was printed for verifies; one attached under a
/// different approver than was signed does not, because the publication is
/// inside the signed bytes; and a one-person publication is refused before
/// a message is printed for anybody to sign.
///
/// Mutation, verified: drop `publication.validate()` in
/// `reflex_package::publication` — the one-person message is printed and
/// the last assertion fails.
#[test]
fn a_reflex_package_verifies_only_under_the_two_person_publication_its_signature_covers() {
    let dir = scratch("two-person");
    let signer = LocalSigner::generate(ArtefactClass::ModelPack, KEY_VERSION).unwrap();
    let bundle = TrustBundle::new(
        vec![TrustedKey {
            class: ArtefactClass::ModelPack,
            key_version: KEY_VERSION.to_string(),
            public_key: signer.public_key_hex(),
            not_after: Timestamp::from_secs(4_000_000_000),
        }],
        BTreeSet::new(),
    )
    .unwrap();
    let bundle_path = dir.join("bundle.json");
    std::fs::write(&bundle_path, serde_json::to_string(&bundle).unwrap()).unwrap();
    let draft_path = dir.join("draft.json");
    std::fs::write(&draft_path, draft().encode().unwrap()).unwrap();
    let draft_arg = draft_path.to_string_lossy().to_string();
    let bundle_arg = bundle_path.to_string_lossy().to_string();
    let who = |approver: &str| {
        vec![
            "--key-version".to_string(),
            KEY_VERSION.to_string(),
            "--author".to_string(),
            "author-login".to_string(),
            "--approver".to_string(),
            approver.to_string(),
            "--approved-at".to_string(),
            "2027-01-15T00:00:00Z".to_string(),
        ]
    };

    let mut step = args(&["signing-message", &draft_arg]);
    step.extend(who("approver-login"));
    let (lines, code) = reflex_package::run(&step, NOW).unwrap();
    assert_eq!(code, 0);
    let der = signer
        .sign_message(&qip_core::hash::from_hex(&lines[0]).unwrap())
        .unwrap();
    let attach = |approver: &str| {
        let mut step = args(&["attach-signature", &draft_arg]);
        step.extend(who(approver));
        step.extend(args(&["--der", &qip_core::hash::to_hex(&der)]));
        reflex_package::run(&step, NOW)
    };
    let verify = |name: &str, text: &str| {
        let path = dir.join(name);
        std::fs::write(&path, text).unwrap();
        reflex_package::run(
            &args(&[
                "verify",
                &path.to_string_lossy(),
                "--trust-bundle",
                &bundle_arg,
            ]),
            NOW,
        )
        .unwrap()
    };

    let (lines, code) = attach("approver-login").unwrap();
    assert_eq!(code, 0);
    let (verdict, code) = verify("published.json", &lines[0]);
    assert_eq!(code, 0, "premise: the signed package verifies: {verdict:?}");
    assert!(verdict[0].contains("verified; it loads"), "{verdict:?}");

    let (lines, code) = attach("someone-else").unwrap();
    assert_eq!(code, 0, "attaching is not verifying");
    let (verdict, code) = verify("moved.json", &lines[0]);
    assert_eq!(
        code, INVALID,
        "a re-attributed package verified: {verdict:?}"
    );

    let mut alone = args(&["signing-message", &draft_arg]);
    alone.extend(who("Author-Login"));
    assert!(reflex_package::run(&alone, NOW).is_err());
}

/// The draft export step (R12-REASON-7203 (b)): a held draft in
/// `REFLEX_PACKAGE_DRAFTS_NAMESPACE` becomes the unsigned file at
/// `data/reflex-packages/<name>.json` the two-person publish reads, and a
/// person commits it. The verb refuses a path outside the reviewed folder, a
/// name the workflow would not accept, an existing file and an object that
/// is not a draft.
///
/// Mutation: open the out file without `create_new(true)` — the overwrite
/// refusal fails; skip `ReflexPackageDraft::decode` — the published package
/// stored under the draft key is exported and its refusal fails.
#[test]
fn export_draft_moves_a_held_draft_to_the_reviewed_path_and_refuses_to_overwrite() {
    let dir = scratch("export");
    let store_root = dir.join("store");
    std::fs::create_dir_all(&store_root).unwrap();
    let settings =
        StorageSettings::from_values(Some("file"), Some(&store_root.display().to_string()))
            .unwrap();
    let drafts = settings
        .blobs(qip_storage::classes::REFLEX_PACKAGE_DRAFTS_NAMESPACE)
        .unwrap();
    drafts
        .put("fill-bias-XSIM.json", draft().encode().unwrap())
        .unwrap();
    let lookup = |name: &str| match name {
        TARGET_VARIABLE => Some("file".to_string()),
        ROOT_VARIABLE => Some(store_root.display().to_string()),
        _ => None,
    };
    let out = dir.join("data/reflex-packages/gap-fill.json");
    let out_arg = out.to_string_lossy().to_string();
    let (lines, code) = reflex_package::run_with_lookup(
        &args(&["export-draft", "fill-bias-XSIM", "--out", &out_arg]),
        NOW,
        &lookup,
    )
    .unwrap();
    assert_eq!(code, 0, "{lines:?}");
    assert!(
        lines[0].contains("gap-fill.json") && lines[0].contains("unsigned draft"),
        "{lines:?}"
    );
    let written = std::fs::read_to_string(&out).unwrap();
    let exported = ReflexPackageDraft::decode(written.as_bytes()).unwrap();
    assert_eq!(exported.package.package_id, "fill-bias-XSIM");
    assert_eq!(exported, draft());

    // Existing reviewed file: refused, and left byte-for-byte as it was.
    let error = reflex_package::run_with_lookup(
        &args(&["export-draft", "fill-bias-XSIM", "--out", &out_arg]),
        NOW,
        &lookup,
    )
    .expect_err("a second export must not replace a reviewed file");
    assert!(
        error.message().contains("already exists"),
        "{}",
        error.message()
    );
    assert_eq!(std::fs::read_to_string(&out).unwrap(), written);

    // A path outside data/reflex-packages and a name the workflow refuses.
    for bad in [
        dir.join("data/model-packs/gap-fill.json"),
        dir.join("data/reflex-packages/Gap_Fill.json"),
    ] {
        let bad_arg = bad.to_string_lossy().to_string();
        assert!(
            reflex_package::run_with_lookup(
                &args(&["export-draft", "fill-bias-XSIM", "--out", &bad_arg]),
                NOW,
                &lookup,
            )
            .is_err(),
            "{bad_arg} must be refused"
        );
        assert!(!bad.exists(), "{bad_arg} was written after a refusal");
    }

    // A published package under a draft key is not a draft and is refused.
    let signer = LocalSigner::generate(ArtefactClass::ModelPack, KEY_VERSION).unwrap();
    let publication = Publication {
        author: "author-login".to_string(),
        approver: "approver-login".to_string(),
        approved_at: Timestamp::from_secs(1_799_000_000),
    };
    let signature = sign_artefact(
        &signer,
        ArtefactClass::ModelPack,
        &draft().signing_canonical(&publication),
    )
    .unwrap();
    let published = draft()
        .publish(publication, signature)
        .unwrap()
        .encode()
        .unwrap();
    drafts
        .put("published-under-draft-key.json", published)
        .unwrap();
    let wrong_out = dir.join("data/reflex-packages/wrong.json");
    let wrong_arg = wrong_out.to_string_lossy().to_string();
    assert!(
        reflex_package::run_with_lookup(
            &args(&[
                "export-draft",
                "published-under-draft-key",
                "--out",
                &wrong_arg
            ]),
            NOW,
            &lookup,
        )
        .is_err(),
        "a published package was exported as a draft"
    );
    assert!(!wrong_out.exists());

    // A key that is a path, and a draft that does not exist.
    for (id, msg) in [
        ("../../escape", "letters, digits"),
        ("absent", "no draft absent.json"),
    ] {
        let error = reflex_package::run_with_lookup(
            &args(&["export-draft", id, "--out", &out_arg]),
            NOW,
            &lookup,
        )
        .expect_err("a bad key or missing draft must be refused");
        assert!(error.message().contains(msg), "{id}: {}", error.message());
    }
}
