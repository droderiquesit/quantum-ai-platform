//! Reading recorded market history out of the Tick Lake for replay
//! (R12-TICK-2059, 2076; R12-DATA-1039): pinned, entitled, bounded, and with
//! both time dimensions on every tick.

#![allow(clippy::panic_in_result_fn)]

use qip_contracts::governance::{Entitlement as Licence, Usage};
use qip_contracts::market_event::MarketEvent;
use qip_contracts::message::{BookSide, MarketMessage, MessageBody};
use qip_contracts::venue::{Origin, VenueId};
use qip_core::error::Result;
use qip_core::{Decimal, Duration, ObjectId, Timestamp};
use qip_storage::lake::{Entitlement, Lake, Partition, RecordClass};
use qip_storage::lake_history::HistoryQuery;
use qip_storage::tick_capture::CapturedMarketEvent;
use qip_storage::{BlobStore, MemoryBlobStore};
use std::collections::BTreeSet;

fn at(ms: i64) -> Timestamp {
    // 2026-10-11T00:00:00Z plus `ms`.
    Timestamp::from_millis(1_791_676_800_000 + ms)
}

/// One tick as the edge node's `LakeSink` writes it: the venue's instant,
/// the capture instant and the sequence beside the serialised event.
fn line(dataset: &str, sequence: u64, venue_ms: i64, capture_ms: i64) -> Result<String> {
    uncertain_line(dataset, sequence, venue_ms, capture_ms, Duration::ZERO)
}

/// [`line`] with the clock uncertainty the capture path stored it with.
fn uncertain_line(
    dataset: &str,
    sequence: u64,
    venue_ms: i64,
    capture_ms: i64,
    uncertainty: Duration,
) -> Result<String> {
    let message = MarketMessage::new(
        ObjectId::from_string("obj-ACME"),
        Origin::new(VenueId::new("XLON"), "itch-a", 0, sequence),
        MessageBody::LevelSet {
            side: BookSide::Bid,
            price: Decimal::from_int(100),
            quantity: Decimal::from_int(5),
            order_count: None,
        },
        at(venue_ms),
        at(capture_ms),
    );
    let hash = MarketEvent::hash_payload(&message)?;
    let event = MarketEvent::new(
        message,
        at(venue_ms),
        at(capture_ms),
        at(capture_ms),
        uncertainty,
        hash,
        Licence::Granted {
            dataset: dataset.to_string(),
            usage: Usage::Trade,
            expires_at: Timestamp::MAX,
        },
    )?;
    Ok(qip_core::canonical::canonical_json(&serde_json::json!({
        "exchange_time_ns": at(venue_ms).as_nanos(),
        "capture_time_ns": at(capture_ms).as_nanos(),
        "feed": "itch-a",
        "partition": 0,
        "sequence": sequence,
        "event": serde_json::to_value(&event)?,
    })))
}

/// One tick in the capture path's [`CapturedMarketEvent`] shape, whose
/// `canonical` is the decoded message.
fn captured_line(
    dataset: &str,
    sequence: u64,
    venue_ms: i64,
    capture_ms: i64,
    uncertainty: Duration,
) -> Result<String> {
    let message = MarketMessage::new(
        ObjectId::from_string("obj-ACME"),
        Origin::new(VenueId::new("XLON"), "itch-a", 0, sequence),
        MessageBody::LevelSet {
            side: BookSide::Ask,
            price: Decimal::from_int(101),
            quantity: Decimal::from_int(5),
            order_count: None,
        },
        at(venue_ms),
        at(capture_ms),
    );
    let captured = CapturedMarketEvent {
        venue: "XLON".into(),
        feed: "itch-a".into(),
        instrument: "obj-ACME".into(),
        sequence: Some(sequence),
        event_time: at(venue_ms),
        receive_time: at(capture_ms),
        normalized_time: at(venue_ms),
        uncertainty,
        corrections: Vec::new(),
        arrival_order: None,
        entitlement: dataset.into(),
        canonical: serde_json::to_value(&message)?,
        raw_sha256: None,
        raw: None,
    };
    captured.validate()?;
    Ok(qip_core::canonical::canonical_json(&serde_json::to_value(
        &captured,
    )?))
}

fn seal(store: &MemoryBlobStore, dataset: &str, id: &str, lines: &[String]) -> Result<()> {
    let partition = Partition::new(
        RecordClass::Market,
        "XLON",
        "2026-10-11",
        "obj-ACME",
        Entitlement {
            id: dataset.into(),
            raw_retention_permitted: false,
        },
    )?;
    let mut body = Vec::new();
    for l in lines {
        body.extend_from_slice(l.as_bytes());
        body.push(b'\n');
    }
    Lake::new(store).write_segment(&partition, id, body, None)?;
    Ok(())
}

fn query(granted: &[&str], max_ticks: usize) -> HistoryQuery {
    HistoryQuery {
        from_date: "2026-10-11".into(),
        to_date: "2026-10-11".into(),
        venues: BTreeSet::new(),
        instruments: BTreeSet::new(),
        granted: granted.iter().map(|s| (*s).to_string()).collect(),
        max_segments: 16,
        max_ticks,
    }
}

/// Mutation: set `knowable_at` from `event_time()` in `decode_line` — the
/// knowable-instant assertion fails, which is the leak this guards.
#[test]
fn pinned_history_reads_back_every_tick_with_its_knowable_instant_and_entitlement() -> Result<()> {
    let store = MemoryBlobStore::new();
    seal(
        &store,
        "vendor-depth",
        "seg-1",
        &[
            line("vendor-depth", 1, 0, 40)?,
            line("vendor-depth", 2, 10, 55)?,
        ],
    )?;
    let lake = Lake::new(&store);
    let listing = lake.pin_market_history("run-1", &query(&["vendor-depth"], 100))?;
    assert_eq!(
        listing.segments.len(),
        1,
        "premise: the one segment is selected"
    );
    let history = lake.read_market_history("run-1", &["vendor-depth".to_string()].into(), 100)?;
    assert_eq!(history.ticks.len(), 2);
    assert_eq!(history.unparsed, 0);
    let first = &history.ticks[0];
    assert_eq!(first.event_time, at(0), "the venue's instant");
    assert_eq!(
        first.knowable_at,
        at(40),
        "the instant the platform received it, not the venue's"
    );
    assert_eq!(
        first.message.origin.sequence, 1,
        "the venue's sequence survives"
    );
    assert_eq!(first.entitlement, "vendor-depth");
    assert_eq!(
        history.entitlements_read,
        BTreeSet::from(["vendor-depth".to_string()])
    );
    Ok(())
}

/// Mutation: drop the `granted.contains` check in `list_market_history` —
/// the ungranted segment is pinned and read.
#[test]
fn a_segment_under_an_ungranted_entitlement_is_withheld_and_never_read() -> Result<()> {
    let store = MemoryBlobStore::new();
    seal(
        &store,
        "vendor-depth",
        "seg-1",
        &[line("vendor-depth", 1, 0, 1)?],
    )?;
    seal(
        &store,
        "research-only",
        "seg-2",
        &[line("research-only", 1, 0, 1)?],
    )?;
    let lake = Lake::new(&store);
    let listing = lake.pin_market_history("run-1", &query(&["vendor-depth"], 100))?;
    assert_eq!(listing.segments.len(), 1);
    assert_eq!(
        listing.withheld.len(),
        1,
        "the ungranted segment is named as withheld"
    );
    assert!(listing.withheld[0].contains("entitlement=research-only"));
    let nothing = lake.pin_market_history("run-2", &query(&[], 100))?;
    assert!(nothing.segments.is_empty(), "no grant reads nothing");
    assert_eq!(nothing.withheld.len(), 2);
    Ok(())
}

/// Mutation: replace the `max_ticks` refusal with a `break` — the read
/// returns a prefix instead of an error.
#[test]
fn a_history_larger_than_its_tick_bound_is_refused_rather_than_cut() -> Result<()> {
    let store = MemoryBlobStore::new();
    let lines: Vec<String> = (1..=5)
        .map(|s| line("vendor-depth", s, s as i64, s as i64))
        .collect::<Result<_>>()?;
    seal(&store, "vendor-depth", "seg-1", &lines)?;
    let lake = Lake::new(&store);
    lake.pin_market_history("run-1", &query(&["vendor-depth"], 3))?;
    let refusal = lake
        .read_market_history("run-1", &["vendor-depth".to_string()].into(), 3)
        .expect_err("five ticks under a bound of three is refused");
    assert!(refusal.to_string().contains("more than 3"), "{refusal}");
    Ok(())
}

/// Mutation: skip the checksum in `Lake::read_canonical` — the altered
/// segment reads as if it were the pinned one.
#[test]
fn a_segment_changed_after_it_was_pinned_fails_the_read_by_name() -> Result<()> {
    let store = MemoryBlobStore::new();
    seal(
        &store,
        "vendor-depth",
        "seg-1",
        &[line("vendor-depth", 1, 0, 1)?],
    )?;
    let lake = Lake::new(&store);
    let listing = lake.pin_market_history("run-1", &query(&["vendor-depth"], 100))?;
    let key = listing.segments[0].key.clone();
    let mut bytes = store.get(&key)?.expect("sealed");
    bytes.extend_from_slice(b"\n");
    store.put(&key, bytes)?;
    let refusal = lake
        .read_market_history("run-1", &["vendor-depth".to_string()].into(), 100)
        .expect_err("a changed segment is not the pinned one");
    assert!(refusal.to_string().contains(&key), "{refusal}");
    Ok(())
}

/// R12-RES-7103. The failure this prevents: the capture path widened an
/// event's clock uncertainty when the cell's clock degraded, and the history
/// reader dropped the field, so every consumer downstream read a two-second
/// doubt as an exact instant and labelled across it.
///
/// Mutation: store `Duration::ZERO` for `clock_uncertainty` in either of
/// `decode_line`'s arms (the edge node's event shape, or the capture path's
/// `CapturedMarketEvent` shape) — that arm's widened tick reads back exact.
#[test]
fn a_tick_captured_under_a_degraded_clock_reads_back_with_its_widened_uncertainty() -> Result<()> {
    let store = MemoryBlobStore::new();
    seal(
        &store,
        "vendor-depth",
        "seg-1",
        &[
            line("vendor-depth", 1, 0, 40)?,
            uncertain_line("vendor-depth", 2, 10, 55, Duration::from_millis(2_000))?,
            captured_line("vendor-depth", 3, 20, 70, Duration::from_millis(3_000))?,
        ],
    )?;
    let lake = Lake::new(&store);
    lake.pin_market_history("run-1", &query(&["vendor-depth"], 100))?;
    let history = lake.read_market_history("run-1", &["vendor-depth".to_string()].into(), 100)?;
    let read: Vec<(u64, Duration)> = history
        .ticks
        .iter()
        .map(|tick| (tick.message.origin.sequence, tick.clock_uncertainty))
        .collect();
    assert_eq!(
        read,
        vec![
            (1, Duration::ZERO),
            (2, Duration::from_millis(2_000)),
            (3, Duration::from_millis(3_000)),
        ],
        "a tick's stored clock uncertainty did not survive the read"
    );
    Ok(())
}

/// R12-TICK-2042: a pinned manifest carries each segment's raw hash and raw
/// key, so `read_raw` verifies the bytes against what was sealed.
///
/// Mutation: put `raw_sha256: None` back in `list_market_history` — the
/// manifest assertion fails. Mutation: hash `canonical` instead of the raw
/// object — `read_raw` refuses the untouched raw bytes.
#[test]
fn a_pinned_manifest_carries_the_raw_hash_and_read_raw_refuses_a_swapped_object() -> Result<()> {
    let store = MemoryBlobStore::default();
    let lake = Lake::new(&store);
    let partition = |dataset: &str, retained: bool| {
        Partition::new(
            RecordClass::Market,
            "XNAS",
            "2026-10-11",
            "obj-ACME",
            Entitlement {
                id: dataset.into(),
                raw_retention_permitted: retained,
            },
        )
    };
    let capture = |sequence: u64, dataset: &str| CapturedMarketEvent {
        venue: "XNAS".into(),
        feed: "itch".into(),
        instrument: "obj-ACME".into(),
        sequence: Some(sequence),
        event_time: at(sequence as i64 * 1_000),
        receive_time: at(sequence as i64 * 1_000 + 400),
        normalized_time: at(sequence as i64 * 1_000),
        uncertainty: Duration::ZERO,
        corrections: Vec::new(),
        arrival_order: None,
        entitlement: dataset.into(),
        canonical: serde_json::json!({ "seq": sequence }),
        raw_sha256: None,
        raw: Some(format!("raw-{sequence}").into_bytes()),
    };
    let kept = lake.write_market_segment(&partition("full", true)?, &[capture(1, "full")])?;
    lake.write_market_segment(&partition("derived", false)?, &[capture(2, "derived")])?;
    // Premise: the writer sealed a raw hash and a raw object for `full`.
    let sealed = kept
        .raw_sha256
        .clone()
        .expect("the writer hashed the raw bytes");
    assert!(kept.raw_key.is_some(), "retention was permitted");

    let granted = ["full", "derived"];
    let listing = lake.pin_market_history("raw-pin", &query(&granted, 100))?;
    let pinned = |dataset: &str| {
        listing
            .segments
            .iter()
            .find(|s| s.partition.entitlement.id == dataset)
            .cloned()
            .expect("segment listed")
    };
    let full = pinned("full");
    assert_eq!(
        full.raw_sha256,
        Some(sealed),
        "the manifest carries the sealed raw hash"
    );
    assert_eq!(full.raw_key, kept.raw_key);
    assert_eq!(lake.read_raw(&full)?, b"5\nraw-1\n".to_vec());
    let derived = pinned("derived");
    assert!(
        derived.raw_sha256.is_none() && derived.raw_key.is_none(),
        "no raw object, no invented hash"
    );
    // The manifest on disk is the listing, not a recomputation.
    let materialized = lake.materialize("raw-pin", &granted)?;
    assert!(
        materialized
            .segments
            .iter()
            .any(|(r, _)| r.raw_sha256 == full.raw_sha256)
    );

    // A raw object swapped after the pin is refused by its checksum.
    let raw_key = full.raw_key.clone().expect("raw key");
    store.put(&raw_key, b"swapped".to_vec())?;
    assert!(
        lake.read_raw(&full).is_err(),
        "a swapped raw object must not read as the capture"
    );
    Ok(())
}
