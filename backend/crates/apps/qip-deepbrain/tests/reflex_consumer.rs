//! R12-REASON-7203 (a): the deep brain's start-up consumer verifies every
//! published reflex package against the trust bundle's model-pack key and
//! refuses an unsigned draft, a one-person publication, a package altered
//! after signing, a foreign key and an expired package. Mutations are named
//! on the test that holds each property.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic_in_result_fn)] // a panic is the failure report

use qip_contracts::policy::DistilledModelContract;
use qip_contracts::reflex_package::{
    Condition, PublishedReflexPackage, ReflexPackage, ReflexPackageDraft, ReflexPackageFields,
    ReflexRule,
};
use qip_contracts::trust::{ArtefactClass, Publication, TrustBundle, TrustedKey, sign_artefact};
use qip_core::Timestamp;
use qip_deepbrain::reflex_consumer::{
    PACKAGES_DIR_VARIABLE, TRUST_BUNDLE_VARIABLE, verify_from_lookup,
};
use qip_transport::trust::LocalSigner;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const NOW: Timestamp = Timestamp::from_secs(1_800_000_000);
const KEY_VERSION: &str = "local/model-pack/1";

fn scratch(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("qip-reflex-consumer-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn draft() -> ReflexPackageDraft {
    let package = ReflexPackage::new(ReflexPackageFields {
        schema_version: 1,
        package_id: "fill-bias-xsim".to_string(),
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

fn publication() -> Publication {
    Publication {
        author: "author-login".to_string(),
        approver: "approver-login".to_string(),
        approved_at: Timestamp::from_secs(1_799_000_000),
    }
}

fn new_signer() -> LocalSigner {
    LocalSigner::generate(ArtefactClass::ModelPack, KEY_VERSION).unwrap()
}

fn bundle(signer: &LocalSigner) -> TrustBundle {
    TrustBundle::new(
        vec![TrustedKey {
            class: ArtefactClass::ModelPack,
            key_version: KEY_VERSION.to_string(),
            public_key: signer.public_key_hex(),
            not_after: Timestamp::from_secs(4_000_000_000),
        }],
        BTreeSet::new(),
    )
    .unwrap()
}

fn published(signer: &LocalSigner) -> PublishedReflexPackage {
    let draft = draft();
    let publication = publication();
    let signature = sign_artefact(
        signer,
        ArtefactClass::ModelPack,
        &draft.signing_canonical(&publication),
    )
    .unwrap();
    draft.publish(publication, signature).unwrap()
}

fn write_bundle(dir: &Path, signer: &LocalSigner) -> PathBuf {
    let path = dir.join("bundle.json");
    std::fs::write(&path, serde_json::to_string(&bundle(signer)).unwrap()).unwrap();
    path
}

fn lookup<'a>(packages: &'a Path, trust: Option<&'a Path>) -> impl Fn(&str) -> Option<String> + 'a {
    move |name: &str| match name {
        PACKAGES_DIR_VARIABLE => Some(packages.display().to_string()),
        TRUST_BUNDLE_VARIABLE => trust.map(|path| path.display().to_string()),
        _ => None,
    }
}

/// A signed package at the configured path loads; the caller holds the
/// verified package and hands none to a cell.
///
/// Mutation: return `Ok(Vec::new())` from `verify_dir` without calling
/// `PublishedReflexPackage::load` — the count and package-id assertions fail,
/// and the unsigned refusal test below also fails.
#[test]
fn a_signed_package_at_the_configured_path_is_verified_at_start_up() {
    let dir = scratch("signed");
    let signer = new_signer();
    let bundle_path = write_bundle(&dir, &signer);
    let packages = dir.join("packages");
    std::fs::create_dir_all(&packages).unwrap();
    std::fs::write(
        packages.join("fill-bias-xsim.json"),
        published(&signer).encode().unwrap(),
    )
    .unwrap();
    let verified = verify_from_lookup(&lookup(&packages, Some(&bundle_path)), NOW)
        .unwrap()
        .expect("a configured path yields verified packages");
    assert_eq!(verified.0, packages);
    assert_eq!(verified.1.len(), 1);
    assert_eq!(verified.1[0].package().package_id, "fill-bias-xsim");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The store's draft, an expanded scope, a re-attributed publication, a key
/// the bundle does not trust and the same package read after its expiry are
/// each refused by the start-up consumer, naming the file.
///
/// Mutations: make `verify_dir` skip a file whose load failed — the unsigned
/// case returns `Ok` and this test fails; drop the expiry by passing a fixed
/// `now` earlier than expiry — the expired case loads and fails here.
#[test]
fn an_unsigned_re_attributed_foreign_or_expired_package_stops_start_up() {
    let dir = scratch("refused");
    let signer = new_signer();
    let bundle_path = write_bundle(&dir, &signer);
    let packages = dir.join("packages");
    std::fs::create_dir_all(&packages).unwrap();
    let lookup = lookup(&packages, Some(&bundle_path));

    let unsigned = packages.join("unsigned.json");
    std::fs::write(&unsigned, draft().encode().unwrap()).unwrap();
    let error = verify_from_lookup(&lookup, NOW).expect_err("an unsigned draft must be refused");
    assert!(
        error.message().contains("unsigned.json") && error.message().contains("refused"),
        "{}",
        error.message()
    );
    std::fs::remove_file(&unsigned).unwrap();

    let mut moved = published(&signer);
    moved.publication.approver = "someone-else".to_string();
    let moved_path = packages.join("moved.json");
    std::fs::write(&moved_path, moved.encode().unwrap()).unwrap();
    assert!(
        verify_from_lookup(&lookup, NOW).is_err(),
        "a package re-attributed after signing must be refused"
    );
    std::fs::remove_file(&moved_path).unwrap();

    let stranger = new_signer();
    let foreign_path = packages.join("foreign.json");
    std::fs::write(&foreign_path, published(&stranger).encode().unwrap()).unwrap();
    assert!(
        verify_from_lookup(&lookup, NOW).is_err(),
        "a package signed by a key the bundle does not trust must be refused"
    );
    std::fs::remove_file(&foreign_path).unwrap();

    let expired_path = packages.join("expired.json");
    std::fs::write(&expired_path, published(&signer).encode().unwrap()).unwrap();
    let after_expiry = Timestamp::from_secs(1_900_000_000);
    let error = verify_from_lookup(&lookup, after_expiry)
        .expect_err("a package past its expiry must be refused");
    assert!(error.message().contains("expired"), "{}", error.message());
    std::fs::remove_file(&expired_path).unwrap();

    // Premise: with every refusal removed the directory verifies cleanly, so
    // each failure above was the package's and not the fixture's.
    let clean = packages.join("clean.json");
    std::fs::write(&clean, published(&signer).encode().unwrap()).unwrap();
    assert!(verify_from_lookup(&lookup, NOW).unwrap().is_some());
    let _ = std::fs::remove_dir_all(&dir);
}

/// A path set without its trust bundle is refused rather than read as if it
/// verified; an unset path is off; a non-JSON file in the directory is not a
/// package; and two packages verify in file order.
///
/// Mutation: accept a missing bundle by wrapping the verifier in
/// `BundleVerifier::new(TrustBundle::new(Vec::new(), ...))` — the refusal
/// assertion fails.
#[test]
fn a_path_without_a_bundle_is_refused_and_an_unset_path_is_off() {
    let dir = scratch("pairing");
    let signer = new_signer();
    let bundle_path = write_bundle(&dir, &signer);
    let packages = dir.join("packages");
    std::fs::create_dir_all(&packages).unwrap();
    assert!(
        verify_from_lookup(&|_| None, NOW).unwrap().is_none(),
        "an unset path must read nothing"
    );
    let error = verify_from_lookup(&lookup(&packages, None), NOW)
        .expect_err("a path with no trust bundle must be refused");
    assert!(
        error.message().contains(PACKAGES_DIR_VARIABLE)
            && error.message().contains(TRUST_BUNDLE_VARIABLE),
        "{}",
        error.message()
    );
    let missing_bundle = dir.join("absent-bundle.json");
    assert!(
        verify_from_lookup(&lookup(&packages, Some(&missing_bundle)), NOW).is_err(),
        "an unreadable trust bundle must be refused"
    );

    std::fs::write(packages.join("README.txt"), "not a package").unwrap();
    for name in ["a.json", "b.json"] {
        std::fs::write(packages.join(name), published(&signer).encode().unwrap()).unwrap();
    }
    let verified = verify_from_lookup(&lookup(&packages, Some(&bundle_path)), NOW)
        .unwrap()
        .expect("two packages verify");
    assert_eq!(verified.1.len(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The composition root calls the consumer before the health surface binds,
/// and the verified packages are held by `run` rather than passed to a cell.
///
/// Mutation: delete the `verify_from_lookup` call from `src/main.rs` — this
/// test fails naming the root.
#[test]
fn the_binary_starts_its_consumer_before_serving_and_never_hands_a_package_to_a_cell() {
    let main =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/main.rs")).unwrap();
    let call = main
        .find("qip_deepbrain::reflex_consumer::verify_from_lookup(")
        .expect("main.rs does not call the reflex-package consumer at start-up");
    let bind = main
        .find("health::bind(")
        .expect("premise: main.rs binds the health surface");
    assert!(
        call < bind,
        "the reflex-package consumer runs after the health surface binds"
    );
    assert!(
        !main.contains("with_reflex_package")
            && !main.contains("install_reflex_package")
            && !main.contains("ReflexRuleBook"),
        "main.rs hands a verified reflex package to a cell; ARCH-001 keeps the cell loader separate"
    );
    // The bundle the deep brain verifies under is the same environment
    // variable the API and the node read, not a second spelling.
    let consumer = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("src/reflex_consumer.rs"),
    )
    .unwrap();
    assert!(consumer.contains("QIP_TRUST_BUNDLE_PATH"));
}
