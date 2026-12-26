#![allow(clippy::unwrap_used, clippy::expect_used)]

use qip_core::{Timestamp, sha256_hex};
use qip_ingest_fabric::recrawl::{FetchedDocument, RecrawlOutcome, Watcher};

fn ts(seconds: i64) -> Timestamp {
    Timestamp::from_secs(seconds)
}

fn doc(body: &str, etag: &str, last_modified: &str) -> FetchedDocument {
    FetchedDocument {
        etag: Some(etag.to_string()),
        last_modified: Some(last_modified.to_string()),
        body: body.to_string(),
    }
}

#[test]
fn an_unchanged_refetch_emits_one_delta_and_creates_no_duplicate_evidence() {
    let mut watcher = Watcher::new("src-1", "https://example.test/report").expect("watcher");
    let body = "Q3 revenue 42 million";
    let hash = sha256_hex(body.as_bytes());
    let first = watcher
        .observe(
            doc(body, "\"v1\"", "Mon, 01 Dec 2026 00:00:00 GMT"),
            ts(1_000),
        )
        .expect("first fetch");
    match first {
        RecrawlOutcome::Initial(delta) => {
            assert_eq!(delta.manifest_hash, hash);
            assert_eq!(delta.sequence, 1);
        }
        other => panic!("first observation must emit the initial delta, got {other:?}"),
    }
    let state = watcher.state();
    assert_eq!(state.etag.as_deref(), Some("\"v1\""));
    assert_eq!(
        state.last_modified.as_deref(),
        Some("Mon, 01 Dec 2026 00:00:00 GMT")
    );
    assert_eq!(state.last_fingerprint.as_deref(), Some(hash.as_str()));
    assert_eq!(state.cursor, hash);
    assert_eq!(state.deltas_emitted, 1);
    assert_eq!(state.evidence_hashes, vec![hash.clone()]);
    let headers = watcher.conditional_headers();
    assert_eq!(
        headers.get("If-None-Match").map(String::as_str),
        Some("\"v1\"")
    );
    assert_eq!(
        headers.get("If-Modified-Since").map(String::as_str),
        Some("Mon, 01 Dec 2026 00:00:00 GMT")
    );

    let second = watcher
        .observe(
            doc(body, "\"v1\"", "Mon, 01 Dec 2026 00:00:00 GMT"),
            ts(1_060),
        )
        .expect("second fetch");
    assert_eq!(
        second,
        RecrawlOutcome::Unchanged,
        "an unchanged refetch must emit no delta"
    );
    let state = watcher.state();
    assert_eq!(
        state.deltas_emitted, 1,
        "only one delta from two identical fetches"
    );
    assert_eq!(
        state.evidence_hashes.len(),
        1,
        "no duplicate evidence is created"
    );
    assert_eq!(state.delta_hashes, vec![hash.clone()]);

    // The watcher state survives a restart through its serialized cursor.
    let snapshot = watcher.snapshot();
    let json = serde_json::to_string(&snapshot).expect("watcher state serializes");
    let restored_state = serde_json::from_str(&json).expect("watcher state deserializes");
    let mut restored = Watcher::restore(restored_state).expect("restore");
    let third = restored
        .observe(
            doc(body, "\"v1\"", "Mon, 01 Dec 2026 00:00:00 GMT"),
            ts(1_120),
        )
        .expect("restored fetch");
    assert_eq!(third, RecrawlOutcome::Unchanged);
    assert_eq!(restored.state().deltas_emitted, 1);
    assert_eq!(restored.state().evidence_hashes.len(), 1);
}

#[test]
fn a_changed_page_emits_exactly_one_new_delta_with_its_manifest_hash() {
    let mut watcher = Watcher::new("src-1", "https://example.test/report").expect("watcher");
    let old_body = "Q3 revenue 42 million";
    let old_hash = sha256_hex(old_body.as_bytes());
    let first = watcher
        .observe(
            doc(old_body, "\"v1\"", "Mon, 01 Dec 2026 00:00:00 GMT"),
            ts(1_000),
        )
        .expect("initial");
    assert!(matches!(first, RecrawlOutcome::Initial(_)));

    let new_body = "Q3 revenue 43 million";
    let new_hash = sha256_hex(new_body.as_bytes());
    assert_ne!(old_hash, new_hash);
    let changed = watcher
        .observe(
            doc(new_body, "\"v2\"", "Tue, 02 Dec 2026 00:00:00 GMT"),
            ts(2_000),
        )
        .expect("changed fetch");
    match changed {
        RecrawlOutcome::Changed(delta) => {
            assert_eq!(
                delta.manifest_hash, new_hash,
                "delta carries its manifest hash"
            );
            assert_eq!(delta.sequence, 2);
        }
        other => panic!("a changed page must emit one changed delta, got {other:?}"),
    }
    let state = watcher.state();
    assert_eq!(state.cursor, new_hash);
    assert_eq!(state.deltas_emitted, 2);
    assert_eq!(state.delta_hashes, vec![old_hash.clone(), new_hash.clone()]);
    assert_eq!(state.evidence_hashes, vec![old_hash, new_hash.clone()]);

    let repeat = watcher
        .observe(
            doc(new_body, "\"v2\"", "Tue, 02 Dec 2026 00:00:00 GMT"),
            ts(2_060),
        )
        .expect("unchanged repeat");
    assert_eq!(repeat, RecrawlOutcome::Unchanged);
    assert_eq!(
        watcher.state().deltas_emitted,
        2,
        "re-observing the changed body emits no duplicate delta"
    );
    assert_eq!(watcher.state().evidence_hashes.len(), 2);

    // A metadata-only change with identical content does not emit a delta but
    // keeps the stored validators current.
    let metadata_only = watcher
        .observe(
            doc(new_body, "\"v3\"", "Wed, 03 Dec 2026 00:00:00 GMT"),
            ts(2_120),
        )
        .expect("metadata-only change");
    assert_eq!(metadata_only, RecrawlOutcome::Unchanged);
    assert_eq!(watcher.state().etag.as_deref(), Some("\"v3\""));
    assert_eq!(watcher.state().deltas_emitted, 2);
    assert!(Watcher::new("", "https://example.test").is_err());
}
