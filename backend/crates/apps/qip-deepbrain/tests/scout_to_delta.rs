//! R12-DATA-8120, decision 33.347: a fixture source driven through every
//! stage the platform builds — connector, scout record, the deep brain's
//! read of it, parse, the world fabric, the knowledge delta and the
//! knowledge graph — asserting that what arrives names the manifest, the
//! body's hash and the feed's cursor, and that nothing of the body arrives.
//!
//! Each stage had its own test and no test crossed them: the scout wrote a
//! record nothing parsed, and a delta named a document hash but neither the
//! fetch it came from nor where the feed stood. Secure egress and the
//! transient scout job are the deployment of this stage and belong to
//! R12-DATA-8112; here the transport is the recorded emulator.

#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_core::time::{Duration, Timestamp};
use qip_core::{Context, ObjectId};
use qip_data_finder::registration::RegistrationRegistry;
use qip_deepbrain::connectors::ConnectorArm;
use qip_events::Topic;
use qip_financial::universe::Universe;
use qip_kernel::evidence_intake::{
    KNOWLEDGE_DELTA_ORIGIN, KnowledgeDeltaRecord, knowledge_node_id,
};
use qip_kernel::{Platform, PlatformConfig};
use qip_market_ingestion::connector::emulator::{RecordedAnswer, RecordedExchange, SourceEmulator};
use qip_market_ingestion::connectors::CoinbaseTickerConnector;
use qip_observability::Telemetry;
use qip_risk::limits::LimitSet;
use qip_storage::MemoryBlobStore;
use qip_world_model::evidence::EvidenceRecord;
use qip_world_model::fabric::ClaimKey;

fn start() -> Timestamp {
    Timestamp::from_secs(1_760_000_000)
}

/// Fields of the fixture body that no parsed claim states: if any of them
/// reaches the log, the delta or the graph, the body did.
const BODY_ONLY: [&str; 3] = ["64231.55", "9184.4", "712553481"];

fn ticker_body(at: Timestamp) -> String {
    format!(
        r#"{{"ask":"64231.55","bid":"64230.11","volume":"9184.4","trade_id":712553481,"price":"64230.99","size":"0.0018","time":"{}"}}"#,
        at.to_rfc3339()
    )
}

fn arm(at: Timestamp) -> ConnectorArm {
    let mut manifest = CoinbaseTickerConnector::shipped_manifest().unwrap();
    manifest.endpoint.base_url = Some("http://127.0.0.1:1".to_string());
    let connector = CoinbaseTickerConnector::new(
        manifest.clone(),
        "BTC-USD",
        ObjectId::from_string("BTC-USD"),
        CoinbaseTickerConnector::VENUE,
    )
    .unwrap();
    let ok = || RecordedAnswer::json(200, ticker_body(at));
    ConnectorArm::over_transport(
        Box::new(connector),
        manifest.clone(),
        Box::new(SourceEmulator::new(vec![RecordedExchange::new(
            manifest.endpoint.path.clone(),
            vec![ok(), ok(), ok()],
        )])),
        &RegistrationRegistry::shipped(),
        7,
        at,
    )
    .unwrap()
}

fn platform() -> Platform {
    let config = PlatformConfig::default();
    let (context, _clock) = Context::deterministic(start(), config.seed);
    Platform::new(
        config,
        context,
        Telemetry::silent(),
        Universe::new(),
        LimitSet::conservative_default(),
    )
    .unwrap()
}

/// Mutations, each restored byte-for-byte: drop the `ScoutedFetch::provenance`
/// entries from the delta — the manifest assertion fails; skip the graph
/// write in `absorb_claims` — the node assertion fails; absorb the scouted
/// claims under the claim id instead of the body's hash — the hash assertion
/// fails; append a fragment of the body to the parsed statement — the
/// no-payload assertion fails. The decoded records hold none of
/// `BODY_ONLY` (serialising a record into the statement leaves the test
/// green), so the body can reach the platform only if something carries it.
#[test]
fn a_fixture_fetch_reaches_a_delta_and_the_graph_naming_its_manifest_hash_and_cursor_and_no_body() {
    let now = start().saturating_add(Duration::from_mins(1));

    // Connector and scout record.
    let store = MemoryBlobStore::new();
    let report = qip_deepbrain::scout::run_once(&mut [arm(now)], &store, now);
    assert_eq!(
        report.written.len(),
        1,
        "premise: the scout wrote: {report:?}"
    );
    let read = qip_deepbrain::scout::read_scout_records(&store, &report.written[0]).unwrap();
    assert_eq!(
        read.valid.len(),
        1,
        "premise: the reader returned it: {read:?}"
    );
    let record = &read.valid[0];
    let manifest = record.manifest();
    let cursor = manifest
        .v2()
        .and_then(|v2| v2.cursor())
        .expect("premise: the connector recorded where the feed stands")
        .to_string();
    let key = format!("{}/{}.json", manifest.source(), manifest.sha256());
    assert_eq!(
        record.key(),
        key,
        "premise: the record is named by its fetch"
    );

    // Parse, fabric, delta.
    let mut platform = platform();
    let intake = platform
        .absorb_scouted(manifest, record.records(), now)
        .unwrap();
    assert!(intake.knowledge_deltas >= 1, "{intake:?}");

    let deltas: Vec<_> = platform
        .event_log()
        .records()
        .iter()
        .filter(|r| {
            r.event.topic == Topic::WorldModelUpdated
                && r.event.lineage.producer == KNOWLEDGE_DELTA_ORIGIN
        })
        .map(|r| {
            qip_streaming::envelope::StreamEnvelope::from_frame(&r.event)
                .unwrap()
                .decode::<KnowledgeDeltaRecord>()
                .unwrap()
                .body
                .delta
        })
        .collect();
    assert_eq!(deltas.len(), intake.knowledge_deltas, "{intake:?}");
    for delta in &deltas {
        let provenance = &delta.provenance;
        assert!(
            provenance.contains(&format!("manifest:{key}")),
            "the delta does not name the fetch: {provenance:?}"
        );
        assert!(
            provenance.contains(&format!("doc:{}", manifest.sha256())),
            "the delta does not carry the body's hash: {provenance:?}"
        );
        assert!(
            provenance.contains(&format!("cursor:{cursor}")),
            "the delta does not carry the feed's cursor: {provenance:?}"
        );
    }

    // The graph holds the key's node, with the same references.
    let claims: Vec<EvidenceRecord> =
        qip_kernel::scout_intake::parse_scouted(manifest, record.records()).unwrap();
    let (claim_key, value) = claims.iter().find_map(ClaimKey::of).expect("a keyed claim");
    let node = platform
        .world()
        .graph()
        .node(&knowledge_node_id(&claim_key))
        .cloned()
        .expect("the claim's key has a node in the knowledge graph");
    assert_eq!(node.attributes.get("value"), Some(&value));
    assert_eq!(node.attributes.get("manifest"), Some(&key));
    assert_eq!(
        node.attributes.get("document_hash").map(String::as_str),
        Some(manifest.sha256())
    );
    assert_eq!(node.attributes.get("cursor"), Some(&cursor));

    // No payload survives: nothing only the body said is in the log, the
    // deltas or the graph.
    let log = serde_json::to_string(
        &platform
            .event_log()
            .records()
            .iter()
            .map(|r| r.event.payload.clone())
            .collect::<Vec<_>>(),
    )
    .unwrap();
    let held = format!("{deltas:?} {node:?} {log}");
    for fragment in BODY_ONLY {
        assert!(
            !held.contains(fragment),
            "{fragment} is only in the body, and it arrived"
        );
    }
    assert!(!held.contains(&ticker_body(now)), "the body arrived whole");
}
