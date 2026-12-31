//! R12-FABRIC-7060: a manifest value is `sha256:` and sixty-four lowercase hex
//! digits over the model's canonical digest, one function computes it, and a
//! manifest of any other shape or past the bound is refused unread.

#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_contracts::policy::{MANIFEST_DIGEST_PREFIX, MAX_MANIFEST_BYTES, ModelManifest};
use qip_core::error::Result;
use std::collections::BTreeMap;

const CANONICAL: &str = "regime|linear|4607182418800017408|4611686018427387904";

fn one(name: &str, value: &str) -> ModelManifest {
    ModelManifest::unreleased(BTreeMap::from([(name.to_string(), value.to_string())]))
}

/// The digest has a fixed shape and is the SHA-256 of the canonical form: two
/// different canonical forms give two digests, the same one gives the same.
///
/// Mutations: hash the name with it (the pinned vector fails); drop the prefix
/// (the shape assertion fails); upper-case the hex (the shape assertion fails).
#[test]
fn a_manifest_digest_is_the_prefix_and_the_sha256_of_the_canonical_form() {
    let digest = ModelManifest::digest_of(CANONICAL);
    assert!(digest.starts_with(MANIFEST_DIGEST_PREFIX));
    assert_eq!(digest.len(), MANIFEST_DIGEST_PREFIX.len() + 64);
    assert!(ModelManifest::is_manifest_digest(&digest), "{digest}");
    // A vector computed outside this crate, so the function is not only checked
    // against itself: `printf %s '<canonical>' | sha256sum`.
    assert_eq!(
        digest, "sha256:ad536585198697d02a5ed641842dc33fb26102343eea1db924d4d43fa968e0fb",
        "the digest is not the SHA-256 of the canonical form"
    );
    assert_ne!(digest, ModelManifest::digest_of(&format!("{CANONICAL}|x")));
    assert_eq!(digest, ModelManifest::digest_of(CANONICAL));
}

/// Only the one shape passes.
///
/// Mutations: accept any length (the short case); accept upper-case hex (the
/// case case); accept a missing prefix (the bare-hex case).
#[test]
fn only_the_prefix_and_sixty_four_lowercase_hex_digits_is_a_manifest_digest() {
    let good = ModelManifest::digest_of(CANONICAL);
    let hex = good.trim_start_matches(MANIFEST_DIGEST_PREFIX).to_string();
    assert!(ModelManifest::is_manifest_digest(&good), "premise");
    for bad in [
        "sha256:aa".to_string(),
        format!("sha256:{}", hex.to_uppercase()),
        hex.clone(),
        format!("sha256:{hex}0"),
        format!("sha512:{hex}"),
        format!("sha256: {hex}"),
        CANONICAL.to_string(),
        String::new(),
    ] {
        assert!(!ModelManifest::is_manifest_digest(&bad), "{bad:?} passed");
        assert!(
            one("regime", &bad).check_shape().is_err(),
            "{bad:?} passed the shape check"
        );
    }
    assert!(one("regime", &good).check_shape().is_ok());
    assert!(
        one(" ", &good).check_shape().is_err(),
        "a blank model name passed"
    );
}

/// The size bound, read before the parse.
///
/// Mutations: drop the length check in `decode` (the unread refusal vanishes and
/// the oversized buffer is parsed); drop the size check in `check_shape` (the
/// many-models case passes).
#[test]
fn a_manifest_past_the_bound_is_refused_and_a_checked_decode_refuses_unread() -> Result<()> {
    let good = ModelManifest::digest_of(CANONICAL);
    let many: BTreeMap<String, String> = (0..2_000)
        .map(|n| (format!("model-number-{n:05}"), good.clone()))
        .collect();
    let big = ModelManifest::unreleased(many);
    let refusal = big
        .check_shape()
        .expect_err("a manifest past the bound passed");
    assert!(
        refusal.message().contains("-byte bound"),
        "{}",
        refusal.message()
    );

    let bytes = serde_json::to_vec(&big).unwrap();
    assert!(
        bytes.len() > MAX_MANIFEST_BYTES,
        "premise: the fixture is past the bound"
    );
    let refusal = ModelManifest::decode(&bytes).expect_err("an oversized buffer decoded");
    assert!(
        refusal.message().contains("refused unread"),
        "{}",
        refusal.message()
    );

    // Garbage inside the bound fails to decode; an unknown field is refused.
    assert!(ModelManifest::decode(b"not json").is_err());
    assert!(ModelManifest::decode(br#"{"models":{},"surprise":1}"#).is_err());
    // A well-formed one round-trips.
    let ok = one("regime", &good);
    assert_eq!(
        ModelManifest::decode(&serde_json::to_vec(&ok).unwrap())?,
        ok
    );
    Ok(())
}
