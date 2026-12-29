//! R13-RES-11048: backup and restore reproduce every durable v13.0 store by
//! digest, and an unrestored or tampered store is refused.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use qip_release_assurance::restore::{Backup, DurableStore, DurableStoreKind, RestoreRecord};

fn sample_store(kind: DurableStoreKind) -> DurableStore {
    let mut store = DurableStore::new(kind);
    match kind {
        DurableStoreKind::ProfitCentreSubledgers => {
            store
                .put("centre/systematic-alpha/balance", "1000.00")
                .unwrap();
            store
                .put("centre/treasury-yield/balance", "250.00")
                .unwrap();
        }
        DurableStoreKind::EvidenceManifestsAndHashes => {
            store.put("manifest-001", "sha256:aaaa").unwrap();
            store.put("manifest-002", "sha256:bbbb").unwrap();
        }
        DurableStoreKind::SourceLicenceAndLegality => {
            store
                .put(
                    "source/ecb",
                    "licence=public; jurisdiction=EU; recheck=2027-01-01; allowed=research",
                )
                .unwrap();
        }
        DurableStoreKind::ModelRegistry => {
            store
                .put(
                    "role/research",
                    "model@1.0; expires=2027-06-30; owner=model-foundry",
                )
                .unwrap();
        }
        DurableStoreKind::CrawlCursors => {
            store.put("frontier/cursor", "seq=42; etag=abc").unwrap();
        }
    }
    store
}

fn sample_stores() -> Vec<DurableStore> {
    DurableStoreKind::ALL
        .iter()
        .copied()
        .map(sample_store)
        .collect()
}

#[test]
fn a_restore_reproduces_every_v13_durable_store_by_digest() {
    let stores = sample_stores();
    let original_digests: Vec<(DurableStoreKind, String)> = stores
        .iter()
        .map(|store| (store.kind, store.digest()))
        .collect();
    let backup = Backup::new("backup-2026-12-23", stores.clone()).unwrap();
    let manifest = backup.manifest();
    assert_eq!(manifest.digests.len(), DurableStoreKind::ALL.len());
    for digest in &manifest.digests {
        let expected = original_digests
            .iter()
            .find(|(kind, _)| *kind == digest.kind)
            .unwrap();
        assert_eq!(digest.digest, expected.1);
        assert_eq!(digest.records, store_records(&stores, digest.kind));
    }

    let restored = backup
        .restore()
        .expect("every store restores against its manifest");
    assert!(restored.record.verified);
    assert_eq!(restored.record.backup_id, "backup-2026-12-23");
    assert_eq!(
        restored.stores, stores,
        "the restored state reproduces every record byte for byte"
    );
    assert_eq!(
        restored.record.restored, manifest.digests,
        "the restore record lists every store's verified digest"
    );
    for (kind, original) in &original_digests {
        let restored_store = restored
            .stores
            .iter()
            .find(|store| store.kind == *kind)
            .unwrap();
        assert_eq!(&restored_store.digest(), original);
    }
    let cursor = restored
        .stores
        .iter()
        .find(|store| store.kind == DurableStoreKind::CrawlCursors)
        .unwrap();
    assert_eq!(cursor.get("frontier/cursor"), Some("seq=42; etag=abc"));
}

fn store_records(stores: &[DurableStore], kind: DurableStoreKind) -> usize {
    stores
        .iter()
        .find(|store| store.kind == kind)
        .map(|store| store.records.len())
        .unwrap_or(0)
}

#[test]
fn a_backup_missing_one_v13_durable_store_is_refused() {
    for missing_kind in DurableStoreKind::ALL {
        let stores: Vec<DurableStore> = DurableStoreKind::ALL
            .iter()
            .copied()
            .filter(|kind| *kind != missing_kind)
            .map(sample_store)
            .collect();
        let backup = Backup::new("backup-missing-one", stores).unwrap();
        let manifest = backup.manifest();
        for outcome in [backup.restore(), backup.restore_against(&manifest)] {
            let refusal = outcome.expect_err("a backup missing a durable store is refused");
            let text = format!("{refusal}");
            assert!(
                text.contains(missing_kind.as_str()),
                "the refusal names the unrestored store {}: {text}",
                missing_kind.as_str()
            );
        }
    }
}

#[test]
fn a_tampered_store_fails_the_restore_against_the_manifest() {
    let mut backup = Backup::new("backup-2026-12-23", sample_stores()).unwrap();
    let manifest = backup.manifest();

    let cursor = backup
        .stores
        .iter_mut()
        .find(|store| store.kind == DurableStoreKind::CrawlCursors)
        .unwrap();
    cursor.put("frontier/cursor", "seq=43; etag=abc").unwrap();
    let refusal = backup
        .restore_against(&manifest)
        .expect_err("a store changed after the manifest was taken is refused");
    let text = format!("{refusal}");
    assert!(text.contains("crawl_cursors"), "{text}");
    assert!(text.contains("refused"), "{text}");

    let mut backup = Backup::new("backup-2026-12-23", sample_stores()).unwrap();
    let manifest = backup.manifest();
    let registry = backup
        .stores
        .iter_mut()
        .find(|store| store.kind == DurableStoreKind::ModelRegistry)
        .unwrap();
    registry.records.remove("role/research");
    assert!(
        backup.restore_against(&manifest).is_err(),
        "a store that lost a record fails its manifest digest and count"
    );

    let other = Backup::new("backup-other", sample_stores()).unwrap();
    assert!(
        other.restore_against(&manifest).is_err(),
        "a manifest from another backup id is refused"
    );
}

#[test]
fn an_empty_key_or_duplicate_store_kind_is_refused() {
    let mut store = DurableStore::new(DurableStoreKind::CrawlCursors);
    assert!(store.put("", "value").is_err(), "an empty key is refused");
    assert!(store.put("   ", "value").is_err(), "a blank key is refused");
    store.put("seed", "1").expect("a real key is accepted");

    assert!(
        Backup::new("  ", sample_stores()).is_err(),
        "a backup with no id is refused"
    );
    let mut stores = sample_stores();
    stores.push(DurableStore::new(DurableStoreKind::CrawlCursors));
    assert!(
        Backup::new("backup-dup", stores).is_err(),
        "two stores of one kind in a backup are refused"
    );
}

#[test]
fn the_digest_is_order_independent_and_changes_with_content_or_kind() {
    let mut first = DurableStore::new(DurableStoreKind::CrawlCursors);
    first.put("a", "1").unwrap();
    first.put("b", "2").unwrap();
    let mut second = DurableStore::new(DurableStoreKind::CrawlCursors);
    second.put("b", "2").unwrap();
    second.put("a", "1").unwrap();
    assert_eq!(
        first.digest(),
        second.digest(),
        "the digest is over BTreeMap order, not insertion order"
    );

    let mut changed = first.clone();
    changed.put("b", "3").unwrap();
    assert_ne!(
        first.digest(),
        changed.digest(),
        "a changed value must change the digest"
    );

    let mut other_kind = DurableStore::new(DurableStoreKind::ModelRegistry);
    other_kind.put("a", "1").unwrap();
    other_kind.put("b", "2").unwrap();
    assert_ne!(
        first.digest(),
        other_kind.digest(),
        "the store kind is bound into the digest"
    );

    let empty = DurableStore::new(DurableStoreKind::CrawlCursors);
    assert_ne!(
        first.digest(),
        empty.digest(),
        "an empty store does not collide with a populated one"
    );
}

#[test]
fn the_restore_record_serialises_with_every_store_and_is_verified() {
    let backup = Backup::new("backup-2026-12-23", sample_stores()).unwrap();
    let restored = backup.restore().unwrap();
    let record = restored.record;
    assert!(record.verified);
    let json = serde_json::to_value(&record).unwrap();
    assert_eq!(json["verified"], serde_json::json!(true));
    assert_eq!(
        json["restored"].as_array().map(Vec::len),
        Some(DurableStoreKind::ALL.len())
    );
    let parsed: RestoreRecord = serde_json::from_value(json).unwrap();
    assert_eq!(parsed, record);
    assert_eq!(
        parsed.restored.iter().map(|d| d.kind).collect::<Vec<_>>(),
        DurableStoreKind::ALL.to_vec()
    );
}
