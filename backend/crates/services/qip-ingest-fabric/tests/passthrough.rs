#![allow(clippy::unwrap_used, clippy::expect_used)]

use qip_core::{Timestamp, sha256_hex};
use qip_ingest_fabric::passthrough::{
    CompactClaim, DurableStore, LicenceSnapshot, ParserLineage, RawFetch, distill,
};
use std::collections::BTreeMap;

fn licence() -> LicenceSnapshot {
    LicenceSnapshot {
        licence_id: "licence-2026".to_string(),
        terms_hash: "terms-hash-abc".to_string(),
    }
}

fn lineage() -> ParserLineage {
    ParserLineage {
        parser: "html-extractor".to_string(),
        version: "1.4.0".to_string(),
    }
}

#[test]
fn a_canary_in_the_raw_payload_never_reaches_the_durable_store() {
    let canary = "CANARY-DO-NOT-STORE-7f1e";
    let body =
        format!("<html><body><span>{canary}</span><p>Revenue was 42 million.</p></body></html>");
    let expected_hash = sha256_hex(body.as_bytes());
    let mut headers = BTreeMap::new();
    headers.insert("content-type".to_string(), "text/html".to_string());
    headers.insert("x-source-debug".to_string(), canary.to_string());
    let raw = RawFetch {
        source_id: "src-1".to_string(),
        locator: "https://example.test/report".to_string(),
        retrieved_at: Timestamp::from_secs(1_000),
        status: 200,
        headers,
        body,
    };
    let claims = vec![CompactClaim {
        subject: "Example".to_string(),
        predicate: "revenue".to_string(),
        object: "42 million".to_string(),
    }];
    let record = distill(raw, licence(), lineage(), "cursor-42", claims)
        .expect("a successful fetch distills");
    assert_eq!(
        record.manifest.content_hash, expected_hash,
        "the manifest carries the content hash of the raw payload"
    );
    assert_eq!(record.manifest.cursor, "cursor-42");
    assert_eq!(record.knowledge.len(), 1);

    let mut store = DurableStore::new();
    let hash = store.store(record).expect("store");
    assert_eq!(hash, expected_hash);
    let serialized = serde_json::to_string(&store).expect("durable store serializes");
    assert!(
        !serialized.contains(canary),
        "the raw canary reached durable storage: {serialized}"
    );
    assert!(
        !serialized.contains("CANARY"),
        "no canary marker may be present in durable storage: {serialized}"
    );
    assert!(
        serialized.contains(&expected_hash),
        "manifest hash persists"
    );
    assert!(
        serialized.contains("https://example.test/report"),
        "locator persists"
    );
    assert!(serialized.contains("cursor-42"), "cursor persists");
    assert!(
        serialized.contains("42 million"),
        "compact knowledge persists"
    );
    assert!(
        !serialized.contains("html-extractor-raw") && !serialized.contains("<html>"),
        "the raw payload body must be discarded, not stored: {serialized}"
    );
    let stored = store.get(&expected_hash).expect("stored record");
    assert_eq!(stored.manifest.licence.licence_id, "licence-2026");
    assert_eq!(stored.manifest.parser.version, "1.4.0");
}

#[test]
fn a_failed_fetch_or_incomplete_manifest_is_refused() {
    let raw = RawFetch {
        source_id: "src-1".to_string(),
        locator: "https://example.test/missing".to_string(),
        retrieved_at: Timestamp::from_secs(1_000),
        status: 503,
        headers: BTreeMap::new(),
        body: "service unavailable".to_string(),
    };
    let error = distill(raw, licence(), lineage(), "cursor-1", Vec::new())
        .expect_err("a non-success fetch creates nothing durable");
    assert!(error.to_string().contains("HTTP 503"));

    let ok_raw = || RawFetch {
        source_id: "src-1".to_string(),
        locator: "https://example.test/report".to_string(),
        retrieved_at: Timestamp::from_secs(1_000),
        status: 200,
        headers: BTreeMap::new(),
        body: "body".to_string(),
    };
    assert!(
        distill(ok_raw(), licence(), lineage(), "", Vec::new()).is_err(),
        "a manifest without a cursor is refused"
    );
    assert!(
        distill(
            ok_raw(),
            LicenceSnapshot {
                licence_id: String::new(),
                terms_hash: "x".to_string()
            },
            lineage(),
            "cursor-1",
            Vec::new()
        )
        .is_err(),
        "a manifest without a licence is refused"
    );
    let bad_claim = vec![CompactClaim {
        subject: "Example".to_string(),
        predicate: String::new(),
        object: "42".to_string(),
    }];
    assert!(
        distill(ok_raw(), licence(), lineage(), "cursor-1", bad_claim).is_err(),
        "an empty claim field is refused"
    );
}
