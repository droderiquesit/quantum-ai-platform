//! A takedown, a correction or an opt-out takes a source's evidence out of
//! the running platform and keeps it out (R13-GOV-11051).
//!
//! The failure these prevent: until 2026-12-30 a source could be stopped from
//! being read again while everything it had said went on being believed, and
//! came back from the log at each restart.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic_in_result_fn)] // integration tests may unwrap: a panic is the failure report

use qip_core::{Context, Timestamp};
use qip_events::Topic;
use qip_financial::universe::Universe;
use qip_kernel::evidence_removal::{RemovalKind, RemovalRequest};
use qip_kernel::{Platform, PlatformConfig};
use qip_market_ingestion::connector::evidence::CheckedEvidence;
use qip_observability::Telemetry;
use qip_risk::limits::LimitSet;
use qip_world_model::evidence::{META_ATTRIBUTE, META_SUBJECT, META_VALUE};
use qip_world_model::{EvidenceFabric, EvidenceRecord};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn at(secs: i64) -> Timestamp {
    Timestamp::from_secs(1_800_000_000 + secs)
}

struct Log(PathBuf);

impl Log {
    fn new(name: &str) -> Self {
        let directory = std::env::temp_dir().join(format!(
            "qip-evidence-removal-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&directory);
        Self(directory)
    }

    fn file(&self) -> PathBuf {
        self.0.join("events.jsonl")
    }
}

impl Drop for Log {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn platform(log: &Path, now: Timestamp) -> Platform {
    let config = PlatformConfig::default().with_event_log_file(log);
    let (context, _clock) = Context::deterministic(now, config.seed);
    Platform::new(
        config,
        context,
        Telemetry::silent(),
        Universe::new(),
        LimitSet::conservative_default(),
    )
    .unwrap()
}

fn claim(id: &str, source: &str, attribute: &str, value: &str, hash: char) -> CheckedEvidence {
    let document_hash: String = std::iter::repeat_n(hash, 64).collect();
    let record = EvidenceRecord::new(
        id.to_string(),
        source.to_string(),
        at(10),
        at(15),
        "connector:test/1.0".to_string(),
        "commercial".to_string(),
        format!("{source} says {attribute} is {value}"),
        0.9,
    )
    .unwrap()
    .with_claimed_at(at(0))
    .with_metadata(META_SUBJECT.into(), "EURUSD".into())
    .with_metadata(META_ATTRIBUTE.into(), attribute.into())
    .with_metadata(META_VALUE.into(), value.into());
    let (verdict, _) = EvidenceFabric::default()
        .admit(record.clone(), Some(&document_hash), at(20))
        .unwrap();
    CheckedEvidence {
        record,
        document_hash,
        verdict,
    }
}

fn request(id: &str, kind: RemovalKind, source: &str) -> RemovalRequest {
    RemovalRequest {
        id: id.to_string(),
        kind,
        source_id: source.to_string(),
        reason: "The publisher withdrew permission.".to_string(),
        operator: "research-desk".to_string(),
        received_at: at(25),
    }
}

fn held(platform: &Platform) -> BTreeSet<String> {
    platform
        .world()
        .evidence()
        .held()
        .map(|held| held.record.id.clone())
        .collect()
}

fn ids<const N: usize>(ids: [&str; N]) -> BTreeSet<String> {
    ids.into_iter().map(str::to_string).collect()
}

/// `feed-ab` is there because a prefix match would take it too.
#[test]
fn a_takedown_removes_what_one_source_said_and_what_it_did_to_the_others() {
    let log = Log::new("takedown");
    let mut platform = platform(&log.file(), at(0));
    let intake = platform.absorb_evidence(
        vec![
            claim("a1", "feed-a", "rate", "1.20", 'a'),
            claim("b1", "feed-ab", "rate", "1.10", 'b'),
            claim("a2", "feed-a", "volume", "7", 'c'),
        ],
        at(30),
    );
    assert_eq!((intake.admitted, intake.contested), (3, 1), "{intake:?}");
    platform.bind_belief("both", &ids(["a1", "b1"])).unwrap();
    platform.bind_belief("only-a", &ids(["a2"])).unwrap();
    assert!(
        platform
            .world()
            .graph()
            .node("knowledge:EURUSD/volume")
            .is_some(),
        "premise: the source's value is being served"
    );

    let removal = platform
        .remove_source_evidence(request("r1", RemovalKind::Takedown, "feed-a"), at(40))
        .unwrap();

    assert_eq!(removal.claims_removed, 2);
    assert_eq!(held(&platform), ids(["b1"]));
    let world = platform.world();
    let survivor = world.evidence().get("b1").unwrap();
    assert!(
        survivor.record.contradicts.is_empty(),
        "the survivor still names a claim nobody holds"
    );
    assert!(
        world
            .evidence()
            .contests()
            .values()
            .all(|contest| !contest.is_contested()),
        "a contest outlived the source that raised it"
    );
    assert!(world.graph().node("knowledge:EURUSD/volume").is_none());
    drop(world);
    assert_eq!(removal.world.beliefs_narrowed, ["both"]);
    assert_eq!(removal.world.beliefs_withdrawn, ["only-a"]);
    let trace = platform.trace_belief("both").unwrap();
    assert_eq!(trace.len(), 1, "{trace:?}");
    assert!(platform.trace_belief("only-a").is_err());
}

#[test]
fn a_removed_source_stays_out_after_a_restart_and_the_log_still_verifies() {
    let log = Log::new("restart");
    {
        let mut platform = platform(&log.file(), at(0));
        platform.absorb_evidence(
            vec![
                claim("a1", "feed-a", "rate", "1.20", 'a'),
                claim("b1", "feed-b", "rate", "1.10", 'b'),
            ],
            at(30),
        );
    }
    {
        let mut before = platform(&log.file(), at(35));
        assert_eq!(
            held(&before),
            ids(["a1", "b1"]),
            "premise: a restart brings admitted claims back"
        );
        before
            .remove_source_evidence(request("r1", RemovalKind::OptOut, "feed-a"), at(40))
            .unwrap();
    }

    let mut after = platform(&log.file(), at(50));
    assert_eq!(held(&after), ids(["b1"]));
    assert!(after.event_log().verify_chain().is_ok());
    assert_eq!(
        after.event_log().by_topic(Topic::EvidenceAdmitted).len(),
        2,
        "the sealed record is skipped, not edited"
    );
    let intake = after.absorb_evidence(
        vec![
            claim("a9", "feed-a", "depth", "3", 'd'),
            claim("b9", "feed-b", "depth", "4", 'e'),
        ],
        at(60),
    );
    assert_eq!((intake.refused, intake.admitted), (1, 1), "{intake:?}");
    assert!(intake.withheld["a9"].contains("opt-out request `r1`"));
    assert!(after.refuse_removed_source("feed-a").is_err());
    assert!(after.refuse_removed_source("feed-b").is_ok());
}

#[test]
fn a_correction_keeps_the_wrong_claim_out_and_lets_the_corrected_one_in() {
    let log = Log::new("correction");
    let wrong = || claim("a1", "feed-a", "rate", "1.20", 'a');
    {
        let mut platform = platform(&log.file(), at(0));
        platform.absorb_evidence(vec![wrong()], at(30));
        assert_eq!(held(&platform), ids(["a1"]), "premise");
        platform
            .remove_source_evidence(request("r1", RemovalKind::Correction, "feed-a"), at(40))
            .unwrap();
        // The source still serves the wrong record beside the right one.
        platform.absorb_evidence(
            vec![wrong(), claim("a2", "feed-a", "rate", "1.10", 'b')],
            at(50),
        );
        assert_eq!(held(&platform), ids(["a2"]));
    }
    let mut after = platform(&log.file(), at(60));
    assert_eq!(held(&after), ids(["a2"]));
    after.absorb_evidence(vec![wrong()], at(70));
    assert_eq!(
        held(&after),
        ids(["a2"]),
        "a restart forgot which claim was wrong"
    );
}

#[test]
fn a_file_of_requests_is_carried_out_once_and_a_bad_entry_stops_all_of_it() {
    let log = Log::new("file");
    let mut platform = platform(&log.file(), at(0));
    platform.absorb_evidence(vec![claim("a1", "feed-a", "rate", "1.20", 'a')], at(30));
    let good = request("r1", RemovalKind::Takedown, "feed-a");
    let text = |requests: &[RemovalRequest]| serde_json::to_string(requests).unwrap();
    let removals =
        |platform: &Platform| platform.event_log().by_topic(Topic::EvidenceRemoved).len();

    for (why, bad) in [
        ("a blank source", request("r2", RemovalKind::Takedown, " ")),
        (
            "an operator nobody can ask",
            RemovalRequest {
                operator: "system".into(),
                ..request("r2", RemovalKind::Takedown, "feed-b")
            },
        ),
        (
            "a request from the future",
            RemovalRequest {
                received_at: at(9_999),
                ..request("r2", RemovalKind::Takedown, "feed-b")
            },
        ),
        ("an id used twice", good.clone()),
    ] {
        let refused = platform.apply_source_removals(&text(&[good.clone(), bad]), at(40));
        assert!(refused.is_err(), "{why} was carried out");
        assert_eq!(
            held(&platform),
            ids(["a1"]),
            "{why} left the file half done"
        );
        assert_eq!(removals(&platform), 0, "{why} reached the log");
    }

    let file = text(std::slice::from_ref(&good));
    platform.apply_source_removals(&file, at(40)).unwrap();
    assert_eq!((held(&platform).len(), removals(&platform)), (0, 1));
    let again = platform.apply_source_removals(&file, at(50)).unwrap();
    assert!(again.contains("0 carried out now"), "{again}");
    assert_eq!(removals(&platform), 1);
    let edited = RemovalRequest {
        source_id: "feed-b".into(),
        ..good
    };
    assert!(
        platform
            .apply_source_removals(&text(&[edited]), at(50))
            .is_err(),
        "an entry already on the log was changed and accepted"
    );
}
