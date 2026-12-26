//! R13-MODEL-11035: frontier-to-reflex distillation emits signed, attested,
//! independently evaluated bounded packages, and the reflex path refuses an
//! unsigned package.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use qip_core::Timestamp;
use qip_frontier_ai::distillation::{
    BoundedLimits, DiscoveryKind, DistilledContent, DistilledPackage, IndependentEvaluation,
    PackageArtifact, ReflexRuntime, sign_package,
};

fn start() -> Timestamp {
    Timestamp::from_secs(1_800_000_000)
}

fn package(evaluation_passed: bool) -> DistilledPackage {
    DistilledPackage {
        package_id: "distilled-spread-reflex".into(),
        version: "1.0.0".into(),
        source_discovery_id: "slow-lane-discovery-42".into(),
        kind: DiscoveryKind::ReflexModel,
        limits: BoundedLimits {
            max_runtime_ms: 5,
            max_memory_bytes: 65_536,
            max_inputs: 2,
        },
        content: DistilledContent::ReflexLinear {
            features: vec!["spread_bps".into(), "inventory_ratio".into()],
            weights: vec![2, -1],
            threshold: 5,
        },
        evaluation: IndependentEvaluation {
            evaluator: "independent-evaluation-desk".into(),
            passed: evaluation_passed,
            score: 0.81,
            evaluated_at: start(),
            summary: "matched the frontier rule on held-out shadow sessions".into(),
        },
    }
}

fn key() -> &'static [u8] {
    b"distillation-signing-key-1"
}

#[test]
fn a_signed_distilled_package_carries_a_signature_and_an_evaluation_record() {
    let signed = sign_package(package(true), key(), "cognitive-compiler", start())
        .expect("a passing package can be signed");
    let signature = signed
        .signature_hex
        .as_ref()
        .expect("a signed package carries a signature");
    assert_eq!(signature.len(), 64, "HMAC-SHA-256 hex is 64 characters");
    let attestation = signed
        .attestation
        .as_ref()
        .expect("a signed package carries an attestation");
    assert_eq!(attestation.digest_hex.len(), 64);
    assert_eq!(attestation.signer, "cognitive-compiler");
    assert!(signed.package.evaluation.passed);
    assert_eq!(
        signed.package.evaluation.evaluator,
        "independent-evaluation-desk"
    );
    assert!(
        !signed.package.evaluation.summary.is_empty(),
        "the evaluation record must say what was measured"
    );

    let runtime = ReflexRuntime::new();
    let program = runtime
        .load(&signed, key())
        .expect("a signed, evaluated package loads on the reflex path");
    assert_eq!(program.package_id, "distilled-spread-reflex");
    assert_eq!(program.version, "1.0.0");
    assert!(
        program.evaluate(&[3, 0]).expect("within limits"),
        "score 6 meets threshold 5"
    );
    assert!(
        !program.evaluate(&[2, 0]).expect("within limits"),
        "score 4 is below threshold 5"
    );
    assert!(
        program.evaluate(&[1, 0, 0]).is_err(),
        "more inputs than the package limit is refused"
    );
}

#[test]
fn the_reflex_path_refuses_an_unsigned_package() {
    let unsigned = PackageArtifact {
        package: package(true),
        attestation: None,
        signature_hex: None,
    };
    let runtime = ReflexRuntime::new();
    let error = runtime
        .load(&unsigned, key())
        .expect_err("an unsigned package must be refused");
    assert!(
        error.to_string().contains("unsigned"),
        "the refusal must name the missing signature: {error}"
    );

    let signed =
        sign_package(package(true), key(), "cognitive-compiler", start()).expect("signing works");
    let missing_signature = PackageArtifact {
        package: signed.package.clone(),
        attestation: signed.attestation.clone(),
        signature_hex: None,
    };
    let error = runtime
        .load(&missing_signature, key())
        .expect_err("an attestation without a signature is still unsigned");
    assert!(error.to_string().contains("unsigned"));
}

#[test]
fn the_reflex_path_refuses_a_tampered_or_wrongly_signed_package() {
    let signed =
        sign_package(package(true), key(), "cognitive-compiler", start()).expect("signing works");
    let runtime = ReflexRuntime::new();

    let mut tampered = signed.clone();
    tampered.package.content = DistilledContent::ReflexLinear {
        features: vec!["spread_bps".into(), "inventory_ratio".into()],
        weights: vec![99, -1],
        threshold: 5,
    };
    let error = runtime
        .load(&tampered, key())
        .expect_err("content changed after attestation must be refused");
    assert!(
        error.to_string().contains("digest"),
        "the refusal must name the attestation digest: {error}"
    );

    let error = runtime
        .load(&signed, b"a-different-signing-key")
        .expect_err("a package signed with another key must be refused");
    assert!(
        error.to_string().contains("signature does not verify"),
        "the refusal must name the signature: {error}"
    );
    runtime
        .load(&signed, key())
        .expect("premise: the untampered package with the right key verifies");
}

#[test]
fn a_package_without_a_passing_independent_evaluation_cannot_be_signed() {
    let error = sign_package(package(false), key(), "cognitive-compiler", start())
        .expect_err("a package that failed independent evaluation cannot be signed");
    assert!(
        error.to_string().contains("independent evaluation"),
        "the refusal must name the evaluation gate: {error}"
    );

    let signed = sign_package(package(true), key(), "cognitive-compiler", start())
        .expect("premise: a passing package signs");
    let mut failed_after_signing = signed.clone();
    failed_after_signing.package.evaluation.passed = false;
    let error = ReflexRuntime::new()
        .load(&failed_after_signing, key())
        .expect_err("a package whose evaluation did not pass cannot enter the reflex path");
    assert!(
        error.to_string().contains("independent evaluation"),
        "the refusal must name the evaluation gate: {error}"
    );
}
